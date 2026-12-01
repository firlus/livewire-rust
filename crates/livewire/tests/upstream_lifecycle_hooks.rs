//! Translated from upstream `src/Features/SupportLifecycleHooks/UnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::common::create;

/// PHP: `ForProtectedLifecycleHooks`.
#[derive(Default, Serialize, Deserialize)]
struct ForProtectedLifecycleHooks {}

#[livewire::component]
impl ForProtectedLifecycleHooks {
    pub fn mount(&mut self) {}

    pub fn hydrate(&mut self) {}

    pub fn hydrate_foo(&mut self) {}

    pub fn dehydrate(&mut self) {}

    pub fn dehydrate_foo(&mut self) {}

    pub fn updating(&mut self, _name: &str, _value: &Value) {}

    pub fn updated(&mut self, _name: &str, _value: &Value) {}

    pub fn updating_foo(&mut self, _value: &Value) {}

    pub fn updated_foo(&mut self, _value: &Value) {}

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithBootMethod`. PHP copies `_memo` to `memo` in `render()`; here `render`
/// can't change the component, so `rendering` does it.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithBootMethod {
    // Not part of the snapshot, as the protected PHP property is not.
    #[serde(skip)]
    hidden_memo: String,
    memo: String,
}

#[livewire::component]
impl ComponentWithBootMethod {
    fn boot(&mut self) {
        self.hidden_memo.push_str("boot");
    }

    fn mount(&mut self) {
        self.hidden_memo.push_str("mount");
    }

    fn hydrate(&mut self) {
        self.hidden_memo.push_str("hydrate");
    }

    fn booted(&mut self) {
        self.hidden_memo.push_str("booted");
    }

    fn rendering(&mut self) {
        self.memo = self.hidden_memo.clone();
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ForLifecycleHooks`.
#[derive(Serialize, Deserialize)]
struct ForLifecycleHooks {
    foo: Value,
    baz: Value,
    bar: Value,
    expected: Map<String, Value>,
    lifecycles: Map<String, Value>,
}

impl ForLifecycleHooks {
    /// PHP: `Livewire::test(ForLifecycleHooks::class, ['expected' => ...])`.
    fn expecting(expected: Value) -> Self {
        let Value::Object(expected) = expected else { panic!("`expected` is a map") };
        let Value::Object(lifecycles) = json!({
            "mount": false,
            "hydrate": 0,
            "hydrateFoo": 0,
            "rendering": 0,
            "rendered": 0,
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

    /// PHP: `data_get($this->bar, $key)`.
    fn bar_at(&self, key: &str) -> Value {
        key.split('.').try_fold(&self.bar, |value, segment| value.get(segment)).cloned().unwrap_or(Value::Null)
    }

    /// The single `key => value` pair of an expectation.
    fn pair(expected: &Value) -> (&String, &Value) {
        expected.as_object().and_then(|pair| pair.iter().next()).expect("an expectation with one key")
    }
}

#[livewire::component]
impl ForLifecycleHooks {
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

    fn updating_bar(&mut self, value: &Value, key: Option<&str>) {
        let expected = self.next_expected("updatingBar");
        let (expected_key, before_and_after) = Self::pair(&expected);
        let key = key.expect("an update inside `bar` has a key");

        assert_eq!(expected_key, key);
        assert_eq!(before_and_after[0], self.bar_at(key));
        assert_eq!(&before_and_after[1], value);
        self.mark("updatingBar");
    }

    fn updated_bar(&mut self, value: &Value, key: Option<&str>) {
        let expected = self.next_expected("updatedBar");
        let (expected_key, expected_value) = Self::pair(&expected);
        let key = key.expect("an update inside `bar` has a key");

        assert_eq!(expected_key, key);
        assert_eq!(expected_value, value);
        assert_eq!(expected_value, &self.bar_at(key));
        self.mark("updatedBar");
    }

    // PHP's `updatingBarBaz($value, $key)` gets the key `baz`; here the hook for an exact path
    // gets no key, so the expectation's key is checked against the path the hook is named for.
    fn updating_bar_baz(&mut self, value: &Value) {
        let expected = self.next_expected("updatingBarBaz");
        let (expected_key, before_and_after) = Self::pair(&expected);

        assert_eq!(expected_key, "baz");
        assert_eq!(before_and_after[0], self.bar_at("baz"));
        assert_eq!(&before_and_after[1], value);
        self.mark("updatingBarBaz");
    }

    fn updated_bar_baz(&mut self, value: &Value) {
        let expected = self.next_expected("updatedBarBaz");
        let (expected_key, expected_value) = Self::pair(&expected);

        assert_eq!(expected_key, "baz");
        assert_eq!(expected_value, value);
        assert_eq!(expected_value, &self.bar_at("baz"));
        self.mark("updatedBarBaz");
    }

    fn rendering(&mut self) {
        self.count("rendering");
    }

    fn rendered(&mut self) {
        self.count("rendered");
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportLifecycleHooks/UnitTest.php :: test_cant_call_protected_lifecycle_hooks
#[laravel::test(app = create)]
async fn cant_call_protected_lifecycle_hooks(_app: Application) -> Result<()> {
    // Upstream also lists `scriptSrc`, a method of PHP's component base class with no counterpart here.
    for method in ["mount", "hydrate", "hydrateFoo", "dehydrate", "dehydrateFoo", "updating", "updatingFoo", "updated", "updatedFoo"] {
        let component = livewire(ForProtectedLifecycleHooks::default()).await?;

        assert!(component.call(method, []).await.is_err(), "`{method}` should not be callable");
    }

    Ok(())
}

// upstream: src/Features/SupportLifecycleHooks/UnitTest.php :: test_boot_method_is_called_on_mount_and_on_subsequent_updates
#[laravel::test(app = create)]
async fn boot_method_is_called_on_mount_and_on_subsequent_updates(_app: Application) -> Result<()> {
    livewire(ComponentWithBootMethod::default())
        .await?
        .assert_set("memo", "bootmountbooted")
        .call("$refresh", [])
        .await?
        .assert_set("memo", "boothydratebooted");

    Ok(())
}

// upstream: src/Features/SupportLifecycleHooks/UnitTest.php :: test_mount_hook
#[laravel::test(app = create)]
async fn mount_hook(_app: Application) -> Result<()> {
    let component = livewire(ForLifecycleHooks::expecting(json!({}))).await?;

    assert_eq!(
        component.get("lifecycles"),
        Some(json!({
            "mount": true,
            "hydrate": 0,
            "hydrateFoo": 0,
            "rendering": 1,
            "rendered": 1,
            "dehydrate": 1,
            "dehydrateFoo": 1,
            "updating": false,
            "updated": false,
            "updatingFoo": false,
            "updatedFoo": false,
            "updatingBar": false,
            "updatingBarBaz": false,
            "updatedBar": false,
            "updatedBarBaz": false,
        }))
    );

    Ok(())
}

// upstream: src/Features/SupportLifecycleHooks/UnitTest.php :: test_update_property
#[laravel::test(app = create)]
async fn update_property(_app: Application) -> Result<()> {
    let component = livewire(ForLifecycleHooks::expecting(json!({
        "updating": [{ "foo": "bar" }],
        "updated": [{ "foo": "bar" }],
        "updatingFoo": ["bar"],
        "updatedFoo": ["bar"],
    })))
    .await?
    .set("foo", "bar")
    .await?;

    assert_eq!(
        component.get("lifecycles"),
        Some(json!({
            "mount": true,
            "hydrate": 1,
            "hydrateFoo": 1,
            "rendering": 2,
            "rendered": 2,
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
        }))
    );

    Ok(())
}

// upstream: src/Features/SupportLifecycleHooks/UnitTest.php :: test_update_nested_properties
#[laravel::test(app = create)]
async fn update_nested_properties(_app: Application) -> Result<()> {
    let component = livewire(ForLifecycleHooks::expecting(json!({
        "updating": [{ "bar.foo": "baz" }, { "bar.cocktail.soft": "Shirley Ginger" }, { "bar.cocktail.soft": "Shirley Cumin" }],
        "updated": [{ "bar.foo": "baz" }, { "bar.cocktail.soft": "Shirley Ginger" }, { "bar.cocktail.soft": "Shirley Cumin" }],
        "updatingBar": [
            { "foo": [null, "baz"] },
            { "cocktail.soft": [null, "Shirley Ginger"] },
            { "cocktail.soft": ["Shirley Ginger", "Shirley Cumin"] },
        ],
        "updatedBar": [{ "foo": "baz" }, { "cocktail.soft": "Shirley Ginger" }, { "cocktail.soft": "Shirley Cumin" }],
    })))
    .await?
    .set("bar.foo", "baz")
    .await?
    .set("bar.cocktail.soft", "Shirley Ginger")
    .await?
    .set("bar.cocktail.soft", "Shirley Cumin")
    .await?;

    assert_eq!(
        component.get("lifecycles"),
        Some(json!({
            "mount": true,
            "hydrate": 3,
            "hydrateFoo": 3,
            "rendering": 4,
            "rendered": 4,
            "dehydrate": 4,
            "dehydrateFoo": 4,
            "updating": true,
            "updated": true,
            "updatingFoo": false,
            "updatedFoo": false,
            "updatingBar": true,
            "updatingBarBaz": false,
            "updatedBar": true,
            "updatedBarBaz": false,
        }))
    );

    Ok(())
}

// upstream: src/Features/SupportLifecycleHooks/UnitTest.php :: test_update_nested_properties_with_nested_update_hook
#[laravel::test(app = create)]
async fn update_nested_properties_with_nested_update_hook(_app: Application) -> Result<()> {
    let component = livewire(ForLifecycleHooks::expecting(json!({
        "updating": [{ "bar.baz": "bop" }],
        "updated": [{ "bar.baz": "bop" }],
        "updatingBar": [{ "baz": [null, "bop"] }],
        "updatedBar": [{ "baz": "bop" }],
        "updatingBarBaz": [{ "baz": [null, "bop"] }],
        "updatedBarBaz": [{ "baz": "bop" }],
    })))
    .await?
    .set("bar.baz", "bop")
    .await?;

    // Upstream compares loosely, with `true` standing for the counts.
    assert_eq!(
        component.get("lifecycles"),
        Some(json!({
            "mount": true,
            "hydrate": 1,
            "hydrateFoo": 1,
            "rendering": 2,
            "rendered": 2,
            "dehydrate": 2,
            "dehydrateFoo": 2,
            "updating": true,
            "updated": true,
            "updatingFoo": false,
            "updatedFoo": false,
            "updatingBar": true,
            "updatingBarBaz": true,
            "updatedBar": true,
            "updatedBarBaz": true,
        }))
    );

    Ok(())
}
