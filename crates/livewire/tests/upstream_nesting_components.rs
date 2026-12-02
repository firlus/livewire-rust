//! Translated from upstream `src/Features/SupportNestingComponents/UnitTest.php`.
//!
//! Upstream's views (`show-child`, `show-children`) and inline Blade become `render` methods
//! that call `context.child(key, ..)`. Upstream checks the record of a child by calling
//! `SupportNestingComponents::getPreviouslyRenderedChild` on a component whose store it filled
//! by hand. Here the check is private, and what it guards is the `children` entry of a snapshot
//! the browser sends back: the client rewrites that entry, so it is not signed. Those tests
//! post a snapshot with a rewritten entry to the update endpoint, which is why this file builds
//! its own application: the components must be registered.

use laravel::Result;
use laravel::testing::prelude::*;
use laravel::view::Html;
use livewire::testing::test as livewire;
use livewire::{Context, LivewireServiceProvider};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// PHP: `ChildComponentForNestingStub`. PHP's `mount($name)` only stores its parameter; here
/// the parent builds the child with it.
#[derive(Default, Serialize, Deserialize)]
struct ChildComponentForNestingStub {
    name: String,
}

#[livewire::component(name = "child")]
impl ChildComponentForNestingStub {
    fn render(&self) -> Html {
        Html::raw(format!("<span>Child: {}</span>", livewire::escape(&self.name)))
    }
}

/// PHP: `ParentComponentForNestingChildStub`, with the view `show-child`.
#[derive(Default, Serialize, Deserialize)]
struct ParentComponentForNestingChildStub {}

#[livewire::component(name = "parent")]
impl ParentComponentForNestingChildStub {
    async fn render(&self, context: &Context<'_>) -> Result<Html> {
        let child = context.child("child", ChildComponentForNestingStub { name: "foo".to_owned() }).await?;

        Ok(Html::raw(format!("<div>{child}</div>")))
    }
}

/// How a parent of several children builds each child's key.
#[derive(Default, Clone, Copy, Serialize, Deserialize)]
enum Keys {
    /// PHP: `key($child)` and `:wire:key="$child"`.
    #[default]
    Name,
    /// PHP: `:wire:key="str_pad($child, 5, '_', STR_PAD_BOTH)"`.
    Padded,
    /// Not upstream: keys with the characters the client's own bookkeeping uses.
    Odd,
}

impl Keys {
    fn of(self, child: &str) -> String {
        match self {
            Self::Name => child.to_owned(),
            Self::Padded => format!("{child:_^5}"),
            Self::Odd => format!("list:{child},\"<1> & 2\""),
        }
    }
}

/// PHP: `ParentComponentForNestingChildrenStub` (view `show-children`),
/// `ParentComponentForNestingChildrenWithWireKeyStub` and
/// `ParentComponentForNestingChildrenWithWireKeyHavingCommaStub`. The three differ only in the
/// Blade syntax that gives each child its key, so here they are one component with `keys`.
#[derive(Serialize, Deserialize)]
struct ParentComponentForNestingChildrenStub {
    children: Vec<String>,
    keys: Keys,
}

impl ParentComponentForNestingChildrenStub {
    fn with(keys: Keys) -> Self {
        Self { children: vec!["foo".to_owned()], keys }
    }
}

#[livewire::component(name = "parent-of-children")]
impl ParentComponentForNestingChildrenStub {
    pub fn set_children(&mut self, children: Vec<String>) {
        self.children = children;
    }

    async fn render(&self, context: &Context<'_>) -> Result<Html> {
        let mut children = String::new();
        for child in &self.children {
            let key = self.keys.of(child);
            children.push_str(&context.child(&key, ChildComponentForNestingStub { name: child.clone() }).await?.to_string());
        }

        Ok(Html::raw(format!("<div>{children}</div>")))
    }
}

/// PHP: `ParentComponentForSkipRenderStub`.
#[derive(Default, Serialize, Deserialize)]
struct ParentComponentForSkipRenderStub {}

