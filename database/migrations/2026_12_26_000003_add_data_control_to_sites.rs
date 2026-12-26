use laravel::db::{self, Transaction};

/// The events that a site does not count, and the number of months that it keeps. Zero months means no limit.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "ALTER TABLE sites ADD COLUMN exclude_addresses TEXT NOT NULL DEFAULT '';
         ALTER TABLE sites ADD COLUMN exclude_pages TEXT NOT NULL DEFAULT '';
         ALTER TABLE sites ADD COLUMN keep_months INTEGER NOT NULL DEFAULT 0;"
    )
    .unprepared()
    .await?;

    Ok(())
}
