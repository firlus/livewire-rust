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
use livewire::testing::{mounting, test as livewire, test_lazy};
use livewire::{Context, LivewireServiceProvider};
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

/// PHP: `BasicLazyComponent`, with `#[Lazy]`.
#[derive(Default, Serialize, Deserialize)]
struct BasicLazyComponent {}

#[livewire::component(name = "lazy-component", lazy)]
impl BasicLazyComponent {
    fn placeholder(&self) -> Html {
        Html::raw("<div>Loading...</div>")
    }

    fn render(&self) -> Html {
        Html::raw("<div>Hello world!</div>")
    }
}

/// PHP: `BasicDeferComponent`, with `#[Defer]`.
#[derive(Default, Serialize, Deserialize)]
struct BasicDeferComponent {}

#[livewire::component(name = "defer-component", defer)]
impl BasicDeferComponent {
    fn placeholder(&self) -> Html {
        Html::raw("<div>Loading...</div>")
    }

    fn render(&self) -> Html {
        Html::raw("<div>Hello world!</div>")
    }
}

/// PHP: the anonymous component that renders `<livewire:lazy-component />`.
#[derive(Default, Serialize, Deserialize)]
struct RendersLazyComponent {}

#[livewire::component(name = "renders-lazy-component")]
impl RendersLazyComponent {
    async fn render(&self, context: &Context<'_>) -> Result<Html> {
        let child = context.child("lazy-component", BasicLazyComponent::default()).await?;

        Ok(Html::raw(format!("<div>{child}</div>")))
    }
}

/// PHP: the anonymous component that is not lazy.
#[derive(Default, Serialize, Deserialize)]
struct NotLazy {}

#[livewire::component(name = "not-lazy")]
impl NotLazy {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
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

// upstream: src/Features/SupportLazyLoading/UnitTest.php :: test_can_disable_lazy_loading_during_unit_tests
#[laravel::test(app = create)]
async fn can_disable_lazy_loading_during_unit_tests(_app: Application) -> Result<()> {
    mounting().without_lazy_loading().test(RendersLazyComponent::default()).await?.assert_dont_see("Loading...").assert_see("Hello world!");

    // Without the switch the child is lazy, so the switch is what the assertions above show.
    livewire(RendersLazyComponent::default()).await?.assert_see("Loading...").assert_dont_see("Hello world!");

    Ok(())
}

// upstream: src/Features/SupportLazyLoading/UnitTest.php :: test_can_disable_lazy_loading_with_lazy_false_parameter
#[laravel::test(app = create)]
async fn can_disable_lazy_loading_with_lazy_false_parameter(_app: Application) -> Result<()> {
    mounting().lazy(false).test(BasicLazyComponent::default()).await?.assert_dont_see("Loading...").assert_see("Hello world!");

    Ok(())
}

// upstream: src/Features/SupportLazyLoading/UnitTest.php :: test_can_disable_deferred_loading_with_defer_false_parameter
#[laravel::test(app = create)]
async fn can_disable_deferred_loading_with_defer_false_parameter(_app: Application) -> Result<()> {
    mounting().defer(false).test(BasicDeferComponent::default()).await?.assert_dont_see("Loading...").assert_see("Hello world!");

    Ok(())
}

// upstream: src/Features/SupportLazyLoading/UnitTest.php :: test_lazy_false_does_not_affect_defer_attribute
#[laravel::test(app = create)]
async fn lazy_false_does_not_affect_defer_attribute(_app: Application) -> Result<()> {
    let component = mounting().lazy(false).test(BasicDeferComponent::default()).await?;

    // Still deferred: the placeholder loads the component as soon as the page has.
    assert!(component.html().contains(r#"x-init="$wire.__lazyLoad()""#), "{}", component.html());
    component.assert_see("Loading...").assert_dont_see("Hello world!");

    Ok(())
}

// upstream: src/Features/SupportLazyLoading/UnitTest.php :: test_defer_false_does_not_affect_lazy_attribute
#[laravel::test(app = create)]
async fn defer_false_does_not_affect_lazy_attribute(_app: Application) -> Result<()> {
    let component = mounting().defer(false).test(BasicLazyComponent::default()).await?;

    // Still lazy: the placeholder loads the component when it scrolls into view.
    assert!(component.html().contains(r#"x-intersect="$wire.__lazyLoad()""#), "{}", component.html());
    component.assert_see("Loading...").assert_dont_see("Hello world!");

    Ok(())
}

// upstream: src/Features/SupportLazyLoading/UnitTest.php :: test_a_lazy_load_call_on_a_non_lazy_component_is_not_claimed
#[laravel::test(app = create)]
async fn a_lazy_load_call_on_a_non_lazy_component_is_not_claimed(_app: Application) -> Result<()> {
    let Err(error) = livewire(NotLazy::default()).await?.call("__lazyLoad", [json!("invalid")]).await else {
        panic!("`__lazyLoad` should not be callable on a component that is not lazy");
    };

    // PHP: `MethodNotFoundException`.
    assert!(error.is::<livewire::MethodNotFound>(), "{error}");
    assert_eq!(error.status().as_u16(), 404, "{error}");

    // A component that is lazy by its own declaration but was mounted in full has no such
    // method either.
    let Err(error) = mounting().lazy(false).test(BasicLazyComponent::default()).await?.call("__lazyLoad", []).await else {
        panic!("`__lazyLoad` should not be callable on a component that was mounted in full");
    };
    assert!(error.is::<livewire::MethodNotFound>(), "{error}");

    Ok(())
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
