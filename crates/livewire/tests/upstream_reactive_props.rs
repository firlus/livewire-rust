//! Translated from upstream `src/Features/SupportReactiveProps/UnitTest.php`.
//!
//! Upstream fakes a parent by writing to `SupportReactiveProps::$pendingChildParams` before
//! the child's next request. Here nothing but a parent can pass a value to a child, so each
//! test has a real parent and posts parent and child to the update endpoint in one request, as
//! the client does. That is why this file builds its own application: the components must be
//! registered.

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use livewire::{Context, LivewireServiceProvider};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// PHP: `ChildWithLifecycleHooks`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChildWithLifecycleHooks {
    count: i64,
    boot_value: i64,
    hydrate_value: i64,
    booted_value: i64,
}

#[livewire::component(name = "child-with-lifecycle-hooks", reactive = ["count"])]
impl ChildWithLifecycleHooks {
    fn boot(&mut self) {
        self.boot_value = self.count;
    }

    fn hydrate(&mut self) {
        self.hydrate_value = self.count;
    }

    fn booted(&mut self) {
        self.booted_value = self.count;
    }

    fn render(&self) -> Html {
        Html::raw(format!("<div>{}</div>", self.count))
    }
}

/// PHP: `ChildWithUpdateHooks`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChildWithUpdateHooks {
    count: i64,
    old_value_during_updating: Option<i64>,
    new_value_during_updated: Option<i64>,
    /// Not upstream: the value each hook was handed.
    handed: Vec<Value>,
}

#[livewire::component(name = "child-with-update-hooks", reactive = ["count"])]
impl ChildWithUpdateHooks {
    fn updating_count(&mut self, value: &Value) {
        // `self.count` should still be the old value at this point.
        self.old_value_during_updating = Some(self.count);
        self.handed.push(value.clone());
    }

    fn updated_count(&mut self, value: &Value) {
        // `self.count` should be the new value at this point.
        self.new_value_during_updated = Some(self.count);
        self.handed.push(value.clone());
    }

    fn render(&self) -> Html {
        Html::raw(format!("<div>{}</div>", self.count))
    }
}

/// Not upstream: the parent upstream fakes. It passes `count` to one of the two children.
#[derive(Default, Serialize, Deserialize)]
struct Parent {
    count: i64,
    update_hooks: bool,
}

#[livewire::component(name = "parent")]
impl Parent {
    async fn render(&self, context: &Context<'_>) -> Result<Html> {
        let child = if self.update_hooks {
            context.child("child", ChildWithUpdateHooks { count: self.count, ..Default::default() }).await?
        } else {
            context.child("child", ChildWithLifecycleHooks { count: self.count, ..Default::default() }).await?
        };

        Ok(Html::raw(format!("<div>{child}</div>")))
    }
}

/// Not upstream: a child whose reactive property can hold any value, and that records whether
/// it was told of a change. Stands in for calling `SupportReactiveProps::valuesMatch`.
#[derive(Default, Serialize, Deserialize)]
struct AnyValueChild {
    value: Value,
    changes: i64,
}

#[livewire::component(name = "any-value-child", reactive = ["value"])]
impl AnyValueChild {
    fn updated_value(&mut self) {
        self.changes += 1;
    }

    fn render(&self) -> Html {
        Html::raw(format!("<div>{}</div>", livewire::escape(&self.value.to_string())))
    }
}

/// Not upstream: passes `value` to an [`AnyValueChild`].
#[derive(Default, Serialize, Deserialize)]
struct AnyValueParent {
    value: Value,
}

#[livewire::component(name = "any-value-parent")]
impl AnyValueParent {
    async fn render(&self, context: &Context<'_>) -> Result<Html> {
        let child = context.child("child", AnyValueChild { value: self.value.clone(), changes: 0 }).await?;

        Ok(Html::raw(format!("<div>{child}</div>")))
    }
}

/// Not upstream: a child whose reactive property is a float that may be missing. A float that
/// is not finite has no JSON form; `serde_json` writes it as null, which this type reads back.
#[derive(Default, Serialize, Deserialize)]
struct FloatChild {
    value: Option<f64>,
    changes: i64,
}

#[livewire::component(name = "float-child", reactive = ["value"])]
impl FloatChild {
    fn updated_value(&mut self) {
        self.changes += 1;
    }

    fn render(&self) -> Html {
        Html::raw(format!("<div>{:?}</div>", self.value))
    }
}

/// Not upstream: passes NAN or INF to a [`FloatChild`], as `kind` says. The parent cannot hold
/// such a float itself between requests, so it makes one each time it renders.
#[derive(Default, Serialize, Deserialize)]
struct FloatParent {
    kind: String,
    renders: i64,
}

#[livewire::component(name = "float-parent")]
impl FloatParent {
    fn rendering(&mut self) {
        self.renders += 1;
    }

    async fn render(&self, context: &Context<'_>) -> Result<Html> {
        let value = if self.kind == "nan" { f64::NAN } else { f64::INFINITY };
        let child = context.child("child", FloatChild { value: Some(value), changes: 0 }).await?;

        Ok(Html::raw(format!("<div>{child}</div>")))
    }
}

