use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::json;

use crate::{Visitor, query, report};
use app::models::{Goal, Site, api_key};

async fn shop(app: &Application) -> laravel::Result<Site> {
    let site = Site::factory().create().await?;
    app.travel_to("2026-05-05T10:00:00Z".parse::<Timestamp>()?);
    let ana = Visitor::new(app, &site, 1);
    ana.view_from("/", "https://www.google.com/").await;
    ana.view("/pricing").await;
    ana.event("Signup", "/pricing", json!({ "plan": "pro" })).await;
    ana.event("Signup", "/pricing", json!({ "plan": "pro" })).await;
    let ben = Visitor::new(app, &site, 2);
    ben.view_from("/pricing", "https://t.co/x").await;
    ben.event("Signup", "/pricing", json!({ "plan": "free" })).await;
    Visitor::new(app, &site, 3).view("/").await;
    Visitor::new(app, &site, 4).view("/blog/a").await;

    Ok(site)
}

#[laravel::test]
async fn it_reports_pages(app: Application) -> laravel::Result<()> {
    let site = shop(&app).await?;
    let body = json!({
        "metrics": ["visitors", "pageviews", "bounce_rate", "percentage"],
        "period": "today",
        "by": ["page"],
    });
    assert_eq!(
        query(&app, &site, body).await?,
        json!([
            ["/", 2, 2, 50, 50.0],
            ["/pricing", 2, 2, 0, 50.0],
            ["/blog/a", 1, 1, 100, 25.0]
        ])
    );

    Ok(())
}

#[laravel::test]
async fn it_reports_goals_with_conversion_rates(app: Application) -> laravel::Result<()> {
    let site = shop(&app).await?;
    create!(Goal {
        site_id: site.id,
        path: "/blog/*"
    })
    .await?;
    let body = json!({
        "metrics": ["visitors", "events", "conversion_rate"],
        "period": "today",
        "by": ["goal"],
    });
    assert_eq!(
        query(&app, &site, body).await?,
        json!([["Signup", 2, 3, 50.0], ["Visit /blog/*", 1, 1, 25.0]])
    );

    let body = json!({
        "metrics": ["visitors", "conversion_rate", "group_conversion_rate"],
        "period": "today",
        "by": ["source"],
        "filters": [["goal", "is", ["Signup"]]],
    });
    assert_eq!(
        query(&app, &site, body).await?,
        json!([["Google", 1, 25.0, 100.0], ["X (Twitter)", 1, 25.0, 100.0]])
    );

    Ok(())
}

#[laravel::test]
async fn it_reports_custom_properties(app: Application) -> laravel::Result<()> {
    let site = shop(&app).await?;
    let body = json!({
        "metrics": ["visitors", "events"],
        "period": "today",
        "by": ["prop:plan"],
        "filters": [["goal", "is", ["Signup"]]],
    });
    assert_eq!(query(&app, &site, body).await?, json!([["free", 1, 1], ["pro", 1, 2]]));

    let body = json!({ "metrics": ["visitors"], "period": "today", "filters": [["prop:plan", "is", ["pro"]]] });
    assert_eq!(query(&app, &site, body).await?, json!([[1]]));

    Ok(())
}

#[laravel::test]
async fn filters_combine(app: Application) -> laravel::Result<()> {
    let site = shop(&app).await?;
    let cases = [
        (json!([["page", "is", ["/pricing"]]]), 2),
        (json!([["source", "is_not", ["Google", "Direct / None"]]]), 1),
        (json!([["page", "contains", ["BLOG"]]]), 1),
        (json!([["page", "contains_not", ["blog", "pricing"]]]), 2),
        (
            json!([{ "any": [["source", "is", ["Google"]], ["page", "is", ["/blog/a"]]] }]),
            2,
        ),
        (json!([{ "not": ["source", "is", "Google"] }]), 3),
        (json!([["page", "is", ["' OR 1=1 --"]]]), 0),
    ];
    for (filters, visitors) in cases {
        let body = json!({ "metrics": ["visitors"], "period": "today", "filters": filters });
        assert_eq!(query(&app, &site, body).await?, json!([[visitors]]), "{filters}");
    }

    Ok(())
}

#[laravel::test]
async fn days_use_the_time_zone_of_the_site(app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    laravel::model::update!(site {
        timezone: "America/Mexico_City"
    })
    .await?;
    // 23:30 on May 4 and 00:30 on May 5 in Mexico City.
    for (at, last) in [("2026-05-05T05:30:00Z", 1), ("2026-05-05T06:30:00Z", 2)] {
        app.travel_to(at.parse::<Timestamp>()?);
        Visitor::new(&app, &site, last).view("/").await;
    }

    let body = json!({
        "metrics": ["visitors"],
        "period": ["2026-05-03", "2026-05-05"],
        "by": ["day"],
        "labels": true,
    });
    let report = report(&app, &site, body).await?;
    assert_eq!(report["labels"], json!(["2026-05-03", "2026-05-04", "2026-05-05"]));
    assert_eq!(
        report["rows"],
        json!([
            { "day": "2026-05-04", "visitors": 1 },
            { "day": "2026-05-05", "visitors": 1 },
        ])
    );

    let body = json!({ "metrics": ["visitors"], "period": "today", "by": ["hour"] });
    assert_eq!(query(&app, &site, body).await?, json!([["2026-05-05 00:00:00", 1]]));

    Ok(())
}

