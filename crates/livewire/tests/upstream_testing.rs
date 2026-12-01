//! Translated from upstream `src/Features/SupportTesting/UnitTest.php`.

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};

use laravel::testing::prelude::*;
use laravel::view::Html;
use laravel::{Result, abort_with};
use livewire::testing::test as livewire;
use livewire::{Effects, LivewireServiceProvider};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// Whether a harness assertion fails. PHP: `$this->expectException(ExpectationFailedException::class)`
/// before the assertion.
fn fails<T>(assertion: impl FnOnce() -> T) -> bool {
    catch_unwind(AssertUnwindSafe(assertion)).is_err()
}

/// PHP: `{{ $value }}` for an untyped property.
fn shown(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => livewire::escape(text),
        other => other.to_string(),
    }
}

/// PHP: `HasMountArguments`. Its view `show-name-with-this` is `<span>{{ $this->name }}</span>`.
/// PHP's `mount($name)` only stores the argument, so the caller sets the field.
#[derive(Default, Serialize, Deserialize)]
struct HasMountArguments {
    name: Value,
}

impl HasMountArguments {
    /// PHP: `Livewire::test(HasMountArguments::class, ['name' => $name])`.
    fn named(name: impl Into<Value>) -> Self {
        Self { name: name.into() }
    }
}

#[livewire::component]
impl HasMountArguments {
    fn render(&self) -> Html {
        Html::raw(format!("<span>{}</span>", shown(&self.name)))
    }
}

/// PHP: `HasHtml`.
#[derive(Default, Serialize, Deserialize)]
struct HasHtml {}

