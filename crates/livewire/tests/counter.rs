use laravel::foundation::ApplicationBuilder;
use laravel::view::Html;
use laravel::testing::prelude::*;
use livewire::{Component, Context, Effects, Errors, LivewireServiceProvider, Paginators, Rules, Url};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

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
                route.get("/gate", async || livewire::response(Gate::default()).await);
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
        .post("/livewire/update").header("X-Livewire", "true")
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

    app.post("/livewire/update").header("X-Livewire", "true")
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

    let first = app.post("/livewire/update").header("X-Livewire", "true").with_cookies_from(&page).json(update.clone()).await;
    first.assert_ok().assert_json_path("components.0.effects.redirect", "/visits/1").assert_session_has("visits", 1);

    // The same browser session counts on; the snapshot is unchanged because nothing in it changed.
    let second = app.post("/livewire/update").header("X-Livewire", "true").with_cookies_from(&first).json(update).await;
    second.assert_ok().assert_json_path("components.0.effects.redirect", "/visits/2");
}

/// A component written with the macro, to check listeners and effects from hooks.
#[derive(Default, Serialize, Deserialize)]
struct Inbox {
    messages: Vec<String>,
    greeted: bool,
}

#[livewire::component(name = "inbox")]
impl Inbox {
    fn mount(&mut self, effects: &mut Effects) {
        effects.dispatch("inbox-ready", json!({}));
    }

    #[on("message-sent")]
    #[on("message-forwarded")]
    pub fn receive(&mut self, text: String, effects: &mut Effects) {
        self.messages.push(text);
        effects.dispatch_self("received", json!({ "count": self.messages.len() }));
    }

    #[on("greet")]
    fn greet(&mut self) {
        self.greeted = true;
    }

    pub fn leave(&mut self, effects: &mut Effects) {
        effects.redirect_navigate("/bye");
    }

    fn render(&self) -> Html {
        Html::raw(format!("<div>{} messages</div>", self.messages.len()))
    }
}

#[laravel::test(app = create)]
async fn components_listen_for_events_and_hooks_can_dispatch(_app: Application) -> laravel::Result<()> {
    let inbox = livewire::testing::test(Inbox::default()).await?.assert_dispatched("inbox-ready");
    assert_eq!(inbox.effects()["listeners"], json!(["message-sent", "message-forwarded", "greet"]));
    assert!(inbox.html().contains("wire:effects=\"{&quot;listeners&quot;"));

    // The client turns an event into a `__dispatch` call, with a list or named parameters.
    let inbox = inbox
        .call("__dispatch", [json!("message-sent"), json!(["Hello"])])
        .await?
        .assert_set("messages", ["Hello"])
        .call("__dispatch", [json!("message-forwarded"), json!({ "text": "Again" })])
        .await?
        .assert_set("messages", ["Hello", "Again"]);
    assert_eq!(inbox.effects()["dispatches"], json!([{ "name": "received", "params": { "count": 2 }, "self": true }]));

    // A listener need not be public, and an event nobody listens for is refused.
    let inbox = inbox.call("__dispatch", [json!("greet"), json!([])]).await?.assert_set("greeted", true);
    assert!(inbox.call("__dispatch", [json!("unknown"), json!([])]).await.is_err());

    Ok(())
}

#[laravel::test(app = create)]
async fn a_redirect_skips_rendering_and_can_use_navigate(_app: Application) -> laravel::Result<()> {
    let inbox = livewire::testing::test(Inbox::default()).await?.call("leave", []).await?;

    assert_eq!(inbox.effects()["redirect"], "/bye");
    assert_eq!(inbox.effects()["redirectUsingNavigate"], true);
    assert!(inbox.effects().get("html").is_none());

    Ok(())
}

/// A component with properties tracked in the query string.
#[derive(Serialize, Deserialize)]
struct Search {
    search: String,
    page: u32,
    filters: Map<String, Value>,
}

impl Default for Search {
    fn default() -> Self {
        let Value::Object(filters) = json!({ "status": "all", "sort": "name" }) else { unreachable!() };
        Self { search: String::new(), page: 1, filters }
    }
}

#[livewire::component(name = "search", url = [Url::new("search").alias("q"), Url::new("page").history().keep(), Url::new("filters")])]
impl Search {
    fn render(&self) -> Html {
        Html::raw(format!("<div>{} / {}</div>", livewire::escape(&self.search), self.page))
    }
}

