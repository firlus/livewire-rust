//! Translated from upstream `src/Features/SupportTesting/UnitTest.php`.

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};

use laravel::testing::prelude::*;
use laravel::view::Html;
use laravel::{Result, abort_with};
use livewire::testing::{SeesLivewire, Step, mounting, test as livewire};
use livewire::{Effects, LivewireServiceProvider, Rule, Rules};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// Whether a harness assertion fails. PHP: `$this->expectException(ExpectationFailedException::class)`
/// before the assertion.
fn fails<T>(assertion: impl FnOnce() -> T) -> bool {
    catch_unwind(AssertUnwindSafe(assertion)).is_err()
}

/// The message a failing harness assertion panics with, or `None` when it passes.
/// PHP: `expectException(...)` with `expectExceptionMessage(...)`.
fn failure<T>(assertion: impl FnOnce() -> T) -> Option<String> {
    let payload = catch_unwind(AssertUnwindSafe(assertion)).err()?;
    let message = payload.downcast_ref::<String>().cloned().or_else(|| payload.downcast_ref::<&str>().map(|text| (*text).to_owned()));

    Some(message.unwrap_or_default())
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

/// PHP: `ValidatesDataWithSubmitStub`.
#[derive(Default, Serialize, Deserialize)]
struct ValidatesDataWithSubmitStub {
    foo: Value,
    bar: Value,
}

#[livewire::component]
impl ValidatesDataWithSubmitStub {
    pub fn submit(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("foo", "required").field("bar", "required"))?;

        Ok(())
    }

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

/// PHP: `NotificationBadgeForRenderAssertions`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotificationBadgeForRenderAssertions {
    notification_id: i64,
    count: i64,
}

impl Default for NotificationBadgeForRenderAssertions {
    fn default() -> Self {
        Self { notification_id: 1, count: 1 }
    }
}

#[livewire::component]
impl NotificationBadgeForRenderAssertions {
    #[on("notification-read")]
    pub fn mark_as_read(&mut self, notification_id: i64, effects: &mut Effects) {
        if notification_id != self.notification_id {
            effects.skip_render();
            return;
        }

        self.count = 0;
    }

    #[renderless]
    pub fn renderless_action(&mut self) {}

    pub fn replace_html(&mut self, effects: &mut Effects) {
        effects.skip_render_with("<div>Replacement</div>");
    }

    pub fn forbidden(&mut self) -> Result<()> {
        Err(laravel::abort(403))
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the component `foo` that `make:livewire foo` generates.
#[derive(Default, Serialize, Deserialize)]
struct Foo {}

#[livewire::component(name = "foo")]
impl Foo {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// An application with the pages upstream renders from the views `render-component` (with
/// `component => 'foo'`) and `null-view`.
fn create_with_pages() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<Foo>());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/render-component", async || livewire::mount(Foo::default()).await);
                route.get("/null-view", async || Html::raw(""));
            });
        })
        .create()
}

/// PHP: `HasMountArgumentsButDoesntPassThemToBladeView`.
#[derive(Default, Serialize, Deserialize)]
struct HasMountArgumentsButDoesntPassThemToBladeView {
    name: Value,
}

