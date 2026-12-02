//! Translated from upstream `src/Mechanisms/HandleComponents/Synthesizers/Tests/CarbonSynthUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use laravel::time::civil::DateTime;

use crate::common::create;

/// PHP: `ComponentWithPublicCarbonCaster`. A `Carbon` is a date with a time of day in no particular
/// timezone, which is `civil::DateTime`; the uninitialised PHP property starts as its default here.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithPublicCarbonCaster {
    date: DateTime,
}

#[livewire::component]
impl ComponentWithPublicCarbonCaster {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithNullablePublicCarbonCaster` and its `CarbonImmutable`, `DateTime` and
/// `DateTimeImmutable` twins. Rust has one type for all four: a value is as mutable as its
/// binding.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithNullablePublicCarbonCaster {
    date: Option<DateTime>,
}

#[livewire::component]
impl ComponentWithNullablePublicCarbonCaster {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// The steps the four nullable tests share.
async fn nullable_date_can_be_cast() -> Result<()> {
    let expected: DateTime = "2024-02-14".parse()?;

    let testable = livewire(ComponentWithNullablePublicCarbonCaster::default())
        .await?
        .assert_set("date", Value::Null)
        .set("date", "2024-02-14")
        .await?
        .assert_set("date", expected);
    assert_eq!(testable.instance().date, Some(expected));

    let testable = testable.set("date", "").await?.assert_set("date", Value::Null).set("date", Value::Null).await?.assert_set("date", Value::Null);
    assert_eq!(testable.instance().date, None);

    assert!(testable.set("date", "Bad Date").await.is_err());

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/CarbonSynthUnitTest.php :: test_public_nullable_carbon_properties_can_be_cast
#[laravel::test(app = create)]
async fn public_nullable_carbon_properties_can_be_cast(_app: Application) -> Result<()> {
    nullable_date_can_be_cast().await
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/CarbonSynthUnitTest.php :: test_public_carbon_immutable_properties_can_be_cast
#[laravel::test(app = create)]
async fn public_carbon_immutable_properties_can_be_cast(_app: Application) -> Result<()> {
    nullable_date_can_be_cast().await
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/CarbonSynthUnitTest.php :: test_public_datetime_properties_can_be_cast
#[laravel::test(app = create)]
async fn public_datetime_properties_can_be_cast(_app: Application) -> Result<()> {
    nullable_date_can_be_cast().await
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/CarbonSynthUnitTest.php :: test_public_datetime_immutable_properties_can_be_cast
#[laravel::test(app = create)]
async fn public_datetime_immutable_properties_can_be_cast(_app: Application) -> Result<()> {
    nullable_date_can_be_cast().await
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/CarbonSynthUnitTest.php :: test_public_carbon_properties_can_be_cast
#[laravel::test(app = create)]
async fn public_carbon_properties_can_be_cast(_app: Application) -> Result<()> {
    let expected: DateTime = "2024-02-14".parse()?;

    let testable = livewire(ComponentWithPublicCarbonCaster::default()).await?.set("date", "2024-02-14").await?.assert_set("date", expected);
    assert_eq!(testable.instance().date, expected);

    assert!(testable.set("date", "Bad Date").await.is_err());

    Ok(())
}
