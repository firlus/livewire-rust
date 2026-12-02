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

use std::collections::BTreeMap;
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
    render_skipped: bool,
    failed_rules: BTreeMap<String, Vec<String>>,
    key: Vec<u8>,
    /// What every request of the test carries.
    request: crate::session::RequestInfo,
    /// Whether lazy components mount in full for the whole test.
    eager: bool,
    component: PhantomData<C>,
}

/// Mounts a component for testing.
///
/// # Errors
///
/// Fails as [`mount`](crate::mount) does.
pub async fn test<C: Component>(component: C) -> Result<Testable<C>> {
    mounting().test(component).await
}

/// Mounts a component lazily: it shows its placeholder and has not run `mount` until the test
/// calls `__lazyLoad`, as the client does when the placeholder scrolls into view.
///
/// # Errors
///
/// Fails as [`mount`](crate::mount) does.
pub async fn test_lazy<C: Component>(component: C) -> Result<Testable<C>> {
    mounting().lazy(true).test(component).await
}

/// Mounts a component that loads right after the page: as [`test_lazy`], with the placeholder
/// asking for the component at once.
///
/// # Errors
///
/// Fails as [`mount`](crate::mount) does.
pub async fn test_deferred<C: Component>(component: C) -> Result<Testable<C>> {
    mounting().defer(true).test(component).await
}

/// Mounts a component as if its page had been opened with a query string.
/// PHP: `Livewire::withQueryParams([...])->test(...)`.
///
/// # Errors
///
/// Fails as [`mount`](crate::mount) does.
pub async fn test_with_query<C: Component>(component: C, query: &str) -> Result<Testable<C>> {
    mounting().query(query).test(component).await
}

/// Starts describing how a component is mounted for a test; finish with
/// [`test`](Mounting::test). PHP: `Livewire::withQueryParams(..)->withCookies(..)->test(..)`.
pub fn mounting() -> Mounting {
    Mounting::default()
}

/// How a test mounts its component, and what its requests carry.
#[derive(Debug, Default, Clone)]
pub struct Mounting {
    query: String,
    lazy: Option<bool>,
    defer: Option<bool>,
    eager: bool,
    cookies: Vec<(String, String)>,
    headers: Vec<(String, String)>,
}

impl Mounting {
    /// The query string of the page. PHP: `withQueryParams`.
    #[must_use]
    pub fn query(mut self, query: &str) -> Self {
        query.clone_into(&mut self.query);
        self
    }

    /// Whether the component loads lazily, whatever it says itself. PHP: `['lazy' => false]`.
    #[must_use]
    pub fn lazy(mut self, lazy: bool) -> Self {
        self.lazy = Some(lazy);
        self
    }

    /// Whether the component loads deferred, whatever it says itself. PHP: `['defer' => false]`.
    #[must_use]
    pub fn defer(mut self, defer: bool) -> Self {
        self.defer = Some(defer);
        self
    }

    /// Mounts lazy and deferred components in full, children included.
    /// PHP: `Livewire::withoutLazyLoading()`.
    #[must_use]
    pub fn without_lazy_loading(mut self) -> Self {
        self.eager = true;
        self
    }

    /// A cookie every request of the test carries. PHP: `withCookie`.
    #[must_use]
    pub fn cookie(mut self, name: &str, value: &str) -> Self {
        self.cookies.push((name.to_owned(), value.to_owned()));
        self
    }

    /// A header every request of the test carries. PHP: `withHeaders`.
    #[must_use]
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// Mounts the component.
    ///
    /// # Errors
    ///
    /// Fails as [`mount`](crate::mount) does.
    pub async fn test<C: Component>(self, component: C) -> Result<Testable<C>> {
        let livewire = resolve::<crate::Livewire>().await?;
        let options =
            crate::Mount { query: crate::parse_query(&self.query), lazy: self.lazy, defer: self.defer, ..crate::Mount::default() };
        let request = crate::session::RequestInfo::fake(&self.headers, &self.cookies);
        let mount = Box::pin(crate::session::with_request(request.clone(), Box::pin(livewire.mount(component, options))));
        let mounted = if self.eager { crate::nested::eagerly(mount).await? } else { mount.await? };

        Ok(Testable {
            encoded: mounted.snapshot.encode(&livewire.key),
            snapshot: mounted.snapshot,
            html: mounted.html,
            effects: mounted.effects,
            returns: Vec::new(),
            errors: mounted.errors,
            render_skipped: false,
            failed_rules: mounted.failed_rules,
            key: livewire.key.clone(),
            request,
            eager: self.eager,
            component: PhantomData,
        })
    }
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

