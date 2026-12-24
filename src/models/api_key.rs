use laravel::db;
use sha2::{Digest, Sha256};

/// Store a new key and return its plain token. Only the hash is stored.
pub async fn create(name: &str) -> laravel::Result<String> {
    let known = db::query!("SELECT 1 FROM api_keys WHERE name = {name}")
        .scalar::<i64>()
        .await?;
    if known.is_some() {
        return Err(laravel::Error::msg(format!(
            "A key with the name {name} exists. Use another name."
        )));
    }
    let token = format!("plume_{}", laravel::str::random(40));
    let hash = hash(&token);
    let now = laravel::now().timestamp().as_second();

    db::query!("INSERT INTO api_keys (name, token_hash, created_at) VALUES ({name}, {hash}, {now})")
        .insert()
        .await?;

    Ok(token)
}

pub async fn exists(token: &str) -> laravel::Result<bool> {
    let hash = hash(token);
    let found = db::query!("SELECT 1 FROM api_keys WHERE token_hash = {hash}")
        .scalar::<i64>()
        .await?;

    Ok(found.is_some())
}

/// Returns `false` when no key has this name.
pub async fn delete(name: &str) -> laravel::Result<bool> {
    Ok(db::query!("DELETE FROM api_keys WHERE name = {name}").delete().await? > 0)
}

fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
