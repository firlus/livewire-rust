//! Translated from upstream `src/Features/SupportLazyLoading/UnitTest.php`.
//!
//! Upstream's lazy placeholder carries the parameters for `mount` in a signed container of its
//! own, handed back as the argument of `__lazyLoad('...')`. Here the caller builds the
//! component and `mount` takes no parameters, so what a lazy component is mounted with is
//! simply its state, in its own signed snapshot, and `__lazyLoad()` takes no argument.
//!
//! This file builds its own application because one test posts to the update endpoint, for
//! which the components must be registered.

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::LivewireServiceProvider;
use livewire::testing::test_lazy;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// PHP: `LazyAlpha`. PHP's `mount($level)` stores its parameter; here the caller builds the
/// component with it.
#[derive(Default, Serialize, Deserialize)]
struct LazyAlpha {
    level: i64,
    mounts: i64,
}

#[livewire::component(name = "lazy-alpha")]
impl LazyAlpha {
    fn mount(&mut self) {
        self.mounts += 1;
    }

    fn placeholder(&self) -> Html {
        Html::raw("<div>Loading...</div>")
    }

    fn render(&self) -> Html {
        Html::raw(format!("<div>level:{} mounts:{}</div>", self.level, self.mounts))
    }
}

/// PHP: `LazyBeta`.
#[derive(Default, Serialize, Deserialize)]
struct LazyBeta {}

#[livewire::component(name = "lazy-beta")]
impl LazyBeta {
    fn placeholder(&self) -> Html {
        Html::raw("<div>Loading...</div>")
    }

    fn render(&self) -> Html {
        Html::raw("<div>beta</div>")
    }
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<LazyAlpha>().component::<LazyBeta>());
        })
        .create()
}

// upstream: src/Features/SupportLazyLoading/UnitTest.php :: test_a_lazy_component_loads_with_its_own_mount_params
#[laravel::test(app = create)]
async fn a_lazy_component_loads_with_its_own_mount_params(_app: Application) -> Result<()> {
    let component = test_lazy(LazyAlpha { level: 5, ..Default::default() }).await?;

    // The placeholder asks to be loaded, and `mount` has not run.
    assert!(component.html().contains(r#"x-intersect="$wire.__lazyLoad()""#), "{}", component.html());
    let component = component.assert_see("Loading...").assert_dont_see("level:5").assert_set("mounts", 0);

    component.call("__lazyLoad", []).await?.assert_see("level:5").assert_dont_see("Loading...");

    Ok(())
}

// upstream: src/Features/SupportLazyLoading/UnitTest.php :: test_a_repeat_lazy_load_call_is_ignored_after_the_component_has_loaded
#[laravel::test(app = create)]
async fn a_repeat_lazy_load_call_is_ignored_after_the_component_has_loaded(_app: Application) -> Result<()> {
    let component = test_lazy(LazyAlpha { level: 5, ..Default::default() }).await?;

    component
        .call("__lazyLoad", [])
        .await?
        .assert_see("level:5")
        .call("__lazyLoad", [])
        .await?
        .assert_see("level:5")
        .assert_see("mounts:1")
        .call("__lazyLoad", [])
        .await?
        .assert_see("level:5")
        .assert_see("mounts:1");

    Ok(())
}

// upstream: src/Features/SupportLazyLoading/UnitTest.php :: test_a_mount_params_container_is_scoped_to_its_own_component
#[laravel::test(app = create)]
async fn a_mount_params_container_is_scoped_to_its_own_component(app: Application) -> Result<()> {
    let load = async |snapshot: String| {
        app.post(livewire::UPDATE_URI)
            .header("X-Livewire", "true")
            .json(json!({ "components": [{
                "snapshot": snapshot,
                "updates": {},
                "calls": [{ "method": "__lazyLoad", "params": [], "metadata": {} }],
            }] }))
            .await
    };

    // What `lazy-alpha` is to be mounted with travels in its snapshot.
    let alpha = test_lazy(LazyAlpha { level: 1, ..Default::default() }).await?;
    let mut snapshot: Value = serde_json::from_str(alpha.encoded()).unwrap();

    // As it is, it loads `lazy-alpha`.
    let response = load(snapshot.to_string()).await;
    response.assert_ok();
    assert!(response.json()["components"][0]["effects"]["html"].as_str().unwrap().contains("level:1 mounts:1"));

    // Handed to `lazy-beta`, it is refused as corrupt.
    snapshot["memo"]["name"] = json!("lazy-beta");
    let response = load(snapshot.to_string()).await;
    assert_eq!(response.status().as_u16(), 419, "{}", response.text());

    Ok(())
}
