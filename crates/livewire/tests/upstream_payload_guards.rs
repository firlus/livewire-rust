//! Translated from upstream `src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php`.
//!
//! Upstream sets `livewire.payload.*` at the start of each test. Here the limits are part of
//! the application's configuration, so each test names the application it needs. The tests
//! that post to the update endpoint need the component registered, which is why the file
//! builds its own applications instead of using `common::create`.

use laravel::Result;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use livewire::{Call, LivewireConfig, LivewireServiceProvider, PayloadTooLarge, TooManyCalls, TooManyComponents, UPDATE_URI};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// PHP: `PayloadGuardComponent`.
#[derive(Default, Serialize, Deserialize)]
struct PayloadGuardComponent {
    count: i64,
    #[serde(default)]
    name: String,
}

#[livewire::component(name = "payload-guard")]
impl PayloadGuardComponent {
    pub fn increment(&mut self) {
        self.count += 1;
    }

    fn render(&self) -> Html {
        Html::raw(format!("<div>{}</div>", self.count))
    }
}

/// PHP: `config()->set('livewire.payload.…', …)`.
fn create_with(change: fn(&mut LivewireConfig)) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<PayloadGuardComponent>());
        })
        .with_config(move |config, _| change(config.section_mut::<LivewireConfig>()))
        .create()
}

fn max_size_1_kb() -> Application {
    create_with(|config| config.max_payload_size = Some(1024))
}

fn max_size_1_mb() -> Application {
    create_with(|config| config.max_payload_size = Some(1024 * 1024))
}

fn no_max_size() -> Application {
    create_with(|config| config.max_payload_size = None)
}

fn max_components_2() -> Application {
    create_with(|config| config.max_components = Some(2))
}

fn max_components_10() -> Application {
    create_with(|config| config.max_components = Some(10))
}

fn no_max_components() -> Application {
    create_with(|config| config.max_components = None)
}

fn max_calls_3() -> Application {
    create_with(|config| config.max_calls = Some(3))
}

fn max_calls_5() -> Application {
    create_with(|config| config.max_calls = Some(5))
}

fn no_max_calls() -> Application {
    create_with(|config| config.max_calls = None)
}

async fn post(app: &Application, components: Value) -> TestResponse {
    app.post(UPDATE_URI).header("X-Livewire", "true").json(json!({ "components": components })).await
}

/// A request body of exactly `size` bytes that updates `name` on the given snapshot.
fn body_of(snapshot: &str, size: usize) -> String {
    let body = |name: &str| json!({ "components": [{ "snapshot": snapshot, "updates": { "name": name }, "calls": [] }] }).to_string();
    let body = body(&"a".repeat(size - body("").len()));
    assert_eq!(body.len(), size);

    body
}

/// The `count` in the snapshot a response carries for its first component.
fn count_in(response: &TestResponse) -> Value {
    let snapshot = response.json()["components"][0]["snapshot"].as_str().expect("the response should carry a snapshot").to_owned();
    let snapshot: Value = serde_json::from_str(&snapshot).expect("the snapshot should be JSON");

    snapshot["data"]["count"].clone()
}

fn increments(count: usize) -> Value {
    json!(vec![json!({ "method": "increment", "params": [], "metadata": {} }); count])
}

