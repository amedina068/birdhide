use std::io::Write;
use std::path::{Path, PathBuf};

use laravel::console::{Console, command};
use laravel::mail;
use laravel::model::{create, update};
use laravel::stream::TryStreamExt;
use laravel::time::tz::TimeZone;

use crate::doctor::{self, Finding};
use crate::google::ServiceAccount;
use crate::http::handlers::{invitations, setup};
use crate::import::queue;
use crate::models::api_key::Scope;
use crate::models::site::{is_domain, new_script_id, normalize_domain};
use crate::models::user::Role;
use crate::models::{Goal, Site, User, api_key};
use crate::stats::rollup;
use crate::{backup, demo, export, reports, two_factor};

/// Print the URL of the page that creates the first user.
#[command("setup:url")]
async fn setup_url(console: &mut Console) -> laravel::Result<()> {
    match setup::url().await? {
        Some(url) => console.line(url),
        None => console.info("The setup is complete. The server has a user."),
    }

    Ok(())
}

/// Examine the installation and print the problems.
#[command("doctor")]
async fn run_doctor(console: &mut Console) -> laravel::Result<()> {
    let mut problems = 0;
    for finding in doctor::examine().await? {
        match finding {
            Finding::Good(text) => console.line(format!("ok       {text}")),
            Finding::Warning(text) => console.line(format!("warning  {text}")),
            Finding::Problem(text) => {
                problems += 1;
                console.line(format!("PROBLEM  {text}"));
            }
        }
    }
    if problems > 0 {
        return Err(laravel::Error::msg(format!("Problems found: {problems}.")));
    }

    Ok(())
}

/// Send a test email with the mailer of this server.
#[command("mail:test")]
async fn test_mail(
    /// The address that gets the email.
    to: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let mailer = laravel::config().mail.default.clone();
    mail::to(to.as_str())
        .send(reports::TestMail {
            url: laravel::config().app.url.to_string(),
        })
        .await?;
    if mailer == "log" {
        console.info("MAIL_MAILER is `log`, so the email is only in the log.");
    } else {
        console.info(format!("The mailer `{mailer}` accepted the email."));
    }

    Ok(())
}

/// Create the site demo.example with random visits.
#[command("demo")]
async fn create_demo(console: &mut Console) -> laravel::Result<()> {
    const DOMAIN: &str = "demo.example";
    if Site::by_domain(DOMAIN).await?.is_some() {
        return Err(laravel::Error::msg(format!("The site {DOMAIN} already exists.")));
    }
    let site = create!(Site {
        domain: DOMAIN,
        script_id: new_script_id(),
        timezone: "UTC",
        public: false,
        weekly_to: "",
        monthly_to: "",
        alert_to: "",
        alert_above: 0,
        alert_below: 0,
        exclude_addresses: "",
        exclude_pages: "",
        keep_months: 0
    })
    .await?;
    for path in ["/pricing", "/docs/**"] {
        create!(Goal { site_id: site.id, path }).await?;
    }
    demo::fill(&site).await?;
    console.info(format!("Site {DOMAIN} created."));

    Ok(())
}

/// Create an administrator, or change the password of an existing user.
#[command("user:create")]
async fn create_user(
    /// If you omit this option, the command asks for the email.
    #[arg(long)]
    email: Option<String>,
    /// If you omit this option, the command asks for the password.
    #[arg(long)]
    password: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let email = match email {
        Some(email) => email,
        None => console.ask("Email").required(true).await?,
    }
    .trim()
    .to_lowercase();
    let password = match password {
        Some(password) => password,
        None => {
            console
                .password("Password (10 characters or more)")
                .required(true)
                .await?
        }
    };
    if !email.contains('@') {
        return Err(laravel::Error::msg("The email is not valid."));
    }
    if password.chars().count() < 10 {
        return Err(laravel::Error::msg("The password must have 10 characters or more."));
    }

    if let Some(mut user) = User::query().filter(User::email.eq(&email)).first().await? {
        update!(user {
            password: password.as_str()
        })
        .await?;
        invitations::revoke(&email).await?;
        console.info("Password changed.");
    } else {
        create!(User {
            name: email.as_str(),
            email: email.as_str(),
            password: password.as_str(),
            role: Role::Admin,
            all_sites: false
        })
        .await?;
        console.info("User created.");
    }

    Ok(())
}

/// Turn off the second step of the login of a user. Use it when the person lost the phone and the recovery codes.
#[command("user:one-step")]
async fn one_step(
    /// The email of the user.
    email: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let email = email.trim().to_lowercase();
    let Some(user) = User::query().filter(User::email.eq(&email)).first().await? else {
        return Err(laravel::Error::msg(format!("The user {email} does not exist.")));
    };
    two_factor::stop(&user).await?;
    console.info("The login of this user has one step now.");

    Ok(())
}

/// Add a site and print its script tag.
#[command("site:add")]
async fn add_site(
    /// The domain of the site, for example example.com.
    domain: String,
    /// The time zone of the reports, for example America/Mexico_City.
    #[arg(long, default_value = "UTC")]
    timezone: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let domain = normalize_domain(&domain);
    if !is_domain(&domain) {
        return Err(laravel::Error::msg(format!(
            "The domain {domain} is not valid. Use a domain like example.com."
        )));
    }
    if TimeZone::get(&timezone).is_err() {
        return Err(laravel::Error::msg(format!("The time zone {timezone} does not exist.")));
    }
    if Site::by_domain(&domain).await?.is_some() {
        return Err(laravel::Error::msg(format!("The site {domain} already exists.")));
    }
    create!(Site {
        domain: domain.as_str(),
        script_id: new_script_id(),
        timezone,
        public: false,
        weekly_to: "",
        monthly_to: "",
        alert_to: "",
        alert_above: 0,
        alert_below: 0,
        exclude_addresses: "",
        exclude_pages: "",
        keep_months: 0
    })
    .await?;

    let url = laravel::config().app.url.to_string();
    console.info(format!("Site {domain} added. Put this tag in the <head> of the site:"));
    console.line(format!(
        "<script defer src=\"{}/js/plume.js\"></script>",
        url.trim_end_matches('/')
    ));

    Ok(())
}

