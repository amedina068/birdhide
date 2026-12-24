use std::io::Write;

use app::models::{Site, User};
use laravel::http::client::{self, Attachment, Request};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;

use crate::{Visitor, google_key, query};

const DAYS: [&str; 2] = ["2026-01-01", "2026-05-31"];

#[laravel::test]
async fn a_user_uploads_a_plausible_export(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let url = format!("/sites/{}/import", site.domain);

    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    archive
        .start_file("imported_visitors_20260101_20260102.csv", SimpleFileOptions::default())
        .expect("a zip entry");
    archive.write_all(
        b"date,visitors,pageviews,bounces,visits,visit_duration\n2026-01-01,10,30,5,12,1200\n2026-01-02,20,40,10,20,2000\n",
    )?;
    let archive = archive.finish().expect("a zip file").into_inner();

    app.post(&url)
        .acting_as(&user)
        .attach("file", Attachment::from_data(archive, "export.zip"))
        .await
        .assert_redirect();
    let body = json!({ "metrics": ["visitors", "pageviews"], "date_range": DAYS });
    assert_eq!(query(&app, &site, body).await?, json!([[30, 70]]));

    app.post(&url)
        .acting_as(&user)
        .attach("file", Attachment::from_data("not a zip file", "export.zip"))
        .await
        .assert_invalid(&["file"]);

    Ok(())
}

#[laravel::test]
async fn an_export_moves_the_reports_to_another_site(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (old, new) = (Site::factory().create().await?, Site::factory().create().await?);
    for (day, last) in [("2026-05-01T10:00:00Z", 1), ("2026-05-02T10:00:00Z", 2)] {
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
    app.post(format!("/sites/{}/import", new.domain))
        .acting_as(&user)
        .attach("file", Attachment::from_data(csv.to_owned(), "birdhide.csv"))
        .await
        .assert_redirect();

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
        (json!(["visitors", "pageviews"]), json!(["event:page"])),
        (json!(["visitors"]), json!(["time:day"])),
        (json!(["visitors"]), json!(["visit:source"])),
        (json!(["visitors"]), json!(["visit:utm_campaign"])),
        (json!(["visitors"]), json!(["visit:exit_page"])),
        (json!(["visitors", "events"]), json!(["event:goal"])),
    ];
    for (metrics, dimensions) in reports {
        let body = json!({ "metrics": metrics, "dimensions": dimensions, "date_range": DAYS });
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
        app.post(format!("/sites/{}/import/google", site.domain))
            .acting_as(&user)
            .form(json!({ "property": property }))
            .attach("key", Attachment::from_data(key.to_owned(), "key.json"))
            .await
    };
    import("123", "{}").await.assert_invalid(&["key"]);
    import("properties/123", &key).await.assert_invalid(&["property"]);
    http.assert_nothing_sent();
    import("123", &key).await.assert_redirect();

    let run = async |metrics: Value, dimension: &str| {
        let body = json!({ "metrics": metrics, "dimensions": [dimension], "date_range": DAYS });
        query(&app, &site, body).await
    };
    assert_eq!(
        run(json!(["visitors", "visits", "pageviews", "bounce_rate"]), "time:day").await?,
        json!([["2026-05-01", 8, 10, 25, 40]])
    );
    assert_eq!(
        run(json!(["visitors"]), "visit:source").await?,
        json!([["Direct / None", 8], ["Google", 8]])
    );
    assert_eq!(run(json!(["visitors"]), "visit:os").await?, json!([["Mac", 8]]));
    assert_eq!(
        run(json!(["visitors", "events"]), "event:goal").await?,
        json!([["sign_up", 2, 3]])
    );

    Ok(())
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
