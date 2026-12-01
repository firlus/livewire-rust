//! Translated from upstream
//! `src/Features/SupportTesting/Tests/TestableLivewireCanAssertPropertiesUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};

use crate::common::create;

/// PHP: `PropertyTestingComponent`, without its computed property `getBobProperty()`.
#[derive(Serialize, Deserialize)]
struct PropertyTestingComponent {
    foo: String,
}

impl Default for PropertyTestingComponent {
    fn default() -> Self {
        Self { foo: "bar".to_owned() }
    }
}

#[livewire::component]
impl PropertyTestingComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportTesting/Tests/TestableLivewireCanAssertPropertiesUnitTest.php :: test_can_assert_basic_property_value
#[laravel::test(app = create)]
async fn can_assert_basic_property_value(_app: Application) -> Result<()> {
    livewire(PropertyTestingComponent::default()).await?.assert_set("foo", "bar").set("foo", "baz").await?.assert_set("foo", "baz");

    Ok(())
}
