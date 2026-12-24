//! Examines the installation, and says how to correct each problem.

use std::path::Path;
use std::time::{Duration, SystemTime};

use laravel::db;

use crate::config::birdhide::Birdhide;
use crate::ingest;
use crate::models::{Site, User};

pub enum Finding {
    Good(String),
    Warning(String),
    /// A part of Birdhide does not operate.
    Problem(String),
}

use Finding::{Good, Problem, Warning};

pub async fn examine() -> laravel::Result<Vec<Finding>> {
    let config = laravel::config();
    let birdhide = config.section::<Birdhide>();
    let sites = Site::query().order_by(Site::domain.asc()).get().await?;
    let mut findings = vec![database().await?, address(config.app.url.as_ref())];

    findings.push(if User::query().first().await?.is_some() {
        Good("The server has a user.".to_owned())
    } else {
        Problem("The server has no user. Run `setup:url` and open the address.".to_owned())
    });

    if let Some(path) = birdhide.geoip_db.as_deref().filter(|path| !path.is_empty()) {
        findings.push(match ingest::geo::check(path) {
            Ok(()) => Good("The location database opens.".to_owned()),
            Err(error) => Problem(format!("The file of GEOIP_DB does not open: {error}.")),
        });
    } else {
        findings.push(Warning(
            "GEOIP_DB is not set. Without Cloudflare, visits have no country.".to_owned(),
        ));
    }

    let sends_mail = sites
        .iter()
        .any(|site| !(site.weekly_to.is_empty() && site.monthly_to.is_empty() && site.alert_to.is_empty()));
    if sends_mail && config.mail.default == "log" {
        findings.push(Problem(
            "A site has email reports, but MAIL_MAILER is `log`. Set MAIL_MAILER=resend and RESEND_API_KEY.".to_owned(),
        ));
    }

    findings.push(match birdhide.backup_dir.as_deref() {
        Some(folder) if !folder.is_empty() => backups(Path::new(folder)),
        _ => Warning("BACKUP_DIR is not set. The server makes no daily backup.".to_owned()),
    });

    if sites.is_empty() {
        findings.push(Warning(
            "The server has no site. Run `site:add example.com`.".to_owned(),
        ));
    }
    for site in &sites {
        findings.push(last_event(site).await?);
    }

    Ok(findings)
}

async fn database() -> laravel::Result<Finding> {
    let result = db::query!("PRAGMA quick_check(1)").scalar::<String>().await?;

    Ok(match result.as_deref() {
        Some("ok") => Good("The database has no damage.".to_owned()),
        other => Problem(format!(
            "The database has damage: {}. Restore a backup.",
            other.unwrap_or("no answer")
        )),
    })
}

fn address(url: &str) -> Finding {
    let local = ["http://localhost", "http://127.0.0.1"]
        .iter()
        .any(|start| url.starts_with(start));
    if url.starts_with("https://") {
        Good(format!("The address is {url}."))
    } else if local {
        Warning(format!("The address is {url}. Only this computer can use it."))
    } else {
        Problem(format!("The address {url} has no HTTPS. Set APP_DOMAIN or APP_URL."))
    }
}

fn backups(folder: &Path) -> Finding {
    let newest = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.metadata().ok()?.modified().ok())
        .max();
    let age = newest.and_then(|at| SystemTime::now().duration_since(at).ok());

    match age {
        Some(age) if age < Duration::from_hours(26) => Good("The last backup is less than 26 hours old.".to_owned()),
        Some(age) => Problem(format!("The last backup is {} hours old.", age.as_secs() / 3_600)),
        None => Warning(format!(
            "The folder {} has no backup. The server makes one each day.",
            folder.display()
        )),
    }
}

async fn last_event(site: &Site) -> laravel::Result<Finding> {
    let (id, domain) = (site.id, &site.domain);
    let last = db::query!("SELECT MAX(last_at) FROM visits WHERE site_id = {id}")
        .scalar::<Option<i64>>()
        .await?
        .flatten();
    let hours = last.map(|at| (laravel::now().timestamp().as_second() - at) / 3_600);

    Ok(match hours {
        Some(hours) if hours < 24 => Good(format!("{domain}: the last event is less than 24 hours old.")),
        Some(hours) => Warning(format!(
            "{domain}: the last event is {hours} hours old. Examine the script tag."
        )),
        None => Warning(format!("{domain}: no event yet. Examine the script tag.")),
    })
}