    /// Uploads a file to a property, as a file input bound with `wire:model` does: the file is
    /// stored as a temporary upload and the property takes a reference to it.
    /// PHP: `->set('photo', UploadedFile::fake()->image('avatar.png'))`.
    pub async fn upload(self, property: &str, client_name: &str, contents: impl Into<Vec<u8>>) -> Result<Self> {
        self.upload_many(property, vec![(client_name.to_owned(), contents.into())], false).await
    }

    /// Uploads several files to a property that holds a list, as a file input with `multiple`
    /// does.
    pub async fn upload_multiple(self, property: &str, files: Vec<(String, Vec<u8>)>) -> Result<Self> {
        self.upload_many(property, files, true).await
    }

    async fn upload_many(self, property: &str, files: Vec<(String, Vec<u8>)>, multiple: bool) -> Result<Self> {
        let livewire = resolve::<crate::Livewire>().await?;
        // The upload endpoint refuses files over the limit, and the client reports that.
        let sizes: Vec<u64> = files.iter().map(|(_, contents)| contents.len() as u64).collect();
        if let Some(refusal) = crate::uploads::too_large(&sizes, livewire.config.upload_max_kilobytes) {
            let parameters = [Value::String(property.to_owned()), Value::String(refusal.to_string()), Value::Bool(multiple)];
            return self.call("_uploadErrored", parameters).await;
        }
        // In the application's scope, where the upload disk is known.
        let signed = livewire
            .scoped(async {
                if livewire.config.upload_cleanup {
                    crate::uploads::clean_up().await?;
                }
                let mut signed = Vec::with_capacity(files.len());
                for (client_name, contents) in files {
                    let filename = crate::uploads::store_temporary(&client_name, contents).await?;
                    signed.push(Value::String(crate::uploads::sign_filename(&livewire.key, &filename)));
                }
                Ok::<_, laravel::Error>(signed)
            })
            .await?;

        self.call("_finishUpload", [Value::String(property.to_owned()), Value::Array(signed), Value::Bool(multiple)]).await
    }

    /// Runs `inspect` on the component as it is now, where what needs a Livewire request works,
    /// such as an upload's `temporary_url()`.
    pub async fn inspect<T>(&self, inspect: impl FnOnce(C) -> T) -> Result<T> {
        let livewire = resolve::<crate::Livewire>().await?;

        Ok(livewire.scoped_sync(|| inspect(from_state(self.snapshot.state()).expect("the component should hydrate from its own snapshot"))))
    }

    /// Adds a cookie to the requests that follow. PHP: `->withCookie(..)` between steps.
    #[must_use]
    pub fn with_cookie(mut self, name: &str, value: &str) -> Self {
        let mut cookies: Vec<(String, String)> = Vec::new();
        if let Some(existing) = self.request.header("cookie") {
            cookies.extend(existing.split(';').filter_map(|pair| pair.trim().split_once('=')).map(|(name, value)| (name.to_owned(), value.to_owned())));
        }
        // Last, so it replaces a cookie of the same name.
        cookies.push((name.to_owned(), value.to_owned()));
        let headers: Vec<(String, String)> = Vec::new();
        let mut request = crate::session::RequestInfo::fake(&headers, &cookies);
        request.inherit(&self.request);
        self.request = request;
        self
    }

    /// Re-renders the component without changing it.
    pub async fn refresh(self) -> Result<Self> {
        self.call("$refresh", []).await
    }

