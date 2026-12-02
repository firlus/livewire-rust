//! Validating a component's properties. PHP: `$this->validate()`, `validateOnly()`, `rules()`.
//!
//! Rules are named and worded as in Laravel, because the names are what tests assert on and
//! the messages are what users read:
//!
//! ```ignore
//! fn rules(&self) -> Rules {
//!     Rules::new().field("title", "required|min:3").field("items.*.name", "required")
//! }
//!
//! pub fn save(&mut self) -> Result<()> {
//!     let data = livewire::validate(self)?;
//!     // ...
//! }
//! ```
//!
//! A failed validation records the messages in the component's error bag and ends the method;
//! the request still succeeds and the component renders with its errors.

use std::collections::BTreeMap;
use std::sync::Arc;

use laravel::{Result, abort_with};
use serde_json::{Map, Value};

use crate::component::{AnyComponent, Component, Errors};
use crate::effects::effects;

type Check = Arc<dyn Fn(&Value) -> bool + Send + Sync>;

/// One rule of a field.
#[derive(Clone)]
pub struct Rule {
    name: String,
    kind: Kind,
}

#[derive(Clone)]
enum Kind {
    Required,
    RequiredIf(String, Value),
    Nullable,
    String,
    Array,
    Integer,
    Numeric,
    Boolean,
    Email,
    Min(f64),
    Max(f64),
    Same(String),
    In(Vec<String>),
    Custom(Check, String),
}

impl Rule {
    fn new(name: &str, kind: Kind) -> Self {
        Self { name: name.to_owned(), kind }
    }

    pub fn required() -> Self {
        Self::new("required", Kind::Required)
    }

    /// Required when another field has a value.
    pub fn required_if(field: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::new("required_if", Kind::RequiredIf(field.into(), value.into()))
    }

    pub fn nullable() -> Self {
        Self::new("nullable", Kind::Nullable)
    }

    pub fn string() -> Self {
        Self::new("string", Kind::String)
    }

    pub fn array() -> Self {
        Self::new("array", Kind::Array)
    }

    pub fn integer() -> Self {
        Self::new("integer", Kind::Integer)
    }

    pub fn numeric() -> Self {
        Self::new("numeric", Kind::Numeric)
    }

    pub fn boolean() -> Self {
        Self::new("boolean", Kind::Boolean)
    }

    pub fn email() -> Self {
        Self::new("email", Kind::Email)
    }

    /// At least this size: characters of text, entries of a list, or the value of a number when
    /// the field also has `numeric` or `integer`.
    pub fn min(size: impl Into<f64>) -> Self {
        Self::new("min", Kind::Min(size.into()))
    }

    pub fn max(size: impl Into<f64>) -> Self {
        Self::new("max", Kind::Max(size.into()))
    }

    /// The same value as another field.
    pub fn same(field: impl Into<String>) -> Self {
        Self::new("same", Kind::Same(field.into()))
    }

    /// One of the given values.
    pub fn one_of<V: Into<String>>(values: impl IntoIterator<Item = V>) -> Self {
        Self::new("in", Kind::In(values.into_iter().map(Into::into).collect()))
    }

    /// A rule of your own: `name` is what tests assert on, `message` is shown when `passes`
    /// returns false (`:attribute` is replaced by the field's name).
    pub fn custom(
        name: impl Into<String>,
        message: impl Into<String>,
        passes: impl Fn(&Value) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self { name: name.into(), kind: Kind::Custom(Arc::new(passes), message.into()) }
    }

    /// The rule's Laravel name, such as `required` or `min`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Parses one rule in Laravel's string syntax, such as `min:3` or `required_if:kind,other`.
    fn parse(rule: &str) -> Result<Self> {
        let (name, parameters) = rule.split_once(':').unwrap_or((rule, ""));
        let parameters: Vec<&str> = if parameters.is_empty() { Vec::new() } else { parameters.split(',').collect() };
        let number = || {
            parameters
                .first()
                .and_then(|size| size.parse::<f64>().ok())
                .ok_or_else(|| abort_with(500, format!("The validation rule `{rule}` needs a number.")))
        };
        let first = || {
            parameters
                .first()
                .map(|parameter| (*parameter).to_owned())
                .ok_or_else(|| abort_with(500, format!("The validation rule `{rule}` needs a parameter.")))
        };

        Ok(match name {
            "required" => Self::required(),
            "required_if" => {
                let value = parameters.get(1).map_or(Value::Null, |value| Value::String((*value).to_owned()));
                Self::required_if(first()?, value)
            }
            "nullable" | "sometimes" | "bail" => Self::nullable(),
            "string" => Self::string(),
            "array" => Self::array(),
            "integer" | "int" => Self::integer(),
            "numeric" => Self::numeric(),
            "boolean" | "bool" => Self::boolean(),
            "email" => Self::email(),
            "min" => Self::min(number()?),
            "max" => Self::max(number()?),
            "same" => Self::same(first()?),
            "in" => Self::one_of(parameters),
            _ => return Err(abort_with(500, format!("The validation rule `{name}` is not supported yet."))),
        })
    }
}

