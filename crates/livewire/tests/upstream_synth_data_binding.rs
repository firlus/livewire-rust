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

/// PHP: the anonymous component with `public $tasks`.
#[derive(Serialize, Deserialize)]
struct Tasks {
    tasks: Value,
}

impl Default for Tasks {
    fn default() -> Self {
        Self { tasks: json!([{ "id": 123 }, { "id": 456 }]) }
    }
}

#[livewire::component]
impl Tasks {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/DataBindingUnitTest.php :: test_update_nested_component_data_inside_array
#[laravel::test(app = create)]
async fn update_nested_component_data_inside_array(_app: Application) -> Result<()> {
    let component = livewire(DataBindingStub::default())
        .await?
        .set("foo", json!([]))
        .await?
        .set("foo.0", "bar")
        .await?
        .set("foo.bar", "baz")
        .await?;

    // PHP: `['bar', 'bar' => 'baz']`, which is this object on the wire.
    assert_eq!(component.get("foo"), Some(json!({ "0": "bar", "bar": "baz" })));

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/DataBindingUnitTest.php :: test_can_remove_an_array_from_an_array
#[laravel::test(app = create)]
async fn can_remove_an_array_from_an_array(_app: Application) -> Result<()> {
    livewire(Tasks::default()).await?.set("tasks.1", "__rm__").await?.assert_set("tasks", json!([{ "id": 123 }]));

    Ok(())
}
