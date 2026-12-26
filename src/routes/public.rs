use laravel::http::middleware::Timeout;
use laravel::prelude::*;

use crate::http::handlers::{events, mcp, sites_api, stats_api, tracker};
use crate::http::middleware::{can_manage, json_errors};
use crate::routes::web::REPORT_TIME;

/// Routes for other sites and for API clients. They have no session and no CSRF check.
pub fn routes(route: &mut Router) {
    route.get("/js/plume.js", tracker::show);
    route.middleware(json_errors).group(|route| {
        route.post("/api/v1/events", events::store);
        route.middleware(Timeout::after(REPORT_TIME)).group(|route| {
            route.post("/mcp", mcp::store);
            route.post("/api/v1/query", stats_api::query);
        });
        route.get("/api/v1/sites", stats_api::sites);
        route.middleware(can_manage).group(|route| {
            route.post("/api/v1/sites", sites_api::store);
            route.get("/api/v1/sites/{domain}", sites_api::show);
            route.patch("/api/v1/sites/{domain}", sites_api::update);
            route.delete("/api/v1/sites/{domain}", sites_api::destroy);
            route.post("/api/v1/sites/{domain}/goals", sites_api::store_goal);
            route.delete("/api/v1/sites/{domain}/goals/{id}", sites_api::destroy_goal);
            route.post("/api/v1/sites/{domain}/notes", sites_api::store_note);
            route.post("/api/v1/sites/{domain}/invitations", sites_api::invite);
        });
        route.get("/api/v1/sites/{domain}/current", stats_api::current_visitors);
        route.any("/api/{*path}", stats_api::missing);
    });
}
