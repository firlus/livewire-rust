//! A Livewire 4 server for Laravel Rust.
//!
//! The browser side is Livewire's own JavaScript, unchanged. This crate implements the server
//! half of its wire protocol: it renders components, signs their state into snapshots, and
//! answers the client's update requests.
//!
//! Register the provider with the application's components, then mount them from a handler:
//!
//! ```ignore
//! Application::configure().with_providers(|providers| {
//!     providers.add(LivewireServiceProvider::new().component::<Counter>());
//! })
//!
//! pub async fn show() -> laravel::Result<View> {
//!     Ok(view("counter", data! { counter => livewire::mount(Counter::default()).await?, scripts => livewire::scripts()? }))
//! }
//! ```

mod component;
mod config;
mod effects;
mod guard;
mod nested;
pub mod pagination;
mod props;
#[doc(hidden)]
pub mod __private;
mod session;
mod snapshot;
pub mod uploads;
mod url;
mod validation;
pub mod testing;

use std::collections::HashMap;
use std::sync::Arc;

use laravel::container::{Registrar, resolve};
use laravel::foundation::ServiceProvider;
use laravel::http::Json;
use laravel::view::Html;
use laravel::{Result, abort_with};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::component::{AnyComponent, ValidationFailed, from_state, set_path};
pub use crate::component::{Component, Context, Errors, unknown_method};
pub use crate::config::LivewireConfig;
pub use crate::effects::{Effects, effects};
pub use crate::guard::{
    CannotUpdateLockedProperty, CorruptComponentPayload, MethodNotFound, PathTooDeep, PayloadTooLarge, TooManyCalls,
    TooManyComponents, TooManyInvalidRequests,
};
pub use crate::pagination::Paginators;
pub use crate::props::{all, except, fill, only, pull, pull_all, reset, reset_all, reset_except};
pub use crate::session::session;
pub use crate::snapshot::{Snapshot, dehydrate, hydrate};
pub use crate::uploads::TemporaryUpload;
pub use crate::url::{Url, parse_query};
pub use crate::validation::{
    Failures, IntoRules, MissingRules, Rule, Rules, validate, validate_only, validate_only_with, validate_with,
};
/// Implements [`Component`] from an inherent `impl` block.
///
/// The block's `render` method renders the component. Methods named after lifecycle hooks
/// (`boot`, `mount`, `hydrate`, `booted`, `updating`, `updated`, `updating_<property>`,
/// `updated_<property>`, `rendering`, `rendered`, `dehydrate`) become those hooks. Every other
/// `pub` method can be called from the browser under its camel-case name, with its arguments
/// read from the call's parameters; an `&mut Effects` argument gets the request's effects.
/// Methods that are not `pub` can't be called from the browser.
///
/// Methods may be `async` and may return a value or a `laravel::Result` of one.
///
/// ```ignore
/// #[livewire::component(name = "counter", locked = ["id"])]
/// impl Counter {
///     fn render(&self) -> Html {
///         Html::raw(format!("<div>{}</div>", self.count))
///     }
///
///     pub fn increment(&mut self, by: Option<i64>) {
///         self.count += by.unwrap_or(1);
///     }
/// }
/// ```
pub use livewire_rust_macros::component;

/// The deepest property path accepted whatever the configuration says.
const HARD_MAX_NESTING_DEPTH: usize = 64;

/// Where the client posts updates. Any path works: the client reads it from the script tag.
pub const UPDATE_URI: &str = "/livewire/update";

type Hydrator = fn(Map<String, Value>) -> Result<Box<dyn AnyComponent>>;

/// Adds Livewire to an application: its components, the update endpoint, and the client script.
#[derive(Default)]
pub struct LivewireServiceProvider {
    components: HashMap<&'static str, Hydrator>,
}

impl LivewireServiceProvider {
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes a component available to the browser under its [`Component::NAME`].
    ///
    /// # Panics
    ///
    /// Panics when two components share a name.
    #[must_use]
    pub fn component<C: Component>(mut self) -> Self {
        let hydrator: Hydrator = |state| Ok(Box::new(from_state::<C>(state)?));
        assert!(
            self.components.insert(C::NAME, hydrator).is_none(),
            "two Livewire components are named `{}`",
            C::NAME
        );
        self
    }
}

impl ServiceProvider for LivewireServiceProvider {
    fn config(&self, config: &mut laravel::config::Config, _: &laravel::config::Env) {
        config.set(LivewireConfig::default());
    }

