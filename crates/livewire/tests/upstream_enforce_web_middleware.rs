//! Translated from upstream `src/Mechanisms/HandleRequests/EnforceWebMiddlewareUnitTest.php`.
//!
//! No test is translated yet: all four are pending. Upstream adds the `web` middleware group
//! to a custom update route that lacks it, without duplicating it and without dropping the
//! route's own middleware. There is no custom update route here: the provider registers the
//! endpoint inside the `web` group itself.
