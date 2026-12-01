//! Translated from upstream `src/Mechanisms/Tests/DirectlyAssignComponentParametersAsPropertiesUnitTest.php`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};

use crate::common::create;

/// PHP: `ComponentWithDirectlyAssignedProperties`. Its view `show-name` is
/// `<span>{{ $name ?? '' }}</span>`.
#[derive(Default, Serialize, Deserialize)]
struct ComponentWithDirectlyAssignedProperties {
    foo: String,
    baz: String,
}

#[livewire::component]
impl ComponentWithDirectlyAssignedProperties {
    fn render(&self) -> Html {
        Html::raw(format!("<span>{}{}</span>", livewire::escape(&self.foo), livewire::escape(&self.baz)))
    }
}

/// PHP: `ComponentWithDirectlyAssignedPropertiesAndMountMethod`. PHP's `mount($foo, $baz)` gets
/// the parameters as arguments too; here `mount` takes none and reads the properties the caller set.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComponentWithDirectlyAssignedPropertiesAndMountMethod {
    foo: String,
    baz: String,
    foo_from_mount: String,
    baz_from_mount: String,
}

#[livewire::component]
impl ComponentWithDirectlyAssignedPropertiesAndMountMethod {
    fn mount(&mut self) {
        self.foo_from_mount = self.foo.clone();
        self.baz_from_mount = self.baz.clone();
    }

    fn render(&self) -> Html {
        let name = format!("{}{}{}{}", self.foo, self.baz, self.foo_from_mount, self.baz_from_mount);

        Html::raw(format!("<span>{}</span>", livewire::escape(&name)))
    }
}

// upstream: src/Mechanisms/Tests/DirectlyAssignComponentParametersAsPropertiesUnitTest.php :: test_parameters_are_directly_set_as_properties_without_mount_method
#[laravel::test(app = create)]
async fn parameters_are_directly_set_as_properties_without_mount_method(_app: Application) -> Result<()> {
    livewire(ComponentWithDirectlyAssignedProperties { foo: "bar".to_owned(), baz: "bob".to_owned() })
        .await?
        .assert_see("barbob");

    Ok(())
}

// upstream: src/Mechanisms/Tests/DirectlyAssignComponentParametersAsPropertiesUnitTest.php :: test_parameters_are_directly_set_as_properties_even_if_mount_method_accepts_them_too
#[laravel::test(app = create)]
async fn parameters_are_directly_set_as_properties_even_if_mount_method_accepts_them_too(_app: Application) -> Result<()> {
    livewire(ComponentWithDirectlyAssignedPropertiesAndMountMethod {
        foo: "bar".to_owned(),
        baz: "bob".to_owned(),
        ..Default::default()
    })
    .await?
    .assert_see("barbobbarbob");

    Ok(())
}
