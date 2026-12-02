//! Properties kept in the page's query string. PHP: `#[Url]`.
//!
//! The browser keeps the URL up to date by itself; the server's part is to tell it which
//! properties to track, and to read them from the query string when a component is mounted.

use serde_json::{Map, Value, json};

/// A property tracked in the query string.
///
/// ```ignore
/// #[livewire::component(url = [Url::new("search").alias("q"), Url::new("page").history()])]
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Url {
    pub(crate) property: &'static str,
    pub(crate) alias: Option<&'static str>,
    pub(crate) history: bool,
    pub(crate) keep: bool,
    pub(crate) except: Option<&'static str>,
}

impl Url {
    pub const fn new(property: &'static str) -> Self {
        Self { property, alias: None, history: false, keep: false, except: None }
    }

    /// The name used in the query string instead of the property's. PHP: `as:`.
    #[must_use]
    pub const fn alias(mut self, alias: &'static str) -> Self {
        self.alias = Some(alias);
        self
    }

    /// Adds a browser history entry for each change instead of replacing the current one.
    #[must_use]
    pub const fn history(mut self) -> Self {
        self.history = true;
        self
    }

    /// Keeps the property in the URL even when it has its initial value.
    #[must_use]
    pub const fn keep(mut self) -> Self {
        self.keep = true;
        self
    }

    /// Leaves the property out of the URL while it has this value.
    #[must_use]
    pub const fn except(mut self, value: &'static str) -> Self {
        self.except = Some(value);
        self
    }

    pub(crate) fn name(&self) -> &'static str {
        self.alias.unwrap_or(self.property)
    }

    /// What the client needs to know to track the property.
    pub(crate) fn effect(&self) -> Value {
        json!({
            "as": self.alias,
            "use": if self.history { "push" } else { "replace" },
            "alwaysShow": self.keep,
            "except": self.except,
        })
    }
}

/// The values a query string parameter could mean for a property, best first: the parameter
/// read as JSON (so `5` is a number and `true` a boolean) merged over the current value when
/// both are maps or lists, then the parameter as plain text. The first one the property's type
/// accepts wins; a parameter no candidate fits is ignored.
pub(crate) fn candidates(parameter: &Value, current: &Value) -> Vec<Value> {
    let mut candidates = Vec::new();
    match parameter {
        Value::String(text) => {
            if let Ok(decoded) = serde_json::from_str::<Value>(text)
                && decodes_safely(&decoded, current)
            {
                candidates.push(merged(current, decoded));
            }
            candidates.push(parameter.clone());
        }
        // A parameter without a value: nothing for a property that can be empty, otherwise
        // empty text.
        Value::Null => {
            candidates.push(Value::Null);
            candidates.push(Value::String(String::new()));
        }
        structured => candidates.push(merged(current, structured.clone())),
    }
    candidates.dedup();
    candidates
}

/// Whether text read as JSON should be taken as that value rather than as the text it is.
fn decodes_safely(decoded: &Value, current: &Value) -> bool {
    match decoded {
        Value::Null => false,
        // A number is only a number if nothing is lost: an integer too large for 64 bits or an
        // exponent that overflows stays the text the user wrote.
        Value::Number(number) => {
            number.as_i64().is_some() || number.as_u64().is_some() || {
                let text = number.to_string();
                let looks_fractional = text.contains(['.', 'e', 'E']);
                looks_fractional && text.parse::<f64>().is_ok_and(f64::is_finite)
            }
        }
        // Text that merely looks structured, such as `[123]`, stays text for a property that
        // holds text.
        Value::Array(_) | Value::Object(_) => !current.is_string(),
        Value::Bool(_) | Value::String(_) => true,
    }
}

/// `new` laid over `current`: maps merge key by key and lists position by position, everything
/// else is replaced.
fn merged(current: &Value, new: Value) -> Value {
    match (current, new) {
        (Value::Object(current), Value::Object(new)) => {
            let mut merged = current.clone();
            for (key, value) in new {
                let value = match merged.get(&key) {
                    Some(existing) => self::merged(existing, value),
                    None => value,
                };
                merged.insert(key, value);
            }
            Value::Object(merged)
        }
        (Value::Array(current), Value::Array(new)) => {
            let mut merged = current.clone();
            for (index, value) in new.into_iter().enumerate() {
                match merged.get_mut(index) {
                    Some(existing) => *existing = self::merged(existing, value),
                    None => merged.push(value),
                }
            }
            Value::Array(merged)
        }
        (_, new) => new,
    }
}

