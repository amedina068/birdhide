use app::models::User;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn the_setup_link_creates_the_first_user_one_time(app: Application) -> laravel::Result<()> {
    let output = app.command("setup:url").await;
    let url = output
        .output()
        .lines()
        .find(|line| line.contains("/setup?token="))
        .expect("a link")
        .to_owned();
    let path = url
        .trim()
        .strip_prefix("http://localhost")
        .expect("a local address")
        .to_owned();
    let token = path.split_once('=').expect("a token").1.to_owned();
    let form = |token: &str, password: &str| {
        json!({
            "token": token, "email": "Ada@Example.com", "password": password, "password_confirmation": password,
        })
    };

    app.get("/setup").await.assert_not_found();
    app.get("/setup?token=wrong").await.assert_not_found();
    app.get(&path).await.assert_ok();
    app.post("/setup")
        .form(form("wrong", "long-password"))
        .await
        .assert_not_found();
    app.post("/setup")
        .form(form(&token, "short"))
        .await
        .assert_invalid(&["password"]);
    assert!(User::query().first().await?.is_none());

    app.post("/setup")
        .form(form(&token, "long-password"))
        .await
        .assert_redirect();
    let user = User::query().first().await?.expect("a user");
    assert_eq!(user.email, "ada@example.com");

    app.get(&path).await.assert_not_found();
    app.post("/setup")
        .form(form(&token, "long-password"))
        .await
        .assert_not_found();

    Ok(())
}
