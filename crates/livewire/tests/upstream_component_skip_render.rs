//! Translated from upstream `src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php`.

mod common;

use laravel::testing::prelude::*;
use laravel::view::Html;
use laravel::{Result, abort_with};
use livewire::testing::test as livewire;
use livewire::{Call, Effects, LivewireServiceProvider};
use serde::{Deserialize, Serialize};
use serde_json::Map;

use crate::common::create;

/// PHP: `ComponentSkipRenderStub`. Its `null-view` is an empty `<div>`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentSkipRenderStub {
    skipped: bool,
}

#[livewire::component]
impl ComponentSkipRenderStub {
    pub fn skip(&mut self, effects: &mut Effects) {
        self.skipped = true;

        effects.skip_render();
    }

    fn render(&self) -> Result<Html> {
        if self.skipped {
            return Err(abort_with(500, "Render should not be called after noop()"));
        }

        Ok(Html::raw("<div></div>"))
    }
}

/// PHP: `ComponentSkipRenderAttributeStub`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentSkipRenderAttributeStub {
    skipped: bool,
}

#[livewire::component]
impl ComponentSkipRenderAttributeStub {
    #[renderless]
    pub fn skip(&mut self) {
        self.skipped = true;
    }

    fn render(&self) -> Result<Html> {
        if self.skipped {
            return Err(abort_with(500, "Render should not be called after noop()"));
        }

        Ok(Html::raw("<div></div>"))
    }
}

/// PHP: `ComponentRenderlessBatchStub`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentRenderlessBatchStub {
    name: String,
    render_should_fail: bool,
}

impl Default for ComponentRenderlessBatchStub {
    fn default() -> Self {
        Self { name: "foo".to_owned(), render_should_fail: false }
    }
}

#[livewire::component]
impl ComponentRenderlessBatchStub {
    #[renderless]
    pub fn renderless_action_attribute(&mut self) {}

    #[renderless]
    #[on("some-event")]
    pub fn renderless_action_event_attribute(&mut self) {}

    pub fn renderless_action_call(&mut self) {}

    #[renderless]
    pub fn renderless_update_name(&mut self) {
        self.name = "bar".to_owned();
    }

    #[renderless]
    pub fn prevent_render(&mut self) {
        self.render_should_fail = true;
    }

    pub fn update_name(&mut self) {
        self.name = "bar".to_owned();
    }

    pub fn skip_render_imperatively(&mut self, effects: &mut Effects) {
        self.render_should_fail = true;

        effects.skip_render();
    }

    fn render(&self) -> Result<Html> {
        if self.render_should_fail {
            return Err(abort_with(500, "Render should have been skipped"));
        }

        Ok(Html::raw(format!("<div>{}</div>", livewire::escape(&self.name))))
    }
}

/// PHP: `['method' => '__dispatch', 'params' => ['some-event', []], 'path' => '']`.
fn some_event() -> Call {
    Call::new("__dispatch", [json!("some-event"), json!([])])
}

/// PHP: `ComponentSkipRenderOnRedirectHelperInMountStub`. Its `mount` returns `redirect('/bar')`;
/// a `mount` here returns nothing, so it redirects through the effects.
#[derive(Default, Serialize, Deserialize)]
struct ComponentSkipRenderOnRedirectHelperInMountStub {}

#[livewire::component]
impl ComponentSkipRenderOnRedirectHelperInMountStub {
    fn mount(&mut self, effects: &mut Effects) {
        effects.skip_render();

        effects.redirect("/bar");
    }

    fn render(&self) -> Result<Html> {
        Err(abort_with(500, "Render should not be called on redirect"))
    }
}

