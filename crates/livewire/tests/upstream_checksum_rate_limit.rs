//! Translated from upstream `src/Mechanisms/HandleComponents/ChecksumRateLimitUnitTest.php`.
//!
//! No test is translated yet: all seven are pending. Upstream counts failed checksum
//! verifications per client IP (`livewire-checksum-failures:<ip>`, 10 failures in 10 minutes)
//! and then answers every Livewire request from that IP, valid or not, with a 429. The update
//! endpoint here has no such limit: any number of requests with an invalid checksum get a 419
//! each, and a valid one afterwards still gets a 200.
//!
//! Once `crates/livewire/src` counts failures, the tests post a snapshot with the checksum
//! `invalid-checksum` to `/livewire/update` and assert on the counter and on the 429.
