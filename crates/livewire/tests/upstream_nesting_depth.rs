//! Translated from upstream `src/Mechanisms/HandleComponents/NestingDepthUnitTest.php`.
//!
//! Upstream sets `livewire.payload.max_nesting_depth` at the start of each test. Here the
//! limit is part of the application's configuration, so each limit has its own application.

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use livewire::{LivewireConfig, LivewireServiceProvider, PathTooDeep};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// PHP: `NestingDepthComponent`. `$data = []` is used as a map.
#[derive(Default, Serialize, Deserialize)]
struct NestingDepthComponent {
    data: Map<String, Value>,
}

#[livewire::component]
impl NestingDepthComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `config()->set('livewire.payload.max_nesting_depth', $depth)`.
fn create_with(depth: Option<usize>) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new());
        })
        .with_config(move |config, _| config.section_mut::<LivewireConfig>().max_nesting_depth = depth)
        .create()
}

fn depth_10() -> Application {
    create_with(Some(10))
}

fn depth_5() -> Application {
    create_with(Some(5))
}

fn depth_3() -> Application {
    create_with(Some(3))
}

fn depth_1() -> Application {
    create_with(Some(1))
}

fn no_limit() -> Application {
    create_with(None)
}

/// PHP: `expectException(MaxNestingDepthExceededException::class)` with
/// `expectExceptionMessage('max_nesting_depth')`.
async fn assert_too_deep(path: &str) -> Result<()> {
    let Err(error) = livewire(NestingDepthComponent::default()).await?.set(path, "value").await else {
        panic!("`{path}` should be too deep");
    };

    assert!(error.is::<PathTooDeep>(), "{error}");
    assert!(error.to_string().contains("max_nesting_depth"), "{error}");

    // `$set` is the other way the browser names a property path.
    let Err(error) = livewire(NestingDepthComponent::default()).await?.call("$set", [json!(path), json!("value")]).await else {
        panic!("`{path}` should be too deep for `$set`");
    };
    assert!(error.is::<PathTooDeep>(), "{error}");

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/NestingDepthUnitTest.php :: test_rejects_property_paths_exceeding_max_depth
#[laravel::test(app = depth_10)]
async fn rejects_property_paths_exceeding_max_depth(_app: Application) -> Result<()> {
    assert_too_deep(&format!("data{}", ".a".repeat(15))).await // 16 levels
}

// upstream: src/Mechanisms/HandleComponents/NestingDepthUnitTest.php :: test_allows_property_paths_within_max_depth
#[laravel::test(app = depth_10)]
async fn allows_property_paths_within_max_depth(_app: Application) -> Result<()> {
    let component = livewire(NestingDepthComponent::default()).await?.set("data.level1.level2.level3", "nested value").await?; // 4 levels

    assert_eq!(component.get("data.level1.level2.level3"), Some(json!("nested value")));

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/NestingDepthUnitTest.php :: test_allows_exactly_max_depth
#[laravel::test(app = depth_5)]
async fn allows_exactly_max_depth(_app: Application) -> Result<()> {
    let component = livewire(NestingDepthComponent::default()).await?.set("data.a.b.c.d", "value").await?; // Exactly 5 levels

    assert_eq!(component.get("data.a.b.c.d"), Some(json!("value")));

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/NestingDepthUnitTest.php :: test_rejects_one_over_max_depth
#[laravel::test(app = depth_5)]
async fn rejects_one_over_max_depth(_app: Application) -> Result<()> {
    assert_too_deep("data.a.b.c.d.e").await // 6 levels
}

// upstream: src/Mechanisms/HandleComponents/NestingDepthUnitTest.php :: test_depth_limit_can_be_disabled
#[laravel::test(app = no_limit)]
async fn depth_limit_can_be_disabled(_app: Application) -> Result<()> {
    let path = format!("data{}", ".x".repeat(20)); // 21 levels

    // Should not fail even with very deep path
    let component = livewire(NestingDepthComponent::default()).await?.set(&path, "deep value").await?;

    assert_eq!(component.get(&path), Some(json!("deep value")));

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/NestingDepthUnitTest.php :: test_depth_limit_can_be_customized
#[laravel::test(app = depth_3)]
async fn depth_limit_can_be_customized(_app: Application) -> Result<()> {
    assert_too_deep("data.a.b.c").await // 4 levels, exceeds 3
}

// upstream: src/Mechanisms/HandleComponents/NestingDepthUnitTest.php :: test_single_level_property_always_works
#[laravel::test(app = depth_1)]
async fn single_level_property_always_works(_app: Application) -> Result<()> {
    let component = livewire(NestingDepthComponent::default()).await?.set("data", json!({ "foo": "bar" })).await?; // 1 level

    assert_eq!(component.get("data"), Some(json!({ "foo": "bar" })));

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/NestingDepthUnitTest.php :: test_deep_nesting_attack_is_blocked_quickly
#[laravel::test(app = depth_10)]
async fn deep_nesting_attack_is_blocked_quickly(_app: Application) -> Result<()> {
    let start = std::time::Instant::now();
    let mut rejected = 0;

    // Attempt the attack from the vulnerability report
    let prefix = format!("data{}", ".a".repeat(100)); // 101 levels deep

    for i in 0..100 {
        // A step consumes the component, so each attempt gets a new one.
        let component = livewire(NestingDepthComponent::default()).await?;
        if let Err(error) = component.set(&format!("{prefix}{i}"), 1).await {
            assert!(error.is::<PathTooDeep>(), "{error}");
            rejected += 1;
        }
    }

    let elapsed = start.elapsed();

    // All should have been rejected
    assert_eq!(rejected, 100);

    // Should fail fast (< 1 second), not hang for 20 seconds
    assert!(elapsed.as_secs_f64() < 1.0, "Attack took {elapsed:?} - should be blocked instantly");

    Ok(())
}