#[laravel::test]
async fn it_compares_with_the_previous_period(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    app.travel_to("2026-05-05T10:00:00Z".parse::<Timestamp>()?);
    Visitor::new(&app, &site, 1).view("/").await;
    app.travel(1.day());
    Visitor::new(&app, &site, 1).view("/").await;
    Visitor::new(&app, &site, 2).view("/").await;

    let body = json!({ "metrics": ["visitors"], "period": "today", "compare": "previous_period" });
    let report = report(&app, &site, body).await?;
    assert_eq!(report["rows"], json!([{ "visitors": 2 }]));
    assert_eq!(report["comparison"]["rows"], json!([{ "visitors": 1 }]));

    Ok(())
}

#[laravel::test]
async fn it_reads_a_period_with_times(app: Application) -> laravel::Result<()> {
    let site = shop(&app).await?;
    let range = json!(["2026-05-05T09:55:00+00:00", "2026-05-05T10:00:00+00:00"]);
    let body = json!({ "metrics": ["visitors"], "period": range });
    assert_eq!(query(&app, &site, body).await?, json!([[4]]));

    let body = json!({
        "metrics": ["events"],
        "period": range,
        "filters": [["goal", "is", ["Signup", "missing"]]],
        "by": ["goal"],
    });
    assert_eq!(query(&app, &site, body).await?, json!([["Signup", 3]]));

    Ok(())
}

#[laravel::test]
async fn the_api_needs_a_key_and_a_valid_query(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let body = json!({ "site": site.domain, "metrics": ["visitors"], "period": "today" });
    app.post("/api/v1/query").json(&body).await.assert_unauthorized();
    app.post("/api/v1/query")
        .token("plume_wrong")
        .json(&body)
        .await
        .assert_unauthorized();

    let token = api_key::create("test", api_key::Scope::AllSites).await?;
    app.post("/api/v1/query").token(&token).json(&body).await.assert_ok();
    for bad in [
        json!({ "site": site.domain, "metrics": ["nope"], "period": "today" }),
        json!({ "site": site.domain, "metrics": [], "period": "today" }),
        json!({ "site": site.domain, "metrics": ["visitors"], "period": "soon" }),
        json!({ "site": site.domain, "metrics": ["visitors"], "period": "today", "filters": [["page", "matches", ["a"]]] }),
        json!({ "site": site.domain, "metrics": ["visitors"], "period": "today", "by": ["prop:a\"b"] }),
        json!({ "site": site.domain, "metrics": ["bounce_rate"], "period": "today", "by": ["goal"] }),
        json!({ "site": site.domain, "period": "today" }),
        json!({ "site": site.domain, "metrics": ["visitors"], "period": "today", "limt": 5 }),
        json!({ "site": site.domain, "metrics": ["visitors"], "period": "today", "limit": 10_001 }),
        json!({ "site": site.domain, "metrics": ["visitors"], "period": "today", "sort": ["-pageviews"] }),
    ] {
        app.post("/api/v1/query")
            .token(&token)
            .json(&bad)
            .await
            .assert_bad_request();
    }
    let other = json!({ "site": "other.test", "metrics": ["visitors"], "period": "today" });
    app.post("/api/v1/query")
        .token(&token)
        .json(&other)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn it_counts_the_current_visitors(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let token = api_key::create("test", api_key::Scope::AllSites).await?;
    Visitor::new(&app, &site, 1).view("/").await;
    app.travel(6.minutes());
    Visitor::new(&app, &site, 2).view("/").await;

    let url = format!("/api/v1/sites/{}/current", site.domain);
    let response = app.get(&url).token(&token).await;
    response.assert_ok();
    assert_eq!(response.json(), json!({ "visitors": 1 }));
    let sites = app.get("/api/v1/sites").token(&token).await.json();
    assert_eq!(
        sites["sites"],
        json!([{ "domain": site.domain, "timezone": "UTC", "currency": "USD" }])
    );
    app.get("/api/v1/sites").await.assert_unauthorized();
    app.post("/api/v1/query")
        .header("content-type", "application/json")
        .body("not json")
        .await
        .assert_bad_request()
        .assert_header_contains("content-type", "json");

    Ok(())
}
