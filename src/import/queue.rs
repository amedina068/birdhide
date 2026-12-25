//! Runs imports in the background, in small steps. Visitors can send events during an import, and a stopped server
//! continues with the import after it starts.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use laravel::{db, task};
use serde::Serialize;
use serde_json::json;
use tokio::sync::mpsc::Receiver;

use super::{Batch, Rows, Summary, files, google};
use crate::config::plume::Plume;
use crate::google::ServiceAccount;
use crate::models::Site;
use crate::models::site::new_script_id;
use crate::stats::{rollup, sql::delete_in_steps};

const CHUNK: usize = 1_000;
/// The days that one transaction publishes.
const DAYS: i64 = 7;
/// An upload or a foreground import with no news for this time stopped.
const STALE: i64 = 3_600;

const COLUMNS: &str = "visitors, visits, pageviews, events, started, bounces, duration, scroll_sum, scroll_n, engaged,
    engaged_n";

/// One import, for the settings page. The status is `uploading`, `waiting`, `reading`, `saving`,
/// `cleaning`, `done`, `failed` or `deleting`.
#[derive(Debug, Serialize, db::FromRow)]
pub struct Import {
    pub id: i64,
    #[serde(skip)]
    pub site_id: i64,
    pub name: String,
    #[serde(skip)]
    pub file: String,
    pub size: i64,
    pub status: String,
    pub progress: i64,
    pub message: String,
}

pub async fn latest(site: &Site) -> laravel::Result<Vec<Import>> {
    let id = site.id;
    db::query!(
        "SELECT id, site_id, name, file, size, status, progress, message FROM imports WHERE site_id = {id}
         ORDER BY id DESC LIMIT 50"
    )
    .select_as()
    .await
}

pub async fn find(site: &Site, id: i64) -> laravel::Result<Option<Import>> {
    let site_id = site.id;
    db::query!(
        "SELECT id, site_id, name, file, size, status, progress, message FROM imports
         WHERE site_id = {site_id} AND id = {id}"
    )
    .select_one_as()
    .await
}

/// The imports of a site that keep a file on the disk.
pub async fn open_files(site: &Site) -> laravel::Result<i64> {
    let id = site.id;
    let count = db::query!(
        "SELECT COUNT(*) FROM imports WHERE site_id = {id} AND file <> '' AND status NOT IN ('done', 'failed', 'deleting')"
    )
    .scalar()
    .await?;

    Ok(count.unwrap_or(0))
}

/// Start an import with an uploaded file. The user controls the original name, so the file gets a random name.
pub async fn create_upload(site: &Site, name: &str, size: i64) -> laravel::Result<i64> {
    create(site, name, &new_script_id(), size, "uploading").await
}

async fn create(site: &Site, name: &str, file: &str, size: i64, status: &str) -> laravel::Result<i64> {
    let (site_id, now) = (site.id, laravel::now().timestamp().as_second());

    db::query!(
        "INSERT INTO imports (site_id, name, file, size, status, updated_at)
         VALUES ({site_id}, {name}, {file}, {size}, {status}, {now}) RETURNING id"
    )
    .scalar::<i64>()
    .await?
    .ok_or_else(|| laravel::Error::msg("the import has no id"))
}

async fn update(id: i64, status: &str, progress: i64, message: &str) -> laravel::Result<()> {
    let now = laravel::now().timestamp().as_second();
    db::query!(
        "UPDATE imports SET status = {status}, progress = {progress}, message = {message}, updated_at = {now}
         WHERE id = {id}"
    )
    .update()
    .await?;

    Ok(())
}

impl Import {
    fn path(&self) -> PathBuf {
        let config = laravel::config();
        let folder = config.section::<Plume>().import_dir.as_deref();

        Path::new(folder.filter(|folder| !folder.is_empty()).unwrap_or("storage/imports"))
            .join(format!("{}.upload", self.file))
    }

