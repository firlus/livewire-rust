//! Page numbers for paginated lists. PHP: `WithPagination`.
//!
//! Give the component a field named `paginators` of type [`Paginators`] and the `pagination`
//! flag:
//!
//! ```ignore
//! #[derive(Default, Serialize, Deserialize)]
//! struct Posts { paginators: Paginators }
//!
//! #[livewire::component(pagination)]
//! impl Posts { /* render with self.paginators.page() */ }
//! ```
//!
//! The browser can then call `nextPage`, `previousPage`, `gotoPage`, `setPage` and `resetPage`,
//! and the page is kept in the URL as `?page=`.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// The largest page number, which is also the framework's paginator's.
pub const MAX_PAGE: u64 = u32::MAX as u64;

/// The current page of each paginated list of a component, by name. A component with one list
/// uses the name `page`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Paginators(BTreeMap<String, u64>);

impl Paginators {
    /// The current page of the list called `page`.
    pub fn page(&self) -> u64 {
        self.get_page("page")
    }

    /// The current page of a named list; `1` until it is set.
    pub fn get_page(&self, name: &str) -> u64 {
        self.0.get(name).copied().unwrap_or(1)
    }

    /// Goes to a page of a named list. Pages start at 1.
    pub fn set_page(&mut self, page: u64, name: &str) {
        self.0.insert(name.to_owned(), page.clamp(1, MAX_PAGE));
    }

    pub fn next_page(&mut self, name: &str) {
        self.set_page(self.get_page(name).saturating_add(1), name);
    }

    pub fn previous_page(&mut self, name: &str) {
        self.set_page(self.get_page(name).saturating_sub(1), name);
    }

    /// Goes back to the first page.
    pub fn reset_page(&mut self, name: &str) {
        self.set_page(1, name);
    }
}

impl<'de> Deserialize<'de> for Paginators {
    /// Page numbers come from the URL and the browser, so anything that is not a whole number
    /// of at least 1 is read as the nearest sensible page: `2.5` and `"2"` are page 2, `"abc"`
    /// and `0` are page 1.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let pages = BTreeMap::<String, Value>::deserialize(deserializer)?;

        Ok(Self(pages.into_iter().map(|(name, page)| (name, page_number(&page))).collect()))
    }
}

/// The page a loosely typed value stands for.
pub fn page_number(page: &Value) -> u64 {
    let number = match page {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        _ => None,
    };

    match number {
        // A page no list can have is not a page.
        Some(number) if number.is_finite() && number >= 1.0 && number <= MAX_PAGE as f64 => number as u64,
        _ => 1,
    }
}

/// The name of the list a pagination call is about: its last parameter, or `page`.
pub fn page_name(parameter: Option<&Value>) -> String {
    parameter.and_then(Value::as_str).unwrap_or("page").to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn pages_move_and_never_go_below_one() {
        let mut paginators = Paginators::default();
        assert_eq!(paginators.page(), 1);

        paginators.next_page("page");
        paginators.next_page("page");
        paginators.previous_page("page");
        assert_eq!(paginators.page(), 2);

        paginators.previous_page("page");
        paginators.previous_page("page");
        assert_eq!(paginators.page(), 1);

        paginators.set_page(7, "comments");
        assert_eq!(paginators.get_page("comments"), 7);
        assert_eq!(serde_json::to_value(&paginators).unwrap(), json!({ "comments": 7, "page": 1 }));
    }

    #[test]
    fn loosely_typed_pages_are_read_as_sensible_ones() {
        let paginators: Paginators = serde_json::from_value(json!({ "a": 2.5, "b": "3", "c": "abc", "d": 0, "e": -4, "f": null })).unwrap();

        assert_eq!([paginators.get_page("a"), paginators.get_page("b"), paginators.get_page("c")], [2, 3, 1]);
        assert_eq!([paginators.get_page("d"), paginators.get_page("e"), paginators.get_page("f")], [1, 1, 1]);
    }
}
