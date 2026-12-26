use laravel::db::{self, Transaction};

/// A key only reads, unless an administrator lets it change the sites.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(tx, "ALTER TABLE api_keys ADD COLUMN manage BOOLEAN NOT NULL DEFAULT 0")
        .unprepared()
        .await?;

    Ok(())
}
