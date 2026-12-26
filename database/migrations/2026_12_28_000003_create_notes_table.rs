use laravel::db::{self, Transaction};

/// Texts that the chart shows on a day.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE notes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            day TEXT NOT NULL,
            text TEXT NOT NULL
        );
        CREATE INDEX notes_site_day ON notes (site_id, day);"
    )
    .unprepared()
    .await?;

    Ok(())
}
