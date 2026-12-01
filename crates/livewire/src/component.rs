//! What a Livewire component is, and the type-erased form the server drives.

use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;

use laravel::view::Html;
use laravel::{Result, abort_with};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

/// A server-driven component. Its serialised fields are the state the browser holds between
/// requests; `render` turns that state into HTML with a single root element.
///
/// ```ignore
/// #[derive(Default, Serialize, Deserialize)]
/// struct Counter { count: i64 }
///
/// impl Component for Counter {
///     const NAME: &'static str = "counter";
///
///     async fn render(&self, _: &Context<'_>) -> Result<Html> {
///         Ok(Html::raw(format!(r#"<div><button wire:click="increment">+</button> {}</div>"#, self.count)))
///     }
///
///     async fn call(&mut self, method: &str, _: &[Value], _: &mut Effects) -> Result<Value> {
///         match method {
///             "increment" => self.count += 1,
///             _ => return Err(livewire::unknown_method(Self::NAME, method)),
///         }
///         Ok(Value::Null)
///     }
/// }
/// ```
pub trait Component: Serialize + DeserializeOwned + Send + Sync + 'static {
    /// The name the browser refers to the component by. Unique in the application.
    const NAME: &'static str;

    /// Properties the browser may not change, such as a record id. PHP: `#[Locked]`.
    ///
    /// The server can still change them, and they are still part of the signed snapshot.
    const LOCKED: &'static [&'static str] = &[];

    /// Runs at the start of every request for the component, before `mount` and before updates
    /// are applied. Fail here to refuse the request, for example when nobody is signed in.
    fn boot(&mut self) -> impl Future<Output = Result<()>> + Send {
        async { Ok(()) }
    }

    /// Runs once, when the component is first put on a page.
    fn mount(&mut self) -> impl Future<Output = Result<()>> + Send {
        async { Ok(()) }
    }

    /// Runs on every later request, after the component is rebuilt from its snapshot.
    fn hydrate(&mut self) -> impl Future<Output = Result<()>> + Send {
        async { Ok(()) }
    }

    /// Runs on every request after `mount` or `hydrate`, before updates and method calls.
    fn booted(&mut self) -> impl Future<Output = Result<()>> + Send {
        async { Ok(()) }
    }

    /// Runs before the browser changes the property at `path` to `value`.
    fn updating(&mut self, path: &str, value: &Value) -> impl Future<Output = Result<()>> + Send {
        let _ = (path, value);
        async { Ok(()) }
    }

    /// Runs after the browser changed the property at `path` to `value`.
    fn updated(&mut self, path: &str, value: &Value) -> impl Future<Output = Result<()>> + Send {
        let _ = (path, value);
        async { Ok(()) }
    }

    /// Runs before `render`. Unlike `render`, it may change the component.
    fn rendering(&mut self) -> impl Future<Output = Result<()>> + Send {
        async { Ok(()) }
    }

    /// Runs after `render`.
    fn rendered(&mut self) -> impl Future<Output = Result<()>> + Send {
        async { Ok(()) }
    }

    /// Runs at the end of every request, just before the component's state is written to its
    /// snapshot.
    fn dehydrate(&mut self) -> impl Future<Output = Result<()>> + Send {
        async { Ok(()) }
    }

    /// The component's HTML. It must have exactly one root element.
    fn render(&self, context: &Context<'_>) -> impl Future<Output = Result<Html>> + Send;

    /// Runs a method the browser asked for and returns its result.
    ///
    /// Only methods named here can be called from the browser; reject everything else with
    /// [`unknown_method`].
    fn call(
        &mut self,
        method: &str,
        params: &[Value],
        effects: &mut Effects,
    ) -> impl Future<Output = Result<Value>> + Send {
        let error = unknown_method(Self::NAME, method);
        let _ = (params, effects);
        async { Err(error) }
    }
}

/// The error for a method a component does not expose to the browser.
pub fn unknown_method(component: &str, method: &str) -> laravel::Error {
    abort_with(404, format!("Livewire component `{component}` has no callable method `{method}`."))
}

/// Validation messages by property path, such as `data.title`.
pub type Errors = BTreeMap<String, Vec<String>>;

/// What a component knows about where it is being rendered.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    pub(crate) id: &'a str,
    pub(crate) errors: &'a Errors,
}