/// What a field's rules can be given as: Laravel's string syntax or a list of [`Rule`]s.
pub trait IntoRules {
    fn into_rules(self) -> Result<Vec<Rule>>;
}

impl IntoRules for &str {
    fn into_rules(self) -> Result<Vec<Rule>> {
        self.split('|').filter(|rule| !rule.is_empty()).map(Rule::parse).collect()
    }
}

impl IntoRules for Vec<Rule> {
    fn into_rules(self) -> Result<Vec<Rule>> {
        Ok(self)
    }
}

impl<const N: usize> IntoRules for [Rule; N] {
    fn into_rules(self) -> Result<Vec<Rule>> {
        Ok(self.into())
    }
}

impl IntoRules for Rule {
    fn into_rules(self) -> Result<Vec<Rule>> {
        Ok(vec![self])
    }
}

/// The rules for a component's properties, with optional wording.
#[derive(Clone, Default)]
pub struct Rules {
    fields: Vec<(String, Vec<Rule>)>,
    messages: BTreeMap<String, String>,
    attributes: BTreeMap<String, String>,
    invalid: Option<String>,
}

impl Rules {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds rules for a property path. `*` stands for every entry of a list or map, as in
    /// `items.*.name`.
    #[must_use]
    pub fn field(mut self, path: impl Into<String>, rules: impl IntoRules) -> Self {
        match rules.into_rules() {
            Ok(rules) => self.fields.push((path.into(), rules)),
            Err(error) => self.invalid = Some(error.to_string()),
        }
        self
    }

    /// The message for a field's rule, keyed `field.rule` as in Laravel, or for a rule on any
    /// field when keyed by the rule alone. `:attribute` is replaced by the field's name.
    #[must_use]
    pub fn message(mut self, key: impl Into<String>, message: impl Into<String>) -> Self {
        self.messages.insert(key.into(), message.into());
        self
    }

    /// The name messages call a field by.
    #[must_use]
    pub fn attribute(mut self, path: impl Into<String>, name: impl Into<String>) -> Self {
        self.attributes.insert(path.into(), name.into());
        self
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }
}

/// The outcome of checking a component's state against rules.
struct Outcome {
    /// The validated values, nested as in the component.
    data: Map<String, Value>,
    messages: Errors,
    failed: BTreeMap<String, Vec<String>>,
    /// Every concrete path that was checked, failed or not.
    checked: Vec<String>,
}

/// Validates the component against its own `rules`.
///
/// # Errors
///
/// Fails when the component has no rules, or with the error that ends the method as a
/// validation failure when a rule is broken.
pub fn validate<C: Component>(component: &C) -> Result<Map<String, Value>> {
    let rules = component.rules();
    if rules.is_empty() {
        return Err(abort_with(500, format!("Livewire component `{}` has no validation rules to validate with.", C::NAME)));
    }

    validate_with(component, rules)
}

/// Validates the component against the given rules. Errors from an earlier validation are
/// replaced.
///
/// # Errors
///
/// As [`validate`].
pub fn validate_with<C: Component>(component: &C, rules: Rules) -> Result<Map<String, Value>> {
    let outcome = check(&AnyComponent::state(component)?, &rules, None)?;
    let effects = effects();
    effects.clear_errors([]);

    finish(outcome)
}

/// Validates one property against the component's rules, leaving other properties' errors as
/// they are. Use it in an `updated` hook for validation as the user types.
///
/// # Errors
///
/// As [`validate`]. A property without rules passes.
pub fn validate_only<C: Component>(component: &C, path: &str) -> Result<Map<String, Value>> {
    validate_only_with(component, path, component.rules())
}

