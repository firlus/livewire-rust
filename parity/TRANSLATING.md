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

## What stays in src

Translating tests must not change `crates/livewire/src` unless the test exposes a real gap. When it does, keep the row `pending`, say what is missing, and move on.
