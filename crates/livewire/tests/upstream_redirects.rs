//! Translated from upstream `src/Features/SupportRedirects/UnitTest.php`.

mod common;

use laravel::Result;
use laravel::http::Redirect;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::{SeesLivewire, test as livewire};
use livewire::{Effects, LivewireConfig, LivewireServiceProvider};
use serde::{Deserialize, Serialize};

use crate::common::create;

/// PHP: `TriggersRedirectStub`, without the methods that use named routes, controller actions
/// and the redirector's session flash. PHP's `redirect('foo')` roots the path at the
/// application's URL, and so does a `Redirect` a method returns here.
#[derive(Default, Serialize, Deserialize)]
struct TriggersRedirectStub {}

#[livewire::component(name = "triggers-redirect-stub")]
impl TriggersRedirectStub {
    pub fn trigger_redirect(&mut self, effects: &mut Effects) {
        effects.redirect("/local");
    }

    /// PHP: `$this->redirectIntended()`, whose default is `/`.
    pub fn trigger_redirect_intended(&mut self, effects: &mut Effects) {
        effects.redirect_intended("/");
    }

    /// PHP: `redirect('foo')`.
    pub fn trigger_redirect_helper(&mut self) -> Redirect {
        Redirect::to("foo")
    }

    /// PHP: `redirect('foo')` with the return type `RedirectResponse`.
    pub fn trigger_typed_redirect_response(&mut self) -> Redirect {
        Redirect::to("foo")
    }

    /// PHP: `Redirect::to('foo')`.
    pub fn trigger_redirect_facade_using_to(&mut self) -> Redirect {
        Redirect::to("foo")
    }

    /// PHP: `redirect()->away('foo')`. Livewire's redirector sends `away` through `to`, so the
    /// path is rooted like any other; there is one way to build a `Redirect` to a location here.
    pub fn trigger_redirect_helper_using_away(&mut self) -> Redirect {
        Redirect::to("foo")
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous components that call `$this->redirect(TriggersRedirectStub::class)`,
/// with and without `navigate: true`.
#[derive(Default, Serialize, Deserialize)]
struct RedirectsToComponent {}

#[livewire::component(name = "redirects-to-component")]
impl RedirectsToComponent {
    pub fn trigger_redirect(&mut self, effects: &mut Effects) -> Result<()> {
        effects.redirect_to::<TriggersRedirectStub>()
    }

    pub fn trigger_redirect_navigate(&mut self, effects: &mut Effects) -> Result<()> {
        effects.redirect_to_navigate::<TriggersRedirectStub>()
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `SkipsRenderOnRedirect`.
#[derive(Default, Serialize, Deserialize)]
struct SkipsRenderOnRedirect {}

#[livewire::component]
impl SkipsRenderOnRedirect {
    pub fn trigger_redirect(&mut self, effects: &mut Effects) {
        effects.redirect("/local");
    }

    fn render(&self) -> Html {
        Html::raw("<div>\n    Render has run\n</div>")
    }
}

/// PHP: `RenderOnRedirectWithSkipRenderMethod`.
#[derive(Default, Serialize, Deserialize)]
struct RenderOnRedirectWithSkipRenderMethod {}

#[livewire::component(name = "render-on-redirect-with-skip-render-method")]
impl RenderOnRedirectWithSkipRenderMethod {
    pub fn trigger_redirect(&mut self, effects: &mut Effects) {
        effects.skip_render();
        effects.redirect("/local");
    }

    fn render(&self) -> Html {
        Html::raw("<div>\n    Render has run\n</div>")
    }
}

/// PHP: `config()->set('livewire.render_on_redirect', true)`.
fn render_on_redirect() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new());
        })
        .with_config(|config, _| config.section_mut::<LivewireConfig>().render_on_redirect = true)
        .create()
}

/// PHP: `Route::get('/test', TriggersRedirectStub::class)`.
fn with_page_at_test() -> Application {
    with_page("/test")
}

/// PHP: `Route::livewire('/dashboard', TriggersRedirectStub::class)`.
fn with_page_at_dashboard() -> Application {
    with_page("/dashboard")
}

/// PHP: `Route::livewire('/posts/{post}', TriggersRedirectStub::class)`.
fn with_parameterized_page() -> Application {
    with_page("/posts/{post}")
}

fn with_page(path: &'static str) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(move |providers| {
            providers.add(LivewireServiceProvider::new().page::<TriggersRedirectStub>(path));
        })
        .create()
}

/// An application with a page that remembers `http://localhost/foo` as the intended URL and
/// renders `TriggersRedirectStub`. PHP puts the URL into the session in the test itself, which
/// shares its session with the component; the harness here has no session, so the test goes
/// over HTTP.
fn with_intended_url() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<TriggersRedirectStub>());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/page", async || -> Result<Html> {
                    // PHP: `session()->put('url.intended', route('foo'))`.
                    livewire::session().expect("the web group has a session").put("url.intended", "http://localhost/foo");

                    livewire::mount(TriggersRedirectStub::default()).await
                });
            });
        })
        .create()
}

