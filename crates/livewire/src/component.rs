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

use crate::effects::Effects;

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

    /// The browser events the component listens for, each with the name of the method that
    /// handles it. PHP: `#[On('event')]`. `#[livewire::component]` fills this in from
    /// `#[on("event")]` attributes on methods.
    const LISTENERS: &'static [(&'static str, &'static str)] = &[];

    /// Properties a parent keeps up to date: when the parent renders this component again with
    /// a different value, the component takes it. PHP: `#[Reactive]`.
    const REACTIVE: &'static [&'static str] = &[];

    /// Methods after which the component need not render again. PHP: `#[Renderless]`.
    /// `#[livewire::component]` fills this in from `#[renderless]` attributes on methods.
    const RENDERLESS: &'static [&'static str] = &[];

    /// The parameter names of each callable method, so an event's named parameters reach the
    /// right arguments. `#[livewire::component]` fills this in.
    const PARAMETERS: &'static [(&'static str, &'static [&'static str])] = &[];

    /// Properties tracked in the page's query string. PHP: `#[Url]`.
    const URL: &'static [crate::url::Url] = &[];

    /// Whether the component loads when it scrolls into view unless the caller says otherwise.
    /// PHP: `#[Lazy]`.
    const LAZY: bool = false;

    /// Whether the component loads right after the page unless the caller says otherwise.
    /// PHP: `#[Defer]`.
    const DEFER: bool = false;

    /// The property a parent can bind one of its own to. PHP: `#[Modelable]`.
    const MODELABLE: &'static [&'static str] = &[];

    /// The validation rules for the component's properties, used by
    /// [`validate`](crate::validate) and [`validate_only`](crate::validate_only).
    fn rules(&self) -> crate::validation::Rules {
        crate::validation::Rules::new()
    }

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

    /// Runs when a method called by the browser fails. Return `true` to treat the failure as
    /// handled: the request then goes on as if the method had returned nothing.
    fn exception(&mut self, error: &laravel::Error) -> impl Future<Output = bool> + Send {
        let _ = error;
        async { false }
    }

    /// Runs at the end of every request, just before the component's state is written to its
    /// snapshot.
    fn dehydrate(&mut self) -> impl Future<Output = Result<()>> + Send {
        async { Ok(()) }
    }

    /// What the page shows while a lazy or deferred component has not loaded yet. It needs one
    /// root element.
    fn placeholder(&self) -> Html {
        Html::raw("<div></div>")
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
    laravel::Error::new(404, crate::guard::MethodNotFound { component: component.to_owned(), method: method.to_owned() })
}

/// Validation messages by property path, such as `data.title`.
pub type Errors = BTreeMap<String, Vec<String>>;

/// What a component knows about where it is being rendered.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    pub(crate) id: &'a str,
    pub(crate) errors: &'a Errors,
    pub(crate) nested: Option<&'a crate::nested::Nested<'a>>,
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
    fn listeners(&self) -> Vec<(String, &'static str)>;
    fn parameters(&self, method: &str) -> Option<&'static [&'static str]>;
    fn renderless(&self) -> &'static [&'static str];
    fn reactive(&self) -> &'static [&'static str];
    fn mount(&mut self) -> BoxFuture<'_, Result<()>>;
    fn exception<'a>(&'a mut self, error: &'a laravel::Error) -> BoxFuture<'a, bool>;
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

    fn listeners(&self) -> Vec<(String, &'static str)> {
        resolved_listeners(self)
    }

    fn parameters(&self, method: &str) -> Option<&'static [&'static str]> {
        C::PARAMETERS.iter().find(|(name, _)| *name == method).map(|(_, parameters)| *parameters)
    }

    fn renderless(&self) -> &'static [&'static str] {
        C::RENDERLESS
    }

    fn reactive(&self) -> &'static [&'static str] {
        C::REACTIVE
    }

    fn mount(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(Component::mount(self))
    }

    fn exception<'a>(&'a mut self, error: &'a laravel::Error) -> BoxFuture<'a, bool> {
        Box::pin(Component::exception(self, error))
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
        apply_state(self, state)
    }
}

