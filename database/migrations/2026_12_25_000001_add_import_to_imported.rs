use laravel::db::{self, Transaction};

/// The import of each imported day. Then a person can delete one import with its data. The old rows have no import.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(tx, "ALTER TABLE imported ADD COLUMN import_id INTEGER")
        .unprepared()
        .await?;

    Ok(())
}
