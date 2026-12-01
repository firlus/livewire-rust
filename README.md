# livewire-rust

A Rust server for [Livewire](https://github.com/livewire/livewire) 4 on [Laravel Rust](https://laravel.com/rust/docs/installation). The browser side is Livewire's own JavaScript, unchanged (`crates/livewire/public`, MIT, from v4.4.10); this crate implements the server half of its wire protocol.

It is not affiliated with or endorsed by the Livewire team. Early work in progress: not published, API unsettled.

## What works

- Components as plain structs implementing `livewire::Component`, with `boot`, `mount`, `render` and `call`
- Signed snapshots in Livewire's wire format, the update endpoint, the client script tag
- Method calls (`wire:click`), property updates (`wire:model`), `$set`, `$refresh`, locked properties
- Validation errors carried between requests, dispatched browser events, redirects, custom effects, responses without a re-render
- The request's session from inside a component (`livewire::session()`)
- `livewire::testing::test(..)` to drive a component in a test without a browser

`tests/transcript.rs` replays a session recorded from Livewire's PHP implementation: snapshot data, effects and HTML are identical.

Not yet: nested components, query string, file uploads, lazy loading, navigate, polling, and a macro for the method dispatch.

## Try it

```sh
cargo test --workspace
cd playground && cargo run -- serve   # then open http://127.0.0.1:8000/counter
```