/// An application whose pages flash `foo` to the session and then render the component once
/// (`/one`) or twice (`/two`). PHP flashes in the test itself, which shares its session with
/// the component; the harness here has no session, so these tests go over HTTP.
fn with_flashing_pages() -> Application {
    async fn page(components: usize) -> Result<Html> {
        livewire::session().expect("the web group has a session").flash("foo", "bar");

        let mut body = String::new();
        for _ in 0..components {
            body.push_str(&livewire::mount(RenderOnRedirectWithSkipRenderMethod::default()).await?.to_string());
        }

        Ok(Html::raw(format!("<!DOCTYPE html><html><body>{body}</body></html>")))
    }

    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<RenderOnRedirectWithSkipRenderMethod>());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/one", async || page(1).await);
                route.get("/two", async || page(2).await);
            });
        })
        .create()
}

/// The `wire:snapshot` attribute of the first component in a page, unescaped.
fn snapshot_in(page: &str) -> String {
    let start = page.find("wire:snapshot=\"").expect("the page should hold a snapshot") + "wire:snapshot=\"".len();
    let end = start + page[start..].find('"').expect("the attribute should end");

    page[start..end].replace("&quot;", "\"").replace("&#039;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// The body of the update request for `$refresh` on the first component of a page.
fn refresh_of(page: &str) -> serde_json::Value {
    json!({ "components": [{ "snapshot": snapshot_in(page), "updates": {}, "calls": [{ "method": "$refresh", "params": [], "metadata": {} }] }] })
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_standard_redirect
#[laravel::test(app = create)]
async fn standard_redirect(_app: Application) -> Result<()> {
    let component = livewire(TriggersRedirectStub::default()).await?.call("triggerRedirect", []).await?;

    assert_eq!(component.effects()["redirect"], "/local");

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_intended_redirect
#[laravel::test(app = with_intended_url)]
async fn intended_redirect(app: Application) {
    let page = app.get("/page").await;
    page.assert_ok().assert_session_has("url.intended", "http://localhost/foo");

    let call = |snapshot: String| {
        json!({ "components": [{ "snapshot": snapshot, "updates": {}, "calls": [{ "method": "triggerRedirectIntended", "params": [], "metadata": {} }] }] })
    };
    let response =
        app.post(livewire::UPDATE_URI).header("X-Livewire", "true").with_cookies_from(&page).json(call(snapshot_in(&page.text()))).await;

    response.assert_ok();
    assert_eq!(response.json()["components"][0]["effects"]["redirect"], "http://localhost/foo");

    // The intended URL is used once; without one the redirect goes to the default.
    response.assert_session_missing("url.intended");
    let again = app
        .post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .with_cookies_from(&response)
        .json(call(response.json()["components"][0]["snapshot"].as_str().unwrap().to_owned()))
        .await;
    again.assert_ok();
    assert_eq!(again.json()["components"][0]["effects"]["redirect"], "/");
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_can_redirect_to_other_component_from_redirect_method
#[laravel::test(app = with_page_at_test)]
async fn can_redirect_to_other_component_from_redirect_method(app: Application) -> Result<()> {
    let component = livewire(RedirectsToComponent::default()).await?.call("triggerRedirect", []).await?.assert_redirect_to("/test");

    assert!(component.effects().get("redirectUsingNavigate").is_none());

    // The path is the component's page.
    app.get("/test").await.assert_ok().assert_see_livewire("triggers-redirect-stub");

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_can_redirect_to_component_registered_with_route_livewire_macro
#[laravel::test(app = with_page_at_dashboard)]
async fn can_redirect_to_component_registered_with_route_livewire_macro(app: Application) -> Result<()> {
    let component =
        livewire(RedirectsToComponent::default()).await?.call("triggerRedirectNavigate", []).await?.assert_redirect_to("/dashboard");

    assert_eq!(component.effects()["redirectUsingNavigate"], true);

    app.get("/dashboard").await.assert_ok().assert_see_livewire("triggers-redirect-stub");

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_redirect_helper
#[laravel::test(app = create)]
async fn redirect_helper(_app: Application) -> Result<()> {
    let component = livewire(TriggersRedirectStub::default()).await?.call("triggerRedirectHelper", []).await?;

    // PHP: `url('foo')`.
    assert_eq!(laravel::config().app.url, "http://localhost");
    assert_eq!(component.effects()["redirect"], "http://localhost/foo");

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_redirect_facade_with_to_method
#[laravel::test(app = create)]
async fn redirect_facade_with_to_method(_app: Application) -> Result<()> {
    let component = livewire(TriggersRedirectStub::default()).await?.call("triggerRedirectFacadeUsingTo", []).await?;

    assert_eq!(component.effects()["redirect"], "http://localhost/foo");

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_redirect_helper_with_away_method
#[laravel::test(app = create)]
async fn redirect_helper_with_away_method(_app: Application) -> Result<()> {
    let component = livewire(TriggersRedirectStub::default()).await?.call("triggerRedirectHelperUsingAway", []).await?;

    // PHP: `route('foo')` for a route registered at `foo`.
    assert_eq!(component.effects()["redirect"], "http://localhost/foo");

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_skip_render_on_redirect_by_default
#[laravel::test(app = create)]
async fn skip_render_on_redirect_by_default(_app: Application) -> Result<()> {
    let component = livewire(SkipsRenderOnRedirect::default()).await?.call("triggerRedirect", []).await?;

    assert_eq!(component.effects()["redirect"], "/local");
    assert!(component.effects().get("html").is_none());

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_dont_skip_render_on_redirect_if_config_set
#[laravel::test(app = render_on_redirect)]
async fn dont_skip_render_on_redirect_if_config_set(_app: Application) -> Result<()> {
    let component = livewire(SkipsRenderOnRedirect::default()).await?.call("triggerRedirect", []).await?;

    assert_eq!(component.effects()["redirect"], "/local");
    assert!(component.effects()["html"].as_str().is_some_and(|html| html.contains("Render has run")));
    assert!(component.html().contains("Render has run"));

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_manually_override_dont_skip_render_on_redirect_using_skip_render_method
#[laravel::test(app = render_on_redirect)]
async fn manually_override_dont_skip_render_on_redirect_using_skip_render_method(_app: Application) -> Result<()> {
    let component = livewire(RenderOnRedirectWithSkipRenderMethod::default()).await?.call("triggerRedirect", []).await?;

    assert_eq!(component.effects()["redirect"], "/local");
    assert!(component.effects().get("html").is_none());

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_flash_data_is_available_after_render
#[laravel::test(app = with_flashing_pages)]
async fn flash_data_is_available_after_render(app: Application) {
    let page = app.get("/one").await;

    page.assert_ok().assert_see("Render has run").assert_session_has("foo", "bar");
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_flash_data_is_unavailable_after_subsequent_requests
#[laravel::test(app = with_flashing_pages)]
async fn flash_data_is_unavailable_after_subsequent_requests(app: Application) {
    let page = app.get("/one").await;
    page.assert_ok().assert_session_has("foo", "bar");

    let refreshed =
        app.post(livewire::UPDATE_URI).header("X-Livewire", "true").with_cookies_from(&page).json(refresh_of(&page.text())).await;

    refreshed.assert_ok().assert_session_missing("foo");
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_flash_data_is_available_after_render_of_multiple_components
#[laravel::test(app = with_flashing_pages)]
async fn flash_data_is_available_after_render_of_multiple_components(app: Application) {
    let page = app.get("/two").await;
    assert_eq!(page.text().matches("wire:snapshot=").count(), 2);
    page.assert_ok().assert_session_has("foo", "bar");

    let refreshed =
        app.post(livewire::UPDATE_URI).header("X-Livewire", "true").with_cookies_from(&page).json(refresh_of(&page.text())).await;

    refreshed.assert_ok().assert_session_missing("foo");
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_redirect_helper_preserves_redirect_effects
#[laravel::test(app = create)]
async fn redirect_helper_preserves_redirect_effects(_app: Application) -> Result<()> {
    livewire(TriggersRedirectStub::default()).await?.call("triggerRedirectHelper", []).await?.assert_redirect_to("/foo");

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_typed_redirect_response_return_does_not_throw
#[laravel::test(app = create)]
async fn typed_redirect_response_return_does_not_throw(_app: Application) -> Result<()> {
    livewire(TriggersRedirectStub::default()).await?.call("triggerTypedRedirectResponse", []).await?.assert_redirect_to("/foo");

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_redirect_response_is_not_included_in_returns
#[laravel::test(app = create)]
async fn redirect_response_is_not_included_in_returns(_app: Application) -> Result<()> {
    let component = livewire(TriggersRedirectStub::default()).await?.call("triggerRedirectHelper", []).await?;

    assert!(component.effects()["returns"][0].is_null());
    assert_eq!(component.effects()["returns"].as_array().map(Vec::len), Some(1));

    Ok(())
}

// upstream: src/Features/SupportRedirects/UnitTest.php :: test_redirect_to_component_with_parameterized_livewire_route_throws_missing_parameter_exception
#[laravel::test(app = with_parameterized_page)]
async fn redirect_to_component_with_parameterized_livewire_route_throws_missing_parameter_exception(_app: Application) -> Result<()> {
    let error = livewire(RedirectsToComponent::default()).await?.call("triggerRedirect", []).await.err().expect("the redirect should fail");

    // PHP: `UrlGenerationException`.
    assert!(error.is::<livewire::MissingRouteParameters>(), "{error}");

    Ok(())
}
