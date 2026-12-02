//! Translated from upstream `src/Mechanisms/HandleComponents/UnitTest.php`.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;
use laravel::view::Html;
use livewire::LivewireServiceProvider;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::common::create;

/// PHP: `enum UnitSuit: string`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum UnitSuit {
    #[serde(rename = "H")]
    Hearts,
    #[serde(rename = "D")]
    Diamonds,
    #[serde(rename = "C")]
    Clubs,
    #[serde(rename = "S")]
    Spades,
}

/// PHP: the anonymous component with `public ?UnitSuit $selected`.
#[derive(Default, Serialize, Deserialize)]
struct NullableSuit {
    selected: Option<UnitSuit>,
}

#[livewire::component]
impl NullableSuit {
    fn render(&self) -> Html {
        let options: String = [UnitSuit::Hearts, UnitSuit::Diamonds, UnitSuit::Clubs, UnitSuit::Spades]
            .iter()
            .map(|suit| format!("<option>{suit:?}</option>"))
            .collect();

        Html::raw(format!(r#"<div><select wire:model.live="selected">{options}</select></div>"#))
    }
}

/// PHP: `SuitForm`. Its `selected` is uninitialised, which is `None` here.
#[derive(Default, Serialize, Deserialize)]
struct SuitForm {
    selected: Option<UnitSuit>,
}

/// PHP: the anonymous component with `public SuitForm $form`.
#[derive(Default, Serialize, Deserialize)]
struct WithSuitForm {
    form: SuitForm,
}

#[livewire::component]
impl WithSuitForm {
    fn render(&self) -> Html {
        Html::raw("<div><!--  --></div>")
    }
}

/// PHP: the anonymous component with `public $fooBar`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CamelCaseProperty {
    foo_bar: Value,
}

#[livewire::component]
impl CamelCaseProperty {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component with `public $foo_bar`.
#[derive(Default, Serialize, Deserialize)]
struct SnakeCaseProperty {
    foo_bar: Value,
}

#[livewire::component]
impl SnakeCaseProperty {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component whose `mount` sets `$value = -0.0`.
#[derive(Default, Serialize, Deserialize)]
struct NegativeZero {
    value: Value,
    refreshed: bool,
}

#[livewire::component]
impl NegativeZero {
    fn mount(&mut self) {
        self.value = json!(-0.0);
    }

