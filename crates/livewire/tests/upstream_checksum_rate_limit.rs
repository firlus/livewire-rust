//! Translated from upstream `src/Mechanisms/HandleComponents/ChecksumRateLimitUnitTest.php`.
//!
//! Upstream calls `Checksum::verify` directly and reads the failure count from Laravel's
//! `RateLimiter` (`livewire-checksum-failures:<ip>`). Here the count is private to the
//! Livewire service, so every test goes through the update endpoint and observes the count by
//! the request that is first refused with a 429: with a limit of `n`, the address is refused
//! once it has `n` failures. That is why each test picks its own limit, and why the file
//! builds its own applications instead of using `common::create`.

use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use livewire::{Component, CorruptComponentPayload, LivewireConfig, LivewireServiceProvider, TooManyInvalidRequests, UPDATE_URI};
use serde::{Deserialize, Serialize};

/// PHP: `ChecksumRateLimitTestComponent`, registered as `test-component`.
#[derive(Default, Serialize, Deserialize)]
struct ChecksumRateLimitTestComponent {}

#[livewire::component(name = "test-component")]
impl ChecksumRateLimitTestComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

fn create_with(max_failures: u32) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_DEBUG", "false")
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<ChecksumRateLimitTestComponent>());
        })
        .with_config(move |config, _| config.section_mut::<LivewireConfig>().max_checksum_failures = max_failures)
        .create()
}

/// The default: 10 failures.
fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_DEBUG", "false")
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<ChecksumRateLimitTestComponent>());
        })
        .create()
}

fn limit_1() -> Application {
    create_with(1)
}

fn limit_3() -> Application {
    create_with(3)
}

fn limit_5() -> Application {
    create_with(5)
}

/// PHP: the snapshot with `'checksum' => 'invalid-checksum'`.
fn invalid_snapshot() -> String {
    json!({
        "data": { "foo": "bar" },
        "memo": { "id": "abc", "name": ChecksumRateLimitTestComponent::NAME, "release": "a-a-a" },
        "checksum": "invalid-checksum",
    })
    .to_string()
}

/// A snapshot this application signed.
async fn valid_snapshot() -> laravel::Result<String> {
    Ok(livewire(ChecksumRateLimitTestComponent::default()).await?.encoded().to_owned())
}

/// One request that updates the given snapshots, one component each.
async fn post(app: &Application, snapshots: &[&str]) -> TestResponse {
    let components: Vec<_> =
        snapshots.iter().map(|snapshot| json!({ "snapshot": snapshot, "updates": {}, "calls": [] })).collect();

    app.post(UPDATE_URI).header("X-Livewire", "true").json(json!({ "components": components })).await
}