    fn register(&self, app: &mut Registrar) {
        let components = Arc::new(self.components.clone());

        app.singleton(move |app| {
            let components = Arc::clone(&components);

            async move {
                let key = app.config().app.key.clone().ok_or_else(|| {
                    abort_with(500, "Livewire signs component state with the application key; set `APP_KEY`.")
                })?;

                Ok(Livewire {
                    key: key.into_bytes(),
                    components,
                    config: app.config().section::<LivewireConfig>().clone(),
                    debug: app.config().app.debug,
                    checksum_failures: guard::ChecksumFailures::default(),
                })
            }
        });

        app.middleware().web(|web| {
            web.append(session::share_session);
        });
        app.routing().assets("livewire", laravel::embed!("public"));
        app.routing().web(|route| {
            route.post(UPDATE_URI, update);
            route.post(uploads::UPLOAD_URI, uploads::upload);
            route.get(&format!("{}/{{filename}}", uploads::PREVIEW_URI), uploads::preview);
        });
    }
}

/// The application's Livewire service: the registered components and the key that signs snapshots.
pub struct Livewire {
    key: Vec<u8>,
    components: Arc<HashMap<&'static str, Hydrator>>,
    config: LivewireConfig,
    debug: bool,
    checksum_failures: guard::ChecksumFailures,
}

/// How to mount a component.
pub(crate) struct Mount {
    /// The page's query string, for URL-tracked properties.
    pub(crate) query: Map<String, Value>,
    /// The key that tells the component apart from its siblings, when it is a child.
    pub(crate) key: Option<String>,
    pub(crate) loading: nested::Loading,
}

impl Default for Mount {
    fn default() -> Self {
        Self { query: Map::new(), key: None, loading: nested::Loading::Now }
    }
}

/// A component rendered for the first time.
pub(crate) struct Mounted {
    pub(crate) snapshot: Snapshot,
    pub(crate) html: String,
    pub(crate) effects: Value,
    pub(crate) errors: Errors,
    pub(crate) failed_rules: std::collections::BTreeMap<String, Vec<String>>,
}

/// What one component sends back to the browser after an update.
#[derive(Debug, Clone)]
pub struct Updated {
    pub snapshot: Snapshot,
    /// The encoded snapshot, as the client stores it.
    pub encoded: String,
    /// The component's HTML, unless a method skipped rendering.
    pub html: Option<String>,
    /// The effects sent to the browser: `returns`, and `html`, `dispatches` and custom effects
    /// when there are any.
    pub effects: Value,
    /// The return value of each call, in order.
    pub returns: Vec<Value>,
    /// The validation errors the component holds after the update.
    pub errors: Errors,
    /// Whether the component's `render` was left out of this request.
    pub render_skipped: bool,
    /// The names of the rules each property broke, when a validation failed in this request.
    pub failed_rules: std::collections::BTreeMap<String, Vec<String>>,
}

/// One method call requested by the browser.
#[derive(Debug, Clone, Deserialize)]
pub struct Call {
    pub method: String,
    #[serde(default)]
    pub params: Vec<Value>,
    /// What the client says about the call, such as `{"renderless": true}` for
    /// `wire:click.renderless`.
    #[serde(default)]
    pub metadata: Map<String, Value>,
}

impl Call {
    pub fn new(method: impl Into<String>, params: impl IntoIterator<Item = Value>) -> Self {
        Self { method: method.into(), params: params.into_iter().collect(), metadata: Map::new() }
    }

    /// Marks the call as one that needs no re-render. HTML: `wire:click.renderless`.
    #[must_use]
    pub fn renderless(mut self) -> Self {
        self.metadata.insert("renderless".into(), Value::Bool(true));
        self
    }
}