/// Print the domain and the time zone of each site.
#[command("site:list")]
async fn list_sites(console: &mut Console) -> laravel::Result<()> {
    for site in Site::query().order_by(Site::domain.asc()).get().await? {
        console.line(format!("{}\t{}", site.domain, site.timezone));
    }

    Ok(())
}

/// Delete a site and all its data.
#[command("site:delete")]
async fn delete_site(
    /// The domain of a site in Plume.
    domain: String,
    /// Do not ask for a confirmation.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let site = find_site(&domain).await?;
    let question = format!("Delete {} and all its data?", site.domain);
    if !force && !console.confirm(&question).default(false).await? {
        return Err(laravel::Error::msg(format!(
            "The site {} did not change. To delete it with no question, add --force.",
            site.domain
        )));
    }
    let domain = site.domain.clone();
    site.erase().await?;
    console.info(format!("Site {domain} deleted."));

    Ok(())
}

/// Create a key for the API and print it one time.
#[command("key:create")]
async fn create_key(
    /// A name that tells you who uses the key.
    name: String,
    /// The domain of the only site that the key can read. Without this option, the key reads all sites.
    #[arg(long)]
    site: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    if name.trim().is_empty() {
        return Err(laravel::Error::msg("Give the key a name."));
    }
    let scope = match site {
        Some(domain) => Scope::Site(find_site(&domain).await?.id),
        None => Scope::AllSites,
    };
    let token = api_key::create(name.trim(), scope).await?;
    console.line(token);

    Ok(())
}

/// Build the daily and monthly totals now. The server also builds them in the background, but slowly.
#[command("totals:build")]
async fn build_totals(console: &mut Console) -> laravel::Result<()> {
    for site in Site::query().get().await? {
        rollup::run(&site, None).await?;
        console.info(format!("The totals of {} are ready.", site.domain));
    }

    Ok(())
}

/// Import the ZIP file of a Plausible export, a folder with its CSV files, or the CSV file of a Plume export.
#[command("import:file")]
async fn import_file(
    /// The domain of a site in Plume.
    domain: String,
    /// The path of the ZIP file, the folder or the CSV file.
    path: PathBuf,
    console: &mut Console,
) -> laravel::Result<()> {
    let site = find_site(&domain).await?;
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let message = queue::import_file(&site, &path, &name)
        .await?
        .map_err(laravel::Error::msg)?;
    console.info(message);

    Ok(())
}

/// Import the history of a Google Analytics 4 property.
#[command("import:google")]
async fn import_google(
    /// The domain of a site in Plume.
    domain: String,
    /// The number of the property, for example 123456789.
    property: String,
    /// The JSON key of a service account that can read the property.
    key: PathBuf,
    console: &mut Console,
) -> laravel::Result<()> {
    let site = find_site(&domain).await?;
    let content = std::fs::read(&key)
        .map_err(|error| laravel::Error::msg(format!("Could not read {}: {error}.", key.display())))?;
    let account = ServiceAccount::parse(&content).map_err(laravel::Error::msg)?;
    let id = queue::create_google(&site).await?;
    let message = queue::import_google(&site, id, &property, &account)
        .await?
        .map_err(laravel::Error::msg)?;
    console.info(message);

    Ok(())
}

/// Write the daily sums of a site to a CSV file.
#[command("export")]
async fn export_site(
    /// The domain of a site in Plume.
    domain: String,
    /// The path of the new CSV file.
    path: PathBuf,
    console: &mut Console,
) -> laravel::Result<()> {
    let site = find_site(&domain).await?;
    check_folder(&path)?;
    if path.exists() {
        return Err(laravel::Error::msg(format!(
            "The file {} already exists.",
            path.display()
        )));
    }
    let mut file = std::fs::File::create_new(&path)?;
    let mut parts = std::pin::pin!(export::csv(site));
    while let Some(part) = parts.try_next().await? {
        file.write_all(&part)?;
    }
    console.info(format!("Wrote {}.", path.display()));

    Ok(())
}

/// Write a copy of the database to a file. The server can run at the same time.
#[command("backup")]
async fn write_backup(
    /// The path of the new database file.
    path: PathBuf,
    console: &mut Console,
) -> laravel::Result<()> {
    check_folder(&path)?;
    backup::write(&path).await?;
    console.info(format!("Wrote {}.", path.display()));

    Ok(())
}

fn check_folder(path: &Path) -> laravel::Result<()> {
    let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty());
    match folder {
        Some(folder) if !folder.is_dir() => Err(laravel::Error::msg(format!(
            "Could not write {}. The folder does not exist.",
            path.display()
        ))),
        _ => Ok(()),
    }
}

async fn find_site(domain: &str) -> laravel::Result<Site> {
    Site::by_domain(&normalize_domain(domain))
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("The site {domain} does not exist. Add it with site:add.")))
}
