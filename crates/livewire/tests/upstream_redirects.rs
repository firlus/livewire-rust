//! Translated from upstream `src/Features/SupportRedirects/UnitTest.php`.

mod common;

use laravel::Result;
use laravel::http::Redirect;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use livewire::{Effects, LivewireConfig, LivewireServiceProvider};
use serde::{Deserialize, Serialize};

use crate::common::create;

/// PHP: `TriggersRedirectStub`, without the methods that use named routes, controller actions
/// and the intended URL. PHP's `redirect('foo')` roots the path at the application's URL; a
/// `Redirect` here goes where it is told, so the methods return `Redirect::to("/foo")`.
#[derive(Default, Serialize, Deserialize)]
struct TriggersRedirectStub {}

#[livewire::component]
impl TriggersRedirectStub {
    pub fn trigger_redirect(&mut self, effects: &mut Effects) {
        effects.redirect("/local");
    }

    pub fn trigger_redirect_helper(&mut self) -> Redirect {
        Redirect::to("/foo")
    }

    pub fn trigger_typed_redirect_response(&mut self) -> Redirect {
        Redirect::to("/foo")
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
