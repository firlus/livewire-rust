//! Shared by the translated upstream tests (`tests/upstream_*.rs`).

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