#[livewire::component]
impl HasMountArgumentsButDoesntPassThemToBladeView {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWhichReceivesEvent`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWhichReceivesEvent {}

#[livewire::component]
impl ComponentWhichReceivesEvent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `DispatchesEventsComponentStub`.
#[derive(Default, Serialize, Deserialize)]
struct DispatchesEventsComponentStub {}

#[livewire::component]
impl DispatchesEventsComponentStub {
    pub fn dispatch_foo(&mut self, effects: &mut Effects) {
        effects.dispatch("foo", json!([]));
    }

    pub fn dispatch_foo_with_param(&mut self, param: Value, effects: &mut Effects) {
        effects.dispatch("foo", json!([param]));
    }

    pub fn dispatch_foo_to_some_component(&mut self, effects: &mut Effects) {
        effects.dispatch_to("some-component", "foo", json!([]));
    }

    pub fn dispatch_foo_to_some_component_with_param(&mut self, param: Value, effects: &mut Effects) {
        effects.dispatch_to("some-component", "foo", json!([param]));
    }

    pub fn dispatch_foo_to_a_component_as_a_model(&mut self, effects: &mut Effects) {
        effects.dispatch_to(<ComponentWhichReceivesEvent as livewire::Component>::NAME, "foo", json!([]));
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ValidatesDataWithCustomRuleStub`. Its rule `CustomValidationRule` fails a `false` with
/// "My custom message"; PHP identifies the rule by its class name, here it has the name it is
/// given.
#[derive(Default, Serialize, Deserialize)]
struct ValidatesDataWithCustomRuleStub {
    foo: bool,
}

#[livewire::component]
impl ValidatesDataWithCustomRuleStub {
    pub fn submit(&mut self) -> Result<()> {
        let rule = Rule::custom("CustomValidationRule", "My custom message", |value| value != &Value::Bool(false));
        livewire::validate_with(self, Rules::new().field("foo", rule))?;

        Ok(())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ValidatesDataWithRealTimeStub`.
#[derive(Default, Serialize, Deserialize)]
struct ValidatesDataWithRealTimeStub {
    foo: Value,
    bar: Value,
}

#[livewire::component]
impl ValidatesDataWithRealTimeStub {
    fn updated(&mut self, field: &str) -> Result<()> {
        let rules = Rules::new().field("foo", "required|min:6").field("bar", "required");

        livewire::validate_only_with(self, field, rules).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithMethodThatReturnsData`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithMethodThatReturnsData {}

#[livewire::component]
impl ComponentWithMethodThatReturnsData {
    pub fn foo(&mut self) -> &'static str {
        "bar"
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_render_assertions_follow_the_latest_request
#[laravel::test(app = create)]
async fn render_assertions_follow_the_latest_request(_app: Application) -> Result<()> {
    livewire(NotificationBadgeForRenderAssertions::default())
        .await?
        .assert_render_not_skipped()
        .call("$refresh", [])
        .await?
        .assert_render_not_skipped()
        .dispatch("notification-read", json!({ "notificationId": 999 }))
        .await?
        .assert_render_skipped()
        .assert_set("count", 1)
        .dispatch("notification-read", json!({ "notificationId": 1 }))
        .await?
        .assert_render_not_skipped()
        .assert_set("count", 0)
        .call("renderlessAction", [])
        .await?
        .assert_render_skipped()
        .call("$refresh", [])
        .await?
        .assert_render_not_skipped()
        .call("replaceHtml", [])
        .await?
        .assert_render_skipped()
        .assert_see("Replacement");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_render_skipped_assertion_fails_when_rendering_was_not_skipped
#[laravel::test(app = create)]
async fn render_skipped_assertion_fails_when_rendering_was_not_skipped(_app: Application) -> Result<()> {
    let component = livewire(NotificationBadgeForRenderAssertions::default()).await?.call("$refresh", []).await?;

    let message = failure(|| component.assert_render_skipped()).expect("the assertion should fail");
    assert!(message.contains("Failed asserting that component rendering was skipped."), "{message}");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_render_not_skipped_assertion_fails_when_rendering_was_skipped
#[laravel::test(app = create)]
async fn render_not_skipped_assertion_fails_when_rendering_was_skipped(_app: Application) -> Result<()> {
    let component = livewire(NotificationBadgeForRenderAssertions::default())
        .await?
        .dispatch("notification-read", json!({ "notificationId": 999 }))
        .await?;

    let message = failure(|| component.assert_render_not_skipped()).expect("the assertion should fail");
    assert!(message.contains("Failed asserting that component rendering was not skipped."), "{message}");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_render_skipped_assertion_does_not_pass_for_a_failed_request
#[laravel::test(app = create)]
async fn render_skipped_assertion_does_not_pass_for_a_failed_request(_app: Application) -> Result<()> {
    let step = livewire(NotificationBadgeForRenderAssertions::default()).await?.call("forbidden", []).await;

    assert!(fails(|| step.assert_render_skipped()));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_render_not_skipped_assertion_does_not_pass_for_a_failed_request
#[laravel::test(app = create)]
async fn render_not_skipped_assertion_does_not_pass_for_a_failed_request(_app: Application) -> Result<()> {
    let step = livewire(NotificationBadgeForRenderAssertions::default()).await?.call("forbidden", []).await;

    assert!(fails(|| step.assert_render_not_skipped()));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_can_assert_see_livewire_on_standard_blade_view
#[laravel::test(app = create_with_pages)]
async fn can_assert_see_livewire_on_standard_blade_view(app: Application) -> Result<()> {
    app.get("/render-component").await.assert_ok().assert_see_livewire("foo");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_can_assert_see_livewire_on_standard_blade_view_using_class_name
#[laravel::test(app = create_with_pages)]
async fn can_assert_see_livewire_on_standard_blade_view_using_class_name(app: Application) -> Result<()> {
    app.get("/render-component").await.assert_ok().assert_see_livewire_of::<Foo>();

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_see_livewire_fails_when_the_component_is_not_present
#[laravel::test(app = create_with_pages)]
async fn assert_see_livewire_fails_when_the_component_is_not_present(app: Application) -> Result<()> {
    let response = app.get("/null-view").await;
    response.assert_ok();

    assert!(fails(|| {
        response.assert_see_livewire("foo");
    }));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_see_livewire_fails_when_the_component_is_not_present_using_class_name
#[laravel::test(app = create_with_pages)]
async fn assert_see_livewire_fails_when_the_component_is_not_present_using_class_name(app: Application) -> Result<()> {
    let response = app.get("/null-view").await;
    response.assert_ok();

    assert!(fails(|| {
        response.assert_see_livewire_of::<Foo>();
    }));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_can_assert_dont_see_livewire_on_standard_blade_view
#[laravel::test(app = create_with_pages)]
async fn can_assert_dont_see_livewire_on_standard_blade_view(app: Application) -> Result<()> {
    app.get("/null-view").await.assert_ok().assert_dont_see_livewire("foo");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_dont_see_livewire_fails_when_the_component_is_present
#[laravel::test(app = create_with_pages)]
async fn assert_dont_see_livewire_fails_when_the_component_is_present(app: Application) -> Result<()> {
    let response = app.get("/render-component").await;
    response.assert_ok();

    assert!(fails(|| {
        response.assert_dont_see_livewire("foo");
    }));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_dont_see_livewire_fails_when_the_component_is_present_using_class_name
#[laravel::test(app = create_with_pages)]
async fn assert_dont_see_livewire_fails_when_the_component_is_present_using_class_name(app: Application) -> Result<()> {
    let response = app.get("/render-component").await;
    response.assert_ok();

    assert!(fails(|| {
        response.assert_dont_see_livewire_of::<Foo>();
    }));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_can_assert_dont_see_livewire_on_standard_blade_view_using_class_name
#[laravel::test(app = create_with_pages)]
async fn can_assert_dont_see_livewire_on_standard_blade_view_using_class_name(app: Application) -> Result<()> {
    app.get("/null-view").await.assert_ok().assert_dont_see_livewire_of::<Foo>();

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_set
#[laravel::test(app = create)]
async fn assert_set(_app: Application) -> Result<()> {
    // PHP also has the loose `assertSet('name', null)` after setting 0, which passes because
    // `0 == null`. Comparisons are exact here, so that step is the failing one at the end.
    let component = livewire(HasMountArguments::named("foo"))
        .await?
        .assert_set("name", "foo")
        .set("name", "info")
        .await?
        .assert_set("name", "info")
        .set("name", "is_array")
        .await?
        .assert_set("name", "is_array")
        .set("name", 0)
        .await?
        .assert_set("name", 0)
        .assert_set_where("name", |value| value == &json!(0));

    assert!(fails(|| component.assert_set("name", Value::Null)));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_snapshot_set_strict
#[laravel::test(app = create)]
async fn assert_snapshot_set_strict(_app: Application) -> Result<()> {
    let component = livewire(HasMountArguments::named("foo")).await?.set("name", "").await?.assert_snapshot_set("name", "");

    assert!(fails(|| component.assert_snapshot_set("name", Value::Null)));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_snapshot_not_set_strict
#[laravel::test(app = create)]
async fn assert_snapshot_not_set_strict(_app: Application) -> Result<()> {
    let component =
        livewire(HasMountArguments::named("foo")).await?.set("name", "").await?.assert_snapshot_not_set("name", Value::Null);

    assert!(fails(|| component.assert_snapshot_not_set("name", "")));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_count
#[laravel::test(app = create)]
async fn assert_count(_app: Application) -> Result<()> {
    livewire(HasMountArgumentsButDoesntPassThemToBladeView { name: json!(["foo"]) })
        .await?
        .assert_count("name", 1)
        .set("name", ["foo", "bar"])
        .await?
        .assert_count("name", 2)
        .set("name", ["foo", "bar", "baz"])
        .await?
        .assert_count("name", 3)
        .set("name", json!([]))
        .await?
        .assert_count("name", 0);

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_see_doesnt_include_wire_id_and_wire_data_attribute
#[laravel::test(app = create)]
async fn assert_see_doesnt_include_wire_id_and_wire_data_attribute(_app: Application) -> Result<()> {
    livewire(HasMountArgumentsButDoesntPassThemToBladeView { name: json!("shouldnt see me") })
        .await?
        .assert_dont_see("shouldnt see me");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_dispatched
#[laravel::test(app = create)]
async fn assert_dispatched(_app: Application) -> Result<()> {
    livewire(DispatchesEventsComponentStub::default())
        .await?
        .call("dispatchFoo", [])
        .await?
        .assert_dispatched("foo")
        .call("dispatchFooWithParam", [json!("bar")])
        .await?
        .assert_dispatched_with("foo", json!(["bar"]))
        .call("dispatchFooWithParam", [json!("info")])
        .await?
        .assert_dispatched_with("foo", json!(["info"]))
        .call("dispatchFooWithParam", [json!("last")])
        .await?
        .assert_dispatched_with("foo", json!(["last"]))
        .call("dispatchFooWithParam", [json!("retry")])
        .await?
        .assert_dispatched_with("foo", json!(["retry"]))
        .call("dispatchFooWithParam", [json!("baz")])
        .await?
        .assert_dispatched_where("foo", |event, params| event == "foo" && params == &json!(["baz"]));

    Ok(())
}

/// Whether the last request dispatched `name` to `component` with exactly these parameters.
/// PHP: `assertDispatchedTo($component, $name, ...$params)`; the harness has that assertion
/// only without parameters.
fn dispatched_to(effects: &Value, component: &str, name: &str, check: impl Fn(&str, &Value) -> bool) -> bool {
    effects["dispatches"].as_array().is_some_and(|events| {
        events.iter().any(|event| event["name"] == name && event["component"] == component && check(name, &event["params"]))
    })
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_dispatched_to
#[laravel::test(app = create)]
async fn assert_dispatched_to(_app: Application) -> Result<()> {
    let receiver = <ComponentWhichReceivesEvent as livewire::Component>::NAME;

    let component = livewire(DispatchesEventsComponentStub::default())
        .await?
        .call("dispatchFooToSomeComponent", [])
        .await?
        .assert_dispatched_to("some-component", "foo")
        .call("dispatchFooToAComponentAsAModel", [])
        .await?
        .assert_dispatched_to(receiver, "foo")
        .call("dispatchFooToSomeComponentWithParam", [json!("bar")])
        .await?
        .assert_dispatched_to("some-component", "foo");
    assert!(dispatched_to(component.effects(), "some-component", "foo", |_, params| params == &json!(["bar"])));
    assert!(!dispatched_to(component.effects(), "some-component", "foo", |_, params| params == &json!(["baz"])));

    let component = component.call("dispatchFooToSomeComponentWithParam", [json!("bar")]).await?;
    assert!(dispatched_to(component.effects(), "some-component", "foo", |event, params| {
        event == "foo" && params == &json!(["bar"])
    }));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_not_dispatched
#[laravel::test(app = create)]
async fn assert_not_dispatched(_app: Application) -> Result<()> {
    livewire(DispatchesEventsComponentStub::default())
        .await?
        .assert_not_dispatched("foo")
        .call("dispatchFoo", [])
        .await?
        .assert_not_dispatched("bar")
        .call("dispatchFooWithParam", [json!("not-bar")])
        .await?
        .assert_not_dispatched_with("foo", json!(["bar"]))
        .call("dispatchFooWithParam", [json!("foo")])
        .await?
        .assert_not_dispatched_with("bar", json!(["foo"]))
        .call("dispatchFooWithParam", [json!("baz")])
        .await?
        .assert_not_dispatched_where("bar", |event, params| event != "bar" && params == &json!(["baz"]))
        .call("dispatchFooWithParam", [json!("baz")])
        .await?
        .assert_not_dispatched_where("foo", |event, params| event != "foo" && params != &json!(["bar"]));

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_has_errors
#[laravel::test(app = create)]
async fn assert_has_errors(_app: Application) -> Result<()> {
    livewire(ValidatesDataWithSubmitStub::default())
        .await?
        .call("submit", [])
        .await?
        .assert_has_errors(&[])
        .assert_has_errors(&["foo"])
        .assert_has_error("foo", "required")
        .assert_has_error("foo", "The foo field is required.")
        .assert_has_error("foo", "required")
        .assert_has_error("bar", "required")
        .assert_has_error("foo", "The foo field is required.")
        .assert_has_error("bar", "The bar field is required.")
        .assert_has_error_where("foo", |rules, messages| {
            rules.iter().any(|rule| rule == "required") && messages.iter().any(|message| message == "The foo field is required.")
        });

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_has_errors_with_validation_class
#[laravel::test(app = create)]
async fn assert_has_errors_with_validation_class(_app: Application) -> Result<()> {
    let component = livewire(ValidatesDataWithCustomRuleStub::default())
        .await?
        .call("submit", [])
        .await?
        .assert_has_errors(&[])
        .assert_has_errors(&["foo"])
        .assert_has_error("foo", "CustomValidationRule")
        .assert_has_error("foo", "My custom message")
        .assert_has_error_where("foo", |rules, messages| {
            rules.iter().any(|rule| rule == "CustomValidationRule") && messages.iter().any(|message| message == "My custom message")
        })
        .set("foo", true)
        .await?
        .call("submit", [])
        .await?
        .assert_has_no_errors()
        .assert_has_no_error("foo")
        .assert_has_no_error_rule("foo", "CustomValidationRule");

    // PHP: `assertHasNoErrors(['foo' => 'My custom message'])`.
    let messages = component.errors().get("foo").cloned().unwrap_or_default();
    assert!(!messages.iter().any(|message| message == "My custom message"), "{messages:?}");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_has_error_with_submit_validation
#[laravel::test(app = create)]
async fn assert_has_error_with_submit_validation(_app: Application) -> Result<()> {
    livewire(ValidatesDataWithSubmitStub::default())
        .await?
        .call("submit", [])
        .await?
        .assert_has_errors(&["foo"])
        .assert_has_errors(&["foo", "bar"])
        .assert_has_error("foo", "required")
        .assert_has_error("bar", "required");

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_has_error_with_real_time_validation
#[laravel::test(app = create)]
async fn assert_has_error_with_real_time_validation(_app: Application) -> Result<()> {
    livewire(ValidatesDataWithRealTimeStub::default())
        .await?
        .set("foo", "bar")
        .await?
        .assert_has_errors(&["foo"])
        .assert_has_no_error("bar")
        .assert_has_error("foo", "min")
        .assert_has_no_error_rule("foo", "required")
        .set("bar", "")
        .await?
        .assert_has_errors(&["foo", "bar"]);

    Ok(())
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_assert_response_of_calling_method
#[laravel::test(app = create)]
async fn assert_response_of_calling_method(_app: Application) -> Result<()> {
    livewire(ComponentWithMethodThatReturnsData::default())
        .await?
        .call("foo", [])
        .await?
        .assert_returned("bar")
        .assert_returned_where(|data| data == "bar");

    Ok(())
}

/// PHP: `ValidatesDataWithRulesHasParams`.
#[derive(Default, Serialize, Deserialize)]
struct ValidatesDataWithRulesHasParams {
    foo: Value,
    bar: Value,
}

#[livewire::component(name = "validates-data-with-rules-has-params")]
impl ValidatesDataWithRulesHasParams {
    pub fn submit(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("foo", "string|min:2"))?;

        Ok(())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_it_ignores_rules_with_params
#[laravel::test(app = create)]
async fn it_ignores_rules_with_params(_app: Application) -> Result<()> {
    livewire(ValidatesDataWithRulesHasParams::default())
        .await?
        .call("submit", [])
        .await?
        .assert_has_error("foo", "min")
        .assert_has_error("foo", "min:2")
        .set("foo", "FOO")
        .await?
        .assert_has_no_error_rule("foo", "min")
        .assert_has_no_error_rule("foo", "min:2");

    Ok(())
}

/// PHP: the anonymous component that reads cookies in `mount`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadsCookiesInMount {
    colour_cookie: String,
    name_cookie: String,
}

#[livewire::component(name = "reads-cookies-in-mount")]
impl ReadsCookiesInMount {
    fn mount(&mut self) {
        // PHP: `request()->cookie('colour')`.
        let request = livewire::request().expect("the test runs the component in a request");
        self.colour_cookie = request.cookie("colour").unwrap_or_default();
        self.name_cookie = request.cookie("name").unwrap_or_default();
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_can_set_cookies_for_use_with_testing
#[laravel::test(app = create)]
async fn can_set_cookies_for_use_with_testing(_app: Application) -> Result<()> {
    // PHP: `Livewire::withCookies(['colour' => 'blue'])->withCookie('name', 'Taylor')`.
    mounting()
        .cookie("colour", "blue")
        .cookie("name", "Taylor")
        .test(ReadsCookiesInMount::default())
        .await?
        .assert_set("colourCookie", "blue")
        .assert_set("nameCookie", "Taylor");

    Ok(())
}

/// PHP: the anonymous component that reads headers in `mount`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadsHeadersInMount {
    colour_header: String,
    name_header: String,
}

#[livewire::component(name = "reads-headers-in-mount")]
impl ReadsHeadersInMount {
    fn mount(&mut self) {
        // PHP: `request()->header('colour')`.
        let request = livewire::request().expect("the test runs the component in a request");
        self.colour_header = request.header("colour").unwrap_or_default().to_owned();
        self.name_header = request.header("name").unwrap_or_default().to_owned();
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_can_set_headers_for_use_with_testing
#[laravel::test(app = create)]
async fn can_set_headers_for_use_with_testing(_app: Application) -> Result<()> {
    // PHP: `Livewire::withHeaders(['colour' => 'blue', 'name' => 'Taylor'])`.
    mounting()
        .header("colour", "blue")
        .header("name", "Taylor")
        .test(ReadsHeadersInMount::default())
        .await?
        .assert_set("colourHeader", "blue")
        .assert_set("nameHeader", "Taylor");

    Ok(())
}

/// PHP: the anonymous component that reads cookies in a method.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadsCookiesInMethod {
    colour_cookie: String,
    name_cookie: String,
}

#[livewire::component(name = "reads-cookies-in-method")]
impl ReadsCookiesInMethod {
    pub fn set_the_cookies(&mut self) {
        let request = livewire::request().expect("the test runs the component in a request");
        self.colour_cookie = request.cookie("colour").unwrap_or_default();
        self.name_cookie = request.cookie("name").unwrap_or_default();
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportTesting/UnitTest.php :: test_can_set_cookies_and_use_it_for_testing_subsequent_request
#[laravel::test(app = create)]
async fn can_set_cookies_and_use_it_for_testing_subsequent_request(_app: Application) -> Result<()> {
    mounting()
        .cookie("colour", "blue")
        .cookie("name", "Taylor")
        .test(ReadsCookiesInMethod::default())
        .await?
        .assert_set("colourCookie", "")
        .call("setTheCookies", [])
        .await?
        .assert_set("colourCookie", "blue")
        .assert_set("nameCookie", "Taylor");

    Ok(())
}