    /// Add the next part of the file. Returns the bytes that the server has. If this number is not `offset` plus the
    /// part, the browser continues from it.
    pub async fn add_part(&self, offset: u64, part: Vec<u8>) -> laravel::Result<u64> {
        let path = self.path();
        let size = u64::try_from(self.size)?;
        let received = task::spawn_blocking(move || -> std::io::Result<u64> {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
            // A browser can send a part again while the first request still writes it.
            file.lock()?;
            let received = file.metadata()?.len();
            let next = received + part.len() as u64;
            if received != offset || next > size {
                return Ok(received);
            }
            file.write_all(&part)?;
            Ok(next)
        })
        .await??;
        let (status, progress) = if received == size {
            ("waiting", 0)
        } else {
            ("uploading", received * 100 / size)
        };
        let (id, progress, now) = (
            self.id,
            i64::try_from(progress)?,
            laravel::now().timestamp().as_second(),
        );
        // The import can start before the answer to a repeated part. Its status must not go back.
        db::query!(
            "UPDATE imports SET status = {status}, progress = {progress}, updated_at = {now}
             WHERE id = {id} AND status = 'uploading'"
        )
        .update()
        .await?;

        Ok(received)
    }

    /// Delete an import. If it added days to the reports, `run_due` deletes them. Returns `false` for an import that runs.
    pub async fn remove(&self) -> laravel::Result<bool> {
        let id = self.id;
        if self.status == "done" {
            update(id, "deleting", 0, "").await?;
            return Ok(true);
        }
        // The import can start at each moment, so one statement examines the status and deletes the row.
        let deleted =
            db::query!("DELETE FROM imports WHERE id = {id} AND status IN ('uploading', 'waiting', 'failed')")
                .delete()
                .await?;
        if deleted > 0 {
            self.delete_file();
        }

        Ok(deleted > 0)
    }

    fn delete_file(&self) {
        if !self.file.is_empty() {
            drop(std::fs::remove_file(self.path()));
        }
    }
}

/// Do the oldest import that waits. Only one import runs at a time.
pub async fn run_due() -> laravel::Result<()> {
    let old = laravel::now().timestamp().as_second() - STALE;
    let stopped: Vec<Import> = db::query!(
        "SELECT id, site_id, name, file, size, status, progress, message FROM imports
         WHERE updated_at < {old} AND status NOT IN ('done', 'failed', 'deleting') AND (status = 'uploading' OR file = '')"
    )
    .select_as()
    .await?;
    for import in stopped {
        fail(&import, "The import stopped before its end. Start it again.").await?;
    }

    let next: Option<Import> = db::query!(
        "SELECT id, site_id, name, file, size, status, progress, message FROM imports
         WHERE status = 'deleting' OR (status IN ('waiting', 'reading', 'saving', 'cleaning') AND file <> '')
         ORDER BY id LIMIT 1"
    )
    .select_one_as()
    .await?;
    let Some(import) = next else {
        return Ok(());
    };
    let Some(site) = Site::query().filter(Site::id.eq(import.site_id)).first().await? else {
        return Ok(());
    };

    if import.status == "deleting" {
        return erase(&site, &import).await;
    }

    let result = match import.status.as_str() {
        "cleaning" => Ok(clean(import.id, import.message.clone()).await?),
        "saving" => Ok(publish(&site, import.id, import.message.clone()).await?),
        _ => read_file(&site, import.id, &import.path(), &import.name).await?,
    };
    match result {
        Ok(_) => import.delete_file(),
        Err(message) => fail(&import, &message).await?,
    }

    Ok(())
}

/// Delete the days that an import added to the reports. A day that a newer import replaced belongs to that import.
async fn erase(site: &Site, import: &Import) -> laravel::Result<()> {
    let (id, site_id) = (import.id, site.id);
    let others: i64 = db::query!(
        "SELECT COUNT(*) FROM imports WHERE site_id = {site_id} AND id <> {id} AND status NOT IN ('uploading', 'failed')"
    )
    .scalar()
    .await?
    .unwrap_or(0);
    delete_in_steps("imported", "site_id, kind, day, value", |sql| {
        sql.push("site_id = ").int(site_id).push(" AND (import_id = ").int(id);
        // The days of version 0.2 have no import. They go away together with the last import of the site.
        sql.push(if others == 0 { " OR import_id IS NULL)" } else { ")" });
    })
    .await?;
    rollup::forget_months(site).await?;
    db::query!("DELETE FROM imports WHERE id = {id}").delete().await?;

    Ok(())
}

