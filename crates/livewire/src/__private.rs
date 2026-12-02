//! Support for the code `#[livewire::component]` generates. Not a public API.

pub use laravel::{Error, Result};
pub use laravel::view::Html;
use laravel::abort_with;
use serde::Serialize;
use serde::de::DeserializeOwned;
pub use serde_json::Value;

/// The argument at `index` of a method call, as the type the method declares. A missing argument
/// reads as null, so an `Option` parameter is optional.
pub fn param<T: DeserializeOwned>(params: &[Value], index: usize, method: &str) -> Result<T> {
    let value = params.get(index).cloned().unwrap_or(Value::Null);

    serde_json::from_value(value).map_err(|error| {
        abort_with(422, format!("Argument {} of `{method}` is not what the method takes: {error}", index + 1))
    })
}

/// A method's return value, as sent to the browser.
pub fn returned(value: impl Serialize) -> Result<Value> {
    serde_json::to_value(value).map_err(|error| abort_with(500, format!("A method's return value can't be serialised: {error}")))
}

/// Whether the hook for `property` (`updated_<property>`) applies to an update of `path`, and
/// with which key: `Some(None)` when the path is the property itself, `Some(Some(rest))` when
/// the path is inside it, `None` when the hook does not apply.
///
/// `property` is a snake-case name, in which `_` also stands for the dots of a nested path, so
/// `updated_bar_baz` matches `bar.baz` exactly and `updated_bar` matches it with the key `baz`.
pub fn hook_key<'a>(path: &'a str, property: &str) -> Option<Option<&'a str>> {
    if snake(path) == property {
        return Some(None);
    }

    let mut end = 0;
    for segment in path.split('.') {
        end += segment.len();
        if snake(&path[..end]) == property {
            return Some(path.get(end + 1..));
        }
        end += 1;
    }

    None
}

/// `bar.cocktailName` → `bar_cocktail_name`.
fn snake(path: &str) -> String {
    let mut snake = String::with_capacity(path.len() + 4);
    for character in path.chars() {
        if character == '.' {
            snake.push('_');
        } else if character.is_uppercase() {
            snake.push('_');
            snake.extend(character.to_lowercase());
        } else {
            snake.push(character);
        }
    }
    snake
}

/// Turns a `Redirect` a method returned into the redirect effect. The method then returns
/// nothing to the browser.
pub fn redirect(redirect: laravel::http::Redirect) -> Result<Value> {
    use laravel::http::IntoResponse as _;

    let response = redirect.into_response();
    let location = response.headers().get("location").and_then(|location| location.to_str().ok());
    match location {
        Some(location) => crate::effects().redirect(crate::rooted(location)),
        None => return Err(abort_with(500, "The redirect a method returned has no location.")),
    }

    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_hooks_match_the_property_and_paths_inside_it() {
        assert_eq!(hook_key("foo", "foo"), Some(None));
        assert_eq!(hook_key("bar.baz", "bar"), Some(Some("baz")));
        assert_eq!(hook_key("bar.cocktail.soft", "bar"), Some(Some("cocktail.soft")));
        assert_eq!(hook_key("bar.baz", "bar_baz"), Some(None));
        assert_eq!(hook_key("bar.baz.qux", "bar_baz"), Some(Some("qux")));
        assert_eq!(hook_key("firstName", "first_name"), Some(None));
        assert_eq!(hook_key("foo", "bar"), None);
        assert_eq!(hook_key("food", "foo"), None);
    }
}
