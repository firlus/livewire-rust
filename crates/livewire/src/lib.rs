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
pub use crate::config::{LivewireConfig, Paths};
pub use crate::effects::{Effects, effects};
pub use crate::guard::{
    S3DoesntSupportMultipleFileUploads,
    FileNotPreviewable,
    CannotMutateReactiveProp, MissingRouteParameters, ModelableRootHasWireModel,
    CannotUpdateLockedProperty, CorruptComponentPayload, MethodNotFound, PathTooDeep, PayloadTooLarge, TooManyCalls,
    TooManyComponents, TooManyInvalidRequests,
};
pub use crate::pagination::Paginators;
pub use crate::props::{all, except, fill, only, pull, pull_all, reset, reset_all, reset_except};
pub use crate::session::{RequestInfo, request, session};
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

/// Where the client posts updates unless the configuration says otherwise; see
/// [`LivewireConfig`] and [`Livewire::paths`].
pub const UPDATE_URI: &str = "/livewire/update";

type Hydrator = fn(Map<String, Value>) -> Result<Box<dyn AnyComponent>>;

/// Adds Livewire to an application: its components, the update endpoint, and the client script.
#[derive(Default)]
pub struct LivewireServiceProvider {
    components: HashMap<&'static str, Hydrator>,
    pages: Vec<Page>,
    guards: Vec<Guard>,
    upload_route: Option<UploadRoute>,
    update_route: Option<UploadRoute>,
}

type UploadRoute = Arc<dyn Fn(&mut laravel::routing::Route) + Send + Sync>;

/// Where a component was rendered, for a [persistent guard](LivewireServiceProvider::persist).
#[derive(Debug, Clone)]
pub struct Rendered {
    /// Scheme and host of the page.
    pub origin: String,
    /// The page's path, without the leading slash.
    pub path: String,
    /// The URI pattern of the page's route, such as `/posts/{post}`; `None` when the component
    /// was not rendered by a route.
    pub route: Option<String>,
    /// The component's name.
    pub component: String,
}

type Guard = Arc<dyn Fn(Rendered) -> component::BoxFuture<'static, Result<()>> + Send + Sync>;

/// A full-page component: its path, its type, and how to add its route.
#[derive(Clone)]
struct Page {
    path: String,
    component: std::any::TypeId,
    route: fn(&mut laravel::routing::Router, &str),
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

    /// Adds a check that runs before every update of every component, with where the component
    /// was rendered. An error it returns answers the request, and the component is not touched.
    ///
    /// Upstream re-runs the middleware of the page's route on updates
    /// (`Livewire::addPersistentMiddleware`). Laravel Rust has no way to run a route's
    /// middleware outside its route, so here the check is a function of its own; call it from
    /// the route's middleware too, and both stay in step:
    ///
    /// ```ignore
    /// LivewireServiceProvider::new().persist(|rendered| async move {
    ///     if rendered.path.starts_with("admin") { ensure_admin().await?; }
    ///     Ok(())
    /// })
    /// ```
    #[must_use]
    pub fn persist<F, Fut>(mut self, guard: F) -> Self
    where
        F: Fn(Rendered) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        self.guards.push(Arc::new(move |rendered| Box::pin(guard(rendered))));
        self
    }

    /// Adds middleware to the update endpoint, which stays in the `web` group.
    /// Upstream: `Livewire::setUpdateRoute(fn ($handle) => Route::post(..)->middleware(..))`;
    /// the path is [`LivewireConfig::update_uri`].
    #[must_use]
    pub fn update_route(mut self, customise: impl Fn(&mut laravel::routing::Route) + Send + Sync + 'static) -> Self {
        self.update_route = Some(Arc::new(customise));
        self
    }

    /// Chooses the middleware of the upload endpoint, in place of the default of 60 uploads a
    /// minute per client. The endpoint stays in the `web` group whatever is chosen.
    /// Upstream: `livewire.temporary_file_upload.middleware`.
    ///
    /// ```ignore
    /// LivewireServiceProvider::new().upload_route(|route| { route.middleware(Throttle::per_minute(5)); })
    /// ```
    #[must_use]
    pub fn upload_route(mut self, customise: impl Fn(&mut laravel::routing::Route) + Send + Sync + 'static) -> Self {
        self.upload_route = Some(Arc::new(customise));
        self
    }

    /// Serves a component as a page of its own at `path`, and registers it.
    /// PHP: `Route::livewire('/dashboard', Dashboard::class)`.
    ///
    /// The page is the component inside a minimal HTML document with Livewire's script. A method
    /// can redirect to it with [`Effects::redirect_to`].
    #[must_use]
    pub fn page<C: Component + Default>(mut self, path: &str) -> Self {
        if !self.components.contains_key(C::NAME) {
            self = self.component::<C>();
        }
        self.pages.push(Page {
            path: path.to_owned(),
            component: std::any::TypeId::of::<C>(),
            route: |route, path| {
                route.get(path, async || -> Result<Html> {
                    let component = mount(C::default()).await?;
                    let scripts = scripts()?;

                    Ok(Html::raw(format!(
                        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"></head><body>{component}{scripts}</body></html>"
                    )))
                });
            },
        });
        self
    }
}