    async fn request(mut self, updates: Map<String, Value>, calls: Vec<Call>) -> Result<Self> {
        let livewire = resolve::<crate::Livewire>().await?;
        let update =
            Box::pin(crate::session::with_request(self.request.clone(), Box::pin(livewire.update_as::<C>(&self.encoded, &updates, &calls))));
        let updated = if self.eager { crate::nested::eagerly(update).await? } else { update.await? };

        self.snapshot = updated.snapshot;
        self.encoded = updated.encoded;
        // A request that skipped rendering leaves the page as it was.
        if let Some(html) = updated.html {
            self.html = html;
        }
        self.effects = updated.effects;
        self.returns = updated.returns;
        self.errors = updated.errors;
        self.render_skipped = updated.render_skipped;
        self.failed_rules = updated.failed_rules;

        Ok(self)
    }

    /// The component as it is after the last step.
    pub fn instance(&self) -> C {
        // Upload references are signed, so reading them back needs the key they were signed with.
        crate::uploads::with_key_sync(&self.key, || from_state(self.snapshot.state()))
            .expect("the component should hydrate from its own snapshot")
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

    /// Runs the method that listens for a browser event, as the client does when the event
    /// fires. `params` is a list of arguments or a map of named ones.
    pub async fn dispatch(self, event: &str, params: Value) -> Result<Self> {
        self.call("__dispatch", [Value::String(event.to_owned()), params]).await
    }

    /// The value at a property path, with null for a property that does not exist.
    fn value(&self, path: &str) -> Value {
        self.get(path).unwrap_or(Value::Null)
    }

    /// The events the last request dispatched.
    fn dispatches(&self) -> Vec<Value> {
        self.effects.get("dispatches").and_then(Value::as_array).cloned().unwrap_or_default()
    }

    /// The HTML without the snapshot and effects attributes, which hold every property whether
    /// or not the component shows it.
    fn visible_html(&self) -> String {
        let mut html = self.html.clone();
        for attribute in ["wire:snapshot=\"", "wire:effects=\""] {
            if let Some(start) = html.find(attribute)
                && let Some(length) = html[start + attribute.len()..].find('"')
            {
                html.replace_range(start + attribute.len()..start + attribute.len() + length, "");
            }
        }
        html
    }

    /// Asserts on a property. A property that does not exist reads as null.
    #[track_caller]
    pub fn assert_set(self, path: &str, expected: impl Serialize) -> Self {
        let expected = serde_json::to_value(expected).expect("the expected value should serialise to JSON");
        assert_eq!(self.value(path), expected, "property `{path}` of `{}`", C::NAME);
        self
    }

    #[track_caller]
    pub fn assert_not_set(self, path: &str, unexpected: impl Serialize) -> Self {
        let unexpected = serde_json::to_value(unexpected).expect("the value should serialise to JSON");
        assert_ne!(self.value(path), unexpected, "property `{path}` of `{}`", C::NAME);
        self
    }

    /// Asserts that a property passes a check. PHP: `assertSet('name', fn ($value) => ...)`.
    #[track_caller]
    pub fn assert_set_where(self, path: &str, check: impl FnOnce(&Value) -> bool) -> Self {
        let value = self.value(path);
        assert!(check(&value), "property `{path}` of `{}` did not pass the check: {value}", C::NAME);
        self
    }

    /// Asserts on a property as the snapshot holds it. Here that is the same data
    /// [`assert_set`](Self::assert_set) reads.
    #[track_caller]
    pub fn assert_snapshot_set(self, path: &str, expected: impl Serialize) -> Self {
        self.assert_set(path, expected)
    }

    #[track_caller]
    pub fn assert_snapshot_not_set(self, path: &str, unexpected: impl Serialize) -> Self {
        self.assert_not_set(path, unexpected)
    }

    /// Asserts that a property is a list or map with `count` entries.
    #[track_caller]
    pub fn assert_count(self, path: &str, count: usize) -> Self {
        let actual = match self.value(path) {
            Value::Array(items) => items.len(),
            Value::Object(fields) => fields.len(),
            other => panic!("property `{path}` of `{}` is not countable: {other}", C::NAME),
        };
        assert_eq!(actual, count, "entries in property `{path}` of `{}`", C::NAME);
        self
    }

    /// Asserts that the component rendered. Mounting or updating would already have failed
    /// otherwise; this exists so translated tests read like the originals.
    pub fn assert_successful(self) -> Self {
        self
    }

    /// Asserts that the last step succeeded. A `Testable` only exists after a successful step,
    /// so this is for chains that read like upstream's; see [`Step`] for failed steps.
    pub fn assert_ok(self) -> Self {
        self
    }

    /// Asserts on the status of the last step, which for a `Testable` is always 200.
    #[track_caller]
    pub fn assert_status(self, status: u16) -> Self {
        assert_eq!(200, status, "the step succeeded");
        self
    }

    /// Asserts that the last request left out the component's `render`.
    #[track_caller]
    pub fn assert_render_skipped(self) -> Self {
        assert!(self.render_skipped, "Failed asserting that component rendering was skipped.");
        self
    }

    #[track_caller]
    pub fn assert_render_not_skipped(self) -> Self {
        assert!(!self.render_skipped, "Failed asserting that component rendering was not skipped.");
        self
    }

    /// Asserts that the last request redirects.
    #[track_caller]
    pub fn assert_redirect(self) -> Self {
        assert!(self.effects.get("redirect").is_some(), "Component did not perform a redirect.");
        self
    }

    /// Asserts that the last request redirects to `url`. A URL on the application's own origin
    /// equals its path, so `/some` matches `http://localhost/some`.
    #[track_caller]
    pub fn assert_redirect_to(self, url: &str) -> Self {
        let Some(actual) = self.effects.get("redirect").and_then(Value::as_str) else {
            panic!("Component did not perform a redirect.")
        };
        assert_eq!(path_of(actual), path_of(url), "redirect location");
        self
    }

    #[track_caller]
    pub fn assert_redirect_contains(self, part: &str) -> Self {
        let Some(actual) = self.effects.get("redirect").and_then(Value::as_str) else {
            panic!("Component did not perform a redirect.")
        };
        assert!(actual.contains(part), "Redirect location [{actual}] does not contain [{part}].");
        self
    }

    #[track_caller]
    pub fn assert_no_redirect(self) -> Self {
        assert!(self.effects.get("redirect").is_none(), "Component performed a redirect to {}.", self.effects["redirect"]);
        self
    }

    /// Asserts that the last request dispatched `name` with these parameters among its own: for
    /// a map, each given key with the same value; for a list, each given position.
    #[track_caller]
    pub fn assert_dispatched_with(self, name: &str, params: Value) -> Self {
        let found = self.dispatches().iter().any(|event| event["name"] == name && includes(&event["params"], &params));
        assert!(found, "Failed asserting that an event [{name}] was fired with parameters: {params}");
        self
    }

    /// Asserts that the last request dispatched `name` with parameters that pass a check.
    #[track_caller]
    pub fn assert_dispatched_where(self, name: &str, check: impl Fn(&str, &Value) -> bool) -> Self {
        let found = self.dispatches().iter().any(|event| event["name"] == name && check(name, &event["params"]));
        assert!(found, "Failed asserting that an event [{name}] was fired that passes the check.");
        self
    }

    #[track_caller]
    pub fn assert_not_dispatched(self, name: &str) -> Self {
        let found = self.dispatches().iter().any(|event| event["name"] == name);
        assert!(!found, "Failed asserting that an event [{name}] was not fired.");
        self
    }

    #[track_caller]
    pub fn assert_not_dispatched_with(self, name: &str, params: Value) -> Self {
        let found = self.dispatches().iter().any(|event| event["name"] == name && includes(&event["params"], &params));
        assert!(!found, "Failed asserting that an event [{name}] was not fired with parameters: {params}");
        self
    }

    #[track_caller]
    pub fn assert_not_dispatched_where(self, name: &str, check: impl Fn(&str, &Value) -> bool) -> Self {
        let found = self.dispatches().iter().any(|event| event["name"] == name && check(name, &event["params"]));
        assert!(!found, "Failed asserting that no event [{name}] was fired that passes the check.");
        self
    }

    /// Asserts that the last request dispatched `name` to components called `component`.
    #[track_caller]
    pub fn assert_dispatched_to(self, component: &str, name: &str) -> Self {
        let found = self.dispatches().iter().any(|event| event["name"] == name && event["component"] == component);
        assert!(found, "Failed asserting that an event [{name}] was fired to {component}.");
        self
    }

    /// Asserts that the HTML shows `text`, which is escaped first as a page would show it. The
    /// component's state in the root element's attributes does not count.
    #[track_caller]
    pub fn assert_see(self, text: &str) -> Self {
        let html = self.visible_html();
        assert!(html.contains(&crate::escape(text)), "expected to see `{text}` in:\n{html}");
        self
    }

    #[track_caller]
    pub fn assert_dont_see(self, text: &str) -> Self {
        let html = self.visible_html();
        assert!(!html.contains(&crate::escape(text)), "expected not to see `{text}` in:\n{html}");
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
        assert!(!self.errors.is_empty(), "Component has no errors.");
        for path in paths {
            // A `*` in the path stands for any key, as in `items.*.name`.
            let found = self.errors.keys().any(|key| crate::validation::pattern_matches(path, key));
            assert!(found, "expected an error for `{path}`, got {:?}", self.errors);
        }
        self
    }

    /// The names of the rules each property broke in the last request's validation.
    pub fn failed_rules(&self) -> &BTreeMap<String, Vec<String>> {
        &self.failed_rules
    }

    /// Asserts that a property has an error from a rule, named as in Laravel (`required`,
    /// `min`; parameters after `:` are ignored), or with exactly this message.
    /// PHP: `assertHasErrors(['foo' => 'required'])`.
    #[track_caller]
    pub fn assert_has_error(self, path: &str, rule_or_message: &str) -> Self {
        let rule = rule_or_message.split(':').next().unwrap_or(rule_or_message);
        let by_rule = self.failed_rules.get(path).is_some_and(|rules| rules.iter().any(|failed| failed == rule));
        let by_message = self.errors.get(path).is_some_and(|messages| messages.iter().any(|message| message == rule_or_message));
        assert!(
            by_rule || by_message,
            "Component has no matching failed rule or error message [{rule_or_message}] for [{path}] attribute. Rules: {:?}; messages: {:?}",
            self.failed_rules.get(path),
            self.errors.get(path),
        );
        self
    }

    /// Asserts that a property's failed rules and messages pass a check.
    #[track_caller]
    pub fn assert_has_error_where(self, path: &str, check: impl FnOnce(&[String], &[String]) -> bool) -> Self {
        let rules = self.failed_rules.get(path).cloned().unwrap_or_default();
        let messages = self.errors.get(path).cloned().unwrap_or_default();
        assert!(check(&rules, &messages), "the errors of [{path}] did not pass the check: {rules:?} {messages:?}");
        self
    }

    /// Asserts that a property has no error.
    #[track_caller]
    pub fn assert_has_no_error(self, path: &str) -> Self {
        let found = self.errors.keys().any(|key| crate::validation::pattern_matches(path, key));
        assert!(!found, "Component has error: {path}");
        self
    }

    /// Asserts that a property has no error from this rule.
    #[track_caller]
    pub fn assert_has_no_error_rule(self, path: &str, rule: &str) -> Self {
        let rule = rule.split(':').next().unwrap_or(rule);
        let failed = self.failed_rules.get(path).is_some_and(|rules| rules.iter().any(|failed| failed == rule));
        assert!(!failed, "Component has [{rule}] errors for [{path}] attribute.");
        self
    }

    /// Asserts that exactly these properties have errors.
    #[track_caller]
    pub fn assert_only_has_errors(self, paths: &[&str]) -> Self {
        let mut expected: Vec<&str> = paths.to_vec();
        expected.sort_unstable();
        let actual: Vec<&str> = self.errors.keys().map(String::as_str).collect();
        let unexpected: Vec<&&str> = actual.iter().filter(|path| !expected.contains(path)).collect();
        assert!(unexpected.is_empty(), "Component has unexpected errors: {unexpected:?}");
        assert_eq!(actual, expected, "the properties with errors");
        self
    }

    #[track_caller]
    pub fn assert_has_no_errors(self) -> Self {
        assert!(self.errors.is_empty(), "expected no errors, got {:?}", self.errors);
        self
    }

    /// Asserts that the return value of the last call passes a check.
    #[track_caller]
    pub fn assert_returned_where(self, check: impl FnOnce(&Value) -> bool) -> Self {
        let returned = self.returns.last().cloned().unwrap_or(Value::Null);
        assert!(check(&returned), "the return value of the last call on `{}` did not pass the check: {returned}", C::NAME);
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

/// A URL's path and query, without scheme and host.
fn path_of(url: &str) -> &str {
    match url.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("/", |start| &rest[start..]),
        None => url,
    }
}

/// Whether `actual` holds everything `wanted` does: every key of a map, every position of a
/// list, or the same value otherwise.
fn includes(actual: &Value, wanted: &Value) -> bool {
    match (actual, wanted) {
        (Value::Object(actual), Value::Object(wanted)) => wanted.iter().all(|(key, value)| actual.get(key) == Some(value)),
        (Value::Array(actual), Value::Array(wanted)) => wanted.iter().enumerate().all(|(index, value)| actual.get(index) == Some(value)),
        (actual, wanted) => actual == wanted,
    }
}

/// Assertions on a step that may have failed: `livewire(component).await` or `.call(..).await`
/// before the `?`. A step that succeeded counts as status 200, a failed one as its error's
/// status.
///
/// ```ignore
/// livewire(Missing::default()).await.assert_not_found();
/// livewire(Normal::default()).await.assert_status(200)?.assert_see("Hello!");
/// ```
pub trait Step: Sized {
    /// The step's HTTP status.
    fn status(&self) -> u16;

    #[track_caller]
    fn assert_status(self, status: u16) -> Self {
        assert_eq!(self.status(), status, "status of the step");
        self
    }

    #[track_caller]
    fn assert_ok(self) -> Self {
        self.assert_status(200)
    }

    #[track_caller]
    fn assert_not_found(self) -> Self {
        self.assert_status(404)
    }

    #[track_caller]
    fn assert_unauthorized(self) -> Self {
        self.assert_status(401)
    }

    #[track_caller]
    fn assert_forbidden(self) -> Self {
        self.assert_status(403)
    }

    /// Asserts that the step succeeded and left out the component's `render`.
    #[track_caller]
    fn assert_render_skipped(self) -> Self;

    #[track_caller]
    fn assert_render_not_skipped(self) -> Self;
}

impl<C: Component> Step for Result<Testable<C>> {
    fn status(&self) -> u16 {
        match self {
            Ok(_) => 200,
            Err(error) => error.status().as_u16(),
        }
    }

    fn assert_render_skipped(self) -> Self {
        match self {
            Ok(component) => Ok(component.assert_render_skipped()),
            Err(error) => panic!("the step failed, so nothing can be said about rendering: {error}"),
        }
    }

    fn assert_render_not_skipped(self) -> Self {
        match self {
            Ok(component) => Ok(component.assert_render_not_skipped()),
            Err(error) => panic!("the step failed, so nothing can be said about rendering: {error}"),
        }
    }
}

/// Assertions on an HTTP response about the Livewire components in the page.
pub trait SeesLivewire {
    /// Asserts that a component called `name` is rendered on the page.
    #[track_caller]
    fn assert_see_livewire(&self, name: &str) -> &Self;

    #[track_caller]
    fn assert_dont_see_livewire(&self, name: &str) -> &Self;

    /// As [`assert_see_livewire`](Self::assert_see_livewire), by component type.
    #[track_caller]
    fn assert_see_livewire_of<C: Component>(&self) -> &Self {
        self.assert_see_livewire(C::NAME)
    }

    #[track_caller]
    fn assert_dont_see_livewire_of<C: Component>(&self) -> &Self {
        self.assert_dont_see_livewire(C::NAME)
    }
}

impl SeesLivewire for laravel::testing::TestResponse {
    fn assert_see_livewire(&self, name: &str) -> &Self {
        let marker = crate::escape(&format!("\"name\":\"{name}\""));
        assert!(self.text().contains(&marker), "Cannot find Livewire component [{name}] rendered on page.");
        self
    }

    fn assert_dont_see_livewire(&self, name: &str) -> &Self {
        let marker = crate::escape(&format!("\"name\":\"{name}\""));
        assert!(!self.text().contains(&marker), "Found Livewire component [{name}] rendered on page.");
        self
    }
}