/// PHP: `Route::get('/403', ComponentSkipRenderOnRedirectHelperInMountStub::class)`.
fn with_the_component_as_a_page() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/403", async || livewire::response(ComponentSkipRenderOnRedirectHelperInMountStub::default()).await);
            });
        })
        .create()
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_component_renders_like_normal
#[laravel::test(app = create)]
async fn component_renders_like_normal(_app: Application) -> Result<()> {
    let component = livewire(ComponentSkipRenderStub::default()).await?;

    // Upstream passes if the HTML contains the id or `foo`; the view has no `foo`, so the id it is.
    assert!(component.html().contains(component.id()));

    Ok(())
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_on_skip_render_render_is_not_called
#[laravel::test(app = create)]
async fn on_skip_render_render_is_not_called(_app: Application) -> Result<()> {
    let component = livewire(ComponentSkipRenderStub::default()).await?;

    let component = component.assert_set("skipped", false);
    let component = component.call("skip", []).await?;
    let component = component.assert_set("skipped", true);

    // The request sent no HTML, and the harness keeps the HTML of the last render.
    assert!(component.effects().get("html").is_none());
    assert!(!component.html().is_empty());

    Ok(())
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_with_skip_render_attribute_render_is_not_called
#[laravel::test(app = create)]
async fn with_skip_render_attribute_render_is_not_called(_app: Application) -> Result<()> {
    let component = livewire(ComponentSkipRenderAttributeStub::default()).await?;

    let component = component.assert_set("skipped", false);
    let component = component.call("skip", []).await?;
    let component = component.assert_set("skipped", true);

    assert!(component.effects().get("html").is_none());
    assert!(!component.html().is_empty());

    Ok(())
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_render_not_skipped_when_a_renderless_action_attribute_is_batched_with_a_normal_call
#[laravel::test(app = create)]
async fn render_not_skipped_when_a_renderless_action_attribute_is_batched_with_a_normal_call(_app: Application) -> Result<()> {
    let component = livewire(ComponentRenderlessBatchStub::default()).await?;

    let component = component.assert_see("foo");

    let component = component
        .update(Map::new(), vec![Call::new("renderlessActionAttribute", []), Call::new("updateName", [])])
        .await?;

    component.assert_set("name", "bar").assert_see("bar");

    Ok(())
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_render_not_skipped_when_a_renderless_action_call_is_batched_with_a_normal_call
#[laravel::test(app = create)]
async fn render_not_skipped_when_a_renderless_action_call_is_batched_with_a_normal_call(_app: Application) -> Result<()> {
    let component = livewire(ComponentRenderlessBatchStub::default()).await?;

    let component = component.assert_see("foo");

    let component = component
        .update(Map::new(), vec![Call::new("renderlessActionCall", []).renderless(), Call::new("updateName", [])])
        .await?;

    component.assert_set("name", "bar").assert_see("bar");

    Ok(())
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_render_not_skipped_when_a_renderless_action_attribute_event_is_batched_with_a_normal_call
#[laravel::test(app = create)]
async fn render_not_skipped_when_a_renderless_action_attribute_event_is_batched_with_a_normal_call(
    _app: Application,
) -> Result<()> {
    let component = livewire(ComponentRenderlessBatchStub::default()).await?;

    let component = component.assert_see("foo");

    let component = component.update(Map::new(), vec![some_event(), Call::new("updateName", [])]).await?;

    component.assert_set("name", "bar").assert_see("bar");

    Ok(())
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_renderless_batching_is_order_independent
#[laravel::test(app = create)]
async fn renderless_batching_is_order_independent(_app: Application) -> Result<()> {
    let component = livewire(ComponentRenderlessBatchStub::default()).await?;

    let component = component
        .update(Map::new(), vec![Call::new("updateName", []), Call::new("renderlessActionAttribute", [])])
        .await?;

    component.assert_see("bar");

    Ok(())
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_render_is_skipped_when_all_batched_calls_are_renderless
#[laravel::test(app = create)]
async fn render_is_skipped_when_all_batched_calls_are_renderless(_app: Application) -> Result<()> {
    let component = livewire(ComponentRenderlessBatchStub::default()).await?;

    // The render would fail the request, so a request that succeeds did not render.
    let component = component
        .update(Map::new(), vec![Call::new("preventRender", []), Call::new("renderlessActionCall", []).renderless()])
        .await?;

    component.assert_set("renderShouldFail", true);

    Ok(())
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_renderless_event_is_counted_as_a_renderless_call
#[laravel::test(app = create)]
async fn renderless_event_is_counted_as_a_renderless_call(_app: Application) -> Result<()> {
    let component = livewire(ComponentRenderlessBatchStub::default()).await?;

    let component = component.update(Map::new(), vec![some_event(), Call::new("preventRender", [])]).await?;

    component.assert_set("renderShouldFail", true);

    Ok(())
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_magic_action_makes_a_renderless_batch_render
#[laravel::test(app = create)]
async fn magic_action_makes_a_renderless_batch_render(_app: Application) -> Result<()> {
    let component = livewire(ComponentRenderlessBatchStub::default()).await?;

    let component = component
        .update(Map::new(), vec![Call::new("renderlessUpdateName", []), Call::new("$refresh", [])])
        .await?;

    component.assert_see("bar");

    Ok(())
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_imperative_skip_render_still_skips_a_mixed_batch
#[laravel::test(app = create)]
async fn imperative_skip_render_still_skips_a_mixed_batch(_app: Application) -> Result<()> {
    let component = livewire(ComponentRenderlessBatchStub::default()).await?;

    let component = component
        .update(Map::new(), vec![Call::new("updateName", []), Call::new("skipRenderImperatively", [])])
        .await?;

    component.assert_set("name", "bar").assert_set("renderShouldFail", true);

    Ok(())
}

// upstream: src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php :: test_on_redirect_in_mount_render_is_not_called
#[laravel::test(app = with_the_component_as_a_page)]
async fn on_redirect_in_mount_render_is_not_called(app: Application) {
    app.get("/403").await.assert_redirect_to("/bar");
}