impl Livewire {
    /// Renders a component for the first time, with the attributes the client boots from.
    pub(crate) async fn mount<C: Component>(&self, mut component: C, options: Mount) -> Result<Mounted> {
        let id = laravel::str::random(20);
        let effects = Effects::new(&id, Errors::new());
        effects.lock().render_on_redirect = self.config.render_on_redirect;
        let nested = nested::Nested::new(self, None);
        let lazy = options.loading != nested::Loading::Now;

        let html = uploads::with_key(&self.key, effects.scope(async {
                if lazy {
                    // A component that loads later only shows its placeholder for now; `mount`
                    // and the first render wait for the client to ask.
                    return Ok(component.placeholder().to_string());
                }

                component.boot().await?;
                read_url_properties(&mut component, &options.query)?;
                Component::mount(&mut component).await?;
                component.booted().await?;

                // `mount` may redirect or skip the first render; the page then gets an empty
                // element for the client to attach to.
                let html = if effects.lock().skip_render {
                    "<div></div>".to_owned()
                } else {
                    component.rendering().await?;
                    let errors = effects.errors();
                    let context = Context { id: &id, errors: &errors, nested: Some(&nested) };
                    let html = Component::render(&component, &context).await?.to_string();
                    component.rendered().await?;
                    html
                };
                component.dehydrate().await?;

                Ok::<_, laravel::Error>(html)
            }))
            .await?;

        let state = uploads::with_key_sync(&self.key, || AnyComponent::state(&component))?;
        let mut snapshot = Snapshot::new(&id, C::NAME, &state);
        snapshot.memo.insert("children".into(), nested.for_memo(true));
        // The snapshot remembers where it was rendered, so it can't be replayed against
        // another site that happens to share this application.
        if let Some((origin, path)) = session::place() {
            snapshot.memo.insert("origin".into(), Value::String(origin));
            snapshot.memo.insert("path".into(), Value::String(path.trim_start_matches('/').to_owned()));
        }
        let mut sent = Map::new();
        if lazy {
            snapshot.memo.insert("lazyLoaded".into(), Value::Bool(false));
            snapshot.memo.insert("lazyIsolated".into(), Value::Bool(true));
        } else {
            if !C::URL.is_empty() {
                let tracked: Map<String, Value> = C::URL.iter().map(|url| (url.property.to_owned(), url.effect())).collect();
                sent.insert("url".into(), Value::Object(tracked));
            }
            if !C::LISTENERS.is_empty() {
                let mut events: Vec<String> =
                    component::resolved_listeners(&component).into_iter().map(|(event, _)| event).collect();
                events.dedup();
                sent.insert("listeners".into(), json!(events));
            }
        }
        {
            let mut inner = effects.lock();
            let about_own = about_properties(&inner.errors, &snapshot.state());
            snapshot.memo.insert("errors".into(), errors_for_memo(&about_own));
            sent.extend(std::mem::take(&mut inner.extra));
            if !inner.dispatches.is_empty() {
                sent.insert("dispatches".into(), Value::Array(std::mem::take(&mut inner.dispatches)));
            }
        }
        let sent = Value::Object(sent);

        let encoded = snapshot.encode(&self.key);
        let effects_attribute = sent.to_string();
        let mut attributes = vec![
            ("wire:snapshot", encoded.as_str()),
            ("wire:effects", effects_attribute.as_str()),
            ("wire:id", id.as_str()),
            ("wire:name", C::NAME),
        ];
        if let Some(key) = &options.key {
            attributes.push(("wire:key", key));
        }
        match options.loading {
            nested::Loading::Now => {}
            nested::Loading::Lazy => attributes.push(("x-intersect", "$wire.__lazyLoad()")),
            nested::Loading::Deferred => attributes.push(("x-init", "$wire.__lazyLoad()")),
        }
        let html = with_root_attributes(&html, &attributes)?;

        let mut inner = effects.lock();
        Ok(Mounted {
            snapshot,
            html,
            effects: sent,
            errors: std::mem::take(&mut inner.errors),
            failed_rules: std::mem::take(&mut inner.failed_rules),
        })
    }

    /// Applies property updates and method calls to the component a snapshot describes.
    pub(crate) async fn update(
        &self,
        encoded: &str,
        updates: &Map<String, Value>,
        calls: &[Call],
    ) -> Result<Updated> {
        let snapshot = self.decode(encoded)?;
        let name = snapshot.name().to_owned();
        let hydrate = *self
            .components
            .get(name.as_str())
            .ok_or_else(|| abort_with(404, format!("No Livewire component is registered as `{name}`.")))?;

        self.update_with(snapshot, hydrate, updates, calls).await
    }

    /// As [`update`](Self::update), for a component type known to the caller. Tests use it so
    /// their components need not be registered.
    pub(crate) async fn update_as<C: Component>(
        &self,
        encoded: &str,
        updates: &Map<String, Value>,
        calls: &[Call],
    ) -> Result<Updated> {
        let snapshot = self.decode(encoded)?;
        if snapshot.name() != C::NAME {
            return Err(abort_with(422, format!("The snapshot belongs to `{}`, not `{}`.", snapshot.name(), C::NAME)));
        }

        self.update_with(snapshot, |state| Ok(Box::new(from_state::<C>(state)?)), updates, calls).await
    }

    /// Verifies and parses a snapshot.
    fn decode(&self, encoded: &str) -> Result<Snapshot> {
        Snapshot::decode(encoded, &self.key).map_err(|_| self.refuse(419, CorruptComponentPayload {}))
    }

    /// The error for a request that only a broken or hostile client sends. In debug mode it is
    /// reported, because there it usually means a bug in the application.
    fn refuse(&self, status: u16, error: impl std::error::Error + Clone + Send + Sync + 'static) -> laravel::Error {
        if self.debug {
            // The framework reports server errors only, so the report carries a 500 while the
            // client still gets `status`.
            laravel::report(laravel::Error::new(500, error.clone()));
        }
        laravel::Error::new(status, error)
    }

    async fn update_with(
        &self,
        snapshot: Snapshot,
        hydrate: Hydrator,
        updates: &Map<String, Value>,
        calls: &[Call],
    ) -> Result<Updated> {
        uploads::with_key(&self.key, self.update_component(snapshot, hydrate, updates, calls)).await
    }

