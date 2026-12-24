use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::{CHROME, IPHONE, Visitor, query};
use app::models::Site;

#[laravel::test]
async fn a_visit_ends_after_30_minutes(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    app.travel_to("2026-05-05T10:00:00Z".parse::<laravel::time::Timestamp>()?);
    let ana = Visitor::new(&app, &site, 1);

    ana.view("/").await;
    app.travel(10.minutes());
    ana.view("/pricing").await;
    app.travel(31.minutes());
    ana.view("/").await;
    Visitor::new(&app, &site, 2).view("/").await;

    let metrics = json!([
        "visitors",
        "visits",
        "pageviews",
        "bounce_rate",
        "visit_duration",
        "views_per_visit"
    ]);
    let rows = query(&app, &site, json!({ "metrics": metrics, "date_range": "day" })).await?;
    assert_eq!(rows, json!([[2, 3, 4, 67, 200, 1.33]]));

    Ok(())
}

#[laravel::test]
async fn a_visit_continues_after_midnight(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    app.travel_to("2026-05-05T23:55:00Z".parse::<laravel::time::Timestamp>()?);
    let ana = Visitor::new(&app, &site, 1);
    ana.view("/").await;
    app.travel(10.minutes());
    ana.view("/next").await;

    let body = json!({ "metrics": ["visitors", "visits", "pageviews"], "date_range": ["2026-05-05", "2026-05-06"] });
    assert_eq!(query(&app, &site, body).await?, json!([[1, 1, 2]]));

    Ok(())
}

#[laravel::test]
async fn an_interactive_event_ends_the_bounce(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let ana = Visitor::new(&app, &site, 1);
    ana.view("/").await;
    ana.send(json!({ "n": "Seen", "u": format!("https://{}/", site.domain), "i": false }))
        .await;
    let bounce = json!({ "metrics": ["bounce_rate"], "date_range": "day" });
    assert_eq!(query(&app, &site, bounce.clone()).await?, json!([[100]]));

    ana.event("Signup", "/", json!({})).await;
    assert_eq!(query(&app, &site, bounce).await?, json!([[0]]));

    Ok(())
}

#[laravel::test]
async fn engagement_adds_to_the_page_view(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let url = format!("https://{}/post", site.domain);
    let ana = Visitor::new(&app, &site, 1);
    ana.view("/post").await;
    ana.send(json!({ "n": "engagement", "u": url, "sd": 40, "e": 4000 }))
        .await;
    ana.send(json!({ "n": "engagement", "u": url, "sd": 80, "e": 6000 }))
        .await;

    let body = json!({
        "metrics": ["visitors", "pageviews", "scroll_depth", "time_on_page", "events"],
        "date_range": "day",
        "dimensions": ["event:page"],
    });
    assert_eq!(query(&app, &site, body).await?, json!([["/post", 1, 1, 80, 10, 1]]));

    Ok(())
}

#[laravel::test]
async fn it_stores_the_source_the_device_and_the_channel(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    Visitor::new(&app, &site, 1)
        .view_from("/", "https://www.google.com/")
        .await;
    Visitor {
        agent: IPHONE,
        ..Visitor::new(&app, &site, 2)
    }
    .view("/?utm_source=ig&utm_medium=paid_social")
    .await;
    Visitor::new(&app, &site, 3).view("/").await;

    let body = json!({
        "metrics": ["visitors"],
        "date_range": "day",
        "dimensions": ["visit:channel", "visit:source", "visit:device", "visit:os"],
        "order_by": [["visit:channel", "asc"]],
    });
    assert_eq!(
        query(&app, &site, body).await?,
        json!([
            ["Direct", "Direct / None", "Desktop", "Windows", 1],
            ["Organic Search", "Google", "Desktop", "Windows", 1],
            ["Paid Social", "Instagram", "Mobile", "iOS", 1],
        ])
    );

    Ok(())
}

