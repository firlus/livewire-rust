//! Translated from upstream `src/Concerns/Tests/ComponentCanReturnPublicPropertiesUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: `ComponentWithProperties`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentWithProperties {
    only_properties: Value,
    except_properties: Value,
    all_properties: Value,
    foo: String,
    bar: String,
    baz: String,
}

impl Default for ComponentWithProperties {
    fn default() -> Self {
        Self {
            only_properties: json!([]),
            except_properties: json!([]),
            all_properties: json!([]),
            foo: "Foo".to_owned(),
            bar: "Bar".to_owned(),
            baz: "Baz".to_owned(),
        }
    }
}

#[livewire::component]
impl ComponentWithProperties {
    pub fn set_only_properties(&mut self, properties: Vec<String>) -> Result<()> {
        let properties: Vec<&str> = properties.iter().map(String::as_str).collect();
        self.only_properties = Value::Object(livewire::only(self, &properties)?);

        Ok(())
    }

    pub fn set_except_properties(&mut self, properties: Vec<String>) -> Result<()> {
        let properties: Vec<&str> = properties.iter().map(String::as_str).collect();
        self.except_properties = Value::Object(livewire::except(self, &properties)?);

        Ok(())
    }

    pub fn set_all_properties(&mut self) -> Result<()> {
        self.all_properties = Value::Object(livewire::all(self)?);

        Ok(())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Concerns/Tests/ComponentCanReturnPublicPropertiesUnitTest.php :: test_a_livewire_component_can_return_an_associative_array_of_public_properties
#[laravel::test(app = create)]
async fn a_livewire_component_can_return_an_associative_array_of_public_properties(_app: Application) -> Result<()> {
    livewire(ComponentWithProperties::default())
        .await?
        .call("setAllProperties", [])
        .await?
        .assert_set(
            "allProperties",
            json!({
                "onlyProperties": [],
                "exceptProperties": [],
                "allProperties": [],
                "foo": "Foo",
                "bar": "Bar",
                "baz": "Baz",
            }),
        )
        .call("setOnlyProperties", [json!(["foo", "bar"])])
        .await?
        .assert_set("onlyProperties", json!({ "foo": "Foo", "bar": "Bar" }))
        .call("setExceptProperties", [json!(["foo", "onlyProperties", "exceptProperties", "allProperties"])])
        .await?
        .assert_set("exceptProperties", json!({ "bar": "Bar", "baz": "Baz" }));

    Ok(())
}
