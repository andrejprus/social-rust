use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{health, version};

/// The external API. A change that would break a client gets the next version prefix.
pub fn routes(route: &mut Router) {
    route.prefix("/v1").group(endpoints);
    // The addresses from before there were versions.
    route.group(endpoints);
}

fn endpoints(route: &mut Router) {
    route.get("/version", version::show);
    route
        .get("/health", health::show)
        .middleware(Throttle::per_minute(60).bucket("health"));
}
