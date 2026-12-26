use app::models::{Site, User};
use app::retention;
use app::stats::rollup;
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::{CHROME, Visitor, query};

fn settings(changes: Value) -> Value {
    let mut form = json!({ "timezone": "UTC", "public": false });
    for (name, value) in changes.as_object().expect("an object") {
        form[name] = value.clone();
    }
    form
}

#[laravel::test]
async fn a_site_does_not_count_the_excluded_events(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let other = Site::factory().create().await?;
    let save = async |changes: Value| {
        app.put(format!("/sites/{}/settings", site.domain))
            .acting_as(&user)
            .json(settings(changes))
            .await
    };
    save(json!({ "exclude_addresses": "office" }))
        .await
        .assert_invalid(&["exclude_addresses"]);
    save(json!({ "exclude_pages": "admin" }))
        .await
        .assert_invalid(&["exclude_pages"]);
    save(json!({ "exclude_addresses": "203.0.113.5\n198.51.100.0/24", "exclude_pages": "/admin/*" }))
        .await
        .assert_redirect();

    let send = async |ip: [u8; 4], path: &str| {
        let sites = format!("{},{}", site.domain, other.domain);
        let body = json!({ "name": "pageview", "url": format!("https://a.test{path}"), "site": sites });
        app.post("/api/v1/events")
            .with_ip(ip)
            .header("user-agent", CHROME)
            .body(body.to_string())
            .await
            .assert_accepted();
    };
    send([203, 0, 113, 5], "/").await;
    send([198, 51, 100, 77], "/").await;
    send([192, 0, 2, 1], "/admin/users").await;
    send([192, 0, 2, 1], "/pricing").await;

    let pages = |site| {
        let body = json!({ "metrics": ["pageviews"], "period": "today", "by": ["page"], "sort": ["page"] });
        query(&app, site, body)
    };
    assert_eq!(pages(&site).await?, json!([["/pricing", 1]]));
    // Each site has its own lists.
    assert_eq!(
        pages(&other).await?,
        json!([["/", 2], ["/admin/users", 1], ["/pricing", 1]])
    );

    let body = json!({ "name": "pageview", "url": "https://a.test/", "site": site.domain });
    app.post("/api/v1/events")
        .with_ip([203, 0, 113, 5])
        .header("user-agent", CHROME)
        .body(body.to_string())
        .await
        .assert_header("x-plume-drop-reason", "excluded");

    Ok(())
}

#[laravel::test]
async fn a_site_with_a_limit_loses_only_its_old_data(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let other = Site::factory().create().await?;
    for day in ["2026-01-10", "2026-02-28", "2026-03-01", "2026-05-05"] {
        app.travel_to(format!("{day}T12:00:00Z").parse::<Timestamp>()?);
        for site in [&site, &other] {
            Visitor::new(&app, site, 1).view("/").await;
        }
    }
    for id in [site.id, other.id] {
        for day in ["2025-12-01", "2026-03-02"] {
            db::query!(
                "INSERT INTO imported (site_id, kind, day, value, visitors, pageviews) VALUES ({id}, 'total', {day}, '', 5, 5)"
            )
            .insert()
            .await?;
        }
    }
    app.travel_to("2026-05-20T12:00:00Z".parse::<Timestamp>()?);
    rollup::run(&site, None).await?;
    rollup::run(&other, None).await?;

    let totals = async |site: &Site, filters: Value| {
        let body = json!({
            "metrics": ["pageviews"], "period": ["2025-01-01", "2026-05-20"], "by": ["month"], "filters": filters,
        });
        query(&app, site, body).await
    };
    let before = totals(&other, json!([])).await?;
    retention::run(&site).await?;
    assert_eq!(totals(&site, json!([])).await?, before, "the default has no limit");

    app.put(format!("/sites/{}/settings", site.domain))
        .acting_as(&user)
        .json(settings(json!({ "keep_months": 2 })))
        .await
        .assert_redirect();
    retention::run_due().await?;

    // May is the current month, so March and April are the two complete months. The totals and the visits agree.
    let kept = totals(&site, json!([])).await?;
    assert_eq!(kept.as_array().map(Vec::len), Some(2), "{kept}");
    assert_eq!(kept[0][1], 6);
    assert_eq!(kept[1][1], 1);
    assert_eq!(
        totals(&site, json!([["page", "is", ["/"]]]))
            .await?
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    let id = site.id;
    let left: Vec<(i64, i64, i64)> = db::query!(
        "SELECT (SELECT COUNT(*) FROM visits WHERE site_id = {id}), (SELECT COUNT(*) FROM events WHERE site_id = {id}),
            (SELECT COUNT(*) FROM imported WHERE site_id = {id})"
    )
    .select_as()
    .await?;
    assert_eq!(left, [(2, 2, 1)]);
    assert_eq!(
        totals(&other, json!([])).await?,
        before,
        "the other site keeps its data"
    );

    // The totals continue to agree after the next run.
    rollup::run(&site, None).await?;
    assert_eq!(totals(&site, json!([])).await?, kept);

    Ok(())
}
