//! Translated from upstream `src/Mechanisms/HandleComponents/NestingDepthUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::common::create;

/// PHP: `NestingDepthComponent`. `$data = []` is used as a map.
#[derive(Default, Serialize, Deserialize)]
struct NestingDepthComponent {
    data: Map<String, Value>,
}

#[livewire::component]
impl NestingDepthComponent {
    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Mechanisms/HandleComponents/NestingDepthUnitTest.php :: test_allows_property_paths_within_max_depth
#[laravel::test(app = create)]
async fn allows_property_paths_within_max_depth(_app: Application) -> Result<()> {
    // Upstream sets `livewire.payload.max_nesting_depth` to 10, which is its default.
    let component = livewire(NestingDepthComponent::default()).await?.set("data.level1.level2.level3", "nested value").await?; // 4 levels

    assert_eq!(component.get("data.level1.level2.level3"), Some(json!("nested value")));

    Ok(())
}
