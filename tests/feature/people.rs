use app::http::handlers::invitations;
use app::models::user::Role;
use app::models::{Site, User};
use laravel::db;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn an_invited_person_sees_only_the_selected_sites(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    let (mine, other) = (Site::factory().create().await?, Site::factory().create().await?);

    app.post("/people")
        .acting_as(&admin)
        .json(json!({ "email": "Ben@Example.com", "role": "viewer", "sites": [] }))
        .await
        .assert_invalid(&["sites"]);
    let link = invitations::invite("ben@example.com", Role::Viewer, false, &[mine.id]).await?;
    let path = link
        .strip_prefix("http://localhost")
        .expect("a local address")
        .to_owned();
    app.get("/invitations/wrong").await.assert_see_html(r#""email":null"#);
    app.get(&path).await.assert_ok();
    let form = json!({ "password": "long-password", "password_confirmation": "long-password" });
    app.post(&path).form(&form).await.assert_redirect();
    app.post(&path).form(&form).await.assert_redirect_to(&path);
    app.get(&path).await.assert_see_html(r#""email":null"#);

    let ben = User::query()
        .filter(User::email.eq("ben@example.com"))
        .first()
        .await?
        .expect("a user");
    assert_eq!(ben.role, Role::Viewer);

    // A second link sets a new password, and does not change the access.
    let again = json!({ "email": ben.email, "role": "admin" });
    app.post("/people")
        .acting_as(&admin)
        .json(again)
        .await
        .assert_redirect();
    let role: Option<String> = db::query!("SELECT role FROM invitations").scalar().await?;
    assert_eq!(role.as_deref(), Some("viewer"));

    let body = json!({ "metrics": ["visitors"], "period": "today" });
    app.get(format!("/sites/{}", mine.domain))
        .acting_as(&ben)
        .await
        .assert_ok();
    app.post(format!("/sites/{}/query", mine.domain))
        .acting_as(&ben)
        .json(&body)
        .await
        .assert_ok();
    for path in ["query", "properties", "searches"] {
        app.post(format!("/sites/{}/{path}", other.domain))
            .acting_as(&ben)
            .json(&body)
            .await
            .assert_not_found();
    }
    for path in ["", "/current", "/settings", "/export"] {
        app.get(format!("/sites/{}{path}", other.domain))
            .acting_as(&ben)
            .await
            .assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn each_role_has_its_limits(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    let viewer = User::factory().role(Role::Viewer).create().await?;
    let editor = User::factory().role(Role::Editor).create().await?;
    let (site, other) = (Site::factory().create().await?, Site::factory().create().await?);
    viewer.set_sites(&[site.id]).await?;
    editor.set_sites(&[site.id]).await?;
    let names = app.get("/sites").acting_as(&viewer).await;
    names.assert_ok().assert_json(json!([site.domain]));
    let goals = |site: &Site| format!("/sites/{}/goals", site.domain);
    let goal = json!({ "path": "/thanks" });

    app.post(goals(&site))
        .acting_as(&viewer)
        .form(&goal)
        .await
        .assert_not_found();
    app.post(goals(&other))
        .acting_as(&editor)
        .form(&goal)
        .await
        .assert_not_found();
    app.post(goals(&site))
        .acting_as(&editor)
        .form(&goal)
        .await
        .assert_redirect();
    app.get(format!("/sites/{}/export", site.domain))
        .acting_as(&viewer)
        .await
        .assert_not_found();

    for person in [&viewer, &editor] {
        app.get("/people").acting_as(person).await.assert_not_found();
        app.get("/account").acting_as(person).await.assert_ok();
        app.post("/account/keys")
            .acting_as(person)
            .form(json!({ "name": "key" }))
            .await
            .assert_not_found();
        app.post("/sites")
            .acting_as(person)
            .form(json!({ "domain": "new.test", "timezone": "UTC" }))
            .await
            .assert_not_found();
        app.delete(format!("/sites/{}", site.domain))
            .acting_as(person)
            .await
            .assert_not_found();
        app.put(format!("/people/{}", person.id))
            .acting_as(person)
            .form(json!({ "role": "admin" }))
            .await
            .assert_not_found();
    }

    app.get("/people").acting_as(&admin).await.assert_ok();
    app.delete(format!("/people/{}", admin.id))
        .acting_as(&admin)
        .await
        .assert_forbidden();
    app.put(format!("/people/{}", viewer.id))
        .acting_as(&admin)
        .json(json!({ "role": "editor", "sites": [other.id] }))
        .await
        .assert_redirect();
    let viewer = User::find_or_fail(viewer.id).await?;
    assert_eq!(viewer.role, Role::Editor);
    assert_eq!(viewer.site_ids().await?, Some(vec![other.id]));

    app.delete(format!("/people/{}", viewer.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(User::find(viewer.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn a_change_of_access_ends_the_open_invitation(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    let ben = User::factory().role(Role::Editor).create().await?;
    let link = invitations::invite(&ben.email, Role::Admin, true, &[]).await?;
    let path = link.strip_prefix("http://localhost").expect("a local address");

    app.get(path).await.assert_ok();
    app.delete(format!("/people/{}", ben.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.get(path).await.assert_see_html(r#""email":null"#);
    app.post("/people")
        .acting_as(&admin)
        .json(json!({ "email": admin.email, "role": "viewer", "all_sites": true }))
        .await
        .assert_invalid(&["email"]);

    Ok(())
}

#[laravel::test]
async fn a_guest_gets_one_answer_for_private_and_unknown_sites(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    app.get(format!("/sites/{}", site.domain))
        .await
        .assert_redirect_to("/login");
    app.get("/sites/unknown.test").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn a_guest_cannot_send_a_query_without_limits(app: Application) -> laravel::Result<()> {
    let site = Site::factory().public().create().await?;
    let many: Vec<String> = (0..400).map(|index| format!("Visit /{index}")).collect();
    for body in [
        json!({ "metrics": ["visitors", "visitors"], "period": "today" }),
        json!({ "metrics": ["visitors"], "period": ["0001-01-01", "9999-12-31"], "by": ["minute"] }),
        json!({ "metrics": ["visitors"], "period": "today", "filters": [["goal", "is", many]] }),
        json!({ "metrics": ["visitors"], "period": "today", "filters": [{ "any": [["goal", "is", many[..21]]] }] }),
        json!({ "metrics": ["visitors"], "period": "today", "by": (0..11).map(|index| format!("prop:{index}")).collect::<Vec<_>>() }),
        json!({ "metrics": ["visitors"], "period": "999999999d" }),
        json!({ "metrics": ["visitors"], "period": "999999999mo" }),
        json!({ "metrics": ["visitors"], "period": "-5d" }),
    ] {
        app.post(format!("/sites/{}/query", site.domain))
            .json(body)
            .await
            .assert_bad_request();
    }

    Ok(())
}

#[laravel::test]
async fn a_guest_does_not_get_the_segments(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    let site = Site::factory().public().create().await?;
    app.post(format!("/sites/{}/segments", site.domain))
        .acting_as(&admin)
        .json(json!({ "name": "Secret customer", "filters": [["country", "is", ["MX"]]] }))
        .await
        .assert_redirect();

    let page = format!("/sites/{}", site.domain);
    app.get(&page).acting_as(&admin).await.assert_see("Secret customer");
    app.post("/logout").acting_as(&admin).await.assert_redirect();
    app.get(&page).await.assert_ok().assert_dont_see("Secret customer");

    Ok(())
}

#[laravel::test]
async fn a_new_password_ends_the_open_link(app: Application) -> laravel::Result<()> {
    let ben = User::factory().role(Role::Editor).create().await?;
    let link = invitations::invite(&ben.email, Role::Editor, true, &[]).await?;
    let path = link.strip_prefix("http://localhost").expect("a local address");

    let form = json!({
        "current_password": "password", "password": "a-new-password", "password_confirmation": "a-new-password",
    });
    app.put("/account/password")
        .acting_as(&ben)
        .json(form)
        .await
        .assert_redirect();
    app.get(path).await.assert_see_html(r#""email":null"#);

    Ok(())
}

#[laravel::test]
async fn one_client_cannot_try_many_accounts(app: Application) -> laravel::Result<()> {
    let attempt = async |index: usize| {
        app.post("/login")
            .form(json!({ "email": format!("user{index}@example.com"), "password": "wrong-password" }))
            .await
            .status()
            .as_u16()
    };
    for index in 0..20 {
        assert_ne!(attempt(index).await, 429);
    }
    assert_eq!(attempt(20).await, 429);

    Ok(())
}