    async fn update_component(
        &self,
        snapshot: Snapshot,
        hydrate: Hydrator,
        updates: &Map<String, Value>,
        calls: &[Call],
    ) -> Result<Updated> {
        let name = snapshot.name().to_owned();
        if let (Some(rendered_on), Some((origin, _))) = (snapshot.memo.get("origin").and_then(Value::as_str), session::place())
            && rendered_on != origin
        {
            return Err(abort_with(404, "The component was rendered on another origin."));
        }
        if let Some(max) = self.config.max_calls
            && calls.len() > max
        {
            return Err(laravel::Error::new(422, TooManyCalls { count: calls.len(), max }));
        }

        let mut component = hydrate(snapshot.state())?;
        let id = snapshot.id().to_owned();
        let effects = Effects::new(&id, errors_in(&snapshot.memo));
        effects.lock().render_on_redirect = self.config.render_on_redirect;
        let nested = nested::Nested::new(self, Some(&snapshot.memo));
        // A lazy component that has not loaded yet has not been mounted either.
        let mut waiting_to_load = snapshot.memo.get("lazyLoaded") == Some(&Value::Bool(false));

        // A parent rendered earlier in this request may have passed new values for the
        // properties it keeps up to date. They are set before any hook runs.
        let mut passed = Vec::new();
        if let Some(from_parent) = nested::passed_to(&id) {
            let mut state = component.state()?;
            for property in component.reactive() {
                if let Some(new) = from_parent.get(*property)
                    && state.get(*property) != Some(new)
                {
                    let old = state.insert((*property).to_owned(), new.clone()).unwrap_or(Value::Null);
                    passed.push(((*property).to_owned(), old, new.clone()));
                }
            }
            if !passed.is_empty() {
                component.replace(state)?;
            }
        }

        let (html, returns) = effects
            .scope(async {
                component.boot().await?;
                if !waiting_to_load {
                    component.hydrate().await?;
                }
                component.booted().await?;

                // `updating` sees the value the property had, `updated` the one it has now.
                for (property, old, new) in &passed {
                    let mut state = component.state()?;
                    state.insert(property.clone(), old.clone());
                    component.replace(state)?;
                    component.updating(property, new).await?;
                    // The hook may have changed the component, so start from its state again.
                    let mut state = component.state()?;
                    state.insert(property.clone(), new.clone());
                    component.replace(state)?;
                    component.updated(property, new).await?;
                }

                for (path, value) in updates {
                    match self.apply_update(&mut *component, path, value).await {
                        // A hook may validate what was typed; its errors are part of the answer.
                        Err(error) if error.is::<ValidationFailed>() => {}
                        outcome => outcome?,
                    }
                }

                let mut returns = Vec::with_capacity(calls.len());
                let mut renderless = !calls.is_empty();
                for call in calls {
                    let mut handle = effects.clone();
                    renderless &= call.method == "_startUpload"
                        || call.metadata.get("renderless") == Some(&Value::Bool(true))
                        || is_renderless(&*component, &call.method, &call.params);
                    let outcome = match call.method.as_str() {
                        "$refresh" | "$commit" => Ok(Value::Null),
                        "$set" => {
                            let [Value::String(path), value] = call.params.as_slice() else {
                                return Err(abort_with(422, "`$set` takes a property path and a value."));
                            };
                            self.apply_update(&mut *component, path, value).await.map(|()| Value::Null)
                        }
                        "__dispatch" => dispatch_to_listener(&mut *component, &call.params, &mut handle).await,
                        "_startUpload" => {
                            // The browser asks where to send a file; the answer is an event
                            // only this component hears.
                            let name = call.params.first().cloned().unwrap_or(Value::Null);
                            let url = uploads::signed_url(&self.key, uploads::UPLOAD_URI);
                            handle.dispatch_self("upload:generatedSignedUrl", json!({ "name": name, "url": url }));
                            Ok(Value::Null)
                        }
                        "_finishUpload" => self.finish_upload(&mut *component, &call.params, &handle).await,
                        "_uploadErrored" => upload_errored(&call.params, &handle),
                        "_removeUpload" => self.remove_upload(&mut *component, &call.params, &handle).await,
                        "__lazyLoad" => {
                            // The first call mounts the component; a repeated one changes nothing.
                            if waiting_to_load {
                                waiting_to_load = false;
                                component.mount().await?;
                            }
                            Ok(Value::Null)
                        }
                        method if method.starts_with('$') || method.starts_with("__") => {
                            return Err(abort_with(404, format!("`{method}` is not supported yet.")));
                        }
                        method => component.call(method, &call.params, &mut handle).await,
                    };
                    match outcome {
                        Ok(returned) => returns.push(returned),
                        Err(error) if error.is::<ValidationFailed>() => break,
                        Err(error) if error.is::<MethodNotFound>() => {
                            // Which methods exist is nobody's business outside debug mode.
                            return Err(if self.debug { self.refuse(404, MethodNotFound::of(&error)) } else { laravel::abort(419) });
                        }
                        // The component may deal with a failed method itself.
                        Err(error) if component.exception(&error).await => returns.push(Value::Null),
                        Err(error) => return Err(error),
                    }
                }
                if renderless {
                    effects.skip_render();
                }

                let skipped = effects.lock().skip_render;
                let replacement = effects.lock().replacement.take();
                let html = if let Some(replacement) = replacement {
                    Some(with_root_attributes(&replacement, &[("wire:id", &id), ("wire:name", &name)])?)
                } else if skipped {
                    None
                } else {
                    component.rendering().await?;
                    let errors = effects.errors();
                    let context = Context { id: &id, errors: &errors, nested: Some(&nested) };
                    let html = component.render(&context).await?.to_string();
                    component.rendered().await?;
                    Some(with_root_attributes(&html, &[("wire:id", &id), ("wire:name", &name)])?)
                };
                component.dehydrate().await?;

                Ok((html, returns))
            })
            .await?;

        let mut inner = effects.lock();
        let state = component.state()?;
        let mut next = Snapshot::new(&id, &name, &state);
        next.memo = snapshot.memo;
        next.memo.insert("errors".into(), errors_for_memo(&about_properties(&inner.errors, &state)));
        next.memo.insert("children".into(), nested.for_memo(html.is_some() && !inner.skip_render));
        if next.memo.contains_key("lazyLoaded") {
            next.memo.insert("lazyLoaded".into(), Value::Bool(!waiting_to_load));
        }

        let mut sent = Map::new();
        sent.insert("returns".into(), json!(returns));
        if let Some(html) = &html {
            sent.insert("html".into(), json!(html));
        }
        sent.extend(std::mem::take(&mut inner.extra));
        if !inner.dispatches.is_empty() {
            sent.insert("dispatches".into(), Value::Array(std::mem::take(&mut inner.dispatches)));
        }

        Ok(Updated {
            encoded: next.encode(&self.key),
            snapshot: next,
            html,
            effects: Value::Object(sent),
            returns,
            errors: std::mem::take(&mut inner.errors),
            render_skipped: inner.skip_render,
            failed_rules: std::mem::take(&mut inner.failed_rules),
        })
    }
}