#[laravel::test(app = create)]
async fn url_properties_are_read_from_the_query_string_and_announced(_app: Application) -> laravel::Result<()> {
    let search = livewire::testing::test_with_query(Search::default(), "q=rust&page=3&filters[status]=open").await?;

    let search = search.assert_set("search", "rust").assert_set("page", 3);
    // Only part of the map was in the URL, so the rest keeps its default.
    assert_eq!(search.get("filters"), Some(json!({ "status": "open", "sort": "name" })));
    assert_eq!(
        search.effects()["url"],
        json!({
            "search": { "as": "q", "use": "replace", "alwaysShow": false, "except": null },
            "page": { "as": null, "use": "push", "alwaysShow": true, "except": null },
            "filters": { "as": null, "use": "replace", "alwaysShow": false, "except": null },
        })
    );

    // A value the property can't hold is ignored, and a numeric string stays a string where the property is one.
    livewire::testing::test_with_query(Search::default(), "page=many&q=42").await?.assert_set("page", 1).assert_set("search", "42");

    Ok(())
}

/// A component that validates with rules.
#[derive(Default, Serialize, Deserialize)]
struct Signup {
    name: String,
    email: String,
    saved: bool,
}

#[livewire::component(name = "signup")]
impl Signup {
    fn rules(&self) -> Rules {
        Rules::new().field("name", "required|min:3").field("email", "required|email")
    }

    fn updated(&mut self, path: &str) -> laravel::Result<()> {
        livewire::validate_only(self, path).map(|_| ())
    }

