//! Translated from upstream `src/Mechanisms/PersistentMiddleware/UnitTest.php`.
//!
//! Upstream binds a snapshot to the origin and the route it was rendered on, and runs that
//! route's middleware again on every update (`Livewire::addPersistentMiddleware`). Laravel Rust
//! cannot run a route's middleware outside its route, so here the application registers a guard
//! with `LivewireServiceProvider::persist`: it runs before every component update with where the
//! component was rendered, and an error it returns answers the request. In this file each
//! middleware and the guard call the same function, which is how an application keeps the two in
//! step.
//!
//! A snapshot carries `origin`, `path` and `route`, and an update sent to another origin is
//! answered 404. Whether the route still exists is not checked: a package cannot see the
//! application's routes (the route table is only on `Application::routes()`, and the trait that
//! reads it from the request's context is not exported by `laravel`). The four upstream tests
//! about a route that is gone or has appeared are therefore not translated.
//!
//! The middleware's switch and the component's call counter are statics upstream and here, so
//! the tests of this file take a lock and run one at a time.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use laravel::foundation::ApplicationBuilder;
use laravel::http::{Next, Request, Response, middleware};
use laravel::routing::Router;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use livewire::{LivewireConfig, LivewireServiceProvider, Rendered, Snapshot, UPDATE_URI};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Every application of this file signs with the same key, so a snapshot rendered by one is
/// accepted by another.
const KEY: &str = "base64:J63qRTDLub5NuZvP+kb8YIorGS6qFYHKVo6u7179stY=";

static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// PHP: `ProtectedActionMiddleware::$allowed`.
static ALLOWED: AtomicBool = AtomicBool::new(true);
/// PHP: `ProtectedActionComponent::$calls`.
static CALLS: AtomicUsize = AtomicUsize::new(0);
/// PHP: `ComponentWithAction::$called`.
static CALLED: AtomicBool = AtomicBool::new(false);
/// PHP: `RecordPersistentMiddlewareRoute::$paths`.
static PATHS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// PHP: the body of `ProtectedActionMiddleware::handle`.
fn ensure_allowed() -> laravel::Result<()> {
    laravel::abort_unless(ALLOWED.load(Ordering::SeqCst), 403)
}

/// PHP: `ProtectedActionMiddleware`.
#[middleware]
async fn protected_action_middleware(request: Request, next: Next) -> laravel::Result<Response> {
    ensure_allowed()?;

    Ok(next.run(request).await)
}

/// PHP: the body of `RecordPersistentMiddlewareRoute::handle`.
fn record(path: &str) {
    PATHS.lock().unwrap().push(path.trim_start_matches('/').to_owned());
}

/// PHP: `RecordPersistentMiddlewareRoute`.
#[middleware]
async fn record_persistent_middleware_route(request: Request, next: Next) -> Response {
    record(request.path());

    next.run(request).await
}

/// PHP: the body of `ReturnsResponseMiddleware::handle`, `response()->json([], 418)`.
fn refuse() -> laravel::Result<()> {
    Err(laravel::abort(418))
}

/// PHP: `ReturnsResponseMiddleware`.
#[middleware]
async fn returns_response_middleware(_request: Request, _next: Next) -> laravel::Result<Response> {
    refuse()?;

    unreachable!("the middleware always refuses")
}

/// PHP: the three `Livewire::addPersistentMiddleware(..)` calls. What each middleware does on
/// its route, the guard does for a component rendered on that route.
async fn persistent(rendered: Rendered) -> laravel::Result<()> {
    match rendered.path.as_str() {
        "protected" => ensure_allowed(),
        "persistent-middleware-a" | "persistent-middleware-b" => {
            record(&rendered.path);
            Ok(())
        }
        "with-response-middleware" => refuse(),
        _ => Ok(()),
    }
}

/// PHP: `ProtectedActionComponent`.
#[derive(Default, Serialize, Deserialize)]
struct ProtectedActionComponent {}

#[livewire::component]
impl ProtectedActionComponent {
    pub fn write(&mut self) {
        CALLS.fetch_add(1, Ordering::SeqCst);
    }

    fn render(&self) -> Html {
        Html::raw("<div>Ready</div>")
    }
}

/// PHP: `ComponentWithAction`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithAction {}

