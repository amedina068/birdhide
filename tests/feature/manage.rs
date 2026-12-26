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
    for domain in ["nodots", "-.-", "1.2", "-a.com", "a..com"] {
        add(domain, "UTC").await.assert_invalid(&["domain"]);
    }
    add("other.com", "Mars/Olympus").await.assert_invalid(&["timezone"]);

    let settings = json!({ "timezone": "UTC", "public": true });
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
    let body = json!({ "metrics": ["visitors"], "period": "today" });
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

    // Ben starts at the cart. Only the flexible rule counts this cart and this purchase.
    ben.event("Purchase", "/cart", json!({})).await;
    for (kind, visitors) in [("strict", [2, 1, 1]), ("flexible", [1, 2, 2])] {
        let steps = json!({ "name": kind, "steps": ["Visit /shop/*", "Visit /cart", "Purchase"], "kind": kind });
        app.post(&url).acting_as(&user).json(&steps).await.assert_redirect();
        let funnel = Funnel::query()
            .filter(Funnel::name.eq(kind))
            .first()
            .await?
            .expect("the funnel exists");
        let response = app
            .post(format!("{url}/{}", funnel.id))
            .acting_as(&user)
            .json(&body)
            .await
            .json();
        let counts: Vec<_> = (0..3).map(|step| response[step]["visitors"].clone()).collect();
        assert_eq!(json!(counts), json!(visitors), "{kind}");
    }

    Ok(())
}

#[laravel::test]
async fn a_journey_shows_the_next_action_of_each_visit(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let ana = Visitor::new(&app, &site, 1);
    for path in ["/", "/pricing", "/pricing"] {
        ana.view(path).await;
    }
    ana.event("Signup", "/pricing", json!({})).await;
    let ben = Visitor::new(&app, &site, 2);
    ben.view("/").await;
    ben.view("/pricing").await;
    Visitor::new(&app, &site, 3).view("/").await;
    Visitor::new(&app, &site, 4).view("/about").await;
    let url = format!("/sites/{}/journeys", site.domain);
    let ask = async |steps: serde_json::Value, back: bool| {
        let query = json!({ "metrics": ["visits"], "period": "today" });
        app.post(&url)
            .acting_as(&user)
            .json(json!({ "query": query, "steps": steps, "back": back }))
            .await
    };

    let answers = [
        (
            json!(["Visit /"]),
            false,
            json!({ "visits": 3, "ends": 1, "next": [{ "step": "Visit /pricing", "visits": 2 }] }),
        ),
        // The second load of the same page is not an action.
        (
            json!(["Visit /", "Visit /pricing"]),
            false,
            json!({ "visits": 2, "ends": 1, "next": [{ "step": "Signup", "visits": 1 }] }),
        ),
        (
            json!(["Signup"]),
            true,
            json!({ "visits": 1, "ends": 0, "next": [{ "step": "Visit /pricing", "visits": 1 }] }),
        ),
    ];
    for (steps, back, answer) in answers {
        let response = ask(steps, back).await;
        response.assert_ok();
        assert_eq!(response.json(), answer);
    }
    ask(json!([]), false).await.assert_bad_request();
    for step in ["*".repeat(11), "a".repeat(2_101)] {
        ask(json!(["Visit /", step]), false).await.assert_bad_request();
    }
    app.post(&url).json(json!({})).await.assert_not_found();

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

    let body = json!({ "metrics": ["visitors"], "period": "today", "filters": [["goal", "is", ["Buy"]]] });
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
    let token = api_key::create("other", api_key::Scope::AllSites).await?;
    assert!(api_key::scope(&token).await?.is_some());

    app.delete("/account/keys")
        .acting_as(&user)
        .json(json!({ "name": "other" }))
        .await
        .assert_redirect();
    assert!(api_key::scope(&token).await?.is_none());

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
async fn a_key_of_one_site_does_not_read_the_other_sites(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let other = Site::factory().create().await?;
    app.post("/account/keys")
        .acting_as(&user)
        .form(json!({ "name": "wrong", "site": "missing.test" }))
        .await
        .assert_invalid(&["site"]);
    let token = api_key::create("one", api_key::Scope::Site(site.id)).await?;

    app.get("/api/v1/sites")
        .token(&token)
        .await
        .assert_json(json!({ "sites": [{ "domain": site.domain, "timezone": site.timezone, "currency": "USD" }] }));
    let current = async |domain: &str| app.get(format!("/api/v1/sites/{domain}/current")).token(&token).await;
    current(&site.domain).await.assert_ok();
    current(&other.domain).await.assert_not_found();
    app.post("/api/v1/query")
        .token(&token)
        .json(json!({ "site": other.domain, "metrics": ["visitors"], "period": "today" }))
        .await
        .assert_not_found();
    let call = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "current-visitors", "arguments": { "site": other.domain } },
    });
    app.post("/mcp")
        .token(&token)
        .json(call)
        .await
        .assert_see("The site does not exist.");

    // The key must not become a key for all sites.
    site.erase().await?;
    assert_eq!(api_key::scope(&token).await?, None);

    Ok(())
}

#[laravel::test]
async fn only_a_person_with_access_sees_the_notes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().public().create().await?;
    let page = format!("/sites/{}", site.domain);
    let note = |day: &str| json!({ "day": day, "text": "Secret launch" });
    app.post(format!("{page}/notes"))
        .json(note("2026-05-31"))
        .await
        .assert_unauthorized();
    app.post(format!("{page}/notes"))
        .acting_as(&user)
        .form(note("yesterday"))
        .await
        .assert_invalid(&["day"]);
    app.post(format!("{page}/notes"))
        .acting_as(&user)
        .form(note("2026-05-31"))
        .await
        .assert_redirect();

    app.get(&page).acting_as(&user).await.assert_see("Secret launch");
    app.get(&page).await.assert_ok().assert_dont_see("Secret launch");
    app.delete(format!("{page}/notes/1"))
        .acting_as(&user)
        .await
        .assert_redirect();
    app.get(&page).acting_as(&user).await.assert_dont_see("Secret launch");

    Ok(())
}
