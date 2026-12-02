# Translating upstream Livewire tests

How a Livewire PHPUnit test becomes a Rust test here. Extend this file when a new PHP pattern gets its first Rust form.

## Where tests go

| Upstream | Here |
|---|---|
| `src/Features/SupportLifecycleHooks/UnitTest.php` | `crates/livewire/tests/upstream_lifecycle_hooks.rs` |
| a test-local component class | a struct in the same Rust file, with a doc comment naming the PHP class |

One Rust test file per upstream file, each its own test target so files can be written and run independently: `cargo test -p livewire-rust --test upstream_lifecycle_hooks`. File names drop `Support` and `UnitTest`. Each file starts with `mod common;` and uses `common::create`.

## Claiming a test

```rust
// upstream: src/Features/SupportLifecycleHooks/UnitTest.php :: test_mount_hook
#[laravel::test(app = create)]
async fn mount_hook(_app: Application) -> Result<()> {
```

Then run `python3 parity/extract_ledger.py`. The Rust function is the upstream name without `test_`.

Every row of scope `m2` must end as one of:

- `ported` — claimed by a Rust test that asserts the same behaviour.
- `adapted` — claimed, but something had to differ. Set it with `python3 parity/mark.py adapted "<what differs>" <file> <test>`.
- `skipped` — nothing to port. Set it with `python3 parity/mark.py skipped "<why>" <file> <test>...`.

Skip a test only when what it asserts cannot exist here, and say why in terms of the mechanism: PHP traits, container injection, Blade views, Eloquent models, PHP type juggling. A missing feature is `pending`, not `skipped`.

## Components

```php
class Counter extends Component
{
    public $count = 0;
    protected $secret = '';

    public function mount() { ... }
    public function increment($by = 1) { $this->count += $by; }
    protected function helper() { ... }
    public function render() { return '<div></div>'; }
}
```
```rust
/// PHP: `Counter`.
#[derive(Default, Serialize, Deserialize)]
struct Counter {
    count: i64,
    #[serde(skip)]
    secret: String,
}

#[livewire::component]
impl Counter {
    fn mount(&mut self) { ... }

    pub fn increment(&mut self, by: Option<i64>) {
        self.count += by.unwrap_or(1);
    }

    fn helper(&self) { ... }

    fn render(&self) -> Html {
        Html::raw("<div></div>")
    }
}
```

- Public properties are the struct's serialised fields. Protected properties are `#[serde(skip)]` fields: like PHP's, they do not survive between requests.
- Property names the browser sees are the field names. Use `#[serde(rename_all = "camelCase")]` when the PHP property is camel case.
- `pub` methods can be called from the browser under their camel-case name. Methods that are not `pub` cannot, like protected PHP methods.
- An argument with a PHP default becomes `Option<T>`.
- A method that needs to dispatch, redirect, add errors or skip rendering takes `effects: &mut Effects`.
- Hooks are recognised by name: `boot`, `mount`, `hydrate`, `booted`, `updating`, `updated`, `rendering`, `rendered`, `dehydrate`, and per property `updating_foo`, `updated_foo`, `hydrate_foo`, `dehydrate_foo`. `updatedBarBaz` for the path `bar.baz` is `updated_bar_baz` and gets no key; `updated_bar` gets the key `baz`.
- `render` takes `&self`, so it cannot change the component. Where PHP assigns a property inside `render()`, do it in `rendering`.
- A PHP type untyped or mixed (`public $foo;`) is `serde_json::Value`; an array used as a map is `Map<String, Value>` or `Value`.

## Driving a component

| PHP | Rust |
|---|---|
| `Livewire::test(Counter::class)` | `livewire(Counter::default()).await?` with `use livewire::testing::test as livewire;` |
| `Livewire::test(Counter::class, ['count' => 5])` | `livewire(Counter { count: 5, ..Default::default() }).await?` — the caller builds the component; `mount` takes no parameters |
| `->call('increment', 5)` | `.call("increment", [json!(5)]).await?` |
| `->set('count', 5)` | `.set("count", 5).await?` |
| `->call('$refresh')` | `.call("$refresh", []).await?` or `.refresh().await?` |
| `->assertSet('count', 5)` / `assertSetStrict` | `.assert_set("count", 5)` — always strict |
| `->assertNotSet(...)` | `.assert_not_set(...)` |
| `->assertSee(...)` / `assertSeeHtml` | `.assert_see(...)` / `.assert_see_html(...)` |
| `->assertDispatched('name')` | `.assert_dispatched("name")` |
| `->assertHasErrors(['foo'])` / `assertHasNoErrors()` | `.assert_has_errors(&["foo"])` / `.assert_has_no_errors()` |
| `$component->count` / `->get('count')` | `component.get("count")` (an `Option<Value>`) |
| `$component->instance()` | `component.instance()` |
| an exception from a step (`$this->expectException(...)`) | `assert!(component.call("x", []).await.is_err())` |

