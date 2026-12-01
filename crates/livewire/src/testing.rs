//! Drive a component in a test without a browser, the way Livewire's `Livewire::test()` does.
//!
//! Every step goes through the same snapshot round trip as a real request, so a test catches
//! state that does not survive serialisation.
//!
//! ```ignore
//! livewire::testing::test(Counter::default())
//!     .await?
//!     .call("increment", [])
//!     .await?
//!     .assert_set("count", 1)
//!     .assert_see("1");
//! ```

use std::marker::PhantomData;

use laravel::Result;
use laravel::container::resolve;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::component::from_state;
use crate::{Call, Component, Errors, Snapshot};

/// A mounted component under test.
pub struct Testable<C: Component> {
    snapshot: Snapshot,
    encoded: String,
    html: String,
    effects: Value,
    returns: Vec<Value>,
    errors: Errors,
    component: PhantomData<C>,
}

/// Mounts a component for testing.
///
/// # Errors
///
/// Fails as [`mount`](crate::mount) does.
pub async fn test<C: Component>(component: C) -> Result<Testable<C>> {
    test_with_query(component, "").await
}

/// Mounts a component as if its page had been opened with a query string.
/// PHP: `Livewire::withQueryParams([...])->test(...)`.
///
/// # Errors
///
/// Fails as [`mount`](crate::mount) does.
pub async fn test_with_query<C: Component>(component: C, query: &str) -> Result<Testable<C>> {
    let livewire = resolve::<crate::Livewire>().await?;
    let (snapshot, html, effects) = livewire.mount(component, &crate::parse_query(query)).await?;

    Ok(Testable { encoded: snapshot.encode(&livewire.key), snapshot, html, effects, returns: Vec::new(), errors: Errors::new(), component: PhantomData })
}

impl<C: Component> Testable<C> {
    /// Sets several properties in one request.
    pub async fn set_many(self, values: impl IntoIterator<Item = (String, Value)>) -> Result<Self> {
        self.request(values.into_iter().collect(), Vec::new()).await
    }

    /// Sets a property, as `wire:model` would.
    pub async fn set(self, path: &str, value: impl Serialize) -> Result<Self> {
        let value = serde_json::to_value(value).expect("the value should serialise to JSON");
        let updates = Map::from_iter([(path.to_owned(), value)]);

        self.request(updates, Vec::new()).await
    }

    /// Calls a method, as `wire:click` would.
    pub async fn call(self, method: &str, params: impl IntoIterator<Item = Value>) -> Result<Self> {
        self.request(Map::new(), vec![Call::new(method, params)]).await
    }

    /// Sends property updates and several method calls in one request, as the client does when
    /// actions happen close together.
    pub async fn update(self, updates: Map<String, Value>, calls: Vec<Call>) -> Result<Self> {
        self.request(updates, calls).await
    }

    /// Re-renders the component without changing it.
    pub async fn refresh(self) -> Result<Self> {
        self.call("$refresh", []).await
    }

    async fn request(mut self, updates: Map<String, Value>, calls: Vec<Call>) -> Result<Self> {
        let livewire = resolve::<crate::Livewire>().await?;
        let updated = livewire.update_as::<C>(&self.encoded, &updates, &calls).await?;

        self.snapshot = updated.snapshot;
        self.encoded = updated.encoded;
        // A request that skipped rendering leaves the page as it was.
        if let Some(html) = updated.html {
            self.html = html;
        }
        self.effects = updated.effects;
        self.returns = updated.returns;
        self.errors = updated.errors;

        Ok(self)
    }

    /// The component as it is after the last step.
    pub fn instance(&self) -> C {
        from_state(self.snapshot.state()).expect("the component should hydrate from its own snapshot")
    }

    /// The HTML of the last render.
    pub fn html(&self) -> &str {
        &self.html
    }

    /// The component's current snapshot as the browser holds it: signed JSON, as an update
    /// request carries it.
    pub fn encoded(&self) -> &str {
        &self.encoded
    }

