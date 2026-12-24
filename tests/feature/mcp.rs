use app::models::{Site, api_key};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::Visitor;

#[laravel::test]
async fn an_agent_reads_the_reports(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    Visitor::new(&app, &site, 1).view("/pricing").await;
    let token = api_key::create("agent").await?;
    let send = async |method: &str, params: Value| -> Value {
        let response = app
            .post("/mcp")
            .token(&token)
            .json(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
            .await;
        response.assert_ok();
        response.json()
    };
    let call = async |tool: &str, arguments: Value| -> (Value, bool) {
        let answer = send("tools/call", json!({ "name": tool, "arguments": arguments })).await;
        let result = &answer["result"];
        let text = result["content"][0]["text"].as_str().expect("a text");
        (
            serde_json::from_str(text).unwrap_or_else(|_| json!(text)),
            result["isError"] == json!(true),
        )
    };

    let answer = send("initialize", json!({ "protocolVersion": "2025-06-18" })).await;
    assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");
    let tools = send("tools/list", json!({})).await;
    assert_eq!(tools["result"]["tools"].as_array().map(Vec::len), Some(4));

    let (sites, _) = call("list-sites", json!({})).await;
    assert_eq!(sites["sites"][0]["domain"], json!(site.domain));
    let (now, _) = call("current-visitors", json!({ "site_id": site.domain })).await;
    assert_eq!(now, json!({ "visitors": 1 }));
    let query = json!({
        "site_id": site.domain, "metrics": ["visitors"], "date_range": "day", "dimensions": ["event:page"],
    });
    let (report, failed) = call("query-stats", query).await;
    assert!(!failed);
    assert_eq!(
        report["results"],
        json!([{ "dimensions": ["/pricing"], "metrics": [1] }])
    );

    let (_, failed) = call("query-stats", json!({ "site_id": "missing.test" })).await;
    assert!(failed);
    let unknown = send("tools/call", json!({ "name": "drop-tables" })).await;
    assert_eq!(unknown["error"]["code"], -32602);

    Ok(())
}

#[laravel::test]
async fn the_mcp_server_needs_an_api_key(app: Application) -> laravel::Result<()> {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });

    app.post("/mcp").json(&body).await.assert_unauthorized();
    app.post("/mcp")
        .token("plume_wrong")
        .json(&body)
        .await
        .assert_unauthorized();

    Ok(())
}
