use laravel::db::{self, Transaction};

/// Times in `visits` and `events` are Unix seconds. An integer range is the cheapest filter that SQLite has.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE sites (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            domain TEXT NOT NULL UNIQUE,
            script_id TEXT NOT NULL UNIQUE,
            timezone TEXT NOT NULL DEFAULT 'UTC',
            public BOOLEAN NOT NULL DEFAULT 0,
            weekly_to TEXT NOT NULL DEFAULT '',
            monthly_to TEXT NOT NULL DEFAULT '',
            alert_to TEXT NOT NULL DEFAULT '',
            alert_above INTEGER NOT NULL DEFAULT 0,
            alert_below INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE site_users (
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
            PRIMARY KEY (site_id, user_id)
        ) WITHOUT ROWID;

        CREATE TABLE invitations (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            email TEXT NOT NULL UNIQUE,
            role TEXT NOT NULL,
            all_sites BOOLEAN NOT NULL,
            sites TEXT NOT NULL,
            token_hash TEXT NOT NULL UNIQUE,
            expires_at INTEGER NOT NULL
        );

        CREATE TABLE settings (
            name TEXT PRIMARY KEY,
            value TEXT NOT NULL
        ) WITHOUT ROWID;

        CREATE TABLE goals (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            path TEXT NOT NULL,
            UNIQUE (site_id, path)
        );

        CREATE TABLE funnels (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            steps TEXT NOT NULL,
            UNIQUE (site_id, name)
        );

        CREATE TABLE segments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            filters TEXT NOT NULL,
            UNIQUE (site_id, name)
        );

        CREATE TABLE sent_reports (
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            period TEXT NOT NULL,
            email TEXT NOT NULL,
            PRIMARY KEY (site_id, period, email)
        ) WITHOUT ROWID;

        CREATE TABLE api_keys (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            token_hash TEXT NOT NULL UNIQUE,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE salts (
            day INTEGER PRIMARY KEY,
            salt TEXT NOT NULL
        );

        CREATE TABLE visits (
            id INTEGER PRIMARY KEY,
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            visitor INTEGER NOT NULL,
            started_at INTEGER NOT NULL,
            last_at INTEGER NOT NULL,
            duration INTEGER NOT NULL DEFAULT 0,
            pageviews INTEGER NOT NULL,
            events INTEGER NOT NULL,
            bounce INTEGER NOT NULL,
            hostname TEXT NOT NULL,
            entry_page TEXT NOT NULL,
            exit_page TEXT NOT NULL,
            channel TEXT NOT NULL,
            source TEXT NOT NULL,
            referrer TEXT NOT NULL,
            utm_source TEXT NOT NULL,
            utm_medium TEXT NOT NULL,
            utm_campaign TEXT NOT NULL,
            utm_content TEXT NOT NULL,
            utm_term TEXT NOT NULL,
            country TEXT NOT NULL,
            region TEXT NOT NULL,
            city TEXT NOT NULL,
            device TEXT NOT NULL,
            browser TEXT NOT NULL,
            browser_version TEXT NOT NULL,
            os TEXT NOT NULL,
            os_version TEXT NOT NULL
        );
        CREATE INDEX visits_site_started ON visits (site_id, started_at);
        CREATE INDEX visits_site_visitor ON visits (site_id, visitor, last_at);
        CREATE INDEX visits_site_last ON visits (site_id, last_at, visitor);

        CREATE TABLE events (
            id INTEGER PRIMARY KEY,
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            visit_id INTEGER NOT NULL REFERENCES visits (id) ON DELETE CASCADE,
            visitor INTEGER NOT NULL,
            at INTEGER NOT NULL,
            name TEXT NOT NULL,
            hostname TEXT NOT NULL,
            path TEXT NOT NULL,
            props TEXT,
            scroll INTEGER,
            engaged INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX events_site_at ON events (site_id, at);
        CREATE INDEX events_site_name_at ON events (site_id, name, at);
        CREATE INDEX events_visit ON events (visit_id);

        CREATE TABLE imported (
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            kind TEXT NOT NULL,
            day TEXT NOT NULL,
            value TEXT NOT NULL,
            visitors INTEGER NOT NULL DEFAULT 0,
            visits INTEGER NOT NULL DEFAULT 0,
            pageviews INTEGER NOT NULL DEFAULT 0,
            events INTEGER NOT NULL DEFAULT 0,
            started INTEGER NOT NULL DEFAULT 0,
            bounces INTEGER NOT NULL DEFAULT 0,
            duration INTEGER NOT NULL DEFAULT 0,
            scroll_sum INTEGER NOT NULL DEFAULT 0,
            scroll_n INTEGER NOT NULL DEFAULT 0,
            engaged INTEGER NOT NULL DEFAULT 0,
            engaged_n INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (site_id, kind, day, value)
        ) WITHOUT ROWID;

        -- Laravel writes the address and the user agent of each dashboard session. Birdhide stores no IP address.
        CREATE TRIGGER sessions_insert_private AFTER INSERT ON sessions BEGIN
            UPDATE sessions SET ip_address = NULL, user_agent = NULL WHERE id = NEW.id;
        END;
        CREATE TRIGGER sessions_update_private AFTER UPDATE OF ip_address, user_agent ON sessions
        WHEN NEW.ip_address IS NOT NULL OR NEW.user_agent IS NOT NULL BEGIN
            UPDATE sessions SET ip_address = NULL, user_agent = NULL WHERE id = NEW.id;
        END;"
    )
    .unprepared()
    .await?;

    Ok(())
}
