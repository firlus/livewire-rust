use laravel::prelude::*;

use crate::http::handlers::{counter, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/counter", counter::show);

    route.fallback(async || laravel::abort(404));
}
