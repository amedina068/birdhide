use laravel::db::{self, Transaction};

/// The account of a person at the login provider of the organization.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "ALTER TABLE users ADD COLUMN provider TEXT;
         ALTER TABLE users ADD COLUMN provider_id TEXT;
         CREATE UNIQUE INDEX users_provider ON users (provider, provider_id) WHERE provider IS NOT NULL;"
    )
    .unprepared()
    .await?;

    Ok(())
}
