use laravel::foundation::ApplicationBuilder;
use laravel::view::Html;
use laravel::testing::prelude::*;
use livewire::{Component, Context, Effects, Errors, LivewireServiceProvider};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct Counter {
    count: i64,
    history: Vec<i64>,
}

impl Component for Counter {
    const NAME: &'static str = "counter";
    const LOCKED: &'static [&'static str] = &["history"];

    async fn render(&self, context: &Context<'_>) -> laravel::Result<Html> {
        Ok(Html::raw(format!(
            r#"<div><button wire:click="increment">+</button><span>Count: {}</span><em>{}</em></div>"#,
            self.count,
            context.errors().get("count").map(|messages| messages.join(" ")).unwrap_or_default()
        )))
    }

    async fn call(&mut self, method: &str, params: &[Value], effects: &mut Effects) -> laravel::Result<Value> {
        match method {
            "visit" => {
                let session = livewire::session().expect("the update route has a session");
                let visits = session.get::<i64>("visits").unwrap_or(0) + 1;
                session.put("visits", visits);
                effects.redirect(format!("/visits/{visits}"));
                Ok(json!(visits))
            }
            "announce" => {
                effects.dispatch("counted", json!({ "count": self.count }));
                effects.set("custom", json!({ "id": effects.id() }));
                effects.skip_render();
                Ok(Value::Null)
            }
            "validate" => {
                if self.count < 0 {
                    return Err(effects.invalid(Errors::from([("count".to_owned(), vec!["Too low.".to_owned()])])));
                }
                effects.clear_errors([]);
                Ok(Value::Null)
            }
            "increment" => {
                self.history.push(self.count);
                self.count += params.first().and_then(Value::as_i64).unwrap_or(1);
                Ok(json!(self.count))
            }
            _ => Err(livewire::unknown_method(Self::NAME, method)),
        }
    }
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<Counter>());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/counter", async || -> laravel::Result<Html> {
                    let counter = livewire::mount(Counter::default()).await?;
                    let scripts = livewire::scripts()?;

                    Ok(Html::raw(format!("<!DOCTYPE html><html><body>{counter}{scripts}</body></html>")))
                });
            });
        })
}

fn create() -> Application {
    configure().create()
}

