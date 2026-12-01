//! Translated from upstream `src/Mechanisms/HandleComponents/Synthesizers/Tests/TypedPropertiesUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};

use crate::common::create;

/// PHP: `ComponentWithUninitializedTypedProperty`. Its view prints whether the property is set;
/// a Rust `String` always is, so the view shows the message.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithUninitializedTypedProperty {
    message: String,
}

#[livewire::component]
impl ComponentWithUninitializedTypedProperty {
    fn render(&self) -> Html {
        Html::raw(format!("<div>{}</div>", livewire::escape(&self.message)))
    }
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/Tests/TypedPropertiesUnitTest.php :: test_can_set_uninitialized_typed_properties
#[laravel::test(app = create)]
async fn can_set_uninitialized_typed_properties(_app: Application) -> Result<()> {
    let test_message = "hello world";

    livewire(ComponentWithUninitializedTypedProperty::default()).await?.set("message", test_message).await?.assert_set("message", test_message);

    Ok(())
}
