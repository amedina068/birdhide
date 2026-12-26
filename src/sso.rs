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
/// The tenant of all personal Microsoft accounts.
const MICROSOFT_PERSONAL: &str = "9188040d-6c67-4c5b-b112-36a304b66dad";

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
    let Some((email, confirmed)) = email(profile) else {
        return Ok(Err("The provider did not confirm your email address."));
    };
    let known = User::query().filter(User::email.eq(&email)).first().await?;
    // Without a confirmation, a person can write the email of another person at the provider.
    if let Some(user) = &known
        && !confirmed
        && (user.role == Role::Admin || user.provider.is_some())
    {
        return Ok(Err(
            "The provider did not confirm your email address. Log in with your password.",
        ));
    }

    // An open invitation also has the role and the sites.
    if let Some(invitation) = invitations::find_by_email(&email).await? {
        let password = laravel::str::random(40);
        if let Some(mut user) = invitations::use_up(invitation, password.as_str().into()).await? {
            link(&mut user, profile).await?;
            return Ok(Ok(user));
        }
    }
    if let Some(mut user) = known {
        if user.provider.as_deref() == Some(provider) {
            return Ok(Err(
                "This email has another account at the provider. Ask your administrator to delete the old person.",
            ));
        }
        link(&mut user, profile).await?;
        return Ok(Ok(user));
    }
    if !in_domains(&email) || !is_of_organization(profile) {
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

/// The person who opened an invitation link chose the password, and can be another person. A new password also ends the
/// sessions. An administrator keeps the password, because the provider can have a fault.
async fn link(user: &mut User, profile: &social::User) -> laravel::Result<()> {
    if user.role != Role::Admin {
        let password = laravel::str::random(40);
        update!(user {
            password: password.as_str()
        })
        .await?;
    }
    update!(user {
        provider: profile.provider.as_str().to_owned(),
        provider_id: profile.id.clone()
    })
    .await
}

/// The email, and `true` when the provider confirmed it.
fn email(profile: &social::User) -> Option<(String, bool)> {
    if let Some(email) = profile.verified_email() {
        return Some((email.to_lowercase(), true));
    }
    // Many servers do not send `email_verified`. The person who installed Plume selected this server.
    let claim = &profile.raw["email_verified"];
    let denied = claim == false || claim == "false";
    let email = profile.email.as_ref()?;

    (profile.provider.as_str() == OIDC && !denied).then(|| (email.address.to_lowercase(), false))
}

/// A personal account can have an email of the organization, also after the person left. Only the accounts that the
/// organization controls can create a person.
fn is_of_organization(profile: &social::User) -> bool {
    match profile.provider.as_str() {
        "google" => profile.raw["hd"].is_string(),
        "microsoft" => profile.raw["tid"]
            .as_str()
            .is_some_and(|tenant| tenant != MICROSOFT_PERSONAL),
        _ => true,
    }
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
