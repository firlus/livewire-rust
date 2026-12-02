//! Translated from upstream
//! `src/Features/SupportTesting/Tests/TestableLivewireCanAssertStatusCodesUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::{Step, test as livewire};
use serde::{Deserialize, Serialize};

use crate::common::create;

/// PHP: `NotFoundComponent`.
#[derive(Default, Serialize, Deserialize)]
struct NotFoundComponent {}

#[livewire::component]
impl NotFoundComponent {
    fn render(&self) -> Result<Html> {
        Err(laravel::abort(404))
    }
}

/// PHP: `UnauthorizedComponent`.
#[derive(Default, Serialize, Deserialize)]
struct UnauthorizedComponent {}

#[livewire::component]
impl UnauthorizedComponent {
    fn render(&self) -> Result<Html> {
        Err(laravel::abort(401))
    }
}

/// PHP: `ForbiddenComponent`.
#[derive(Default, Serialize, Deserialize)]
struct ForbiddenComponent {}

#[livewire::component]
impl ForbiddenComponent {
    fn render(&self) -> Result<Html> {
        Err(laravel::abort(403))
    }
}

/// PHP: `NormalComponent`.
#[derive(Default, Serialize, Deserialize)]
struct NormalComponent {}

#[livewire::component]
impl NormalComponent {
    fn render(&self) -> Html {
        Html::raw("<example>Hello!</example>")
    }
}

/// PHP: the anonymous component whose `someAction` throws an `AuthorizationException`, which
/// Laravel answers with 403. A denied `authorize` here is an error with that status.
#[derive(Default, Serialize, Deserialize)]
struct DeniesAnAction {}

#[livewire::component]
impl DeniesAnAction {
    pub fn some_action(&mut self) -> Result<()> {
        Err(laravel::abort_with(403, "This action is unauthorized."))
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `MissingModelComponent`, whose action throws a `ModelNotFoundException`. The error a
/// missing model gives here carries 404 as well; this crate's tests are built without the
/// database, so the action returns a plain 404 with the same wording.
#[derive(Default, Serialize, Deserialize)]
struct MissingModelComponent {}

#[livewire::component]
impl MissingModelComponent {
    pub fn show_full_details(&mut self, id: i64) -> Result<()> {
        Err(laravel::abort_with(404, format!("No query results for model `Post` with the key `{id}`.")))
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertStatusCodesUnitTest.php :: test_can_assert_a_status_code_when_an_exception_is_encountered
#[laravel::test(app = create)]
async fn can_assert_a_status_code_when_an_exception_is_encountered(_app: Application) -> Result<()> {
    let step = livewire(NotFoundComponent::default()).await.assert_status(404);
    assert!(step.is_err());

    Ok(())
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertStatusCodesUnitTest.php :: test_can_assert_a_404_status_code_when_an_exception_is_encountered
#[laravel::test(app = create)]
async fn can_assert_a_404_status_code_when_an_exception_is_encountered(_app: Application) -> Result<()> {
    let step = livewire(NotFoundComponent::default()).await.assert_not_found();
    assert!(step.is_err());

    Ok(())
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertStatusCodesUnitTest.php :: test_can_assert_a_401_status_code_when_an_exception_is_encountered
#[laravel::test(app = create)]
async fn can_assert_a_401_status_code_when_an_exception_is_encountered(_app: Application) -> Result<()> {
    let step = livewire(UnauthorizedComponent::default()).await.assert_unauthorized();
    assert!(step.is_err());

    Ok(())
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertStatusCodesUnitTest.php :: test_can_assert_a_403_status_code_when_an_exception_is_encountered
#[laravel::test(app = create)]
async fn can_assert_a_403_status_code_when_an_exception_is_encountered(_app: Application) -> Result<()> {
    let step = livewire(ForbiddenComponent::default()).await.assert_forbidden();
    assert!(step.is_err());

    Ok(())
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertStatusCodesUnitTest.php :: test_can_assert_a_403_status_code_when_an_exception_is_encountered_on_an_action
#[laravel::test(app = create)]
async fn can_assert_a_403_status_code_when_an_exception_is_encountered_on_an_action(_app: Application) -> Result<()> {
    let step = livewire(DeniesAnAction::default()).await?.call("someAction", []).await.assert_forbidden();
    assert!(step.is_err());

    Ok(())
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertStatusCodesUnitTest.php :: test_can_assert_status_and_continue_making_livewire_assertions
#[laravel::test(app = create)]
async fn can_assert_status_and_continue_making_livewire_assertions(_app: Application) -> Result<()> {
    livewire(NormalComponent::default()).await.assert_status(200)?.assert_see("Hello!").assert_see_html("</example>");

    Ok(())
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertStatusCodesUnitTest.php :: test_can_assert_not_found_when_an_action_cannot_find_a_model
#[laravel::test(app = create)]
async fn can_assert_not_found_when_an_action_cannot_find_a_model(_app: Application) -> Result<()> {
    let step = livewire(MissingModelComponent::default()).await?.call("showFullDetails", [json!(0)]).await.assert_not_found();
    assert!(step.is_err());

    Ok(())
}
