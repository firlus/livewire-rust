//! Translated from upstream `src/Mechanisms/HandleRequests/EnforceWebMiddlewareUnitTest.php`.
//!
//! Upstream lets the application define the update route (`Livewire::setUpdateRoute`) and
//! then adds the `web` middleware group to it when it is missing, without duplicating it and
//! without dropping the route's own middleware. Here the application only names the path
//! (`LivewireConfig::update_uri`) and the provider registers the route in the `web` group, so
//! there is no list of middleware names to inspect. The tests assert what upstream's guarantee
//! is for: the session and the CSRF check run on the custom route, once.

use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Result;
use laravel::foundation::ApplicationBuilder;
use laravel::http::{Next, Request, Response, middleware};
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::{LivewireConfig, LivewireServiceProvider};
use serde::{Deserialize, Serialize};

const CUSTOM: &str = "/custom/livewire/update";

/// A component to send to the update endpoint.
#[derive(Default, Serialize, Deserialize)]
struct Empty {}

#[livewire::component(name = "empty")]
impl Empty {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `Livewire::setUpdateRoute(fn ($handle) => Route::post('/custom/livewire/update', $handle))`.
fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<Empty>());
        })
        .with_config(|config, _| config.section_mut::<LivewireConfig>().update_uri = Some(CUSTOM.into()))
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/page", async || -> Result<Html> {
                    let component = livewire::mount(Empty::default()).await?;
                    let scripts = livewire::scripts()?;

                    Ok(Html::raw(format!("<!DOCTYPE html><html><body>{component}{scripts}</body></html>")))
                });
            });
        })
}

fn create() -> Application {
    configure().create()
}

/// How often the `web` group ran for the test that sent this header value.
static RUNS_FOR_ROUTE: AtomicUsize = AtomicUsize::new(0);
static RUNS_FOR_GROUP: AtomicUsize = AtomicUsize::new(0);

/// A middleware of the `web` group that counts the requests marked for it.
#[middleware]
async fn count_web_runs(request: Request, next: Next) -> Response {
    match request.header("x-count") {
        Some("route") => RUNS_FOR_ROUTE.fetch_add(1, Ordering::SeqCst),
        Some("group") => RUNS_FOR_GROUP.fetch_add(1, Ordering::SeqCst),
        _ => 0,
    };

    next.run(request).await
}

fn counting() -> Application {
    configure()
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(count_web_runs);
            });
        })
        .create()
}

