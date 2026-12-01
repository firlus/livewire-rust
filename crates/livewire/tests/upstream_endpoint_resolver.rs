//! Translated from upstream `src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php`.
//!
//! Upstream derives a prefix for all of Livewire's endpoints from the application key
//! (`/livewire-<8 hex digits>`). Here the endpoints are fixed: updates go to
//! [`livewire::UPDATE_URI`] and the client script is served under `/vendor/livewire`. The tests
//! below assert the fixed paths where upstream asserts the hashed ones.
//!
//! The page that shows the script tag needs a route, so the file builds its own application
//! instead of using `common::create`.

use laravel::testing::prelude::*;
use livewire::{LivewireServiceProvider, UPDATE_URI};

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/page", async || livewire::scripts());
            });
        })
        .create()
}

/// The value of an attribute of the script tag.
fn attribute(tag: &str, name: &str) -> String {
    let start = tag.find(&format!("{name}=\"")).unwrap_or_else(|| panic!("the script tag should have `{name}`: {tag}"));
    let value = &tag[start + name.len() + 2..];

    value[..value.find('"').unwrap()].to_owned()
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_same_app_key_generates_same_prefix
#[laravel::test(app = create)]
async fn same_app_key_generates_same_prefix(app: Application) {
    let first = app.get("/page").await.text();
    let second = app.get("/page").await.text();

    assert_eq!(attribute(&first, "data-update-uri"), attribute(&second, "data-update-uri"));
    assert_eq!(attribute(&first, "src"), attribute(&second, "src"));
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_update_path_uses_prefix
#[laravel::test(app = create)]
async fn update_path_uses_prefix(app: Application) {
    assert_eq!(UPDATE_URI, "/livewire/update");
    assert_eq!(attribute(&app.get("/page").await.text(), "data-update-uri"), UPDATE_URI);

    // The path is a real route: a well-formed request with a bad checksum is answered by the
    // handler (419), where a path without a route would be a 404.
    let snapshot = json!({ "data": {}, "memo": { "id": "abc", "name": "missing" }, "checksum": "nope" }).to_string();
    let request = json!({ "components": [{ "snapshot": snapshot, "updates": {}, "calls": [] }] });
    app.post(UPDATE_URI).header("X-Livewire", "true").json(request).await.assert_status(419);
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_script_path_uses_prefix
#[laravel::test(app = create)]
async fn script_path_uses_prefix(app: Application) {
    let tag = app.get("/page").await.text();
    let prefix = attribute(&tag, "data-module-url");

    assert_eq!(prefix, "/vendor/livewire");
    assert_eq!(attribute(&tag, "src"), format!("{prefix}/livewire.js"));

    app.get(format!("{prefix}/livewire.js")).await.assert_ok();
    app.get(format!("{prefix}/livewire.min.js")).await.assert_ok();
}
