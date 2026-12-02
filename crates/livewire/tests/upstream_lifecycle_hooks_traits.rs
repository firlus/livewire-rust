//! Translated from upstream `src/Features/SupportLifecycleHooks/TraitsUnitTest.php`.
//!
//! The file is about hooks a PHP trait adds to the component that uses it
//! (`mountTraitForComponent`, `initializeTraitForComponent`, ...), found by the trait's name.
//! Rust has no counterpart: a component's hooks are the methods of its one
//! `#[livewire::component]` block. Three tests assert only that mechanism and are skipped:
//! - `test_traits_can_intercept_lifecycle_hooks`
//! - `test_multiple_traits_can_intercept_lifecycle_hooks`
//! - `test_trait_hooks_are_run_at_the_same_time_as_component_hooks`
//!
//! The fourth also asserts something that exists here, and is translated with the component's
//! own hooks: each step of a test is a request of its own that runs only its own hooks.

mod common;

use std::sync::Mutex;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: `ComponentForTestMethodsStub::$hooksFromTrait`, static because every step builds a new
/// instance.
static HOOKS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn record(hook: impl Into<String>) {
    HOOKS.lock().unwrap().push(hook.into());
}

/// PHP: `ComponentForTestMethodsStub::$hooksFromTrait = []`, returning what was recorded.
fn take_hooks() -> Vec<String> {
    std::mem::take(&mut *HOOKS.lock().unwrap())
}

/// PHP: `ComponentForTestMethodsStub` with `TraitForComponentForTestMethods`. The trait's
/// hooks are the component's own here. Its `initialize...` hook has no counterpart (only
/// traits have it), and `rendered` gets no view to name.
#[derive(Serialize, Deserialize)]
struct ComponentForTestMethodsStub {
    foo: String,
}

#[livewire::component]
impl ComponentForTestMethodsStub {
    fn mount(&mut self) {
        record("mount");
    }

    fn hydrate(&mut self) {
        record("hydrate");
    }

    fn dehydrate(&mut self) {
        record("dehydrate");
    }

    fn updating(&mut self, name: &str, value: &Value) {
        record(format!("updating:{name}{}", value.as_str().unwrap_or_default()));
    }

    fn updated(&mut self, name: &str, value: &Value) {
        record(format!("updated:{name}{}", value.as_str().unwrap_or_default()));
    }

    fn rendering(&mut self) {
        record("rendering");
    }

    fn rendered(&mut self) {
        record("rendered");
    }

    pub fn save(&mut self) {}

    fn render(&self) -> Html {
        Html::raw(format!("<div>{}</div>", livewire::escape(&self.foo)))
    }
}

// upstream: src/Features/SupportLifecycleHooks/TraitsUnitTest.php :: test_calling_test_methods_will_not_run_hooks_from_previous_methods
#[laravel::test(app = create)]
async fn calling_test_methods_will_not_run_hooks_from_previous_methods(_app: Application) -> Result<()> {
    take_hooks();
    let test = livewire(ComponentForTestMethodsStub { foo: "bar".to_owned() }).await?;
    assert_eq!(take_hooks(), ["mount", "rendering", "rendered", "dehydrate"]);

    let test = test.set("foo", "bar").await?;
    assert_eq!(take_hooks(), ["hydrate", "updating:foobar", "updated:foobar", "rendering", "rendered", "dehydrate"]);

    test.call("save", []).await?;
    assert_eq!(take_hooks(), ["hydrate", "rendering", "rendered", "dehydrate"]);

    Ok(())
}
