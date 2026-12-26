use std::time::Duration;

use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitBody, Throttle, Timeout};
use laravel::prelude::*;
use laravel::time::ToSpan;

use crate::http::handlers::{
    all_sites, api_keys, funnels, goals, invitations, notes, passwords, people, reports, search_console, segments,
    sessions, setup, share_links, site_settings, sites, sso, transfers, two_factor_settings,
};
use crate::http::middleware::{admin_only, can_edit_site};

/// A filter on a year of a large site reads each visit.
pub const REPORT_TIME: Duration = Duration::from_secs(120);

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        // Each password needs a slow calculation. The limit of the handler counts each email separately.
        route
            .post("/login", sessions::store)
            .middleware(Throttle::per_minute(20).bucket("login"));
        route.get("/login/code", sessions::create_code);
        route
            .post("/login/code", sessions::store_code)
            .middleware(Throttle::per_minute(10).bucket("login-code"));
        route.get("/auth/{provider}/redirect", sso::create);
        route
            .get("/auth/{provider}/callback", sso::store)
            .middleware(Throttle::per_minute(20).bucket("sso"));
        route.get("/setup", setup::create);
        route.post("/setup", setup::store);
    });

    // These handlers also serve the guests of a public site, so they do their own check.
    route.get("/sites/{site}", sites::show);
    route.get("/sites/{site}/current", reports::current);
    route
        .middleware(Timeout::after(REPORT_TIME))
        .middleware(Throttle::per_minute(300).bucket("reports"))
        .group(|route| {
            route.post("/sites/{site}/query", reports::show);
            route.post("/sites/{site}/properties", reports::properties);
            route.post("/sites/{site}/funnels/{id}", reports::funnel);
            route.post("/sites/{site}/journeys", reports::journey);
            route.post("/share/{token}/journeys", share_links::journey);
            route.post("/share/{token}/query", share_links::query);
            route.post("/share/{token}/properties", share_links::properties);
            route.post("/share/{token}/funnels/{id}", share_links::funnel);
        });

    route.get("/share/{token}", share_links::show);
    route.get("/share/{token}/current", share_links::current);

    // A link works with or without a session. The token is the permission.
    route.get("/invitations/{token}", invitations::show);
    route
        .post("/invitations/{token}", invitations::accept)
        .middleware(Throttle::per_minute(10));

    route.middleware(Authenticate).group(|route| {
        route.get("/", sites::index);
        route.get("/sites", sites::names);
        route.get("/all", all_sites::show);
        route.get("/all/current", all_sites::current);
        route
            .middleware(Timeout::after(REPORT_TIME))
            .middleware(Throttle::per_minute(300).bucket("reports"))
            .group(|route| {
                route.post("/all/query", all_sites::query);
                route.post("/all/properties", all_sites::properties);
            });
        route.post("/sites/{site}/searches", reports::searches);
        route.get("/account", api_keys::index);
        route
            .put("/account/password", passwords::update)
            .middleware(Throttle::per_minute(10));
        route
            .middleware(Throttle::per_minute(10).bucket("two-factor"))
            .group(|route| {
                route.post("/account/two-factor", two_factor_settings::store);
                route.put("/account/two-factor", two_factor_settings::update);
                route.delete("/account/two-factor", two_factor_settings::destroy);
            });
        route.post("/logout", sessions::destroy);

        route.middleware(can_edit_site).group(|route| {
            route.get("/sites/{site}/settings", site_settings::edit);
            route.put("/sites/{site}/settings", site_settings::update);
            route.post("/sites/{site}/goals", goals::store);
            route.delete("/sites/{site}/goals/{id}", goals::destroy);
            route.post("/sites/{site}/funnels", funnels::store);
            route.delete("/sites/{site}/funnels/{id}", funnels::destroy);
            route.post("/sites/{site}/links", share_links::store);
            route.delete("/sites/{site}/links/{id}", share_links::destroy);
            route.post("/sites/{site}/notes", notes::store);
            route.delete("/sites/{site}/notes/{id}", notes::destroy);
            route.post("/sites/{site}/segments", segments::store);
            route.put("/sites/{site}/segments/{id}", segments::update);
            route.delete("/sites/{site}/segments/{id}", segments::destroy);

            route.get("/sites/{site}/export", transfers::show);
            route.get("/sites/{site}/imports", transfers::index);
            route.post("/sites/{site}/imports", transfers::store);
            route
                .put("/sites/{site}/imports/{id}", transfers::update)
                .middleware(LimitBody::megabytes(8))
                .middleware(Timeout::after(5.minutes()));
            route.delete("/sites/{site}/imports/{id}", transfers::destroy);
            route.post("/sites/{site}/imports/google", transfers::google);
        });

        route.middleware(admin_only).group(|route| {
            route.post("/sites", sites::store);
            route.delete("/sites/{site}", sites::destroy);
            route.get("/people", people::index);
            route.post("/people", people::store);
            route.put("/people/security", people::secure);
            route.put("/people/{id}", people::update);
            route.delete("/people/{id}", people::destroy);
            route.delete("/people/invitations/{id}", invitations::destroy);
            route.post("/account/keys", api_keys::store);
            route.delete("/account/keys", api_keys::destroy);
            route.post("/account/search-console", search_console::store);
            route.delete("/account/search-console", search_console::destroy);
        });
    });

    route.fallback(async || laravel::abort(404));
}
