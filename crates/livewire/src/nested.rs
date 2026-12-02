//! Components inside components.
//!
//! A parent renders a child with [`Context::child`]. The first time, the child is mounted and
//! its HTML goes into the parent's. On later renders the parent only leaves a stub element with
//! the child's id: the browser keeps the child it has, and the child's own requests keep it up
//! to date. The parent's snapshot remembers each child's key, root tag and id.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use laravel::view::Html;
use laravel::{Result, abort_with};
use serde_json::{Map, Value, json};

use crate::component::{AnyComponent, BoxFuture, Component, Context};
use crate::{Livewire, Mount, escape};

tokio::task_local! {
    /// What parents have passed to children they rendered as stubs in this HTTP request, by
    /// child id, for children with reactive properties to pick up when their turn comes.
    static PASSED: Arc<Mutex<HashMap<String, Map<String, Value>>>>;
}

tokio::task_local! {
    /// Set while a test wants lazy components mounted in full.
    static EAGER: bool;
}

/// Runs `future` with lazy and deferred loading switched off.
pub(crate) async fn eagerly<F: Future>(future: F) -> F::Output {
    EAGER.scope(true, future).await
}

pub(crate) fn eager() -> bool {
    EAGER.try_with(|eager| *eager).unwrap_or(false)
}

/// Runs the handling of one HTTP request, in which parents can pass state to children.
pub(crate) async fn request<F: Future>(future: F) -> F::Output {
    PASSED.scope(Arc::default(), future).await
}

/// What a parent passed to the child with this id in the current request, if anything.
pub(crate) fn passed_to(id: &str) -> Option<Map<String, Value>> {
    PASSED.try_with(|passed| passed.lock().unwrap_or_else(PoisonError::into_inner).get(id).cloned()).ok().flatten()
}

/// The children of the component being rendered.
pub(crate) struct Nested<'a> {
    pub(crate) livewire: &'a Livewire,
    /// The children the snapshot remembers: key → `[tag, id]`.
    pub(crate) previous: Map<String, Value>,
    /// The children rendered so far in this render.
    pub(crate) rendered: Mutex<Map<String, Value>>,
}

impl<'a> Nested<'a> {
    pub(crate) fn new(livewire: &'a Livewire, memo: Option<&Map<String, Value>>) -> Self {
        let previous = memo.and_then(|memo| memo.get("children")).and_then(Value::as_object).cloned().unwrap_or_default();

        Self { livewire, previous, rendered: Mutex::new(Map::new()) }
    }

    /// The children for the snapshot after this request. A render that was skipped rendered no
    /// children, so the ones the browser has are kept.
    pub(crate) fn for_memo(self, rendered: bool) -> Value {
        let children = if rendered { self.rendered.into_inner().unwrap_or_else(PoisonError::into_inner) } else { self.previous };

        // Like PHP, an empty map is written as an empty list.
        if children.is_empty() { json!([]) } else { Value::Object(children) }
    }
}

impl std::fmt::Debug for Nested<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Nested").field("previous", &self.previous).finish_non_exhaustive()
    }
}

/// How a child loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Loading {
    Now,
    /// When it scrolls into view.
    Lazy,
    /// Right after the page has loaded.
    Deferred,
}