/// The events a component listens for right now. A name may refer to the component's
/// properties, as in `post-updated.{post.id}`; each `{path}` is replaced by the value there.
pub(crate) fn resolved_listeners<C: Component>(component: &C) -> Vec<(String, &'static str)> {
    let state = AnyComponent::state(component).map(Value::Object).unwrap_or(Value::Null);

    C::LISTENERS
        .iter()
        .map(|(event, method)| {
            let mut name = String::with_capacity(event.len());
            let mut rest = *event;
            while let Some(start) = rest.find('{') {
                let Some(length) = rest[start..].find('}') else { break };
                name.push_str(&rest[..start]);
                let value = rest[start + 1..start + length].split('.').try_fold(&state, |value, segment| value.get(segment));
                match value {
                    Some(Value::String(text)) => name.push_str(text),
                    Some(other) => name.push_str(&other.to_string()),
                    None => {}
                }
                rest = &rest[start + length + 1..];
            }
            name.push_str(rest);
            (name, *method)
        })
        .collect()
}

/// Sets a component's serialised fields from `state`, leaving its other fields (those marked
/// `#[serde(skip)]`) as they are, like PHP's protected properties within a request.
pub(crate) fn apply_state<C: Component>(component: &mut C, state: Map<String, Value>) -> Result<()> {
    // Checked first on a copy, so a rejected state can't leave the component half changed.
    from_state::<C>(state.clone())?;

    serde::Deserialize::deserialize_in_place(Value::Object(state), component)
        .map_err(|error| abort_with(422, format!("Livewire component `{}` rejected its state: {error}", C::NAME)))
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
        // Only an index written the plain way counts as one: `0`, not `00` or `+0`. Anything
        // else would name the same element under a spelling that locks don't recognise.
        let index = segment.parse::<usize>().ok().filter(|index| target.is_array() && index.to_string() == segment);
        if target.is_array() && index.is_none() && segment.starts_with(|first: char| first.is_ascii_digit() || first == '+') {
            return Err(invalid());
        }
        target = if let Some(index) = index {
            let Value::Array(items) = target else { unreachable!() };
            // A list grows one element at a time. A far-off index would make the server
            // allocate everything in between.
            if index > items.len() {
                return Err(invalid());
            }
            if index == items.len() {
                items.push(Value::Null);
            }
            &mut items[index]
        } else {
            if target.is_array() {
                // A text key on a list turns it into a map keyed by position, as a PHP array
                // would be.
                let Value::Array(items) = std::mem::take(target) else { unreachable!() };
                *target = Value::Object(items.into_iter().enumerate().map(|(index, item)| (index.to_string(), item)).collect());
            } else if !target.is_object() {
                *target = Value::Object(Map::new());
            }
            let Value::Object(fields) = target else { unreachable!() };
            fields.entry(segment).or_insert(Value::Null)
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
        set_path(&mut state, "data.items.1.title", json!("c")).unwrap();
        set_path(&mut state, "data.meta.draft", json!(true)).unwrap();

        assert_eq!(
            Value::Object(state),
            json!({ "count": 2, "data": { "items": [{ "title": "b" }, { "title": "c" }], "meta": { "draft": true } } })
        );
    }

    #[test]
    fn unknown_properties_cannot_be_created() {
        let mut state = state();

        assert!(set_path(&mut state, "admin", json!(true)).is_err());
        assert!(set_path(&mut state, "", json!(true)).is_err());
        // A list only grows by one, and only a plainly written index names an element.
        assert!(set_path(&mut state, "data.items.5", json!(1)).is_err());
        assert!(set_path(&mut state, "data.items.18446744073709551615", json!(1)).is_err());
        assert!(set_path(&mut state, "data.items.00.title", json!("x")).is_err());
        assert!(set_path(&mut state, "data.items.+0.title", json!("x")).is_err());
        // A text key turns a list into a map keyed by position.
        set_path(&mut state, "data.items.x", json!(true)).unwrap();
        assert_eq!(state["data"]["items"], json!({ "0": { "title": "a" }, "x": true }));
    }
}
