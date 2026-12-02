//! Translated from upstream `src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php`.
//!
//! Upstream's `EndpointResolver` is [`livewire::Paths`] here, read from the resolved
//! [`livewire::Livewire`] with `paths()`. Upstream always derives the prefix of Livewire's
//! endpoints from the application key (`/livewire-<8 hex digits>`); here that is opt-in
//! (`LivewireConfig::hash_endpoint_prefix`) and the default prefix is `/livewire`. The tests
//! run in an application that opts in, so they assert the hashed paths as upstream does.
//!
//! Besides comparing strings as upstream does, each test asks the application for the path, so
//! a path that is advertised but not routed fails.
//!
//! The page that shows the script tag needs a route, so the file builds its own application
//! instead of using `common::create`.

use laravel::Result;
use laravel::container::resolve;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::{LivewireConfig, LivewireServiceProvider, Paths};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A component to send to the update endpoint.
#[derive(Default, Serialize, Deserialize)]
struct Empty {}

#[livewire::component(name = "empty")]
impl Empty {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<Empty>());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/page", async || livewire::scripts());
            });
        })
}

/// An application whose endpoint prefix is derived from its key, as upstream's always is.
fn hashed() -> ApplicationBuilder {
    configure().with_config(|config, _| config.section_mut::<LivewireConfig>().hash_endpoint_prefix = true)
}

fn create() -> Application {
    hashed().create()
}

/// PHP: `config()->set('app.key', 'base64:' . base64_encode('different-key-for-testing'))`,
/// with a key of the 32 bytes the framework's encrypter wants.
const DIFFERENT_KEY: &str = "base64:ZGlmZmVyZW50LWtleS1mb3ItdGVzdGluZy0xMjM0NTY=";

/// The application without the opt-in.
fn plain() -> Application {
    configure().create()
}

/// PHP: `EndpointResolver`.
async fn paths() -> Result<Paths> {
    Ok(resolve::<livewire::Livewire>().await?.paths().clone())
}

/// The value of an attribute of the script tag.
fn attribute(tag: &str, name: &str) -> String {
    let start = tag.find(&format!("{name}=\"")).unwrap_or_else(|| panic!("the script tag should have `{name}`: {tag}"));
    let value = &tag[start + name.len() + 2..];

    value[..value.find('"').unwrap()].to_owned()
}

/// Whether `prefix` is `/livewire-` and eight lowercase hex digits. PHP: the regular expression
/// `/^\/livewire-[a-f0-9]{8}$/`.
fn is_hashed(prefix: &str) -> bool {
    prefix.strip_prefix("/livewire-").is_some_and(|hash| {
        hash.len() == 8 && hash.chars().all(|character| character.is_ascii_digit() || ('a'..='f').contains(&character))
    })
}

