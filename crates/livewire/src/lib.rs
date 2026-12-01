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
#[doc(hidden)]
pub mod __private;
mod session;
mod snapshot;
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
pub use crate::component::{Component, Context, Effects, Errors, unknown_method};
pub use crate::session::session;
pub use crate::snapshot::{Snapshot, dehydrate, hydrate};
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
    fn register(&self, app: &mut Registrar) {
        let components = Arc::new(self.components.clone());

        app.singleton(move |app| {
            let components = Arc::clone(&components);

            async move {
                let key = app.config().app.key.clone().ok_or_else(|| {
                    abort_with(500, "Livewire signs component state with the application key; set `APP_KEY`.")
                })?;

                Ok(Livewire { key: key.into_bytes(), components })
            }
        });

        app.middleware().web(|web| {
            web.append(session::share_session);
        });
        app.routing().assets("livewire", laravel::embed!("public"));
        app.routing().web(|route| {
            route.post(UPDATE_URI, update);
        });
    }
}

/// The application's Livewire service: the registered components and the key that signs snapshots.
pub struct Livewire {
    key: Vec<u8>,
    components: Arc<HashMap<&'static str, Hydrator>>,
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
}

/// One method call requested by the browser.
#[derive(Debug, Clone, Deserialize)]
pub struct Call {
    pub method: String,
    #[serde(default)]
    pub params: Vec<Value>,
}

impl Livewire {
    /// Renders a component for the first time, with the attributes the client boots from.
    pub(crate) async fn mount<C: Component>(&self, mut component: C) -> Result<(Snapshot, String)> {
        component.boot().await?;
        component.mount().await?;
        component.booted().await?;

        let id = laravel::str::random(20);
        let errors = Errors::new();
        component.rendering().await?;
        let html = Component::render(&component, &Context { id: &id, errors: &errors }).await?.to_string();
        component.rendered().await?;
        component.dehydrate().await?;

        let snapshot = Snapshot::new(&id, C::NAME, &AnyComponent::state(&component)?);
        let html = with_root_attributes(
            &html,
            &[
                ("wire:snapshot", &snapshot.encode(&self.key)),
                ("wire:effects", "{}"),
                ("wire:id", &id),
                ("wire:name", C::NAME),
            ],
        )?;

        Ok((snapshot, html))
    }

    /// Applies property updates and method calls to the component a snapshot describes.
    pub(crate) async fn update(
        &self,
        encoded: &str,
        updates: &Map<String, Value>,
        calls: &[Call],
    ) -> Result<Updated> {
        let snapshot = Snapshot::decode(encoded, &self.key)?;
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
        let snapshot = Snapshot::decode(encoded, &self.key)?;
        if snapshot.name() != C::NAME {
            return Err(abort_with(422, format!("The snapshot belongs to `{}`, not `{}`.", snapshot.name(), C::NAME)));
        }

        self.update_with(snapshot, |state| Ok(Box::new(from_state::<C>(state)?)), updates, calls).await
    }

    async fn update_with(
        &self,
        snapshot: Snapshot,
        hydrate: Hydrator,
        updates: &Map<String, Value>,
        calls: &[Call],
    ) -> Result<Updated> {
        let name = snapshot.name().to_owned();

        let mut component = hydrate(snapshot.state())?;
        component.boot().await?;
        component.hydrate().await?;
        component.booted().await?;

        for (path, value) in updates {
            apply_update(&mut *component, path, value).await?;
        }

        let mut effects = Effects {
            id: snapshot.id().to_owned(),
            errors: errors_in(&snapshot.memo),
            dispatches: Vec::new(),
            extra: Map::new(),
            skip_render: false,
        };
        let mut returns = Vec::with_capacity(calls.len());
        for call in calls {
            returns.push(match call.method.as_str() {
                "$refresh" | "$commit" => Value::Null,
                "$set" => {
                    let [Value::String(path), value] = call.params.as_slice() else {
                        return Err(abort_with(422, "`$set` takes a property path and a value."));
                    };
                    apply_update(&mut *component, path, value).await?;
                    Value::Null
                }
                method if method.starts_with('$') => {
                    return Err(abort_with(404, format!("`{method}` is not supported yet.")));
                }
                method => match component.call(method, &call.params, &mut effects).await {
                    Ok(returned) => returned,
                    Err(error) if error.is::<ValidationFailed>() => break,
                    Err(error) => return Err(error),
                },
            });
        }

        let id = snapshot.id().to_owned();
        let html = if effects.skip_render {
            None
        } else {
            component.rendering().await?;
            let context = Context { id: &id, errors: &effects.errors };
            let html = component.render(&context).await?.to_string();
            component.rendered().await?;
            Some(with_root_attributes(&html, &[("wire:id", &id), ("wire:name", &name)])?)
        };
        component.dehydrate().await?;

        let mut next = Snapshot::new(&id, &name, &component.state()?);
        next.memo = snapshot.memo;
        next.memo.insert("errors".into(), errors_for_memo(&effects.errors));

        let mut sent = Map::new();
        sent.insert("returns".into(), json!(returns));
        if let Some(html) = &html {
            sent.insert("html".into(), json!(html));
        }
        sent.extend(effects.extra);
        if !effects.dispatches.is_empty() {
            sent.insert("dispatches".into(), Value::Array(effects.dispatches));
        }

        Ok(Updated {
            encoded: next.encode(&self.key),
            snapshot: next,
            html,
            effects: Value::Object(sent),
            returns,
            errors: effects.errors,
        })
    }
}

/// Changes one property as the browser asked, with the hooks around it.
async fn apply_update(component: &mut dyn AnyComponent, path: &str, value: &Value) -> Result<()> {
    refuse_locked(component.locked(), path)?;
    component.updating(path, value).await?;

    let mut state = component.state()?;
    set_path(&mut state, path, value.clone())?;
    component.replace(state)?;

    component.updated(path, value).await
}

fn refuse_locked(locked: &[&str], path: &str) -> Result<()> {
    let property = path.split('.').next().unwrap_or(path);
    if locked.contains(&property) {
        return Err(abort_with(403, format!("The property `{property}` is locked and can't be set by the browser.")));
    }

    Ok(())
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
    let (_, html) = livewire.mount(component).await?;

    Ok(Html::raw(html))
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

#[derive(Debug, Deserialize)]
struct UpdateRequest {
    components: Vec<ComponentUpdate>,
}

#[derive(Debug, Deserialize)]
struct ComponentUpdate {
    snapshot: String,
    #[serde(default)]
    updates: Map<String, Value>,
    #[serde(default)]
    calls: Vec<Call>,
}

/// `POST /livewire/update`: the endpoint Livewire's client sends every interaction to.
pub async fn update(livewire: laravel::container::Inject<Livewire>, Json(request): Json<Value>) -> Result<Json<Value>> {
    let request: UpdateRequest = serde_json::from_value(request)
        .map_err(|error| abort_with(422, format!("The Livewire request is malformed: {error}")))?;

    let mut components = Vec::with_capacity(request.components.len());
    for component in &request.components {
        let updated = livewire.update(&component.snapshot, &component.updates, &component.calls).await?;
        components.push(json!({
            "snapshot": updated.encoded,
            "effects": updated.effects,
        }));
    }

    Ok(Json(json!({ "components": components, "assets": [] })))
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