/// PHP: the anonymous component of `test_mutating_reactive_model_attributes_still_throws`,
/// with a number where upstream has an Eloquent model.
#[derive(Default, Serialize, Deserialize)]
struct MutatingChild {
    count: i64,
}

#[livewire::component(name = "mutating-child", reactive = ["count"])]
impl MutatingChild {
    /// PHP: `$this->article->title = 'Changed'`.
    pub fn rename(&mut self) {
        self.count += 1;
    }

    pub fn leave(&mut self) {}

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// Not upstream: the parent upstream fakes for the component above.
#[derive(Default, Serialize, Deserialize)]
struct MutatingParent {
    count: i64,
}

#[livewire::component(name = "mutating-parent")]
impl MutatingParent {
    async fn render(&self, context: &Context<'_>) -> Result<Html> {
        let child = context.child("child", MutatingChild { count: self.count }).await?;

        Ok(Html::raw(format!("<div>{child}</div>")))
    }
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(
                LivewireServiceProvider::new()
                    .component::<ChildWithLifecycleHooks>()
                    .component::<ChildWithUpdateHooks>()
                    .component::<Parent>()
                    .component::<AnyValueChild>()
                    .component::<AnyValueParent>()
                    .component::<FloatChild>()
                    .component::<FloatParent>()
                    .component::<MutatingChild>()
                    .component::<MutatingParent>(),
            );
        })
        .create()
}