/// The body of an update request that changes nothing.
async fn update_request() -> Result<serde_json::Value> {
    let snapshot = livewire::testing::test(Empty::default()).await?.encoded().to_owned();

    Ok(json!({ "components": [{ "snapshot": snapshot, "updates": {}, "calls": [] }] }))
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_generates_unique_prefix_from_app_key
#[laravel::test(app = create)]
async fn generates_unique_prefix_from_app_key(app: Application) -> Result<()> {
    let prefix = paths().await?.prefix;

    assert!(prefix.starts_with("/livewire-"), "{prefix}");
    assert!(is_hashed(&prefix), "{prefix}");

    // The digits are upstream's: the start of sha256(app.key . 'livewire-endpoint').
    let key = laravel::config().app.key.clone().expect("the test application has a key");
    let hash = hex::encode(Sha256::digest(format!("{key}livewire-endpoint")));
    assert_eq!(prefix, format!("/livewire-{}", &hash[..8]));

    // And the page tells the client.
    assert_eq!(attribute(&app.get("/page").await.text(), "data-module-url"), prefix);

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_same_app_key_generates_same_prefix
#[laravel::test(app = create)]
async fn same_app_key_generates_same_prefix(app: Application) -> Result<()> {
    let first = paths().await?.prefix;
    let second = paths().await?.prefix;

    assert_eq!(first, second);

    // Another application with the same key has the same prefix.
    let key = laravel::config().app.key.clone().expect("the test application has a key");
    let twin = hashed().with_env("APP_KEY", &key).create();
    assert_eq!(attribute(&twin.get("/page").await.text(), "data-module-url"), first);
    assert_eq!(attribute(&app.get("/page").await.text(), "data-module-url"), first);

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_different_app_keys_generate_different_prefixes
#[laravel::test(app = create)]
async fn different_app_keys_generate_different_prefixes(_app: Application) -> Result<()> {
    let first = paths().await?.prefix;

    // The key is fixed when an application is built, so the other key is another application.
    let other = hashed().with_env("APP_KEY", DIFFERENT_KEY).create();
    let second = attribute(&other.get("/page").await.text(), "data-module-url");

    assert!(is_hashed(&second), "{second}");
    assert_ne!(first, second);

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_update_path_uses_prefix
#[laravel::test(app = create)]
async fn update_path_uses_prefix(app: Application) -> Result<()> {
    let paths = paths().await?;

    assert_eq!(paths.update, format!("{}/update", paths.prefix));

    assert_eq!(attribute(&app.get("/page").await.text(), "data-update-uri"), paths.update);
    app.post(paths.update).header("X-Livewire", "true").json(update_request().await?).await.assert_ok();
    // Nothing answers at the well-known path.
    app.post(livewire::UPDATE_URI).header("X-Livewire", "true").json(update_request().await?).await.assert_not_found();

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_script_path_uses_prefix
#[laravel::test(app = create)]
async fn script_path_uses_prefix(app: Application) -> Result<()> {
    let paths = paths().await?;

    assert_eq!(paths.script, format!("{}/livewire.js", paths.prefix));
    assert_eq!(paths.script_min, format!("{}/livewire.min.js", paths.prefix));

    assert_eq!(attribute(&app.get("/page").await.text(), "src"), paths.script);
    app.get(paths.script).await.assert_ok();
    app.get(paths.script_min).await.assert_ok();
    app.get("/livewire/livewire.js").await.assert_not_found();

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_map_path_uses_prefix
#[laravel::test(app = create)]
async fn map_path_uses_prefix(app: Application) -> Result<()> {
    let paths = paths().await?;

    // PHP: `mapPath(csp: false)` and `mapPath(csp: true)`.
    assert_eq!(paths.script_map, format!("{}/livewire.min.js.map", paths.prefix));
    assert_eq!(paths.script_csp_map, format!("{}/livewire.csp.min.js.map", paths.prefix));

    // Both maps, and the CSP build they belong to, are served there and not at the default prefix.
    assert_eq!(paths.script_csp_min, format!("{}/livewire.csp.min.js", paths.prefix));
    app.get(&paths.script_map).await.assert_ok();
    app.get(&paths.script_csp_map).await.assert_ok();
    app.get(&paths.script_csp_min).await.assert_ok();
    app.get("/livewire/livewire.min.js.map").await.assert_not_found();
    app.get("/livewire/livewire.csp.min.js.map").await.assert_not_found();

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_upload_path_uses_prefix
#[laravel::test(app = create)]
async fn upload_path_uses_prefix(app: Application) -> Result<()> {
    let paths = paths().await?;

    assert_eq!(paths.upload, format!("{}/upload-file", paths.prefix));

    // The path is routed: an upload without a signature is refused, not unknown.
    assert_ne!(app.post(paths.upload).await.status().as_u16(), 404);
    app.post("/livewire/upload-file").await.assert_not_found();

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_preview_path_uses_prefix
#[laravel::test(app = create)]
async fn preview_path_uses_prefix(app: Application) -> Result<()> {
    let paths = paths().await?;

    // `preview` leaves out the `/{filename}` upstream's path ends in.
    assert_eq!(paths.preview, format!("{}/preview-file", paths.prefix));

    // With a file name the path is routed: a preview without a signature is refused, not unknown.
    assert_ne!(app.get(format!("{}/photo.png", paths.preview)).await.status().as_u16(), 404);
    app.get("/livewire/preview-file/photo.png").await.assert_not_found();

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/EndpointResolverUnitTest.php :: test_all_paths_share_same_prefix
#[laravel::test(app = create)]
async fn all_paths_share_same_prefix(_app: Application) -> Result<()> {
    let paths = paths().await?;
    let prefix = format!("{}/", paths.prefix);

    assert!(paths.update.starts_with(&prefix));
    assert!(paths.script.starts_with(&prefix));
    assert!(paths.upload.starts_with(&prefix));
    assert!(paths.preview.starts_with(&prefix));
    // Upstream's fifth path, `componentJsPath()`, has no counterpart: see the report.
    assert!(paths.script_min.starts_with(&prefix));
    assert!(paths.script_map.starts_with(&prefix));

    Ok(())
}

/// Not upstream: without the opt-in the prefix is `/livewire`, and [`livewire::UPDATE_URI`] is
/// the update path.
#[laravel::test(app = plain)]
async fn the_prefix_is_fixed_unless_the_application_opts_in(app: Application) -> Result<()> {
    let paths = paths().await?;

    assert_eq!(paths.prefix, "/livewire");
    assert_eq!(paths.update, livewire::UPDATE_URI);
    assert_eq!(paths, Paths::default());
    app.post(livewire::UPDATE_URI).header("X-Livewire", "true").json(update_request().await?).await.assert_ok();

    Ok(())
}