#[livewire::component]
impl HasHtml {
    fn render(&self) -> Html {
        Html::raw(r#"<div><p style="display: none">Hello HTML</p></div>"#)
    }
}

/// PHP: `ValidatesDataWithSubmitStub`, as far as `manuallyAddError` goes.
#[derive(Default, Serialize, Deserialize)]
struct ValidatesDataWithSubmitStub {
    foo: Value,
    bar: Value,
}

#[livewire::component]
impl ValidatesDataWithSubmitStub {
    pub fn manually_add_error(&mut self, effects: &mut Effects) {
        effects.add_error("bob", "lob");
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithActionThatThrowsTypeError`. PHP's `array_merge(collect(), [])` fails at run
/// time with a `TypeError`; the nearest thing here is an action that returns an error.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithActionThatThrowsTypeError {}

#[livewire::component]
impl ComponentWithActionThatThrowsTypeError {
    pub fn save(&mut self) -> Result<()> {
        Err(laravel::Error::msg("array_merge(): Argument #1 must be of type array, Collection given"))
    }

    pub fn save_items(&mut self, _items: Vec<Value>) {}

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithEnums`. The PHP property is typed and starts uninitialised.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentWithEnums {
    backed_foo_bar_enum: Option<BackedFooBarEnum>,
}

#[livewire::component]
impl ComponentWithEnums {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `enum BackedFooBarEnum : string`.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum BackedFooBarEnum {
    Foo,
    Bar,
}

/// PHP: `Route::get('/{param1}/{param2}', fn () => throw new \Exception(...))`.
async fn user_route() -> Result<&'static str> {
    Err(abort_with(500, "I shouldn't get executed!"))
}

/// An application whose own route matches any two-segment path.
fn create_with_a_wildcard_route() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/{param1}/{param2}", user_route);
            });
        })
        .create()
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_livewire_route_works_with_user_route_with_the_same_signature
#[laravel::test(app = create_with_a_wildcard_route)]
async fn livewire_route_works_with_user_route_with_the_same_signature(app: Application) -> Result<()> {
    // The route is there and would fail a request it handled.
    app.get("/livewire-unit-test-endpoint/abc").await.assert_status(500);

    livewire(HasMountArguments::named("foo")).await?.refresh().await?.assert_successful();

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_method_accepts_arguments_to_pass_to_mount
#[laravel::test(app = create)]
async fn method_accepts_arguments_to_pass_to_mount(_app: Application) -> Result<()> {
    let component = livewire(HasMountArguments::named("foo")).await?;

    assert!(component.html().contains("foo"));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_set_multiple_with_array
#[laravel::test(app = create)]
async fn set_multiple_with_array(_app: Application) -> Result<()> {
    livewire(HasMountArguments::named("foo")).await?.set_many([("name".to_owned(), json!("bar"))]).await?.assert_set("name", "bar");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_set_for_backed_enums
#[laravel::test(app = create)]
async fn set_for_backed_enums(_app: Application) -> Result<()> {
    livewire(ComponentWithEnums::default())
        .await?
        .set("backedFooBarEnum", "foo")
        .await?
        .assert_set("backedFooBarEnum", BackedFooBarEnum::Foo)
        .assert_not_set("backedFooBarEnum", BackedFooBarEnum::Bar)
        .set("backedFooBarEnum", BackedFooBarEnum::Foo)
        .await?
        .assert_set("backedFooBarEnum", BackedFooBarEnum::Foo);

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_not_set
#[laravel::test(app = create)]
async fn assert_not_set(_app: Application) -> Result<()> {
    let component = livewire(HasMountArguments::named("bar"))
        .await?
        .assert_not_set("name", "foo")
        .set("name", 100)
        .await?
        .assert_not_set("name", "1e2")
        .set("name", 0)
        .await?
        .assert_not_set("name", false)
        .assert_not_set("name", Value::Null);

    // PHP ends with the loose `assertNotSet('name', null)`, which fails because `0 == null`.
    // Comparisons are exact here, so the failing assertion names the actual value.
    assert!(fails(|| component.assert_not_set("name", 0)));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_set_strict
#[laravel::test(app = create)]
async fn assert_set_strict(_app: Application) -> Result<()> {
    let component = livewire(HasMountArguments::named("foo")).await?.set("name", "").await?.assert_set("name", "");

    assert!(fails(|| component.assert_set("name", Value::Null)));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_not_set_strict
#[laravel::test(app = create)]
async fn assert_not_set_strict(_app: Application) -> Result<()> {
    let component = livewire(HasMountArguments::named("bar")).await?.set("name", "").await?.assert_not_set("name", Value::Null);

    assert!(fails(|| component.assert_not_set("name", "")));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_see
#[laravel::test(app = create)]
async fn assert_see(_app: Application) -> Result<()> {
    livewire(HasMountArguments::named("should see me")).await?.assert_see("should see me");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_see_unescaped
#[laravel::test(app = create)]
async fn assert_see_unescaped(_app: Application) -> Result<()> {
    // PHP: `assertSee('<p style', false)`. The unescaped form of `assert_see` is `assert_see_html`.
    let component = livewire(HasHtml::default()).await?.assert_see_html("<p style");

    // The escaped form does not find the markup.
    assert!(fails(|| component.assert_see("<p style")));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_see_multiple
#[laravel::test(app = create)]
async fn assert_see_multiple(_app: Application) -> Result<()> {
    // PHP: `assertSee(['should', 'see', 'me'])`, which checks each value in turn.
    livewire(HasMountArguments::named("should see me")).await?.assert_see("should").assert_see("see").assert_see("me");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_see_html
#[laravel::test(app = create)]
async fn assert_see_html(_app: Application) -> Result<()> {
    livewire(HasHtml::default()).await?.assert_see_html(r#"<p style="display: none">Hello HTML</p>"#);

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_dont_see_html
#[laravel::test(app = create)]
async fn assert_dont_see_html(_app: Application) -> Result<()> {
    livewire(HasHtml::default()).await?.assert_dont_see_html(r#"<span style="display: none">Hello HTML</span>"#);

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_dont_see
#[laravel::test(app = create)]
async fn assert_dont_see(_app: Application) -> Result<()> {
    livewire(HasMountArguments::named("should see me")).await?.assert_dont_see("no one should see this");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_dont_see_unescaped
#[laravel::test(app = create)]
async fn assert_dont_see_unescaped(_app: Application) -> Result<()> {
    // PHP: `assertDontSee('<span>', false)`. The unescaped form is `assert_dont_see_html`.
    livewire(HasHtml::default()).await?.assert_dont_see_html("<span>");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_dont_see_multiple
#[laravel::test(app = create)]
async fn assert_dont_see_multiple(_app: Application) -> Result<()> {
    // PHP: `assertDontSee(['nobody', 'really', 'knows'])`, which checks each value in turn.
    livewire(HasMountArguments::named("should see me"))
        .await?
        .assert_dont_see("nobody")
        .assert_dont_see("really")
        .assert_dont_see("knows");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_has_error_with_manually_added_error
#[laravel::test(app = create)]
async fn assert_has_error_with_manually_added_error(_app: Application) -> Result<()> {
    livewire(ValidatesDataWithSubmitStub::default()).await?.call("manuallyAddError", []).await?.assert_has_errors(&["bob"]);

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_type_errors_thrown_from_component_actions_are_rethrown
#[laravel::test(app = create)]
async fn type_errors_thrown_from_component_actions_are_rethrown(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithActionThatThrowsTypeError::default()).await?;

    let Err(error) = component.call("save", []).await else { panic!("the action's error was not returned") };
    assert_eq!(error.to_string(), "array_merge(): Argument #1 must be of type array, Collection given");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_type_errors_thrown_while_binding_component_action_parameters_are_rethrown
#[laravel::test(app = create)]
async fn type_errors_thrown_while_binding_component_action_parameters_are_rethrown(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithActionThatThrowsTypeError::default()).await?;

    let Err(error) = component.call("saveItems", [json!("not-an-array")]).await else {
        panic!("the binding error was not returned")
    };
    // PHP: "must be of type array, string given".
    let message = error.to_string();
    assert!(message.contains("saveItems"), "{message}");
    assert!(message.contains(r#"invalid type: string "not-an-array", expected a sequence"#), "{message}");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_testing_does_not_create_dynamic_properties_on_test_response
#[laravel::test(app = create)]
async fn testing_does_not_create_dynamic_properties_on_test_response(_app: Application) -> Result<()> {
    livewire(HasMountArguments::named("foo")).await?.assert_see("foo").set("name", "bar").await?.assert_see("bar");

    Ok(())
}