/// As [`validate_only`], with the given rules.
///
/// # Errors
///
/// As [`validate`].
pub fn validate_only_with<C: Component>(component: &C, path: &str, rules: Rules) -> Result<Map<String, Value>> {
    let outcome = check(&AnyComponent::state(component)?, &rules, Some(path))?;
    let effects = effects();
    effects.clear_errors(outcome.checked.iter().map(String::as_str));

    finish(outcome)
}

fn finish(outcome: Outcome) -> Result<Map<String, Value>> {
    let effects = effects();
    effects.set_failed_rules(outcome.failed);
    if outcome.messages.is_empty() { Ok(outcome.data) } else { Err(effects.invalid(outcome.messages)) }
}

fn check(state: &Map<String, Value>, rules: &Rules, only: Option<&str>) -> Result<Outcome> {
    if let Some(problem) = &rules.invalid {
        return Err(abort_with(500, problem.clone()));
    }

    let state = Value::Object(state.clone());
    let mut outcome = Outcome { data: Map::new(), messages: Errors::new(), failed: BTreeMap::new(), checked: Vec::new() };

    for (pattern, field_rules) in &rules.fields {
        if only.is_some_and(|only| !pattern_matches(pattern, only)) {
            continue;
        }
        let numeric = field_rules.iter().any(|rule| matches!(rule.kind, Kind::Integer | Kind::Numeric));
        let nullable = field_rules.iter().any(|rule| matches!(rule.kind, Kind::Nullable));

        for path in expand(&state, pattern) {
            // Validating one path of a wildcard pattern leaves its siblings alone.
            if only.is_some_and(|only| only != path && !only.contains('*') && pattern.contains('*')) {
                continue;
            }
            let value = value_at(&state, &path);
            outcome.checked.push(path.clone());

            for rule in field_rules {
                let Some(default) = failure(rule, value, &state, &path, numeric, nullable) else { continue };
                let attribute = rules.attributes.get(pattern).or_else(|| rules.attributes.get(&path)).cloned();
                let attribute = attribute.unwrap_or_else(|| attribute_name(&path));
                let message = rules
                    .messages
                    .get(&format!("{pattern}.{}", rule.name))
                    .or_else(|| rules.messages.get(&format!("{path}.{}", rule.name)))
                    .or_else(|| rules.messages.get(&rule.name))
                    .cloned()
                    .unwrap_or(default);

                outcome.messages.entry(path.clone()).or_default().push(message.replace(":attribute", &attribute));
                outcome.failed.entry(path.clone()).or_default().push(rule.name.clone());
                if matches!(rule.kind, Kind::Required | Kind::RequiredIf(..)) {
                    break;
                }
            }
            if let Some(value) = value {
                insert(&mut outcome.data, &path, value.clone());
            }
        }
    }

    Ok(outcome)
}

