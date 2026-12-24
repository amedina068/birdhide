use std::path::Path;

use laravel::db;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::Visitor;
use app::import::queue;
use app::models::{Funnel, Goal, Site, User, api_key};

#[laravel::test]
async fn a_user_adds_and_changes_a_site(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let add = async |domain: &str, timezone: &str| {
        app.post("/sites")
            .acting_as(&user)
            .form(json!({ "domain": domain, "timezone": timezone }))
            .await
    };
    add("https://www.Example.com/path", "America/Mexico_City")
        .await
        .assert_redirect();
    add("example.com", "UTC").await.assert_invalid(&["domain"]);
    add("nodots", "UTC").await.assert_invalid(&["domain"]);
    add("other.com", "Mars/Olympus").await.assert_invalid(&["timezone"]);

    let settings = json!({ "timezone": "UTC", "script_id": "oPtzKGtWppINubPQ_HkqJ", "public": true });
    app.put("/sites/example.com/settings")
        .acting_as(&user)
        .json(&settings)
        .await
        .assert_redirect();
    let site = Site::by_domain("example.com").await?.expect("the site exists");
    assert_eq!((site.timezone.as_str(), site.public), ("UTC", true));
    // The browser sends an empty text for each address that is off.
    let mut from_browser = settings.clone();
    for key in ["weekly_to", "monthly_to", "alert_to"] {
        from_browser[key] = json!("");
    }
    app.put("/sites/example.com/settings")
        .acting_as(&user)
        .json(&from_browser)
        .await
        .assert_session_missing("errors");
    app.get("/js/pa-oPtzKGtWppINubPQ_HkqJ.js")
        .await
        .assert_ok()
        .assert_see("example.com");

    Ok(())
}

#[laravel::test]
async fn deleting_a_site_deletes_its_data(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    Visitor::new(&app, &site, 1).view("/").await;
    let id = queue::create_upload(&site, "export.zip", 10).await?;
    let import = queue::find(&site, id).await?.expect("the import exists");
    import.add_part(0, b"half".to_vec()).await?;
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/test-imports/{}.upload", import.file));
    assert!(file.exists());

    app.delete(format!("/sites/{}", site.domain))
        .acting_as(&user)
        .await
        .assert_redirect();
    assert!(!file.exists());
    for table in ["sites", "visits", "events", "imports"] {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        let rows = db::default_connection()?
            .query(db::AssertSqlSafe(sql))
            .scalar::<i64>()
            .await?;
        assert_eq!(rows, Some(0), "{table}");
    }

    Ok(())
}

#[laravel::test]
async fn a_funnel_counts_the_steps_in_order(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let url = format!("/sites/{}/funnels", site.domain);
    let steps = json!({ "name": "Checkout", "steps": ["Visit /shop/*", "Visit /cart", "Purchase"] });
    app.post(&url).acting_as(&user).json(&steps).await.assert_redirect();
    app.post(&url)
        .acting_as(&user)
        .json(json!({ "name": "Short", "steps": ["Purchase"] }))
        .await
        .assert_invalid(&["steps"]);

    let ana = Visitor::new(&app, &site, 1);
    ana.view("/shop/a").await;
    ana.view("/cart").await;
    ana.event("Purchase", "/cart", json!({})).await;
    let ben = Visitor::new(&app, &site, 2);
    ben.view("/cart").await;
    ben.view("/shop/b").await;

    let funnel = Funnel::query().first().await?.expect("the funnel exists");
    let body = json!({ "metrics": ["visitors"], "date_range": "day" });
    let response = app
        .post(format!("{url}/{}", funnel.id))
        .acting_as(&user)
        .json(&body)
        .await;
    response.assert_ok();
    assert_eq!(
        response.json(),
        json!([
            { "goal": "Visit /shop/*", "visitors": 2 },
            { "goal": "Visit /cart", "visitors": 1 },
            { "goal": "Purchase", "visitors": 1 },
        ])
    );

    Ok(())
}

#[laravel::test]
async fn a_goal_belongs_to_its_site(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (one, two) = (Site::factory().create().await?, Site::factory().create().await?);
    let url = format!("/sites/{}/goals", one.domain);
    app.post(&url)
        .acting_as(&user)
        .form(json!({ "path": "/thanks" }))
        .await
        .assert_redirect();
    app.post(&url)
        .acting_as(&user)
        .form(json!({ "path": "thanks" }))
        .await
        .assert_invalid(&["path"]);
    let goal = Goal::query().first().await?.expect("the goal exists");

    app.delete(format!("/sites/{}/goals/{}", two.domain, goal.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    assert!(Goal::query().exists().await?);
    app.delete(format!("{url}/{}", goal.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    assert!(!Goal::query().exists().await?);

    Ok(())
}

#[laravel::test]
async fn the_dashboard_lists_property_names(app: Application) -> laravel::Result<()> {
    let site = Site::factory().public().create().await?;
    Visitor::new(&app, &site, 1)
        .event("Buy", "/", json!({ "plan": "pro", "seats": 2 }))
        .await;

    let body = json!({ "metrics": ["visitors"], "date_range": "day", "filters": [["is", "event:goal", ["Buy"]]] });
    let response = app.post(format!("/sites/{}/properties", site.domain)).json(&body).await;
    response.assert_ok();
    assert_eq!(response.json(), json!(["plan", "seats"]));

    Ok(())
}

#[laravel::test]
async fn a_deleted_key_stops_working(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.post("/account/keys")
        .acting_as(&user)
        .form(json!({ "name": "ci" }))
        .await
        .assert_redirect();
    let token = api_key::create("other").await?;
    assert!(api_key::exists(&token).await?);

    app.delete("/account/keys")
        .acting_as(&user)
        .json(json!({ "name": "other" }))
        .await
        .assert_redirect();
    assert!(!api_key::exists(&token).await?);

    Ok(())
}

#[laravel::test]
async fn the_server_compresses_its_answers(app: Application) -> laravel::Result<()> {
    app.get("/js/plume.js")
        .header("accept-encoding", "gzip")
        .await
        .assert_ok()
        .assert_header("content-encoding", "gzip");

    Ok(())
}

#[laravel::test]
async fn the_script_name_of_the_first_version_continues_to_work(app: Application) -> laravel::Result<()> {
    let old = app.get("/js/birdhide.js").await.assert_ok().text();
    let new = app.get("/js/plume.js").await.assert_ok().text();
    assert_eq!(old, new);

    Ok(())
}
