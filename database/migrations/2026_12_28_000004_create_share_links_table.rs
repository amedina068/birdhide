use laravel::db::{self, Transaction};

/// The settings page shows the address of a link again, so this table keeps the token as text.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE share_links (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            site_id INTEGER NOT NULL REFERENCES sites (id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            token TEXT NOT NULL UNIQUE,
            UNIQUE (site_id, name)
        );"
    )
    .unprepared()
    .await?;

    Ok(())
}