Tests need an application for the signing key: `#[laravel::test(app = create)]` with `mod common;` and `use crate::common::create;`. Components driven through `livewire(...)` need not be registered.

PHP's loose comparisons (`assertEquals(true, 1)`) become exact ones with the actual value.

## More of the API

Read `crates/livewire/src/lib.rs` for the full list of exports. The ones translated tests need most:

| PHP | Rust |
|---|---|
| `$this->dispatch('name', key: $v)` | `effects.dispatch("name", json!({ "key": v }))`; positional params are a JSON list |
| `->dispatch(...)->self()` / `->to(Other::class)` | `effects.dispatch_self(..)` / `effects.dispatch_to("other-name", ..)` |
| `#[On('event')] public function handle($x)` | `#[on("event")] pub fn handle(&mut self, x: T)` inside the `#[livewire::component]` block |
| `->dispatch('event', ...)` on the test (fire an event at the component) | `.dispatch("event", json!([...])).await?` |
| `$this->redirect('/url')` / `redirect('/url', navigate: true)` | `effects.redirect("/url")` / `effects.redirect_navigate("/url")` |
| `$this->skipRender()` / `skipRender($html)` / `#[Renderless]` | `effects.skip_render()` / `effects.skip_render_with(html)` / `#[renderless]` on the method |
| `wire:click.renderless` (call metadata) | `Call::new("method", []).renderless()` |
| several calls in one request | `.update(Map::new(), vec![Call::new("a", []), Call::new("b", [])]).await?` |
| `$this->addError('foo', 'msg')`, `resetErrorBag()` | `effects.add_error("foo", "msg")`, `effects.clear_errors([])` |
| effects inside a hook (`mount`, `updated`, …) | declare `effects: &mut Effects` on the hook, or call `livewire::effects()` |
| `$this->validate()` with `rules()` | `fn rules(&self) -> Rules` in the block, then `livewire::validate(self)?` |
| `$this->validate(['foo' => 'required\|min:2'])` | `livewire::validate_with(self, Rules::new().field("foo", "required\|min:2"))?` |
| `$this->validateOnly($field)` | `livewire::validate_only(self, path)?` |
| custom messages / attributes | `Rules::new()...message("foo.required", "...").attribute("foo", "Foo")` |
| `#[Validate('required')]` on a property (validates on update) | a rule in `rules()` plus `fn updated(&mut self, path: &str) -> Result<()> { livewire::validate_only(self, path).map(\|_\| ()) }`; mark the row `adapted` |
| `->assertHasErrors(['foo' => 'required'])` | `.assert_has_error("foo", "required")` |
| `->assertHasErrors(['foo' => 'The message.'])` | `.assert_has_error("foo", "The message.")` |
| `->assertHasNoErrors('foo')` / `(['foo' => 'required'])` | `.assert_has_no_error("foo")` / `.assert_has_no_error_rule("foo", "required")` |
| `->assertOnlyHasErrors([...])` | `.assert_only_has_errors(&[...])` |
| `->assertRedirect()` / `assertRedirect('/x')` / `assertNoRedirect()` | `.assert_redirect()` / `.assert_redirect_to("/x")` / `.assert_no_redirect()` |
| `->assertStatus(404)`, `assertNotFound()`, `assertForbidden()`, `assertUnauthorized()` | on the step before `?`: `livewire(X::default()).await.assert_not_found()`, `.call("x", []).await.assert_forbidden()` with `use livewire::testing::Step;` |
| `->assertRenderSkipped()` / `assertRenderNotSkipped()` | `.assert_render_skipped()` / `.assert_render_not_skipped()` |
| `->assertDispatched('e', key: v)` / with a closure | `.assert_dispatched_with("e", json!({..}))` / `.assert_dispatched_where("e", \|name, params\| ..)` |
| `->assertNotDispatched('e')` | `.assert_not_dispatched("e")` |
| `->assertDispatchedTo(X::class, 'e')` | `.assert_dispatched_to("x-name", "e")` |
| `->assertSet('x', fn ($v) => ..)`, `assertReturned(fn ..)` | `.assert_set_where("x", \|v\| ..)`, `.assert_returned_where(\|v\| ..)` |
| `->assertCount('items', 3)` | `.assert_count("items", 3)` |
| `$this->get('/page')->assertSeeLivewire('name')` | `app.get("/page").await.assert_see_livewire("name")` with `use livewire::testing::SeesLivewire;` |
| `Livewire::withQueryParams(['q' => 'x'])->test(X::class)` | `livewire::testing::test_with_query(X::default(), "q=x").await?` |
| `#[Url]`, `#[Url(as: 'q', history: true, keep: true, except: '')]` | `#[livewire::component(url = [Url::new("search").alias("q").history().keep().except("")])]` |
| `$this->reset('a', 'b')`, `reset()`, `resetExcept('a')` | `livewire::reset(self, &["a", "b"])?`, `livewire::reset_all(self)?`, `livewire::reset_except(self, &["a"])?` (the component needs `Default`) |
| `$this->pull('a')`, `pull()`, `pull(['a','b'])` | `livewire::pull(self, "a")?`, `livewire::pull_all(self, &[])?`, `livewire::pull_all(self, &["a", "b"])?` |
| `$this->fill([...])`, `all()`, `only([...])`, `except([...])` | `livewire::fill(self, &values)?`, `livewire::all(self)?`, `livewire::only(self, &[..])?`, `livewire::except(self, &[..])?` |
| `exception($e, $stopPropagation)` hook | `fn exception(&mut self, error: &laravel::Error) -> bool` (return `true` to stop it) |
| `#[Locked]` on a nested path | `locked = ["form.id"]` |
| config `livewire.payload.max_calls` etc. | build the app with `.with_config(\|config, _\| config.section_mut::<livewire::LivewireConfig>().max_calls = Some(3))` |

