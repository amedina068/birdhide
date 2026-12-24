use laravel::auth::Authenticated;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::models::{Site, SitePolicy, User};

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

/// The dashboard loads only its own files. Its addresses can hold a token, so no other site gets them.
#[middleware]
pub async fn private_pages(request: Request, next: Next) -> Response {
    let response = next
        .run(request)
        .await
        .with_header("referrer-policy", "same-origin")
        .with_header("permissions-policy", "camera=(), microphone=(), geolocation=()");
    if cfg!(debug_assertions) {
        // The development server of Vite uses another port and inline scripts.
        return response;
    }

    response.with_header(
        "content-security-policy",
        "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; \
         base-uri 'self'; form-action 'self'; frame-ancestors 'self'",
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
