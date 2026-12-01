//! Translated from upstream `src/Mechanisms/Tests/ComponentSkipRenderUnitTest.php`.

mod common;

use laravel::testing::prelude::*;
use laravel::view::Html;
use laravel::{Result, abort_with};
use livewire::Effects;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};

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
