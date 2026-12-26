use app::models::api_key::{self, Scope};
use app::models::{Goal, Site, User};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

#[laravel::test]
async fn a_key_that_can_manage_changes_the_sites(app: Application) -> laravel::Result<()> {
    let key = api_key::store("manager", Scope::AllSites, true).await?;
    let post = async |path: &str, body: Value| app.post(path).token(&key).json(body).await;

    post("/api/v1/sites", json!({ "domain": "no" }))
        .await
        .assert_bad_request();
    post("/api/v1/sites", json!({ "domain": "a.test", "zone": "UTC" }))
        .await
        .assert_bad_request();
    let site = json!({ "domain": "https://www.A.test/x", "timezone": "America/Mexico_City" });
    post("/api/v1/sites", site.clone()).await.assert_created();
    post("/api/v1/sites", site).await.assert_status(409);

    app.patch("/api/v1/sites/a.test")
        .token(&key)
        .json(json!({ "public": true }))
        .await
        .assert_ok();
    let goal = post("/api/v1/sites/a.test/goals", json!({ "path": "/thanks" })).await;
    goal.assert_created();
    post("/api/v1/sites/a.test/goals", json!({ "path": "/thanks" }))
        .await
        .assert_status(409);
    let id = goal.json()["id"].clone();
    app.get("/api/v1/sites/a.test").token(&key).await.assert_json(json!({
        "domain": "a.test", "timezone": "America/Mexico_City", "public": true, "currency": "USD", "keep_months": 0,
        "goals": [{ "id": id, "path": "/thanks" }], "funnels": [],
    }));
    let goal = format!("/api/v1/sites/a.test/goals/{id}");
    app.delete(&goal).token(&key).await.assert_no_content();
    app.delete(&goal).token(&key).await.assert_not_found();

    let note = post(
        "/api/v1/sites/a.test/notes",
        json!({ "text": "Launch", "day": "2026-05-31" }),
    )
    .await;
    note.assert_created()
        .assert_json(json!({ "id": 1, "text": "Launch", "day": "2026-05-31" }));
    for body in [json!({ "text": " " }), json!({ "text": "Launch", "day": "May 31" })] {
        post("/api/v1/sites/a.test/notes", body).await.assert_bad_request();
    }

    app.delete("/api/v1/sites/a.test").token(&key).await.assert_status(202);

    Ok(())
}

#[laravel::test]
async fn an_invitation_of_the_api_does_not_give_more_access(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let person = User::factory().create().await?;
    let key = api_key::store("one", Scope::Site(site.id), true).await?;
    let path = format!("/api/v1/sites/{}/invitations", site.domain);
    let invite = async |email: &str, role: &str| {
        app.post(&path)
            .token(&key)
            .json(json!({ "email": email, "role": role }))
            .await
    };

    invite("ana@a.test", "admin").await.assert_bad_request();
    invite("ana", "viewer").await.assert_bad_request();
    invite(&person.email, "viewer").await.assert_status(409);
    invite("ana@a.test", "viewer").await.assert_created();
    // Another key must not replace the link of an open invitation.
    invite("ana@a.test", "editor").await.assert_status(409);

    Ok(())
}

#[laravel::test]
async fn the_other_keys_do_not_change_a_site(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let other = Site::factory().create().await?;
    let reader = api_key::create("reader", Scope::AllSites).await?;
    let one = api_key::store("one", Scope::Site(site.id), true).await?;
    let path = format!("/api/v1/sites/{}", site.domain);

    app.delete(&path).await.assert_unauthorized();
    app.delete(&path).token(&reader).await.assert_forbidden();
    app.post(format!("{path}/goals"))
        .token(&reader)
        .json(json!({ "path": "/a" }))
        .await
        .assert_forbidden();
    app.delete(&path).token(&one).await.assert_forbidden();
    app.post("/api/v1/sites")
        .token(&one)
        .json(json!({ "domain": "b.test" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/sites/{}/goals", other.domain))
        .token(&one)
        .json(json!({ "path": "/a" }))
        .await
        .assert_not_found();
    // The goals of another site are not in this site.
    let goal = laravel::model::create!(Goal {
        site_id: other.id,
        path: "/x"
    })
    .await?;
    app.delete(format!("{path}/goals/{}", goal.id))
        .token(&one)
        .await
        .assert_not_found();
    assert_eq!(Site::query().get().await?.len(), 2);

    Ok(())
}
