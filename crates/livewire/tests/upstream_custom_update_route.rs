//! Translated from upstream `src/Mechanisms/HandleRequests/CustomUpdateRouteUnitTest.php`.
//!
//! No test is translated yet: all three are pending. Upstream's `Livewire::setUpdateRoute`
//! moves the update endpoint to a route the application defines, and the default path then
//! answers 404 so middleware on the custom route cannot be bypassed. Here the endpoint is the
//! constant [`livewire::UPDATE_URI`], which the provider always registers.
