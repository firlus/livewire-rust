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
            if let Ok(decoded) = serde_json::from_str::<Value>(text) {
                let finite = decoded.as_f64().is_none_or(f64::is_finite);
                if finite && !decoded.is_null() {
                    candidates.push(merged(current, decoded));
                }
            }
            candidates.push(parameter.clone());
        }
        structured => candidates.push(merged(current, structured.clone())),
    }
    candidates.dedup();
    candidates
}

/// `new` laid over `current`: maps merge key by key, everything else is replaced.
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
        (_, new) => new,
    }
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
        // Overflowing scientific notation and `null` stay text.
        assert_eq!(candidates(&json!("null"), &json!("")), [json!("null")]);
    }

    #[test]
    fn partial_maps_merge_over_the_current_value() {
        let current = json!({ "status": "all", "sort": "name" });

        assert_eq!(candidates(&json!({ "status": "open" }), &current), [json!({ "status": "open", "sort": "name" })]);
    }
}
