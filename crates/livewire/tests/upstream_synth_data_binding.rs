//! Translated from upstream `src/Mechanisms/HandleComponents/Synthesizers/Tests/DataBindingUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: `DataBindingStub`, without the properties and methods no upstream test uses.
#[derive(Default, Serialize, Deserialize)]
struct DataBindingStub {
    foo: Value,
}

#[livewire::component]
impl DataBindingStub {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/DataBindingUnitTest.php :: test_update_component_data
#[laravel::test(app = create)]
async fn update_component_data(_app: Application) -> Result<()> {
    let component = livewire(DataBindingStub::default()).await?.set("foo", "bar").await?;

    assert_eq!(component.get("foo"), Some(json!("bar")));

    Ok(())
}
