//! Translated from upstream `src/Mechanisms/HandleComponents/Synthesizers/Tests/FloatSynthUnitTest.php`.

// Upstream sets 3.14, which is meant as any float and not as pi.
#![allow(clippy::approx_constant)]

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: `ComponentWithNullableFloat`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentWithNullableFloat {
    float_field: Option<f64>,
}

#[livewire::component]
impl ComponentWithNullableFloat {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithFloat`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentWithFloat {
    float_field: f64,
}

#[livewire::component]
impl ComponentWithFloat {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the type `float|string`. Upstream ends by setting it to null, so it is used as an `Option`.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum FloatOrString {
    Float(f64),
    String(String),
}

/// PHP: `ComponentWithFloatOrString`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentWithFloatOrString {
    float_or_string_field: Option<FloatOrString>,
}

#[livewire::component]
impl ComponentWithFloatOrString {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `FormWithNullableFloat`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FormWithNullableFloat {
    float_field: Option<f64>,
}

/// PHP: `FormComponentWithNullableFloat`.
#[derive(Default, Serialize, Deserialize)]
struct FormComponentWithNullableFloat {
    form: FormWithNullableFloat,
}

#[livewire::component]
impl FormComponentWithNullableFloat {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/FloatSynthUnitTest.php :: test_hydrated_component_with_null_value_returns_null
#[laravel::test(app = create)]
async fn hydrated_component_with_null_value_returns_null(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithNullableFloat::default()).await?.set("floatField", Value::Null).await?.assert_set("floatField", Value::Null);
    assert_eq!(component.instance().float_field, None);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/FloatSynthUnitTest.php :: test_hydrated_form_with_null_value_returns_null
#[laravel::test(app = create)]
async fn hydrated_form_with_null_value_returns_null(_app: Application) -> Result<()> {
    let component = livewire(FormComponentWithNullableFloat::default())
        .await?
        .set("form.floatField", Value::Null)
        .await?
        .assert_set("form.floatField", Value::Null);
    assert_eq!(component.instance().form.float_field, None);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/FloatSynthUnitTest.php :: test_int_value_hydrated_returns_float
#[laravel::test(app = create)]
async fn int_value_hydrated_returns_float(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithFloat::default()).await?.set("floatField", 3).await?.assert_set("floatField", 3.00);
    assert_eq!(component.instance().float_field, 3.00);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/FloatSynthUnitTest.php :: test_float_value_hydrated_returns_float
#[laravel::test(app = create)]
async fn float_value_hydrated_returns_float(_app: Application) -> Result<()> {
    livewire(ComponentWithFloat::default())
        .await?
        .set("floatField", 3.00)
        .await?
        .assert_set("floatField", 3.00)
        .set("floatField", 3.14)
        .await?
        .assert_set("floatField", 3.14);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/FloatSynthUnitTest.php :: test_can_hydrate_float_or_string
#[laravel::test(app = create)]
async fn can_hydrate_float_or_string(_app: Application) -> Result<()> {
    // Upstream also sets the strings '3', '3.00' and '3.14' and gets floats back. That is PHP
    // casting numeric strings; here a string stays the string it is.
    let component = livewire(ComponentWithFloatOrString::default())
        .await?
        .set("floatOrStringField", 3)
        .await?
        .assert_set("floatOrStringField", 3.00)
        .set("floatOrStringField", 3.00)
        .await?
        .assert_set("floatOrStringField", 3.00)
        .set("floatOrStringField", 3.14)
        .await?
        .assert_set("floatOrStringField", 3.14);
    assert_eq!(component.instance().float_or_string_field, Some(FloatOrString::Float(3.14)));

    let component = component.set("floatOrStringField", "foo").await?.assert_set("floatOrStringField", "foo");
    assert_eq!(component.instance().float_or_string_field, Some(FloatOrString::String("foo".to_owned())));

    component.set("floatOrStringField", Value::Null).await?.assert_set("floatOrStringField", Value::Null);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/FloatSynthUnitTest.php :: test_hydrated_component_with_empty_string_returns_null
#[laravel::test(app = create)]
async fn hydrated_component_with_empty_string_returns_null(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithNullableFloat::default()).await?.set("floatField", "").await?.assert_set("floatField", Value::Null);
    assert_eq!(component.instance().float_field, None);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/FloatSynthUnitTest.php :: test_hydrated_form_with_empty_string_returns_null
#[laravel::test(app = create)]
async fn hydrated_form_with_empty_string_returns_null(_app: Application) -> Result<()> {
    let component = livewire(FormComponentWithNullableFloat::default())
        .await?
        .set("form.floatField", "")
        .await?
        .assert_set("form.floatField", Value::Null);
    assert_eq!(component.instance().form.float_field, None);

    Ok(())
}