/// The message for a broken rule, or `None` when the value passes.
fn failure(
    rule: &Rule,
    value: Option<&Value>,
    state: &Value,
    path: &str,
    numeric: bool,
    nullable: bool,
) -> Option<String> {
    let empty = is_empty(value);
    // As in Laravel, rules other than the `required` family don't run on a missing field or
    // blank text, nor on null when the field is `nullable`. A null that is not allowed does
    // run them, and fails the ones about type and size.
    let skipped = match value {
        None => true,
        Some(Value::String(text)) => text.trim().is_empty(),
        Some(Value::Null) => nullable,
        Some(_) => false,
    };
    let null = Value::Null;
    let present = value.unwrap_or(&null);
    match &rule.kind {
        Kind::Required => empty.then(|| "The :attribute field is required.".to_owned()),
        Kind::RequiredIf(other, expected) => {
            let actual = value_at(state, &sibling(path, other));
            let applies = actual.is_some_and(|actual| loosely_equal(actual, expected));
            (applies && empty).then(|| {
                format!("The :attribute field is required when {} is {}.", attribute_name(other), display(expected))
            })
        }
        _ if skipped => None,
        Kind::Nullable => None,
        Kind::String => (!present.is_string()).then(|| "The :attribute field must be a string.".to_owned()),
        Kind::Array => (!present.is_array() && !present.is_object()).then(|| "The :attribute field must be an array.".to_owned()),
        Kind::Integer => {
            let whole = match present {
                Value::Number(number) => number.is_i64() || number.is_u64(),
                Value::String(text) => text.trim().parse::<i64>().is_ok(),
                _ => false,
            };
            (!whole).then(|| "The :attribute field must be an integer.".to_owned())
        }
        Kind::Numeric => number_of(present).is_none().then(|| "The :attribute field must be a number.".to_owned()),
        Kind::Boolean => {
            let boolean = matches!(present, Value::Bool(_))
                || matches!(present, Value::Number(number) if number.as_i64().is_some_and(|number| number == 0 || number == 1))
                || matches!(present, Value::String(text) if text == "0" || text == "1");
            (!boolean).then(|| "The :attribute field must be true or false.".to_owned())
        }
        Kind::Email => {
            let valid = present.as_str().is_some_and(|text| {
                let (local, domain) = text.split_once('@').unwrap_or(("", ""));
                !local.is_empty() && !domain.is_empty() && !domain.starts_with('.') && !text.contains(char::is_whitespace)
            });
            (!valid).then(|| "The :attribute field must be a valid email address.".to_owned())
        }
        Kind::Min(min) => {
            let value = present;
            (size(value, numeric) < *min).then(|| match unit(value, numeric) {
                Unit::Number => format!("The :attribute field must be at least {}.", plain(*min)),
                Unit::Items => format!("The :attribute field must have at least {} items.", plain(*min)),
                Unit::Characters => format!("The :attribute field must be at least {} characters.", plain(*min)),
            })
        }
        Kind::Max(max) => {
            let value = present;
            (size(value, numeric) > *max).then(|| match unit(value, numeric) {
                Unit::Number => format!("The :attribute field must not be greater than {}.", plain(*max)),
                Unit::Items => format!("The :attribute field must not have more than {} items.", plain(*max)),
                Unit::Characters => format!("The :attribute field must not be greater than {} characters.", plain(*max)),
            })
        }
        Kind::Same(other) => {
            let same = value_at(state, &sibling(path, other)) == value;
            (!same).then(|| format!("The :attribute field must match {}.", attribute_name(other)))
        }
        Kind::In(allowed) => {
            let found = allowed.iter().any(|allowed| display(present) == *allowed);
            (!found).then(|| "The selected :attribute is invalid.".to_owned())
        }
        Kind::Custom(passes, message) => (!passes(present)).then(|| message.clone()),
    }
}

enum Unit {
    Number,
    Items,
    Characters,
}

fn unit(value: &Value, numeric: bool) -> Unit {
    match value {
        Value::Array(_) | Value::Object(_) => Unit::Items,
        _ if numeric && number_of(value).is_some() => Unit::Number,
        _ => Unit::Characters,
    }
}

/// What Laravel's size rules measure: entries of a list, the number itself on numeric fields,
/// otherwise the length in characters.
fn size(value: &Value, numeric: bool) -> f64 {
    match (unit(value, numeric), value) {
        (Unit::Items, Value::Array(items)) => items.len() as f64,
        (Unit::Items, Value::Object(fields)) => fields.len() as f64,
        (Unit::Number, value) => number_of(value).unwrap_or(0.0),
        (_, Value::String(text)) => text.chars().count() as f64,
        (_, other) => display(other).chars().count() as f64,
    }
}

fn number_of(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok().filter(|number: &f64| number.is_finite()),
        _ => None,
    }
}

/// A size as Laravel prints it: without a fraction when it has none.
fn plain(number: f64) -> String {
    if number.fract() == 0.0 { format!("{number:.0}") } else { number.to_string() }
}

fn display(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Whether two values are the same as Laravel's `required_if` sees them: compared as text.
fn loosely_equal(actual: &Value, expected: &Value) -> bool {
    actual == expected || display(actual) == display(expected)
}

/// Whether there is nothing to validate: missing, null, blank text, or an empty list.
fn is_empty(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(text)) => text.trim().is_empty(),
        Some(Value::Array(items)) => items.is_empty(),
        Some(Value::Object(fields)) => fields.is_empty(),
        Some(_) => false,
    }
}

/// The name a message calls a field by when none was given: `first_name` → "first name".
fn attribute_name(path: &str) -> String {
    let mut name = String::with_capacity(path.len() + 4);
    for character in path.chars() {
        if character == '_' {
            name.push(' ');
        } else if character.is_uppercase() {
            name.push(' ');
            name.extend(character.to_lowercase());
        } else {
            name.push(character);
        }
    }
    name
}

/// The path of another field named in a rule. Fields are named from the root, as in Laravel.
fn sibling(_path: &str, other: &str) -> String {
    other.to_owned()
}