async fn fail(import: &Import, message: &str) -> laravel::Result<()> {
    clear(import.id).await?;
    update(import.id, "failed", 0, message).await?;
    import.delete_file();

    Ok(())
}

/// Import a file now, for the command line. The inner error is a message for the user.
pub async fn import_file(site: &Site, file: &Path, name: &str) -> laravel::Result<Result<String, String>> {
    let id = create(site, name, "", 0, "reading").await?;
    let result = read_file(site, id, file, name).await;
    finish(id, result).await
}

/// Make the row of a Google import. Its progress is then visible before the first answer of Google.
pub async fn create_google(site: &Site) -> laravel::Result<i64> {
    create(site, "Google Analytics", "", 0, "reading").await
}

pub async fn import_google(
    site: &Site,
    id: i64,
    property: &str,
    account: &ServiceAccount,
) -> laravel::Result<Result<String, String>> {
    let (mut rows, receiver) = Rows::new(site).await?;
    // The block owns the rows. The end of the block closes the channel, and that ends `store`.
    let read = async move {
        let read = google::read(site, property, account, &mut rows).await;
        (read, rows.skipped)
    };
    let ((read, skipped), stored) = task::join!(read, store(id, receiver));
    let result = match (read, stored) {
        (Err(error), _) | (_, Err(error)) => Err(error),
        (Ok(Err(message)), _) => Ok(Err(message)),
        (Ok(Ok(())), Ok(())) => save(site, id, skipped).await.map(Ok),
    };
    finish(id, result).await
}

/// Close an import that has no upload. A stopped server cannot continue it.
async fn finish(id: i64, result: laravel::Result<Result<String, String>>) -> laravel::Result<Result<String, String>> {
    let message = match &result {
        Ok(Ok(_)) => return result,
        Ok(Err(message)) => message.as_str(),
        Err(_) => "The import failed. Read the log of the server.",
    };
    clear(id).await?;
    update(id, "failed", 0, message).await?;

    result
}

async fn save(site: &Site, id: i64, skipped: usize) -> laravel::Result<String> {
    let message = summary(id, skipped).await?.message();
    publish(site, id, message).await
}

async fn read_file(site: &Site, id: i64, file: &Path, name: &str) -> laravel::Result<Result<String, String>> {
    // The rows of a try that did not finish are not complete.
    clear(id).await?;
    update(id, "reading", 0, "").await?;
    let (mut rows, receiver) = Rows::new(site).await?;
    let (file, name) = (file.to_owned(), name.to_owned());
    let reader = task::spawn_blocking(move || {
        let read = files::read(&file, &name, &mut rows);
        read.map(|()| rows.skipped)
    });
    store(id, receiver).await?;

    match reader.await? {
        Ok(skipped) => save(site, id, skipped).await.map(Ok),
        Err(message) => Ok(Err(message)),
    }
}

/// Add each batch to the rows that wait. One row of the export can be a part of the sum of a value.
async fn store(id: i64, mut receiver: Receiver<(Batch, i64)>) -> laravel::Result<()> {
    while let Some((batch, progress)) = receiver.recv().await {
        let rows: Vec<_> = batch
            .iter()
            .map(|((kind, day, value), sums)| json!([kind, day.to_string(), value, sums.to_array()]))
            .collect();
        for chunk in rows.chunks(CHUNK) {
            let step = Instant::now();
            let chunk = json!(chunk).to_string();
            db::query!(
                "INSERT INTO import_rows (
                    import_id, kind, day, value, visitors, visits, pageviews, events, started, bounces, duration,
                    scroll_sum, scroll_n, engaged, engaged_n
                 )
                 SELECT {id}, value ->> 0, value ->> 1, value ->> 2,
                    value ->> '$[3][0]', value ->> '$[3][1]', value ->> '$[3][2]', value ->> '$[3][3]',
                    value ->> '$[3][4]', value ->> '$[3][5]', value ->> '$[3][6]', value ->> '$[3][7]',
                    value ->> '$[3][8]', value ->> '$[3][9]', value ->> '$[3][10]'
                 FROM json_each({chunk}) WHERE true
                 ON CONFLICT DO UPDATE SET
                    visitors = visitors + excluded.visitors, visits = visits + excluded.visits,
                    pageviews = pageviews + excluded.pageviews, events = events + excluded.events,
                    started = started + excluded.started, bounces = bounces + excluded.bounces,
                    duration = duration + excluded.duration, scroll_sum = scroll_sum + excluded.scroll_sum,
                    scroll_n = scroll_n + excluded.scroll_n, engaged = engaged + excluded.engaged,
                    engaged_n = engaged_n + excluded.engaged_n"
            )
            .insert()
            .await?;
            rest(step).await;
        }
        // Reading is the first half of the work.
        update(id, "reading", progress / 2, "").await?;
    }

    Ok(())
}