/// The `wire:snapshot` attribute of the first component in a page, unescaped.
fn snapshot_in(page: &str) -> String {
    let start = page.find("wire:snapshot=\"").expect("the page should hold a snapshot") + "wire:snapshot=\"".len();
    let end = start + page[start..].find('"').unwrap();

    page[start..end].replace("&quot;", "\"").replace("&#039;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

#[laravel::test(app = create)]
async fn a_component_mounts_calls_methods_and_keeps_its_state(_app: Application) -> laravel::Result<()> {
    let counter = livewire::testing::test(Counter::default())
        .await?
        .assert_set("count", 0)
        .assert_see("Count: 0")
        .call("increment", [])
        .await?
        .assert_set("count", 1)
        .assert_returned(1)
        .call("increment", [json!(5)])
        .await?
        .assert_set("count", 6)
        .assert_set("history", [0, 1])
        .assert_set("history.1", 1)
        .assert_see("Count: 6")
        .assert_dont_see("Count: 1");

    assert_eq!(counter.instance(), Counter { count: 6, history: vec![0, 1] });

    Ok(())
}

#[laravel::test(app = create)]
async fn properties_can_be_set_and_are_type_checked(_app: Application) -> laravel::Result<()> {
    let counter = livewire::testing::test(Counter::default()).await?.set("count", 41).await?.assert_see("Count: 41");

    assert!(counter.set("count", "not a number").await.is_err());

    Ok(())
}

#[laravel::test(app = create)]
async fn methods_a_component_does_not_expose_cannot_be_called(_app: Application) -> laravel::Result<()> {
    let counter = livewire::testing::test(Counter::default()).await?;

    assert!(counter.call("render", []).await.is_err());

    Ok(())
}

#[laravel::test(app = create)]
async fn the_page_boots_the_client_and_the_endpoint_answers_it(app: Application) {
    let page = app.get("/counter").await;
    page.assert_ok()
        .assert_see_html("wire:name=\"counter\"")
        .assert_see_html("wire:effects=\"{}\"")
        .assert_see_html("<script src=\"/vendor/livewire/livewire.js\"")
        .assert_see_html("data-update-uri=\"/livewire/update\"");

    app.get("/vendor/livewire/livewire.js").await.assert_ok();

    let snapshot = snapshot_in(&page.text());
    let response = app
        .post("/livewire/update")
        .json(json!({
            "components": [{
                "snapshot": snapshot,
                "updates": {},
                "calls": [{ "method": "increment", "params": [], "metadata": {} }],
            }],
        }))
        .await;

    response.assert_ok().assert_json_path("components.0.effects.returns.0", 1);
    let body = response.json();
    assert!(body["components"][0]["effects"]["html"].as_str().unwrap().contains("Count: 1"));
    assert!(body["components"][0]["snapshot"].as_str().unwrap().contains("\"count\":1"));
}

#[laravel::test(app = create)]
async fn a_tampered_snapshot_is_refused(app: Application) {
    let page = app.get("/counter").await;
    let snapshot = snapshot_in(&page.text()).replace("\"count\":0", "\"count\":100");

    app.post("/livewire/update")
        .json(json!({ "components": [{ "snapshot": snapshot, "updates": {}, "calls": [] }] }))
        .await
        .assert_status(419);
}

#[laravel::test(app = create)]
async fn validation_errors_are_shown_kept_and_cleared(_app: Application) -> laravel::Result<()> {
    let counter = livewire::testing::test(Counter::default())
        .await?
        .set("count", -1)
        .await?
        .call("validate", [])
        .await?
        .assert_has_errors(&["count"])
        .assert_see("Too low.")
        .assert_set("count", -1)
        // The bag travels in the snapshot, so a later request still has it.
        .refresh()
        .await?
        .assert_has_errors(&["count"])
        .assert_see("Too low.")
        .set("count", 3)
        .await?
        .call("validate", [])
        .await?
        .assert_has_no_errors()
        .assert_dont_see("Too low.");

    assert_eq!(counter.errors().len(), 0);

    Ok(())
}

#[laravel::test(app = create)]
async fn methods_can_dispatch_events_add_effects_and_skip_rendering(_app: Application) -> laravel::Result<()> {
    let counter = livewire::testing::test(Counter::default()).await?.set("count", 2).await?;
    assert!(counter.effects()["html"].is_string());

    let counter = counter.call("announce", []).await?.assert_dispatched("counted");
    let effects = counter.effects();

    assert_eq!(effects["dispatches"], json!([{ "name": "counted", "params": { "count": 2 } }]));
    assert_eq!(effects["custom"]["id"], counter.id());
    assert!(effects.get("html").is_none());
    // The page keeps the HTML of the last render.
    assert!(counter.html().contains("Count: 2"));

    Ok(())
}

#[laravel::test(app = create)]
async fn locked_properties_cannot_be_set_by_the_browser(_app: Application) -> laravel::Result<()> {
    let counter = livewire::testing::test(Counter::default()).await?.call("increment", []).await?.assert_set("history", [0]);

    assert!(counter.set("history.0", 99).await.is_err());

    let counter = livewire::testing::test(Counter::default()).await?;
    assert!(counter.call("$set", [json!("history"), json!([1])]).await.is_err());

    Ok(())
}

#[laravel::test(app = create)]
async fn methods_reach_the_session_and_can_redirect(app: Application) {
    let page = app.get("/counter").await;
    let update = json!({ "components": [{ "snapshot": snapshot_in(&page.text()), "updates": {}, "calls": [{ "method": "visit", "params": [] }] }] });

    let first = app.post("/livewire/update").with_cookies_from(&page).json(update.clone()).await;
    first.assert_ok().assert_json_path("components.0.effects.redirect", "/visits/1").assert_session_has("visits", 1);

    // The same browser session counts on; the snapshot is unchanged because nothing in it changed.
    let second = app.post("/livewire/update").with_cookies_from(&first).json(update).await;
    second.assert_ok().assert_json_path("components.0.effects.redirect", "/visits/2");
}
