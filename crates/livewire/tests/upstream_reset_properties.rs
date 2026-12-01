//! Translated from upstream `src/Concerns/Tests/ResetPropertiesUnitTest.php`.
//!
//! Nothing is translated yet. Every test drives `$this->reset(...)`, `$this->resetExcept(...)`
//! or `$this->pull(...)`, which put properties back to the values a new component has; there is
//! no such helper for components here. `test_can_reset_unset_properties` is skipped for good: it
//! asserts that a typed property without a default (`public int $notSet;`) is uninitialised
//! again after a reset, a state only PHP properties have.
