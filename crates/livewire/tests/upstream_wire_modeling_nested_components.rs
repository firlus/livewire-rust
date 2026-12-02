//! Translated from upstream `src/Features/SupportWireModelingNestedComponents/UnitTest.php`.
//!
//! Both upstream tests are pending: there is no `#[Modelable]` here yet. A parent cannot bind
//! one of its properties to a child's (`<livewire:child wire:model="foo" />`), so there is no
//! `bindings` entry in the child's snapshot, no `x-modelable` on its root element, and nothing
//! to refuse when that root element already has a `wire:model` of its own. See
//! `parity/reports/nesting_reactive_lazy.txt`.