    pub fn save(&mut self) -> laravel::Result<()> {
        let data = livewire::validate(self)?;
        self.saved = data["name"] == self.name.as_str();
        Ok(())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

#[laravel::test(app = create)]
async fn components_validate_with_laravel_named_rules(_app: Application) -> laravel::Result<()> {
    let signup = livewire::testing::test(Signup::default())
        .await?
        .call("save", [])
        .await?
        .assert_has_error("name", "required")
        .assert_has_error("email", "The email field is required.")
        .assert_set("saved", false);

    // Validating as the user types touches only that field's errors.
    let signup = signup
        .set("name", "ab")
        .await?
        .assert_has_error("name", "min:3")
        .assert_has_no_error_rule("name", "required")
        .assert_only_has_errors(&["email", "name"])
        .set("name", "Michi")
        .await?
        .assert_has_no_error("name")
        .assert_has_errors(&["email"]);

    signup.set("email", "michi@example.com").await?.call("save", []).await?.assert_has_no_errors().assert_set("saved", true);

    Ok(())
}

/// A component with a field that is not part of its snapshot.
#[derive(Default, Serialize, Deserialize)]
struct Draft {
    title: String,
    #[serde(skip)]
    scratch: String,
    seen: String,
}

#[livewire::component(name = "draft")]
impl Draft {
    fn boot(&mut self) {
        self.scratch = "set in boot".to_owned();
    }

    fn updated(&mut self) {
        self.seen = self.scratch.clone();
    }

    pub fn clear(&mut self) -> laravel::Result<()> {
        self.scratch = "set in clear".to_owned();
        livewire::fill(self, &json!({ "title": "filled" }))?;
        self.seen = self.scratch.clone();
        Ok(())
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

#[laravel::test(app = create)]
async fn fields_outside_the_snapshot_survive_updates_within_a_request(_app: Application) -> laravel::Result<()> {
    livewire::testing::test(Draft::default())
        .await?
        // `boot` set the field before the browser's update was applied; `updated` still sees it.
        .set("title", "typed")
        .await?
        .assert_set("seen", "set in boot")
        .call("clear", [])
        .await?
        .assert_set("title", "filled")
        .assert_set("seen", "set in clear");

    Ok(())
}

/// A component that sends guests away before it renders.
#[derive(Default, Serialize, Deserialize)]
struct Gate {}

#[livewire::component(name = "gate")]
impl Gate {
    fn mount(&mut self, effects: &mut Effects) {
        effects.redirect("/login");
    }

    fn render(&self) -> laravel::Result<Html> {
        Err(laravel::abort_with(500, "a component that redirected in mount should not render"))
    }
}

#[laravel::test(app = create)]
async fn mount_can_redirect_instead_of_rendering(app: Application) -> laravel::Result<()> {
    livewire::testing::test(Gate::default()).await?.assert_redirect_to("/login");

    app.get("/gate").await.assert_redirect_to("/login");

    Ok(())
}

/// A component with a list and a locked value inside it.
#[derive(Serialize, Deserialize)]
struct Cart {
    items: Vec<Value>,
}

impl Default for Cart {
    fn default() -> Self {
        Self { items: vec![json!({ "id": 1, "quantity": 1 })] }
    }
}

#[livewire::component(name = "cart", locked = ["items.0.id"])]
impl Cart {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

#[laravel::test(app = create)]
async fn list_indexes_cannot_be_abused(_app: Application) -> laravel::Result<()> {
    // A list grows by one element; a far-off index would make the server allocate the gap.
    let cart = livewire::testing::test(Cart::default()).await?.set("items.1", json!({ "id": 2 })).await?.assert_count("items", 2);
    assert!(livewire::testing::test(Cart::default()).await?.set("items.2000000", 1).await.is_err());
    assert!(livewire::testing::test(Cart::default()).await?.set("items.18446744073709551615", 1).await.is_err());

    // A locked element can't be reached under another spelling of its index.
    assert!(livewire::testing::test(Cart::default()).await?.set("items.0.id", 9).await.is_err());
    for spelling in ["items.00.id", "items.+0.id", "items.0x0.id"] {
        assert!(livewire::testing::test(Cart::default()).await?.set(spelling, 9).await.is_err(), "{spelling}");
    }
    cart.set("items.0.quantity", 5).await?.assert_set("items.0.quantity", 5).assert_set("items.0.id", 1);

    Ok(())
}

#[laravel::test]
async fn a_disabled_depth_limit_still_has_a_ceiling() -> laravel::Result<()> {
    let app = configure().with_config(|config, _| config.section_mut::<livewire::LivewireConfig>().max_nesting_depth = None).create();

    app.scope(async || {
        let path = format!("items.0{}", ".x".repeat(100_000));
        let outcome = livewire::testing::test(Cart::default()).await?.set(&path, "v").await;
        assert!(outcome.is_err_and(|error| error.is::<livewire::PathTooDeep>()));

        Ok(())
    })
    .await
}

/// A paginated list.
#[derive(Default, Serialize, Deserialize)]
struct Posts {
    paginators: Paginators,
}

#[livewire::component(name = "posts", pagination)]
impl Posts {
    fn render(&self) -> Html {
        Html::raw(format!("<div>Page {}</div>", self.paginators.page()))
    }
}

#[laravel::test(app = create)]
async fn a_paginated_component_changes_page_and_keeps_it_in_the_url(_app: Application) -> laravel::Result<()> {
    let posts = livewire::testing::test_with_query(Posts::default(), "page=3").await?.assert_see("Page 3");
    assert_eq!(posts.effects()["url"]["paginators.page"], json!({ "as": "page", "use": "push", "alwaysShow": false, "except": null }));

    posts
        .call("nextPage", [])
        .await?
        .assert_see("Page 4")
        .call("previousPage", [])
        .await?
        .call("previousPage", [])
        .await?
        .assert_see("Page 2")
        .call("gotoPage", [json!(9)])
        .await?
        .assert_set("paginators.page", 9)
        .call("resetPage", [])
        .await?
        .assert_see("Page 1")
        .call("previousPage", [])
        .await?
        .assert_see("Page 1");

    // A page that is not a number falls back to the first.
    livewire::testing::test_with_query(Posts::default(), "page=abc").await?.assert_see("Page 1");

    Ok(())
}

#[laravel::test(app = create)]
async fn a_snapshot_only_works_on_the_origin_it_was_rendered_on(app: Application) {
    let page = app.get("/counter").await;
    let snapshot = snapshot_in(&page.text());
    assert!(snapshot.contains("\"origin\":\"http://") && snapshot.contains("\"path\":\"counter\""));
    let update = json!({ "components": [{ "snapshot": snapshot, "updates": {}, "calls": [{ "method": "increment", "params": [] }] }] });

    app.post("/livewire/update").header("X-Livewire", "true").with_cookies_from(&page).json(update.clone()).await.assert_ok();
    app.post("/livewire/update")
        .header("X-Livewire", "true")
        .header("Host", "other.example")
        .with_cookies_from(&page)
        .json(update)
        .await
        .assert_not_found();
}