/// Sets the component's URL-tracked properties from the query string it is mounted with.
fn read_url_properties<C: Component>(component: &mut C, query: &Map<String, Value>) -> Result<()> {
    for url in C::URL {
        let Some(parameter) = url::parameter(query, url.name()) else { continue };
        let state = AnyComponent::state(component)?;
        let current = url.property.split('.').try_fold(&Value::Object(state.clone()), |value, segment| value.get(segment)).cloned().unwrap_or(Value::Null);

        for candidate in url::candidates(parameter, &current) {
            let mut state = state.clone();
            if set_path(&mut state, url.property, candidate).is_ok() && component::apply_state(component, state).is_ok() {
                break;
            }
        }
    }

    Ok(())
}

/// The query string of the request being handled, parsed; empty outside a request.
fn current_query() -> Map<String, Value> {
    parse_query(&session::query())
}

/// Runs the method that listens for a browser event. The client sends `[event, params]`.
async fn dispatch_to_listener(component: &mut dyn AnyComponent, params: &[Value], effects: &mut Effects) -> Result<Value> {
    let [Value::String(event), arguments] = params else {
        return Err(abort_with(404, "`__dispatch` takes an event name and its parameters."));
    };
    let listeners = component.listeners();
    let Some((_, method)) = listeners.iter().find(|(name, _)| name == event) else {
        return Err(abort_with(404, format!("The component does not listen for `{event}`.")));
    };
    let arguments: Vec<Value> = match arguments {
        Value::Array(list) => list.clone(),
        // Named parameters go to the arguments of the same name; where the method's argument
        // names are not known, in the order sent.
        Value::Object(named) => match component.parameters(method) {
            Some(names) => names.iter().map(|name| named.get(*name).cloned().unwrap_or(Value::Null)).collect(),
            None => named.values().cloned().collect(),
        },
        Value::Null => Vec::new(),
        _ => return Err(abort_with(404, "Event parameters are a list or named values.")),
    };

    if *method == "$refresh" { Ok(Value::Null) } else { component.call(method, &arguments, effects).await }
}

impl Livewire {
    /// Changes one property as the browser asked, with the hooks around it.
    async fn apply_update(&self, component: &mut dyn AnyComponent, path: &str, value: &Value) -> Result<()> {
        // With the limit switched off there is still a ceiling: a path deep enough overflows
        // the stack when the value it builds is converted.
        let depth = path.split('.').count();
        let max = self.config.max_nesting_depth.unwrap_or(HARD_MAX_NESTING_DEPTH).min(HARD_MAX_NESTING_DEPTH);
        if depth > max {
            return Err(laravel::Error::new(422, PathTooDeep { depth, max }));
        }
        if let Some(property) = locked_property(component.locked(), path) {
            return Err(self.refuse(419, CannotUpdateLockedProperty { property: property.to_owned() }));
        }
        component.updating(path, value).await?;

        let state = component.state()?;
        let debug = self.debug;
        let attempt = |value: &Value| -> Result<Map<String, Value>> {
            let mut state = state.clone();
            // The client removes a list item or a key by setting it to this marker.
            if value == "__rm__" && path.contains('.') {
                props::remove_path(&mut state, path);
            } else {
                // Which properties exist is nobody's business outside debug mode.
                set_path(&mut state, path, value.clone()).map_err(|error| if debug { error } else { laravel::abort(419) })?;
            }
            Ok(state)
        };

        let outcome = match component.replace(attempt(value)?) {
            // An emptied input sends an empty string; for a property that is not text, that
            // means "no value".
            Err(_) if value == "" => component.replace(attempt(&Value::Null)?),
            outcome => outcome,
        };
        if let Err(error) = outcome {
            // A value of the wrong type can only come from a tampered request; say why only
            // in debug mode.
            return Err(if self.debug { error } else { laravel::abort(419) });
        }

        component.updated(path, value).await
    }
}

