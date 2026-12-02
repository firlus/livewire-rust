//! Translated from upstream `src/Tests/LifecycleHooksUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::common::create;

/// PHP: `CustomException`.
#[derive(Debug)]
struct CustomException;

impl std::fmt::Display for CustomException {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("CustomException")
    }
}

impl std::error::Error for CustomException {}

/// PHP: `ForMagicMethods`. Its hooks for `bar` and `bar.baz` are left out: no test of this
/// file updates `bar`, and `upstream_lifecycle_hooks.rs` covers them.
#[derive(Serialize, Deserialize)]
struct ForMagicMethods {
    foo: Value,
    baz: Value,
    bar: Value,
    expected: Map<String, Value>,
    lifecycles: Map<String, Value>,
}

impl ForMagicMethods {
    /// PHP: `Livewire::test(ForMagicMethods::class, ['expected' => ...])`.
    fn expecting(expected: Value) -> Self {
        let Value::Object(expected) = expected else { panic!("`expected` is a map") };
        let Value::Object(lifecycles) = json!({
            "mount": false,
            "hydrate": 0,
            "hydrateFoo": 0,
            "dehydrate": 0,
            "dehydrateFoo": 0,
            "updating": false,
            "updated": false,
            "updatingFoo": false,
            "updatedFoo": false,
            "updatingBar": false,
            "updatingBarBaz": false,
            "updatedBar": false,
            "updatedBarBaz": false,
            "caughtException": false,
        }) else {
            unreachable!()
        };

        Self { foo: Value::Null, baz: Value::Null, bar: json!({}), expected, lifecycles }
    }

    fn count(&mut self, hook: &str) {
        let count = self.lifecycles[hook].as_i64().unwrap() + 1;
        self.lifecycles.insert(hook.to_owned(), json!(count));
    }

    fn mark(&mut self, hook: &str) {
        self.lifecycles.insert(hook.to_owned(), json!(true));
    }

    /// PHP: `array_shift($this->expected[$hook])`.
    fn next_expected(&mut self, hook: &str) -> Value {
        let Some(Value::Array(queue)) = self.expected.get_mut(hook) else { panic!("`{hook}` ran but nothing was expected") };
        queue.remove(0)
    }
}

#[livewire::component]
impl ForMagicMethods {
    fn mount(&mut self) {
        self.mark("mount");
    }

    fn hydrate(&mut self) {
        self.count("hydrate");
    }

    fn hydrate_foo(&mut self) {
        self.count("hydrateFoo");
    }

    fn dehydrate(&mut self) {
        self.count("dehydrate");
    }

    fn dehydrate_foo(&mut self) {
        self.count("dehydrateFoo");
    }

    fn updating(&mut self, name: &str, value: &Value) {
        assert_eq!(self.next_expected("updating"), json!({ name: value }));
        self.mark("updating");
    }

    fn updated(&mut self, name: &str, value: &Value) {
        assert_eq!(self.next_expected("updated"), json!({ name: value }));
        self.mark("updated");
    }

    fn updating_foo(&mut self, value: &Value) {
        assert_eq!(&self.next_expected("updatingFoo"), value);
        self.mark("updatingFoo");
    }

    fn updated_foo(&mut self, value: &Value) {
        assert_eq!(&self.next_expected("updatedFoo"), value);
        self.mark("updatedFoo");
    }

    /// PHP: `exception($e, $stopPropagation)`; returning `true` is `$stopPropagation()`.
    fn exception(&mut self, error: &laravel::Error) -> bool {
        if error.is::<CustomException>() {
            self.mark("caughtException");
            return true;
        }

        false
    }

    pub fn test_exception_interceptor(&mut self) -> Result<()> {
        Err(laravel::Error::new(500, CustomException))
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Tests/LifecycleHooksUnitTest.php :: test_refresh_magic_method
#[laravel::test(app = create)]
async fn refresh_magic_method(_app: Application) -> Result<()> {
    let component = livewire(ForMagicMethods::expecting(json!({}))).await?;

    let component = component.call("$refresh", []).await?;

    assert_eq!(
        component.get("lifecycles"),
        Some(json!({
            "mount": true,
            "hydrate": 1,
            "hydrateFoo": 1,
            "dehydrate": 2,
            "dehydrateFoo": 2,
            "updating": false,
            "updated": false,
            "updatingFoo": false,
            "updatedFoo": false,
            "updatingBar": false,
            "updatingBarBaz": false,
            "updatedBar": false,
            "updatedBarBaz": false,
            "caughtException": false,
        }))
    );

    Ok(())
}

// upstream: src/Tests/LifecycleHooksUnitTest.php :: test_set_magic_method
#[laravel::test(app = create)]
async fn set_magic_method(_app: Application) -> Result<()> {
    let component = livewire(ForMagicMethods::expecting(json!({
        "updating": [{ "foo": "bar" }],
        "updated": [{ "foo": "bar" }],
        "updatingFoo": ["bar"],
        "updatedFoo": ["bar"],
    })))
    .await?;

    let component = component.call("$set", [json!("foo"), json!("bar")]).await?;

    assert_eq!(
        component.get("lifecycles"),
        Some(json!({
            "mount": true,
            "hydrate": 1,
            "hydrateFoo": 1,
            "dehydrate": 2,
            "dehydrateFoo": 2,
            "updating": true,
            "updated": true,
            "updatingFoo": true,
            "updatedFoo": true,
            "updatingBar": false,
            "updatingBarBaz": false,
            "updatedBar": false,
            "updatedBarBaz": false,
            "caughtException": false,
        }))
    );

    let component = component.call("testExceptionInterceptor", []).await?;
    assert_eq!(component.get("lifecycles.caughtException"), Some(json!(true)));

    Ok(())
}
