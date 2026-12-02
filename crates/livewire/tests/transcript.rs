//! Replays a session recorded from Livewire's PHP implementation and checks that this server
//! answers the same way.
//!
//! `golden/CounterHost.json` is written by the oracle app in the filarust repository
//! (`parity/oracle`, fixture `App\Oracle\CounterHost`), which runs real Livewire 4. Each entry
//! holds the step taken and the snapshot data, memo and effects PHP produced for it.

use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::Testable;
use livewire::{Component, Context, Effects, LivewireServiceProvider};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// PHP: `App\Oracle\CounterHost`.
#[derive(Serialize, Deserialize)]
struct CounterHost {
    count: i64,
    history: Vec<i64>,
    settings: Map<String, Value>,
}

impl Default for CounterHost {
    fn default() -> Self {
        let Value::Object(settings) = json!({ "step": 1, "labels": { "up": "+" } }) else { unreachable!() };

        Self { count: 0, history: Vec::new(), settings }
    }
}

impl Component for CounterHost {
    const NAME: &'static str = "app.oracle.counter-host";

    async fn render(&self, _: &Context<'_>) -> laravel::Result<Html> {
        Ok(Html::raw(format!(r#"<div><button wire:click="increment">+</button><span>Count: {}</span></div>"#, self.count)))
    }

    async fn call(&mut self, method: &str, params: &[Value], effects: &mut Effects) -> laravel::Result<Value> {
        match method {
            "increment" => {
                self.history.push(self.count);
                self.count += params.first().and_then(Value::as_i64).unwrap_or(1);
                Ok(json!(self.count))
            }
            "announce" => {
                effects.dispatch("counted", json!({ "count": self.count }));
                Ok(Value::Null)
            }
            _ => Err(livewire::unknown_method(Self::NAME, method)),
        }
    }
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new().component::<CounterHost>());
        })
        // The oracle was recorded at this address, and a snapshot remembers where it was made.
        .with_config(|config, _| config.app.url = "http://localhost:8000".to_owned())
        .create()
}

/// Whether a key was added by Filament, which is installed in the oracle app, not by Livewire.
fn from_filament(key: &str) -> bool {
    key.starts_with("filament") || key == "partials"
}

fn without_filament(value: &Value) -> Map<String, Value> {
    value.as_object().expect("an object").iter().filter(|(key, _)| !from_filament(key)).map(|(key, value)| (key.clone(), value.clone())).collect()
}

/// Checks the component's snapshot and last effects against one recorded step.
#[track_caller]
fn assert_matches(component: &Testable<CounterHost>, snapshot: &livewire::Snapshot, recorded: &Value, oracle_id: &str) {
    let step = &recorded["step"];

    // The data, in Livewire's tuple encoding.
    assert_eq!(Value::Object(snapshot.data.clone()), recorded["state"], "snapshot data after {step}");

    // The memo: everything this server writes must be what PHP writes. The id is random, and
    // the path and route are where PHP's test harness mounted the component: it makes up a
    // route, where this one mounts without any.
    let expected_memo = without_filament(&recorded["memo"]);
    for (key, value) in &snapshot.memo {
        if key != "id" && key != "path" && key != "route" {
            assert_eq!(Some(value), expected_memo.get(key), "memo `{key}` after {step}");
        }
    }
    let missing: Vec<&str> = expected_memo.keys().map(String::as_str).filter(|key| !snapshot.memo.contains_key(*key)).collect();
    assert_eq!(missing, Vec::<&str>::new(), "memo entries missing after {step}");

    // The effects, with the HTML compared as text: both sides render the same template.
    if step.is_null() {
        return;
    }
    let mut expected = without_filament(&recorded["effects"]);
    let mut actual = component.effects().as_object().expect("effects are an object").clone();
    let expected_html = expected.remove("html").map(|html| html.as_str().unwrap().replace(oracle_id, "{id}"));
    let actual_html = actual.remove("html").map(|html| html.as_str().unwrap().replace(component.id(), "{id}"));
    assert_eq!(actual_html, expected_html, "html after {step}");
    assert_eq!(Value::Object(actual), Value::Object(expected), "effects after {step}");
}

#[laravel::test(app = create)]
async fn the_server_answers_like_livewires_php_implementation(_app: Application) -> laravel::Result<()> {
    let golden: Value = serde_json::from_str(include_str!("golden/CounterHost.json")).unwrap();
    assert_eq!(golden["name"], CounterHost::NAME);
    assert!(golden["livewire"].as_str().unwrap().starts_with("v4."));
    let oracle_id = golden["id"].as_str().unwrap();
    let renders = golden["renders"].as_array().unwrap();

    let mut component = livewire::testing::test(CounterHost::default()).await?;
    assert_matches(&component, component.snapshot(), &renders[0], oracle_id);

    for recorded in &renders[1..] {
        let step = &recorded["step"];
        if let Some(values) = step.get("set").and_then(Value::as_object) {
            component = component.set_many(values.clone()).await?;
        }
        if let Some(call) = step.get("call").and_then(Value::as_array) {
            let method = call[0].as_str().unwrap();
            component = component.call(method, call[1].as_array().unwrap().clone()).await?;
        }

        let snapshot = component.snapshot().clone();
        assert_matches(&component, &snapshot, recorded, oracle_id);
    }

    Ok(())
}