    pub fn refresh(&mut self) {
        self.refreshed = true;
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component with `public string $name`.
#[derive(Default, Serialize, Deserialize)]
struct TypedName {
    name: String,
}

#[livewire::component]
impl TypedName {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component with `public int $count`, uninitialised.
#[derive(Default, Serialize, Deserialize)]
struct UninitializedCount {
    count: Option<i64>,
}

#[livewire::component]
impl UninitializedCount {
    fn render(&self) -> Html {
        let count = self.count.map(|count| count.to_string()).unwrap_or_default();

        Html::raw(format!(r#"<div><h1 dusk="count">count: {count};</h1></div>"#))
    }
}

/// PHP: `CountForm`.
#[derive(Default, Serialize, Deserialize)]
struct CountForm {
    count: Option<i64>,
}

/// PHP: the anonymous component with `public CountForm $form`.
#[derive(Default, Serialize, Deserialize)]
struct WithCountForm {
    form: CountForm,
}

#[livewire::component]
impl WithCountForm {
    fn render(&self) -> Html {
        Html::raw("<div><!--  --></div>")
    }
}

/// PHP: the anonymous component whose `mount` fills `$suits`, `$dates` and `$objects`.
#[derive(Default, Serialize, Deserialize)]
struct Deleting {
    suits: Vec<UnitSuit>,
    dates: Vec<Date>,
    objects: Vec<Map<String, Value>>,
}

#[livewire::component]
impl Deleting {
    fn mount(&mut self) -> Result<()> {
        self.suits = vec![UnitSuit::Hearts, UnitSuit::Diamonds, UnitSuit::Clubs, UnitSuit::Spades];
        self.objects = [("foo", "bar"), ("bing", "buzz"), ("ping", "pong")]
            .into_iter()
            .map(|(key, value)| Map::from_iter([(key.to_owned(), json!(value))]))
            .collect();
        self.dates = vec!["2001-01-01".parse()?, "2002-02-02".parse()?, "2003-03-03".parse()?];

        Ok(())
    }

    fn render(&self) -> Html {
        Html::raw("<div><!--  --></div>")
    }
}

/// PHP: `BasicComponent`.
#[derive(Default, Serialize, Deserialize)]
struct BasicComponent {
    name: Value,
}

#[livewire::component]
impl BasicComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// The input of the ordinary route in [`with_a_laravel_route`].
#[laravel::input]
struct Named {
    name: String,
}

/// PHP: `Route::post('laravel', fn () => 'laravel' . request()->input('name') . 'laravel')`.
async fn laravel_route(request: laravel::http::Request) -> Result<String> {
    let input: Named = request.parse()?;

    Ok(format!("laravel{}laravel", input.name))
}

/// An application that answers Livewire updates for `BasicComponent` and has an ordinary route.
fn with_a_laravel_route() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<BasicComponent>());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/laravel", laravel_route);
            });
        })
        .create()
}

/// The body of an update request for one component, as Livewire's client sends it.
fn update_of(snapshot: &str, updates: Value, calls: Value) -> Value {
    json!({ "components": [{ "snapshot": snapshot, "updates": updates, "calls": calls }] })
}

/// PHP: `config()->set('app.debug', true)`.
fn with_debug() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_DEBUG", "true")
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new());
        })
        .create()
}

/// How many `MethodNotFound` errors the application of [`with_debug_and_reporter`] reported.
static REPORTED_WITH_DEBUG: AtomicUsize = AtomicUsize::new(0);

/// An application with `APP_DEBUG` on that answers Livewire's update endpoint for `TypedName`
/// and counts the method-not-found errors it reports.
fn with_debug_and_reporter() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_DEBUG", "true")
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<TypedName>());
        })
        .with_errors(|errors, _| {
            errors.report(|_: &livewire::MethodNotFound| {
                REPORTED_WITH_DEBUG.fetch_add(1, Ordering::SeqCst);
            });
        })
        .create()
}

/// How many errors the application of [`without_debug`] reported.
static REPORTED: AtomicUsize = AtomicUsize::new(0);