impl Livewire {
    /// The browser says its files are stored: the property takes signed references to them.
    /// The client sends the property's name, the signed file names, whether the input takes
    /// several files, and whether to add to the files already there.
    async fn finish_upload(&self, component: &mut dyn AnyComponent, params: &[Value], effects: &Effects) -> Result<Value> {
        let (Some(Value::String(name)), Some(Value::Array(signed))) = (params.first(), params.get(1)) else {
            return Err(abort_with(422, "`_finishUpload` takes a property name and the uploaded files."));
        };
        let multiple = params.get(2).and_then(Value::as_bool).unwrap_or(false);
        let append = params.get(3).and_then(Value::as_bool).unwrap_or(true);

        let mut filenames = Vec::with_capacity(signed.len());
        for signed in signed {
            let filename = signed.as_str().and_then(|signed| uploads::verify_filename(&self.key, signed));
            filenames.push(filename.ok_or_else(|| abort_with(403, "Invalid upload reference."))?);
        }
        let references: Vec<Value> =
            filenames.iter().map(|filename| json!(format!("livewire-file:{}", uploads::sign_filename(&self.key, filename)))).collect();
        effects.dispatch_self("upload:finished", json!({ "name": name, "tmpFilenames": filenames }));

        let current = component.state()?.get(name.split('.').next().unwrap_or(name)).cloned();
        let existing = match (&current, name.contains('.')) {
            (Some(Value::Array(existing)), false) => Some(existing.clone()),
            _ => None,
        };
        // A list property collects files; anything else holds the one file.
        let value = match existing {
            Some(mut existing) if append || !multiple => {
                existing.extend(references);
                Value::Array(existing)
            }
            _ if multiple => Value::Array(references),
            _ => references.into_iter().next().unwrap_or(Value::Null),
        };
        self.apply_update(component, name, &value).await?;

        Ok(Value::Null)
    }

    /// The browser removes one uploaded file from a property.
    async fn remove_upload(&self, component: &mut dyn AnyComponent, params: &[Value], effects: &Effects) -> Result<Value> {
        let (Some(Value::String(name)), Some(Value::String(filename))) = (params.first(), params.get(1)) else {
            return Err(abort_with(422, "`_removeUpload` takes a property name and a file name."));
        };
        let refers_to = |reference: &Value| {
            reference
                .as_str()
                .and_then(|reference| reference.strip_prefix("livewire-file:"))
                .and_then(|signed| uploads::verify_filename(&self.key, signed))
                .is_some_and(|stored| stored == *filename)
        };

        let value = match component.state()?.get(name) {
            Some(Value::Array(references)) if references.iter().any(&refers_to) => {
                Value::Array(references.iter().filter(|reference| !refers_to(reference)).cloned().collect())
            }
            Some(reference) if refers_to(reference) => Value::Null,
            _ => return Ok(Value::Null),
        };
        laravel::storage::delete(&format!("{}/{filename}", uploads::DIRECTORY)).await?;
        effects.dispatch_self("upload:removed", json!({ "name": name, "tmpFilename": filename }));
        self.apply_update(component, name, &value).await?;

        Ok(Value::Null)
    }
}

/// The browser reports that an upload failed. The upload endpoint's validation errors, which
/// are about `files`, become errors of the property.
fn upload_errored(params: &[Value], effects: &Effects) -> Result<Value> {
    let Some(Value::String(name)) = params.first() else {
        return Err(abort_with(422, "`_uploadErrored` takes a property name."));
    };
    let multiple = params.get(2).and_then(Value::as_bool).unwrap_or(false);
    effects.dispatch_self("upload:errored", json!({ "name": name }));

    let reported: Option<Errors> = params
        .get(1)
        .and_then(Value::as_str)
        .map(|errors| if multiple { errors.replace("files", name) } else { errors.replace("files.0", name) })
        .and_then(|errors| serde_json::from_str::<Value>(&errors).ok())
        .and_then(|errors| serde_json::from_value(errors.get("errors")?.clone()).ok());
    let errors = reported
        .filter(|errors| !errors.is_empty())
        .unwrap_or_else(|| Errors::from([(name.clone(), vec![format!("The {name} failed to upload.")])]));

    Err(effects.invalid(errors))
}

