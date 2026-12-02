//! Translated from upstream `src/Mechanisms/HandleRequests/CustomUpdateRouteUnitTest.php`.
//!
//! Upstream's `Livewire::setUpdateRoute` moves the update endpoint to a route the application
//! defines, and the default path then answers 404 so middleware on the custom route cannot be
//! bypassed. Here the application names the path in `LivewireConfig::update_uri` and the
//! provider registers the route, in the `web` group.

use laravel::Result;
use laravel::container::resolve;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::{LivewireConfig, LivewireServiceProvider};
use serde::{Deserialize, Serialize};

/// PHP: `new class extends TestComponent {}`.
#[derive(Default, Serialize, Deserialize)]
struct Empty {}

#[livewire::component(name = "empty")]
impl Empty {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `CustomUpdateRouteServiceProvider`, which calls
/// `Livewire::setUpdateRoute(fn ($handle) => Route::post('/custom/livewire/update', $handle)->middleware('web'))`.
fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<Empty>());
        })
        .with_config(|config, _| {
            config.section_mut::<LivewireConfig>().update_uri = Some("/custom/livewire/update".into());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/page", async || livewire::scripts());
            });
        })
        .create()
}

/// PHP: `json_encode(Livewire::test($component)->snapshot)` in an update request.
async fn update_request() -> Result<serde_json::Value> {
    let snapshot = livewire::testing::test(Empty::default()).await?.encoded().to_owned();

    Ok(json!({ "components": [{ "snapshot": snapshot, "updates": {}, "calls": [] }] }))
}

// upstream: src/Mechanisms/HandleRequests/CustomUpdateRouteUnitTest.php :: test_custom_route_is_used_for_url_generation
#[laravel::test(app = create)]
async fn custom_route_is_used_for_url_generation(app: Application) -> Result<()> {
    // PHP: `Livewire::getUpdateUri()`.
    let livewire = resolve::<livewire::Livewire>().await?;
    assert_eq!(livewire.paths().update, "/custom/livewire/update");

    // What the client reads it from.
    let tag = app.get("/page").await.text();
    assert!(tag.contains(r#"data-update-uri="/custom/livewire/update""#), "{tag}");

    // The other endpoints stay where they were.
    assert_eq!(livewire.paths().prefix, "/livewire");
    assert_eq!(livewire.paths().script, "/livewire/livewire.js");

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/CustomUpdateRouteUnitTest.php :: test_default_route_returns_404_when_custom_route_registered
#[laravel::test(app = create)]
async fn default_route_returns_404_when_custom_route_registered(app: Application) -> Result<()> {
    // PHP: `EndpointResolver::updatePath()`, the default path.
    let default = format!("{}/update", resolve::<livewire::Livewire>().await?.paths().prefix);
    assert_eq!(default, livewire::UPDATE_URI);

    app.post(&default).header("X-Livewire", "true").json(json!({ "components": [] })).await.assert_not_found();

    // An empty list of components is a 404 on the real endpoint too, so also send what the
    // custom route accepts.
    app.post(&default).header("X-Livewire", "true").json(update_request().await?).await.assert_not_found();

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/CustomUpdateRouteUnitTest.php :: test_custom_route_accepts_requests_when_registered
#[laravel::test(app = create)]
async fn custom_route_accepts_requests_when_registered(app: Application) -> Result<()> {
    let response = app.post("/custom/livewire/update").header("X-Livewire", "true").json(update_request().await?).await;

    response.assert_ok();
    assert!(response.json().get("components").is_some());

    Ok(())
}
