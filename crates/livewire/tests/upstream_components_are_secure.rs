//! Translated from upstream `src/Tests/ComponentsAreSecureUnitTest.php`.
//!
//! Upstream swaps a tampered snapshot into its test harness. `Testable` keeps its snapshot to
//! itself, so the three tampering tests post to the update endpoint as a browser would, with
//! a snapshot taken from a rendered page. That is why this file builds its own application
//! instead of using `common::create`: the components must be registered and on a page.

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::LivewireServiceProvider;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// PHP: `SecurityTargetStub`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SecurityTargetStub {
    public_property: String,
    #[serde(skip)]
    #[allow(dead_code)]
    protected_property: String,
}

impl Default for SecurityTargetStub {
    fn default() -> Self {
        Self { public_property: "foo".to_owned(), protected_property: "bar".to_owned() }
    }
}

#[livewire::component(name = "security-target")]
impl SecurityTargetStub {
    pub fn public_method(&mut self) {}

    #[allow(dead_code)]
    fn protected_method(&mut self) {}

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `UnsafeComponentStub`.
#[derive(Default, Serialize, Deserialize)]
struct UnsafeComponentStub {}

#[livewire::component(name = "unsafe")]
impl UnsafeComponentStub {
    pub fn some_method(&mut self) {
        panic!("Should not be able to access me!");
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `LifecycleMethodStub`.
#[derive(Serialize, Deserialize)]
struct LifecycleMethodStub {
    name: String,
}

impl Default for LifecycleMethodStub {
    fn default() -> Self {
        Self { name: "foo".to_owned() }
    }
}

#[livewire::component(name = "lifecycle-target")]
impl LifecycleMethodStub {
    pub fn mount(&mut self) {}

    pub fn boot(&mut self) {}

    pub fn booted(&mut self) {}

    pub fn hydrate(&mut self) {}

    pub fn dehydrate(&mut self) {}

    pub fn updating_name(&mut self) {}

    pub fn updated_name(&mut self) {}

    pub fn rendering(&mut self) {}

    pub fn rendered(&mut self) {}

    pub fn exception(&mut self, _error: &laravel::Error) -> bool {
        false
    }

    pub fn hydrate_property_name(&mut self) {}

    pub fn mount_action(&mut self) {}

    pub fn save_data(&mut self) {}

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(
                LivewireServiceProvider::new()
                    .component::<SecurityTargetStub>()
                    .component::<UnsafeComponentStub>()
                    .component::<LifecycleMethodStub>(),
            );
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/security-target", async || -> Result<Html> {
                    let component = livewire::mount(SecurityTargetStub::default()).await?;

                    Ok(Html::raw(format!("<!DOCTYPE html><html><body>{component}</body></html>")))
                });
            });
        })
        .create()
}

/// The snapshot of the `security-target` on its page, as the browser holds it.
async fn snapshot_from_page(app: &Application) -> Value {
    let page = app.get("/security-target").await;
    page.assert_ok();
    let page = page.text();

    let start = page.find("wire:snapshot=\"").expect("the page should hold a snapshot") + "wire:snapshot=\"".len();
    let end = start + page[start..].find('"').unwrap();
    let snapshot =
        page[start..end].replace("&quot;", "\"").replace("&#039;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");

    serde_json::from_str(&snapshot).expect("the snapshot should be JSON")
}

/// Posts a snapshot with one method call to the update endpoint and returns the status.
async fn post(app: &Application, snapshot: &Value, method: &str) -> u16 {
    app.post("/livewire/update").header("X-Livewire", "true")
        .json(json!({
            "components": [{
                "snapshot": snapshot.to_string(),
                "updates": {},
                "calls": [{ "method": method, "params": [], "metadata": {} }],
            }],
        }))
        .await
        .status()
        .as_u16()
}

