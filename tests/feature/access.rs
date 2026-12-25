use laravel::testing::prelude::*;
use serde_json::json;

use app::models::{Site, User};

#[laravel::test]
async fn a_guest_sees_only_public_sites(app: Application) -> laravel::Result<()> {
    let private = Site::factory().create().await?;
    let public = Site::factory().public().create().await?;
    let body = json!({ "metrics": ["visitors"], "period": "today" });

    app.get("/").await.assert_redirect();
    app.get(format!("/sites/{}", private.domain)).await.assert_redirect();
    app.get(format!("/sites/{}", public.domain)).await.assert_ok();
    for path in ["query", "properties", "funnels/1"] {
        app.post(format!("/sites/{}/{path}", private.domain))
            .json(&body)
            .await
            .assert_not_found();
    }
    app.get(format!("/sites/{}/current", private.domain))
        .await
        .assert_not_found();
    app.post(format!("/sites/{}/query", public.domain))
        .json(&body)
        .await
        .assert_ok();
    app.get(format!("/sites/{}/settings", public.domain))
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_user_can_log_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let login = |password: &str| json!({ "email": user.email, "password": password });

    app.post("/login").form(login("wrong")).await.assert_invalid(&["email"]);
    app.post("/login").form(login("password")).await.assert_redirect();
    app.get("/").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_dashboard_session_stores_no_ip_address(_app: Application) -> laravel::Result<()> {
    for payload in ["first", "second"] {
        laravel::db::query!(
            "INSERT INTO sessions (id, ip_address, user_agent, payload, last_activity)
             VALUES ('one', '203.0.113.7', 'Firefox', {payload}, '2026-01-01 00:00:00')
             ON CONFLICT (id) DO UPDATE SET
                ip_address = excluded.ip_address, user_agent = excluded.user_agent, payload = excluded.payload"
        )
        .insert()
        .await?;
        let stored = laravel::db::query!(
            "SELECT payload || ifnull(ip_address, '') || ifnull(user_agent, '') FROM sessions WHERE id = 'one'"
        )
        .scalar::<String>()
        .await?;
        assert_eq!(stored.as_deref(), Some(payload));
    }

    Ok(())
}

#[laravel::test]
async fn the_browser_encrypts_the_history_of_a_private_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.get("/")
        .acting_as(&user)
        .await
        .assert_header("cache-control", "no-store, private")
        .assert_see_html(r#""encryptHistory":true"#);

    Ok(())
}
