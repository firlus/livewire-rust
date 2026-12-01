//! Translated from upstream `src/Mechanisms/HandleComponents/Synthesizers/Tests/CarbonSynthUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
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

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/CarbonSynthUnitTest.php :: test_public_carbon_properties_can_be_cast
#[laravel::test(app = create)]
async fn public_carbon_properties_can_be_cast(_app: Application) -> Result<()> {
    let expected: DateTime = "2024-02-14".parse()?;

    let testable = livewire(ComponentWithPublicCarbonCaster::default()).await?.set("date", "2024-02-14").await?.assert_set("date", expected);
    assert_eq!(testable.instance().date, expected);

    assert!(testable.set("date", "Bad Date").await.is_err());

    Ok(())
}
