//! Translated from upstream `src/Tests/PublicPropertyHydrationHooksUnitTest.php`.
//!
//! Nothing to translate. The one test, `test_public_properties_can_be_cast`, is marked skipped
//! upstream, and what it asserts is PHP classes: that properties come back from a snapshot as
//! `Carbon`, `Collection` and `Stringable` objects (`get_class`). A component here is a typed
//! struct, so a property's type cannot change between requests.
