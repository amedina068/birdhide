use laravel::db::{self, Transaction};

/// The amount of an event, in thousandths of its currency. Some currencies have three decimals. Few events have an
/// amount, so the partial index is small.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "ALTER TABLE events ADD COLUMN revenue INTEGER;
         ALTER TABLE events ADD COLUMN currency TEXT;
         ALTER TABLE sites ADD COLUMN currency TEXT NOT NULL DEFAULT 'USD';
         CREATE INDEX events_site_revenue ON events (site_id, at) WHERE revenue IS NOT NULL;"
    )
    .unprepared()
    .await?;

    Ok(())
}
