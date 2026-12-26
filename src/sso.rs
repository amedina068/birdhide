//! The login with the provider of an organization: Google, Microsoft, or a server with OpenID Connect.

use std::sync::OnceLock;

use laravel::auth::social::{self, Driver, Profile, Provider, Tokens};
use laravel::http::client;
use laravel::model::{create, update};
use serde::{Deserialize, Serialize};

use crate::config::sso::Sso;
use crate::http::handlers::invitations;
use crate::models::User;
use crate::models::user::Role;

pub const OIDC: &str = "oidc";

/// The addresses of the provider with OpenID Connect.
#[derive(Debug, Deserialize)]
struct Endpoints {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    userinfo_endpoint: String,
}

static ENDPOINTS: OnceLock<Endpoints> = OnceLock::new();

pub struct Oidc;

impl Driver for Oidc {
    fn authorize_url(&self) -> String {
        endpoint(|endpoints| &endpoints.authorization_endpoint)
    }

    fn token_url(&self) -> String {
        endpoint(|endpoints| &endpoints.token_endpoint)
    }

    fn scopes(&self) -> &[&str] {
        &["openid", "profile", "email"]
    }

    async fn user(&self, tokens: &Tokens<'_>) -> Result<Profile, social::Error> {
        tokens
            .user_info(endpoint(|endpoints| &endpoints.userinfo_endpoint))
            .await
    }
}

fn endpoint(field: fn(&Endpoints) -> &String) -> String {
    ENDPOINTS.get().map(field).cloned().unwrap_or_default()
}

/// Read the addresses of the provider one time. The next login tries again after an error.
pub async fn discover(provider: &Provider) -> laravel::Result<()> {
    if provider.as_str() != OIDC || ENDPOINTS.get().is_some() {
        return Ok(());
    }
    let url = laravel::config().section::<Sso>().oidc_url.clone().unwrap_or_default();
    let url = url.trim_end_matches('/');
    let endpoints: Endpoints = client::get(format!("{url}/.well-known/openid-configuration"))
        .ensure_successful()
        .await?
        .json()?;
    if endpoints.issuer.trim_end_matches('/') != url {
        return Err(laravel::Error::msg(format!(
            "The provider has the address {}, but OIDC_URL is {url}.",
            endpoints.issuer
        )));
    }
    let _ = ENDPOINTS.set(endpoints);

    Ok(())
}

#[derive(Serialize)]
pub struct Button {
    id: &'static str,
    name: String,
}

impl Button {
    pub fn is(&self, provider: &Provider) -> bool {
        provider.as_str() == self.id
    }
}

/// The providers with a client ID.
pub fn buttons() -> Vec<Button> {
    let config = laravel::config();
    let sso = config.section::<Sso>();
    [
        ("google", "Google".to_owned()),
        ("microsoft", "Microsoft".to_owned()),
        (OIDC, sso.oidc_name.clone()),
    ]
    .into_iter()
    .filter(|(id, _)| config.social.client(id).is_some())
    .map(|(id, name)| Button { id, name })
    .collect()
}

/// `true` when this person cannot use a password. An administrator can, because the provider can have a fault.
pub fn is_required(role: Role) -> bool {
    laravel::config().section::<Sso>().only && role != Role::Admin && !buttons().is_empty()
}

/// Find the person of a profile, or create the account. The error is a message for the person.
pub async fn person(profile: &social::User) -> laravel::Result<Result<User, &'static str>> {
    let provider = profile.provider.as_str();
    if let Some(user) = User::query()
        .filter(User::provider.eq(provider))
        .filter(User::provider_id.eq(&profile.id))
        .first()
        .await?
    {
        return Ok(Ok(user));
    }
    let Some(email) = email(profile) else {
        return Ok(Err("The provider did not confirm your email address."));
    };

    // An open invitation also has the role and the sites.
    if let Some(invitation) = invitations::find_by_email(&email).await? {
        let password = laravel::str::random(40);
        if let Some(mut user) = invitations::use_up(invitation, password.as_str().into()).await? {
            link(&mut user, profile).await?;
            return Ok(Ok(user));
        }
    }
    if let Some(mut user) = User::query().filter(User::email.eq(&email)).first().await? {
        if user.provider.as_deref() == Some(provider) {
            return Ok(Err(
                "This email has another account at the provider. Ask your administrator to delete the old person.",
            ));
        }
        link(&mut user, profile).await?;
        return Ok(Ok(user));
    }
    if !in_domains(&email) {
        return Ok(Err(
            "You have no account on this server. Ask your administrator for an invitation.",
        ));
    }

    let password = laravel::str::random(40);
    let mut user = create!(User {
        name: email.as_str(),
        email: email.as_str(),
        password: password.as_str(),
        role: Role::Viewer,
        all_sites: true
    })
    .await?;
    link(&mut user, profile).await?;

    Ok(Ok(user))
}

async fn link(user: &mut User, profile: &social::User) -> laravel::Result<()> {
    update!(user {
        provider: profile.provider.as_str().to_owned(),
        provider_id: profile.id.clone()
    })
    .await
}

fn email(profile: &social::User) -> Option<String> {
    if let Some(email) = profile.verified_email() {
        return Some(email.to_lowercase());
    }
    // Many servers do not send `email_verified`. The person who installed Plume selected this server.
    let claim = &profile.raw["email_verified"];
    let denied = claim == false || claim == "false";
    let email = profile.email.as_ref()?;

    (profile.provider.as_str() == OIDC && !denied).then(|| email.address.to_lowercase())
}

fn in_domains(email: &str) -> bool {
    let domains = laravel::config().section::<Sso>().domains.clone().unwrap_or_default();
    let Some((_, host)) = email.rsplit_once('@') else {
        return false;
    };

    domains
        .split([',', ' '])
        .any(|domain| !domain.is_empty() && domain.eq_ignore_ascii_case(host))
}
