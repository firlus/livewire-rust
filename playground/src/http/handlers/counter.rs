use laravel::view::Html;

use crate::livewire::Counter;

pub async fn show() -> laravel::Result<Html> {
    let counter = livewire::mount(Counter::default()).await?;
    let scripts = livewire::scripts()?;

    Ok(Html::raw(format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Counter</title></head><body>{counter}{scripts}</body></html>"
    )))
}