/// PHP: `expectException(MethodNotFoundException::class)` and
/// `expectException(DirectlyCallingLifecycleHooksNotAllowedException::class)`. Both are the
/// same error here: the component has no method of that name the browser may call.
async fn assert_not_callable<C: livewire::Component + Default>(method: &str) -> Result<()> {
    let Err(error) = livewire(C::default()).await?.call(method, []).await else {
        panic!("`{method}` should not be callable");
    };

    assert_eq!(error.status().as_u16(), 404, "{error}");
    assert!(error.to_string().contains(&format!("no callable method `{method}`")), "{error}");

    Ok(())
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_throws_method_not_found_exception_when_action_missing
#[laravel::test(app = create)]
async fn throws_method_not_found_exception_when_action_missing(_app: Application) -> Result<()> {
    assert_not_callable::<SecurityTargetStub>("missingMethod").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_can_only_call_methods_defined_by_user
#[laravel::test(app = create)]
async fn can_only_call_methods_defined_by_user(_app: Application) -> Result<()> {
    // Upstream: "redirect" is a public method of the base `Component` class. Here it is a
    // method of `Effects`; `render` and `call` are the methods every `Component` has.
    for method in ["redirect", "render", "call", "protectedMethod", "protected_method", "public_method"] {
        assert_not_callable::<SecurityTargetStub>(method).await?;
    }

    Ok(())
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_can_only_set_public_properties
#[laravel::test(app = create)]
async fn can_only_set_public_properties(_app: Application) -> Result<()> {
    for property in ["protectedProperty", "protected_property"] {
        let Err(error) = livewire(SecurityTargetStub::default()).await?.set(property, "baz").await else {
            panic!("`{property}` should not be settable");
        };
        assert_eq!(error.status().as_u16(), 422, "{error}");

        let Err(error) = livewire(SecurityTargetStub::default()).await?.call("$set", [json!(property), json!("baz")]).await else {
            panic!("`{property}` should not be settable through `$set`");
        };
        assert_eq!(error.status().as_u16(), 422, "{error}");
    }

    Ok(())
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_data_cannot_be_tampered_with_on_frontend
#[laravel::test(app = create)]
async fn data_cannot_be_tampered_with_on_frontend(app: Application) {
    let mut snapshot = snapshot_from_page(&app).await;
    assert_eq!(post(&app, &snapshot, "$refresh").await, 200);

    assert_eq!(snapshot["data"]["publicProperty"], "foo");
    snapshot["data"]["publicProperty"] = json!("different-property");

    assert_eq!(post(&app, &snapshot, "$refresh").await, 419);
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_id_cannot_be_tampered_with_on_frontend
#[laravel::test(app = create)]
async fn id_cannot_be_tampered_with_on_frontend(app: Application) {
    let mut snapshot = snapshot_from_page(&app).await;

    assert!(snapshot["memo"]["id"].is_string());
    snapshot["memo"]["id"] = json!("different-id");

    assert_eq!(post(&app, &snapshot, "$refresh").await, 419);
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_component_name_cannot_be_tampered_with_on_frontend
#[laravel::test(app = create)]
async fn component_name_cannot_be_tampered_with_on_frontend(app: Application) {
    let mut snapshot = snapshot_from_page(&app).await;

    // Hijack the "safe" component, with "unsafe".
    assert_eq!(snapshot["memo"]["name"], "security-target");
    snapshot["memo"]["name"] = json!("unsafe");

    // If the hijack worked, `someMethod` panics and the answer is a 500.
    assert_eq!(post(&app, &snapshot, "someMethod").await, 419);
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_cannot_call_mount_from_frontend
#[laravel::test(app = create)]
async fn cannot_call_mount_from_frontend(_app: Application) -> Result<()> {
    assert_not_callable::<LifecycleMethodStub>("mount").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_cannot_call_boot_from_frontend
#[laravel::test(app = create)]
async fn cannot_call_boot_from_frontend(_app: Application) -> Result<()> {
    assert_not_callable::<LifecycleMethodStub>("boot").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_cannot_call_booted_from_frontend
#[laravel::test(app = create)]
async fn cannot_call_booted_from_frontend(_app: Application) -> Result<()> {
    assert_not_callable::<LifecycleMethodStub>("booted").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_cannot_call_hydrate_from_frontend
#[laravel::test(app = create)]
async fn cannot_call_hydrate_from_frontend(_app: Application) -> Result<()> {
    assert_not_callable::<LifecycleMethodStub>("hydrate").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_cannot_call_dehydrate_from_frontend
#[laravel::test(app = create)]
async fn cannot_call_dehydrate_from_frontend(_app: Application) -> Result<()> {
    assert_not_callable::<LifecycleMethodStub>("dehydrate").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_cannot_call_updating_hook_from_frontend
#[laravel::test(app = create)]
async fn cannot_call_updating_hook_from_frontend(_app: Application) -> Result<()> {
    assert_not_callable::<LifecycleMethodStub>("updatingName").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_cannot_call_updated_hook_from_frontend
#[laravel::test(app = create)]
async fn cannot_call_updated_hook_from_frontend(_app: Application) -> Result<()> {
    assert_not_callable::<LifecycleMethodStub>("updatedName").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_cannot_call_rendering_from_frontend
#[laravel::test(app = create)]
async fn cannot_call_rendering_from_frontend(_app: Application) -> Result<()> {
    assert_not_callable::<LifecycleMethodStub>("rendering").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_cannot_call_rendered_from_frontend
#[laravel::test(app = create)]
async fn cannot_call_rendered_from_frontend(_app: Application) -> Result<()> {
    assert_not_callable::<LifecycleMethodStub>("rendered").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_cannot_call_exception_from_frontend
#[laravel::test(app = create)]
async fn cannot_call_exception_from_frontend(_app: Application) -> Result<()> {
    assert_not_callable::<LifecycleMethodStub>("exception").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_cannot_call_hydrate_property_variant_from_frontend
#[laravel::test(app = create)]
async fn cannot_call_hydrate_property_variant_from_frontend(_app: Application) -> Result<()> {
    assert_not_callable::<LifecycleMethodStub>("hydratePropertyName").await
}

// upstream: src/Tests/ComponentsAreSecureUnitTest.php :: test_can_call_methods_that_share_lifecycle_prefix_but_are_not_lifecycle_hooks
#[laravel::test(app = create)]
async fn can_call_methods_that_share_lifecycle_prefix_but_are_not_lifecycle_hooks(_app: Application) -> Result<()> {
    // `mountAction` is a regular user method, not a lifecycle hook.
    // It should not be blocked despite starting with "mount".
    livewire(LifecycleMethodStub::default()).await?.call("mountAction", []).await?.call("saveData", []).await?;

    Ok(())
}
