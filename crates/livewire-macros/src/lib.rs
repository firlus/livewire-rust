//! The `#[livewire::component]` attribute. See the `livewire` crate for its documentation.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{FnArg, ImplItem, ImplItemFn, ItemImpl, LitStr, ReturnType, Type, Visibility, parse_macro_input};

const HOOKS: [&str; 7] = ["boot", "booted", "mount", "hydrate", "dehydrate", "rendering", "rendered"];

#[proc_macro_attribute]
pub fn component(arguments: TokenStream, input: TokenStream) -> TokenStream {
    let mut name: Option<LitStr> = None;
    let mut locked: Vec<LitStr> = Vec::new();
    let mut url: Option<syn::ExprArray> = None;
    let mut reactive: Vec<LitStr> = Vec::new();
    let mut refresh_on: Vec<LitStr> = Vec::new();
    let mut pagination = false;
    let mut lazy = false;
    let mut defer = false;
    let mut modelable: Vec<LitStr> = Vec::new();
    let parser = syn::meta::parser(|meta| {
        if meta.path.is_ident("name") {
            name = Some(meta.value()?.parse()?);
            Ok(())
        } else if meta.path.is_ident("locked") {
            let list: syn::ExprArray = meta.value()?.parse()?;
            for element in list.elems {
                locked.push(syn::parse2(quote!(#element))?);
            }
            Ok(())
        } else if meta.path.is_ident("reactive") {
            let list: syn::ExprArray = meta.value()?.parse()?;
            for element in list.elems {
                reactive.push(syn::parse2(quote!(#element))?);
            }
            Ok(())
        } else if meta.path.is_ident("lazy") {
            lazy = true;
            Ok(())
        } else if meta.path.is_ident("defer") {
            defer = true;
            Ok(())
        } else if meta.path.is_ident("modelable") {
            let list: syn::ExprArray = meta.value()?.parse()?;
            for element in list.elems {
                modelable.push(syn::parse2(quote!(#element))?);
            }
            Ok(())
        } else if meta.path.is_ident("pagination") {
            pagination = true;
            Ok(())
        } else if meta.path.is_ident("refresh_on") {
            let list: syn::ExprArray = meta.value()?.parse()?;
            for element in list.elems {
                refresh_on.push(syn::parse2(quote!(#element))?);
            }
            Ok(())
        } else if meta.path.is_ident("url") {
            url = Some(meta.value()?.parse()?);
            Ok(())
        } else {
            Err(meta.error("expected `name = \"...\"`, `locked = [\"...\"]` or `url = [...]`"))
        }
    });
    parse_macro_input!(arguments with parser);
    let mut block = parse_macro_input!(input as ItemImpl);

    // `#[on("event")]` on a method makes it a listener. The attribute means nothing to the
    // compiler, so it is taken off before the block is emitted.
    let mut listeners: Vec<(LitStr, String)> = Vec::new();
    let mut renderless: Vec<String> = Vec::new();
    for item in &mut block.items {
        let ImplItem::Fn(function) = item else { continue };
        let mut kept = Vec::new();
        for attribute in function.attrs.drain(..) {
            if attribute.path().is_ident("on") {
                match attribute.parse_args::<LitStr>() {
                    Ok(event) => listeners.push((event, camel(&function.sig.ident.to_string()))),
                    Err(error) => return error.to_compile_error().into(),
                }
            } else if attribute.path().is_ident("renderless") {
                renderless.push(camel(&function.sig.ident.to_string()));
            } else {
                kept.push(attribute);
            }
        }
        function.attrs = kept;
    }

    // Events that only make the component render again. PHP: a class-level `#[On('event')]`.
    listeners.extend(refresh_on.into_iter().map(|event| (event, "$refresh".to_owned())));

    let loading = quote! {
        const LAZY: bool = #lazy;
        const DEFER: bool = #defer;
        const MODELABLE: &'static [&'static str] = &[#(#modelable),*];
    };
    match expand(&block, name, &locked, &reactive, &listeners, &renderless, url.as_ref(), pagination, &loading) {
        Ok(tokens) => tokens.into(),
        Err(error) => {
            let error = error.to_compile_error();
            quote!(#block #error).into()
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn expand(
    block: &ItemImpl,
    name: Option<LitStr>,
    locked: &[LitStr],
    reactive: &[LitStr],
    listeners: &[(LitStr, String)],
    renderless: &[String],
    url: Option<&syn::ExprArray>,
    pagination: bool,
    loading: &Tokens,
) -> syn::Result<Tokens> {
    if let Some((_, path, _)) = &block.trait_ {
        return Err(syn::Error::new_spanned(path, "`#[livewire::component]` goes on an inherent `impl` block"));
    }
    let ty = &block.self_ty;
    let (impl_generics, _, where_clause) = block.generics.split_for_impl();
    let name = match name {
        Some(name) => name,
        None => LitStr::new(&kebab(&type_name(ty)?), proc_macro2::Span::call_site()),
    };

    let functions: Vec<&ImplItemFn> = block
        .items
        .iter()
        .filter_map(|item| match item {
            ImplItem::Fn(function) if function.sig.receiver().is_some() => Some(function),
            _ => None,
        })
        .collect();
    let named = |wanted: &str| functions.iter().copied().find(|function| function.sig.ident == wanted);

    // Lifecycle hooks without arguments.
    // `hydrate_<property>` and `dehydrate_<property>` run with `hydrate` and `dehydrate`.
    let hooks = HOOKS.iter().filter_map(|hook| {
        let prefix = format!("{hook}_");
        let mut calls: Vec<Tokens> = named(hook).map(|function| invoke(function, &[])).into_iter().collect();
        if matches!(*hook, "hydrate" | "dehydrate") {
            calls.extend(
                functions.iter().filter(|function| function.sig.ident.to_string().starts_with(&prefix)).map(|function| invoke(function, &[])),
            );
        }
        if calls.is_empty() {
            return None;
        }
        let hook = format_ident!("{hook}");
        Some(quote! {
            async fn #hook(&mut self) -> ::livewire::__private::Result<()> {
                #(#calls)*
                ::core::result::Result::Ok(())
            }
        })
    });

    // `updating` and `updated`, for every property and for single ones (`updated_count`).
    let update_hooks = ["updating", "updated"].into_iter().filter_map(|kind| {
        let general = named(kind).map(|function| invoke(function, &[quote!(path), quote!(value)]));
        let prefix = format!("{kind}_");
        let specific: Vec<Tokens> = functions
            .iter()
            .filter_map(|function| {
                let property = function.sig.ident.to_string().strip_prefix(&prefix)?.to_owned();
                let call = invoke(function, &[quote!(value), quote!(__key)]);
                Some(quote! {
                    if let ::core::option::Option::Some(__key) = ::livewire::__private::hook_key(path, #property) {
                        #call
                    }
                })
            })
            .collect();
        if general.is_none() && specific.is_empty() {
            return None;
        }
        let kind = format_ident!("{kind}");
        Some(quote! {
            async fn #kind(&mut self, path: &str, value: &::livewire::__private::Value) -> ::livewire::__private::Result<()> {
                #general
                #(#specific)*
                ::core::result::Result::Ok(())
            }
        })
    });

    let render = named("render")
        .ok_or_else(|| syn::Error::new_spanned(ty, "a Livewire component needs a `render` method"))?;
    let render = {
        let arguments = if render.sig.inputs.len() > 1 { vec![quote!(context)] } else { Vec::new() };
        let ident = &render.sig.ident;
        let call = quote!(Self::#ident(self, #(#arguments),*));
        let call = if render.sig.asyncness.is_some() { quote!(#call.await) } else { call };
        let call = if returns_result(render) { call } else { quote!(::core::result::Result::Ok(#call)) };
        quote! {
            async fn render(&self, context: &::livewire::Context<'_>) -> ::livewire::__private::Result<::livewire::__private::Html> {
                let _ = context;
                #call
            }
        }
    };

    // Public methods that are not hooks are what the browser may call.
    let methods = functions
        .iter()
        .filter(|function| {
            let name = function.sig.ident.to_string();
            let listens = listeners.iter().any(|(_, method)| *method == camel(&name));
            (matches!(function.vis, Visibility::Public(_)) || listens) && !is_hook(&name)
        })
        .map(|function| {
            let ident = &function.sig.ident;
            let method = camel(&ident.to_string());
            let mut position = 0usize;
            let arguments: Vec<Tokens> = function
                .sig
                .inputs
                .iter()
                .skip(1)
                .map(|argument| {
                    let FnArg::Typed(argument) = argument else { unreachable!() };
                    if is_effects(&argument.ty) {
                        quote!(effects)
                    } else {
                        let index = position;
                        position += 1;
                        quote!(::livewire::__private::param(params, #index, #method)?)
                    }
                })
                .collect();
            let call = quote!(Self::#ident(self, #(#arguments),*));
            let call = if function.sig.asyncness.is_some() { quote!(#call.await) } else { call };
            let call = if returns_result(function) { quote!(#call?) } else { call };
            // A method that returns a `Redirect` redirects, as a handler would.
            let finish = if returns_redirect(function) {
                quote!(::livewire::__private::redirect(__returned))
            } else {
                quote!(::livewire::__private::returned(__returned))
            };
            quote! {
                #method => {
                    let __returned = #call;
                    #finish
                }
            }
        });

    // The names of each callable method's arguments, for events with named parameters.
    let parameters = functions
        .iter()
        .filter(|function| {
            let name = function.sig.ident.to_string();
            let listens = listeners.iter().any(|(_, method)| *method == camel(&name));
            (matches!(function.vis, Visibility::Public(_)) || listens) && !is_hook(&name)
        })
        .map(|function| {
            let method = camel(&function.sig.ident.to_string());
            let names: Vec<String> = function
                .sig
                .inputs
                .iter()
                .skip(1)
                .filter_map(|argument| {
                    let FnArg::Typed(argument) = argument else { return None };
                    if is_effects(&argument.ty) {
                        return None;
                    }
                    match &*argument.pat {
                        syn::Pat::Ident(pattern) => Some(camel(pattern.ident.to_string().trim_start_matches('_'))),
                        _ => Some(String::new()),
                    }
                })
                .collect();
            quote!((#method, &[#(#names),*]))
        });

    // A paginated component also keeps its page in the URL, with a history entry per page.
    let page_url = pagination.then(|| quote!(::livewire::Url::new("paginators.page").alias("page").history()));
    let url = (url.is_some() || pagination).then(|| {
        let elements = url.into_iter().flat_map(|url| url.elems.iter());
        let page_url = page_url.iter();
        quote!(const URL: &'static [::livewire::Url] = &[#(#elements,)* #(#page_url),*];)
    });
    // What the browser calls to change page. The page numbers live in the `paginators` field.
    let pagination_methods = pagination.then(|| {
        quote! {
            "nextPage" => {
                self.paginators.next_page(&::livewire::pagination::page_name(params.first()));
                ::core::result::Result::Ok(::livewire::__private::Value::Null)
            }
            "previousPage" => {
                self.paginators.previous_page(&::livewire::pagination::page_name(params.first()));
                ::core::result::Result::Ok(::livewire::__private::Value::Null)
            }
            "gotoPage" | "setPage" => {
                let page = ::livewire::pagination::page_number(params.first().unwrap_or(&::livewire::__private::Value::Null));
                self.paginators.set_page(page, &::livewire::pagination::page_name(params.get(1)));
                ::core::result::Result::Ok(::livewire::__private::Value::Null)
            }
            "resetPage" => {
                self.paginators.reset_page(&::livewire::pagination::page_name(params.first()));
                ::core::result::Result::Ok(::livewire::__private::Value::Null)
            }
        }
    });
    let exception = named("exception").map(|function| {
        let ident = &function.sig.ident;
        let call = quote!(Self::#ident(self, error));
        let call = if function.sig.asyncness.is_some() { quote!(#call.await) } else { call };
        quote! {
            async fn exception(&mut self, error: &::livewire::__private::Error) -> bool {
                #call
            }
        }
    });
    let placeholder = named("placeholder").map(|function| {
        let ident = &function.sig.ident;
        quote! {
            fn placeholder(&self) -> ::livewire::__private::Html {
                Self::#ident(self)
            }
        }
    });
    let rules = named("rules").map(|function| {
        let ident = &function.sig.ident;
        quote! {
            fn rules(&self) -> ::livewire::Rules {
                Self::#ident(self)
            }
        }
    });
    let listener_events = listeners.iter().map(|(event, _)| event);
    let listener_methods = listeners.iter().map(|(_, method)| method);

    Ok(quote! {
        #block

        impl #impl_generics ::livewire::Component for #ty #where_clause {
            const NAME: &'static str = #name;
            const LOCKED: &'static [&'static str] = &[#(#locked),*];
            const PARAMETERS: &'static [(&'static str, &'static [&'static str])] = &[#(#parameters),*];
            const REACTIVE: &'static [&'static str] = &[#(#reactive),*];
            #loading
            const RENDERLESS: &'static [&'static str] = &[#(#renderless),*];
            #url
            #exception
            #rules
            #placeholder
            const LISTENERS: &'static [(&'static str, &'static str)] = &[#((#listener_events, #listener_methods)),*];

            #(#hooks)*
            #(#update_hooks)*
            #render

            async fn call(
                &mut self,
                method: &str,
                params: &[::livewire::__private::Value],
                effects: &mut ::livewire::Effects,
            ) -> ::livewire::__private::Result<::livewire::__private::Value> {
                let _ = (&params, &effects);
                match method {
                    #(#methods)*
                    #pagination_methods
                    _ => ::core::result::Result::Err(::livewire::unknown_method(<Self as ::livewire::Component>::NAME, method)),
                }
            }
        }
    })
}

/// A call to one of the user's hooks. Its arguments are filled in order from `arguments`, as
/// many as it declares; an `Effects` argument anywhere gets the request's effects.
fn invoke(function: &ImplItemFn, arguments: &[Tokens]) -> Tokens {
    let ident = &function.sig.ident;
    let mut positional = arguments.iter();
    let passed: Vec<Tokens> = function
        .sig
        .inputs
        .iter()
        .skip(1)
        .filter_map(|argument| {
            let FnArg::Typed(argument) = argument else { return None };
            if is_effects(&argument.ty) { Some(quote!(&mut ::livewire::effects())) } else { positional.next().cloned() }
        })
        .collect();
    let call = quote!(Self::#ident(self, #(#passed),*));
    let call = if function.sig.asyncness.is_some() { quote!(#call.await) } else { call };

    if returns_result(function) { quote!(#call?;) } else { quote!(#call;) }
}

fn is_hook(name: &str) -> bool {
    HOOKS.contains(&name)
        || matches!(name, "render" | "updating" | "updated" | "exception" | "rules" | "placeholder")
        || ["updating_", "updated_", "hydrate_", "dehydrate_"].iter().any(|prefix| name.starts_with(prefix))
}

fn returns_result(function: &ImplItemFn) -> bool {
    let ReturnType::Type(_, ty) = &function.sig.output else { return false };
    let Type::Path(path) = &**ty else { return false };

    path.path.segments.last().is_some_and(|segment| segment.ident == "Result")
}

/// Whether a method returns `Redirect` or a `Result` of one.
fn returns_redirect(function: &ImplItemFn) -> bool {
    let ReturnType::Type(_, ty) = &function.sig.output else { return false };
    let Type::Path(path) = &**ty else { return false };
    let Some(last) = path.path.segments.last() else { return false };
    if last.ident == "Redirect" {
        return true;
    }
    let syn::PathArguments::AngleBracketed(arguments) = &last.arguments else { return false };

    arguments.args.iter().any(|argument| {
        matches!(argument, syn::GenericArgument::Type(Type::Path(inner))
            if inner.path.segments.last().is_some_and(|segment| segment.ident == "Redirect"))
    })
}

fn is_effects(ty: &Type) -> bool {
    let Type::Reference(reference) = ty else { return false };
    let Type::Path(path) = &*reference.elem else { return false };

    path.path.segments.last().is_some_and(|segment| segment.ident == "Effects")
}

fn type_name(ty: &Type) -> syn::Result<String> {
    match ty {
        Type::Path(path) => Ok(path.path.segments.last().expect("a type path has a segment").ident.to_string()),
        other => Err(syn::Error::new_spanned(other, "expected a named type")),
    }
}

/// `TextInputHost` → `text-input-host`.
fn kebab(name: &str) -> String {
    let mut kebab = String::new();
    for (index, character) in name.chars().enumerate() {
        if character.is_uppercase() && index > 0 {
            kebab.push('-');
        }
        kebab.extend(character.to_lowercase());
    }
    kebab
}

/// `increment_by` → `incrementBy`, the name the browser calls the method by.
fn camel(name: &str) -> String {
    let mut camel = String::new();
    let mut upper = false;
    for character in name.chars() {
        if character == '_' {
            upper = true;
        } else if upper {
            camel.extend(character.to_uppercase());
            upper = false;
        } else {
            camel.push(character);
        }
    }
    camel
}
