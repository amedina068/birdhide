use laravel::auth::Authenticated;
use laravel::http::{HeaderValue, Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::http::handlers::{api_keys, stats_api};
use crate::models::{Site, SitePolicy, User, api_key};
use crate::two_factor;

/// The addresses that a person needs to add the second step.
const SECOND_STEP: &[&str] = &["/account", "/account/two-factor", "/account/password", "/logout"];

/// Each site can show the page of a shared link in a frame. The page is always the page of a guest.
const SHARED: &str = "/share/";

/// If the server requires the two-step login, a person without it can open only the account page.
#[middleware]
pub async fn second_step(request: Request, next: Next) -> laravel::Result<Response> {
    if !SECOND_STEP.contains(&request.path())
        && !request.path().starts_with(SHARED)
        && let Some(user) = request.user::<User>().await?
        && two_factor::is_missing(&user).await?
    {
        return Ok(redirect!(api_keys::index).into_response());
    }

    Ok(next.run(request).await)
}

/// Lets only an administrator continue.
#[middleware]
pub async fn admin_only(
    Authenticated(user): Authenticated<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if !user.is_admin() {
        laravel::abort!(404);
    }

    Ok(next.run(request).await)
}

/// Lets only a person who can change the site of the route continue.
#[middleware]
pub async fn can_edit_site(
    Authenticated(user): Authenticated<User>,
    site: Site,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    user.authorize(SitePolicy::update, &site).await?;

    Ok(next.run(request).await)
}

/// Lets only an API key that can change the sites continue.
#[middleware]
pub async fn can_manage(request: Request, next: Next) -> laravel::Result<Response> {
    if stats_api::scope(&request).await?.is_none() {
        return Ok(stats_api::error(
            StatusCode::UNAUTHORIZED,
            "The API key is missing or not valid.",
        ));
    }
    if !api_key::can_manage(request.bearer_token().unwrap_or_default()).await? {
        return Ok(stats_api::error(
            StatusCode::FORBIDDEN,
            "This API key only reads. Create a key that can change the sites.",
        ));
    }

    Ok(next.run(request).await)
}

/// An API client gets each error as JSON, also when it sends no `Accept` header.
#[middleware]
pub async fn json_errors(mut request: Request, next: Next) -> Response {
    request
        .headers_mut()
        .insert("accept", HeaderValue::from_static("application/json"));

    next.run(request).await
}

/// The dashboard loads only its own files. Its addresses can hold a token, so no other site gets them.
/// The browser keeps no copy, because the Back button works also after a logout.
#[middleware]
pub async fn private_pages(request: Request, next: Next) -> Response {
    let ancestors = if request.path().starts_with(SHARED) {
        "*"
    } else {
        "'self'"
    };
    let response = next
        .run(request)
        .await
        .with_header("cache-control", "no-store, private")
        .with_header("referrer-policy", "same-origin")
        .with_header("permissions-policy", "camera=(), microphone=(), geolocation=()");
    if cfg!(debug_assertions) {
        // The development server of Vite uses another port and inline scripts.
        return response.with_header("content-security-policy", format!("frame-ancestors {ancestors}"));
    }

    response.with_header(
        "content-security-policy",
        format!(
            "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; \
         base-uri 'self'; form-action 'self'; frame-ancestors {ancestors}"
        ),
    )
}

/// The name of each built file has a hash of its content, so a browser never asks for the same file two times.
#[middleware]
pub async fn cache_assets(request: Request, next: Next) -> Response {
    let is_asset = request.path().starts_with("/build/assets/");
    let response = next.run(request).await;
    if !is_asset || !response.status().is_success() {
        return response;
    }

    response.with_header("cache-control", "public, max-age=31536000, immutable")
}
