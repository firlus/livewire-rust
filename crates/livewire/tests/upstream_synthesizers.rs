//! Translated from upstream `src/Mechanisms/HandleComponents/Synthesizers/UnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};

use crate::common::create;

/// PHP: `ComponentWithCollectionProperty`. A `Collection` of strings is a `Vec<String>`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithCollectionProperty {
    items: Vec<String>,
}

#[livewire::component]
impl ComponentWithCollectionProperty {
    fn mount(&mut self) {
        self.items = vec!["foo".to_owned(), "bar".to_owned()];
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

/// PHP: `CustomCollection`, a subclass of `Collection`.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct CustomCollection(Vec<String>);

/// PHP: `ComponentWithCustomCollectionProperty`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithCustomCollectionProperty {
    items: CustomCollection,
}

#[livewire::component]
impl ComponentWithCustomCollectionProperty {
    fn mount(&mut self) {
        self.items = CustomCollection(vec!["foo".to_owned(), "bar".to_owned()]);
    }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/UnitTest.php :: test_collection_synth_hydrates_a_collection
#[laravel::test(app = create)]
async fn collection_synth_hydrates_a_collection(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithCollectionProperty::default())
        .await?
        .assert_set("items", ["foo", "bar"])
        .call("$refresh", [])
        .await?
        .assert_set("items", ["foo", "bar"]);
    assert_eq!(component.instance().items, ["foo", "bar"]);

    Ok(())
}

// upstream: src/Mechanisms/HandleComponents/Synthesizers/UnitTest.php :: test_collection_synth_hydrates_a_custom_collection_subclass
#[laravel::test(app = create)]
async fn collection_synth_hydrates_a_custom_collection_subclass(_app: Application) -> Result<()> {
    let component = livewire(ComponentWithCustomCollectionProperty::default()).await?.call("$refresh", []).await?;

    // The property comes back as the custom collection type, not as a plain list.
    assert_eq!(component.instance().items, CustomCollection(vec!["foo".to_owned(), "bar".to_owned()]));

    Ok(())
}
