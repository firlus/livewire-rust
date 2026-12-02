//! Translated from upstream `src/Features/SupportRedirects/UnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::Effects;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};

use crate::common::create;

/// PHP: `TriggersRedirectStub`, without the methods that use Laravel's redirector and named routes.
#[derive(Default, Serialize, Deserialize)]
struct TriggersRedirectStub {}

#[livewire::component]
impl TriggersRedirectStub {
    pub fn trigger_redirect(&mut self, effects: &mut Effects) {
        effects.redirect("/local");
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `SkipsRenderOnRedirect`.
#[derive(Default, Serialize, Deserialize)]
struct SkipsRenderOnRedirect {}

#[livewire::component]
impl SkipsRenderOnRedirect {
    pub fn trigger_redirect(&mut self, effects: &mut Effects) {
        effects.redirect("/local");
    }

    fn render(&self) -> Html {
        Html::raw("<div>\n    Render has run\n</div>")
    }
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_standard_redirect
#[laravel::test(app = create)]
async fn standard_redirect(_app: Application) -> Result<()> {
    let component = livewire(TriggersRedirectStub::default()).await?.call("triggerRedirect", []).await?;

    assert_eq!(component.effects()["redirect"], "/local");

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_skip_render_on_redirect_by_default
#[laravel::test(app = create)]
async fn skip_render_on_redirect_by_default(_app: Application) -> Result<()> {
    let component = livewire(SkipsRenderOnRedirect::default()).await?.call("triggerRedirect", []).await?;

    assert_eq!(component.effects()["redirect"], "/local");
    assert!(component.effects().get("html").is_none());

    Ok(())
}
