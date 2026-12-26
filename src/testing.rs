use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("APP_URL", "http://localhost"),
            ("BACKUP_DIR", ""),
            ("BCRYPT_ROUNDS", "4"),
            ("CACHE_STORE", "memory"),
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("GEOIP_DB", ""),
            ("GOOGLE_CLIENT_ID", ""),
            ("OIDC_CLIENT_ID", ""),
            ("SSO_DOMAINS", ""),
            ("SSO_ONLY", "false"),
            ("MAIL_MAILER", "log"),
            (
                "IMPORT_DIR",
                concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-imports"),
            ),
            ("INERTIA_SSR", "false"),
            ("SESSION_DRIVER", "memory"),
            ("TRUSTED_PROXIES", ""),
        ])
        .refresh_database()
}
