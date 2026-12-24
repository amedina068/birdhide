use std::time::{Duration, Instant};

use app::models::{Goal, Site};
use app::stats::rollup;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{db, task};
use serde_json::{Value, json};

use crate::report;

/// Many visitors on random days. Some visits cross midnight in UTC, and others cross midnight in the site.
async fn fill(site: &Site) -> laravel::Result<()> {
    let id = site.id;
    db::query!(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1500)
         INSERT INTO visits (
            site_id, visitor, started_at, last_at, duration, pageviews, events, bounce, hostname, entry_page, exit_page,
            channel, source, referrer, utm_source, utm_medium, utm_campaign, utm_content, utm_term, country, region,
            city, device, browser, browser_version, os, os_version
         )
         SELECT {id}, at / 86400 * 100 + i * 7919 % 13, at, at, i % 50, 0, 0, i % 3 = 0, 'a.dev', '', '', 'Direct',
            'source ' || (i * 31 % 5), '', '', '', '', '', '', substr('MXUSES', i % 3 * 2 + 1, 2), '', '', 'Mobile',
            'Chrome', '1', 'iOS', '1'
         FROM (SELECT i, 1767225600 + i * 7907 % (100 * 86400) AS at FROM n)"
    )
    .insert()
    .await?;
    // Four events for each visit, with 25 minutes between them.
    db::query!(
        "INSERT INTO events (site_id, visit_id, visitor, at, name, hostname, path, scroll, engaged)
         SELECT site_id, v.id, visitor, started_at + k.value * 1500,
            CASE WHEN (v.id + k.value) % 4 = 0 THEN 'Signup' ELSE 'pageview' END, 'a.dev',
            '/blog/' || ((v.id * 17 + k.value / 2) % 6), CASE WHEN v.id % 2 THEN 10 * k.value END, (v.id + k.value) % 3 * 1000
         FROM visits v, json_each('[0,1,2,3]') k WHERE site_id = {id}"
    )
    .insert()
    .await?;
    db::query!(
        "UPDATE visits SET last_at = started_at + 4500, events = 4,
            pageviews = (SELECT COUNT(*) FROM events e WHERE e.visit_id = visits.id AND e.name = 'pageview'),
            entry_page = (
                SELECT path FROM events e WHERE e.visit_id = visits.id AND e.name = 'pageview' ORDER BY at LIMIT 1
            )
         WHERE site_id = {id}"
    )
    .update()
    .await?;
    // A visitor who has a page in two reports, and imported days before the first visit.
    for (kind, value) in [
        ("total", ""),
        ("page", "/blog/1"),
        ("source", "source 1"),
        ("event", "Signup"),
    ] {
        db::query!(
            "INSERT INTO imported (site_id, kind, day, value, visitors, visits, pageviews, events, started, bounces)
             VALUES ({id}, {kind}, '2025-11-20', {value}, 5, 6, 7, 8, 6, 2),
                ({id}, {kind}, '2025-12-02', {value}, 3, 3, 3, 3, 3, 1)"
        )
        .insert()
        .await?;
    }

    Ok(())
}

fn queries() -> Vec<Value> {
    let visits = json!([
        "visitors",
        "visits",
        "pageviews",
        "bounce_rate",
        "visit_duration",
        "views_per_visit"
    ]);
    let ranges = [
        json!("all"),
        json!("year"),
        json!("12mo"),
        json!("28d"),
        json!(["2025-11-15", "2026-02-14"]),
        json!(["2026-01-17", "2026-04-09"]),
        json!(["2026-02-03", "2026-02-03"]),
    ];
    let shapes = [
        json!({ "metrics": visits }),
        json!({ "metrics": ["visitors", "events", "scroll_depth", "time_on_page"] }),
        json!({ "metrics": visits, "dimensions": ["time:day"] }),
        json!({ "metrics": visits, "dimensions": ["time:week"] }),
        json!({ "metrics": visits, "dimensions": ["time:month"] }),
        json!({ "metrics": ["visitors", "percentage", "bounce_rate"], "dimensions": ["visit:source"] }),
        json!({ "metrics": ["visitors"], "dimensions": ["visit:source"], "pagination": { "limit": 2, "offset": 1 },
            "include": { "total_rows": true } }),
        json!({ "metrics": ["visitors", "visits"], "dimensions": ["visit:country", "time:month"] }),
        json!({ "metrics": visits, "dimensions": ["time:month"], "filters": [["is", "visit:source", ["source 1"]]] }),
        json!({ "metrics": ["visitors"], "filters": [["is", "visit:source", ["source 1", "source 2"]]] }),
        json!({ "metrics": ["visitors", "visits", "pageviews", "bounce_rate", "scroll_depth", "time_on_page"],
            "dimensions": ["event:page"] }),
        json!({ "metrics": ["visitors", "events"], "dimensions": ["event:page"] }),
        json!({ "metrics": ["visitors"], "dimensions": ["event:page"],
            "filters": [["contains", "event:page", ["1", "3"]]] }),
        json!({ "metrics": ["visitors", "events", "conversion_rate"], "dimensions": ["event:goal"] }),
        json!({ "metrics": ["visitors", "events"], "dimensions": ["event:name"] }),
        json!({ "metrics": ["visitors"], "dimensions": ["time:month", "event:goal"] }),
    ];

    ranges
        .iter()
        .flat_map(|range| {
            shapes.iter().map(move |shape| {
                let mut query = shape.clone();
                query["date_range"] = range.clone();
                query
            })
        })
        .collect()
}

