//! Translated upstream Livewire unit tests, one module per upstream test file.
//!
//! Each test names the upstream test it ports in an `// upstream:` line;
//! `parity/extract_ledger.py` reads those lines to mark ledger rows as ported.

mod lifecycle_hooks;

use laravel::testing::prelude::*;
use livewire::LivewireServiceProvider;

/// An application with Livewire and nothing else. Components driven through
/// `livewire::testing::test` need not be registered.
pub fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LivewireServiceProvider::new());
        })
        .create()
}
