use laravel::view::Html;
use livewire::{Component, Context, Effects};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Counter {
    pub count: i64,
    pub name: String,
}

impl Component for Counter {
    const NAME: &'static str = "counter";

    async fn render(&self, _: &Context<'_>) -> laravel::Result<Html> {
        Ok(Html::raw(format!(
            r#"<div>
    <button type="button" wire:click="decrement">-</button>
    <strong data-testid="count">{count}</strong>
    <button type="button" wire:click="increment">+</button>
    <p><input type="text" wire:model.live="name" placeholder="Your name"> <span data-testid="greeting">Hello, {name}!</span></p>
</div>"#,
            count = self.count,
            name = livewire::escape(&self.name),
        )))
    }

    async fn call(&mut self, method: &str, _params: &[Value], _effects: &mut Effects) -> laravel::Result<Value> {
        match method {
            "increment" => self.count += 1,
            "decrement" => self.count -= 1,
            _ => return Err(livewire::unknown_method(Self::NAME, method)),
        }

        Ok(Value::Null)
    }
}
