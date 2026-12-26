//! Copies of the database. SQLite writes a complete copy while the server runs.

use std::fs::File;
use std::path::Path;

use flate2::Compression;
use flate2::write::GzEncoder;
use laravel::config::database::ConnectionConfig;
use laravel::db::{self, DatabaseManager};
use laravel::task;

use crate::config::plume::Plume;

const PREFIX: &str = "plume-";
/// The copies of version 0.1.0. They sort before the new copies, so the server deletes them first.
const OLD_PREFIX: &str = "birdhide-";
/// The number of daily copies in the backup folder, if `BACKUP_KEEP` is not set.
const KEEP: usize = 7;

pub async fn write(path: &Path) -> laravel::Result<()> {
    if path.exists() {
        return Err(laravel::Error::msg(format!(
            "The file {} already exists.",
            path.display()
        )));
    }
    let target = path.to_string_lossy().into_owned();
    db::query!("VACUUM INTO {target}").statement().await?;
    // With a salt and an address, a reader of the copy can calculate the ID of a visitor. The copy must not have salts.
    let copy = laravel::resolve::<DatabaseManager>()
        .await?
        .connect(ConnectionConfig::new(format!("sqlite://{target}?journal_mode=delete")))?;
    db::query!(copy, "PRAGMA secure_delete = ON; DELETE FROM salts;")
        .unprepared()
        .await?;

    Ok(())
}

fn compress(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut output = GzEncoder::new(File::create(to)?, Compression::fast());
    std::io::copy(&mut File::open(from)?, &mut output)?;

    output.finish()?.sync_all()
}

/// Write the copy of today to `BACKUP_DIR`, and delete the oldest copies.
pub async fn run_due() -> laravel::Result<()> {
    let config = laravel::config();
    let Some(folder) = config
        .section::<Plume>()
        .backup_dir
        .clone()
        .filter(|folder| !folder.is_empty())
    else {
        return Ok(());
    };

    run(Path::new(&folder)).await
}

pub async fn run(folder: &Path) -> laravel::Result<()> {
    let day = laravel::now().timestamp().strftime("%Y-%m-%d").to_string();
    let path = folder.join(format!("{PREFIX}{day}.sqlite.gz"));
    if path.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(folder)?;
    // A stopped server can leave a part of a file. Only a complete copy gets the final name.
    let part = folder.join("part.tmp");
    if part.exists() {
        std::fs::remove_file(&part)?;
    }
    write(&part).await?;
    let packed = folder.join("part.gz.tmp");
    task::spawn_blocking({
        let (part, packed) = (part.clone(), packed.clone());
        move || compress(&part, &packed)
    })
    .await??;
    std::fs::rename(&packed, &path)?;
    std::fs::remove_file(&part)?;

    let mut copies: Vec<_> = std::fs::read_dir(folder)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            (name.starts_with(PREFIX) || name.starts_with(OLD_PREFIX))
                && (name.ends_with(".sqlite") || name.ends_with(".sqlite.gz"))
        })
        .collect();
    copies.sort();
    let keep = laravel::config().section::<Plume>().backup_keep.unwrap_or(KEEP).max(1);
    for old in copies.iter().rev().skip(keep) {
        std::fs::remove_file(old)?;
    }

    Ok(())
}
