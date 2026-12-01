//! Translated from upstream `src/Mechanisms/HandleRequests/UnitTest.php`.
//!
//! These tests go through the HTTP update endpoint, which only knows registered components, so
//! the file builds its own applications instead of using `common::create`. Like upstream's tests
//! they run with debug mode off, to see the responses production gives.
//!
//! Upstream posts to `EndpointResolver::updatePath()`; here that is [`livewire::UPDATE_URI`].

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use livewire::{Component, LivewireServiceProvider, UPDATE_URI};
use serde::{Deserialize, Serialize};

/// PHP: `new class extends TestComponent {}`.
#[derive(Default, Serialize, Deserialize)]
struct Empty {}

#[livewire::component]
impl Empty {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component with a `bug()` method in `test_legitimate_typeerror_is_reported`.
#[derive(Default, Serialize, Deserialize)]
struct Buggy {}

#[livewire::component]
impl Buggy {
    /// PHP declares `: int` and returns a string, which fails at run time. Rust refuses to
    /// compile that, so the method fails the way a bug in a Rust method body does.
    pub fn bug(&mut self) -> laravel::Result<i64> {
        Ok("not_an_int".parse::<i64>()?)
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_DEBUG", "false")
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<Empty>().component::<Buggy>());
        })
}

fn create() -> Application {
    configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/page", async || livewire::scripts());
            });
        })
        .create()
}

/// PHP: `Route::any('{all?}', ...)->where('all', '.*')`, registered after Livewire's provider.
fn create_with_catch_all() -> Application {
    configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.any("/{*all}", async || "catch-all");
            });
        })
        .create()
}

/// PHP: `json_encode(Livewire::test($component)->snapshot)`.
async fn snapshot_of<C: Component>(component: C) -> laravel::Result<String> {
    let key = laravel::config().app.key.clone().expect("tests have an application key");

    Ok(livewire(component).await?.snapshot().encode(key.as_bytes()))
}

fn update(snapshot: &str) -> serde_json::Value {
    json!({ "components": [{ "snapshot": snapshot, "updates": {}, "calls": [] }] })
}

fn bad_checksum() -> serde_json::Value {
    let snapshot = json!({
        "data": {},
        "memo": { "id": "abc", "name": Empty::NAME, "release": "a-a-a" },
        "checksum": "invalid-checksum-value",
    });

    update(&snapshot.to_string())
}

// upstream: src/Mechanisms/HandleRequests/UnitTest.php :: test_bad_checksum_returns_419
#[laravel::test(app = create)]
async fn bad_checksum_returns_419(app: Application) {
    app.post(UPDATE_URI).header("X-Livewire", "true").json(bad_checksum()).await.assert_status(419);
}

// upstream: src/Mechanisms/HandleRequests/UnitTest.php :: test_bad_checksum_exception_is_not_reported_when_debug_is_disabled
#[laravel::test(app = create)]
async fn bad_checksum_exception_is_not_reported_when_debug_is_disabled(app: Application) {
    assert!(!laravel::config().app.debug);

    app.post(UPDATE_URI)
        .header("X-Livewire", "true")
        .json(bad_checksum())
        .await
        .assert_status(419)
        .assert_nothing_reported();
}

// upstream: src/Mechanisms/HandleRequests/UnitTest.php :: test_legitimate_typeerror_is_reported
#[laravel::test(app = create)]
async fn legitimate_typeerror_is_reported(app: Application) -> laravel::Result<()> {
    let snapshot = snapshot_of(Buggy::default()).await?;

    app.post(UPDATE_URI)
        .header("X-Livewire", "true")
        .json(json!({
            "components": [{
                "snapshot": snapshot,
                "updates": {},
                "calls": [{ "method": "bug", "params": [], "metadata": {} }],
            }],
        }))
        .await
        .assert_status(500)
        .assert_reported::<std::num::ParseIntError>();

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/UnitTest.php :: test_valid_request_returns_200
#[laravel::test(app = create)]
async fn valid_request_returns_200(app: Application) -> laravel::Result<()> {
    let snapshot = snapshot_of(Empty::default()).await?;

    let response = app.post(UPDATE_URI).header("X-Livewire", "true").json(update(&snapshot)).await;

    response.assert_ok();
    assert!(response.json().get("components").is_some());

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/UnitTest.php :: test_default_livewire_update_route_is_registered
#[laravel::test(app = create)]
async fn default_livewire_update_route_is_registered(app: Application) -> laravel::Result<()> {
    // The URI the client is told to post to is the one that is registered.
    app.get("/page").await.assert_ok().assert_see_html(&format!("data-update-uri=\"{UPDATE_URI}\""));

    let snapshot = snapshot_of(Empty::default()).await?;
    app.post(UPDATE_URI).header("X-Livewire", "true").json(update(&snapshot)).await.assert_ok();

    // It is the only one: nothing answers next to it, and it only takes POST.
    app.post("/livewire/other").json(update(&snapshot)).await.assert_not_found();
    app.get(UPDATE_URI).await.assert_status(405);

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/UnitTest.php :: test_catch_all_route_does_not_intercept_livewire_update_requests
#[laravel::test(app = create_with_catch_all)]
async fn catch_all_route_does_not_intercept_livewire_update_requests(app: Application) -> laravel::Result<()> {
    app.post("/anything/else").await.assert_ok().assert_see("catch-all");

    let snapshot = snapshot_of(Empty::default()).await?;

    // Livewire's update route should still be matched, not the catch-all.
    let response = app.post(UPDATE_URI).header("X-Livewire", "true").json(update(&snapshot)).await;

    response.assert_ok();
    assert!(response.json().get("components").is_some());

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/UnitTest.php :: test_update_endpoint_succeeds_with_required_headers
#[laravel::test(app = create)]
async fn update_endpoint_succeeds_with_required_headers(app: Application) -> laravel::Result<()> {
    let snapshot = snapshot_of(Empty::default()).await?;

    // `json` sends `Content-Type: application/json`, as upstream's `postJson` does.
    let response = app.post(UPDATE_URI).header("X-Livewire", "true").json(update(&snapshot)).await;

    response.assert_ok();
    assert!(response.json().get("components").is_some());

    Ok(())
}
