//! Import and export of the daily sums of a site.

use laravel::http::{Download, UploadedFile};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::{inertia, task};

use crate::export;
use crate::google::ServiceAccount;
use crate::import::google;
use crate::import::{Rows, files};
use crate::models::Site;

pub async fn show(site: Site) -> laravel::Result<Download> {
    let today = laravel::now().timestamp().to_zoned_datetime(site.tz()).date();

    Ok(Download::new(
        format!("birdhide-{}-{today}.csv", site.domain),
        export::csv(&site).await?,
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewImport {
    #[validate(required, extensions("zip", "csv"))]
    file: UploadedFile,
}

pub async fn store(site: Site, Valid(input): Valid<NewImport>) -> laravel::Result<Redirect> {
    let mut rows = Rows::new(&site).await?;
    let path = input.file.path().to_owned();
    let name = input.file.client_name().to_owned();
    let read = task::spawn_blocking(move || files::read(&path, &name, &mut rows).map(|()| rows)).await?;
    let rows = match read {
        Ok(rows) => rows,
        Err(message) => invalid!(file => message),
    };
    inertia::flash("toast", rows.save(&site).await?.message())?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewGoogleImport {
    #[validate(required, max_length(20))]
    property: String,
    /// The JSON key of a service account. It stays in memory for this request only.
    #[validate(required, extensions("json"), max_kilobytes(64))]
    key: UploadedFile,
}

pub async fn google(site: Site, Valid(input): Valid<NewGoogleImport>) -> laravel::Result<Redirect> {
    let account = match ServiceAccount::parse(&input.key.bytes().await?) {
        Ok(account) => account,
        Err(message) => invalid!(key => message),
    };
    let mut rows = Rows::new(&site).await?;
    if let Err(message) = google::read(&site, input.property.trim(), &account, &mut rows).await? {
        invalid!(property => message);
    }
    inertia::flash("toast", rows.save(&site).await?.message())?;

    Ok(Redirect::back())
}