More, added later:

| PHP | Rust |
|---|---|
| a child component in a view (`<livewire:child :key="..." />`, `@livewire(...)`) | `context.child("key", Child { .. }).await?` inside an async `render(&self, context: &Context<'_>) -> Result<Html>`; lazy and deferred: `context.lazy_child(..)`, `context.deferred_child(..)` |
| `#[Reactive]` on a property | `#[livewire::component(reactive = ["prop"])]`; needs a request that carries parent and child, see `crates/livewire/tests/nesting.rs` |
| `Livewire::test(X::class, ['lazy' => true])` | `livewire::testing::test_lazy(X::default()).await?`, then `.call("__lazyLoad", []).await?` |
| `placeholder()` | `fn placeholder(&self) -> Html` in the block |
| a method returning `redirect('/x')` | a method returning `laravel::http::Redirect` (`Redirect::to("/x")`) |
| config `livewire.render_on_redirect` | `LivewireConfig::render_on_redirect` |
| a class-level `#[On('event')]` (re-render on the event) | `#[livewire::component(refresh_on = ["event"])]` |
| `#[On('post-updated.{post.id}')]` | the same string in `#[on("...")]`; `{path}` is read from the component's properties |
| a component as a route's response, with `mount` redirecting | a route handler returning `livewire::response(X::default()).await` |
| `$validator->sometimes(field, rules, fn ($input) => ..)` | `Rules::new().field_when(field, rules, \|state\| ..)` |
| `withValidator(fn ($v) => $v->after(..))` | `Rules::new()...after(\|state, failures\| failures.add("path", "message"))` |
| `prepareForValidation()` | `Rules::new()...prepare(\|data\| { data.insert(..); })` |
| `$validationCustomValues` | `Rules::new()...value("field", "value", "shown as")` |
| rules `alpha_dash`, `required_without`, `in_array`, `gte` | the same names in the string syntax |
| `MissingRulesException` | `error.is::<livewire::MissingRules>()` |
| `assertHasErrors(['items.*.name'])` | wildcards work in `assert_has_errors` and `assert_has_no_error` |

Requests to the HTTP endpoint need the client's header: `app.post(livewire::UPDATE_URI).header("X-Livewire", "true").json(..)`. The signed snapshot of a component under test is `component.encoded()`.

Errors are typed where upstream throws a named exception: `error.is::<livewire::CannotUpdateLockedProperty>()`, `CorruptComponentPayload`, `MethodNotFound`, `PayloadTooLarge`, `TooManyComponents`, `TooManyCalls`, `PathTooDeep`, `TooManyInvalidRequests`.

## What stays in src

Translating tests must not change `crates/livewire/src` unless the test exposes a real gap. When it does, keep the row `pending`, say what is missing, and move on.
