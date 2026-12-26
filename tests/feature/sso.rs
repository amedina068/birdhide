use app::http::handlers::invitations;
use app::models::user::Role;
use app::models::{Site, User};
use app::two_factor;
use laravel::Application;
use laravel::auth::social::{self, Provider};
use laravel::http::client;
use laravel::testing::prelude::*;

use crate::two_factor::turn_on;

const CALLBACK: &str = "/auth/google/callback";

fn with_google() -> Application {
    app::testing::configure()
        .with_envs([
            ("GOOGLE_CLIENT_ID", "id"),
            ("GOOGLE_CLIENT_SECRET", "secret"),
            ("SSO_DOMAINS", "corp.test"),
            ("SSO_ONLY", "true"),
        ])
        .create()
}

fn with_oidc() -> Application {
    app::testing::configure()
        .with_envs([
            ("OIDC_URL", "https://login.corp.test/"),
            ("OIDC_CLIENT_ID", "id"),
            ("OIDC_CLIENT_SECRET", "secret"),
            ("SSO_DOMAINS", "corp.test"),
        ])
        .create()
}

fn google(id: &str, email: &str) -> social::SocialFake {
    social::fake().with(
        Provider::GOOGLE,
        social::User::fake(id)
            .verified_email(email)
            .raw(json!({ "hd": "corp.test" })),
    )
}

#[laravel::test(app = with_google)]
async fn a_person_of_the_domain_gets_an_account(app: Application) -> laravel::Result<()> {
    {
        let _google = google("1", "ana@corp.test");
        app.get(CALLBACK).await.assert_redirect_to("/");
        app.get(CALLBACK).await.assert_redirect_to("/");
    }
    let people = User::query().get().await?;
    assert_eq!(people.len(), 1);
    assert_eq!((people[0].role, people[0].all_sites), (Role::Viewer, true));

    // The provider gave the address to another account.
    {
        let _google = google("2", "ana@corp.test");
        app.get(CALLBACK).await.assert_redirect_to("/login");
    }
    // The end of the address is not the domain.
    for email in ["eve@evil.test", "eve@evilcorp.test", "eve@corp.test.evil.test"] {
        let _google = google("3", email);
        app.get(CALLBACK).await.assert_redirect_to("/login");
    }
    // Nobody confirmed this address.
    let _google = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("4").unverified_email("ben@corp.test"),
    );
    app.get(CALLBACK).await.assert_redirect_to("/login");
    assert_eq!(User::query().get().await?.len(), 1);

    Ok(())
}

#[laravel::test(app = with_google)]
async fn an_invitation_gives_its_access(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    invitations::invite("ben@other.test", Role::Editor, false, &[site.id]).await?;

    let _google = google("1", "Ben@Other.test");
    app.get(CALLBACK).await.assert_redirect_to("/");

    let ben = User::query().first().await?.expect("a person");
    assert_eq!((ben.email.as_str(), ben.role), ("ben@other.test", Role::Editor));
    assert_eq!(ben.site_ids().await?, Some(vec![site.id]));

    Ok(())
}

#[laravel::test(app = with_google)]
async fn only_an_administrator_can_use_a_password(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    let viewer = User::factory().role(Role::Viewer).create().await?;
    let login = async |email: &str| {
        app.post("/login")
            .form(json!({ "email": email, "password": "password" }))
            .await
    };
    login(&viewer.email).await.assert_invalid(&["email"]);
    login(&admin.email).await.assert_redirect_to("/");

    // A link for a password does not log in.
    let link = invitations::invite("ana@corp.test", Role::Viewer, true, &[]).await?;
    let path = link.strip_prefix("http://localhost").expect("a local address");
    app.post(path)
        .form(json!({ "password": "a-new-password", "password_confirmation": "a-new-password" }))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test(app = with_google)]
