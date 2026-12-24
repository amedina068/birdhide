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
        "date_range": "day",
        "dimensions": ["event:page"],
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
        "date_range": "day",
        "dimensions": ["event:goal"],
    });
    assert_eq!(
        query(&app, &site, body).await?,
        json!([["Signup", 2, 3, 50.0], ["Visit /blog/*", 1, 1, 25.0]])
    );

    let body = json!({
        "metrics": ["visitors", "conversion_rate", "group_conversion_rate"],
        "date_range": "day",
        "dimensions": ["visit:source"],
        "filters": [["is", "event:goal", ["Signup"]]],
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
        "date_range": "day",
        "dimensions": ["event:props:plan"],
        "filters": [["is", "event:goal", ["Signup"]]],
    });
    assert_eq!(query(&app, &site, body).await?, json!([["free", 1, 1], ["pro", 1, 2]]));

    let body =
        json!({ "metrics": ["visitors"], "date_range": "day", "filters": [["is", "event:props:plan", ["pro"]]] });
    assert_eq!(query(&app, &site, body).await?, json!([[1]]));

    Ok(())
}

#[laravel::test]
async fn filters_combine(app: Application) -> laravel::Result<()> {
    let site = shop(&app).await?;
    let cases = [
        (json!([["is", "event:page", ["/pricing"]]]), 2),
        (json!([["is_not", "visit:source", ["Google", "Direct / None"]]]), 1),
        (json!([["contains", "event:page", ["BLOG"]]]), 1),
        (json!([["contains_not", "event:page", ["blog", "pricing"]]]), 2),
        (
            json!([[
                "or",
                [["is", "visit:source", ["Google"]], ["is", "event:page", ["/blog/a"]]]
            ]]),
            2,
        ),
        (json!([["not", ["is", "visit:source", ["Google"]]]]), 3),
        (json!([["is", "event:page", ["' OR 1=1 --"]]]), 0),
    ];
    for (filters, visitors) in cases {
        let body = json!({ "metrics": ["visitors"], "date_range": "day", "filters": filters });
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
        "date_range": ["2026-05-03", "2026-05-05"],
        "dimensions": ["time:day"],
        "include": { "time_labels": true },
    });
    let report = report(&app, &site, body).await?;
    assert_eq!(
        report["meta"]["time_labels"],
        json!(["2026-05-03", "2026-05-04", "2026-05-05"])
    );
    assert_eq!(
        report["results"],
        json!([
            { "dimensions": ["2026-05-04"], "metrics": [1] },
            { "dimensions": ["2026-05-05"], "metrics": [1] },
        ])
    );

    let body = json!({ "metrics": ["visitors"], "date_range": "day", "dimensions": ["time:hour"] });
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

    let body = json!({ "metrics": ["visitors"], "date_range": "day", "include": { "comparison": "previous_period" } });
    let report = report(&app, &site, body).await?;
    assert_eq!(report["results"][0]["metrics"], json!([2]));
    assert_eq!(report["comparison"]["results"][0]["metrics"], json!([1]));

    Ok(())
}

/// The two requests that the Plausible client of an existing app sends.
#[laravel::test]
async fn it_answers_existing_api_clients(app: Application) -> laravel::Result<()> {
    let site = shop(&app).await?;
    let range = json!(["2026-05-05T09:55:00+00:00", "2026-05-05T10:00:00+00:00"]);
    let body = json!({ "metrics": ["visitors"], "date_range": range });
    assert_eq!(query(&app, &site, body).await?, json!([[4]]));

    let body = json!({
        "metrics": ["events"],
        "date_range": range,
        "filters": [["is", "event:goal", ["Signup", "missing"]]],
        "dimensions": ["event:goal"],
    });
    assert_eq!(query(&app, &site, body).await?, json!([["Signup", 3]]));

    Ok(())
}

#[laravel::test]
async fn the_api_needs_a_key_and_a_valid_query(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let body = json!({ "site_id": site.domain, "metrics": ["visitors"], "date_range": "day" });
    app.post("/api/v2/query").json(&body).await.assert_unauthorized();
    app.post("/api/v2/query")
        .token("plume_wrong")
        .json(&body)
        .await
        .assert_unauthorized();

    let token = api_key::create("test").await?;
    app.post("/api/v2/query").token(&token).json(&body).await.assert_ok();
    for bad in [
        json!({ "site_id": site.domain, "metrics": ["nope"], "date_range": "day" }),
        json!({ "site_id": site.domain, "metrics": [], "date_range": "day" }),
        json!({ "site_id": site.domain, "metrics": ["visitors"], "date_range": "soon" }),
        json!({ "site_id": site.domain, "metrics": ["visitors"], "date_range": "day", "filters": [["matches", "event:page", ["a"]]] }),
        json!({ "site_id": site.domain, "metrics": ["visitors"], "date_range": "day", "dimensions": ["event:props:a\"b"] }),
        json!({ "site_id": site.domain, "metrics": ["bounce_rate"], "date_range": "day", "dimensions": ["event:goal"] }),
        json!({ "site_id": site.domain, "date_range": "day" }),
    ] {
        app.post("/api/v2/query")
            .token(&token)
            .json(&bad)
            .await
            .assert_bad_request();
    }
    let other = json!({ "site_id": "other.test", "metrics": ["visitors"], "date_range": "day" });
    app.post("/api/v2/query")
        .token(&token)
        .json(&other)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn it_counts_the_current_visitors(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let token = api_key::create("test").await?;
    Visitor::new(&app, &site, 1).view("/").await;
    app.travel(6.minutes());
    Visitor::new(&app, &site, 2).view("/").await;

    let url = format!("/api/v1/stats/realtime/visitors?site_id={}", site.domain);
    let response = app.get(&url).token(&token).await;
    response.assert_ok();
    assert_eq!(response.json(), json!(1));

    Ok(())
}
