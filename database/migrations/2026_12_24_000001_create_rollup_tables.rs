use laravel::db::{self, Transaction};

/// The sums of each report, so a long period does not read each visit again. `src/stats/rollup.rs` fills them.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for (table, period) in [("daily", "day"), ("monthly", "month")] {
        let sql = format!(
            "CREATE TABLE {table} (
                site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
                report TEXT NOT NULL,
                {period} INTEGER NOT NULL,
                value TEXT NOT NULL,
                visitors INTEGER NOT NULL,
                visits INTEGER NOT NULL,
                pageviews INTEGER NOT NULL,
                events INTEGER NOT NULL,
                started INTEGER NOT NULL,
                started_pageviews INTEGER NOT NULL,
                bounces INTEGER NOT NULL,
                duration INTEGER NOT NULL,
                scroll INTEGER NOT NULL,
                scrolled INTEGER NOT NULL,
                engaged_ms INTEGER NOT NULL,
                engaged INTEGER NOT NULL,
                again_visitors INTEGER NOT NULL,
                again_visits INTEGER NOT NULL,
                again_engaged INTEGER NOT NULL,
                PRIMARY KEY (site_id, report, {period}, value)
            ) WITHOUT ROWID"
        );
        tx.query(db::AssertSqlSafe(sql)).statement().await?;
    }
    db::query!(
        tx,
        "CREATE TABLE rollups (
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            report TEXT NOT NULL,
            timezone TEXT NOT NULL,
            day INTEGER NOT NULL,
            month INTEGER NOT NULL,
            PRIMARY KEY (site_id, report)
        ) WITHOUT ROWID"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE imports (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            -- The name of the uploaded file on the disk. It is empty for an import with no upload.
            file TEXT NOT NULL,
            size INTEGER NOT NULL,
            status TEXT NOT NULL,
            progress INTEGER NOT NULL DEFAULT 0,
            message TEXT NOT NULL DEFAULT '',
            updated_at INTEGER NOT NULL
        );
        CREATE INDEX imports_site ON imports (site_id, id);

        -- The rows of an import wait here until the server has read the complete file.
        CREATE TABLE import_rows (
            import_id INTEGER NOT NULL REFERENCES imports (id) ON DELETE CASCADE,
            kind TEXT NOT NULL,
            day TEXT NOT NULL,
            value TEXT NOT NULL,
            visitors INTEGER NOT NULL,
            visits INTEGER NOT NULL,
            pageviews INTEGER NOT NULL,
            events INTEGER NOT NULL,
            started INTEGER NOT NULL,
            bounces INTEGER NOT NULL,
            duration INTEGER NOT NULL,
            scroll_sum INTEGER NOT NULL,
            scroll_n INTEGER NOT NULL,
            engaged INTEGER NOT NULL,
            engaged_n INTEGER NOT NULL,
            PRIMARY KEY (import_id, kind, day, value)
        ) WITHOUT ROWID;"
    )
    .unprepared()
    .await?;
    // Each event changes `last_at`. Without this column, the index changes only for a new visit.
    db::query!(
        tx,
        "DROP INDEX visits_site_visitor;
         CREATE INDEX visits_site_visitor ON visits (site_id, visitor);"
    )
    .unprepared()
    .await?;

    Ok(())
}