#[laravel::test]
async fn the_sums_give_the_same_reports_as_the_visits(app: Application) -> laravel::Result<()> {
    for timezone in ["America/Mexico_City", "UTC", "Asia/Tokyo", "Europe/Madrid"] {
        app.travel_to("2026-04-11T09:00:00Z".parse::<Timestamp>()?);
        let mut site = Site::factory().create().await?;
        update!(site { timezone: timezone }).await?;
        fill(&site).await?;
        for path in ["/blog/*", "/blog/2"] {
            create!(Goal {
                site_id: site.id,
                path: path
            })
            .await?;
        }

        let mut expected = Vec::new();
        for query in queries() {
            expected.push(report(&app, &site, query).await?);
        }
        assert!(rollup::run(&site, None).await?);
        for (query, expected) in queries().into_iter().zip(expected) {
            let found = report(&app, &site, query.clone()).await?;
            assert_eq!(found["results"], expected["results"], "{timezone} {query}");
            assert_eq!(found["meta"], expected["meta"], "{timezone} {query}");
        }
    }

    Ok(())
}

/// A site with three old months, and the sums of its imported visitors.
async fn imported_site(app: &Application) -> laravel::Result<Site> {
    app.travel_to("2026-04-11T09:00:00Z".parse::<Timestamp>()?);
    let site = Site::factory().create().await?;
    import_day(&site, "2026-01-10").await?;

    Ok(site)
}

async fn import_day(site: &Site, day: &str) -> laravel::Result<()> {
    let id = site.id;
    db::query!(
        "INSERT INTO imported (site_id, kind, day, value, visitors, visits) VALUES ({id}, 'total', {day}, '', 5, 6)"
    )
    .insert()
    .await?;

    Ok(())
}

async fn visitors(app: &Application, site: &Site) -> laravel::Result<Value> {
    let body = json!({ "metrics": ["visitors"], "date_range": "12mo" });
    Ok(report(app, site, body).await?["results"][0]["metrics"][0].clone())
}

#[laravel::test]
async fn an_import_during_the_calculation_keeps_its_months(app: Application) -> laravel::Result<()> {
    let site = imported_site(&app).await?;
    let id = site.id;
    let import = async {
        // Wait until the calculation is after the month of the new day.
        while db::query!("SELECT 1 FROM rollups WHERE site_id = {id} AND report = 'total' AND month >= 202601")
            .scalar::<i64>()
            .await?
            .is_none()
        {
            task::sleep(Duration::from_micros(50)).await;
        }
        import_day(&site, "2025-11-20").await?;
        rollup::forget_months(&site).await
    };
    let (calculated, imported) = task::join!(
        rollup::run(&site, Some(Instant::now() + Duration::from_secs(60))),
        import
    );
    assert!(calculated?);
    imported?;
    rollup::run(&site, None).await?;

    assert_eq!(visitors(&app, &site).await?, 10);

    Ok(())
}

#[laravel::test]
async fn a_new_import_replaces_the_old_months(app: Application) -> laravel::Result<()> {
    let site = imported_site(&app).await?;
    let id = site.id;
    db::query!("UPDATE imported SET kind = 'source', value = 'old' WHERE site_id = {id}")
        .update()
        .await?;
    import_day(&site, "2026-01-10").await?;
    rollup::run(&site, None).await?;

    db::query!("UPDATE imported SET value = 'new' WHERE site_id = {id} AND kind = 'source'")
        .update()
        .await?;
    rollup::forget_months(&site).await?;
    rollup::run(&site, None).await?;

    let body = json!({ "metrics": ["visitors"], "dimensions": ["visit:source"], "date_range": "12mo" });
    let results = &report(&app, &site, body).await?["results"];
    assert_eq!(*results, json!([{ "dimensions": ["new"], "metrics": [5] }]));

    Ok(())
}

#[laravel::test]
async fn two_calculations_at_the_same_time_give_the_same_sums(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-02-20T09:00:00Z".parse::<Timestamp>()?);
    let site = Site::factory().create().await?;
    fill(&site).await?;
    let body = json!({ "metrics": ["visitors", "visits", "pageviews"], "date_range": "all" });
    let expected = report(&app, &site, body.clone()).await?;

    let (one, two) = task::join!(rollup::run(&site, None), rollup::run(&site, None));
    assert!(one? && two?);
    assert_eq!(report(&app, &site, body).await?["results"], expected["results"]);

    Ok(())
}

#[laravel::test]
async fn a_tick_with_no_new_day_writes_nothing(app: Application) -> laravel::Result<()> {
    let site = imported_site(&app).await?;
    let changes = async || db::query!("SELECT total_changes()").scalar::<i64>().await;
    rollup::run(&site, None).await?;

    let before = changes().await?;
    rollup::run(&site, None).await?;
    assert_eq!(changes().await?, before);

    Ok(())
}
