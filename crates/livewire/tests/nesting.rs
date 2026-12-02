//! Nested components, properties a parent keeps up to date, and lazy loading.

use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::{Context, LivewireServiceProvider};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Default, Serialize, Deserialize)]
struct TodoList {
    todos: Vec<String>,
    filter: String,
}

#[livewire::component(name = "todo-list")]
impl TodoList {
    pub fn add(&mut self, todo: String) {
        self.todos.push(todo);
    }

    async fn render(&self, context: &Context<'_>) -> laravel::Result<Html> {
        let mut items = String::new();
        for (index, todo) in self.todos.iter().enumerate() {
            let item = TodoItem { text: todo.clone(), filter: self.filter.clone(), seen: Vec::new() };
            items.push_str(&context.child(&format!("todo-{index}"), item).await?.to_string());
        }

        Ok(Html::raw(format!("<ul>{items}</ul>")))
    }
}

#[derive(Default, Serialize, Deserialize)]
struct TodoItem {
    text: String,
    filter: String,
    seen: Vec<String>,
}

#[livewire::component(name = "todo-item", reactive = ["filter"])]
impl TodoItem {
    fn updating_filter(&mut self, value: &Value) {
        self.seen.push(format!("updating {} -> {}", self.filter, value.as_str().unwrap_or_default()));
    }

    fn updated_filter(&mut self) {
        self.seen.push(format!("updated {}", self.filter));
    }

    fn render(&self) -> Html {
        Html::raw(format!("<li>{} ({})</li>", livewire::escape(&self.text), livewire::escape(&self.filter)))
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Report {
    loaded: bool,
}

#[livewire::component(name = "report")]
impl Report {
    fn mount(&mut self) {
        self.loaded = true;
    }

    fn placeholder(&self) -> Html {
        Html::raw("<section>Loading…</section>")
    }

    fn render(&self) -> Html {
        Html::raw(format!("<section>Report loaded: {}</section>", self.loaded))
    }
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<TodoList>().component::<TodoItem>().component::<Report>());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/todos", async || -> laravel::Result<Html> {
                    let list = TodoList { todos: vec!["Write".to_owned()], filter: "all".to_owned() };
                    Ok(Html::raw(format!("<html><body>{}</body></html>", livewire::mount(list).await?)))
                });
            });
        })
        .create()
}

/// Every `wire:snapshot` attribute in a page, unescaped, outermost first.
fn snapshots_in(page: &str) -> Vec<String> {
    page.split("wire:snapshot=\"")
        .skip(1)
        .map(|rest| {
            let end = rest.find('"').unwrap();
            rest[..end].replace("&quot;", "\"").replace("&#039;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
        })
        .collect()
}

#[laravel::test(app = create)]
async fn a_parent_mounts_children_once_and_leaves_stubs_afterwards(_app: Application) -> laravel::Result<()> {
    let list = TodoList { todos: vec!["Write".to_owned(), "Test".to_owned()], filter: "all".to_owned() };
    let list = livewire::testing::test(list).await?;

    // The first render holds the children themselves, each with its key and its own snapshot.
    let html = list.html().to_owned();
    assert_eq!(html.matches("wire:name=\"todo-item\"").count(), 2);
    assert_eq!(html.matches("wire:snapshot=").count(), 3);
    assert!(html.contains("wire:key=\"todo-0\"") && html.contains("<li") && html.contains("Write (all)"));
    let children = list.snapshot().memo["children"].clone();
    assert_eq!(children["todo-0"][0], "li");
    let first_child_id = children["todo-0"][1].as_str().unwrap().to_owned();

    // Later renders only leave a stub per known child; a new item is mounted in full.
    let list = list.call("add", [json!("Ship")]).await?;
    let html = list.html();
    assert!(html.contains(&format!("<li wire:id=\"{first_child_id}\" wire:name=\"todo-item\" wire:key=\"todo-0\"></li>")));
    assert_eq!(html.matches("wire:snapshot=").count(), 1);
    assert!(html.contains("Ship (all)") && !html.contains("Write (all)"));
    assert_eq!(list.snapshot().memo["children"]["todo-0"], children["todo-0"]);
    assert_eq!(list.snapshot().memo["children"].as_object().unwrap().len(), 3);

    Ok(())
}

#[laravel::test(app = create)]
async fn a_parent_keeps_a_childs_reactive_property_up_to_date(app: Application) {
    let page = app.get("/todos").await;
    let snapshots = snapshots_in(&page.text());
    let [parent, child] = snapshots.as_slice() else { panic!("expected a parent and one child") };

    // The client sends the parent and its children together when the parent changes.
    let response = app
        .post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .with_cookies_from(&page)
        .json(json!({ "components": [
            { "snapshot": parent, "updates": { "filter": "done" }, "calls": [] },
            { "snapshot": child, "updates": {}, "calls": [] },
        ] }))
        .await;
    response.assert_ok();
    let body = response.json();

    let child_html = body["components"][1]["effects"]["html"].as_str().unwrap();
    assert!(child_html.contains("Write (done)"), "{child_html}");
    let child_snapshot: Value = serde_json::from_str(body["components"][1]["snapshot"].as_str().unwrap()).unwrap();
    assert_eq!(child_snapshot["data"]["filter"], "done");
    // `updating` saw the old value, `updated` the new one.
    assert_eq!(child_snapshot["data"]["seen"][0], json!(["updating all -> done", "updated done"]));
}

#[laravel::test(app = create)]
async fn a_lazy_component_shows_its_placeholder_until_the_client_asks(_app: Application) -> laravel::Result<()> {
    let report = livewire::testing::test_lazy(Report::default()).await?;

    assert!(report.html().contains("Loading…") && report.html().contains("x-intersect=\"$wire.__lazyLoad()\""));
    let report = report.assert_set("loaded", false);
    assert_eq!(report.snapshot().memo["lazyLoaded"], false);

    let report = report.call("__lazyLoad", []).await?.assert_set("loaded", true).assert_see("Report loaded: true");
    assert_eq!(report.snapshot().memo["lazyLoaded"], true);

    // Asking again changes nothing.
    report.call("__lazyLoad", []).await?.assert_set("loaded", true);

    Ok(())
}
