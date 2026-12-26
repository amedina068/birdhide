use app::http::handlers::invitations;
use app::models::User;
use app::models::user::Role;
use app::two_factor::{self, code_at};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

fn code(secret: &str) -> String {
    code_at(secret, laravel::now().timestamp().as_second() / 30)
}

/// Turn the second step on and return the secret and the recovery codes.
pub async fn turn_on(user: &User) -> laravel::Result<(String, Vec<String>)> {
    let secret = two_factor::start(user).await?;
    let codes = two_factor::confirm(user, &code(&secret)).await?;

    Ok((secret, codes.expect("the code is correct")))
}

#[laravel::test]
async fn the_login_asks_for_a_code(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (secret, recovery) = turn_on(&user).await?;
    app.travel(1.minutes());
    let password = async || {
        app.post("/login")
            .form(json!({ "email": user.email, "password": "password" }))
            .await
    };
    let send = async |login: &TestResponse, code: &str| {
        app.post("/login/code")
            .with_cookies_from(login)
            .form(json!({ "code": code }))
            .await
    };

    // No code page before the password, and no session after the password only.
    app.get("/login/code").await.assert_redirect_to("/login");
    app.post("/login/code")
        .form(json!({ "code": code(&secret) }))
        .await
        .assert_redirect_to("/login");
    let login = password().await;
    login.assert_redirect_to("/login/code");
    app.get("/login/code").with_cookies_from(&login).await.assert_ok();
    app.get("/account")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/login");

    send(&login, "000000").await.assert_invalid(&["code"]);
    let first = code(&secret);
    let done = send(&login, &first).await;
    // The page that the person asked for before the login.
    done.assert_redirect_to("/account");
    app.get("/account").with_cookies_from(&done).await.assert_ok();

    // Each code works one time.
    let login = password().await;
    send(&login, &first).await.assert_invalid(&["code"]);
    send(&login, &recovery[0]).await.assert_redirect_to("/");
    let login = password().await;
    send(&login, &recovery[0]).await.assert_invalid(&["code"]);

    // The password of this session is too old.
    app.travel(11.minutes());
    send(&login, &recovery[1]).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn a_person_turns_the_second_step_on_and_off(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let password = json!({ "current_password": "password" });

    app.post("/account/two-factor")
        .acting_as(&user)
        .form(json!({ "current_password": "wrong-password" }))
        .await
        .assert_invalid(&["current_password"]);
    app.post("/account/two-factor")
        .acting_as(&user)
        .form(&password)
        .await
        .assert_redirect();
    app.put("/account/two-factor")
        .acting_as(&user)
        .form(json!({ "code": "000000" }))
        .await
        .assert_invalid(&["code"]);
    assert!(!two_factor::is_on(&user).await?);

    turn_on(&user).await?;
    assert!(two_factor::is_on(&user).await?);
    // A new secret must not replace the secret in use.
    let other = two_factor::start(&user).await?;
    assert_eq!(two_factor::confirm(&user, &code(&other)).await?, None);

    app.delete("/account/two-factor")
        .acting_as(&user)
        .form(json!({ "current_password": "wrong-password" }))
        .await
        .assert_invalid(&["current_password"]);
    assert!(two_factor::is_on(&user).await?);
    app.delete("/account/two-factor")
        .acting_as(&user)
        .form(&password)
        .await
        .assert_redirect();
    assert!(!two_factor::is_on(&user).await?);

    Ok(())
}

#[laravel::test]
async fn a_link_for_a_new_password_does_not_skip_the_second_step(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    turn_on(&user).await?;
    let link = invitations::invite(&user.email, Role::Admin, true, &[]).await?;
    let path = link.strip_prefix("http://localhost").expect("a local address");

    app.post(path)
        .form(json!({ "password": "a-new-password", "password_confirmation": "a-new-password" }))
        .await
        .assert_redirect_to("/login");
    app.get("/account").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn many_wrong_codes_leave_only_the_recovery_codes(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (secret, recovery) = turn_on(&user).await?;
    for _ in 0..20 {
        assert_eq!(two_factor::accept(&user, "000000").await?, two_factor::Answer::Wrong);
    }
    let next = code_at(&secret, laravel::now().timestamp().as_second() / 30 + 1);
    assert_eq!(two_factor::accept(&user, &next).await?, two_factor::Answer::TooMany);
    assert_eq!(
        two_factor::accept(&user, &recovery[0]).await?,
        two_factor::Answer::Accepted
    );

    Ok(())
}
