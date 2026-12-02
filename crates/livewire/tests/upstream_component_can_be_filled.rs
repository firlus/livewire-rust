//! Translated from upstream `src/Concerns/Tests/ComponentCanBeFilledUnitTest.php`.
//!
//! Not translated:
//! - `test_can_fill_from_an_eloquent_model` is skipped: it fills from an Eloquent model's
//!   appended accessors.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: `User`, a plain object with three public properties.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    public_property: String,
    protected_property: String,
    private_property: String,
}

impl Default for User {
    fn default() -> Self {
        Self {
            public_property: "Caleb".to_owned(),
            protected_property: "Caleb".to_owned(),
            private_property: "Caleb".to_owned(),
        }
    }
}

fn protected() -> String {
    "protected".to_owned()
}

fn private() -> String {
    "private".to_owned()
}

/// PHP: `ComponentWithFillableProperties`. Its protected and private properties are skipped
/// fields that start every request at their declared value, as in PHP.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentWithFillableProperties {
    public_property: String,
    #[serde(skip, default = "protected")]
    protected_property: String,
    #[serde(skip, default = "private")]
    private_property: String,
    dot_property: Value,
}

impl Default for ComponentWithFillableProperties {
    fn default() -> Self {
        Self {
            public_property: "public".to_owned(),
            protected_property: protected(),
            private_property: private(),
            dot_property: json!([]),
        }
    }
}

#[livewire::component]
impl ComponentWithFillableProperties {
    pub fn call_fill(&mut self, values: Value) -> Result<()> {
        livewire::fill(self, &values)
    }

    /// PHP: `callFill(new User())`. The object reaches the method as JSON and is filled from
    /// as the struct it is.
    pub fn call_fill_from_user(&mut self, user: User) -> Result<()> {
        livewire::fill(self, &user)
    }

    fn render(&self) -> Html {
        Html::raw(format!(
            "<div>{} {} {}</div>",
            livewire::escape(&self.public_property),
            livewire::escape(&self.protected_property),
            livewire::escape(&self.private_property),
        ))
    }
}

// upstream: src/Concerns/Tests/ComponentCanBeFilledUnitTest.php :: test_can_fill_from_an_array
#[laravel::test(app = create)]
async fn can_fill_from_an_array(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithFillableProperties::default()).await?;

    let component = component.assert_see("public").assert_see("protected").assert_see("private");

    let component = component
        .call(
            "callFill",
            [json!({
                "publicProperty": "Caleb",
                "protectedProperty": "Caleb",
                "privateProperty": "Caleb",
            })],
        )
        .await?;

    component.assert_see("Caleb").assert_see("protected").assert_see("private");

    Ok(())
}

// upstream: src/Concerns/Tests/ComponentCanBeFilledUnitTest.php :: test_can_fill_from_an_object
#[laravel::test(app = create)]
async fn can_fill_from_an_object(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithFillableProperties::default()).await?;

    let component = component.assert_see("public").assert_see("protected").assert_see("private");

    let component = component.call("callFillFromUser", [json!(User::default())]).await?;

    component.assert_see("Caleb").assert_see("protected").assert_see("private");

    Ok(())
}

// upstream: src/Concerns/Tests/ComponentCanBeFilledUnitTest.php :: test_can_fill_using_dot_notation
#[laravel::test(app = create)]
async fn can_fill_using_dot_notation(_app: Application) -> Result<()> {
    livewire(ComponentWithFillableProperties::default())
        .await?
        .assert_set("dotProperty", json!([]))
        .call("callFill", [json!({ "dotProperty.foo": "bar", "dotProperty.bob": "lob" })])
        .await?
        .assert_set("dotProperty.foo", "bar")
        .assert_set("dotProperty.bob", "lob");

    Ok(())
}
