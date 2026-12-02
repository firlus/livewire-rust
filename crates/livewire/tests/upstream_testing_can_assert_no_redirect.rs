//! Translated from upstream
//! `src/Features/SupportTesting/Tests/TestableLivewireCanAssertNoRedirectUnitTest.php`.

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::Effects;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};

use crate::common::create;

/// PHP: `PlainRenderingComponent`.
#[derive(Default, Serialize, Deserialize)]
struct PlainRenderingComponent {}

#[livewire::component]
impl PlainRenderingComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `NoRedirectComponent`.
#[derive(Default, Serialize, Deserialize)]
struct NoRedirectComponent {}

#[livewire::component]
impl NoRedirectComponent {
    pub fn perform_redirect(&mut self, effects: &mut Effects) {
        effects.redirect("/some");
    }

    pub fn perform_no_redirect(&mut self, effects: &mut Effects) {
        effects.dispatch("noRedirect", json!([]));
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertNoRedirectUnitTest.php :: test_can_assert_no_redirect
#[laravel::test(app = create)]
async fn can_assert_no_redirect(_app: Application) -> Result<()> {
    livewire(NoRedirectComponent::default()).await?.call("performNoRedirect", []).await?.assert_no_redirect();

    Ok(())
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertNoRedirectUnitTest.php :: test_can_assert_no_redirect_will_fail_if_redirected
#[laravel::test(app = create)]
async fn can_assert_no_redirect_will_fail_if_redirected(_app: Application) -> Result<()> {
    let component = livewire(NoRedirectComponent::default()).await?.call("performRedirect", []).await?;

    assert!(catch_unwind(AssertUnwindSafe(|| component.assert_no_redirect())).is_err());

    Ok(())
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertNoRedirectUnitTest.php :: test_can_assert_no_redirect_on_plain_component
#[laravel::test(app = create)]
async fn can_assert_no_redirect_on_plain_component(_app: Application) -> Result<()> {
    livewire(PlainRenderingComponent::default()).await?.assert_no_redirect();

    Ok(())
}