async fn summary(id: i64, skipped: usize) -> laravel::Result<Summary> {
    let row = db::query!(
        "SELECT COUNT(DISTINCT day), ifnull(SUM(visitors), 0) FROM import_rows WHERE import_id = {id} AND kind = 'total'"
    )
    .select_one()
    .await?;
    let (days, visitors): (i64, i64) = match row {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (0, 0),
    };

    Ok(Summary {
        days: usize::try_from(days).unwrap_or(0),
        visitors,
        skipped,
    })
}

/// Move the rows to the reports. For each day of this import, they replace the rows of an older import.
async fn publish(site: &Site, id: i64, message: String) -> laravel::Result<String> {
    let site_id = site.id;
    update(id, "saving", 50, &message).await?;
    let days: Vec<String> = db::query!("SELECT DISTINCT day FROM import_rows WHERE import_id = {id} ORDER BY day")
        .select()
        .await?
        .iter()
        .map(|row| row.try_get(0))
        .collect::<laravel::Result<_>>()?;
    let kinds: Vec<&str> = crate::export::kinds().collect();
    let steps = kinds.len() * days.len().div_ceil(usize::try_from(DAYS)?);

    let mut done = 0;
    for week in days.chunks(usize::try_from(DAYS)?) {
        let list = json!(week).to_string();
        for kind in kinds.iter().copied() {
            let step = Instant::now();
            db::transaction(async |tx| {
                db::query!(
                    tx,
                    "DELETE FROM imported WHERE site_id = {site_id} AND kind = {kind}
                        AND day IN (SELECT value FROM json_each({list}))"
                )
                .delete()
                .await?;
                tx.query(db::AssertSqlSafe(format!(
                    "INSERT INTO imported (site_id, import_id, kind, day, value, {COLUMNS})
                     SELECT ?, import_id, kind, day, value, {COLUMNS} FROM import_rows
                     WHERE import_id = ? AND kind = ? AND day IN (SELECT value FROM json_each(?))"
                )))
                .bind(site_id)
                .bind(id)
                .bind(kind)
                .bind(list.as_str())
                .insert()
                .await
            })
            .await?;
            done += 1;
            rest(step).await;
        }
        let progress = 50 + i64::try_from(done * 49 / steps.max(1))?;
        update(id, "saving", progress, &message).await?;
    }
    rollup::forget_months(site).await?;

    clean(id, message).await
}

/// The reports are complete. A repeated publication of a part of the rows deletes days, so this step has its own status.
async fn clean(id: i64, message: String) -> laravel::Result<String> {
    update(id, "cleaning", 99, &message).await?;
    clear(id).await?;
    update(id, "done", 100, &message).await?;

    Ok(message)
}

/// Delete the rows that wait.
async fn clear(id: i64) -> laravel::Result<()> {
    delete_in_steps("import_rows", "import_id, kind, day, value", |sql| {
        sql.push("import_id = ").int(id);
    })
    .await
}

/// Delete the uploaded files of a site. After the deletion of its rows, nothing knows their names.
pub async fn delete_files(site: &Site) -> laravel::Result<()> {
    let id = site.id;
    let imports: Vec<Import> =
        db::query!("SELECT id, site_id, name, file, size, status, progress, message FROM imports WHERE site_id = {id}")
            .select_as()
            .await?;
    imports.iter().for_each(Import::delete_file);

    Ok(())
}

/// Give the write lock to the events of the visitors between two steps.
async fn rest(step: Instant) {
    task::sleep(step.elapsed().min(Duration::from_millis(200)) / 2).await;
}
