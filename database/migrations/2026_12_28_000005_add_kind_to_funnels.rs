use laravel::db::{self, Transaction};

/// The rule for the order of the steps. The funnels from before keep their rule.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(tx, "ALTER TABLE funnels ADD COLUMN kind TEXT NOT NULL DEFAULT 'ordered'")
        .unprepared()
        .await?;

    Ok(())
}