/// Whether a rule pattern covers a path being validated on its own: the same path, or a
/// pattern whose `*` segments match any segment.
fn pattern_matches(pattern: &str, path: &str) -> bool {
    let (mut pattern_segments, mut path_segments) = (pattern.split('.'), path.split('.'));
    loop {
        match (pattern_segments.next(), path_segments.next()) {
            (None, None) => return true,
            (Some(pattern), Some(path)) if pattern == "*" || path == "*" || pattern == path => {}
            _ => return false,
        }
    }
}

/// The concrete paths a pattern stands for in the state: itself, or one per entry for each `*`.
fn expand(state: &Value, pattern: &str) -> Vec<String> {
    let mut paths = vec![String::new()];
    for segment in pattern.split('.') {
        let mut next = Vec::new();
        for path in &paths {
            if segment == "*" {
                match value_at(state, path) {
                    Some(Value::Array(items)) => next.extend((0..items.len()).map(|index| join(path, &index.to_string()))),
                    Some(Value::Object(fields)) => next.extend(fields.keys().map(|key| join(path, key))),
                    _ => {}
                }
            } else {
                next.push(join(path, segment));
            }
        }
        paths = next;
    }
    paths
}

fn join(path: &str, segment: &str) -> String {
    if path.is_empty() { segment.to_owned() } else { format!("{path}.{segment}") }
}

fn value_at<'a>(state: &'a Value, path: &str) -> Option<&'a Value> {
    if path.is_empty() {
        return Some(state);
    }

    path.split('.').try_fold(state, |value, segment| match value {
        Value::Array(items) => items.get(segment.parse::<usize>().ok()?),
        other => other.get(segment),
    })
}

/// Puts a validated value into the returned data at its path, with lists kept as maps keyed by
/// position only where the path says so.
fn insert(data: &mut Map<String, Value>, path: &str, value: Value) {
    let mut segments: Vec<&str> = path.split('.').collect();
    let last = segments.pop().expect("a path has a segment");
    let mut target = data;
    for segment in segments {
        let entry = target.entry(segment).or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            // The whole parent was validated already and holds everything.
            return;
        }
        let Value::Object(fields) = entry else { unreachable!() };
        target = fields;
    }
    target.insert(last.to_owned(), value);
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn run(state: Value, rules: Rules, only: Option<&str>) -> Outcome {
        let Value::Object(state) = state else { unreachable!() };
        check(&state, &rules, only).unwrap()
    }

    #[test]
    fn rules_parse_from_laravels_syntax_and_word_their_failures() {
        let rules = Rules::new().field("title", "required|string|min:3").field("email", "email").field("age", "integer|max:120");
        let outcome = run(json!({ "title": "ab", "email": "nope", "age": 130, "first_name": "" }), rules, None);

        assert_eq!(outcome.failed["title"], ["min"]);
        assert_eq!(outcome.messages["title"], ["The title field must be at least 3 characters."]);
        assert_eq!(outcome.messages["email"], ["The email field must be a valid email address."]);
        assert_eq!(outcome.messages["age"], ["The age field must not be greater than 120."]);

        let outcome = run(json!({ "first_name": "" }), Rules::new().field("first_name", "required"), None);
        assert_eq!(outcome.messages["first_name"], ["The first name field is required."]);
    }

    #[test]
    fn wildcards_validate_every_entry_and_dependent_rules_read_other_fields() {
        let state = json!({ "items": [{ "name": "a" }, { "name": "" }], "password": "x", "confirm": "y", "kind": "other", "detail": null });
        let rules = Rules::new()
            .field("items.*.name", "required")
            .field("confirm", "same:password")
            .field("detail", "required_if:kind,other");
        let outcome = run(state, rules, None);

        assert_eq!(outcome.failed.keys().collect::<Vec<_>>(), ["confirm", "detail", "items.1.name"]);
        assert_eq!(outcome.messages["confirm"], ["The confirm field must match password."]);
        assert_eq!(outcome.messages["detail"], ["The detail field is required when kind is other."]);
        assert_eq!(Value::Object(outcome.data)["items"], json!({ "0": { "name": "a" }, "1": { "name": "" } }));
    }

    #[test]
    fn one_field_can_be_validated_alone_with_custom_wording() {
        let rules = Rules::new()
            .field("foo", "required")
            .field("bar", "required")
            .message("foo.required", "Fill in :attribute.")
            .attribute("foo", "the foo");
        let outcome = run(json!({ "foo": "", "bar": "" }), rules, Some("foo"));

        assert_eq!(outcome.checked, ["foo"]);
        assert_eq!(outcome.messages["foo"], ["Fill in the foo."]);
        assert!(!outcome.messages.contains_key("bar"));
    }
}
