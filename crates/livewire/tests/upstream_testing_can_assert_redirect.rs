//! Translated from upstream
//! `src/Features/SupportTesting/Tests/TestableLivewireCanAssertRedirectUnitTest.php`.

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::Effects;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};

use crate::common::create;

/// PHP: `RedirectComponent`.
#[derive(Default, Serialize, Deserialize)]
struct RedirectComponent {}

#[livewire::component]
impl RedirectComponent {
    pub fn perform_redirect(&mut self, effects: &mut Effects) {
        effects.redirect("/some");
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertRedirectUnitTest.php :: test_can_assert_a_redirect_without_a_uri
#[laravel::test(app = create)]
async fn can_assert_a_redirect_without_a_uri(_app: Application) -> Result<()> {
    livewire(RedirectComponent::default()).await?.call("performRedirect", []).await?.assert_redirect();

    Ok(())
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertRedirectUnitTest.php :: test_can_assert_a_redirect_with_a_uri
#[laravel::test(app = create)]
async fn can_assert_a_redirect_with_a_uri(_app: Application) -> Result<()> {
    livewire(RedirectComponent::default()).await?.call("performRedirect", []).await?.assert_redirect_to("/some");

    Ok(())
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertRedirectUnitTest.php :: test_can_detect_failed_redirect
#[laravel::test(app = create)]
async fn can_detect_failed_redirect(_app: Application) -> Result<()> {
    let component = livewire(RedirectComponent::default()).await?;

    assert!(catch_unwind(AssertUnwindSafe(|| component.assert_redirect())).is_err());

    Ok(())
}
