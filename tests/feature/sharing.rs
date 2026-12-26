use app::models::user::Role;
use app::models::{ShareLink, Site, User};
use app::stats::rollup;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

use crate::Visitor;

#[laravel::test]
async fn a_shared_link_opens_only_the_reports_of_its_site(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    Visitor::new(&app, &site, 1).view("/pricing").await;
    app.post(format!("/sites/{}/links", site.domain))
        .acting_as(&user)
        .form(json!({ "name": "Client" }))
        .await
        .assert_redirect();
    let link = ShareLink::query().first().await?.expect("the link exists");
    let base = format!("/share/{}", link.token);
    let query = async |metric: &str| {
        app.post(format!("{base}/query"))
            .json(json!({ "metrics": [metric], "period": "today" }))
            .await
    };

    let page = app.get(&base).await;
    page.assert_ok().assert_see(&site.domain).assert_dont_see("Client");
    assert!(
        page.header("content-security-policy")
            .is_some_and(|policy| policy.contains("frame-ancestors *"))
    );
    assert_eq!(query("visitors").await.json()["results"][0]["metrics"], json!([1]));
    query("revenue").await.assert_bad_request();
    app.get(format!("{base}/current")).await.assert_ok();
    app.get(format!("/sites/{}", site.domain)).await.assert_redirect();
    app.get("/share/unknown").await.assert_not_found();
    let page = app.get("/").acting_as(&user).await;
    assert!(
        page.header("content-security-policy")
            .is_some_and(|policy| policy.contains("frame-ancestors 'self'"))
    );

    app.delete(format!("/sites/{}/links/{}", site.domain, link.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    app.get(&base).await.assert_not_found();
    query("visitors").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_dashboard_of_all_sites_adds_only_the_sites_of_the_person(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-05-05T10:00:00Z".parse::<Timestamp>()?);
    let mut sites = Vec::new();
    for _ in 0..3 {
        sites.push(Site::factory().create().await?);
    }
    // Ten small sources of the first site must not hide the source that all the sites have.
    for number in 1..=12 {
        let referrer = format!("https://source{number}.example/");
        Visitor::new(&app, &sites[0], number).view_from("/", &referrer).await;
        Visitor::new(&app, &sites[0], number + 20)
            .view_from("/", &referrer)
            .await;
    }
    for site in &sites {
        Visitor::new(&app, site, 50)
            .view_from("/", "https://www.google.com/")
            .await;
        Visitor::new(&app, site, 51).view("/").await;
    }
    let admin = User::factory().create().await?;
    let viewer = User::factory().role(Role::Viewer).create().await?;
    viewer.set_sites(&[sites[1].id, sites[2].id]).await?;
    let query = async |user: &User, body: Value| app.post("/all/query").acting_as(user).json(body).await.json();
    let total = |period: &str| json!({ "metrics": ["visitors"], "period": period });
    let sources = |period: &str| json!({ "metrics": ["visitors", "percentage"], "period": period, "by": ["source"], "limit": 2, "count": true });

    assert_eq!(
        query(&admin, total("today")).await["results"][0]["metrics"],
        json!([30])
    );
    assert_eq!(
        query(&viewer, total("today")).await["results"][0]["metrics"],
        json!([4])
    );
    let before = query(&admin, sources("today")).await;
    assert_eq!(before["results"][0]["metrics"], json!([3, 10.0]));
    assert_eq!(before["meta"]["total_rows"], json!(14));

    // The daily totals give the same answer.
    app.travel(10.days());
    for site in &sites {
        assert!(rollup::run(site, None).await?);
    }
    assert_eq!(query(&admin, sources("28d")).await, before);
    assert_eq!(query(&admin, sources("all")).await, before);

    app.get("/all").await.assert_redirect();
    app.get("/all")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_dont_see(&sites[0].domain);
    app.post("/all/query")
        .acting_as(&admin)
        .json(json!({ "metrics": ["revenue"], "period": "today" }))
        .await
        .assert_bad_request();

    Ok(())
}
