//! Translated from upstream `src/Features/SupportLockedProperties/UnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: the anonymous component with `#[Locked] public $count = 1`.
#[derive(Serialize, Deserialize)]
struct LockedCount {
    count: i64,
}

#[livewire::component(locked = ["count"])]
impl LockedCount {
    pub fn increment(&mut self) {
        self.count += 1;
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component with `#[Locked] public $foo = ['count' => 1]`.
#[derive(Serialize, Deserialize)]
struct LockedFoo {
    foo: Value,
}

#[livewire::component(locked = ["foo"])]
impl LockedFoo {
    pub fn increment(&mut self) {
        let count = self.foo["count"].as_i64().unwrap_or_default() + 1;
        self.foo["count"] = json!(count);
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component with `#[Locked] public \stdClass $group`, left uninitialised.
/// An uninitialised typed property has no counterpart; the property starts as null instead.
#[derive(Default, Serialize, Deserialize)]
struct LockedGroup {
    group: Value,
}

#[livewire::component(locked = ["group"])]
impl LockedGroup {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component with a locked `$count` and an unlocked `$count2`.
#[derive(Serialize, Deserialize)]
struct LockedCountWithSimilarName {
    count: i64,
    count2: i64,
}

#[livewire::component(locked = ["count"])]
impl LockedCountWithSimilarName {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportLockedProperties/UnitTest.php :: test_cant_update_locked_property
#[laravel::test(app = create)]
async fn cant_update_locked_property(_app: Application) -> Result<()> {
    let component = livewire(LockedCount { count: 1 }).await?.assert_set("count", 1);

    let Err(error) = component.set("count", 2).await else { panic!("a locked property should not be settable") };
    assert!(error.is::<livewire::CannotUpdateLockedProperty>());
    assert_eq!(error.to_string(), "Cannot update locked property: [count]");

    Ok(())
}

// upstream: src/Features/SupportLockedProperties/UnitTest.php :: test_cant_deeply_update_locked_property
#[laravel::test(app = create)]
async fn cant_deeply_update_locked_property(_app: Application) -> Result<()> {
    let component = livewire(LockedFoo { foo: json!({ "count": 1 }) }).await?.assert_set("foo.count", 1);

    // As upstream, the error names the locked property, not the path inside it.
    let Err(error) = component.set("foo.count", 2).await else { panic!("a locked property should not be settable") };
    assert_eq!(error.to_string(), "Cannot update locked property: [foo]");

    Ok(())
}

// upstream: src/Features/SupportLockedProperties/UnitTest.php :: test_cant_update_uninitialized_typed_locked_property_with_an_array
#[laravel::test(app = create)]
async fn cant_update_uninitialized_typed_locked_property_with_an_array(_app: Application) -> Result<()> {
    let component = livewire(LockedGroup::default()).await?;

    let Err(error) = component.set("group", json!({ "count": 1 })).await else {
        panic!("a locked property should not be settable")
    };
    assert_eq!(error.to_string(), "Cannot update locked property: [group]");

    Ok(())
}

// upstream: src/Features/SupportLockedProperties/UnitTest.php :: test_can_update_locked_property_with_similar_name
#[laravel::test(app = create)]
async fn can_update_locked_property_with_similar_name(_app: Application) -> Result<()> {
    livewire(LockedCountWithSimilarName { count: 1, count2: 1 })
        .await?
        .assert_set("count2", 1)
        .set("count2", 2)
        .await?
        .assert_set("count2", 2);

    Ok(())
}
