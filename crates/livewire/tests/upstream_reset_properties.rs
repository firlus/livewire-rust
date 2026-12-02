//! Translated from upstream `src/Concerns/Tests/ResetPropertiesUnitTest.php`.
//!
//! Not translated:
//! - `test_can_reset_unset_properties` is skipped: it asserts that a typed property without a
//!   default (`public int $notSet;`) is uninitialised again after a reset, a state only PHP
//!   properties have.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: `ResetPropertiesComponent`. Its uninitialised `public int $notSet;` is an `Option`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResetPropertiesComponent {
    foo: String,
    bob: String,
    mwa: String,
    not_set: Option<i64>,
    null_prop: Option<i64>,
    pull_result: Value,
    array_prop: Vec<Value>,
    nested_array_prop: Value,
}

impl Default for ResetPropertiesComponent {
    fn default() -> Self {
        Self {
            foo: "bar".to_owned(),
            bob: "lob".to_owned(),
            mwa: "hah".to_owned(),
            not_set: None,
            null_prop: None,
            pull_result: Value::Null,
            array_prop: Vec::new(),
            nested_array_prop: json!({ "foo": "", "nullValue": null }),
        }
    }
}

/// PHP's `reset('foo')` and `reset(['foo', 'bob'])`: one name or a list of names.
fn names(keys: &Value) -> Vec<&str> {
    match keys {
        Value::String(key) => vec![key.as_str()],
        Value::Array(keys) => keys.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

#[livewire::component]
impl ResetPropertiesComponent {
    pub fn reset_all(&mut self) -> Result<()> {
        livewire::reset_all(self)
    }

    pub fn reset_keys(&mut self, keys: Value) -> Result<()> {
        livewire::reset(self, &names(&keys))
    }

    pub fn reset_keys_except(&mut self, keys: Value) -> Result<()> {
        livewire::reset_except(self, &names(&keys))
    }

    /// PHP: `proxyPull(...$args)`, called with nothing, a name or a list of names.
    pub fn proxy_pull(&mut self, keys: Option<Value>) -> Result<()> {
        self.pull_result = match keys {
            None => Value::Object(livewire::pull_all(self, &[])?),
            Some(Value::String(key)) => livewire::pull(self, &key)?,
            Some(keys) => Value::Object(livewire::pull_all(self, &names(&keys))?),
        };

        Ok(())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Concerns/Tests/ResetPropertiesUnitTest.php :: test_can_reset_properties
#[laravel::test(app = create)]
async fn can_reset_properties(_app: Application) -> Result<()> {
    livewire(ResetPropertiesComponent::default())
        .await?
        .assert_set("foo", "bar")
        .assert_set("bob", "lob")
        .assert_set("mwa", "hah")
        .set("foo", "baz")
        .await?
        .set("bob", "law")
        .await?
        .set("mwa", "aha")
        .await?
        .assert_set("foo", "baz")
        .assert_set("bob", "law")
        .assert_set("mwa", "aha")
        // Reset all.
        .call("resetAll", [])
        .await?
        .assert_set("foo", "bar")
        .assert_set("bob", "lob")
        .assert_set("mwa", "hah")
        .set("foo", "baz")
        .await?
        .set("bob", "law")
        .await?
        .set("mwa", "aha")
        .await?
        .assert_set("foo", "baz")
        .assert_set("bob", "law")
        .assert_set("mwa", "aha")
        // Reset foo and bob.
        .call("resetKeys", [json!(["foo", "bob"])])
        .await?
        .assert_set("foo", "bar")
        .assert_set("bob", "lob")
        .assert_set("mwa", "aha")
        .set("foo", "baz")
        .await?
        .set("bob", "law")
        .await?
        .set("mwa", "aha")
        .await?
        .assert_set("foo", "baz")
        .assert_set("bob", "law")
        .assert_set("mwa", "aha")
        // Reset only foo.
        .call("resetKeys", [json!("foo")])
        .await?
        .assert_set("foo", "bar")
        .assert_set("bob", "law")
        .assert_set("mwa", "aha")
        .set("foo", "baz")
        .await?
        .set("bob", "law")
        .await?
        .set("mwa", "aha")
        .await?
        .assert_set("foo", "baz")
        .assert_set("bob", "law")
        .assert_set("mwa", "aha")
        // Reset all except foo.
        .call("resetKeysExcept", [json!("foo")])
        .await?
        .assert_set("foo", "baz")
        .assert_set("bob", "lob")
        .assert_set("mwa", "hah")
        .set("foo", "baz")
        .await?
        .set("bob", "law")
        .await?
        .set("mwa", "aha")
        .await?
        .assert_set("foo", "baz")
        .assert_set("bob", "law")
        .assert_set("mwa", "aha")
        // Reset all except foo and bob.
        .call("resetKeysExcept", [json!(["foo", "bob"])])
        .await?
        .assert_set("foo", "baz")
        .assert_set("bob", "law")
        .assert_set("mwa", "hah")
        // Reset all except all.
        .call("resetKeysExcept", [json!(["foo", "bob", "mwa", "notSet", "nullProp", "pullResult"])])
        .await?
        .assert_set("foo", "baz")
        .assert_set("bob", "law")
        .assert_set("mwa", "hah");

    Ok(())
}

// upstream: src/Concerns/Tests/ResetPropertiesUnitTest.php :: test_can_reset_null_properties
#[laravel::test(app = create)]
async fn can_reset_null_properties(_app: Application) -> Result<()> {
    let component = livewire(ResetPropertiesComponent::default())
        .await?
        .set("nullProp", 1)
        .await?
        .assert_set("nullProp", 1)
        // Reset only nullProp.
        .call("resetKeys", [json!("nullProp")])
        .await?
        .assert_set("nullProp", Value::Null);

    assert!(component.instance().null_prop.is_none());

    Ok(())
}

// upstream: src/Concerns/Tests/ResetPropertiesUnitTest.php :: test_can_reset_array_properties
#[laravel::test(app = create)]
async fn can_reset_array_properties(_app: Application) -> Result<()> {
    let component = livewire(ResetPropertiesComponent::default())
        .await?
        .set("arrayProp", json!(["bar"]))
        .await?
        .assert_set("arrayProp", json!(["bar"]))
        .call("resetKeys", [json!("arrayProp")])
        .await?;

    assert!(component.instance().array_prop.is_empty());
    assert_eq!(component.get("arrayProp"), Some(json!([])));

    Ok(())
}

// upstream: src/Concerns/Tests/ResetPropertiesUnitTest.php :: test_can_reset_nested_array_properties
#[laravel::test(app = create)]
async fn can_reset_nested_array_properties(_app: Application) -> Result<()> {
    livewire(ResetPropertiesComponent::default())
        .await?
        .set("nestedArrayProp.foo", "bar")
        .await?
        .assert_set("nestedArrayProp.foo", "bar")
        .call("resetKeys", [json!("nestedArrayProp.foo")])
        .await?
        .assert_set("nestedArrayProp.foo", "");

    Ok(())
}

// upstream: src/Concerns/Tests/ResetPropertiesUnitTest.php :: test_can_reset_dynamically_added_nested_array_key
#[laravel::test(app = create)]
async fn can_reset_dynamically_added_nested_array_key(_app: Application) -> Result<()> {
    let component = livewire(ResetPropertiesComponent::default())
        .await?
        .set("nestedArrayProp.newKey", "dynamic")
        .await?
        .assert_set("nestedArrayProp.newKey", "dynamic")
        .call("resetKeys", [json!("nestedArrayProp.newKey")])
        .await?;

    let nested = component.instance().nested_array_prop;
    assert!(nested.is_object());
    assert!(nested.get("newKey").is_none());

    Ok(())
}

// upstream: src/Concerns/Tests/ResetPropertiesUnitTest.php :: test_can_reset_nested_array_property_with_null_default
#[laravel::test(app = create)]
async fn can_reset_nested_array_property_with_null_default(_app: Application) -> Result<()> {
    let component = livewire(ResetPropertiesComponent::default())
        .await?
        .set("nestedArrayProp.nullValue", "changed")
        .await?
        .assert_set("nestedArrayProp.nullValue", "changed")
        .call("resetKeys", [json!("nestedArrayProp.nullValue")])
        .await?
        .assert_set("nestedArrayProp.nullValue", Value::Null);

    // The key is still there, holding null.
    assert_eq!(component.get("nestedArrayProp.nullValue"), Some(Value::Null));

    Ok(())
}

// upstream: src/Concerns/Tests/ResetPropertiesUnitTest.php :: test_can_pull_nested_array_property
#[laravel::test(app = create)]
async fn can_pull_nested_array_property(_app: Application) -> Result<()> {
    livewire(ResetPropertiesComponent::default())
        .await?
        .set("nestedArrayProp.foo", "bar")
        .await?
        .assert_set("nestedArrayProp.foo", "bar")
        .call("proxyPull", [json!("nestedArrayProp.foo")])
        .await?
        .assert_set("pullResult", "bar")
        .assert_set("nestedArrayProp.foo", "");

    Ok(())
}

// upstream: src/Concerns/Tests/ResetPropertiesUnitTest.php :: test_can_reset_and_return_property_with_pull_method
#[laravel::test(app = create)]
async fn can_reset_and_return_property_with_pull_method(_app: Application) -> Result<()> {
    livewire(ResetPropertiesComponent::default())
        .await?
        .assert_set("foo", "bar")
        .set("foo", "baz")
        .await?
        .assert_set("foo", "baz")
        .assert_set("pullResult", Value::Null)
        .call("proxyPull", [json!("foo")])
        .await?
        .assert_set("foo", "bar")
        .assert_set("pullResult", "baz");

    Ok(())
}

// upstream: src/Concerns/Tests/ResetPropertiesUnitTest.php :: test_can_pull_all_properties
#[laravel::test(app = create)]
async fn can_pull_all_properties(_app: Application) -> Result<()> {
    let component = livewire(ResetPropertiesComponent::default())
        .await?
        .assert_set("foo", "bar")
        .set("foo", "baz")
        .await?
        .assert_set("foo", "baz")
        .assert_set("pullResult", Value::Null)
        .call("proxyPull", [])
        .await?;

    assert_eq!(component.get("pullResult.foo"), Some(json!("baz")));
    assert_eq!(component.get("pullResult.bob"), Some(json!("lob")));

    Ok(())
}

// upstream: src/Concerns/Tests/ResetPropertiesUnitTest.php :: test_can_pull_some_properties
#[laravel::test(app = create)]
async fn can_pull_some_properties(_app: Application) -> Result<()> {
    let component = livewire(ResetPropertiesComponent::default())
        .await?
        .assert_set("foo", "bar")
        .set("foo", "baz")
        .await?
        .assert_set("foo", "baz")
        .assert_set("pullResult", Value::Null)
        .call("proxyPull", [json!(["foo"])])
        .await?;

    assert_eq!(component.get("pullResult.foo"), Some(json!("baz")));
    assert!(component.get("pullResult").is_some_and(|pulled| pulled.is_object()));
    assert_eq!(component.get("pullResult.bob"), None);

    Ok(())
}