impl ServiceProvider for LivewireServiceProvider {
    fn config(&self, config: &mut laravel::config::Config, _: &laravel::config::Env) {
        config.set(LivewireConfig::default());
    }

    fn register(&self, app: &mut Registrar) {
        let components = Arc::new(self.components.clone());
        let page_paths: HashMap<std::any::TypeId, String> =
            self.pages.iter().map(|page| (page.component, page.path.clone())).collect();

        let guards = Arc::new(self.guards.clone());

        app.singleton(move |app| {
            let components = Arc::clone(&components);
            let pages = page_paths.clone();
            let guards = Arc::clone(&guards);

            async move {
                let key = app.config().app.key.clone().ok_or_else(|| {
                    abort_with(500, "Livewire signs component state with the application key; set `APP_KEY`.")
                })?;

                let config = app.config().section::<LivewireConfig>().clone();

                let paths = Paths::new(&config, &key);

                Ok(Livewire {
                    key: key.into_bytes(),
                    components,
                    debug: app.config().app.debug,
                    checksum_failures: guard::ChecksumFailures::default(),
                    guards,
                    app: Arc::new(session::AppInfo {
                        url: app.config().app.url.trim_end_matches('/').to_owned(),
                        pages,
                        upload_disk: config.upload_disk.clone(),
                        upload_remote: {
                            let filesystems = &app.config().filesystems;
                            let name = config.upload_disk.as_ref().unwrap_or(&filesystems.default);
                            matches!(
                                filesystems.disks.get(name),
                                Some(laravel::config::filesystems::DiskConfig::S3(_) | laravel::config::filesystems::DiskConfig::LaravelCloud(_))
                            )
                        },
                        preview_extensions: config.upload_preview_extensions.clone(),
                        preview_path: paths.preview.clone(),
                    }),
                    paths,
                    config,
                })
            }
        });

        app.middleware().web(|web| {
            web.append(session::share_session);
        });
        app.routing().assets("livewire", laravel::embed!("public"));
        // The configuration is final here, so the routes can follow it.
        let key = app.config().app.key.clone().unwrap_or_default();
        let paths = Paths::new(app.config().section::<LivewireConfig>(), &key);
        let pages = self.pages.clone();
        let upload_route = self.upload_route.clone().unwrap_or_else(|| {
            // Upstream's default: `throttle:60,1`.
            Arc::new(|route: &mut laravel::routing::Route| {
                route.middleware(laravel::http::middleware::Throttle::per_minute(60));
            })
        });
        let update_route = self.update_route.clone().unwrap_or_else(|| Arc::new(|_: &mut laravel::routing::Route| {}));
        app.routing().web(move |route| {
            update_route(route.post(&paths.update, update));
            upload_route(route.post(&paths.upload, uploads::upload));
            route.get(&format!("{}/{{filename}}", paths.preview), uploads::preview);
            route.get(&paths.script, script);
            route.get(&paths.script_min, script_min);
            route.get(&paths.script_map, script_map);
            route.get(&paths.script_csp_min, script_csp_min);
            route.get(&paths.script_csp_map, script_csp_map);
            for page in &pages {
                (page.route)(route, &page.path);
            }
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
    paths: Paths,
    app: Arc<session::AppInfo>,
    guards: Arc<Vec<Guard>>,
}

impl Livewire {
    /// Where this application's Livewire endpoints are.
    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    /// Refuses an update sent to another origin than the component was rendered on, then runs
    /// the application's persistent guards. Outside a request, as in a test that drives a
    /// component directly, only the guards run.
    ///
    /// Upstream also refuses an update once the route the component was rendered on is gone.
    /// Laravel Rust does not let a package see the application's routes, so that is left out;
    /// the route is still recorded in the snapshot for the day it can be checked.
    async fn check_place(&self, snapshot: &Snapshot) -> Result<()> {
        let memo = &snapshot.memo;
        let rendered_on = memo.get("origin").and_then(Value::as_str);
        let path = memo.get("path").and_then(Value::as_str).unwrap_or_default();
        let route = memo.get("route").and_then(Value::as_object);

        if let Some(place) = session::place()
            && rendered_on != Some(place.origin.as_str())
        {
            return Err(abort_with(404, "The component was rendered on another origin."));
        }

        let rendered = Rendered {
            origin: rendered_on.unwrap_or_default().to_owned(),
            path: path.to_owned(),
            route: route.and_then(|route| route.get("uri")).and_then(Value::as_str).map(str::to_owned),
            component: snapshot.name().to_owned(),
        };
        for guard in self.guards.iter() {
            guard(rendered.clone()).await?;
        }

        Ok(())
    }

    /// As [`scoped`](Self::scoped), for code that does not wait.
    pub(crate) fn scoped_sync<T>(&self, work: impl FnOnce() -> T) -> T {
        session::with_app_sync(Arc::clone(&self.app), || uploads::with_key_sync(&self.key, work))
    }

    /// Runs the handling of a component with what its code may ask for: the key that signs
    /// upload references and the facts about the application.
    pub(crate) async fn scoped<F: Future>(&self, future: F) -> F::Output {
        // Boxed: the future of a whole request is large, and nesting it in scopes by value
        // would copy it onto the stack at every level.
        session::with_app(Arc::clone(&self.app), uploads::with_key(&self.key, Box::pin(future))).await
    }
}

/// How to mount a component.
pub(crate) struct Mount {
    /// The page's query string, for URL-tracked properties.
    pub(crate) query: Map<String, Value>,
    /// The key that tells the component apart from its siblings, when it is a child.
    pub(crate) key: Option<String>,
    /// Whether to load when scrolled into view; `None` leaves it to the component.
    pub(crate) lazy: Option<bool>,
    /// Whether to load right after the page; `None` leaves it to the component.
    pub(crate) defer: Option<bool>,
    /// The parent's property bound to the child's modelable one, and the directive that binds it.
    pub(crate) model: Option<(String, String)>,
}

impl Default for Mount {
    fn default() -> Self {
        Self { query: Map::new(), key: None, lazy: None, defer: None, model: None }
    }
}

impl Mount {
    pub(crate) fn loading(loading: nested::Loading) -> Self {
        match loading {
            nested::Loading::Now => Self::default(),
            nested::Loading::Lazy => Self { lazy: Some(true), ..Self::default() },
            nested::Loading::Deferred => Self { defer: Some(true), ..Self::default() },
        }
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
        let loading = if nested::eager() {
            nested::Loading::Now
        } else if options.lazy.unwrap_or(C::LAZY) {
            nested::Loading::Lazy
        } else if options.defer.unwrap_or(C::DEFER) {
            nested::Loading::Deferred
        } else {
            nested::Loading::Now
        };
        let lazy = loading != nested::Loading::Now;
        // A parent's property bound to this component's modelable one.
        let binding = options.model.as_ref().and_then(|(outer, directive)| {
            C::MODELABLE.first().map(|inner| (outer.clone(), (*inner).to_owned(), directive.clone()))
        });

        let html = self.scoped(effects.scope(async {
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

        let state = uploads::with_key_sync(&self.key, || {
            let state = AnyComponent::state(&component)?;
            readable(C::NAME, from_state::<C>(state.clone()).map(drop))?;
            Ok::<_, laravel::Error>(state)
        })?;
        let mut snapshot = Snapshot::new(&id, C::NAME, &state);
        snapshot.memo.insert("children".into(), nested.for_memo(true));
        // The snapshot remembers where it was rendered, so it can't be replayed against
        // another site that happens to share this application.
        match session::place() {
            Some(place) => {
                snapshot.memo.insert("origin".into(), Value::String(place.origin));
                snapshot.memo.insert("path".into(), Value::String(place.path.trim_start_matches('/').to_owned()));
                let route = place.route.map_or(Value::Null, |(uri, domain)| json!({ "uri": uri, "domain": domain }));
                snapshot.memo.insert("route".into(), route);
            }
            // Mounted outside a request, as tests do: the application's own address, no route.
            None => {
                snapshot.memo.insert("origin".into(), Value::String(self.app.url.clone()));
                snapshot.memo.insert("path".into(), Value::String(String::new()));
                snapshot.memo.insert("route".into(), Value::Null);
            }
        }
        // The client sends a child along with its parent only when the child's snapshot says
        // it has properties the parent keeps up to date.
        if options.key.is_some() && !C::REACTIVE.is_empty() {
            snapshot.memo.insert("props".into(), json!(C::REACTIVE));
        }
        if let Some((outer, inner, directive)) = &binding {
            snapshot.memo.insert("bindings".into(), json!({ outer: inner }));
            snapshot.memo.insert("bindingsDirectives".into(), json!({ outer: directive }));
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
        match loading {
            nested::Loading::Now => {}
            nested::Loading::Lazy => attributes.push(("x-intersect", "$wire.__lazyLoad()")),
            nested::Loading::Deferred => attributes.push(("x-init", "$wire.__lazyLoad()")),
        }
        let bound = binding.as_ref().map(|(outer, inner, directive)| (directive.clone(), format!("$parent.{outer}"), format!("$wire.{inner}")));
        if let Some((directive, parent, own)) = &bound {
            if !lazy && root_has_wire_model(&html) {
                return Err(laravel::Error::new(500, ModelableRootHasWireModel { component: C::NAME.to_owned() }));
            }
            attributes.push((directive.as_str(), parent.as_str()));
            attributes.push(("x-modelable", own.as_str()));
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
        Box::pin(self.scoped(self.update_component(snapshot, hydrate, updates, calls))).await
    }

    async fn update_component(
        &self,
        snapshot: Snapshot,
        hydrate: Hydrator,
        updates: &Map<String, Value>,
        calls: &[Call],
    ) -> Result<Updated> {
        let name = snapshot.name().to_owned();
        self.check_place(&snapshot).await?;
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
            // Besides the reactive properties, the one a parent bound with `wire:model`.
            let bound = snapshot.memo.get("bindings").and_then(Value::as_object);
            let bound = bound.into_iter().flat_map(|bindings| bindings.values()).filter_map(Value::as_str);
            let kept: Vec<String> = component.reactive().iter().map(|property| (*property).to_owned()).chain(bound.map(str::to_owned)).collect();
            for property in &kept {
                if let Some(new) = from_parent.get(property)
                    && state.get(property) != Some(new)
                {
                    let old = state.insert(property.clone(), new.clone()).unwrap_or(Value::Null);
                    passed.push((property.clone(), old, new.clone()));
                }
            }
            if !passed.is_empty() {
                component.replace(state)?;
            }
        }

        // What a child's reactive properties hold once the parent has had its say. The child
        // itself must leave them alone.
        let was_lazy = snapshot.memo.contains_key("lazyLoaded");
        let guarded: Vec<(&str, Value)> = if snapshot.memo.contains_key("props") {
            let state = component.state()?;
            component.reactive().iter().map(|property| (*property, state.get(*property).cloned().unwrap_or(Value::Null))).collect()
        } else {
            Vec::new()
        };

        let (html, returns) = effects
            .scope(async {
                // A lazy component that has not loaded runs these when it does.
                if !waiting_to_load {
                    component.boot().await?;
                    component.hydrate().await?;
                    component.booted().await?;
                }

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
                            if self.app.upload_remote {
                                self.start_remote_upload(name, &call.params, &handle).await
                            } else {
                                let url = uploads::signed_url(&self.key, &self.paths.upload);
                                handle.dispatch_self("upload:generatedSignedUrl", json!({ "name": name, "url": url }));
                                Ok(Value::Null)
                            }
                        }
                        "_finishUpload" => self.finish_upload(&mut *component, &call.params, &handle).await,
                        "_uploadErrored" => upload_errored(&call.params, &handle),
                        "_removeUpload" => self.remove_upload(&mut *component, &call.params, &handle).await,
                        // Only a component that was mounted lazily has this method.
                        "__lazyLoad" if !was_lazy => Err(unknown_method(&name, "__lazyLoad")),
                        "__lazyLoad" => {
                            // The first call mounts the component; a repeated one changes nothing.
                            if waiting_to_load {
                                waiting_to_load = false;
                                component.boot().await?;
                                component.mount().await?;
                                component.booted().await?;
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
                    let mut attributes = vec![("wire:id", id.clone()), ("wire:name", name.clone())];
                    // A bound child keeps the directives that tie it to its parent.
                    if let Some((outer, inner)) = snapshot.memo.get("bindings").and_then(Value::as_object).and_then(|bindings| bindings.iter().next()) {
                        if root_has_wire_model(&html) {
                            return Err(laravel::Error::new(500, ModelableRootHasWireModel { component: name.clone() }));
                        }
                        let directive = snapshot.memo.get("bindingsDirectives").and_then(|directives| directives.get(outer)).and_then(Value::as_str).unwrap_or("wire:model");
                        attributes.push((directive, format!("$parent.{outer}")));
                        attributes.push(("x-modelable", format!("$wire.{}", inner.as_str().unwrap_or_default())));
                    }
                    let attributes: Vec<(&str, &str)> = attributes.iter().map(|(name, value)| (*name, value.as_str())).collect();
                    Some(with_root_attributes(&html, &attributes)?)
                };
                component.dehydrate().await?;

                let state = component.state()?;
                for (property, value) in &guarded {
                    if state.get(*property) != Some(value) {
                        return Err(laravel::Error::new(
                            500,
                            CannotMutateReactiveProp { component: name.clone(), property: (*property).to_owned() },
                        ));
                    }
                }

                Ok((html, returns))
            })
            .await?;

        let state = component.state()?;
        readable(&name, hydrate(state.clone()).map(drop))?;
        let mut inner = effects.lock();
        let mut next = Snapshot::new(&id, &name, &state);
        next.memo = snapshot.memo;
        next.memo.insert("errors".into(), errors_for_memo(&about_properties(&inner.errors, &state)));
        next.memo.insert("children".into(), nested.for_memo(html.is_some() && !inner.skip_render));
        // Any request loads a lazy component: one that was changed before its placeholder
        // came into view has rendered, and does not mount afterwards.
        if next.memo.contains_key("lazyLoaded") {
            next.memo.insert("lazyLoaded".into(), Value::Bool(true));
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
    /// On a bucket, the browser uploads straight to it: it gets a presigned request and the
    /// signed name the file will have.
    async fn start_remote_upload(&self, name: Value, params: &[Value], effects: &Effects) -> Result<Value> {
        use laravel::time::ToSpan as _;

        if params.get(2).and_then(Value::as_bool).unwrap_or(false) {
            return Err(laravel::Error::new(500, S3DoesntSupportMultipleFileUploads {}));
        }
        let info = params.get(1).and_then(|files| files.get(0));
        let client_name = info.and_then(|info| info.get("name")).and_then(Value::as_str).unwrap_or("file");
        // The server never sees the contents, so all it knows is the size the browser states.
        let facts = uploads::Facts { size: info.and_then(|info| info.get("size")).and_then(Value::as_u64).unwrap_or(0), ..uploads::Facts::default() };
        let filename = uploads::temporary_name(client_name, &facts);
        let request = uploads::disk()?.temporary_upload_url(&format!("{}/{filename}", uploads::DIRECTORY), 5.minutes()).await?;
        let headers: Map<String, Value> = request
            .headers
            .iter()
            .filter_map(|(name, value)| Some((name.to_string(), Value::String(value.to_str().ok()?.to_owned()))))
            .collect();
        let payload = json!({ "path": uploads::sign_filename(&self.key, &filename), "url": request.url, "headers": headers });
        effects.dispatch_self("upload:generatedSignedUrlForS3", json!({ "name": name, "payload": payload }));

        Ok(Value::Null)
    }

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
        // A file the browser sent straight to a bucket has only been described by the browser
        // so far. Look at what is really there, and name it after that.
        if self.app.upload_remote {
            let disk = uploads::disk()?;
            for filename in &mut filenames {
                let path = format!("{}/{filename}", uploads::DIRECTORY);
                let size = disk.size(&path).await?;
                if let Some(refusal) = uploads::too_large(&[size], self.config.upload_max_kilobytes) {
                    disk.delete(&path).await?;
                    let parameters = [Value::String(name.clone()), Value::String(refusal.to_string()), Value::Bool(false)];
                    return upload_errored(&parameters, effects);
                }
                let facts = uploads::Facts::of(&disk.get(&path).await?);
                let checked = uploads::with_facts(filename, &facts);
                if checked != *filename {
                    disk.move_to(&path, &format!("{}/{checked}", uploads::DIRECTORY)).await?;
                    *filename = checked;
                }
            }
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
        uploads::disk()?.delete(&format!("{}/{filename}", uploads::DIRECTORY)).await?;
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

    let answer: Option<Value> = params
        .get(1)
        .and_then(Value::as_str)
        .map(|errors| if multiple { errors.replace("files", name) } else { errors.replace("files.0", name) })
        .and_then(|errors| serde_json::from_str::<Value>(&errors).ok());
    let reported: Option<Errors> = answer.as_ref().and_then(|answer| serde_json::from_value(answer.get("errors")?.clone()).ok());
    // This server's upload endpoint also says which rules failed.
    if let Some(rules) = answer.as_ref().and_then(|answer| serde_json::from_value::<std::collections::BTreeMap<String, Vec<String>>>(answer.get("rules")?.clone()).ok()) {
        effects.lock().failed_rules.extend(rules);
    }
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
    let options = Mount::loading(nested::Loading::Lazy);

    Ok(Html::raw(livewire.mount(component, options).await?.html))
}

/// Renders a component that loads right after the page has. PHP: `<livewire:name defer />`.
///
/// # Errors
///
/// As [`mount`].
pub async fn mount_deferred<C: Component>(component: C) -> Result<Html> {
    let livewire = resolve::<Livewire>().await?;
    let options = Mount::loading(nested::Loading::Deferred);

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

    let paths = session::paths();

    Ok(Html::raw(format!(
        r#"<script src="{}" data-csrf="{}" data-update-uri="{}" data-module-url="{}" data-navigate-once="true"></script>"#,
        escape(&paths.script),
        escape(&token),
        escape(&paths.update),
        escape(&paths.prefix),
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

/// The client script, under the application's endpoint prefix.
pub async fn script() -> laravel::http::Response {
    use laravel::http::IntoResponse as _;

    ([("content-type", "application/javascript; charset=utf-8")], include_str!("../public/livewire.js")).into_response()
}

/// The minified client script for pages with a strict Content Security Policy.
pub async fn script_csp_min() -> laravel::http::Response {
    use laravel::http::IntoResponse as _;

    ([("content-type", "application/javascript; charset=utf-8")], include_str!("../public/livewire.csp.min.js")).into_response()
}

/// The source map of the CSP build.
pub async fn script_csp_map() -> laravel::http::Response {
    use laravel::http::IntoResponse as _;

    ([("content-type", "application/json; charset=utf-8")], include_str!("../public/livewire.csp.min.js.map")).into_response()
}

/// The minified client script.
pub async fn script_min() -> laravel::http::Response {
    use laravel::http::IntoResponse as _;

    ([("content-type", "application/javascript; charset=utf-8")], include_str!("../public/livewire.min.js")).into_response()
}

/// A location as an absolute URL: one without a scheme is rooted at the application's URL, as
/// Laravel's `redirect()` helper does.
pub(crate) fn rooted(location: &str) -> String {
    // Left alone, as Laravel's `url()` leaves them. Anything else is a path, so a location
    // taken from user input can't become `javascript:` or a URL on another site by accident.
    const ABSOLUTE: [&str; 7] = ["#", "//", "mailto:", "tel:", "sms:", "http://", "https://"];
    if ABSOLUTE.iter().any(|start| location.starts_with(start)) {
        return location.to_owned();
    }
    let base = session::app().map(|app| app.url.clone()).unwrap_or_default();
    let path = location.trim_start_matches('/');

    if path.is_empty() || path.starts_with('?') { format!("{base}{path}") } else { format!("{base}/{path}") }
}

/// The path of a full-page component.
pub(crate) fn page_url<C: Component>() -> Result<String> {
    let app = session::app().ok_or_else(|| abort_with(500, "A redirect to a component needs a Livewire request."))?;
    let path = app
        .pages
        .get(&std::any::TypeId::of::<C>())
        .ok_or_else(|| abort_with(500, format!("Component `{}` has no page; register one with `LivewireServiceProvider::page`.", C::NAME)))?;
    if path.contains('{') {
        return Err(laravel::Error::new(500, MissingRouteParameters { component: C::NAME.to_owned(), path: path.clone() }));
    }

    Ok(path.clone())
}

/// Fails now when the state just written could not be read on the next request, which is what
/// a number that JSON has no way to write (`NaN`, infinity) leads to: it is written as null.
fn readable(component: &str, read: Result<()>) -> Result<()> {
    read.map_err(|error| {
        abort_with(500, format!("The state of `{component}` can't be read back, so its next request would fail: {error}"))
    })
}

/// Whether the root element of a component's HTML has a `wire:model` attribute.
fn root_has_wire_model(html: &str) -> bool {
    let html = html.trim_start();
    let tag = &html[..html.find('>').unwrap_or(html.len())];

    tag.match_indices("wire:model").any(|(at, _)| {
        let before = tag[..at].chars().next_back();
        let after = tag[at + "wire:model".len()..].chars().next();
        before.is_some_and(char::is_whitespace) && after.is_none_or(|after| matches!(after, '=' | '.') || after.is_whitespace())
    })
}

/// The source map of the minified client script.
pub async fn script_map() -> laravel::http::Response {
    use laravel::http::IntoResponse as _;

    ([("content-type", "application/json; charset=utf-8")], include_str!("../public/livewire.min.js.map")).into_response()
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