#[livewire::component]
impl ComponentWithAction {
    pub fn save(&mut self) {
        CALLED.store(true, Ordering::SeqCst);
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `EmptyComponent`.
#[derive(Default, Serialize, Deserialize)]
struct EmptyComponent {}

#[livewire::component]
impl EmptyComponent {
    fn render(&self) -> Html {
        Html::raw("<div>\n\n</div>")
    }
}

fn configure(routes: fn(&mut Router)) -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_KEY", KEY)
        .with_providers(|providers| {
            providers.add(
                LivewireServiceProvider::new()
                    .persist(persistent)
                    .component::<ProtectedActionComponent>()
                    .component::<ComponentWithAction>()
                    .component::<EmptyComponent>(),
            );
        })
        .with_routing(move |routing, _| {
            routing.web(routes);
        })
}

/// PHP: the route of `renderProtectedComponent`, without the domain.
fn protected(route: &mut Router) {
    route.get("/protected", async || livewire::mount(ProtectedActionComponent::default()).await);
}

/// PHP: `renderProtectedComponent('app.example.test')`'s route.
fn on_app_host(route: &mut Router) {
    route.domain("app.example.test").middleware(protected_action_middleware).group(protected);
}

/// The same, and upstream's later `Route::domain('example.test')->get('/protected', ..)`.
fn on_app_host_and_unprotected_on_another(route: &mut Router) {
    on_app_host(route);
    route.domain("example.test").group(|route| {
        route.get("/protected", async || "Unprotected route");
    });
}

/// PHP: `renderProtectedComponent('acme.example.test', '{tenant}.example.test')`'s route.
fn on_tenant_hosts(route: &mut Router) {
    route.domain("{tenant}.example.test").middleware(protected_action_middleware).group(protected);
}

/// PHP: the application of a component that no route renders.
fn no_routes(_: &mut Router) {}

/// The routes of the two tests about middleware that runs again.
fn recorded_and_refused(route: &mut Router) {
    route
        .get("/persistent-middleware-a", async || livewire::mount(EmptyComponent::default()).await)
        .middleware(record_persistent_middleware_route);
    route
        .get("/persistent-middleware-b", async || livewire::mount(EmptyComponent::default()).await)
        .middleware(record_persistent_middleware_route);
    route.get("/with-response-middleware", async || "page").middleware(returns_response_middleware);
}

fn app_on_app_host() -> Application {
    configure(on_app_host).create()
}

fn app_with_unprotected_route_on_another_host() -> Application {
    configure(on_app_host_and_unprotected_on_another).create()
}

fn app_on_tenant_hosts() -> Application {
    configure(on_tenant_hosts).create()
}

fn app_with_custom_update_route() -> Application {
    configure(on_app_host)
        .with_config(|config, _| config.section_mut::<LivewireConfig>().update_uri = Some("/custom/livewire/update".into()))
        .create()
}

fn app_without_routes() -> Application {
    configure(no_routes).create()
}

fn app_recording() -> Application {
    configure(recorded_and_refused).create()
}

/// The `wire:snapshot` attribute of the first component in a page, unescaped.
/// PHP: `Utils::extractAttributeDataFromHtml($html, 'wire:snapshot')`, still encoded.
fn snapshot_in(page: &str) -> String {
    let start = page.find("wire:snapshot=\"").expect("the page should hold a snapshot") + "wire:snapshot=\"".len();
    let end = start + page[start..].find('"').unwrap();

    page[start..end].replace("&quot;", "\"").replace("&#039;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn memo(snapshot: &str) -> Value {
    serde_json::from_str::<Value>(snapshot).expect("a snapshot is JSON")["memo"].clone()
}

/// Signs a changed snapshot again. PHP: `unset($snapshot['checksum']); $snapshot['checksum'] = Checksum::generate($snapshot);`.
fn signed_again(snapshot: &str, change: impl FnOnce(&mut Snapshot)) -> String {
    let mut snapshot = Snapshot::decode(snapshot, KEY.as_bytes()).expect("the snapshot was signed with the key of this file");
    change(&mut snapshot);

    snapshot.encode(KEY.as_bytes())
}

/// PHP: `renderProtectedComponent($host)`. Returns the page too, for its cookies.
async fn render_protected_component(app: &Application, host: &str) -> (TestResponse, String) {
    ALLOWED.store(true, Ordering::SeqCst);
    CALLS.store(0, Ordering::SeqCst);

    let page = app.get(format!("http://{host}/protected")).await;
    page.assert_successful();
    let snapshot = snapshot_in(&page.text());

    (page, snapshot)
}

fn calling(snapshot: &str, method: Option<&str>) -> Value {
    let calls: Vec<Value> = method.map(|method| json!({ "method": method, "path": "", "params": [] })).into_iter().collect();

    json!({ "snapshot": snapshot, "updates": {}, "calls": calls })
}

/// PHP: `updateComponent($host, $snapshot)`, with the cookies of the page as a browser has them.
async fn update_component(app: &Application, url: &str, page: Option<&TestResponse>, snapshot: &str) -> TestResponse {
    let request = app.post(url).header("X-Livewire", "true");
    let request = match page {
        Some(page) => request.with_cookies_from(page),
        None => request,
    };

    request.json(json!({ "components": [calling(snapshot, Some("write"))] })).await
}

fn update_url(host: &str) -> String {
    format!("http://{host}{UPDATE_URI}")
}

fn calls() -> usize {
    CALLS.load(Ordering::SeqCst)
}

// Upstream forges the three snapshots' `path`; here they are rendered on the routes, and the
// guard records what the middleware records.
// upstream: src/Mechanisms/PersistentMiddleware/UnitTest.php :: test_persistent_middleware_runs_again_when_a_route_reappears_non_consecutively_in_a_bundle
#[laravel::test(app = app_recording)]
async fn persistent_middleware_runs_again_when_a_route_reappears_non_consecutively_in_a_bundle(app: Application) {
    let _serial = SERIAL.lock().await;
    let mut components = Vec::new();
    for path in ["persistent-middleware-a", "persistent-middleware-b", "persistent-middleware-a"] {
        let page = app.get(format!("/{path}")).await;
        components.push(calling(&snapshot_in(&page.text()), None));
    }
    PATHS.lock().unwrap().clear();

    let response = app.post(UPDATE_URI).header("X-Livewire", "true").json(json!({ "components": components })).await;

    response.assert_ok();
    assert_eq!(*PATHS.lock().unwrap(), ["persistent-middleware-a", "persistent-middleware-b", "persistent-middleware-a"]);
}

// As upstream, the snapshot's `path` is forged to the route whose middleware answers 418,
// because that page can't be rendered.
// upstream: src/Mechanisms/PersistentMiddleware/UnitTest.php :: test_persistent_middleware_response_is_returned_on_subsequent_requests
#[laravel::test(app = app_recording)]
async fn persistent_middleware_response_is_returned_on_subsequent_requests(app: Application) -> laravel::Result<()> {
    let _serial = SERIAL.lock().await;
    let snapshot = livewire(ComponentWithAction::default()).await?.encoded().to_owned();
    let snapshot = signed_again(&snapshot, |snapshot| {
        snapshot.memo.insert("path".into(), json!("with-response-middleware"));
        snapshot.memo.insert("method".into(), json!("GET"));
        snapshot.memo.insert("origin".into(), json!("http://localhost"));
        snapshot.memo.insert("route".into(), json!({ "uri": "with-response-middleware", "domain": null }));
    });
    CALLED.store(false, Ordering::SeqCst);

    let response =
        app.post(UPDATE_URI).header("X-Livewire", "true").json(json!({ "components": [calling(&snapshot, Some("save"))] })).await;

    response.assert_status(418);
    assert!(!CALLED.load(Ordering::SeqCst));

    Ok(())
}

// upstream: src/Mechanisms/PersistentMiddleware/UnitTest.php :: test_it_rejects_an_update_sent_to_an_unmatched_host
#[laravel::test(app = app_on_app_host)]
async fn it_rejects_an_update_sent_to_an_unmatched_host(app: Application) {
    let _serial = SERIAL.lock().await;
    let (page, snapshot) = render_protected_component(&app, "app.example.test").await;

    ALLOWED.store(false, Ordering::SeqCst);

    update_component(&app, &update_url("app.example.test"), Some(&page), &snapshot).await.assert_forbidden();
    assert_eq!(calls(), 0);

    update_component(&app, &update_url("example.test"), Some(&page), &snapshot).await.assert_not_found();
    assert_eq!(calls(), 0);
}

// upstream: src/Mechanisms/PersistentMiddleware/UnitTest.php :: test_it_rejects_an_update_when_an_unprotected_route_matches_on_the_update_host
#[laravel::test(app = app_with_unprotected_route_on_another_host)]
async fn it_rejects_an_update_when_an_unprotected_route_matches_on_the_update_host(app: Application) {
    let _serial = SERIAL.lock().await;
    let (page, snapshot) = render_protected_component(&app, "app.example.test").await;
    app.get("http://example.test/protected").await.assert_ok().assert_see("Unprotected route");

    ALLOWED.store(false, Ordering::SeqCst);

    update_component(&app, &update_url("example.test"), Some(&page), &snapshot).await.assert_not_found();
    assert_eq!(calls(), 0);
}

// upstream: src/Mechanisms/PersistentMiddleware/UnitTest.php :: test_it_rejects_an_update_on_another_host_that_matches_the_same_domain_route
#[laravel::test(app = app_on_tenant_hosts)]
async fn it_rejects_an_update_on_another_host_that_matches_the_same_domain_route(app: Application) {
    let _serial = SERIAL.lock().await;
    let (page, snapshot) = render_protected_component(&app, "acme.example.test").await;

    update_component(&app, &update_url("globex.example.test"), Some(&page), &snapshot).await.assert_not_found();
    assert_eq!(calls(), 0);
}

// upstream: src/Mechanisms/PersistentMiddleware/UnitTest.php :: test_it_rejects_a_legacy_snapshot_without_a_signed_origin_and_route
#[laravel::test(app = app_on_app_host)]
async fn it_rejects_a_legacy_snapshot_without_a_signed_origin_and_route(app: Application) {
    let _serial = SERIAL.lock().await;
    let (page, snapshot) = render_protected_component(&app, "app.example.test").await;

    let snapshot = signed_again(&snapshot, |snapshot| {
        snapshot.memo.remove("origin");
        snapshot.memo.remove("route");
    });

    update_component(&app, &update_url("app.example.test"), Some(&page), &snapshot).await.assert_not_found();
    assert_eq!(calls(), 0);
}

// upstream: src/Mechanisms/PersistentMiddleware/UnitTest.php :: test_it_rejects_an_update_when_the_scheme_changes
#[laravel::test(app = app_on_app_host)]
async fn it_rejects_an_update_when_the_scheme_changes(app: Application) {
    let _serial = SERIAL.lock().await;
    let (page, snapshot) = render_protected_component(&app, "app.example.test").await;

    update_component(&app, &format!("https://app.example.test{UPDATE_URI}"), Some(&page), &snapshot).await.assert_not_found();

    assert_eq!(calls(), 0);
}

// upstream: src/Mechanisms/PersistentMiddleware/UnitTest.php :: test_it_allows_an_update_on_the_original_host_when_access_is_allowed
#[laravel::test(app = app_on_app_host)]
async fn it_allows_an_update_on_the_original_host_when_access_is_allowed(app: Application) {
    let _serial = SERIAL.lock().await;
    let (page, snapshot) = render_protected_component(&app, "app.example.test").await;

    update_component(&app, &update_url("app.example.test"), Some(&page), &snapshot).await.assert_successful();
    assert_eq!(calls(), 1);
}

// upstream: src/Mechanisms/PersistentMiddleware/UnitTest.php :: test_it_keeps_the_original_route_context_in_subsequent_snapshots
#[laravel::test(app = app_on_app_host)]
async fn it_keeps_the_original_route_context_in_subsequent_snapshots(app: Application) {
    let _serial = SERIAL.lock().await;
    let (page, snapshot) = render_protected_component(&app, "app.example.test").await;

    let response = update_component(&app, &update_url("app.example.test"), Some(&page), &snapshot).await;
    response.assert_successful();
    let updated_snapshot = response.json()["components"][0]["snapshot"].as_str().expect("the update returns a snapshot").to_owned();

    assert_eq!(memo(&snapshot)["origin"], json!("http://app.example.test"));
    assert_eq!(memo(&snapshot)["origin"], memo(&updated_snapshot)["origin"]);
    assert!(memo(&snapshot)["route"].is_object(), "{}", memo(&snapshot));
    assert_eq!(memo(&snapshot)["route"], memo(&updated_snapshot)["route"]);
    assert_eq!(memo(&snapshot)["path"], json!("protected"));
    assert_eq!(memo(&snapshot)["path"], memo(&updated_snapshot)["path"]);

    update_component(&app, &update_url("app.example.test"), Some(&page), &updated_snapshot).await.assert_successful();
    assert_eq!(calls(), 2);
}

// upstream: src/Mechanisms/PersistentMiddleware/UnitTest.php :: test_it_allows_a_same_origin_custom_update_route
#[laravel::test(app = app_with_custom_update_route)]
async fn it_allows_a_same_origin_custom_update_route(app: Application) {
    let _serial = SERIAL.lock().await;
    let (page, snapshot) = render_protected_component(&app, "app.example.test").await;

    update_component(&app, "http://app.example.test/custom/livewire/update", Some(&page), &snapshot).await.assert_successful();

    assert_eq!(calls(), 1);
}

// upstream: src/Mechanisms/PersistentMiddleware/UnitTest.php :: test_it_allows_an_update_for_a_component_rendered_without_a_route
#[laravel::test(app = app_without_routes)]
async fn it_allows_an_update_for_a_component_rendered_without_a_route(app: Application) -> laravel::Result<()> {
    let _serial = SERIAL.lock().await;
    CALLS.store(0, Ordering::SeqCst);

    // PHP: `Livewire::mount('protected-action')` outside a request.
    let snapshot = livewire(ProtectedActionComponent::default()).await?.encoded().to_owned();

    assert_eq!(memo(&snapshot).get("route"), Some(&Value::Null));

    update_component(&app, &update_url("localhost"), None, &snapshot).await.assert_successful();
    assert_eq!(calls(), 1);

    Ok(())
}

/// Not upstream: the half of `test_it_rejects_an_update_sent_to_an_unmatched_host` that holds
/// today, and the ways around it a client could try.
#[laravel::test(app = app_on_app_host)]
async fn an_update_sent_to_another_host_is_not_found(app: Application) {
    let _serial = SERIAL.lock().await;
    let (page, snapshot) = render_protected_component(&app, "app.example.test").await;

    update_component(&app, &update_url("example.test"), Some(&page), &snapshot).await.assert_not_found();
    // A port is part of the origin.
    update_component(&app, &update_url("app.example.test:8080"), Some(&page), &snapshot).await.assert_not_found();
    // Forwarded headers count only behind a trusted proxy, and the test has none.
    let forwarded = app
        .post(update_url("example.test"))
        .header("X-Livewire", "true")
        .header("X-Forwarded-Host", "app.example.test")
        .with_cookies_from(&page)
        .json(json!({ "components": [calling(&snapshot, Some("write"))] }))
        .await;
    forwarded.assert_not_found();
    let forwarded = app
        .post(update_url("app.example.test"))
        .header("X-Livewire", "true")
        .header("X-Forwarded-Proto", "https")
        .with_cookies_from(&page)
        .json(json!({ "components": [calling(&snapshot, Some("write"))] }))
        .await;
    forwarded.assert_ok();
    assert_eq!(calls(), 1);

    // One component of another origin refuses the whole request.
    let response = app
        .post(update_url("example.test"))
        .header("X-Livewire", "true")
        .with_cookies_from(&page)
        .json(json!({ "components": [calling(&snapshot, Some("write")), calling(&snapshot, Some("write"))] }))
        .await;
    response.assert_not_found();
    assert_eq!(calls(), 1);
}

/// Not upstream: the origin is part of what is signed.
#[laravel::test(app = app_on_app_host)]
async fn a_tampered_origin_or_path_fails_the_checksum(app: Application) {
    let _serial = SERIAL.lock().await;
    let (page, snapshot) = render_protected_component(&app, "app.example.test").await;
    assert!(snapshot.contains(r#""origin":"http://app.example.test""#) && snapshot.contains(r#""path":"protected""#), "{snapshot}");

    let moved = snapshot.replace(r#""origin":"http://app.example.test""#, r#""origin":"http://example.test""#);
    update_component(&app, &update_url("example.test"), Some(&page), &moved).await.assert_status(419);

    let without = snapshot.replace(r#","origin":"http://app.example.test""#, "");
    assert_ne!(without, snapshot);
    update_component(&app, &update_url("example.test"), Some(&page), &without).await.assert_status(419);

    let elsewhere = snapshot.replace(r#""path":"protected""#, r#""path":"elsewhere""#);
    update_component(&app, &update_url("app.example.test"), Some(&page), &elsewhere).await.assert_status(419);

    assert_eq!(calls(), 0);
}