/// The parameter a tracked property reads: its name as a key, or, for a dotted name such as
/// `form.search`, the nested parameter `form[search]`.
pub(crate) fn parameter<'a>(query: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    query.get(name).or_else(|| {
        let mut segments = name.split('.');
        let mut value = query.get(segments.next()?)?;
        for segment in segments {
            value = value.get(segment)?;
        }
        Some(value)
    })
}

/// Parses a query string into a map, with `a[b]=1` and `a[]=1` as nested maps and lists. Every
/// leaf is a string; a parameter without `=` is null.
pub fn parse_query(query: &str) -> Map<String, Value> {
    let mut parsed = Map::new();
    for pair in query.trim_start_matches('?').split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = match pair.split_once('=') {
            Some((key, value)) => (decode(key), Value::String(decode(value))),
            None => (decode(pair), Value::Null),
        };
        let (root, rest) = match key.find('[') {
            Some(bracket) if key.ends_with(']') => (&key[..bracket], &key[bracket..]),
            _ => (key.as_str(), ""),
        };
        let segments: Vec<&str> = rest.split('[').skip(1).map(|segment| segment.trim_end_matches(']')).collect();
        insert(parsed.entry(root.to_owned()).or_insert(Value::Null), &segments, value);
    }
    parsed
}

fn insert(target: &mut Value, segments: &[&str], value: Value) {
    let Some((segment, rest)) = segments.split_first() else {
        *target = value;
        return;
    };

    if segment.is_empty() {
        if !target.is_array() {
            *target = Value::Array(Vec::new());
        }
        let Value::Array(items) = target else { unreachable!() };
        items.push(Value::Null);
        insert(items.last_mut().expect("just pushed"), rest, value);
    } else {
        if !target.is_object() {
            *target = Value::Object(Map::new());
        }
        let Value::Object(fields) = target else { unreachable!() };
        insert(fields.entry((*segment).to_owned()).or_insert(Value::Null), rest, value);
    }
}

/// Decodes `%XX` escapes and `+` as a space.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' if index + 2 < bytes.len() => {
                match u8::from_str_radix(&text[index + 1..index + 3], 16) {
                    Ok(byte) => {
                        decoded.push(byte);
                        index += 2;
                    }
                    Err(_) => decoded.push(b'%'),
                }
            }
            byte => decoded.push(byte),
        }
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_strings_parse_into_nested_values() {
        let parsed = parse_query("?search=hello+world&filters[status]=open&tags[]=a&tags[]=b%21&flag&q=%C3%A9");

        assert_eq!(
            Value::Object(parsed),
            json!({ "search": "hello world", "filters": { "status": "open" }, "tags": ["a", "b!"], "flag": null, "q": "é" })
        );
    }

    #[test]
    fn candidates_prefer_decoded_values_and_fall_back_to_text() {
        assert_eq!(candidates(&json!("5"), &json!(0)), [json!(5), json!("5")]);
        assert_eq!(candidates(&json!("hello"), &json!("")), [json!("hello")]);
        assert_eq!(candidates(&json!("true"), &json!(false)), [json!(true), json!("true")]);
        // `null`, integers too large for 64 bits and overflowing exponents stay text.
        assert_eq!(candidates(&json!("null"), &json!("")), [json!("null")]);
        assert_eq!(candidates(&json!("74350194073086909398128"), &json!(null)), [json!("74350194073086909398128")]);
        assert_eq!(candidates(&json!("123456e7890"), &json!(null)), [json!("123456e7890")]);
        // A number written with an exponent is still a number when it fits.
        assert_eq!(candidates(&json!("1.5e3"), &json!(0.0))[0].as_f64(), Some(1500.0));
        // Text that looks structured stays text where the property holds text.
        assert_eq!(candidates(&json!("[123]"), &json!("")), [json!("[123]")]);
        assert_eq!(candidates(&json!("[123]"), &json!([])), [json!([123]), json!("[123]")]);
        // A parameter without a value.
        assert_eq!(candidates(&json!(null), &json!("x")), [json!(null), json!("")]);
    }

    #[test]
    fn partial_maps_merge_over_the_current_value() {
        let current = json!({ "status": "all", "sort": "name" });

        assert_eq!(candidates(&json!({ "status": "open" }), &current), [json!({ "status": "open", "sort": "name" })]);
        assert_eq!(candidates(&json!(["c"]), &json!(["a", "b"])), [json!(["c", "b"])]);

        let Value::Object(query) = json!({ "form": { "search": "hello" }, "q": "x" }) else { unreachable!() };
        assert_eq!(parameter(&query, "form.search"), Some(&json!("hello")));
        assert_eq!(parameter(&query, "q"), Some(&json!("x")));
        assert_eq!(parameter(&query, "missing.key"), None);
    }
}