// upstream: src/Mechanisms/HandleComponents/ChecksumRateLimitUnitTest.php :: test_checksum_failure_is_recorded
#[laravel::test(app = limit_1)]
async fn checksum_failure_is_recorded(app: Application) -> laravel::Result<()> {
    let valid = valid_snapshot().await?;
    post(&app, &[&valid]).await.assert_ok();

    post(&app, &[&invalid_snapshot()]).await.assert_status(419).assert_error::<CorruptComponentPayload>();

    // With a limit of one, the one recorded failure is what refuses the next request.
    post(&app, &[&valid]).await.assert_status(429);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/ChecksumRateLimitUnitTest.php :: test_multiple_failures_are_tracked
#[laravel::test(app = limit_5)]
async fn multiple_failures_are_tracked(app: Application) -> laravel::Result<()> {
    let valid = valid_snapshot().await?;

    for _ in 0..4 {
        post(&app, &[&invalid_snapshot()]).await.assert_status(419);
    }

    // Four failures do not reach a limit of five ...
    post(&app, &[&valid]).await.assert_ok();

    // ... and the fifth does.
    post(&app, &[&invalid_snapshot()]).await.assert_status(419);
    post(&app, &[&valid]).await.assert_status(429);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/ChecksumRateLimitUnitTest.php :: test_blocks_after_max_failures
#[laravel::test(app = create)]
async fn blocks_after_max_failures(app: Application) {
    // Hit the rate limit (10 failures across 10 requests)
    for _ in 0..10 {
        post(&app, &[&invalid_snapshot()]).await.assert_status(419);
    }

    // Next attempt should be refused as too many requests
    let response = post(&app, &[&invalid_snapshot()]).await;
    response.assert_status(429).assert_error::<TooManyInvalidRequests>();
    response.assert_error_where(|error: &TooManyInvalidRequests| error.to_string().contains("Too many invalid Livewire requests"));
}

// upstream: src/Mechanisms/HandleComponents/ChecksumRateLimitUnitTest.php :: test_valid_checksum_does_not_record_failure
#[laravel::test(app = limit_1)]
async fn valid_checksum_does_not_record_failure(app: Application) -> laravel::Result<()> {
    let valid = valid_snapshot().await?;

    // With a limit of one, a single recorded failure would refuse the next request.
    for _ in 0..3 {
        post(&app, &[&valid]).await.assert_ok();
    }

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/ChecksumRateLimitUnitTest.php :: test_rate_limit_blocks_even_valid_requests_when_limit_exceeded
#[laravel::test(app = create)]
async fn rate_limit_blocks_even_valid_requests_when_limit_exceeded(app: Application) -> laravel::Result<()> {
    let valid = valid_snapshot().await?;
    post(&app, &[&valid]).await.assert_ok();

    // First, exceed the rate limit with invalid requests
    for _ in 0..10 {
        post(&app, &[&invalid_snapshot()]).await.assert_status(419);
    }

    // Now try with a valid checksum - should still be blocked
    post(&app, &[&valid]).await.assert_status(429).assert_error::<TooManyInvalidRequests>();

    // Another address is not.
    app.post(UPDATE_URI)
        .with_ip([203, 0, 113, 7])
        .header("X-Livewire", "true")
        .json(json!({ "components": [{ "snapshot": valid, "updates": {}, "calls": [] }] }))
        .await
        .assert_ok();

    // And the blocked address cannot pass itself off as another one.
    app.post(UPDATE_URI)
        .header("X-Livewire", "true")
        .header("X-Forwarded-For", "203.0.113.7")
        .json(json!({ "components": [{ "snapshot": valid, "updates": {}, "calls": [] }] }))
        .await
        .assert_status(429);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/ChecksumRateLimitUnitTest.php :: test_rate_limit_is_only_checked_once_per_request
#[laravel::test(app = limit_3)]
async fn rate_limit_is_only_checked_once_per_request(app: Application) -> laravel::Result<()> {
    let valid = valid_snapshot().await?;
    let invalid = invalid_snapshot();

    // Verifying three components is one check: a request counts once against the limit of
    // three, however many of its components are corrupt.
    post(&app, &[&valid, &valid, &valid]).await.assert_ok();
    post(&app, &[&invalid, &invalid, &invalid]).await.assert_status(419);
    post(&app, &[&valid, &invalid, &invalid]).await.assert_status(419);

    // Two failures so far, not six.
    post(&app, &[&valid, &valid, &valid]).await.assert_ok();
    post(&app, &[&invalid]).await.assert_status(419);
    post(&app, &[&valid]).await.assert_status(429);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/ChecksumRateLimitUnitTest.php :: test_rate_limit_is_checked_again_on_new_request
#[laravel::test(app = limit_1)]
async fn rate_limit_is_checked_again_on_new_request(app: Application) -> laravel::Result<()> {
    let valid = valid_snapshot().await?;

    // First request - verify multiple components. The second one fails after the request
    // was let in.
    post(&app, &[&valid, &invalid_snapshot()]).await.assert_status(419);

    // Second request - the limit is looked at again, and now refuses.
    post(&app, &[&valid, &valid]).await.assert_status(429);
    post(&app, &[&valid]).await.assert_status(429);

    Ok(())
}