#[livewire::component(name = "parent-skipping")]
impl ParentComponentForSkipRenderStub {
    pub fn skip(&mut self, effects: &mut livewire::Effects) {
        effects.skip_render();
    }

    async fn render(&self, context: &Context<'_>) -> Result<Html> {
        let child = context.child("child", ChildComponentForNestingStub { name: "foo".to_owned() }).await?;

        Ok(Html::raw(format!("<div>{child}</div>")))
    }
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(
                LivewireServiceProvider::new()
                    .component::<ChildComponentForNestingStub>()
                    .component::<ParentComponentForNestingChildStub>()
                    .component::<ParentComponentForNestingChildrenStub>()
                    .component::<ParentComponentForSkipRenderStub>(),
            );
        })
        .create()
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_parent_renders_child
#[laravel::test(app = create)]
async fn parent_renders_child(_app: Application) -> Result<()> {
    let component = livewire(ParentComponentForNestingChildStub::default()).await?;

    assert!(component.html().contains("Child: foo"));

    Ok(())
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_parent_renders_stub_element_in_place_of_child_on_subsequent_renders
#[laravel::test(app = create)]
async fn parent_renders_stub_element_in_place_of_child_on_subsequent_renders(_app: Application) -> Result<()> {
    let component = livewire(ParentComponentForNestingChildStub::default()).await?;

    assert!(component.html().contains("Child: foo"));

    let component = component.call("$refresh", []).await?;

    assert!(!component.html().contains("Child: foo"));

    Ok(())
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_stub_element_root_element_matches_original_child_component_root_element
#[laravel::test(app = create)]
async fn stub_element_root_element_matches_original_child_component_root_element(_app: Application) -> Result<()> {
    let component = livewire(ParentComponentForNestingChildStub::default()).await?;

    assert!(component.html().contains("span"));
    let child_id = component.snapshot().memo["children"]["child"][1].as_str().unwrap().to_owned();

    let component = component.call("$refresh", []).await?;

    assert!(component.html().contains("span"));
    // Upstream only looks for "span"; the whole stub is the child's root tag, id, name and key.
    assert!(
        component.html().contains(&format!(r#"><span wire:id="{child_id}" wire:name="child" wire:key="child"></span></div>"#)),
        "{}",
        component.html()
    );

    Ok(())
}

/// The three loop tests assert the same thing; only the key of each child differs.
async fn tracks_children_inside_a_loop(keys: Keys) -> Result<()> {
    let component = livewire(ParentComponentForNestingChildrenStub::with(keys)).await?;

    assert!(component.html().contains("Child: foo"));
    let children = component.snapshot().memo["children"].clone();
    assert_eq!(children.as_object().unwrap().keys().collect::<Vec<_>>(), [&keys.of("foo")]);
    assert_eq!(children[keys.of("foo")][0], "span");

    let component = component.call("setChildren", [json!(["foo", "bar"])]).await?;
    assert!(!component.html().contains("Child: foo"));
    assert!(component.html().contains("Child: bar"));
    // The child the browser already has keeps its record; the new one is added.
    let after = component.snapshot().memo["children"].clone();
    assert_eq!(after[keys.of("foo")], children[keys.of("foo")]);
    assert_eq!(after.as_object().unwrap().len(), 2);
    assert_eq!(after[keys.of("bar")][0], "span");

    let component = component.call("setChildren", [json!(["foo", "bar"])]).await?;
    assert!(!component.html().contains("Child: foo"));
    assert!(!component.html().contains("Child: bar"));
    assert_eq!(component.snapshot().memo["children"], after);
    assert_eq!(component.html().matches("<span wire:id=").count(), 2);

    Ok(())
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_parent_tracks_subsequent_renders_of_children_inside_a_loop
#[laravel::test(app = create)]
async fn parent_tracks_subsequent_renders_of_children_inside_a_loop(_app: Application) -> Result<()> {
    tracks_children_inside_a_loop(Keys::Name).await
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_parent_tracks_subsequent_renders_of_children_inside_a_loop_with_colon_wire_key_syntax
#[laravel::test(app = create)]
async fn parent_tracks_subsequent_renders_of_children_inside_a_loop_with_colon_wire_key_syntax(_app: Application) -> Result<()> {
    tracks_children_inside_a_loop(Keys::Name).await
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_parent_tracks_subsequent_renders_of_children_inside_a_loop_with_colon_wire_key_having_comma
#[laravel::test(app = create)]
async fn parent_tracks_subsequent_renders_of_children_inside_a_loop_with_colon_wire_key_having_comma(_app: Application) -> Result<()> {
    assert_eq!(Keys::Padded.of("foo"), "_foo_");

    tracks_children_inside_a_loop(Keys::Padded).await
}

/// Not upstream: keys with colons, commas, quotes and markup are tracked like any other, and
/// are escaped where they go into HTML.
#[laravel::test(app = create)]
async fn children_with_unusual_keys_are_tracked(_app: Application) -> Result<()> {
    tracks_children_inside_a_loop(Keys::Odd).await?;

    let component = livewire(ParentComponentForNestingChildrenStub::with(Keys::Odd)).await?;
    assert!(component.html().contains(r#"wire:key="list:foo,&quot;&lt;1&gt; &amp; 2&quot;""#), "{}", component.html());
    let component = component.refresh().await?;
    assert!(component.html().contains(r#"wire:key="list:foo,&quot;&lt;1&gt; &amp; 2&quot;"></span>"#), "{}", component.html());

    Ok(())
}

/// Not upstream: a child the parent no longer renders leaves the parent's record, and is
/// mounted afresh, with a new id, when it comes back.
#[laravel::test(app = create)]
async fn a_removed_child_is_forgotten_and_mounted_again_when_it_returns(_app: Application) -> Result<()> {
    let component = livewire(ParentComponentForNestingChildrenStub::with(Keys::Name)).await?;
    let first_id = component.snapshot().memo["children"]["foo"][1].clone();

    let component = component.call("setChildren", [json!([])]).await?;
    // Like PHP, an empty map is written as an empty list.
    assert_eq!(component.snapshot().memo["children"], json!([]));

    let component = component.call("setChildren", [json!(["foo"])]).await?;
    assert!(component.html().contains("Child: foo"));
    assert_ne!(component.snapshot().memo["children"]["foo"][1], first_id);

    Ok(())
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_parent_keeps_rendered_children_even_when_skipped_rendering
#[laravel::test(app = create)]
async fn parent_keeps_rendered_children_even_when_skipped_rendering(_app: Application) -> Result<()> {
    let component = livewire(ParentComponentForSkipRenderStub::default()).await?;

    let children = component.snapshot().memo["children"].clone();
    assert_eq!(children["child"][0], "span");

    let component = component.call("skip", []).await?.assert_render_skipped();

    assert_eq!(component.snapshot().memo["children"], children);

    // Not upstream: a call the client marked as renderless keeps them as well.
    let component = component.update(Map::new(), vec![livewire::Call::new("$refresh", []).renderless()]).await?;
    assert_eq!(component.snapshot().memo["children"], children);

    Ok(())
}

/// Sends a parent back to the update endpoint with the record of its child rewritten, as a
/// tampering client could: the `children` entry of a snapshot is not signed.
async fn refresh_with_child_record(app: &Application, record: Value) -> Result<laravel::testing::TestResponse> {
    let parent = livewire(ParentComponentForNestingChildStub::default()).await?;
    let mut snapshot: Value = serde_json::from_str(parent.encoded()).unwrap();
    snapshot["memo"]["children"] = json!({ "child": record });

    Ok(app
        .post(livewire::UPDATE_URI)
        .header("X-Livewire", "true")
        .json(json!({ "components": [{
            "snapshot": snapshot.to_string(),
            "updates": {},
            "calls": [{ "method": "$refresh", "params": [], "metadata": {} }],
        }] }))
        .await)
}

/// A rewritten record is refused: the request fails, and none of the record reaches a page.
async fn assert_child_record_refused(app: &Application, record: Value, message: &str) -> Result<()> {
    let response = refresh_with_child_record(app, record.clone()).await?;

    assert_eq!(response.status().as_u16(), 419, "{record}: {}", response.text());
    assert!(response.text().contains(message), "{record}: {}", response.text());
    assert!(!response.text().contains("wire:id"), "{record}: {}", response.text());

    Ok(())
}

/// A record this server could have written is used for the stub as it is, and kept.
async fn assert_child_record_accepted(app: &Application, tag: &str, id: &str) -> Result<()> {
    let response = refresh_with_child_record(app, json!([tag, id])).await?;
    response.assert_ok();
    let body = response.json();

    let html = body["components"][0]["effects"]["html"].as_str().unwrap();
    assert!(html.contains(&format!(r#"<{tag} wire:id="{id}" wire:name="child" wire:key="child"></{tag}>"#)), "{html}");
    let snapshot: Value = serde_json::from_str(body["components"][0]["snapshot"].as_str().unwrap()).unwrap();
    assert_eq!(snapshot["memo"]["children"]["child"], json!([tag, id]));

    Ok(())
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_child_tag_name_with_xss_payload_throws_exception
#[laravel::test(app = create)]
async fn child_tag_name_with_xss_payload_throws_exception(app: Application) -> Result<()> {
    assert_child_record_refused(&app, json!(["div onclick=alert(1)", "valid-id"]), "Invalid Livewire child tag name").await?;
    // Not upstream: more ways to leave the tag.
    for tag in ["div>", "div/", "div\"", "<script", "div\n", "", "-div", "dïv", "div:x", "div.x"] {
        assert_child_record_refused(&app, json!([tag, "valid-id"]), "Invalid Livewire child tag name").await?;
    }

    Ok(())
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_child_tag_name_with_spaces_throws_exception
#[laravel::test(app = create)]
async fn child_tag_name_with_spaces_throws_exception(app: Application) -> Result<()> {
    assert_child_record_refused(&app, json!(["div class=injected", "valid-id"]), "Invalid Livewire child tag name").await
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_child_tag_name_starting_with_number_throws_exception
#[laravel::test(app = create)]
async fn child_tag_name_starting_with_number_throws_exception(app: Application) -> Result<()> {
    assert_child_record_refused(&app, json!(["1div", "valid-id"]), "Invalid Livewire child tag name").await
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_child_id_with_invalid_characters_throws_exception
#[laravel::test(app = create)]
async fn child_id_with_invalid_characters_throws_exception(app: Application) -> Result<()> {
    assert_child_record_refused(
        &app,
        json!(["div", "id<script>alert(1)</script>"]),
        "Invalid Livewire child component ID format",
    )
    .await?;
    // Not upstream: more ways to leave the attribute, and ids that are no ids.
    for id in ["a\"b", "a b", "a'b", "a>b", "a&b", "", "a_b", "a.b", "ä", "a\n"] {
        assert_child_record_refused(&app, json!(["div", id]), "Invalid Livewire child component ID format").await?;
    }

    Ok(())
}

/// Not upstream: a record that is not a `[tag, id]` pair of strings is refused as well.
#[laravel::test(app = create)]
async fn child_record_of_the_wrong_shape_is_refused(app: Application) -> Result<()> {
    for record in [json!("div"), json!(["div"]), json!(["div", 1]), json!([1, "valid-id"]), json!(null), json!({ "0": "div", "1": "id" })] {
        assert_child_record_refused(&app, record, "Invalid Livewire child component record").await?;
    }

    Ok(())
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_valid_custom_element_tag_names_are_allowed
#[laravel::test(app = create)]
async fn valid_custom_element_tag_names_are_allowed(app: Application) -> Result<()> {
    assert_child_record_accepted(&app, "my-custom-element", "valid-id-123").await
}

// upstream: src/Features/SupportNestingComponents/UnitTest.php :: test_valid_standard_html_tags_are_allowed
#[laravel::test(app = create)]
async fn valid_standard_html_tags_are_allowed(app: Application) -> Result<()> {
    for tag in ["div", "span", "section", "article", "h1", "p", "ul", "li"] {
        assert_child_record_accepted(&app, tag, "valid-id").await?;
    }

    Ok(())
}
