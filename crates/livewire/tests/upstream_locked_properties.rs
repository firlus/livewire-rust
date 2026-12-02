//! Translated from upstream `src/Features/SupportLockedProperties/UnitTest.php`.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::LivewireServiceProvider;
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

/// PHP: `SomeForm`, whose `id` is `#[Locked]`.
#[derive(Default, Serialize, Deserialize)]
struct SomeForm {
    id: Option<String>,
    foo: String,
}

/// PHP: `Component`, with a `SomeForm $form` it initialises in `mount`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithForm {
    form: SomeForm,
}

#[livewire::component(locked = ["form.id"])]
impl ComponentWithForm {
    fn mount(&mut self) {
        self.form.id = Some("id".to_owned());
    }

    fn render(&self) -> Html {
        Html::raw("<div><input type='text' wire:model='form.foo' /></div>")
    }
}

// upstream: src/Features/SupportLockedProperties/UnitTest.php :: test_it_can_updates_form_with_locked_properties
#[laravel::test(app = create)]
async fn it_can_updates_form_with_locked_properties(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithForm::default())
        .await?
        .set("form.foo", "bar")
        .await?
        .assert_set("form.foo", "bar")
        .assert_set("form.id", "id")
        .assert_ok();

    // Not in upstream's test: the lock next to `foo` is in force.
    let Err(error) = component.set("form.id", "other").await else { panic!("a locked property should not be settable") };
    assert!(error.is::<livewire::CannotUpdateLockedProperty>());

    Ok(())
}

/// How many `CannotUpdateLockedProperty` errors the application of [`without_debug`] reported.
static REPORTED_WITHOUT_DEBUG: AtomicUsize = AtomicUsize::new(0);

/// An application with `APP_DEBUG` off that answers the update endpoint for `LockedCount` and
/// counts the locked-property errors it reports. PHP: `config()->set('app.debug', false)`.
fn without_debug() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_DEBUG", "false")
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<LockedCount>());
        })
        .with_errors(|errors, _| {
            errors.report(|_: &livewire::CannotUpdateLockedProperty| {
                REPORTED_WITHOUT_DEBUG.fetch_add(1, Ordering::SeqCst);
            });
        })
        .create()
}

/// How many `CannotUpdateLockedProperty` errors the application of [`with_debug`] reported.
static REPORTED_WITH_DEBUG: AtomicUsize = AtomicUsize::new(0);

/// As [`without_debug`], with `APP_DEBUG` on. PHP: `config()->set('app.debug', true)`.
fn with_debug() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_DEBUG", "true")
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<LockedCount>());
        })
        .with_errors(|errors, _| {
            errors.report(|_: &livewire::CannotUpdateLockedProperty| {
                REPORTED_WITH_DEBUG.fetch_add(1, Ordering::SeqCst);
            });
        })
        .create()
}

/// PHP: the body of the update request, with `updates: ['count' => 2]`.
fn update_count(snapshot: &str) -> Value {
    json!({ "components": [{ "snapshot": snapshot, "updates": { "count": 2 }, "calls": [] }] })
}

// upstream: src/Features/SupportLockedProperties/UnitTest.php :: test_updating_locked_property_returns_419_in_production
#[laravel::test(app = without_debug)]
async fn updating_locked_property_returns_419_in_production(app: Application) -> Result<()> {
    assert!(!laravel::config().app.debug);
    let component = livewire(LockedCount { count: 1 }).await?;

    app.post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(update_count(component.encoded()))
        .await
        .assert_status(419);

    Ok(())
}

// upstream: src/Features/SupportLockedProperties/UnitTest.php :: test_locked_property_exception_is_not_reported_when_debug_is_disabled
#[laravel::test(app = without_debug)]
async fn locked_property_exception_is_not_reported_when_debug_is_disabled(app: Application) -> Result<()> {
    assert!(!laravel::config().app.debug);
    // Upstream hands a `CannotUpdateLockedPropertyException` to the exception handler directly;
    // here the error is raised by a request that sets the locked property.
    let component = livewire(LockedCount { count: 1 }).await?;

    app.post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(update_count(component.encoded()))
        .await
        .assert_error::<livewire::CannotUpdateLockedProperty>()
        .assert_not_reported::<livewire::CannotUpdateLockedProperty>();
    assert_eq!(REPORTED_WITHOUT_DEBUG.load(Ordering::SeqCst), 0);

    Ok(())
}

// upstream: src/Features/SupportLockedProperties/UnitTest.php :: test_locked_property_exception_is_reported_when_debug_is_enabled
#[laravel::test(app = with_debug)]
async fn locked_property_exception_is_reported_when_debug_is_enabled(app: Application) -> Result<()> {
    assert!(laravel::config().app.debug);
    // Upstream hands a `CannotUpdateLockedPropertyException` to the exception handler directly;
    // here the error is raised by a request that sets the locked property.
    let component = livewire(LockedCount { count: 1 }).await?;

    app.post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(update_count(component.encoded()))
        .await
        .assert_status(419)
        .assert_reported::<livewire::CannotUpdateLockedProperty>();
    assert_eq!(REPORTED_WITH_DEBUG.load(Ordering::SeqCst), 1);

    Ok(())
}