/// Every `wire:snapshot` attribute in some HTML, unescaped, outermost first.
fn snapshots_in(html: &str) -> Vec<String> {
    html.split("wire:snapshot=\"")
        .skip(1)
        .map(|rest| {
            let end = rest.find('"').unwrap();
            rest[..end].replace("&quot;", "\"").replace("&#039;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
        })
        .collect()
}

/// Sets the parent's properties and sends the child along in the same request, as the client
/// does for a child with reactive properties. Returns the child's new snapshot.
async fn update_parent_with_child(app: &Application, parent: &str, child: &str, updates: Value) -> Value {
    let response = app
        .post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(json!({ "components": [
            { "snapshot": parent, "updates": updates, "calls": [] },
            { "snapshot": child, "updates": {}, "calls": [{ "method": "$refresh", "params": [], "metadata": {} }] },
        ] }))
        .await;
    response.assert_ok();

    serde_json::from_str(response.json()["components"][1]["snapshot"].as_str().unwrap()).unwrap()
}

// upstream: src/Features/SupportReactiveProps/UnitTest.php :: test_reactive_prop_value_is_available_during_boot_hydrate_and_booted_hooks
#[laravel::test(app = create)]
async fn reactive_prop_value_is_available_during_boot_hydrate_and_booted_hooks(app: Application) -> Result<()> {
    let parent = livewire(Parent { count: 0, update_hooks: false }).await?;
    let snapshots = snapshots_in(parent.html());
    let [parent, child] = snapshots.as_slice() else { panic!("expected a parent and one child") };
    assert_eq!(serde_json::from_str::<Value>(child).unwrap()["data"]["count"], 0);

    // The parent passes count=5 on the next request.
    let child = update_parent_with_child(&app, parent, child, json!({ "count": 5 })).await;

    assert_eq!(child["data"]["count"], 5);
    assert_eq!(child["data"]["bootValue"], 5, "boot() should see the new reactive prop value");
    assert_eq!(child["data"]["hydrateValue"], 5, "hydrate() should see the new reactive prop value");
    assert_eq!(child["data"]["bootedValue"], 5, "booted() should see the new reactive prop value");

    Ok(())
}

// upstream: src/Features/SupportReactiveProps/UnitTest.php :: test_updating_hook_sees_old_value_and_updated_hook_sees_new_value_for_reactive_props
#[laravel::test(app = create)]
async fn updating_hook_sees_old_value_and_updated_hook_sees_new_value_for_reactive_props(app: Application) -> Result<()> {
    let parent = livewire(Parent { count: 0, update_hooks: true }).await?;
    let snapshots = snapshots_in(parent.html());
    let [parent, child] = snapshots.as_slice() else { panic!("expected a parent and one child") };

    // The parent passes count=5 on the next request.
    let child = update_parent_with_child(&app, parent, child, json!({ "count": 5 })).await;

    assert_eq!(child["data"]["count"], 5);
    assert_eq!(child["data"]["oldValueDuringUpdating"], 0, "updating_count() should see the old value via self.count");
    assert_eq!(child["data"]["newValueDuringUpdated"], 5, "updated_count() should see the new value via self.count");
    // Not upstream: both hooks are handed the new value, once each.
    assert_eq!(child["data"]["handed"][0], json!([5, 5]));

    Ok(())
}

/// Whether a child holding `current` takes it as a change when its parent passes `passed`.
async fn child_sees_a_change(app: &Application, current: Value, passed: Value) -> Result<bool> {
    let parent = livewire(AnyValueParent { value: current }).await?;
    let snapshots = snapshots_in(parent.html());
    let [parent, child] = snapshots.as_slice() else { panic!("expected a parent and one child") };

    let child = update_parent_with_child(app, parent, child, json!({ "value": passed })).await;
    assert_eq!(livewire::hydrate(&child["data"]["value"]), passed);

    Ok(child["data"]["changes"] == 1)
}

// upstream: src/Features/SupportReactiveProps/UnitTest.php :: test_values_match_returns_true_for_equal_scalars_and_arrays
#[laravel::test(app = create)]
async fn values_match_returns_true_for_equal_scalars_and_arrays(app: Application) -> Result<()> {
    for value in [json!("hello"), json!(42), json!(true), json!(null), json!([1, 2, 3]), json!({ "a": 1, "b": 2 })] {
        assert!(!child_sees_a_change(&app, value.clone(), value.clone()).await?, "{value}");
    }

    Ok(())
}

// upstream: src/Features/SupportReactiveProps/UnitTest.php :: test_values_match_returns_false_for_different_scalars_and_arrays
#[laravel::test(app = create)]
async fn values_match_returns_false_for_different_scalars_and_arrays(app: Application) -> Result<()> {
    for (current, passed) in [
        (json!("hello"), json!("world")),
        (json!(42), json!(43)),
        (json!([1, 2, 3]), json!([1, 2, 4])),
        (json!("5"), json!(5)),
    ] {
        assert!(child_sees_a_change(&app, current.clone(), passed.clone()).await?, "{current} -> {passed}");
    }

    Ok(())
}

// upstream: src/Features/SupportReactiveProps/UnitTest.php :: test_values_match_returns_false_when_either_value_cannot_be_json_encoded
#[laravel::test(app = create)]
async fn values_match_returns_false_when_either_value_cannot_be_json_encoded(app: Application) -> Result<()> {
    // One side encodable, one side not: a change, as upstream. The value that cannot be
    // encoded is null by the time anything compares it.
    assert_eq!(json!(f64::NAN), Value::Null);
    assert_eq!(json!(f64::INFINITY), Value::Null);
    assert!(child_sees_a_change(&app, json!("hello"), json!(f64::NAN)).await?);
    assert!(child_sees_a_change(&app, json!(f64::NAN), json!("hello")).await?);

    // Both NAN, and both INF: upstream counts these as different, so that two values that
    // cannot be encoded never pass for each other. Here both are written as null, the child
    // holds no float at all, and null passed to null is no change.
    for kind in ["nan", "inf"] {
        let parent = livewire(FloatParent { kind: kind.to_owned(), renders: 0 }).await?;
        let snapshots = snapshots_in(parent.html());
        let [parent, child] = snapshots.as_slice() else { panic!("expected a parent and one child") };
        assert_eq!(serde_json::from_str::<Value>(child).unwrap()["data"]["value"], Value::Null);

        // The parent renders again and passes the same float.
        let child = update_parent_with_child(&app, parent, child, json!({ "renders": 1 })).await;

        assert_eq!(child["data"]["value"], Value::Null, "{kind}");
        assert_eq!(child["data"]["changes"], 0, "{kind}");
    }

    Ok(())
}

// upstream: src/Features/SupportReactiveProps/UnitTest.php :: test_mutating_reactive_model_attributes_still_throws
#[laravel::test(app = create)]
async fn mutating_reactive_model_attributes_still_throws(app: Application) -> Result<()> {
    let call = |method: &str| json!([{ "method": method, "params": [], "metadata": {} }]);
    let parent = livewire(MutatingParent { count: 1 }).await?;
    let snapshots = snapshots_in(parent.html());
    let [parent, child] = snapshots.as_slice() else { panic!("expected a parent and one child") };

    // PHP: `SupportReactiveProps::$pendingChildParams[$child->id()] = ['article' => $article]`
    // and `$child->call('rename')`: the parent passes what the child has, the child changes it.
    app.post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(json!({ "components": [
            { "snapshot": parent, "updates": {}, "calls": call("$refresh") },
            { "snapshot": child, "updates": {}, "calls": call("rename") },
        ] }))
        .await
        .assert_status(500)
        .assert_reported::<livewire::CannotMutateReactiveProp>();

    // Not upstream: the same without the parent in the request, and for a value the browser
    // sends for the property.
    app.post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(json!({ "components": [{ "snapshot": child, "updates": {}, "calls": call("rename") }] }))
        .await
        .assert_status(500)
        .assert_reported::<livewire::CannotMutateReactiveProp>();
    app.post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(json!({ "components": [{ "snapshot": child, "updates": { "count": 9 }, "calls": [] }] }))
        .await
        .assert_status(500)
        .assert_reported::<livewire::CannotMutateReactiveProp>();

    // A method that leaves the property alone is fine, with and without the parent.
    app.post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(json!({ "components": [{ "snapshot": child, "updates": {}, "calls": call("leave") }] }))
        .await
        .assert_ok();
    app.post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(json!({ "components": [
            { "snapshot": parent, "updates": { "count": 2 }, "calls": [] },
            { "snapshot": child, "updates": {}, "calls": call("leave") },
        ] }))
        .await
        .assert_ok();

    Ok(())
}
