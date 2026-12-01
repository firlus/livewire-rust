//! Translated from upstream `src/Tests/PublicPropertiesAreInitializedUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: `UninitializedPublicPropertyComponent`.
#[derive(Default, Serialize, Deserialize)]
struct UninitializedPublicPropertyComponent {
    message: Value,
}

#[livewire::component]
impl UninitializedPublicPropertyComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `InitializedPublicPropertyComponent`. Its view `show-property-value` is
/// `<span>{{ $message }}</span>`.
#[derive(Serialize, Deserialize)]
struct InitializedPublicPropertyComponent {
    message: Value,
    some_id: Value,
}

impl Default for InitializedPublicPropertyComponent {
    fn default() -> Self {
        Self { message: json!("Non-typed Properties are boring"), some_id: json!(3) }
    }
}

#[livewire::component]
impl InitializedPublicPropertyComponent {
    fn render(&self) -> Html {
        Html::raw(format!("<span>{}</span>", livewire::escape(self.message.as_str().unwrap_or_default())))
    }
}

/// PHP: `UninitializedPublicTypedPropertyComponent`, with `public string $message;`. A typed
/// property that may be unset is an `Option` here.
#[derive(Default, Serialize, Deserialize)]
struct UninitializedPublicTypedPropertyComponent {
    message: Option<String>,
}

#[livewire::component]
impl UninitializedPublicTypedPropertyComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `UninitializedPublicTypedPropertyAfterRefreshComponent`.
#[derive(Default, Serialize, Deserialize)]
struct UninitializedPublicTypedPropertyAfterRefreshComponent {
    message: Option<String>,
}

#[livewire::component]
impl UninitializedPublicTypedPropertyAfterRefreshComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `InitializedPublicTypedPropertyComponent`.
#[derive(Serialize, Deserialize)]
struct InitializedPublicTypedPropertyComponent {
    message: String,
}

impl Default for InitializedPublicTypedPropertyComponent {
    fn default() -> Self {
        Self { message: "Typed Properties FTW!".to_owned() }
    }
}

#[livewire::component]
impl InitializedPublicTypedPropertyComponent {
    fn render(&self) -> Html {
        Html::raw(format!("<span>{}</span>", livewire::escape(&self.message)))
    }
}

// upstream: src/Tests/PublicPropertiesAreInitializedUnitTest.php :: test_uninitialized_public_property_is_null
#[laravel::test(app = create)]
async fn uninitialized_public_property_is_null(_app: Application) -> Result<()> {
    livewire(UninitializedPublicPropertyComponent::default()).await?.assert_set("message", Value::Null);

    Ok(())
}

// upstream: src/Tests/PublicPropertiesAreInitializedUnitTest.php :: test_initialized_public_property_shows_value
#[laravel::test(app = create)]
async fn initialized_public_property_shows_value(_app: Application) -> Result<()> {
    livewire(InitializedPublicPropertyComponent::default()).await?.assert_see("Non-typed Properties are boring");

    Ok(())
}

// upstream: src/Tests/PublicPropertiesAreInitializedUnitTest.php :: test_modified_initialized_public_property_should_not_revert_after_subsequent_hydration
#[laravel::test(app = create)]
async fn modified_initialized_public_property_should_not_revert_after_subsequent_hydration(_app: Application) -> Result<()> {
    let property_value = livewire(InitializedPublicPropertyComponent::default())
        .await?
        .set("some_id", Value::Null)
        .await?
        .set("message", "whatever")
        .await?
        .get("some_id");

    assert_eq!(property_value, Some(Value::Null));

    Ok(())
}

// upstream: src/Tests/PublicPropertiesAreInitializedUnitTest.php :: test_uninitialized_public_typed_property_is_null
#[laravel::test(app = create)]
async fn uninitialized_public_typed_property_is_null(_app: Application) -> Result<()> {
    livewire(UninitializedPublicTypedPropertyComponent::default()).await?.assert_set("message", Value::Null);

    Ok(())
}

// upstream: src/Tests/PublicPropertiesAreInitializedUnitTest.php :: test_uninitialized_public_typed_property_is_still_null_after_refresh
#[laravel::test(app = create)]
async fn uninitialized_public_typed_property_is_still_null_after_refresh(_app: Application) -> Result<()> {
    livewire(UninitializedPublicTypedPropertyAfterRefreshComponent::default())
        .await?
        .call("$refresh", [])
        .await?
        .assert_set("message", Value::Null);

    Ok(())
}

// upstream: src/Tests/PublicPropertiesAreInitializedUnitTest.php :: test_initialized_public_typed_property_shows_value
#[laravel::test(app = create)]
async fn initialized_public_typed_property_shows_value(_app: Application) -> Result<()> {
    livewire(InitializedPublicTypedPropertyComponent::default()).await?.assert_see("Typed Properties FTW!");

    Ok(())
}
