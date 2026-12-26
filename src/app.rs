use laravel::foundation::ApplicationBuilder;
use laravel::http::layer;
use laravel::time::ToSpan;
use laravel::{Application, inertia, model};
use tower_http::compression::CompressionLayer;

use crate::config::plume::Plume;
use crate::http::middleware::{HandleInertiaRequests, cache_assets, private_pages};
use crate::import::queue;
use crate::models::User;
use crate::smtp::{SmtpSettings, SmtpTransport};
use crate::stats::rollup;
use crate::{alerts, backup, reports, retention, routes};

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>().remember_for(90.days());
        })
        .with_services(|app| {
            app.mail().extend("smtp", async |_, mailer| {
                Ok(SmtpTransport::new(mailer.settings::<SmtpSettings>()?.clone()))
            });
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .routes(routes::public::routes)
                .health("/up");
        })
        .with_ticks(|ticks, _| {
            ticks
                .every(1.hour(), retention::run_due)
                .name("retention")
                .when(|host| host.is_server());
            ticks
                .every(1.hour(), backup::run_due)
                .name("backups")
                .when(|host| host.is_server());
            ticks
                .every(1.minute(), rollup::run_due)
                .name("rollups")
                .immediately()
                .when(|host| host.is_server());
            ticks
                .every(5.seconds(), queue::run_due)
                .name("imports")
                .immediately()
                .when(|host| host.is_server());
            ticks
                .every(1.minute(), alerts::send_due)
                .name("traffic-alerts")
                .when(|host| host.is_server());
            ticks
                .every(10.minutes(), reports::send_due)
                .name("email-reports")
                .when(|host| host.is_server());
        })
        .with_errors(|errors, _| {
            errors.dont_flash(["code", "token"]);
        })
        .with_middleware(|middleware, config| {
            middleware.trust_proxies(config.section::<Plume>().proxies());
            middleware.append(cache_assets);
            // Not each installation has Caddy or another proxy that compresses the files.
            middleware.append(layer(CompressionLayer::new()));
            middleware.web(|web| {
                web.append(private_pages);
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
