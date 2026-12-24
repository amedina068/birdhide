//! An MCP server for AI agents, with JSON answers and no session. Each request needs an API key.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::stats_api::allowed;
use crate::models::Site;
use crate::search;
use crate::stats::{
    self,
    query::{self, Body},
};

const VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
const INSTRUCTIONS: &str = "Birdhide is a web analytics server. Call list-sites first. Then call query-stats with the \
     domain of a site. All tools only read data.";

pub async fn store(request: Request) -> laravel::Result<Response> {
    if !allowed(&request).await? {
        return Ok(Json(json!({ "error": "The API key is missing or not valid." }))
            .with_status(StatusCode::UNAUTHORIZED)
            .into_response());
    }
    let Ok(message) = serde_json::from_slice::<Value>(request.content().map_or(&[][..], |body| body)) else {
        return Ok(Json(error(&Value::Null, -32700, "The JSON is not valid.")).into_response());
    };
    // A message with no id is a notification. It gets no answer.
    let Some(id) = message.get("id") else {
        return Ok(StatusCode::ACCEPTED.into_response());
    };

    let params = &message["params"];
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => {
            let version = params["protocolVersion"].as_str().unwrap_or_default();
            json!({
                "protocolVersion": VERSIONS.iter().find(|known| **known == version).unwrap_or(&VERSIONS[0]),
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "birdhide", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let Some(answer) = call(params["name"].as_str().unwrap_or_default(), &params["arguments"]).await? else {
                return Ok(Json(error(id, -32602, "The tool does not exist.")).into_response());
            };
            let (text, is_error) = match answer {
                Ok(value) => (value.to_string(), false),
                Err(message) => (message, true),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
        }
        _ => return Ok(Json(error(id, -32601, "The method does not exist.")).into_response()),
    };

    Ok(Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response())
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tools() -> Value {
    let site = json!({ "type": "string", "description": "The domain of the site, for example example.com." });
    let read_only = json!({ "readOnlyHint": true, "openWorldHint": false });
    let range = json!({
        "description": "One of: day, 7d, 28d, 30d, 91d, month, 6mo, 12mo, year, all. Or a list with the first and the \
            last day, for example [\"2026-01-01\", \"2026-01-31\"].",
        "anyOf": [
            { "type": "string" },
            { "type": "array", "items": { "type": "string" }, "minItems": 2, "maxItems": 2 },
        ],
    });
    let list =
        |description: &str| json!({ "type": "array", "items": { "type": "string" }, "description": description });

    json!([
        {
            "name": "list-sites",
            "description": "List the domain and the time zone of each site.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": read_only,
        },
        {
            "name": "current-visitors",
            "description": "Count the visitors of a site in the last five minutes.",
            "inputSchema": { "type": "object", "properties": { "site_id": site }, "required": ["site_id"] },
            "annotations": read_only,
        },
        {
            "name": "search-terms",
            "description": "List the search terms of Google that led to a site, from Google Search Console.",
            "inputSchema": {
                "type": "object",
                "properties": { "site_id": site, "date_range": range },
                "required": ["site_id", "date_range"],
            },
            "annotations": read_only,
        },
        {
            "name": "query-stats",
            "description": "Read a report of a site. The arguments are the same as in the Stats API v2 of Plausible.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "site_id": site,
                    "metrics": list("One or more of: visitors, visits, pageviews, events, views_per_visit, bounce_rate, \
                        visit_duration, scroll_depth, time_on_page, percentage, conversion_rate, group_conversion_rate."),
                    "date_range": range,
                    "dimensions": list("Zero or more of: time:hour, time:day, time:week, time:month, event:page, \
                        event:goal, event:name, event:hostname, event:props:<name>, visit:source, visit:channel, \
                        visit:referrer, visit:utm_source, visit:utm_medium, visit:utm_campaign, visit:entry_page, \
                        visit:exit_page, visit:country, visit:region, visit:city, visit:device, visit:browser, visit:os."),
                    "filters": {
                        "type": "array",
                        "items": { "type": "array" },
                        "description": "A list of filters. For example [[\"is\", \"visit:country\", [\"MX\"]]]. The \
                            operators are is, is_not, contains and contains_not.",
                    },
                    "pagination": {
                        "type": "object",
                        "properties": { "limit": { "type": "integer", "minimum": 1, "maximum": 10_000 } },
                    },
                },
                "required": ["site_id", "metrics", "date_range"],
            },
            "annotations": read_only,
        },
    ])
}

/// Returns `None` for an unknown tool. The inner error is a message for the agent.
async fn call(tool: &str, arguments: &Value) -> laravel::Result<Option<Result<Value, String>>> {
    if tool == "list-sites" {
        let sites = Site::query().order_by(Site::domain.asc()).get().await?;
        let sites: Vec<Value> = sites
            .iter()
            .map(|site| json!({ "domain": site.domain, "timezone": site.timezone }))
            .collect();
        return Ok(Some(Ok(json!({ "sites": sites }))));
    }
    if !matches!(tool, "current-visitors" | "query-stats" | "search-terms") {
        return Ok(None);
    }

    let Some(domain) = arguments["site_id"].as_str() else {
        return Ok(Some(Err("The site_id is required. Call list-sites.".to_owned())));
    };
    let Some(site) = Site::by_domain(domain).await? else {
        return Ok(Some(Err("The site does not exist. Call list-sites.".to_owned())));
    };
    if tool == "current-visitors" {
        return Ok(Some(Ok(json!({ "visitors": stats::current_visitors(&site).await? }))));
    }
    let mut arguments = arguments.clone();
    if tool == "search-terms" {
        arguments["metrics"] = json!(["visitors"]);
    }
    let body: Body = match serde_json::from_value(arguments) {
        Ok(body) => body,
        Err(reason) => return Ok(Some(Err(query::explain(&reason)))),
    };

    if tool == "search-terms" {
        let query = match stats::prepare(&site, body).await? {
            Ok(query) => query,
            Err(message) => return Ok(Some(Err(message))),
        };
        return Ok(Some(
            search::terms(&site, &query)
                .await?
                .map(|terms| json!({ "terms": terms })),
        ));
    }

    Ok(Some(match stats::run(&site, body).await? {
        Ok(report) => Ok(serde_json::to_value(report)?),
        Err(message) => Err(message),
    }))
}