/// The value of an attribute in a page, unescaped.
fn attribute(page: &str, name: &str) -> String {
    let start = page.find(&format!("{name}=\"")).unwrap_or_else(|| panic!("the page should have `{name}`")) + name.len() + 2;
    let end = start + page[start..].find('"').expect("the attribute should end");

    page[start..end].replace("&quot;", "\"").replace("&#039;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// The update request for the component in a page, changing nothing.
fn update_of(page: &str) -> serde_json::Value {
    json!({ "components": [{ "snapshot": attribute(page, "wire:snapshot"), "updates": {}, "calls": [] }] })
}

// upstream: src/Mechanisms/HandleRequests/EnforceWebMiddlewareUnitTest.php :: test_web_middleware_is_automatically_added_to_custom_route_when_missing
#[laravel::test(app = create)]
async fn web_middleware_is_automatically_added_to_custom_route_when_missing(app: Application) {
    let page = app.get("/page").await;
    page.assert_ok();
    let body = update_of(&page.text());
    let token = attribute(&page.text(), "data-csrf");

    // The CSRF check of the `web` group guards the custom route: a request from another site
    // is refused without the session's token and accepted with it.
    app.post(CUSTOM)
        .header("X-Livewire", "true")
        .header("sec-fetch-site", "cross-site")
        .with_cookies_from(&page)
        .json(body.clone())
        .await
        .assert_status(419);
    app.post(CUSTOM)
        .header("X-Livewire", "true")
        .header("sec-fetch-site", "cross-site")
        .header("X-CSRF-TOKEN", &token)
        .with_cookies_from(&page)
        .json(body.clone())
        .await
        .assert_ok();

    // The token is the session's, so a request without the session's cookie fails with it too.
    app.post(CUSTOM)
        .header("X-Livewire", "true")
        .header("sec-fetch-site", "cross-site")
        .header("X-CSRF-TOKEN", &token)
        .json(body)
        .await
        .assert_status(419);
}

// upstream: src/Mechanisms/HandleRequests/EnforceWebMiddlewareUnitTest.php :: test_web_middleware_is_not_duplicated_when_already_present
#[laravel::test(app = counting)]
async fn web_middleware_is_not_duplicated_when_already_present(app: Application) {
    let page = app.get("/page").await;

    app.post(CUSTOM).header("X-Livewire", "true").header("x-count", "route").json(update_of(&page.text())).await.assert_ok();

    assert_eq!(RUNS_FOR_ROUTE.load(Ordering::SeqCst), 1);
}

// upstream: src/Mechanisms/HandleRequests/EnforceWebMiddlewareUnitTest.php :: test_web_middleware_is_detected_from_route_group
#[laravel::test(app = counting)]
async fn web_middleware_is_detected_from_route_group(app: Application) {
    // The page is a route of the application's own `web` group; the update route gets the
    // group the same way, and neither runs it twice.
    let page = app.get("/page").header("x-count", "group").await;
    page.assert_ok();
    assert_eq!(RUNS_FOR_GROUP.load(Ordering::SeqCst), 1);

    app.post(CUSTOM).header("X-Livewire", "true").header("x-count", "group").json(update_of(&page.text())).await.assert_ok();
    assert_eq!(RUNS_FOR_GROUP.load(Ordering::SeqCst), 2);

    // The session the page started is the one the update runs in: the group started none anew.
    let update = app
        .post(CUSTOM)
        .header("X-Livewire", "true")
        .header("sec-fetch-site", "cross-site")
        .header("X-CSRF-TOKEN", attribute(&page.text(), "data-csrf"))
        .with_cookies_from(&page)
        .json(update_of(&page.text()))
        .await;
    update.assert_ok();
}

/// PHP: the `auth` middleware upstream puts on its custom route. It marks the responses it
/// passed, so a test sees that it ran.
#[middleware]
async fn additional(request: Request, next: Next) -> Response {
    next.run(request).await.with_header("x-additional", "ran")
}

/// PHP: `Livewire::setUpdateRoute(fn ($handle) => Route::post('/custom/livewire/update', $handle)->middleware('auth'))`.
fn with_additional_middleware() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<Empty>().update_route(|route| {
                route.middleware(additional);
            }));
        })
        .with_config(|config, _| config.section_mut::<LivewireConfig>().update_uri = Some(CUSTOM.into()))
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/page", async || -> Result<Html> {
                    let component = livewire::mount(Empty::default()).await?;
                    let scripts = livewire::scripts()?;

                    Ok(Html::raw(format!("<!DOCTYPE html><html><body>{component}{scripts}</body></html>")))
                });
            });
        })
        .create()
}

// upstream: src/Mechanisms/HandleRequests/EnforceWebMiddlewareUnitTest.php :: test_additional_middleware_is_preserved_when_web_is_auto_added
#[laravel::test(app = with_additional_middleware)]
async fn additional_middleware_is_preserved_when_web_is_auto_added(app: Application) {
    let page = app.get("/page").await;
    page.assert_ok();
    // The middleware is the update route's alone.
    page.assert_header_missing("x-additional");
    let body = update_of(&page.text());
    let token = attribute(&page.text(), "data-csrf");

    // PHP: `assertContains('auth', $middleware)`: the route's own middleware runs.
    let update = app.post(CUSTOM).header("X-Livewire", "true").with_cookies_from(&page).json(body.clone()).await;
    update.assert_ok().assert_header("x-additional", "ran");

    // PHP: `assertContains('web', $middleware)`: so does the `web` group, whose CSRF check
    // refuses a request from another site without the session's token and accepts it with it.
    app.post(CUSTOM)
        .header("X-Livewire", "true")
        .header("sec-fetch-site", "cross-site")
        .with_cookies_from(&page)
        .json(body.clone())
        .await
        .assert_status(419);
    app.post(CUSTOM)
        .header("X-Livewire", "true")
        .header("sec-fetch-site", "cross-site")
        .header("X-CSRF-TOKEN", &token)
        .with_cookies_from(&page)
        .json(body)
        .await
        .assert_ok()
        .assert_header("x-additional", "ran");
}