/// An application with `APP_DEBUG` off that answers Livewire's update endpoint for `TypedName`
/// and counts the errors it reports. PHP: `config()->set('app.debug', false)`.
fn without_debug() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_DEBUG", "false")
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<TypedName>());
        })
        .with_errors(|errors, _| {
            errors.report_all(|_| {
                REPORTED.fetch_add(1, Ordering::SeqCst);
            });
        })
        .create()
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_it_uses_the_synthesizers_for_enum_property_updates_when_initial_state_is_null
#[laravel::test(app = create)]
async fn it_uses_the_synthesizers_for_enum_property_updates_when_initial_state_is_null(_app: Application) -> Result<()> {
    let component = livewire(NullableSuit::default())
        .await?
        .assert_set("selected", Value::Null)
        .set("selected", "D")
        .await?
        .assert_set("selected", UnitSuit::Diamonds);
    assert_eq!(component.instance().selected, Some(UnitSuit::Diamonds));

    component.set("selected", Value::Null).await?.assert_set("selected", Value::Null);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_it_uses_the_synthesizers_for_enum_property_updates_when_initial_state_is_null_inside_form_object
#[laravel::test(app = create)]
async fn it_uses_the_synthesizers_for_enum_property_updates_when_initial_state_is_null_inside_form_object(
    _app: Application,
) -> Result<()> {
    let component = livewire(WithSuitForm::default())
        .await?
        .assert_set("form.selected", Value::Null)
        .set("form.selected", "D")
        .await?
        .assert_set("form.selected", UnitSuit::Diamonds);
    assert_eq!(component.instance().form.selected, Some(UnitSuit::Diamonds));

    component.set("form.selected", Value::Null).await?.assert_set("form.selected", Value::Null);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_it_leaves_camel_case_params_when_matching_component_properties
#[laravel::test(app = create)]
async fn it_leaves_camel_case_params_when_matching_component_properties(_app: Application) -> Result<()> {
    livewire(CamelCaseProperty { foo_bar: json!("baz") }).await?.assert_set("fooBar", "baz");

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_it_leaves_snake_case_params_when_matching_component_properties
#[laravel::test(app = create)]
async fn it_leaves_snake_case_params_when_matching_component_properties(_app: Application) -> Result<()> {
    livewire(SnakeCaseProperty { foo_bar: json!("baz") }).await?.assert_set("foo_bar", "baz");

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_negative_zero_float_does_not_cause_checksum_corruption
#[laravel::test(app = create)]
async fn negative_zero_float_does_not_cause_checksum_corruption(_app: Application) -> Result<()> {
    livewire(NegativeZero::default()).await?.call("refresh", []).await?.assert_set("refreshed", true);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_nested_update_to_uninitialized_typed_property_throws_type_error_when_debug_is_enabled
#[laravel::test(app = with_debug)]
async fn nested_update_to_uninitialized_typed_property_throws_type_error_when_debug_is_enabled(_app: Application) -> Result<()> {
    let component = livewire(TypedName::default()).await?;

    assert!(component.set("name.first", "Caleb").await.is_err());

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_invalid_call_method_name_throws_method_not_found_when_debug_is_enabled
#[laravel::test(app = with_debug)]
async fn invalid_call_method_name_throws_method_not_found_when_debug_is_enabled(_app: Application) -> Result<()> {
    let component = livewire(TypedName::default()).await?;

    let Err(error) = component.call("missingAction", []).await else { panic!("`missingAction` should not be callable") };
    assert!(error.to_string().contains("missingAction"), "{error}");

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_method_not_found_exception_is_not_reported_when_debug_is_disabled
#[laravel::test(app = without_debug)]
async fn method_not_found_exception_is_not_reported_when_debug_is_disabled(app: Application) -> Result<()> {
    // Upstream hands a `MethodNotFoundException` to the exception handler directly; here the
    // error is raised by a request that calls a method the component does not have.
    let component = livewire(TypedName::default()).await?;
    let key = laravel::config().app.key.clone().expect("the test application has a key");

    let response = app
        .post(livewire::UPDATE_URI).header("X-Livewire", "true")
        .json(json!({
            "components": [{
                "snapshot": component.snapshot().encode(key.as_bytes()),
                "updates": {},
                "calls": [{ "method": "invalidAction", "params": [], "metadata": {} }],
            }],
        }))
        .await;

    assert!(response.status().is_client_error(), "the call should be refused, got {}", response.status());
    assert_eq!(REPORTED.load(Ordering::SeqCst), 0);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_it_restores_laravel_middleware_after_livewire_test
#[laravel::test(app = with_a_laravel_route)]
async fn it_restores_laravel_middleware_after_livewire_test(app: Application) -> Result<()> {
    // Upstream's harness goes through the update route with string trimming switched off, and
    // the test checks that it is back on afterwards. Here the route itself is posted to: it
    // keeps what was typed, and an ordinary route still gets its input trimmed.
    let component = livewire(BasicComponent::default()).await?.set("name", "test").await?.assert_set("name", "test");

    let response = app
        .post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(update_of(component.encoded(), json!({ "name": "    aaa    " }), json!([])))
        .await;
    response.assert_ok();
    let snapshot: Value = serde_json::from_str(response.json()["components"][0]["snapshot"].as_str().expect("a snapshot"))?;
    assert_eq!(snapshot["data"]["name"], "    aaa    ");

    app.post("/laravel").form(json!({ "name": "    aaa    " })).await.assert_see("laravelaaalaravel");

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_uninitialized_integer_can_be_set_to_empty_string
#[laravel::test(app = create)]
async fn uninitialized_integer_can_be_set_to_empty_string(_app: Application) -> Result<()> {
    livewire(UninitializedCount::default())
        .await?
        .assert_see("count: ;")
        .set("count", 1)
        .await?
        .assert_see("count: 1;")
        .set("count", "")
        .await?
        .assert_see("count: ;");

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_uninitialized_integer_in_a_form_object_can_be_set_to_empty_string
#[laravel::test(app = create)]
async fn uninitialized_integer_in_a_form_object_can_be_set_to_empty_string(_app: Application) -> Result<()> {
    livewire(WithCountForm::default())
        .await?
        .assert_set("form.count", Value::Null)
        .set("form.count", 1)
        .await?
        .assert_set("form.count", 1)
        .set("form.count", "")
        .await?
        .assert_set("form.count", Value::Null);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_it_bypasses_synthesizer_hydration_when_deleting
#[laravel::test(app = create)]
async fn it_bypasses_synthesizer_hydration_when_deleting(_app: Application) -> Result<()> {
    // A PHP array keeps its keys when one is unset (`[0 => .., 2 => ..]`); a list here closes
    // the gap.
    let component = livewire(Deleting::default())
        .await?
        .set("objects.1", "__rm__")
        .await?
        .assert_set("objects", json!([{ "foo": "bar" }, { "ping": "pong" }]))
        .set("dates.1", "__rm__")
        .await?
        .assert_set("dates", ["2001-01-01".parse::<Date>()?, "2003-03-03".parse::<Date>()?])
        .set("suits.1", "__rm__")
        .await?
        .assert_set("suits", [UnitSuit::Hearts, UnitSuit::Clubs, UnitSuit::Spades]);
    assert_eq!(component.instance().suits, [UnitSuit::Hearts, UnitSuit::Clubs, UnitSuit::Spades]);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_nested_update_to_uninitialized_typed_property_returns_419_when_debug_is_disabled
#[laravel::test(app = without_debug)]
async fn nested_update_to_uninitialized_typed_property_returns_419_when_debug_is_disabled(app: Application) -> Result<()> {
    let component = livewire(TypedName::default()).await?;

    app.post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(update_of(component.encoded(), json!({ "name.first": "Caleb" }), json!([])))
        .await
        .assert_status(419);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_invalid_call_method_name_returns_419_when_debug_is_disabled
#[laravel::test(app = without_debug)]
async fn invalid_call_method_name_returns_419_when_debug_is_disabled(app: Application) -> Result<()> {
    let component = livewire(TypedName::default()).await?;

    app.post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(update_of(component.encoded(), json!({}), json!([{ "method": "|", "params": [], "metadata": {} }])))
        .await
        .assert_status(419);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/UnitTest.php :: test_method_not_found_exception_is_reported_when_debug_is_enabled
#[laravel::test(app = with_debug_and_reporter)]
async fn method_not_found_exception_is_reported_when_debug_is_enabled(app: Application) -> Result<()> {
    assert!(laravel::config().app.debug);
    // Upstream hands a `MethodNotFoundException` to the exception handler directly; here the
    // error is raised by a request that calls a method the component does not have.
    let component = livewire(TypedName::default()).await?;

    app.post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(update_of(component.encoded(), json!({}), json!([{ "method": "invalidAction", "params": [], "metadata": {} }])))
        .await
        .assert_not_found()
        .assert_reported::<livewire::MethodNotFound>();
    assert_eq!(REPORTED_WITH_DEBUG.load(Ordering::SeqCst), 1);

    Ok(())
}
