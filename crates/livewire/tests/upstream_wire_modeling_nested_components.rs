//! Translated from upstream `src/Features/SupportWireModelingNestedComponents/UnitTest.php`.
//!
//! Upstream mounts a parent whose view holds `<livewire:child wire:model="foo" />`. Here the
//! parent's `render` binds the child with `context.child_model("child", Child { .. }, "foo")`.

mod common;

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::Context;
use livewire::testing::test as livewire;
use serde::{Deserialize, Serialize};

use crate::common::create;

/// PHP: the anonymous child whose root element is the `<select wire:model="value">` itself.
#[derive(Default, Serialize, Deserialize)]
struct SelectChild {
    value: String,
}

#[livewire::component(name = "select-child", modelable = ["value"])]
impl SelectChild {
    fn render(&self) -> Html {
        Html::raw(
            r#"<select wire:model="value">
    <option value="a">A</option>
    <option value="b">B</option>
</select>"#,
        )
    }
}

/// PHP: the anonymous child that wraps the `<select>` in a `<div>`.
#[derive(Default, Serialize, Deserialize)]
struct WrappedChild {
    value: String,
}

#[livewire::component(name = "wrapped-child", modelable = ["value"])]
impl WrappedChild {
    fn render(&self) -> Html {
        Html::raw(
            r#"<div>
    <select wire:model="value">
        <option value="a">A</option>
        <option value="b">B</option>
    </select>
</div>"#,
        )
    }
}

/// PHP: the anonymous parents, which differ only in the child they render.
#[derive(Default, Serialize, Deserialize)]
struct Parent {
    foo: String,
    wrapped: bool,
}

#[livewire::component(name = "parent")]
impl Parent {
    async fn render(&self, context: &Context<'_>) -> Result<Html> {
        // PHP: `<livewire:child wire:model="foo" />`.
        let child = if self.wrapped {
            context.child_model("child", WrappedChild::default(), "foo").await?
        } else {
            context.child_model("child", SelectChild::default(), "foo").await?
        };

        Ok(Html::raw(format!("<div>{child}</div>")))
    }
}

// upstream: src/Features/SupportWireModelingNestedComponents/UnitTest.php :: test_modelable_throws_when_root_element_has_wire_model
#[laravel::test(app = create)]
async fn modelable_throws_when_root_element_has_wire_model(_app: Application) -> Result<()> {
    let error = livewire(Parent { foo: String::new(), wrapped: false }).await.err().expect("mounting the parent should fail");

    // PHP: `ModelableRootHasWireModelException`.
    assert!(error.is::<livewire::ModelableRootHasWireModel>(), "{error}");

    Ok(())
}

// upstream: src/Features/SupportWireModelingNestedComponents/UnitTest.php :: test_modelable_works_when_input_is_wrapped_in_div
#[laravel::test(app = create)]
async fn modelable_works_when_input_is_wrapped_in_div(_app: Application) -> Result<()> {
    let component = livewire(Parent { foo: String::new(), wrapped: true }).await?.assert_see("A");

    // Not upstream: the child's root element is bound to the parent's property.
    let html = component.html();
    assert!(html.contains(r#"wire:model="$parent.foo""#), "{html}");
    assert!(html.contains(r#"x-modelable="$wire.value""#), "{html}");

    Ok(())
}
