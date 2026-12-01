//! Translated from upstream `src/Mechanisms/HandleComponents/Synthesizers/Tests/IntSynthUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: `ComponentWithNullableInt`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentWithNullableInt {
    int_field: Option<i64>,
}

#[livewire::component]
impl ComponentWithNullableInt {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithInt`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentWithInt {
    int_field: i64,
}

#[livewire::component]
impl ComponentWithInt {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the type `int|string`. Upstream ends by setting it to null, so it is used as an `Option`.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum IntOrString {
    Int(i64),
    String(String),
}

/// PHP: `ComponentWithIntOrString`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentWithIntOrString {
    int_or_string_field: Option<IntOrString>,
}

#[livewire::component]
impl ComponentWithIntOrString {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/IntSynthUnitTest.php :: test_null_value_hydrated_returns_null
#[laravel::test(app = create)]
async fn null_value_hydrated_returns_null(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithNullableInt::default()).await?.set("intField", Value::Null).await?.assert_set("intField", Value::Null);
    assert_eq!(component.instance().int_field, None);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/IntSynthUnitTest.php :: test_int_value_hydrated_returns_int
#[laravel::test(app = create)]
async fn int_value_hydrated_returns_int(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithInt::default()).await?.set("intField", 3).await?.assert_set("intField", 3);
    assert_eq!(component.instance().int_field, 3);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/IntSynthUnitTest.php :: test_can_hydrate_int_or_string
#[laravel::test(app = create)]
async fn can_hydrate_int_or_string(_app: Application) -> Result<()> {
    // Upstream also sets 3.00, 3.14, '3' and '3.00' and gets the int 3 back. That is PHP casting
    // floats and numeric strings; here only an integer is an integer.
    let component = livewire(ComponentWithIntOrString::default()).await?.set("intOrStringField", 3).await?.assert_set("intOrStringField", 3);
    assert_eq!(component.instance().int_or_string_field, Some(IntOrString::Int(3)));

    let component = component
        .set("intOrStringField", "3.14")
        .await?
        .assert_set("intOrStringField", "3.14")
        .set("intOrStringField", "foo")
        .await?
        .assert_set("intOrStringField", "foo");
    assert_eq!(component.instance().int_or_string_field, Some(IntOrString::String("foo".to_owned())));

    component.set("intOrStringField", Value::Null).await?.assert_set("intOrStringField", Value::Null);

    Ok(())
}
