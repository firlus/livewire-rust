//! What a request can change besides the component's own properties.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Map, Value, json};

use crate::component::{Errors, ValidationFailed};

tokio::task_local! {
    static CURRENT: Effects;
}

/// The effects of the request being handled: validation errors, browser events, a redirect,
/// custom effects, and whether to render.
///
/// Methods get it as an argument (`effects: &mut Effects`); hooks and code they call can reach
/// the same one with [`effects`]. Clones share one set of effects.
///
/// The error bag travels with the component between requests, as in Livewire: errors stay until
/// something clears or replaces them.
#[derive(Debug, Clone, Default)]
pub struct Effects {
    id: Arc<str>,
    inner: Arc<Mutex<Inner>>,
}

#[derive(Debug, Default)]
pub(crate) struct Inner {
    pub(crate) errors: Errors,
    pub(crate) dispatches: Vec<Value>,
    pub(crate) extra: Map<String, Value>,
    pub(crate) skip_render: bool,
    /// HTML to send in place of a render that was skipped.
    pub(crate) replacement: Option<String>,
    /// Whether a redirect still renders the component, from the configuration.
    pub(crate) render_on_redirect: bool,
    /// The names of the rules each property broke in this request's validation.
    pub(crate) failed_rules: BTreeMap<String, Vec<String>>,
}

/// The effects of the request being handled. Outside a Livewire request it returns effects that
/// go nowhere.
pub fn effects() -> Effects {
    CURRENT.try_with(Effects::clone).unwrap_or_default()
}

impl Effects {
    pub(crate) fn new(id: &str, errors: Errors) -> Self {
        Self { id: id.into(), inner: Arc::new(Mutex::new(Inner { errors, ..Inner::default() })) }
    }

    /// Runs `future` with these effects as the current ones.
    pub(crate) async fn scope<F: Future>(&self, future: F) -> F::Output {
        CURRENT.scope(self.clone(), future).await
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The component's id on the page.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Sends a browser event with the response. PHP: `$this->dispatch('name', key: value)`.
    pub fn dispatch(&self, name: &str, params: Value) {
        self.lock().dispatches.push(json!({ "name": name, "params": params }));
    }

    /// Sends a browser event only this component hears. PHP: `$this->dispatch(...)->self()`.
    pub fn dispatch_self(&self, name: &str, params: Value) {
        self.lock().dispatches.push(json!({ "name": name, "params": params, "self": true }));
    }

    /// Sends a browser event only components called `component` hear.
    /// PHP: `$this->dispatch(...)->to(Component::class)`.
    pub fn dispatch_to(&self, component: &str, name: &str, params: Value) {
        self.lock().dispatches.push(json!({ "name": name, "params": params, "component": component }));
    }

    /// Sends the browser to another URL after this request, without rendering the component
    /// again. PHP: `$this->redirect($url)`.
    pub fn redirect(&self, url: impl Into<String>) {
        let mut inner = self.lock();
        inner.extra.insert("redirect".to_owned(), Value::String(url.into()));
        inner.extra.remove("redirectUsingNavigate");
        if !inner.render_on_redirect {
            inner.skip_render = true;
        }
    }

    /// As [`redirect`](Self::redirect), but the browser swaps the page in place when the site
    /// uses `wire:navigate`. PHP: `$this->redirect($url, navigate: true)`.
    pub fn redirect_navigate(&self, url: impl Into<String>) {
        self.redirect(url);
        self.lock().extra.insert("redirectUsingNavigate".to_owned(), Value::Bool(true));
    }

    /// Redirects to the page the user wanted before they were sent to log in, or to `default`.
    /// PHP: `$this->redirectIntended($default)`.
    pub fn redirect_intended(&self, default: impl Into<String>) {
        let intended = crate::session().and_then(|session| session.pull::<String>("url.intended"));
        self.redirect(intended.unwrap_or_else(|| default.into()));
    }

    /// Redirects to the page of a full-page component registered with
    /// [`LivewireServiceProvider::page`](crate::LivewireServiceProvider::page).
    ///
    /// # Errors
    ///
    /// Fails when the component has no page, or its route needs parameters.
    pub fn redirect_to<C: crate::Component>(&self) -> laravel::Result<()> {
        self.redirect(crate::page_url::<C>()?);
        Ok(())
    }

    /// As [`redirect_to`](Self::redirect_to), without a full page load.
    pub fn redirect_to_navigate<C: crate::Component>(&self) -> laravel::Result<()> {
        self.redirect_navigate(crate::page_url::<C>()?);
        Ok(())
    }

    /// The URL a method asked to redirect to, if any.
    pub fn redirect_url(&self) -> Option<String> {
        self.lock().extra.get("redirect").and_then(Value::as_str).map(str::to_owned)
    }

    /// Answers without the component's HTML, so the browser keeps what it has. Use it when the
    /// response updates the page another way, such as through a custom effect.
    pub fn skip_render(&self) {
        self.lock().skip_render = true;
    }

    /// Skips rendering but sends `html` as the component's HTML. It needs the same single root
    /// element a render has. PHP: `$this->skipRender($html)`.
    pub fn skip_render_with(&self, html: impl Into<String>) {
        let mut inner = self.lock();
        inner.skip_render = true;
        inner.replacement = Some(html.into());
    }

    /// Adds an effect of your own to the response, for JavaScript that hooks into Livewire's
    /// commits. Setting the same name again replaces the value.
    pub fn set(&self, name: &str, value: Value) {
        self.lock().extra.insert(name.to_owned(), value);
    }

    /// The validation errors the component holds, by property path.
    pub fn errors(&self) -> Errors {
        self.lock().errors.clone()
    }

    /// Adds a message for a property path. PHP: `$this->addError('field', 'message')`.
    pub fn add_error(&self, path: &str, message: impl Into<String>) {
        self.lock().errors.entry(path.to_owned()).or_default().push(message.into());
    }

    pub(crate) fn set_failed_rules(&self, failed: BTreeMap<String, Vec<String>>) {
        self.lock().failed_rules = failed;
    }

    /// Removes the errors of the given property paths, or all of them when given none.
    /// PHP: `$this->resetErrorBag()` / `resetValidation()`.
    pub fn clear_errors<'a>(&self, paths: impl IntoIterator<Item = &'a str>) {
        let mut paths = paths.into_iter().peekable();
        let mut inner = self.lock();
        if paths.peek().is_none() {
            inner.errors.clear();
        }
        for path in paths {
            inner.errors.remove(path);
        }
    }

    /// Records validation errors and returns the error to end the method with. The request
    /// still succeeds: the component re-renders with the errors, and later calls are skipped.
    pub fn invalid(&self, errors: Errors) -> laravel::Error {
        self.lock().errors.extend(errors);
        laravel::Error::new(422, ValidationFailed)
    }
}
