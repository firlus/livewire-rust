//! Translated from upstream `src/Features/SupportEvents/UnitTest.php`.

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use livewire::{Component, Context, Effects};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::create;

/// PHP: the anonymous class of `test_receive_event_with_attribute`.
#[derive(Serialize, Deserialize)]
struct ReceivesWithAttribute {
    foo: Value,
}

#[livewire::component]
impl ReceivesWithAttribute {
    #[on("bar")]
    pub fn on_bar(&mut self, param: Value) {
        self.foo = param;
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous class of `test_dispatches_event_with_named_params`.
#[derive(Default, Serialize, Deserialize)]
struct DispatchesNamedParams {}

#[livewire::component]
impl DispatchesNamedParams {
    pub fn dispatch_foo(&mut self, effects: &mut Effects) {
        effects.dispatch("foo", json!({ "name": "bar", "game": "baz" }));
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous class of `test_dispatch_callback_can_match_any_event_with_the_given_name`.
#[derive(Default, Serialize, Deserialize)]
struct DispatchesSeveral {}

#[livewire::component]
impl DispatchesSeveral {
    pub fn dispatch_foo(&mut self, effects: &mut Effects) {
        effects.dispatch("foo", json!({ "id": 1 }));
        effects.dispatch("foo", json!({ "id": 2 }));
        effects.dispatch("bar", json!({ "id": 3 }));
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous class of `test_not_dispatched_callback_fails_when_a_later_event_matches`.
#[derive(Default, Serialize, Deserialize)]
struct DispatchesFooTwice {}

#[livewire::component]
impl DispatchesFooTwice {
    pub fn dispatch_foo(&mut self, effects: &mut Effects) {
        effects.dispatch("foo", json!({ "id": 1 }));
        effects.dispatch("foo", json!({ "id": 2 }));
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous classes of `test_it_can_register_multiple_listeners_via_attribute` and its
/// `_userland` twin, which differ only in which PHP attribute class they use.
#[derive(Default, Serialize, Deserialize)]
struct CountsTwoEvents {
    counter: i64,
}

#[livewire::component]
impl CountsTwoEvents {
    #[on("foo")]
    #[on("bar")]
    pub fn add(&mut self) {
        self.counter += 1;
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ReceivesEvents`. Its `$listeners = ['bar' => 'onBar']` is `#[on("bar")]`.
#[derive(Default, Serialize, Deserialize)]
struct ReceivesEvents {
    foo: Value,
}

#[livewire::component]
impl ReceivesEvents {
    #[on("bar")]
    pub fn on_bar(&mut self, value: String, other_value: Option<String>) {
        self.foo = json!(format!("{value}{}", other_value.unwrap_or_default()));
    }

    pub fn dispatch_goo(&mut self, effects: &mut Effects) {
        effects.dispatch("goo", json!(["car"]));
    }

    pub fn dispatch_self_goo(&mut self, effects: &mut Effects) {
        effects.dispatch_self("goo", json!(["car"]));
    }

    pub fn dispatch_to_goo_gone(&mut self, effects: &mut Effects) {
        effects.dispatch_to("goo", "gone", json!(["car"]));
    }

    pub fn dispatch_to_component_using_classname(&mut self, effects: &mut Effects) {
        effects.dispatch_to(ItCanReceiveEventUsingClassname::NAME, "foo", json!(["test"]));
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ReceivesEventsWithSingleValueListener`. Its `$listeners = ['bar']` names the method
/// after the event.
#[derive(Default, Serialize, Deserialize)]
struct ReceivesEventsWithSingleValueListener {
    foo: Value,
}

#[livewire::component]
impl ReceivesEventsWithSingleValueListener {
    #[on("bar")]
    pub fn bar(&mut self, value: Value) {
        self.foo = value;
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ItCanReceiveEventUsingClassname`.
#[derive(Default, Serialize, Deserialize)]
struct ItCanReceiveEventUsingClassname {
    bar: Value,
}

#[livewire::component]
impl ItCanReceiveEventUsingClassname {
    #[on("foo")]
    pub fn on_bar(&mut self, value: Value) {
        self.bar = value;
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// A component whose only behaviour is to render again when one of `events` fires, and to count
/// its renders. PHP: `#[On(...)]` on the class, with a static `$counter`.
macro_rules! refreshes_on {
    ($(#[$doc:meta])* $component:ident, $name:literal, $counter:ident, [$($event:literal),+]) => {
        static $counter: AtomicUsize = AtomicUsize::new(0);

        $(#[$doc])*
        #[derive(Default, Serialize, Deserialize)]
        struct $component {}

        // `#[livewire::component]` takes listeners from methods only, so the trait is written out.
        impl Component for $component {
            const NAME: &'static str = $name;
            const LISTENERS: &'static [(&'static str, &'static str)] = &[$(($event, "$refresh")),+];

            async fn render(&self, _: &Context<'_>) -> Result<Html> {
                $counter.fetch_add(1, Ordering::SeqCst);

                Ok(Html::raw("<div></div>"))
            }
        }
    };
}

refreshes_on!(
    /// PHP: `ReceivesEventUsingRefreshAttribute`.
    ReceivesEventUsingRefreshAttribute,
    "receives-event-using-refresh-attribute",
    REFRESH_ATTRIBUTE_RENDERS,
    ["bar"]
);

refreshes_on!(
    /// PHP: `ReceivesMultipleEventsUsingMultipleRefreshAttributes`.
    ReceivesMultipleEventsUsingMultipleRefreshAttributes,
    "receives-multiple-events-using-multiple-refresh-attributes",
    MULTIPLE_REFRESH_ATTRIBUTES_RENDERS,
    ["foo", "bar"]
);

refreshes_on!(
    /// PHP: `ReceivesMultipleEventsUsingSingleRefreshAttribute`.
    ReceivesMultipleEventsUsingSingleRefreshAttribute,
    "receives-multiple-events-using-single-refresh-attribute",
    SINGLE_REFRESH_ATTRIBUTE_RENDERS,
    ["foo", "bar"]
);

refreshes_on!(
    /// PHP: `ReceivesMultipleEventsUsingMultipleUserlandRefreshAttributes`.
    ReceivesMultipleEventsUsingMultipleUserlandRefreshAttributes,
    "receives-multiple-events-using-multiple-userland-refresh-attributes",
    USERLAND_REFRESH_ATTRIBUTES_RENDERS,
    ["foo", "bar"]
);

/// PHP: `ReceivesEventWithMissingHandler`, whose `$listeners = ['bar' => 'handleBar']` names a
/// method that does not exist.
#[derive(Default, Serialize, Deserialize)]
struct ReceivesEventWithMissingHandler {}

impl Component for ReceivesEventWithMissingHandler {
    const NAME: &'static str = "receives-event-with-missing-handler";
    const LISTENERS: &'static [(&'static str, &'static str)] = &[("bar", "handleBar")];

    async fn render(&self, _: &Context<'_>) -> Result<Html> {
        Ok(Html::raw("<div></div>"))
    }
}

/// PHP: the anonymous class of `test_listen_for_dynamic_event_name`.
#[derive(Serialize, Deserialize)]
struct ListensForDynamicEventName {
    post: Value,
    foo: Value,
}

#[livewire::component]
impl ListensForDynamicEventName {
    #[on("bar.{post.id}")]
    pub fn on_bar(&mut self, param: Value) {
        self.foo = param;
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: the anonymous class of `test_listens_for_event_with_named_params`.
#[derive(Serialize, Deserialize)]
struct ListensWithNamedParams {
    foo: String,
}

#[livewire::component]
impl ListensWithNamedParams {
    #[on("bar")]
    pub fn on_bar(&mut self, name: String, game: String) {
        self.foo = format!("{name}{game}");
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `ReceivesEventsWithDynamicListeners`. Its `getListeners()` returns
/// `[$this->listener => 'handle']`; there is no method to override here, so the event's name
/// is a placeholder for the property. `listener` is the parameter of `mount`.
#[derive(Default, Serialize, Deserialize)]
struct ReceivesEventsWithDynamicListeners {
    listener: String,
    foo: String,
}

#[livewire::component]
impl ReceivesEventsWithDynamicListeners {
    #[on("{listener}")]
    pub fn handle(&mut self, value: String) {
        self.foo = value;
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_receive_event_with_attribute
#[laravel::test(app = create)]
async fn receive_event_with_attribute(_app: Application) -> Result<()> {
    livewire(ReceivesWithAttribute { foo: json!("bar") }).await?.dispatch("bar", json!(["baz"])).await?.assert_set("foo", "baz");

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_dispatches_event_with_named_params
#[laravel::test(app = create)]
async fn dispatches_event_with_named_params(_app: Application) -> Result<()> {
    livewire(DispatchesNamedParams::default())
        .await?
        .call("dispatchFoo", [])
        .await?
        .assert_dispatched("foo")
        .assert_dispatched_with("foo", json!({ "name": "bar" }))
        .assert_dispatched_with("foo", json!({ "name": "bar", "game": "baz" }))
        .assert_dispatched_with("foo", json!({ "game": "baz", "name": "bar" }))
        .assert_not_dispatched_with("foo", json!({ "games": "baz" }))
        .assert_not_dispatched_with("foo", json!({ "name": "baz" }));

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_dispatch_callback_can_match_any_event_with_the_given_name
#[laravel::test(app = create)]
async fn dispatch_callback_can_match_any_event_with_the_given_name(_app: Application) -> Result<()> {
    livewire(DispatchesSeveral::default())
        .await?
        .call("dispatchFoo", [])
        .await?
        .assert_dispatched_with("bar", json!({ "id": 3 }))
        .assert_dispatched_with("foo", json!({ "id": 2 }))
        .assert_not_dispatched_where("foo", |_, params| params["id"] == 3)
        .assert_not_dispatched_where("missing", |_, _| true)
        .assert_dispatched_where("foo", |event, params| event == "foo" && params["id"] == 1)
        .assert_dispatched_where("foo", |event, params| event == "foo" && params["id"] == 2);

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_not_dispatched_callback_fails_when_a_later_event_matches
#[laravel::test(app = create)]
async fn not_dispatched_callback_fails_when_a_later_event_matches(_app: Application) -> Result<()> {
    let component = livewire(DispatchesFooTwice::default()).await?.call("dispatchFoo", []).await?;

    let failure = catch_unwind(AssertUnwindSafe(move || {
        component.assert_not_dispatched_where("foo", |_, params| params["id"] == 2);
    }))
    .expect_err("the assertion should fail");
    let message = failure.downcast_ref::<String>().map(String::as_str).or_else(|| failure.downcast_ref::<&str>().copied()).unwrap_or_default();

    // Upstream's message is "Failed asserting that an event [foo] was not fired."
    assert_eq!(message, "Failed asserting that no event [foo] was fired that passes the check.");

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_it_can_register_multiple_listeners_via_attribute
#[laravel::test(app = create)]
async fn it_can_register_multiple_listeners_via_attribute(_app: Application) -> Result<()> {
    livewire(CountsTwoEvents::default())
        .await?
        .dispatch("foo", json!([]))
        .await?
        .assert_set("counter", 1)
        .dispatch("bar", json!([]))
        .await?
        .assert_set("counter", 2);

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_it_can_register_multiple_listeners_via_attribute_userland
#[laravel::test(app = create)]
async fn it_can_register_multiple_listeners_via_attribute_userland(_app: Application) -> Result<()> {
    livewire(CountsTwoEvents::default())
        .await?
        .dispatch("foo", json!([]))
        .await?
        .assert_set("counter", 1)
        .dispatch("bar", json!([]))
        .await?
        .assert_set("counter", 2);

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_receive_event
#[laravel::test(app = create)]
async fn receive_event(_app: Application) -> Result<()> {
    livewire(ReceivesEvents::default()).await?.dispatch("bar", json!(["baz"])).await?.assert_set("foo", "baz");

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_receive_event_with_single_value_listener
#[laravel::test(app = create)]
async fn receive_event_with_single_value_listener(_app: Application) -> Result<()> {
    livewire(ReceivesEventsWithSingleValueListener::default()).await?.dispatch("bar", json!(["baz"])).await?.assert_set("foo", "baz");

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_receive_event_with_multiple_parameters
#[laravel::test(app = create)]
async fn receive_event_with_multiple_parameters(_app: Application) -> Result<()> {
    livewire(ReceivesEvents::default()).await?.dispatch("bar", json!(["baz", "blab"])).await?.assert_set("foo", "bazblab");

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_listeners_are_provided_to_frontend
#[laravel::test(app = create)]
async fn listeners_are_provided_to_frontend(_app: Application) -> Result<()> {
    let component = livewire(ReceivesEvents::default()).await?;

    assert!(component.effects()["listeners"].as_array().expect("a list of listeners").contains(&json!("bar")));

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_server_dispatched_events_are_provided_to_frontend
#[laravel::test(app = create)]
async fn server_dispatched_events_are_provided_to_frontend(_app: Application) -> Result<()> {
    let component = livewire(ReceivesEvents::default()).await?.call("dispatchGoo", []).await?;

    assert!(component.effects()["dispatches"].as_array().expect("a list of dispatches").contains(&json!({ "name": "goo", "params": ["car"] })));

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_server_dispatched_self_events_are_provided_to_frontend
#[laravel::test(app = create)]
async fn server_dispatched_self_events_are_provided_to_frontend(_app: Application) -> Result<()> {
    let component = livewire(ReceivesEvents::default()).await?.call("dispatchSelfGoo", []).await?;

    assert!(
        component.effects()["dispatches"]
            .as_array()
            .expect("a list of dispatches")
            .contains(&json!({ "self": true, "name": "goo", "params": ["car"] }))
    );

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_component_receives_events_dispatched_using_classname
#[laravel::test(app = create)]
async fn component_receives_events_dispatched_using_classname(_app: Application) -> Result<()> {
    let component = livewire(ReceivesEvents::default()).await?.call("dispatchToComponentUsingClassname", []).await?;

    // Upstream derives the name from the class; here the component's type carries it.
    assert!(
        component.effects()["dispatches"]
            .as_array()
            .expect("a list of dispatches")
            .contains(&json!({ "component": "it-can-receive-event-using-classname", "name": "foo", "params": ["test"] }))
    );

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_receive_event_with_refresh_attribute
#[laravel::test(app = create)]
async fn receive_event_with_refresh_attribute(_app: Application) -> Result<()> {
    let component = livewire(ReceivesEventUsingRefreshAttribute::default()).await?;
    assert_eq!(REFRESH_ATTRIBUTE_RENDERS.load(Ordering::SeqCst), 1);

    component.dispatch("bar", json!([])).await?;
    assert_eq!(REFRESH_ATTRIBUTE_RENDERS.load(Ordering::SeqCst), 2);

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_it_can_register_multiple_listeners_via_refresh_attribute
#[laravel::test(app = create)]
async fn it_can_register_multiple_listeners_via_refresh_attribute(_app: Application) -> Result<()> {
    let renders = &MULTIPLE_REFRESH_ATTRIBUTES_RENDERS;
    let component = livewire(ReceivesMultipleEventsUsingMultipleRefreshAttributes::default()).await?;
    assert_eq!(renders.load(Ordering::SeqCst), 1);

    let component = component.dispatch("foo", json!([])).await?;
    assert_eq!(renders.load(Ordering::SeqCst), 2);

    component.dispatch("bar", json!([])).await?;
    assert_eq!(renders.load(Ordering::SeqCst), 3);

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_it_can_register_multiple_listeners_via_single_refresh_attribute
#[laravel::test(app = create)]
async fn it_can_register_multiple_listeners_via_single_refresh_attribute(_app: Application) -> Result<()> {
    let renders = &SINGLE_REFRESH_ATTRIBUTE_RENDERS;
    let component = livewire(ReceivesMultipleEventsUsingSingleRefreshAttribute::default()).await?;
    assert_eq!(renders.load(Ordering::SeqCst), 1);

    let component = component.dispatch("foo", json!([])).await?;
    assert_eq!(renders.load(Ordering::SeqCst), 2);

    component.dispatch("bar", json!([])).await?;
    assert_eq!(renders.load(Ordering::SeqCst), 3);

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_it_can_register_multiple_listeners_via_refresh_attribute_userland
#[laravel::test(app = create)]
async fn it_can_register_multiple_listeners_via_refresh_attribute_userland(_app: Application) -> Result<()> {
    let renders = &USERLAND_REFRESH_ATTRIBUTES_RENDERS;
    let component = livewire(ReceivesMultipleEventsUsingMultipleUserlandRefreshAttributes::default()).await?;
    assert_eq!(renders.load(Ordering::SeqCst), 1);

    let component = component.dispatch("foo", json!([])).await?;
    assert_eq!(renders.load(Ordering::SeqCst), 2);

    component.dispatch("bar", json!([])).await?;
    assert_eq!(renders.load(Ordering::SeqCst), 3);

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_listener_must_resolve_to_a_method_on_the_component
#[laravel::test(app = create)]
async fn listener_must_resolve_to_a_method_on_the_component(_app: Application) -> Result<()> {
    // Upstream throws `EventHandlerDoesNotExist`; here the step fails as a call to any method
    // the component does not have.
    assert!(livewire(ReceivesEventWithMissingHandler::default()).await?.dispatch("bar", json!([])).await.is_err());

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_listen_for_dynamic_event_name
#[laravel::test(app = create)]
async fn listen_for_dynamic_event_name(_app: Application) -> Result<()> {
    let component = livewire(ListensForDynamicEventName { post: json!({ "id": 2 }), foo: json!("bar") }).await?;

    let component = component.dispatch("bar.2", json!(["baz"])).await?;

    assert_eq!(component.get("foo"), Some(json!("baz")));

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_listens_for_event_with_named_params
#[laravel::test(app = create)]
async fn listens_for_event_with_named_params(_app: Application) -> Result<()> {
    let component = livewire(ListensWithNamedParams { foo: "bar".to_owned() }).await?;

    let component = component.dispatch("bar", json!({ "game": "shmaz", "name": "baz" })).await?;

    assert_eq!(component.get("foo"), Some(json!("bazshmaz")));

    Ok(())
}

// upstream: src/Features/SupportEvents/UnitTest.php :: test_component_can_set_dynamic_listeners
#[laravel::test(app = create)]
async fn component_can_set_dynamic_listeners(_app: Application) -> Result<()> {
    livewire(ReceivesEventsWithDynamicListeners { listener: "bob".to_owned(), foo: String::new() })
        .await?
        .dispatch("bob", json!(["lob"]))
        .await?
        .assert_set("foo", "lob");

    Ok(())
}