#[laravel::test]
async fn one_event_can_go_to_many_sites(app: Application) -> laravel::Result<()> {
    let (one, two) = (Site::factory().create().await?, Site::factory().create().await?);
    let body =
        json!({ "n": "pageview", "u": "https://a.test/", "d": format!("{},{},unknown.test", one.domain, two.domain) });
    app.post("/api/event")
        .header("user-agent", CHROME)
        .body(body.to_string())
        .await
        .assert_accepted();

    for site in [&one, &two] {
        let body = json!({ "metrics": ["visitors"], "date_range": "day" });
        assert_eq!(query(&app, site, body).await?, json!([[1]]));
    }

    Ok(())
}

#[laravel::test]
async fn it_drops_bots_and_unknown_sites(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let body = |domain: &str| json!({ "n": "pageview", "u": "https://a.test/", "d": domain }).to_string();

    for (agent, domain, reason) in [
        ("curl/8.0", site.domain.as_str(), "bot"),
        (CHROME, "unknown.test", "unknown-site"),
    ] {
        app.post("/api/event")
            .header("user-agent", agent)
            .body(body(domain))
            .await
            .assert_accepted()
            .assert_header("x-plausible-dropped", "1")
            .assert_header("x-birdhide-drop-reason", reason);
    }
    app.post("/api/event")
        .header("user-agent", CHROME)
        .body("nope")
        .await
        .assert_bad_request();

    Ok(())
}

#[laravel::test]
async fn the_forwarded_address_identifies_the_visitor(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let send = async |peer: [u8; 4], forwarded: &str, country: &str| {
        let body = json!({ "n": "pageview", "u": "https://a.test/", "d": site.domain });
        app.post("/api/event")
            .with_ip(peer)
            .header("user-agent", CHROME)
            .header("x-forwarded-for", forwarded)
            .header("cf-connecting-ip", "198.51.100.1")
            .header("cf-ipcountry", country)
            .body(body.to_string())
            .await
            .assert_accepted();
    };
    // Trusted proxy: two visitors. The second address is the one that Cloudflare saw, so its country is known.
    send([127, 0, 0, 1], "203.0.113.5", "US").await;
    send([127, 0, 0, 1], "198.51.100.1", "MX").await;

    let body = json!({ "metrics": ["visitors"], "date_range": "day", "dimensions": ["visit:country"] });
    assert_eq!(query(&app, &site, body).await?, json!([["(not set)", 1], ["MX", 1]]));

    Ok(())
}

#[laravel::test]
async fn it_serves_each_script_name(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;

    app.get("/js/plausible.js")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "javascript");
    app.get("/js/script.outbound-links.hash.js")
        .await
        .assert_ok()
        .assert_see(r#""hashBasedRouting":true"#)
        .assert_see(r#""outboundLinks":true"#);
    app.get(format!("/js/pa-{}.js", site.script_id))
        .await
        .assert_ok()
        .assert_see(&site.domain);
    app.get("/js/pa-unknown.js").await.assert_not_found();
    app.get("/js/other.js").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_browser_on_another_site_can_send_events(app: Application) {
    app.post("/api/event")
        .header("origin", "https://a.test")
        .header("user-agent", CHROME)
        .body(r#"{"n":"pageview","u":"https://a.test/"}"#)
        .await
        .assert_header("access-control-allow-origin", "*");
}

#[laravel::test]
async fn the_api_answers_errors_in_plain_words(app: Application) -> laravel::Result<()> {
    let key = app::models::api_key::create("test").await?;
    let post = async |url: &str, body: &str| {
        app.post(url)
            .header("authorization", format!("Bearer {key}"))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body.to_owned())
            .await
    };
    for (body, text) in [
        ("garbage", "The body is not valid JSON: expected value."),
        (
            r#"{"metrics":["visitors"]}"#,
            "The query is not valid: missing field `date_range`.",
        ),
        (
            r#"{"metrics":["visitors"],"date_range":"7d"}"#,
            "The site_id is required.",
        ),
    ] {
        post("/api/v2/query", body)
            .await
            .assert_bad_request()
            .assert_json(json!({ "error": text }));
    }
    post("/api/v1/stats/aggregate", "{}")
        .await
        .assert_not_found()
        .assert_header("content-type", "application/json");
    post("/mcp", "garbage").await.assert_ok().assert_see("-32700");
    post("/api/event", "garbage").await.assert_bad_request();

    Ok(())
}
