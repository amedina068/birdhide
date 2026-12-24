use laravel::http::middleware::Timeout;
use laravel::prelude::*;

use crate::http::handlers::{events, mcp, stats_api, tracker};
use crate::routes::web::REPORT_TIME;

/// Routes for other sites and for API clients. They have no session and no CSRF check.
pub fn routes(route: &mut Router) {
    route.get("/js/{file}", tracker::show);
    route.post("/api/event", events::store);
    route.middleware(Timeout::after(REPORT_TIME)).group(|route| {
        route.post("/mcp", mcp::store);
        route.post("/api/v2/query", stats_api::query);
    });
    route.get("/api/v1/stats/realtime/visitors", stats_api::current_visitors);
    route.any("/api/{*path}", stats_api::missing);
}