// upstream: src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php :: test_rejects_payload_exceeding_max_size
#[laravel::test(app = max_size_1_kb)]
async fn rejects_payload_exceeding_max_size(app: Application) -> Result<()> {
    let snapshot = json!({ "data": {}, "memo": { "id": "test", "name": "test" }, "checksum": "test" }).to_string();

    let response = post(&app, json!([{ "snapshot": snapshot, "updates": { "name": "a".repeat(2048) }, "calls": [] }])).await;

    response.assert_error::<PayloadTooLarge>();
    response.assert_error_where(|error: &PayloadTooLarge| error.max == 1024 && error.to_string().contains("payload.max_size"));

    // The comparison is "greater than": a body of exactly the limit is let through, one byte
    // more is not.
    let snapshot = livewire(PayloadGuardComponent::default()).await?.encoded().to_owned();
    let request = |body: String| app.post(UPDATE_URI).header("X-Livewire", "true").header("content-type", "application/json").body(body);

    request(body_of(&snapshot, 1024)).await.assert_ok();
    request(body_of(&snapshot, 1025)).await.assert_error::<PayloadTooLarge>();

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php :: test_allows_payload_within_max_size
#[laravel::test(app = max_size_1_mb)]
async fn allows_payload_within_max_size(app: Application) -> Result<()> {
    let component = livewire(PayloadGuardComponent::default()).await?;
    let snapshot = component.encoded().to_owned();

    // Should not fail
    let component = component.call("increment", []).await?;

    assert_eq!(component.get("count"), Some(json!(1)));

    // `Livewire::test` does not pass the size check upstream either; the endpoint does.
    let response = post(&app, json!([{ "snapshot": snapshot, "updates": {}, "calls": increments(1) }])).await;
    response.assert_ok();
    assert_eq!(count_in(&response), json!(1));

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php :: test_payload_size_limit_can_be_disabled
#[laravel::test(app = no_max_size)]
async fn payload_size_limit_can_be_disabled(app: Application) -> Result<()> {
    let component = livewire(PayloadGuardComponent::default()).await?;
    let snapshot = component.encoded().to_owned();

    // Should not fail even with no limit
    let component = component.call("increment", []).await?;

    assert_eq!(component.get("count"), Some(json!(1)));

    // A body larger than the default limit of 1 MiB is answered.
    let response = app
        .post(UPDATE_URI)
        .header("X-Livewire", "true")
        .header("content-type", "application/json")
        .body(body_of(&snapshot, 1024 * 1024 + 4096))
        .await;
    response.assert_ok();

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php :: test_rejects_too_many_components
#[laravel::test(app = max_components_2)]
async fn rejects_too_many_components(app: Application) {
    // Upstream's three snapshots are `{}`. Here a snapshot's shape is checked before the
    // components are counted, so they look like snapshots; their checksums are not ours.
    let component = || {
        let snapshot = json!({ "data": {}, "memo": { "id": "test", "name": "payload-guard" }, "checksum": "test" }).to_string();
        json!({ "snapshot": snapshot, "updates": {}, "calls": [] })
    };

    // Create a request with 3 components (exceeds limit of 2)
    let response = post(&app, json!([component(), component(), component()])).await;

    response.assert_error::<TooManyComponents>();
    response.assert_error_where(|error: &TooManyComponents| {
        error.count == 3 && error.max == 2 && error.to_string().contains("payload.max_components")
    });

    // Exactly the limit is counted through to the snapshots: these are refused as corrupt.
    post(&app, json!([component(), component()])).await.assert_status(419);
}

// upstream: src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php :: test_allows_components_within_limit
#[laravel::test(app = max_components_10)]
async fn allows_components_within_limit(app: Application) -> Result<()> {
    let component = livewire(PayloadGuardComponent::default()).await?;
    let snapshot = component.encoded().to_owned();

    // Single component should be fine
    let component = component.call("increment", []).await?;

    assert_eq!(component.get("count"), Some(json!(1)));

    // So are ten in one request, and eleven are not.
    let components = |count: usize| json!(vec![json!({ "snapshot": snapshot, "updates": {}, "calls": increments(1) }); count]);
    let response = post(&app, components(10)).await;
    response.assert_ok();
    assert_eq!(response.json()["components"].as_array().map(Vec::len), Some(10));
    post(&app, components(11)).await.assert_error::<TooManyComponents>();

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php :: test_max_components_limit_can_be_disabled
#[laravel::test(app = no_max_components)]
async fn max_components_limit_can_be_disabled(app: Application) -> Result<()> {
    let component = livewire(PayloadGuardComponent::default()).await?;
    let snapshot = component.encoded().to_owned();

    // Should work with no limit
    let component = component.call("increment", []).await?;

    assert_eq!(component.get("count"), Some(json!(1)));

    // More components than the default limit of 200 are answered.
    let response = post(&app, json!(vec![json!({ "snapshot": snapshot, "updates": {}, "calls": [] }); 201])).await;
    response.assert_ok();
    assert_eq!(response.json()["components"].as_array().map(Vec::len), Some(201));

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php :: test_rejects_too_many_calls
#[laravel::test(app = max_calls_3)]
async fn rejects_too_many_calls(app: Application) -> Result<()> {
    // First mount the component to get a valid snapshot
    let component = livewire(PayloadGuardComponent::default()).await?;
    let snapshot = component.encoded().to_owned();

    // Send a request with 4 calls (exceeds limit of 3)
    let response = post(&app, json!([{ "snapshot": snapshot, "updates": {}, "calls": increments(4) }])).await;

    response.assert_error::<TooManyCalls>();
    response.assert_error_where(|error: &TooManyCalls| error.count == 4 && error.max == 3 && error.to_string().contains("payload.max_calls"));

    // The same through the test harness, where upstream checks the limit too.
    let Err(error) = component.update(Map::new(), vec![Call::new("increment", []); 4]).await else {
        panic!("four calls should be too many");
    };
    assert!(error.is::<TooManyCalls>(), "{error}");

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php :: test_allows_calls_within_limit
#[laravel::test(app = max_calls_5)]
async fn allows_calls_within_limit(_app: Application) -> Result<()> {
    let component = livewire(PayloadGuardComponent::default()).await?;

    // Make 3 calls (within limit of 5)
    let component = component.call("increment", []).await?.call("increment", []).await?.call("increment", []).await?;

    assert_eq!(component.get("count"), Some(json!(3)));

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php :: test_max_calls_limit_can_be_disabled
#[laravel::test(app = no_max_calls)]
async fn max_calls_limit_can_be_disabled(_app: Application) -> Result<()> {
    let component = livewire(PayloadGuardComponent::default()).await?;

    // Should work with no limit
    let mut component = component;
    for _ in 0..5 {
        component = component.call("increment", []).await?;
    }

    assert_eq!(component.get("count"), Some(json!(5)));

    // More calls in one request than the default limit of 50.
    let component = component.update(Map::new(), vec![Call::new("increment", []); 51]).await?;
    assert_eq!(component.get("count"), Some(json!(56)));

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php :: test_allows_exactly_max_calls
#[laravel::test(app = max_calls_3)]
async fn allows_exactly_max_calls(app: Application) -> Result<()> {
    let component = livewire(PayloadGuardComponent::default()).await?;
    let snapshot = component.encoded().to_owned();

    // Exactly 3 calls should be allowed
    let component = component.call("increment", []).await?.call("increment", []).await?.call("increment", []).await?;

    assert_eq!(component.get("count"), Some(json!(3)));

    // Upstream's three calls are three requests of one call each. Three in one request are
    // what the limit is about.
    let component = component.update(Map::new(), vec![Call::new("increment", []); 3]).await?;
    assert_eq!(component.get("count"), Some(json!(6)));

    let response = post(&app, json!([{ "snapshot": snapshot, "updates": {}, "calls": increments(3) }])).await;
    response.assert_ok();
    assert_eq!(count_in(&response), json!(3));

    Ok(())
}

// upstream: src/Mechanisms/HandleRequests/PayloadGuardsUnitTest.php :: test_exception_messages_include_config_keys
#[test]
fn exception_messages_include_config_keys() {
    let payload = PayloadTooLarge { size: 2048, max: 1024 }.to_string();
    assert!(payload.contains("payload.max_size"), "{payload}");
    assert!(payload.contains("2KB"), "{payload}");
    assert!(payload.contains("1KB"), "{payload}");

    let components = TooManyComponents { count: 30, max: 20 }.to_string();
    assert!(components.contains("payload.max_components"), "{components}");
    assert!(components.contains("30"), "{components}");
    assert!(components.contains("20"), "{components}");

    let calls = TooManyCalls { count: 60, max: 50 }.to_string();
    assert!(calls.contains("payload.max_calls"), "{calls}");
    assert!(calls.contains("60"), "{calls}");
    assert!(calls.contains("50"), "{calls}");
}