/// The locked entry that forbids setting `path`, if any. An entry forbids the property
/// itself, anything inside it, and anything that contains it.
fn locked_property<'a>(locked: &[&'a str], path: &str) -> Option<&'a str> {
    locked.iter().copied().find(|entry| {
        path == *entry
            || path.strip_prefix(entry).is_some_and(|rest| rest.starts_with('.'))
            || entry.strip_prefix(path).is_some_and(|rest| rest.starts_with('.'))
    })
}

/// Whether a call is to a method the component marked as needing no re-render.
fn is_renderless(component: &dyn AnyComponent, method: &str, params: &[Value]) -> bool {
    let method = match (method, params.first()) {
        // An event is as renderless as the method that listens for it.
        ("__dispatch", Some(Value::String(event))) => {
            component.listeners().iter().find(|(name, _)| name == event).map_or(method, |(_, listener)| *listener)
        }
        _ => method,
    };

    component.renderless().contains(&method)
}

/// Whether an error is the one [`Effects::invalid`] returns: a validation failure the browser
/// sees as errors on the page rather than as a failed request.
pub fn is_validation_failure(error: &laravel::Error) -> bool {
    error.is::<ValidationFailed>()
}

/// The error bag stored in a snapshot's memo. Like PHP, an empty bag is `[]`.
fn errors_in(memo: &Map<String, Value>) -> Errors {
    memo.get("errors").and_then(|errors| serde_json::from_value(errors.clone()).ok()).unwrap_or_default()
}

/// The errors that travel on to the next request: those about the component's own properties.
/// An error under any other key is shown once and then gone.
fn about_properties(errors: &Errors, state: &Map<String, Value>) -> Errors {
    errors
        .iter()
        .filter(|(path, _)| state.contains_key(path.split('.').next().unwrap_or(path)))
        .map(|(path, messages)| (path.clone(), messages.clone()))
        .collect()
}

fn errors_for_memo(errors: &Errors) -> Value {
    if errors.is_empty() { json!([]) } else { json!(errors) }
}

/// Renders a component into a page. Call it from a handler and pass the result to a view.
///
/// # Errors
///
/// Fails when the provider is not registered, the application has no key, the component's
/// `mount` fails, or its HTML has no root element.
pub async fn mount<C: Component>(component: C) -> Result<Html> {
    let livewire = resolve::<Livewire>().await?;
    let html = livewire.mount(component, Mount { query: current_query(), ..Mount::default() }).await?.html;

    Ok(Html::raw(html))
}

/// Renders a component as a handler's response: its HTML, or an HTTP redirect when its `mount`
/// redirected. Wrap the HTML in your page with [`mount`] instead when you build the page
/// yourself and `mount` never redirects.
///
/// # Errors
///
/// As [`mount`].
pub async fn response<C: Component>(component: C) -> Result<laravel::http::Response> {
    use laravel::http::IntoResponse as _;

    let livewire = resolve::<Livewire>().await?;
    let mounted = livewire.mount(component, Mount { query: current_query(), ..Mount::default() }).await?;

    Ok(match mounted.effects.get("redirect").and_then(Value::as_str) {
        Some(url) => laravel::http::Redirect::to(url).into_response(),
        None => Html::raw(mounted.html).into_response(),
    })
}

/// Renders a component that loads when it scrolls into view. Until then the page shows its
/// `placeholder`, and `mount` has not run. PHP: `<livewire:name lazy />`.
///
/// # Errors
///
/// As [`mount`].
pub async fn mount_lazy<C: Component>(component: C) -> Result<Html> {
    let livewire = resolve::<Livewire>().await?;
    let options = Mount { loading: nested::Loading::Lazy, ..Mount::default() };

    Ok(Html::raw(livewire.mount(component, options).await?.html))
}

/// Renders a component that loads right after the page has. PHP: `<livewire:name defer />`.
///
/// # Errors
///
/// As [`mount`].
pub async fn mount_deferred<C: Component>(component: C) -> Result<Html> {
    let livewire = resolve::<Livewire>().await?;
    let options = Mount { loading: nested::Loading::Deferred, ..Mount::default() };

    Ok(Html::raw(livewire.mount(component, options).await?.html))
}

/// The script tag that loads Livewire's client. Put it once at the end of the page's `<body>`.
///
/// # Errors
///
/// Fails outside a route of the `web` group, which is what starts the session the CSRF token
/// lives in.
pub fn scripts() -> Result<Html> {
    let token = laravel::session::csrf_token()?;

    Ok(Html::raw(format!(
        r#"<script src="/vendor/livewire/livewire.js" data-csrf="{}" data-update-uri="{UPDATE_URI}" data-module-url="/vendor/livewire" data-navigate-once="true"></script>"#,
        escape(&token)
    )))
}

/// One component's part of an update request, checked for shape.
struct ComponentUpdate {
    snapshot: String,
    updates: Map<String, Value>,
    calls: Vec<Call>,
}

