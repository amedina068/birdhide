//! Import and export of the daily sums of a site.

use laravel::http::{Download, UploadedFile};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::{inertia, task};
use serde_json::{Value, json};

use crate::export;
use crate::google::ServiceAccount;
use crate::import::google;
use crate::import::queue::{self, Import};
use crate::models::Site;

pub async fn show(site: Site) -> Download {
    let today = laravel::now().timestamp().to_zoned_datetime(site.tz()).date();

    Download::try_stream(format!("plume-{}-{today}.csv", site.domain), export::csv(site))
}

/// The last imports, with their progress.
pub async fn index(site: Site) -> laravel::Result<Json<Vec<Import>>> {
    Ok(Json(queue::latest(&site).await?))
}

/// A file can have 10 GB, so a site cannot start uploads without a limit.
const MAX_FILES: i64 = 3;

#[laravel::input]
#[validate(authenticated)]
pub struct NewImport {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(between(1, 10_737_418_240).message("The file is empty, or it has more than 10 GB."))]
    size: i64,
}

/// Start an upload. The browser sends the file in parts, so a proxy with a body limit accepts a large file.
pub async fn store(site: Site, Valid(input): Valid<NewImport>) -> laravel::Result<Json<Value>> {
    let name = input.name.to_lowercase();
    if !name.ends_with(".zip") && !name.ends_with(".csv") {
        invalid!(name => "The file must be a ZIP file or a CSV file.");
    }
    if queue::open_files(&site).await? >= MAX_FILES {
        invalid!(name => "This site already has three imports that are not complete. Wait for them, or delete them.");
    }
    let id = queue::create_upload(&site, &input.name, input.size).await?;

    Ok(Json(json!({ "id": id })))
}

#[laravel::query]
pub struct Part {
    offset: u64,
}

pub async fn update(
    Params((_, id)): Params<(String, i64)>,
    site: Site,
    Query(part): Query<Part>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let import = queue::find(&site, id).await?.or_abort(404)?;
    if import.status != "uploading" {
        return Err(laravel::abort(409));
    }
    let body = request.content().or_abort(400)?.to_vec();

    Ok(Json(json!({ "received": import.add_part(part.offset, body).await? })))
}

pub async fn destroy(Params((_, id)): Params<(String, i64)>, site: Site) -> laravel::Result<Response> {
    let import = queue::find(&site, id).await?.or_abort(404)?;
    if !import.remove().await? {
        return Err(laravel::abort(409));
    }

    Ok(StatusCode::NO_CONTENT.into_response())
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewGoogleImport {
    #[validate(required, max_length(20))]
    property: String,
    /// The JSON key of a service account. It stays in memory until the end of the import only.
    #[validate(required, extensions("json"), max_kilobytes(64))]
    key: UploadedFile,
}

pub async fn google(site: Site, Valid(input): Valid<NewGoogleImport>) -> laravel::Result<Redirect> {
    let account = match ServiceAccount::parse(&input.key.bytes().await?) {
        Ok(account) => account,
        Err(message) => invalid!(key => message),
    };
    let property = input.property.trim().to_owned();
    if let Err(message) = google::check_property(&property) {
        invalid!(property => message);
    }
    let id = queue::create_google(&site).await?;
    task::background(async move {
        // The list of imports shows the message of an error.
        queue::import_google(&site, id, &property, &account).await.map(drop)
    })?;
    inertia::flash("toast", "The import started.")?;

    Ok(Redirect::back())
}