    /// The component's current snapshot.
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// The effects of the last request, as sent to the browser.
    pub fn effects(&self) -> &Value {
        &self.effects
    }

    /// Asserts that the last request dispatched a browser event. PHP: `assertDispatched('name')`.
    #[track_caller]
    pub fn assert_dispatched(self, name: &str) -> Self {
        let dispatched = self.effects["dispatches"].as_array().is_some_and(|events| events.iter().any(|event| event["name"] == name));
        assert!(dispatched, "expected `{name}` to be dispatched, got {}", self.effects["dispatches"]);
        self
    }

    /// The component's id on the page.
    pub fn id(&self) -> &str {
        self.snapshot.id()
    }

    /// The value at a dotted property path, or `None` when nothing is there.
    pub fn get(&self, path: &str) -> Option<Value> {
        let state = Value::Object(self.snapshot.state());
        path.split('.')
            .try_fold(&state, |value, segment| match value {
                Value::Array(items) => items.get(segment.parse::<usize>().ok()?),
                other => other.get(segment),
            })
            .cloned()
    }

    #[track_caller]
    pub fn assert_set(self, path: &str, expected: impl Serialize) -> Self {
        let expected = serde_json::to_value(expected).expect("the expected value should serialise to JSON");
        assert_eq!(self.get(path), Some(expected), "property `{path}` of `{}`", C::NAME);
        self
    }

    #[track_caller]
    pub fn assert_not_set(self, path: &str, unexpected: impl Serialize) -> Self {
        let unexpected = serde_json::to_value(unexpected).expect("the value should serialise to JSON");
        assert_ne!(self.get(path), Some(unexpected), "property `{path}` of `{}`", C::NAME);
        self
    }

    /// Asserts that the component rendered. Mounting or updating would already have failed
    /// otherwise; this exists so translated tests read like the originals.
    pub fn assert_successful(self) -> Self {
        self
    }

    /// Asserts that the HTML shows `text`, which is escaped first as a page would show it.
    #[track_caller]
    pub fn assert_see(self, text: &str) -> Self {
        assert!(self.html.contains(&crate::escape(text)), "expected to see `{text}` in:\n{}", self.html);
        self
    }

    #[track_caller]
    pub fn assert_dont_see(self, text: &str) -> Self {
        assert!(!self.html.contains(&crate::escape(text)), "expected not to see `{text}` in:\n{}", self.html);
        self
    }

    /// Asserts that the HTML contains `markup` exactly as written.
    #[track_caller]
    pub fn assert_see_html(self, markup: &str) -> Self {
        assert!(self.html.contains(markup), "expected to see the markup `{markup}` in:\n{}", self.html);
        self
    }

    #[track_caller]
    pub fn assert_dont_see_html(self, markup: &str) -> Self {
        assert!(!self.html.contains(markup), "expected not to see the markup `{markup}` in:\n{}", self.html);
        self
    }

    /// The validation errors the component holds, by property path.
    pub fn errors(&self) -> &Errors {
        &self.errors
    }

    /// Asserts that each of the given property paths has a validation error.
    #[track_caller]
    pub fn assert_has_errors(self, paths: &[&str]) -> Self {
        for path in paths {
            assert!(self.errors.contains_key(*path), "expected an error for `{path}`, got {:?}", self.errors);
        }
        self
    }

    #[track_caller]
    pub fn assert_has_no_errors(self) -> Self {
        assert!(self.errors.is_empty(), "expected no errors, got {:?}", self.errors);
        self
    }

    /// Asserts on the return value of the last call.
    #[track_caller]
    pub fn assert_returned(self, expected: impl Serialize) -> Self {
        let expected = serde_json::to_value(expected).expect("the expected value should serialise to JSON");
        assert_eq!(self.returns.last(), Some(&expected), "return value of the last call on `{}`", C::NAME);
        self
    }
}