impl Context<'_> {
    /// The component's id on the page, as in its root element's `wire:id`.
    pub fn id(&self) -> &str {
        self.id
    }

    /// The validation errors to show in this render.
    pub fn errors(&self) -> &Errors {
        self.errors
    }
}

/// What a method call can change besides the component's own properties.
///
/// The error bag travels with the component between requests, as in Livewire: errors stay until
/// a method clears or replaces them.
#[derive(Debug, Default)]
pub struct Effects {
    pub(crate) id: String,
    pub(crate) errors: Errors,
    pub(crate) dispatches: Vec<Value>,
    pub(crate) extra: Map<String, Value>,
    pub(crate) skip_render: bool,
}

impl Effects {
    /// The component's id on the page.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Sends a browser event with the response. PHP: `$this->dispatch('name', key: value)`.
    pub fn dispatch(&mut self, name: &str, params: Value) {
        self.dispatches.push(serde_json::json!({ "name": name, "params": params }));
    }

    /// Sends the browser to another URL after this request. PHP: `$this->redirect($url)`.
    pub fn redirect(&mut self, url: impl Into<String>) {
        self.extra.insert("redirect".to_owned(), Value::String(url.into()));
    }

    /// Answers without the component's HTML, so the browser keeps what it has. Use it when the
    /// response updates the page another way, such as through a custom effect.
    pub fn skip_render(&mut self) {
        self.skip_render = true;
    }

    /// Adds an effect of your own to the response, for JavaScript that hooks into Livewire's
    /// commits. Setting the same name again replaces the value.
    pub fn set(&mut self, name: &str, value: Value) {
        self.extra.insert(name.to_owned(), value);
    }

    pub fn errors(&self) -> &Errors {
        &self.errors
    }

    /// Removes the errors of the given property paths, or all of them when given none.
    pub fn clear_errors<'a>(&mut self, paths: impl IntoIterator<Item = &'a str>) {
        let mut paths = paths.into_iter().peekable();
        if paths.peek().is_none() {
            self.errors.clear();
        }
        for path in paths {
            self.errors.remove(path);
        }
    }

    /// Records validation errors and returns the error to end the method with. The request
    /// still succeeds: the component re-renders with the errors, and later calls are skipped.
    pub fn invalid(&mut self, errors: Errors) -> laravel::Error {
        self.errors.extend(errors);
        laravel::Error::new(422, ValidationFailed)
    }
}

/// Marks an error as a validation failure the client should see as errors, not as a failed request.
#[derive(Debug)]
pub(crate) struct ValidationFailed;

impl fmt::Display for ValidationFailed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("The component's state is invalid.")
    }
}

impl std::error::Error for ValidationFailed {}

pub(crate) type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A component of any type, as the request cycle sees it.
pub(crate) trait AnyComponent: Send + Sync {
    fn state(&self) -> Result<Map<String, Value>>;
    fn locked(&self) -> &'static [&'static str];
    fn boot(&mut self) -> BoxFuture<'_, Result<()>>;
    fn hydrate(&mut self) -> BoxFuture<'_, Result<()>>;
    fn booted(&mut self) -> BoxFuture<'_, Result<()>>;
    fn updating<'a>(&'a mut self, path: &'a str, value: &'a Value) -> BoxFuture<'a, Result<()>>;
    fn updated<'a>(&'a mut self, path: &'a str, value: &'a Value) -> BoxFuture<'a, Result<()>>;
    fn rendering(&mut self) -> BoxFuture<'_, Result<()>>;
    fn rendered(&mut self) -> BoxFuture<'_, Result<()>>;
    fn dehydrate(&mut self) -> BoxFuture<'_, Result<()>>;
    fn render<'a>(&'a self, context: &'a Context<'a>) -> BoxFuture<'a, Result<Html>>;
    fn call<'a>(
        &'a mut self,
        method: &'a str,
        params: &'a [Value],
        effects: &'a mut Effects,
    ) -> BoxFuture<'a, Result<Value>>;
    /// Replaces the component with one rebuilt from `state`, so an update can never leave it
    /// holding a value its type does not allow.
    fn replace(&mut self, state: Map<String, Value>) -> Result<()>;
}

