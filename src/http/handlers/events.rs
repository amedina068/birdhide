use laravel::prelude::*;

use crate::ingest::{self, Outcome, payload::Payload};

const MAX_BODY: usize = 128 * 1024;

/// Always answers `202` to a valid event, as Plausible does. The headers tell a developer that no site kept it, and why.
pub async fn store(request: Request) -> laravel::Result<Response> {
    let body = request.content().map_or(&[][..], |body| body);
    if body.len() > MAX_BODY {
        return Ok("The body is too large."
            .with_status(StatusCode::PAYLOAD_TOO_LARGE)
            .into_response());
    }

    if !ingest::accepts(ingest::client_ip(&request)) {
        return Ok("Too many events."
            .with_status(StatusCode::TOO_MANY_REQUESTS)
            .with_header("retry-after", "60")
            .into_response());
    }

    let payload = match Payload::parse(body) {
        Ok(payload) => payload,
        Err(message) => return Ok(message.with_status(StatusCode::BAD_REQUEST).into_response()),
    };
    let response = "ok".with_status(StatusCode::ACCEPTED);

    Ok(match ingest::record(&request, &payload).await? {
        Outcome::Stored => response.into_response(),
        Outcome::Dropped(reason) => response
            .with_header("x-plausible-dropped", "1")
            .with_header("x-birdhide-drop-reason", reason)
            .into_response(),
    })
}
