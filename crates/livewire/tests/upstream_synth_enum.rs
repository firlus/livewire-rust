//! Translated from upstream `src/Mechanisms/HandleComponents/Synthesizers/Tests/EnumUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use livewire::Rules;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: `enum TestingEnum: string`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum TestingEnum {
    #[serde(rename = "Be excellent to each other")]
    Test,
}

/// PHP: `enum ValidatedEnum: string`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ValidatedEnum {
    Test,
    Bar,
}

/// PHP: `ComponentWithEnumArray`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithEnumArray {
    list: Vec<ValidatedEnum>,
}

#[livewire::component]
impl ComponentWithEnumArray {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithPublicEnumCasters`. The untyped `$enum` is null until `mount` sets it.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentWithPublicEnumCasters {
    type_of: Option<String>,
    r#enum: Option<TestingEnum>,
}

#[livewire::component]
impl ComponentWithPublicEnumCasters {
    fn hydrate(&mut self) {
        self.r#enum = Some(TestingEnum::Test);
    }

    fn mount(&mut self) {
        self.r#enum = Some(TestingEnum::Test);
    }

    /// PHP: `get_class($this->enum)`.
    pub fn store_type_of(&mut self) {
        self.type_of = self.r#enum.as_ref().map(|value| std::any::type_name_of_val(value).to_owned());
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithNullablePublicEnumCaster`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithNullablePublicEnumCaster {
    status: Option<TestingEnum>,
}

#[livewire::component]
impl ComponentWithNullablePublicEnumCaster {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithValidatedEnum`. The uninitialised `ValidatedEnum $enum` is `None`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithValidatedEnum {
    r#enum: Option<ValidatedEnum>,
}

#[livewire::component]
impl ComponentWithValidatedEnum {
    /// PHP validates with `['required', Rule::enum(ValidatedEnum::class)]`. The type already
    /// allows nothing but the enum's cases, which leaves `required`.
    pub fn save(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("enum", "required"))?;

        Ok(())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/EnumUnitTest.php :: test_public_properties_can_be_cast
#[laravel::test(app = create)]
async fn public_properties_can_be_cast(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithPublicEnumCasters::default())
        .await?
        .call("storeTypeOf", [])
        .await?
        .assert_set("typeOf", std::any::type_name::<TestingEnum>())
        .assert_set("enum", TestingEnum::Test);
    assert_eq!(component.instance().r#enum, Some(TestingEnum::Test));

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/EnumUnitTest.php :: test_nullable_public_property_can_be_updated_to_null_while_already_null
#[laravel::test(app = create)]
async fn nullable_public_property_can_be_updated_to_null_while_already_null(_app: Application) -> Result<()> {
    livewire(ComponentWithNullablePublicEnumCaster::default())
        .await?
        .assert_set("status", Value::Null)
        .set("status", Value::Null)
        .await?
        .assert_set("status", Value::Null);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/EnumUnitTest.php :: test_an_enum_can_be_validated
#[laravel::test(app = create)]
async fn an_enum_can_be_validated(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithValidatedEnum::default())
        .await?
        .call("save", [])
        .await?
        .assert_has_errors(&["enum"])
        .set("enum", ValidatedEnum::Test)
        .await?
        .call("save", [])
        .await?
        .assert_has_no_errors();
    assert_eq!(component.instance().r#enum, Some(ValidatedEnum::Test));

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/EnumUnitTest.php :: test_an_array_of_enums
#[laravel::test(app = create)]
async fn an_array_of_enums(_app: Application) -> Result<()> {
    livewire(ComponentWithEnumArray::default())
        .await?
        .set("list", [ValidatedEnum::Test])
        .await?
        .assert_set("list", [ValidatedEnum::Test])
        .set("list", [ValidatedEnum::Bar])
        .await?
        .assert_set("list", [ValidatedEnum::Bar])
        .set("list", [ValidatedEnum::Bar, ValidatedEnum::Test])
        .await?
        .assert_set("list", [ValidatedEnum::Bar, ValidatedEnum::Test])
        .set("list", [ValidatedEnum::Bar; 0])
        .await?
        .assert_set("list", [ValidatedEnum::Bar; 0]);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/EnumUnitTest.php :: test_nullable_public_property_can_be_cast
#[laravel::test(app = create)]
async fn nullable_public_property_can_be_cast(_app: Application) -> Result<()> {
    let testable = livewire(ComponentWithNullablePublicEnumCaster::default())
        .await?
        .assert_set("status", Value::Null)
        .set("status", "Be excellent to each other")
        .await?
        .assert_set("status", TestingEnum::Test);
    assert_eq!(testable.instance().status, Some(TestingEnum::Test));

    let testable = testable.set("status", "").await?.assert_set("status", Value::Null);
    assert_eq!(testable.instance().status, None);

    assert!(testable.set("status", "Be excellent excellent to each other").await.is_err());

    Ok(())
}