impl Context<'_> {
    /// Renders a child component. `key` tells the children of this component apart; in a loop,
    /// build it from the item's id.
    ///
    /// # Errors
    ///
    /// Fails when the child fails to mount, or when the snapshot's record of the child is not
    /// what this server wrote.
    pub fn child<C: Component>(&self, key: &str, component: C) -> BoxFuture<'_, Result<Html>> {
        self.child_with(key, component, Loading::Now, None)
    }

    /// Renders a child whose modelable property is bound to `property` of this component, as
    /// `<livewire:child wire:model="property" />` does.
    pub fn child_model<C: Component>(&self, key: &str, component: C, property: &str) -> BoxFuture<'_, Result<Html>> {
        self.child_with(key, component, Loading::Now, Some((property.to_owned(), "wire:model".to_owned())))
    }

    /// As [`child_model`](Self::child_model), with a directive of your choice, such as
    /// `wire:model.live`.
    pub fn child_model_with<C: Component>(&self, key: &str, component: C, property: &str, directive: &str) -> BoxFuture<'_, Result<Html>> {
        self.child_with(key, component, Loading::Now, Some((property.to_owned(), directive.to_owned())))
    }

    /// Renders a child that loads when it scrolls into view. Until then the page shows its
    /// `placeholder`.
    pub fn lazy_child<C: Component>(&self, key: &str, component: C) -> BoxFuture<'_, Result<Html>> {
        self.child_with(key, component, Loading::Lazy, None)
    }

    /// Renders a child that loads right after the page has.
    pub fn deferred_child<C: Component>(&self, key: &str, component: C) -> BoxFuture<'_, Result<Html>> {
        self.child_with(key, component, Loading::Deferred, None)
    }

    fn child_with<C: Component>(
        &self,
        key: &str,
        component: C,
        loading: Loading,
        model: Option<(String, String)>,
    ) -> BoxFuture<'_, Result<Html>> {
        let key = key.to_owned();

        // Boxed because a component may render itself as a child.
        Box::pin(async move {
            let nested = self.nested.ok_or_else(|| abort_with(500, "This render can't have child components."))?;

            if let Some(child) = nested.previous.get(&key) {
                let (tag, id) = known_child(child)?;
                if let Ok(passed) = PASSED.try_with(Arc::clone) {
                    let state = AnyComponent::state(&component)?;
                    passed.lock().unwrap_or_else(PoisonError::into_inner).insert(id.to_owned(), state);
                }
                nested.rendered.lock().unwrap_or_else(PoisonError::into_inner).insert(key.clone(), child.clone());

                return Ok(Html::raw(format!(
                    r#"<{tag} wire:id="{id}" wire:name="{}" wire:key="{}"></{tag}>"#,
                    escape(C::NAME),
                    escape(&key)
                )));
            }

            let options = Mount { key: Some(key.clone()), model, ..Mount::loading(loading) };
            let mounted = nested.livewire.mount(component, options).await?;
            let tag = root_tag(&mounted.html).unwrap_or("div").to_owned();
            let child = json!([tag, mounted.snapshot.id()]);
            nested.rendered.lock().unwrap_or_else(PoisonError::into_inner).insert(key, child);

            Ok(Html::raw(mounted.html))
        })
    }
}

/// A child's tag and id from the parent's snapshot, refused unless they are what this server
/// could have written: the stub is built from them, so anything else would be injected markup.
fn known_child(child: &Value) -> Result<(&str, &str)> {
    let (Some(tag), Some(id)) = (child.get(0).and_then(Value::as_str), child.get(1).and_then(Value::as_str)) else {
        return Err(abort_with(419, "Invalid Livewire child component record."));
    };
    let valid_tag = tag.starts_with(|first: char| first.is_ascii_alphabetic())
        && tag.chars().all(|character| character.is_ascii_alphanumeric() || character == '-');
    if !valid_tag {
        return Err(abort_with(
            419,
            "Invalid Livewire child tag name. Tag names must only contain letters, numbers, and hyphens.",
        ));
    }
    let valid_id = !id.is_empty() && id.chars().all(|character| character.is_ascii_alphanumeric() || character == '-');
    if !valid_id {
        return Err(abort_with(419, "Invalid Livewire child component ID format."));
    }

    Ok((tag, id))
}

/// The tag name of the root element of a component's HTML.
pub(crate) fn root_tag(html: &str) -> Option<&str> {
    let start = html.find('<')? + 1;
    let length = html[start..].chars().take_while(|character| character.is_ascii_alphanumeric() || *character == '-').count();

    (length > 0).then(|| &html[start..start + length])
}
