use laravel::db::{self, Transaction};

/// The only site that a key can read. A key with no site reads all sites, as before. The key goes away with its site.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "ALTER TABLE api_keys ADD COLUMN site_id INTEGER REFERENCES sites (id) ON DELETE CASCADE"
    )
    .unprepared()
    .await?;

    Ok(())
}
