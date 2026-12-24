use app::models::{Site, User};
use laravel::http::client::{self, Attachment, Request};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::google_key;

#[laravel::test]
async fn the_dashboard_shows_the_terms_of_search_console(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    let site = Site::factory().public().create().await?;
    let property = format!("sc-domain:{}", site.domain);
    let _http = client::fake()
        .with("oauth2.googleapis.com/*", json!({ "access_token": "secret" }))
        .with("*/searchAnalytics/query", |request: &Request| {
            let body: Value = request.json().expect("a JSON body");
            let filter = &body["dimensionFilterGroups"][0]["filters"][0]["expression"];
            json!({ "rows": [{
                "keys": [filter.as_str().unwrap_or("no filter")],
                "clicks": 3.0, "impressions": 40.0, "ctr": 0.075, "position": 4.26,
            }] })
        })
        .with(
            "*/webmasters/v3/sites",
            json!({ "siteEntry": [{ "siteUrl": property, "permissionLevel": "siteOwner" }] }),
        );
    let url = format!("/sites/{}/searches", site.domain);
    let query = |filters: Value| json!({ "metrics": ["visitors"], "date_range": "28d", "filters": filters });

    app.post(&url).json(query(json!([]))).await.assert_unauthorized();
    app.post(&url)
        .acting_as(&admin)
        .json(query(json!([])))
        .await
        .assert_bad_request();
    app.post("/account/search-console")
        .acting_as(&admin)
        .attach("key", Attachment::from_data(google_key(), "key.json"))
        .await
        .assert_redirect();
    let stored = laravel::db::query!("SELECT value FROM settings")
        .scalar::<String>()
        .await?
        .expect("a key");
    assert!(!stored.contains("bot@project.test"), "the key is encrypted");

    let first = async |filters: Value| {
        let response = app.post(&url).acting_as(&admin).json(query(filters)).await;
        response.assert_ok();
        let body: Value = response.json();
        body["results"][0].clone()
    };
    assert_eq!(
        first(json!([])).await,
        json!({ "dimensions": ["no filter"], "metrics": [3, 40, 4.3] })
    );
    assert_eq!(
        first(json!([["is", "event:page", ["/a.b"]]])).await["dimensions"][0],
        r"^https?://[^/]+(/a\.b)([?#].*)?$"
    );
    app.post(&url)
        .acting_as(&admin)
        .json(query(json!([["is", "visit:country", ["MX"]]])))
        .await
        .assert_bad_request();

    Ok(())
}