impl<C: Component> AnyComponent for C {
    fn locked(&self) -> &'static [&'static str] {
        C::LOCKED
    }

    fn boot(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(Component::boot(self))
    }

    fn hydrate(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(Component::hydrate(self))
    }

    fn booted(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(Component::booted(self))
    }

    fn updating<'a>(&'a mut self, path: &'a str, value: &'a Value) -> BoxFuture<'a, Result<()>> {
        Box::pin(Component::updating(self, path, value))
    }

    fn updated<'a>(&'a mut self, path: &'a str, value: &'a Value) -> BoxFuture<'a, Result<()>> {
        Box::pin(Component::updated(self, path, value))
    }

    fn rendering(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(Component::rendering(self))
    }

    fn rendered(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(Component::rendered(self))
    }

    fn dehydrate(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(Component::dehydrate(self))
    }

    fn state(&self) -> Result<Map<String, Value>> {
        match serde_json::to_value(self) {
            Ok(Value::Object(state)) => Ok(state),
            Ok(_) => Err(abort_with(500, format!("Livewire component `{}` must serialise to a JSON object.", C::NAME))),
            Err(error) => Err(abort_with(500, format!("Livewire component `{}` can't be serialised: {error}", C::NAME))),
        }
    }

    fn render<'a>(&'a self, context: &'a Context<'a>) -> BoxFuture<'a, Result<Html>> {
        Box::pin(Component::render(self, context))
    }

    fn call<'a>(
        &'a mut self,
        method: &'a str,
        params: &'a [Value],
        effects: &'a mut Effects,
    ) -> BoxFuture<'a, Result<Value>> {
        Box::pin(Component::call(self, method, params, effects))
    }

    fn replace(&mut self, state: Map<String, Value>) -> Result<()> {
        *self = from_state::<C>(state)?;
        Ok(())
    }
}

pub(crate) fn from_state<C: Component>(state: Map<String, Value>) -> Result<C> {
    serde_json::from_value(Value::Object(state))
        .map_err(|error| abort_with(422, format!("Livewire component `{}` rejected its state: {error}", C::NAME)))
}

/// Sets the value at a dotted path such as `data.items.0.title`, creating objects on the way.
pub(crate) fn set_path(state: &mut Map<String, Value>, path: &str, value: Value) -> Result<()> {
    let invalid = || abort_with(422, format!("`{path}` is not a property that can be set."));
    let mut segments = path.split('.');
    let first = segments.next().filter(|segment| !segment.is_empty()).ok_or_else(invalid)?;
    if !state.contains_key(first) {
        return Err(invalid());
    }

    let mut target = state.get_mut(first).ok_or_else(invalid)?;
    for segment in segments {
        target = match target {
            Value::Array(items) => {
                let index: usize = segment.parse().map_err(|_| invalid())?;
                if index >= items.len() {
                    items.resize(index + 1, Value::Null);
                }
                &mut items[index]
            }
            Value::Object(fields) => fields.entry(segment).or_insert(Value::Null),
            other => {
                *other = Value::Object(Map::new());
                let Value::Object(fields) = other else { unreachable!() };
                fields.entry(segment).or_insert(Value::Null)
            }
        };
    }
    *target = value;

    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn state() -> Map<String, Value> {
        let Value::Object(state) = json!({ "count": 1, "data": { "items": [{ "title": "a" }] } }) else {
            unreachable!()
        };
        state
    }

    #[test]
    fn paths_reach_into_objects_and_arrays() {
        let mut state = state();
        set_path(&mut state, "count", json!(2)).unwrap();
        set_path(&mut state, "data.items.0.title", json!("b")).unwrap();
        set_path(&mut state, "data.items.2.title", json!("c")).unwrap();
        set_path(&mut state, "data.meta.draft", json!(true)).unwrap();

        assert_eq!(
            Value::Object(state),
            json!({ "count": 2, "data": { "items": [{ "title": "b" }, null, { "title": "c" }], "meta": { "draft": true } } })
        );
    }

    #[test]
    fn unknown_properties_cannot_be_created() {
        let mut state = state();

        assert!(set_path(&mut state, "admin", json!(true)).is_err());
        assert!(set_path(&mut state, "", json!(true)).is_err());
        assert!(set_path(&mut state, "data.items.x", json!(true)).is_err());
    }
}
