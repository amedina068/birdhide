//! Server settings that a page can change. The values are secrets, so the table stores them encrypted.

use laravel::{crypt, db};

pub async fn get(name: &str) -> laravel::Result<Option<String>> {
    let value = db::query!("SELECT value FROM settings WHERE name = {name}")
        .scalar::<String>()
        .await?;

    // A value from another application key is lost. The administrator enters it again.
    Ok(value.and_then(|value| crypt::decrypt_string(&value).ok()))
}

pub async fn set(name: &str, value: &str) -> laravel::Result<()> {
    let value = crypt::encrypt_string(value)?;
    db::query!(
        "INSERT INTO settings (name, value) VALUES ({name}, {value})
         ON CONFLICT (name) DO UPDATE SET value = excluded.value"
    )
    .insert()
    .await?;

    Ok(())
}

pub async fn delete(name: &str) -> laravel::Result<()> {
    db::query!("DELETE FROM settings WHERE name = {name}").delete().await?;

    Ok(())
}
