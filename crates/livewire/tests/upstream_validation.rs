//! Translated from upstream `src/Features/SupportValidation/UnitTest.php`.
//!
//! PHP's `#[Validate(...)]` on a property has no attribute here: its rule goes into `rules()`
//! and the validation it runs when the browser updates the property is a `validate_only` call
//! in an `updated` hook.

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::{Testable, test as livewire};
use livewire::{Context, Effects, Errors, Rule, Rules};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::common::create;

/// Whether a harness assertion fails. PHP: catching `AssertionFailedError`.
fn fails<T>(assertion: impl FnOnce() -> T) -> bool {
    catch_unwind(AssertUnwindSafe(assertion)).is_err()
}

/// PHP: the anonymous components of `test_update_triggers_rule_attribute` and
/// `test_deprecated_rule_alias_can_be_used`, which differ only in the attribute's name.
#[derive(Default, Serialize, Deserialize)]
struct RequiredFooAndBar {
    foo: String,
    bar: String,
}

#[livewire::component]
impl RequiredFooAndBar {
    fn rules(&self) -> Rules {
        Rules::new().field("foo", "required").field("bar", "required")
    }

    fn updated(&mut self, path: &str) -> Result<()> {
        livewire::validate_only(self, path).map(|_| ())
    }

    pub fn clear(&mut self, effects: &mut Effects) {
        effects.clear_errors([]);
    }

