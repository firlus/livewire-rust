//! Translated from upstream `src/Features/SupportEntangle/UnitTest.php`.

mod common;

use laravel::testing::prelude::*;

use crate::common::create;

// upstream: src/Features/SupportEntangle/UnitTest.php :: test_can_
#[laravel::test(app = create)]
async fn can_(_app: Application) {
    // Upstream's test is a placeholder too: `$this->assertTrue(true)`.
}