async fn the_provider_does_not_skip_the_second_step(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    turn_on(&user).await?;

    let _google = google("1", &user.email);
    let response = app.get(CALLBACK).await;
    response.assert_redirect_to("/login/code");
    app.get("/account")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn a_provider_with_no_client_does_not_exist(app: Application) {
    app.get("/auth/google/redirect").await.assert_not_found();
    app.get("/auth/oidc/redirect").await.assert_not_found();
}

#[laravel::test(app = with_oidc)]
async fn openid_connect_reads_the_addresses_of_the_server(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with(
            "login.corp.test/.well-known/openid-configuration",
            json!({
                "issuer": "https://login.corp.test",
                "authorization_endpoint": "https://login.corp.test/authorize",
                "token_endpoint": "https://login.corp.test/token",
                "userinfo_endpoint": "https://login.corp.test/me",
            }),
        )
        .with(
            "login.corp.test/token",
            json!({ "access_token": "a", "token_type": "Bearer" }),
        )
        .with("login.corp.test/me", json!({ "sub": "7", "email": "ana@corp.test" }));
    let start = async || {
        let response = app.get("/auth/oidc/redirect").await;
        let location = response.header("location").expect("an address").to_owned();
        assert!(location.starts_with("https://login.corp.test/authorize?"), "{location}");
        let (_, state) = location.split_once("state=").expect("a state");
        let state = state.split('&').next().unwrap_or_default().to_owned();
        (response, state)
    };

    let (response, _) = start().await;
    app.get("/auth/oidc/callback?code=c&state=wrong")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/login");
    let (response, state) = start().await;
    app.get(format!("/auth/oidc/callback?code=c&state={state}"))
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/");
    let ana = User::query().first().await?.expect("a person");
    assert_eq!(ana.provider.as_deref(), Some("oidc"));

    // This server does not say that it confirmed the email. It cannot give the account of an administrator.
    let mut admin = ana;
    laravel::model::update!(admin {
        role: Role::Admin,
        provider: None::<String>
    })
    .await?;
    let (response, state) = start().await;
    app.get(format!("/auth/oidc/callback?code=c&state={state}"))
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/login");
    let admin = User::query().filter(User::id.eq(admin.id)).first().await?;
    assert_eq!(admin.expect("a person").provider, None);

    Ok(())
}

#[laravel::test]
async fn an_administrator_can_require_the_second_step(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    let viewer = User::factory().role(Role::Viewer).create().await?;
    let require = async |user: &User, required: bool| {
        app.put("/people/security")
            .acting_as(user)
            .json(json!({ "required": required }))
            .await
    };
    require(&viewer, true).await.assert_not_found();
    require(&admin, true).await.assert_invalid(&["required"]);
    turn_on(&admin).await?;
    require(&admin, true).await.assert_redirect();
    assert!(two_factor::is_required().await?);

    app.get("/").acting_as(&viewer).await.assert_redirect_to("/account");
    app.get("/sites")
        .acting_as(&viewer)
        .await
        .assert_redirect_to("/account");
    app.get("/account").acting_as(&viewer).await.assert_ok();
    app.get("/").acting_as(&admin).await.assert_ok();
    app.delete("/account/two-factor")
        .acting_as(&admin)
        .form(json!({ "current_password": "password" }))
        .await
        .assert_invalid(&["current_password"]);

    turn_on(&viewer).await?;
    app.get("/").acting_as(&viewer).await.assert_ok();

    Ok(())
}

#[laravel::test(app = with_google)]
async fn a_personal_account_does_not_create_a_person(app: Application) -> laravel::Result<()> {
    let _google = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("1")
            .verified_email("former@corp.test")
            .raw(json!({})),
    );
    app.get(CALLBACK).await.assert_redirect_to("/login");
    assert_eq!(User::query().get().await?.len(), 0);

    Ok(())
}

#[laravel::test(app = with_google)]
async fn the_first_login_ends_the_password_of_an_invitation(app: Application) -> laravel::Result<()> {
    let viewer = User::factory().role(Role::Viewer).create().await?;
    let admin = User::factory().create().await?;
    for (id, user) in [("1", &viewer), ("2", &admin)] {
        let _google = google(id, &user.email);
        app.get(CALLBACK).await.assert_redirect_to("/");
    }
    let password = async |id: u64| -> laravel::Result<_> {
        let user = User::query().filter(User::id.eq(id)).first().await?.expect("a person");
        assert_eq!(user.provider.as_deref(), Some("google"));
        Ok(user.password)
    };
    assert_ne!(password(viewer.id).await?.as_str(), viewer.password.as_str());
    assert_eq!(password(admin.id).await?.as_str(), admin.password.as_str());

    Ok(())
}

#[laravel::test]
async fn an_invitation_does_not_skip_the_required_second_step(app: Application) -> laravel::Result<()> {
    let user = User::factory().role(Role::Viewer).create().await?;
    let id = user.id;
    laravel::db::query!("UPDATE users SET provider = 'google', provider_id = '1' WHERE id = {id}")
        .update()
        .await?;
    two_factor::set_required(true).await?;
    let link = invitations::invite(&user.email, Role::Viewer, true, &[]).await?;
    let path = link.strip_prefix("http://localhost").expect("a local address");
    app.post(path)
        .form(json!({ "password": "a-new-password", "password_confirmation": "a-new-password" }))
        .await
        .assert_redirect_to("/login");

    Ok(())
}