    pub fn save(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of `test_validate_can_be_used_without_a_rule`. Only `foo` has
/// the bare `#[Validate]`, so only `foo` validates when updated.
#[derive(Default, Serialize, Deserialize)]
struct ValidateWithoutARule {
    foo: String,
    bar: String,
}

#[livewire::component]
impl ValidateWithoutARule {
    fn rules(&self) -> Rules {
        Rules::new().field("foo", "required").field("bar", "required")
    }

    fn updated_foo(&mut self) -> Result<()> {
        livewire::validate_only(self, "foo").map(|_| ())
    }

    pub fn clear(&mut self, effects: &mut Effects) {
        effects.clear_errors([]);
    }

    pub fn save(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous components of the two `..._wildcard_rules_..._triggers_realtime_validation`
/// tests. Inline in the attribute or returned by `rules()`, the rules end up in `rules()` here.
#[derive(Default, Serialize, Deserialize)]
struct WildcardItems {
    items: Vec<String>,
}

#[livewire::component]
impl WildcardItems {
    fn rules(&self) -> Rules {
        Rules::new().field("items", [Rule::array()]).field("items.*", [Rule::required(), Rule::min(3)])
    }

    fn updated(&mut self, path: &str) -> Result<()> {
        livewire::validate_only(self, path).map(|_| ())
    }

    pub fn save(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of `test_realtime_validation_can_be_opted_out_of`. `foo` has
/// `onUpdate: false`, so only `bar` validates when updated.
#[derive(Default, Serialize, Deserialize)]
struct RealtimeOptOut {
    foo: String,
    bar: String,
}

#[livewire::component]
impl RealtimeOptOut {
    fn rules(&self) -> Rules {
        Rules::new().field("foo", "required|min:3").field("bar", "required|min:3")
    }

    fn updated_bar(&mut self) -> Result<()> {
        livewire::validate_only(self, "bar").map(|_| ())
    }

    pub fn clear(&mut self, effects: &mut Effects) {
        effects.clear_errors([]);
    }

    pub fn save(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous components of `test_rule_attribute_supports_custom_attribute` (`attribute:`)
/// and `..._as_alias` (`as:`).
#[derive(Default, Serialize, Deserialize)]
struct CustomAttribute {
    foo: String,
}

#[livewire::component]
impl CustomAttribute {
    fn rules(&self) -> Rules {
        Rules::new().field("foo", "required|min:3").attribute("foo", "The Foo")
    }

    fn updated(&mut self, path: &str) -> Result<()> {
        livewire::validate_only(self, path).map(|_| ())
    }

    pub fn clear(&mut self, effects: &mut Effects) {
        effects.clear_errors([]);
    }

    pub fn save(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of `test_rule_attribute_supports_custom_messages`.
#[derive(Default, Serialize, Deserialize)]
struct CustomMessage {
    foo: String,
}

#[livewire::component]
impl CustomMessage {
    fn rules(&self) -> Rules {
        Rules::new().field("foo", "min:5").message("foo.min", "Your foo is too short.")
    }

    fn updated(&mut self, path: &str) -> Result<()> {
        livewire::validate_only(self, path).map(|_| ())
    }

    pub fn clear(&mut self, effects: &mut Effects) {
        effects.clear_errors([]);
    }

    pub fn save(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of
/// `test_rule_attribute_supports_custom_messages_when_using_repeated_attributes`.
#[derive(Default, Serialize, Deserialize)]
struct RepeatedMessages {
    title: String,
}

#[livewire::component]
impl RepeatedMessages {
    fn rules(&self) -> Rules {
        Rules::new()
            .field("title", "required|min:3")
            .message("title.required", "Please provide a post title")
            .message("title.min", "This title is too short")
    }

    fn updated(&mut self, path: &str) -> Result<()> {
        livewire::validate_only(self, path).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of
/// `test_rule_attributes_can_contain_rules_for_multiple_properties`. The attribute sits on `foo`
/// and holds the rules of `foo` and `bar`, so only `foo` validates when updated.
#[derive(Default, Serialize, Deserialize)]
struct RulesForMultipleProperties {
    foo: String,
    bar: String,
}

#[livewire::component]
impl RulesForMultipleProperties {
    fn rules(&self) -> Rules {
        Rules::new().field("foo", "required").field("bar", "required")
    }

    fn updated_foo(&mut self) -> Result<()> {
        livewire::validate_only(self, "foo").map(|_| ())
    }

    pub fn clear(&mut self, effects: &mut Effects) {
        effects.clear_errors([]);
    }

    pub fn save(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous components of `test_rule_attributes_can_contain_multiple_rules` (one
/// attribute with a list) and `..._userland` (three attributes).
#[derive(Default, Serialize, Deserialize)]
struct MultipleRules {
    foo: String,
}

#[livewire::component]
impl MultipleRules {
    fn rules(&self) -> Rules {
        Rules::new().field("foo", [Rule::required(), Rule::min(2), Rule::max(3)])
    }

    fn updated(&mut self, path: &str) -> Result<()> {
        livewire::validate_only(self, path).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of `test_rule_attributes_can_be_repeated`.
#[derive(Default, Serialize, Deserialize)]
struct RepeatedRules {
    foo: String,
    bar: String,
}

#[livewire::component]
impl RepeatedRules {
    fn rules(&self) -> Rules {
        Rules::new().field("foo", "required|min:2|max:3").field("bar", "sometimes|max:1")
    }

    fn updated(&mut self, path: &str) -> Result<()> {
        livewire::validate_only(self, path).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithRulesProperty`.
#[derive(Serialize, Deserialize)]
struct ComponentWithRulesProperty {
    foo: Value,
    bar: String,
    baz: Value,
}

impl Default for ComponentWithRulesProperty {
    fn default() -> Self {
        Self { foo: Value::Null, bar: "baz".to_owned(), baz: Value::Null }
    }
}

#[livewire::component]
impl ComponentWithRulesProperty {
    fn rules(&self) -> Rules {
        Rules::new().field("foo", "required").field("bar", "required").field("baz.*.foo", "numeric")
    }

    fn mount(&mut self) {
        self.baz = json!([{ "foo": "a" }, { "foo": "b" }]);
    }

    fn updated_bar(&mut self) -> Result<()> {
        livewire::validate_only(self, "bar").map(|_| ())
    }

    pub fn save(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ComponentWithoutRulesProperty`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithoutRulesProperty {
    foo: Value,
}

#[livewire::component]
impl ComponentWithoutRulesProperty {
    pub fn save(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ForValidation`. Its view `dump-errors` prints the error bag as JSON; here `render`
/// does. The `$messages` and `$validationAttributes` properties the PHP methods assign before
/// validating are given to the `Rules` instead.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ForValidation {
    foo: String,
    bar: String,
    emails: Vec<String>,
    items: Value,
    password: String,
    password_confirmation: String,
}

impl Default for ForValidation {
    fn default() -> Self {
        Self {
            foo: "foo".to_owned(),
            bar: String::new(),
            emails: vec!["foo@bar.com".to_owned(), "invalid-email".to_owned()],
            items: json!([{ "foo": "bar", "baz": "blab" }, { "foo": "bar", "baz": "" }]),
            password: String::new(),
            password_confirmation: String::new(),
        }
    }
}

impl ForValidation {
    fn foo_and_bar() -> Rules {
        Rules::new().field("foo", "required").field("bar", "required")
    }

    fn deeply_nested() -> Rules {
        Rules::new()
            .field("items", [Rule::required(), Rule::array()])
            .field("items.*", "array")
            .field("items.*.foo", [Rule::required(), Rule::string()])
            .field("items.*.baz", [Rule::required(), Rule::string()])
    }
}

#[livewire::component]
impl ForValidation {
    pub fn run_validation(&mut self) -> Result<()> {
        livewire::validate_with(self, Self::foo_and_bar()).map(|_| ())
    }

    pub fn run_validation_with_multi_word_rule(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("foo", "alpha_dash")).map(|_| ())
    }

    pub fn run_validation_only_with_missing_property(&mut self, field: String) -> Result<()> {
        livewire::validate_only_with(self, &field, Rules::new().field("missing", "required")).map(|_| ())
    }

    /// PHP follows `validateOnly` with a standalone `Validator::make` over the two lengths.
    /// There is no validator apart from a component's, so the method ends with the error that
    /// validator would throw.
    pub fn run_validation_only_with_custom_validation(&mut self, field: String, effects: &mut Effects) -> Result<()> {
        livewire::validate_only_with(self, &field, Self::foo_and_bar())?;

        if self.foo.len() == self.bar.len() {
            return Ok(());
        }
        Err(effects.invalid(Errors::from([("foo_length".to_owned(), vec!["Lengths must be the same".to_owned()])])))
    }

    /// PHP assigns `$validationCustomValues` before validating; here the `Rules` get the value.
    pub fn run_validation_with_custom_values_property(&mut self) -> Result<()> {
        self.foo = "my".to_owned();
        let rules = Rules::new().field("bar", "required_if:foo,my").value("foo", "my", "my custom value");

        livewire::validate_with(self, rules).map(|_| ())
    }

    pub fn run_validation_with_class_based_rule(&mut self) -> Result<()> {
        // PHP: `new ValueEqualsFoobar`, whose message is empty.
        let rule = Rule::custom("ValueEqualsFoobar", "", |value| value == "foobar");

        livewire::validate_with(self, Rules::new().field("foo", [rule])).map(|_| ())
    }

    pub fn run_validation_only(&mut self, field: String) -> Result<()> {
        livewire::validate_only_with(self, &field, Self::foo_and_bar()).map(|_| ())
    }

    pub fn run_validation_only_with_foo_rules(&mut self, field: String) -> Result<()> {
        livewire::validate_only_with(self, &field, Rules::new().field("foo", "required")).map(|_| ())
    }

    pub fn run_validation_only_with_message_property(&mut self, field: String) -> Result<()> {
        let rules = Self::foo_and_bar().message("foo.required", "Foo Message").message("bar.required", "Bar Message");

        livewire::validate_only_with(self, &field, rules).map(|_| ())
    }

    pub fn run_validation_only_with_attributes_property(&mut self, field: String) -> Result<()> {
        let rules = Rules::new()
            .field("bar", "required")
            .field("items.*.baz", "required")
            .attribute("bar", "foobar")
            .attribute("items.*.baz", "Items Baz");

        livewire::validate_only_with(self, &field, rules).map(|_| ())
    }

    pub fn run_deeply_nested_validation_only(&mut self, field: String) -> Result<()> {
        livewire::validate_only_with(self, &field, Self::deeply_nested()).map(|_| ())
    }

    pub fn run_validation_with_custom_message(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("bar", "required").message("required", "Custom Message")).map(|_| ())
    }

    pub fn run_validation_with_message_property(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("bar", "required").message("required", "Custom Message")).map(|_| ())
    }

    pub fn run_validation_with_attributes_property(&mut self) -> Result<()> {
        let rules = Rules::new()
            .field("bar", "required")
            .field("items.*.baz", "required")
            .attribute("bar", "foobar")
            .attribute("items.*.baz", "Items Baz");

        livewire::validate_with(self, rules).map(|_| ())
    }

    pub fn run_validation_with_custom_attribute(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("bar", "required").attribute("bar", "foobar")).map(|_| ())
    }

    pub fn run_nested_validation(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("emails.*", "email")).map(|_| ())
    }

    pub fn run_deeply_nested_validation(&mut self) -> Result<()> {
        livewire::validate_with(self, Self::deeply_nested()).map(|_| ())
    }

    pub fn run_same_validation(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("password", "same:passwordConfirmation")).map(|_| ())
    }

    pub fn run_validation_without_all_public_properties_and_return_validated_data(&mut self) -> Result<Map<String, Value>> {
        livewire::validate_with(self, Rules::new().field("bar", "required"))
    }

    /// PHP: `Validator::make([], ['plop' => 'required'])->validate()`. There is no validator
    /// apart from a component's, so the method ends with the error that validator would throw.
    pub fn fail_foo_on_custom_validator(&mut self, effects: &mut Effects) -> Result<()> {
        Err(effects.invalid(Errors::from([("plop".to_owned(), vec!["The plop field is required.".to_owned()])])))
    }

    fn render(&self, context: &Context<'_>) -> Html {
        Html::raw(format!("<div>{}</div>", json!(context.errors())))
    }
}

/// PHP: `AddErrorInMount`. Its view `show-errors` lists every message.
#[derive(Default, Serialize, Deserialize)]
struct AddErrorInMount {}

#[livewire::component]
impl AddErrorInMount {
    fn mount(&mut self, effects: &mut Effects) {
        self.add_errors(effects);
    }

    pub fn add_errors(&mut self, effects: &mut Effects) {
        effects.add_error("first", "first error");
        effects.add_error("second", "second error");
        effects.add_error("third", "third error");
    }

    pub fn add_filter_errors(&mut self, effects: &mut Effects) {
        effects.clear_errors([]);

        effects.add_error("first", "first error");
        effects.add_error("second", "second error");
    }

    fn render(&self, context: &Context<'_>) -> Html {
        let errors: String = context.errors().values().flatten().map(|error| format!("<li>{}</li>", livewire::escape(error))).collect();

        Html::raw(format!("<div><h1>Errors test</h1>{errors}</div>"))
    }
}

/// PHP: the anonymous component of `test_assert_only_has_errors`.
#[derive(Default, Serialize, Deserialize)]
struct OnlyHasErrors {
    foo: String,
    bar: String,
}

#[livewire::component]
impl OnlyHasErrors {
    fn rules(&self) -> Rules {
        Rules::new().field("foo", "required|min:100").field("bar", "required|min:100")
    }

    fn updated(&mut self, path: &str) -> Result<()> {
        livewire::validate_only(self, path).map(|_| ())
    }

    pub fn run_validation(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

impl OnlyHasErrors {
    /// The component with both properties invalid.
    async fn invalid() -> Result<Testable<Self>> {
        livewire(Self::default()).await?.set("foo", "invalid").await?.set("bar", "also-invalid").await?.call("runValidation", []).await
    }
}

/// PHP: the anonymous components of the `validate_only` tests whose `title` depends on a value
/// inside `settings`. PHP's `settings` is an `ArrayAccess` collection; here it is a map.
#[derive(Serialize, Deserialize)]
struct TitleMatchesSetting {
    title: String,
    settings: Map<String, Value>,
}

#[livewire::component]
impl TitleMatchesSetting {
    fn mount(&mut self) {
        self.settings.insert("required_title".to_owned(), json!("Livewire"));
    }

    pub fn validate_title(&mut self) -> Result<()> {
        livewire::validate_only_with(self, "title", Rules::new().field("title", "same:settings.required_title")).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of
/// `test_validate_only_can_compare_against_a_whole_collection_sibling`.
#[derive(Serialize, Deserialize)]
struct CopyMatchesOriginal {
    copy: Vec<String>,
    original: Vec<String>,
}

#[livewire::component]
impl CopyMatchesOriginal {
    fn mount(&mut self) {
        self.original = vec!["a".to_owned()];
    }

    pub fn validate_copy(&mut self) -> Result<()> {
        livewire::validate_only_with(self, "copy", Rules::new().field("copy", "same:original")).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of
/// `test_can_validate_a_string_property_whose_value_matches_a_synth_key`.
#[derive(Serialize, Deserialize)]
struct TitleNamedLikeASynth {
    title: String,
}

#[livewire::component]
impl TitleNamedLikeASynth {
    pub fn save(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("title", "required|string|min:3")).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `CustomWireableValidationDTO`, a `Wireable`. Here a struct that serialises.
#[derive(Default, Serialize, Deserialize)]
struct ValidationDto {
    amount: i64,
}

/// PHP: the anonymous component of
/// `test_validate_only_still_unwraps_a_wireable_sibling_for_dependent_rules`.
#[derive(Default, Serialize, Deserialize)]
struct TitleRequiredByAmount {
    title: Value,
    settings: ValidationDto,
}

#[livewire::component]
impl TitleRequiredByAmount {
    fn mount(&mut self) {
        self.settings = ValidationDto { amount: 50 };
    }

    pub fn validate_title(&mut self) -> Result<()> {
        livewire::validate_only_with(self, "title", Rules::new().field("title", "required_if:settings.amount,50")).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous components of `test_validate_only_still_unwraps_the_property_being_validated`
/// and `test_validate_still_unwraps_all_arrayable_properties`. PHP's `rows` is a collection that
/// counts its `toArray()` calls; here it is a list.
#[derive(Serialize, Deserialize)]
struct RowsWithIds {
    title: String,
    rows: Value,
}

impl Default for RowsWithIds {
    fn default() -> Self {
        Self { title: "Livewire".to_owned(), rows: Value::Null }
    }
}

#[livewire::component]
impl RowsWithIds {
    fn mount(&mut self) {
        self.rows = json!([{ "id": 1 }]);
    }

    pub fn validate_row(&mut self) -> Result<()> {
        livewire::validate_only_with(self, "rows.0.id", Rules::new().field("rows.*.id", "required|integer")).map(|_| ())
    }

    pub fn validate_all(&mut self) -> Result<()> {
        livewire::validate_with(self, Rules::new().field("title", "required").field("rows.*.id", "required|integer")).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `WithValidationMethod`. PHP's callback is a closure over the component that increments
/// `$this->count`; a callback given to `Rules::after` cannot borrow the component, so it counts
/// its runs in a shared counter that the method adds to `count` afterwards.
#[derive(Serialize, Deserialize)]
struct WithValidationMethod {
    foo: String,
    count: i64,
}

impl Default for WithValidationMethod {
    fn default() -> Self {
        Self { foo: "bar".to_owned(), count: 0 }
    }
}

impl WithValidationMethod {
    /// PHP: `doSomethingWithValidator`, which registers the `after` callback.
    fn do_something_with_validator(rules: Rules, runs: &Arc<AtomicI64>) -> Rules {
        let runs = Arc::clone(runs);

        rules.after(move |_, _| {
            runs.fetch_add(1, Ordering::SeqCst);
        })
    }

    fn foo_required() -> Rules {
        Rules::new().field("foo", "required")
    }
}

#[livewire::component]
impl WithValidationMethod {
    pub fn run_validation_with_closure(&mut self) -> Result<()> {
        let runs = Arc::new(AtomicI64::new(0));
        let counted = Arc::clone(&runs);
        let rules = Self::foo_required().after(move |_, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        let outcome = livewire::validate_with(self, rules);
        self.count += runs.load(Ordering::SeqCst);

        outcome.map(|_| ())
    }

    pub fn run_validate_only_with_closure(&mut self) -> Result<()> {
        let runs = Arc::new(AtomicI64::new(0));
        let counted = Arc::clone(&runs);
        let rules = Self::foo_required().after(move |_, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        let outcome = livewire::validate_only_with(self, "foo", rules);
        self.count += runs.load(Ordering::SeqCst);

        outcome.map(|_| ())
    }

    pub fn run_validation_with_this_method(&mut self) -> Result<()> {
        let runs = Arc::new(AtomicI64::new(0));
        let outcome = livewire::validate_with(self, Self::do_something_with_validator(Self::foo_required(), &runs));
        self.count += runs.load(Ordering::SeqCst);

        outcome.map(|_| ())
    }

    pub fn run_validate_only_with_this_method(&mut self) -> Result<()> {
        let runs = Arc::new(AtomicI64::new(0));
        let outcome = livewire::validate_only_with(self, "foo", Self::do_something_with_validator(Self::foo_required(), &runs));
        self.count += runs.load(Ordering::SeqCst);

        outcome.map(|_| ())
    }

    pub fn clear_with_validator_after_running_validate_method(&mut self) -> Result<()> {
        let runs = Arc::new(AtomicI64::new(0));
        let first = livewire::validate_with(self, Self::do_something_with_validator(Self::foo_required(), &runs));
        // The second validation has rules of its own, without the callback.
        let second = livewire::validate_with(self, Self::foo_required());
        self.count += runs.load(Ordering::SeqCst);

        first.and(second).map(|_| ())
    }

    pub fn clear_with_validator_after_running_validate_only_method(&mut self) -> Result<()> {
        let runs = Arc::new(AtomicI64::new(0));
        let first = livewire::validate_only_with(self, "foo", Self::do_something_with_validator(Self::foo_required(), &runs));
        let second = livewire::validate_only_with(self, "foo", Self::foo_required());
        self.count += runs.load(Ordering::SeqCst);

        first.and(second).map(|_| ())
    }

    fn render(&self, context: &Context<'_>) -> Html {
        Html::raw(format!("<div>{}</div>", json!(context.errors())))
    }
}

/// PHP: `ValidatesOnlyTestComponent`. The parameters of its `mount` are the fields the caller
/// builds it with.
#[derive(Default, Serialize, Deserialize)]
struct ValidatesOnlyTestComponent {
    image: String,
    image_alt: String,
    image_url: String,
}

#[livewire::component]
impl ValidatesOnlyTestComponent {
    fn rules(&self) -> Rules {
        Rules::new()
            .field("image", "required_without:image_url|string")
            .field("image_alt", "required|string")
            .field("image_url", "required_without:image|string")
    }

    pub fn run_validate_only(&mut self, property_name: String) -> Result<()> {
        livewire::validate_only(self, &property_name).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ValidatesComputedProperty`. Its `prepareForValidation` adds `computed`, which is not a
/// property, to the data; here `Rules::prepare` does. `helper` is the parameter of `mount`.
#[derive(Default, Serialize, Deserialize)]
struct ValidatesComputedProperty {
    helper: Value,
}

impl ValidatesComputedProperty {
    /// PHP: `getComputedProperty()`.
    fn computed(&self) -> Value {
        self.helper.clone()
    }
}

#[livewire::component]
impl ValidatesComputedProperty {
    fn rules(&self) -> Rules {
        let computed = self.computed();

        Rules::new().field("computed", "required|gte:0").prepare(move |data| {
            data.insert("computed".to_owned(), computed.clone());
        })
    }

    /// PHP adds the rule `require|min:1`. Its misspelt `require` is never looked at upstream,
    /// because the missing property is noticed first; here rules are parsed when they are
    /// given, so the rule is spelt `required`.
    pub fn run_validation_rule_without_property(&mut self) -> Result<()> {
        livewire::validate_with(self, self.rules().field("fail", "required|min:1")).map(|_| ())
    }

    pub fn run_validation(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of
/// `test_validate_only_supports_wildcard_dependent_rule_parameters_against_a_collection_sibling`.
/// PHP's `options` is a collection; here it is a list.
#[derive(Serialize, Deserialize)]
struct ChosenFromOptions {
    chosen: i64,
    options: Value,
}

impl Default for ChosenFromOptions {
    fn default() -> Self {
        Self { chosen: 2, options: Value::Null }
    }
}

#[livewire::component]
impl ChosenFromOptions {
    fn mount(&mut self) {
        self.options = json!([{ "id": 1 }, { "id": 2 }]);
    }

    pub fn validate_chosen(&mut self) -> Result<()> {
        livewire::validate_only_with(self, "chosen", Rules::new().field("chosen", "in_array:options.*.id")).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of
/// `test_validate_only_with_validator_callbacks_see_unwrapped_siblings`. PHP's `settings` is a
/// collection that counts its `toArray()` calls; here it is a map.
#[derive(Default, Serialize, Deserialize)]
struct TitleRequiredWhenStrict {
    title: String,
    settings: Map<String, Value>,
}

#[livewire::component]
impl TitleRequiredWhenStrict {
    fn mount(&mut self) {
        self.settings.insert("strict".to_owned(), json!(true));
    }

    pub fn validate_title(&mut self) -> Result<()> {
        // PHP: `withValidator(fn ($v) => $v->sometimes('title', 'required', fn ($input) => ..))`.
        let rules = Rules::new()
            .field("title", "string")
            .field_when("title", "required", |input| input["settings"]["strict"] == json!(true));

        livewire::validate_only_with(self, "title", rules).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of
/// `test_validate_only_on_a_field_without_rules_does_not_clear_other_errors`.
#[derive(Serialize, Deserialize)]
struct EmailAndStep {
    email: String,
    step: i64,
}

impl Default for EmailAndStep {
    fn default() -> Self {
        Self { email: String::new(), step: 1 }
    }
}

#[livewire::component]
impl EmailAndStep {
    fn rules(&self) -> Rules {
        Rules::new().field("email", "required")
    }

    pub fn save(&mut self) -> Result<()> {
        livewire::validate(self).map(|_| ())
    }

    fn updated(&mut self, path: &str) -> Result<()> {
        livewire::validate_only(self, path).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous component of
/// `test_validate_only_with_a_wildcard_field_only_validates_the_targeted_keys_in_each_item`.
#[derive(Serialize, Deserialize)]
struct SectionsWithLines {
    sections: Value,
}

impl Default for SectionsWithLines {
    fn default() -> Self {
        Self {
            sections: json!([
                { "lines": [{ "product": "Widget" }, { "product": "" }] },
                { "lines": [{ "product": "" }, { "product": "" }] },
            ]),
        }
    }
}

#[livewire::component]
impl SectionsWithLines {
    pub fn validate_first_lines(&mut self) -> Result<()> {
        let rules = Rules::new().field("sections.*.lines.*.product", "required");

        livewire::validate_only_with(self, "sections.*.lines.0.product", rules).map(|_| ())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_update_triggers_rule_attribute
#[laravel::test(app = create)]
async fn update_triggers_rule_attribute(_app: Application) -> Result<()> {
    livewire(RequiredFooAndBar::default())
        .await?
        .set("bar", "testing...")
        .await?
        .assert_has_no_errors()
        .set("foo", "")
        .await?
        .assert_has_error("foo", "required")
        .call("clear", [])
        .await?
        .assert_has_no_errors()
        .call("save", [])
        .await?
        .assert_has_error("foo", "required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_deprecated_rule_alias_can_be_used
#[laravel::test(app = create)]
async fn deprecated_rule_alias_can_be_used(_app: Application) -> Result<()> {
    livewire(RequiredFooAndBar::default())
        .await?
        .set("bar", "testing...")
        .await?
        .assert_has_no_errors()
        .set("foo", "")
        .await?
        .assert_has_error("foo", "required")
        .call("clear", [])
        .await?
        .assert_has_no_errors()
        .call("save", [])
        .await?
        .assert_has_error("foo", "required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_can_be_used_without_a_rule
#[laravel::test(app = create)]
async fn validate_can_be_used_without_a_rule(_app: Application) -> Result<()> {
    livewire(ValidateWithoutARule::default())
        .await?
        .set("foo", "testing...")
        .await?
        .assert_has_no_errors()
        .set("foo", "")
        .await?
        .assert_has_error("foo", "required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_attribute_with_inline_wildcard_rules_triggers_realtime_validation
#[laravel::test(app = create)]
async fn validate_attribute_with_inline_wildcard_rules_triggers_realtime_validation(_app: Application) -> Result<()> {
    livewire(WildcardItems::default())
        .await?
        .set("items.0", "ab")
        .await?
        .assert_has_error("items.0", "min")
        .set("items.0", "abc")
        .await?
        .assert_has_no_errors();

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_attribute_with_wildcard_rules_in_rules_method_triggers_realtime_validation
#[laravel::test(app = create)]
async fn validate_attribute_with_wildcard_rules_in_rules_method_triggers_realtime_validation(_app: Application) -> Result<()> {
    livewire(WildcardItems::default())
        .await?
        .set("items.0", "ab")
        .await?
        .assert_has_error("items.0", "min")
        .set("items.0", "abc")
        .await?
        .assert_has_no_errors();

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_realtime_validation_can_be_opted_out_of
#[laravel::test(app = create)]
async fn realtime_validation_can_be_opted_out_of(_app: Application) -> Result<()> {
    let component = livewire(RealtimeOptOut::default()).await?.assert_has_no_errors().set("bar", "te").await?;
    assert!(!component.errors().is_empty());

    let component = component.set("bar", "testing...").await?.assert_has_no_errors().set("foo", "te").await?.assert_has_no_errors();
    let component = component.call("save", []).await?;
    assert!(!component.errors().is_empty());

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_rule_attribute_supports_custom_attribute
#[laravel::test(app = create)]
async fn rule_attribute_supports_custom_attribute(_app: Application) -> Result<()> {
    let component = livewire(CustomAttribute::default()).await?.set("foo", "te").await?;

    assert_eq!(component.errors()["foo"][0], "The The Foo field must be at least 3 characters.");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_rule_attribute_supports_custom_attribute_as_alias
#[laravel::test(app = create)]
async fn rule_attribute_supports_custom_attribute_as_alias(_app: Application) -> Result<()> {
    let component = livewire(CustomAttribute::default()).await?.set("foo", "te").await?;

    assert_eq!(component.errors()["foo"][0], "The The Foo field must be at least 3 characters.");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_rule_attribute_supports_custom_messages
#[laravel::test(app = create)]
async fn rule_attribute_supports_custom_messages(_app: Application) -> Result<()> {
    let component = livewire(CustomMessage::default()).await?.set("foo", "te").await?;

    assert_eq!(component.errors()["foo"][0], "Your foo is too short.");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_rule_attribute_supports_custom_messages_when_using_repeated_attributes
#[laravel::test(app = create)]
async fn rule_attribute_supports_custom_messages_when_using_repeated_attributes(_app: Application) -> Result<()> {
    let component = livewire(RepeatedMessages::default()).await?.set("title", "").await?.assert_has_error("title", "required");

    assert_eq!(component.errors()["title"][0], "Please provide a post title");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_rule_attributes_can_contain_rules_for_multiple_properties
#[laravel::test(app = create)]
async fn rule_attributes_can_contain_rules_for_multiple_properties(_app: Application) -> Result<()> {
    livewire(RulesForMultipleProperties::default())
        .await?
        .set("bar", "")
        .await?
        .assert_has_no_errors()
        .set("foo", "")
        .await?
        .assert_has_error("foo", "required")
        .call("clear", [])
        .await?
        .assert_has_no_errors()
        .call("save", [])
        .await?
        .assert_has_error("foo", "required")
        .assert_has_error("bar", "required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_rule_attributes_can_contain_multiple_rules
#[laravel::test(app = create)]
async fn rule_attributes_can_contain_multiple_rules(_app: Application) -> Result<()> {
    livewire(MultipleRules::default())
        .await?
        .set("foo", "")
        .await?
        .assert_has_error("foo", "required")
        .set("foo", "1")
        .await?
        .assert_has_error("foo", "min")
        .set("foo", "12345")
        .await?
        .assert_has_error("foo", "max")
        .set("foo", "ok")
        .await?
        .assert_has_no_errors();

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_rule_attributes_can_contain_multiple_rules_userland
#[laravel::test(app = create)]
async fn rule_attributes_can_contain_multiple_rules_userland(_app: Application) -> Result<()> {
    livewire(MultipleRules::default())
        .await?
        .set("foo", "")
        .await?
        .assert_has_error("foo", "required")
        .set("foo", "1")
        .await?
        .assert_has_error("foo", "min")
        .set("foo", "12345")
        .await?
        .assert_has_error("foo", "max")
        .set("foo", "ok")
        .await?
        .assert_has_no_errors();

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_rule_attributes_can_be_repeated
#[laravel::test(app = create)]
async fn rule_attributes_can_be_repeated(_app: Application) -> Result<()> {
    livewire(RepeatedRules::default())
        .await?
        .set("foo", "")
        .await?
        .assert_has_error("foo", "required")
        .set("foo", "1")
        .await?
        .assert_has_error("foo", "min")
        .set("foo", "12345")
        .await?
        .assert_has_error("foo", "max")
        .set("foo", "ok")
        .await?
        .assert_has_no_errors()
        .set("bar", "12")
        .await?
        .assert_has_error("bar", "max")
        .set("bar", "1")
        .await?
        .assert_has_no_errors();

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_with_rules_property
#[laravel::test(app = create)]
async fn validate_with_rules_property(_app: Application) -> Result<()> {
    livewire(ComponentWithRulesProperty::default())
        .await?
        .set("foo", "")
        .await?
        .call("save", [])
        .await?
        .assert_has_error("foo", "required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_only_with_rules_property
#[laravel::test(app = create)]
async fn validate_only_with_rules_property(_app: Application) -> Result<()> {
    livewire(ComponentWithRulesProperty::default()).await?.set("bar", "").await?.assert_has_error("bar", "required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_without_rules_property_and_no_args_throws_exception
#[laravel::test(app = create)]
async fn validate_without_rules_property_and_no_args_throws_exception(_app: Application) -> Result<()> {
    let Err(error) = livewire(ComponentWithoutRulesProperty::default()).await?.call("save", []).await else {
        panic!("validating without rules should fail");
    };
    assert!(error.is::<livewire::MissingRules>(), "{error}");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_can_validate_collection_properties
#[laravel::test(app = create)]
async fn can_validate_collection_properties(_app: Application) -> Result<()> {
    // Upstream asserts on the wildcard key `baz.*.foo`; the assertions here take concrete paths.
    livewire(ComponentWithRulesProperty::default())
        .await?
        .set("foo", "filled")
        .await?
        .call("save", [])
        .await?
        .assert_has_errors(&["baz.0.foo", "baz.1.foo"])
        .set("baz.0.foo", 123)
        .await?
        .set("baz.1.foo", 456)
        .await?
        .call("save", [])
        .await?
        .assert_has_no_error("baz.0.foo")
        .assert_has_no_error("baz.1.foo");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_component_properties
#[laravel::test(app = create)]
async fn validate_component_properties(_app: Application) -> Result<()> {
    let component = livewire(ForValidation::default()).await?.call("runValidation", []).await?;

    assert!(!component.html().contains("The foo field is required"));
    assert!(component.html().contains("The bar field is required"));

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_component_properties_with_custom_message
#[laravel::test(app = create)]
async fn validate_component_properties_with_custom_message(_app: Application) -> Result<()> {
    let component = livewire(ForValidation::default()).await?.call("runValidationWithCustomMessage", []).await?;

    assert!(component.html().contains("Custom Message"));

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_component_properties_with_custom_message_property
#[laravel::test(app = create)]
async fn validate_component_properties_with_custom_message_property(_app: Application) -> Result<()> {
    let component = livewire(ForValidation::default()).await?.call("runValidationWithMessageProperty", []).await?;

    assert!(component.html().contains("Custom Message"));

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_component_properties_with_custom_attribute_property
#[laravel::test(app = create)]
async fn validate_component_properties_with_custom_attribute_property(_app: Application) -> Result<()> {
    let component = livewire(ForValidation::default()).await?.call("runValidationWithAttributesProperty", []).await?;

    assert!(component.html().contains("The foobar field is required."));
    assert!(component.html().contains("The Items Baz field is required."));

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_component_properties_with_custom_attribute
#[laravel::test(app = create)]
async fn validate_component_properties_with_custom_attribute(_app: Application) -> Result<()> {
    let component = livewire(ForValidation::default()).await?.call("runValidationWithCustomAttribute", []).await?;

    assert!(component.html().contains("The foobar field is required."));

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_nested_component_properties
#[laravel::test(app = create)]
async fn validate_nested_component_properties(_app: Application) -> Result<()> {
    let component = livewire(ForValidation::default()).await?.call("runNestedValidation", []).await?;

    let html = component.effects()["html"].as_str().expect("the request rendered");
    assert!(html.contains("The emails.1 field must be a valid email address."));

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_deeply_nested_component_properties
#[laravel::test(app = create)]
async fn validate_deeply_nested_component_properties(_app: Application) -> Result<()> {
    let component = livewire(ForValidation::default()).await?.call("runDeeplyNestedValidation", []).await?;

    assert!(component.html().contains("items.1.baz field is required"));
    assert!(!component.html().contains("items.0.baz field is required"));

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validation_errors_persist_across_requests
#[laravel::test(app = create)]
async fn validation_errors_persist_across_requests(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .call("runValidation", [])
        .await?
        .assert_see("The bar field is required")
        .set("foo", "bar")
        .await?
        .assert_see("The bar field is required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_old_validation_errors_are_overwritten_if_new_request_has_errors
#[laravel::test(app = create)]
async fn old_validation_errors_are_overwritten_if_new_request_has_errors(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .call("runValidation", [])
        .await?
        .set("foo", "")
        .await?
        .call("runValidation", [])
        .await?
        .call("$refresh", [])
        .await?
        .assert_see("The foo field is required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_old_validation_is_cleared_if_new_validation_passes
#[laravel::test(app = create)]
async fn old_validation_is_cleared_if_new_validation_passes(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("foo", "")
        .await?
        .set("bar", "")
        .await?
        .call("runValidation", [])
        .await?
        .assert_see("The foo field is required")
        .assert_see("The bar field is required")
        .set("foo", "foo")
        .await?
        .set("bar", "bar")
        .await?
        .call("runValidation", [])
        .await?
        .assert_dont_see("The foo field is required")
        .assert_dont_see("The bar field is required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_can_validate_only_a_specific_field_and_preserve_other_validation_messages
#[laravel::test(app = create)]
async fn can_validate_only_a_specific_field_and_preserve_other_validation_messages(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("foo", "foo")
        .await?
        .set("bar", "")
        .await?
        .call("runValidation", [])
        .await?
        .assert_dont_see("The foo field is required")
        .assert_see("The bar field is required")
        .set("foo", "")
        .await?
        .call("runValidationOnly", [json!("foo")])
        .await?
        .assert_see("The foo field is required")
        .assert_see("The bar field is required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validating_only_a_specific_field_wont_throw_an_error_if_the_field_doesnt_exist
#[laravel::test(app = create)]
async fn validating_only_a_specific_field_wont_throw_an_error_if_the_field_doesnt_exist(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("bar", "")
        .await?
        .call("runValidationOnlyWithFooRules", [json!("bar")])
        .await?
        .assert_dont_see("The foo field is required")
        .assert_dont_see("The bar field is required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_can_validate_only_a_specific_field_with_custom_message_property
#[laravel::test(app = create)]
async fn can_validate_only_a_specific_field_with_custom_message_property(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("foo", "foo")
        .await?
        .set("bar", "")
        .await?
        .call("runValidationOnlyWithMessageProperty", [json!("foo")])
        .await?
        .assert_dont_see("Foo Message")
        .assert_dont_see("Bar Message")
        .set("foo", "")
        .await?
        .call("runValidationOnlyWithMessageProperty", [json!("bar")])
        .await?
        .assert_dont_see("Foo Message")
        .assert_see("Bar Message");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_can_validate_only_a_specific_field_with_custom_attributes_property
#[laravel::test(app = create)]
async fn can_validate_only_a_specific_field_with_custom_attributes_property(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .call("runValidationOnlyWithAttributesProperty", [json!("bar")])
        .await?
        .assert_see("The foobar field is required.")
        .call("runValidationOnlyWithAttributesProperty", [json!("items.*.baz")])
        .await?
        .assert_see("The Items Baz field is required.")
        .call("runValidationOnlyWithAttributesProperty", [json!("items.1.baz")])
        .await?
        .assert_see("The Items Baz field is required.");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_can_validate_only_a_specific_field_with_deeply_nested_array
#[laravel::test(app = create)]
async fn can_validate_only_a_specific_field_with_deeply_nested_array(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .call("runDeeplyNestedValidationOnly", [json!("items.0.baz")])
        .await?
        .assert_dont_see("items.0.baz field is required")
        .call("runDeeplyNestedValidationOnly", [json!("items.1.baz")])
        .await?
        .assert_see("items.1.baz field is required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_old_deeply_nested_wildcard_validation_only_is_cleared_if_new_validation_passes
#[laravel::test(app = create)]
async fn old_deeply_nested_wildcard_validation_only_is_cleared_if_new_validation_passes(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .call("runDeeplyNestedValidationOnly", [json!("items.*.baz")])
        .await?
        .assert_see("items.1.baz field is required")
        .set("items.1.baz", "blab")
        .await?
        .call("runDeeplyNestedValidationOnly", [json!("items.*.baz")])
        .await?
        .assert_dont_see("items.1.baz field is required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_old_deeply_nested_wildcard_validation_only_is_cleared_if_new_validation_fails
#[laravel::test(app = create)]
async fn old_deeply_nested_wildcard_validation_only_is_cleared_if_new_validation_fails(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .call("runDeeplyNestedValidationOnly", [json!("items.*.baz")])
        .await?
        .assert_see("items.1.baz field is required")
        .set("items.1.baz", "blab")
        .await?
        .set("items.0.baz", "")
        .await?
        .call("runDeeplyNestedValidationOnly", [json!("items.*.baz")])
        .await?
        .assert_dont_see("items.1.baz field is required")
        .assert_see("items.0.baz field is required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_old_deeply_nested_specific_validation_only_is_cleared_if_new_validation_passes
#[laravel::test(app = create)]
async fn old_deeply_nested_specific_validation_only_is_cleared_if_new_validation_passes(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .call("runDeeplyNestedValidationOnly", [json!("items.1.baz")])
        .await?
        .assert_see("items.1.baz field is required")
        .set("items.1.baz", "blab")
        .await?
        .call("runDeeplyNestedValidationOnly", [json!("items.1.baz")])
        .await?
        .assert_dont_see("items.1.baz field is required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_old_deeply_nested_specific_validation_only_is_cleared_if_new_validation_fails
#[laravel::test(app = create)]
async fn old_deeply_nested_specific_validation_only_is_cleared_if_new_validation_fails(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .call("runDeeplyNestedValidationOnly", [json!("items.1.baz")])
        .await?
        .assert_see("items.1.baz field is required")
        .set("items.1.baz", "blab")
        .await?
        .set("items.0.baz", "")
        .await?
        .call("runDeeplyNestedValidationOnly", [json!("items.*.baz")])
        .await?
        .assert_dont_see("items.1.baz field is required")
        .assert_see("items.0.baz field is required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_class_based_validation_rules_failing_are_assertable
#[laravel::test(app = create)]
async fn class_based_validation_rules_failing_are_assertable(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("foo", "barbaz")
        .await?
        .call("runValidationWithClassBasedRule", [])
        .await?
        .assert_has_error("foo", "ValueEqualsFoobar");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_can_assert_has_no_errors_when_no_validation_has_failed_and_specific_keys_are_supplied
#[laravel::test(app = create)]
async fn can_assert_has_no_errors_when_no_validation_has_failed_and_specific_keys_are_supplied(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("foo", "foo")
        .await?
        .set("bar", "bar")
        .await?
        .call("runValidation", [])
        .await?
        .assert_has_no_error_rule("foo", "required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_class_based_validation_rules_are_assertable
#[laravel::test(app = create)]
async fn class_based_validation_rules_are_assertable(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("foo", "foobar")
        .await?
        .call("runValidationWithClassBasedRule", [])
        .await?
        .assert_has_no_error_rule("foo", "ValueEqualsFoobar");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validation_fails_when_same_rule_is_used_without_matching
#[laravel::test(app = create)]
async fn validation_fails_when_same_rule_is_used_without_matching(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("password", "supersecret")
        .await?
        .call("runSameValidation", [])
        .await?
        .assert_see("The password field must match password confirmation.");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validation_passes_when_same_rule_is_used_and_matches
#[laravel::test(app = create)]
async fn validation_passes_when_same_rule_is_used_and_matches(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("password", "supersecret")
        .await?
        .set("passwordConfirmation", "supersecret")
        .await?
        .call("runSameValidation", [])
        .await?
        .assert_dont_see("The password field must match password confirmation.");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_only_data_in_validation_rules_is_returned
#[laravel::test(app = create)]
async fn only_data_in_validation_rules_is_returned(_app: Application) -> Result<()> {
    let mut component = ForValidation { bar: "is required".to_owned(), ..Default::default() };

    let validated = component.run_validation_without_all_public_properties_and_return_validated_data()?;

    assert_eq!(Value::Object(validated), json!({ "bar": "is required" }));

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_can_assert_validation_errors_on_errors_thrown_from_custom_validator
#[laravel::test(app = create)]
async fn can_assert_validation_errors_on_errors_thrown_from_custom_validator(_app: Application) -> Result<()> {
    livewire(ForValidation::default()).await?.call("failFooOnCustomValidator", []).await?.assert_has_errors(&["plop"]);

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_adding_validation_error_inside_mount_method
#[laravel::test(app = create)]
async fn adding_validation_error_inside_mount_method(_app: Application) -> Result<()> {
    livewire(AddErrorInMount::default())
        .await?
        .call("addErrors", [])
        .await?
        .assert_see("first error")
        .assert_see("second error")
        .assert_see("third error")
        .assert_has_errors(&["first", "second", "third"])
        .call("addFilterErrors", [])
        .await?
        .assert_see("first error")
        .assert_see("second error")
        .assert_has_errors(&["first", "second"]);

    livewire(AddErrorInMount::default())
        .await?
        .assert_see("first error")
        .assert_see("second error")
        .assert_see("third error")
        .assert_has_errors(&["first", "second", "third"])
        .call("addFilterErrors", [])
        .await?
        .assert_see("first error")
        .assert_see("second error")
        .assert_has_errors(&["first", "second"]);

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_assert_only_has_errors
#[laravel::test(app = create)]
async fn assert_only_has_errors(_app: Application) -> Result<()> {
    // Upstream also checks the failure's wording, "Component has unexpected errors: bar".
    let component = OnlyHasErrors::invalid().await?;
    assert!(fails(|| component.assert_only_has_errors(&["foo"])));

    OnlyHasErrors::invalid().await?.assert_only_has_errors(&["foo", "bar"]);

    // PHP: `assertOnlyHasErrors(['foo' => 'min'])`. The assertion here takes paths only.
    let component = OnlyHasErrors::invalid().await?;
    assert!(fails(|| component.assert_has_error("foo", "min").assert_only_has_errors(&["foo"])));

    OnlyHasErrors::invalid().await?.assert_has_error("foo", "min").assert_has_error("bar", "min").assert_only_has_errors(&["foo", "bar"]);

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_only_dependent_rule_against_a_sibling_still_fails_when_it_should
#[laravel::test(app = create)]
async fn validate_only_dependent_rule_against_a_sibling_still_fails_when_it_should(_app: Application) -> Result<()> {
    livewire(TitleMatchesSetting { title: "Different".to_owned(), settings: Map::new() })
        .await?
        .call("validateTitle", [])
        .await?
        .assert_has_error("title", "same");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_only_can_compare_against_a_whole_collection_sibling
#[laravel::test(app = create)]
async fn validate_only_can_compare_against_a_whole_collection_sibling(_app: Application) -> Result<()> {
    livewire(CopyMatchesOriginal { copy: vec!["a".to_owned()], original: Vec::new() })
        .await?
        .call("validateCopy", [])
        .await?
        .assert_has_no_errors();

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_can_validate_a_string_property_whose_value_matches_a_synth_key
#[laravel::test(app = create)]
async fn can_validate_a_string_property_whose_value_matches_a_synth_key(_app: Application) -> Result<()> {
    livewire(TitleNamedLikeASynth { title: "wrbl".to_owned() }).await?.call("save", []).await?.assert_has_no_errors();

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_only_still_unwraps_a_wireable_sibling_for_dependent_rules
#[laravel::test(app = create)]
async fn validate_only_still_unwraps_a_wireable_sibling_for_dependent_rules(_app: Application) -> Result<()> {
    livewire(TitleRequiredByAmount::default()).await?.call("validateTitle", []).await?.assert_has_error("title", "required_if");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_only_still_unwraps_the_property_being_validated
#[laravel::test(app = create)]
async fn validate_only_still_unwraps_the_property_being_validated(_app: Application) -> Result<()> {
    livewire(RowsWithIds::default()).await?.call("validateRow", []).await?.assert_has_no_errors();

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_still_unwraps_all_arrayable_properties
#[laravel::test(app = create)]
async fn validate_still_unwraps_all_arrayable_properties(_app: Application) -> Result<()> {
    livewire(RowsWithIds::default()).await?.call("validateAll", []).await?.assert_has_no_errors();

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_only_on_a_nested_field_does_not_clear_errors_on_its_siblings
#[laravel::test(app = create)]
async fn validate_only_on_a_nested_field_does_not_clear_errors_on_its_siblings(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("items", json!([{ "foo": "bar", "baz": "" }, { "foo": "bar", "baz": "" }]))
        .await?
        .call("runDeeplyNestedValidation", [])
        .await?
        .assert_has_errors(&["items.0.baz", "items.1.baz"])
        .call("runDeeplyNestedValidationOnly", [json!("items.1.baz")])
        .await?
        .assert_has_errors(&["items.0.baz", "items.1.baz"])
        .set("items.1.baz", "fixed")
        .await?
        .call("runDeeplyNestedValidationOnly", [json!("items.1.baz")])
        .await?
        .assert_has_errors(&["items.0.baz"])
        .assert_has_no_error("items.1.baz");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_component_properties_with_custom_value_property
#[laravel::test(app = create)]
async fn validate_component_properties_with_custom_value_property(_app: Application) -> Result<()> {
    let component = livewire(ForValidation::default()).await?.call("runValidationWithCustomValuesProperty", []).await?;

    assert!(component.html().contains("The bar field is required when foo is my custom value."), "{}", component.html());

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validating_only_a_specific_field_wont_throw_an_error_if_the_array_key_doesnt_exist
#[laravel::test(app = create)]
async fn validating_only_a_specific_field_wont_throw_an_error_if_the_array_key_doesnt_exist(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("items", json!([]))
        .await?
        .call("runDeeplyNestedValidationOnly", [json!("items.0.baz")])
        .await?
        .assert_see("items.0.baz field is required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_multi_word_validation_rules_failing_are_assertable
#[laravel::test(app = create)]
async fn multi_word_validation_rules_failing_are_assertable(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("foo", "bar123&*(O)")
        .await?
        .call("runValidationWithMultiWordRule", [])
        .await?
        .assert_has_error("foo", "alpha_dash");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_multi_word_validation_rules_passing_are_assertable
#[laravel::test(app = create)]
async fn multi_word_validation_rules_passing_are_assertable(_app: Application) -> Result<()> {
    livewire(ForValidation::default())
        .await?
        .set("foo", "foo-bar-baz")
        .await?
        .call("runValidationWithMultiWordRule", [])
        .await?
        .assert_has_no_error_rule("foo", "alpha_dash");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_custom_validation_messages_are_cleared_between_validate_only_validations
#[laravel::test(app = create)]
async fn custom_validation_messages_are_cleared_between_validate_only_validations(_app: Application) -> Result<()> {
    // cleared when custom validation passes
    let component = livewire(ForValidation::default())
        .await?
        .set("foo", "foo")
        .await?
        .set("bar", "b")
        .await?
        .call("runValidationOnlyWithCustomValidation", [json!("bar")])
        .await?
        .assert_dont_see("The bar field is required")
        .assert_see("Lengths must be the same")
        .set("bar", "baz")
        .await?
        .call("runValidationOnlyWithCustomValidation", [json!("bar")])
        .await?
        .assert_dont_see("The bar field is required")
        .assert_dont_see("Lengths must be the same");

    // cleared when custom validation isn't run
    component
        .set("foo", "foo")
        .await?
        .set("bar", "b")
        .await?
        .call("runValidationOnlyWithCustomValidation", [json!("bar")])
        .await?
        .assert_dont_see("The bar field is required")
        .assert_see("Lengths must be the same")
        .set("bar", "")
        .await?
        .call("runValidationOnlyWithCustomValidation", [json!("bar")])
        .await?
        .assert_see("The bar field is required")
        .assert_dont_see("Lengths must be the same");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_can_use_withvalidator_method
#[laravel::test(app = create)]
async fn can_use_withvalidator_method(_app: Application) -> Result<()> {
    for method in [
        "runValidationWithClosure",
        "runValidationWithThisMethod",
        "runValidateOnlyWithClosure",
        "runValidateOnlyWithThisMethod",
        "clearWithValidatorAfterRunningValidateMethod",
        "clearWithValidatorAfterRunningValidateOnlyMethod",
    ] {
        livewire(WithValidationMethod::default()).await?.assert_set("count", 0).call(method, []).await?.assert_set("count", 1);
    }

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_a_set_of_items_will_validate_individually
#[laravel::test(app = create)]
async fn a_set_of_items_will_validate_individually(_app: Application) -> Result<()> {
    let component = ValidatesOnlyTestComponent {
        image: "image".to_owned(),
        image_alt: "This is an image".to_owned(),
        image_url: String::new(),
    };

    livewire(component)
        .await?
        .call("runValidateOnly", [json!("image_alt")])
        .await?
        .assert_has_no_error("image_alt")
        .assert_has_no_error("image_url")
        .assert_has_no_error("image")
        .call("runValidateOnly", [json!("image_url")])
        .await?
        .assert_has_no_error("image")
        .assert_has_no_error("image_url")
        .assert_has_no_error("image_alt")
        .call("runValidateOnly", [json!("image")])
        .await?
        .assert_has_no_error("image")
        .assert_has_no_error("image_url")
        .assert_has_no_error("image_alt");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_a_computed_property_is_able_to_validate
#[laravel::test(app = create)]
async fn a_computed_property_is_able_to_validate(_app: Application) -> Result<()> {
    livewire(ValidatesComputedProperty { helper: json!(10) })
        .await?
        .call("runValidation", [])
        .await?
        .assert_has_no_error("computed")
        .set("helper", -1)
        .await?
        .call("runValidation", [])
        .await?
        .assert_has_errors(&["computed"]);

    let Err(error) = livewire(ForValidation::default()).await?.call("runValidationOnlyWithMissingProperty", [json!("missing")]).await
    else {
        panic!("a rule about something that is not a property should fail the request");
    };
    assert!(error.to_string().contains("No property found for validation: [missing]"), "{error}");

    let Err(error) = livewire(ValidatesComputedProperty::default()).await?.call("runValidationRuleWithoutProperty", []).await else {
        panic!("a rule about something that is not a property should fail the request");
    };
    assert!(error.to_string().contains("No property found for validation: [fail]"), "{error}");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_only_supports_wildcard_dependent_rule_parameters_against_a_collection_sibling
#[laravel::test(app = create)]
async fn validate_only_supports_wildcard_dependent_rule_parameters_against_a_collection_sibling(_app: Application) -> Result<()> {
    livewire(ChosenFromOptions::default())
        .await?
        .call("validateChosen", [])
        .await?
        .assert_has_no_errors()
        .set("chosen", 99)
        .await?
        .call("validateChosen", [])
        .await?
        .assert_has_error("chosen", "in_array");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_only_with_validator_callbacks_see_unwrapped_siblings
#[laravel::test(app = create)]
async fn validate_only_with_validator_callbacks_see_unwrapped_siblings(_app: Application) -> Result<()> {
    livewire(TitleRequiredWhenStrict::default()).await?.call("validateTitle", []).await?.assert_has_error("title", "required");

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_only_on_a_field_without_rules_does_not_clear_other_errors
#[laravel::test(app = create)]
async fn validate_only_on_a_field_without_rules_does_not_clear_other_errors(_app: Application) -> Result<()> {
    livewire(EmailAndStep::default())
        .await?
        .call("save", [])
        .await?
        .assert_has_errors(&["email"])
        .set("step", 2)
        .await?
        .assert_has_errors(&["email"]);

    Ok(())
}

// upstream: src/Features/SupportValidation/UnitTest.php :: test_validate_only_with_a_wildcard_field_only_validates_the_targeted_keys_in_each_item
#[laravel::test(app = create)]
async fn validate_only_with_a_wildcard_field_only_validates_the_targeted_keys_in_each_item(_app: Application) -> Result<()> {
    livewire(SectionsWithLines::default())
        .await?
        .call("validateFirstLines", [])
        .await?
        .assert_has_errors(&["sections.1.lines.0.product"])
        .assert_has_no_error("sections.0.lines.0.product")
        .assert_has_no_error("sections.0.lines.1.product")
        .assert_has_no_error("sections.1.lines.1.product");

    Ok(())
}