/// Reads an update request's components. Anything but the exact shape the client sends is
/// `None`: a snapshot string, an updates map and a list of calls for each component, every
/// call with a method name and a list of parameters, and a snapshot that at least looks like
/// one.
fn components_of(payload: &Value) -> Option<Vec<ComponentUpdate>> {
    let components = payload.get("components")?.as_array().filter(|components| !components.is_empty())?;

    components
        .iter()
        .map(|component| {
            let snapshot = component.get("snapshot")?.as_str()?.to_owned();
            let updates = component.get("updates")?.as_object()?.clone();
            let calls = component
                .get("calls")?
                .as_array()?
                .iter()
                .map(|call| {
                    call.get("method")?.as_str()?;
                    call.get("params")?.as_array()?;
                    serde_json::from_value(call.clone()).ok()
                })
                .collect::<Option<Vec<Call>>>()?;

            let parsed: Value = serde_json::from_str(&snapshot).ok()?;
            parsed.get("data")?.as_object()?;
            parsed.get("checksum")?.as_str()?;
            parsed.get("memo")?.get("id")?.as_str()?;
            parsed.get("memo")?.get("name")?.as_str()?;

            Some(ComponentUpdate { snapshot, updates, calls })
        })
        .collect()
}

/// `POST /livewire/update`: the endpoint Livewire's client sends every interaction to.
///
/// The body is read as the client sent it, so the framework's trimming of form input does not
/// touch what the user typed.
pub async fn update(livewire: laravel::container::Inject<Livewire>, request: laravel::http::Request) -> Result<Json<Value>> {
    // Only Livewire's own client is answered; to anything else the endpoint does not exist.
    let json = request.header("content-type").is_some_and(|content_type| {
        let essence = content_type.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
        essence == "application/json" || essence.ends_with("+json")
    });
    if request.header("x-livewire").is_none() || !json {
        return Err(laravel::abort(404));
    }

    let window = std::time::Duration::from_secs(livewire.config.checksum_failure_decay_seconds);
    let address = request.ip();
    if livewire.checksum_failures.count(address, window) >= livewire.config.max_checksum_failures as usize {
        return Err(laravel::Error::new(429, TooManyInvalidRequests {}));
    }

    let body = request.content().map(|body| body.to_vec()).unwrap_or_default();
    if let Some(max) = livewire.config.max_payload_size
        && body.len() > max
    {
        return Err(laravel::Error::new(413, PayloadTooLarge { size: body.len(), max }));
    }
    let payload: Value = serde_json::from_slice(&body).map_err(|_| laravel::abort(404))?;
    let requested = components_of(&payload).ok_or_else(|| laravel::abort(404))?;
    if let Some(max) = livewire.config.max_components
        && requested.len() > max
    {
        return Err(laravel::Error::new(422, TooManyComponents { count: requested.len(), max }));
    }

    // Components are handled in the order sent, parents before their children, so a parent can
    // pass new values to a child later in the same request.
    nested::request(async {
        let mut components = Vec::with_capacity(requested.len());
        for component in &requested {
            let updated = match livewire.update(&component.snapshot, &component.updates, &component.calls).await {
                Ok(updated) => updated,
                Err(error) => {
                    if error.is::<CorruptComponentPayload>() {
                        livewire.checksum_failures.record(address);
                    }
                    return Err(error);
                }
            };
            components.push(json!({
                "snapshot": updated.encoded,
                "effects": updated.effects,
            }));
        }

        Ok(Json(json!({ "components": components, "assets": [] })))
    })
    .await
}

/// Adds attributes to the root element of a component's HTML.
fn with_root_attributes(html: &str, attributes: &[(&str, &str)]) -> Result<String> {
    let start = html.find('<').filter(|start| html[..*start].trim().is_empty());
    let tag_end = start.and_then(|start| {
        let name_length = html[start + 1..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').count();
        (name_length > 0).then_some(start + 1 + name_length)
    });
    let Some(tag_end) = tag_end else {
        return Err(abort_with(500, "A Livewire component's HTML must start with its root element."));
    };

    let mut output = String::with_capacity(html.len() + 256);
    output.push_str(&html[..tag_end]);
    for (name, value) in attributes {
        output.push_str(&format!(r#" {name}="{}""#, escape(value)));
    }
    output.push_str(&html[tag_end..]);

    Ok(output)
}

/// Escapes text for use in HTML content or a quoted attribute.
pub fn escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#039;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_go_on_the_root_element() {
        let html = with_root_attributes("\n  <div class=\"a\"><p>x</p></div>", &[("wire:id", "a\"b")]).unwrap();

        assert_eq!(html, "\n  <div wire:id=\"a&quot;b\" class=\"a\"><p>x</p></div>");
    }

    #[test]
    fn html_without_a_leading_root_element_is_rejected() {
        assert!(with_root_attributes("text <div></div>", &[]).is_err());
        assert!(with_root_attributes("", &[]).is_err());
    }
}
