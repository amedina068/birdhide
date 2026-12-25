use std::fmt::Write as _;
use std::io::Write as _;
use std::time::Duration;

use app::import::queue;
use app::models::{Site, User};
use laravel::http::client::{self, Attachment, Request};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{db, task};
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;

use crate::{Visitor, google_key, query};

const DAYS: [&str; 2] = ["2026-01-01", "2026-05-31"];

#[laravel::test]
async fn a_user_uploads_a_plausible_export(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let url = format!("/sites/{}/imports", site.domain);

    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    archive
        .start_file("imported_visitors_20260101_20260102.csv", SimpleFileOptions::default())
        .expect("a zip entry");
    archive.write_all(
        b"date,visitors,pageviews,bounces,visits,visit_duration\n2026-01-01,10,30,5,12,1200\n2026-01-02,20,40,10,20,2000\n",
    )?;
    let archive = archive.finish().expect("a zip file").into_inner();

    // The browser sends the file in parts. The server ignores a part that it already has.
    let import = json!({ "name": "export.zip", "size": archive.len() });
    let response = app.post(&url).acting_as(&user).json(import).await;
    let id = response.json()["id"].clone();
    let send = async |offset: usize, part: &[u8]| {
        let response = app
            .put(format!("{url}/{id}?offset={offset}"))
            .acting_as(&user)
            .header("content-type", "application/octet-stream")
            .body(part.to_vec())
            .await;
        response.assert_ok();
        laravel::Result::<Value>::Ok(response.json()["received"].clone())
    };
    let (first, second) = archive.split_at(100);
    assert_eq!(send(0, first).await?, 100);
    assert_eq!(send(0, first).await?, 100);
    assert_eq!(status(&app, &user, &url).await?["status"], "uploading");
    assert_eq!(send(100, second).await?, archive.len());
    assert_eq!(status(&app, &user, &url).await?["status"], "waiting");

    queue::run_due().await?;
    let import = status(&app, &user, &url).await?;
    assert_eq!(import["status"], "done");
    assert_eq!(import["message"], "Imported 2 days and 30 visitors.");
    let body = json!({ "metrics": ["visitors", "pageviews"], "period": DAYS });
    assert_eq!(query(&app, &site, body).await?, json!([[30, 70]]));

    // The deletion of the import takes its days out of the reports.
    app.delete(format!("{url}/{id}"))
        .acting_as(&user)
        .await
        .assert_no_content();
    assert_eq!(status(&app, &user, &url).await?["status"], "deleting");
    queue::run_due().await?;
    let body = json!({ "metrics": ["visitors"], "period": DAYS });
    assert_eq!(query(&app, &site, body).await?, json!([[0]]));

    upload(&app, &user, &site, "export.zip", b"not a zip file").await?;
    let import = status(&app, &user, &url).await?;
    assert_eq!(import["status"], "failed");
    let reason = import["message"].as_str().unwrap_or_default();
    assert!(reason.starts_with("Could not read export.zip"), "{reason}");

    let import = json!({ "name": "notes.txt", "size": 10 });
    app.post(&url)
        .acting_as(&user)
        .json(import)
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn an_export_moves_the_reports_to_another_site(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (old, new) = (Site::factory().create().await?, Site::factory().create().await?);
    for (day, last) in [("2026-04-30T10:00:00Z", 1), ("2026-05-01T10:00:00Z", 2)] {
        app.travel_to(day.parse::<Timestamp>()?);
        let visitor = Visitor::new(&app, &old, last);
        visitor
            .view_from("/?utm_campaign=-may", "https://www.google.com/")
            .await;
        app.travel(1.minutes());
        visitor.view("/pricing").await;
        visitor.event("=Signup", "/pricing", json!({ "plan": "pro" })).await;
    }

    let response = app.get(format!("/sites/{}/export", old.domain)).acting_as(&user).await;
    response.assert_ok();
    let csv = response.text();
    assert!(
        csv.contains("'=Signup"),
        "a spreadsheet must not run the name as a formula"
    );
    upload(&app, &user, &new, "plume.csv", csv.as_bytes()).await?;

    let reports = [
        (
            json!([
                "visitors",
                "visits",
                "pageviews",
                "events",
                "bounce_rate",
                "visit_duration"
            ]),
            json!([]),
        ),
        (json!(["visitors", "pageviews"]), json!(["page"])),
        (json!(["visitors"]), json!(["day"])),
        (json!(["visitors"]), json!(["source"])),
        (json!(["visitors"]), json!(["utm_campaign"])),
        (json!(["visitors"]), json!(["exit_page"])),
        (json!(["visitors", "events"]), json!(["goal"])),
    ];
    for (metrics, dimensions) in reports {
        let body = json!({ "metrics": metrics, "by": dimensions, "period": DAYS });
        assert_eq!(
            query(&app, &old, body.clone()).await?,
            query(&app, &new, body).await?,
            "{dimensions}"
        );
    }

    Ok(())
}

#[laravel::test]
async fn it_imports_a_google_analytics_property(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let http = client::fake()
        .with("oauth2.googleapis.com/*", json!({ "access_token": "secret" }))
        .with("analyticsdata.googleapis.com/*", google);
    let key = google_key();

    let import = async |property: &str, key: &str| {
        app.post(format!("/sites/{}/imports/google", site.domain))
            .acting_as(&user)
            .form(json!({ "property": property }))
            .attach("key", Attachment::from_data(key.to_owned(), "key.json"))
            .await
    };
    import("123", "{}").await.assert_invalid(&["key"]);
    import("properties/123", &key).await.assert_invalid(&["property"]);
    http.assert_nothing_sent();
    import("123", &key).await.assert_redirect();
    let url = format!("/sites/{}/imports", site.domain);
    while status(&app, &user, &url).await?["status"] != "done" {
        task::sleep(Duration::from_millis(20)).await;
    }

    let run = async |metrics: Value, dimension: &str| {
        let body = json!({ "metrics": metrics, "by": [dimension], "period": DAYS });
        query(&app, &site, body).await
    };
    assert_eq!(
        run(json!(["visitors", "visits", "pageviews", "bounce_rate"]), "day").await?,
        json!([["2026-05-01", 8, 10, 25, 40]])
    );
    assert_eq!(
        run(json!(["visitors"]), "source").await?,
        json!([["Direct / None", 8], ["Google", 8]])
    );
    assert_eq!(run(json!(["visitors"]), "os").await?, json!([["Mac", 8]]));
    assert_eq!(
        run(json!(["visitors", "events"]), "goal").await?,
        json!([["sign_up", 2, 3]])
    );

    Ok(())
}

#[laravel::test]
async fn a_stopped_import_continues(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let url = format!("/sites/{}/imports", site.domain);

    // The process stopped after the last part of the reports. Some rows were already deleted.
    upload(
        &app,
        &user,
        &site,
        "imported_visitors.csv",
        b"date,visitors\n2026-05-01,8\n",
    )
    .await?;
    db::query!("UPDATE imports SET status = 'cleaning', message = 'Imported 1 days and 8 visitors.'")
        .update()
        .await?;
    queue::run_due().await?;
    assert_eq!(status(&app, &user, &url).await?["status"], "done");

    let body = json!({ "metrics": ["visitors"], "period": DAYS });
    assert_eq!(query(&app, &site, body).await?, json!([[8]]));

    Ok(())
}

#[laravel::test]
async fn a_repeated_part_does_not_damage_the_file(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let file = b"date,visitors\n2026-05-01,8\n".repeat(20_000);
    for _ in 0..20 {
        let id = queue::create_upload(&site, "imported_visitors.csv", i64::try_from(file.len())?).await?;
        let import = queue::find(&site, id).await?.expect("the import exists");
        let sent = task::join!(import.add_part(0, file.clone()), import.add_part(0, file.clone()));
        assert_eq!((sent.0?, sent.1?), (file.len() as u64, file.len() as u64));
        assert_eq!(import.add_part(0, Vec::new()).await?, file.len() as u64);

        // The answer to the repeated part can come after the start of the import.
        db::query!("UPDATE imports SET status = 'reading' WHERE id = {id}")
            .update()
            .await?;
        import.add_part(0, file.clone()).await?;
        let import = queue::find(&site, id).await?.expect("the import exists");
        assert_eq!(import.status, "reading");
        assert!(!import.remove().await?, "the import runs");
        db::query!("UPDATE imports SET status = 'failed' WHERE id = {id}")
            .update()
            .await?;
        assert!(import.remove().await?);
    }

    Ok(())
}

#[laravel::test]
async fn a_large_file_goes_to_the_disk_in_batches(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;

    // Each page has rows in many batches, so the import must add them.
    let mut csv = String::from("date,page,visitors,visits,pageviews\n");
    for _ in 0..3 {
        for page in 0..25_000 {
            writeln!(csv, "2026-05-01,/page-{page},1,1,2")?;
        }
    }
    upload(&app, &user, &site, "imported_pages.csv", csv.as_bytes()).await?;

    let body = json!({
        "metrics": ["visitors", "pageviews"], "by": ["page"], "period": DAYS,
        "filters": [["page", "is", ["/page-24999"]]],
    });
    assert_eq!(query(&app, &site, body).await?, json!([["/page-24999", 3, 6]]));

    Ok(())
}

async fn upload(app: &Application, user: &User, site: &Site, name: &str, file: &[u8]) -> laravel::Result<()> {
    let url = format!("/sites/{}/imports", site.domain);
    let import = json!({ "name": name, "size": file.len() });
    let response = app.post(&url).acting_as(user).json(import).await;
    let id = response.json()["id"].clone();
    app.put(format!("{url}/{id}?offset=0"))
        .acting_as(user)
        .header("content-type", "application/octet-stream")
        .body(file.to_vec())
        .await
        .assert_ok();

    queue::run_due().await
}

/// The newest import of the site.
async fn status(app: &Application, user: &User, url: &str) -> laravel::Result<Value> {
    Ok(app.get(url).acting_as(user).await.json()[0].clone())
}

/// Answers a `runReport` request as Google does.
fn google(request: &Request) -> Value {
    let body: Value = request.json().expect("a JSON body");
    let names = |key: &str| -> Vec<String> {
        let list = body[key].as_array().expect("a list");
        list.iter()
            .map(|item| item["name"].as_str().expect("a name").to_owned())
            .collect()
    };
    let dimensions = names("dimensions");
    let variants: &[usize] = if dimensions
        .iter()
        .any(|name| matches!(name.as_str(), "sessionSource" | "eventName"))
    {
        &[0, 1]
    } else {
        &[0]
    };
    let rows: Vec<Value> = variants
        .iter()
        .map(|&variant| {
            let dimension = |name: &String| match name.as_str() {
                "date" => "20260501",
                "sessionSource" => ["(direct)", "google"][variant],
                "sessionMedium" => ["(none)", "organic"][variant],
                "eventName" => ["page_view", "sign_up"][variant],
                "operatingSystem" => "Macintosh",
                _ => "(not set)",
            };
            let is_event = dimensions.contains(&"eventName".to_owned());
            let metric = |name: &String| match name.as_str() {
                "totalUsers" if is_event => "2",
                "totalUsers" | "activeUsers" => "8",
                "sessions" => "10",
                "engagedSessions" => "6",
                "screenPageViews" => "25",
                "eventCount" => "3",
                _ => "120.75",
            };
            json!({
                "dimensionValues": dimensions.iter().map(|name| json!({ "value": dimension(name) })).collect::<Vec<_>>(),
                "metricValues": names("metrics").iter().map(|name| json!({ "value": metric(name) })).collect::<Vec<_>>(),
            })
        })
        .collect();

    json!({ "rows": rows, "rowCount": rows.len() })
}

/// The compressed file is small, but the reader must not keep its only row in memory.
#[laravel::test]
async fn an_import_stops_at_a_very_long_row(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let folder = std::env::temp_dir().join(format!("plume-{}", laravel::str::random(12)));
    std::fs::create_dir_all(&folder)?;
    let file = folder.join("export.zip");
    let mut archive = zip::ZipWriter::new(std::fs::File::create(&file)?);
    archive
        .start_file("imported_pages.csv", SimpleFileOptions::default())
        .expect("a zip entry");
    archive.write_all(b"date,page,visitors\n2026-01-01,\"")?;
    archive.write_all(&vec![b'a'; 3 * 1024 * 1024])?;
    archive.write_all(b"\",1\n")?;
    archive.finish().expect("a zip file");

    let result = queue::import_file(&site, &file, "export.zip").await?;
    std::fs::remove_dir_all(&folder)?;
    assert!(result.expect_err("a message").contains("more than 1 MB"));

    Ok(())
}

#[laravel::test]
async fn a_site_has_a_limit_of_open_uploads(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let start = async || {
        app.post(format!("/sites/{}/imports", site.domain))
            .acting_as(&user)
            .json(json!({ "name": "export.zip", "size": 10 }))
            .await
    };
    for _ in 0..3 {
        start().await.assert_ok();
    }
    start().await.assert_invalid(&["name"]);

    Ok(())
}
