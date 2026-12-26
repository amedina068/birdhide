use app::models::{Site, User};
use app::stats::rollup;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::json;

use crate::{Visitor, query};

async fn buy(visitor: &Visitor<'_>, amount: serde_json::Value, currency: &str) {
    visitor
        .send(json!({
            "name": "Purchase",
            "url": format!("https://{}/checkout", visitor.site.domain),
            "revenue": { "amount": amount, "currency": currency },
        }))
        .await;
}

async fn shop(app: &Application) -> laravel::Result<Site> {
    let site = Site::factory().public().create().await?;
    app.travel_to("2026-05-05T10:50:00Z".parse::<Timestamp>()?);
    let ana = Visitor::new(app, &site, 1);
    ana.view_from("/", "https://www.google.com/").await;
    let ben = Visitor::new(app, &site, 2);
    ben.view("/").await;
    // The sale is in the hour after the start of the visit.
    app.travel(15.minutes());
    buy(&ana, json!(19.99), "USD").await;
    buy(&ana, json!("10.01"), "usd").await;
    buy(&ben, json!(100), "EUR").await;

    Ok(site)
}

#[laravel::test]
async fn the_reports_add_the_amounts_in_the_currency_of_the_site(app: Application) -> laravel::Result<()> {
    let site = shop(&app).await?;
    let report = async |by: &str, filters: serde_json::Value| {
        let by = if by.is_empty() { vec![] } else { vec![by] };
        let body = json!({
            "metrics": ["visitors", "revenue", "average_revenue"], "period": "today", "by": by, "filters": filters,
        });
        query(&app, &site, body).await
    };

    assert_eq!(report("", json!([])).await?, json!([[2, 30.0, 15.0]]));
    assert_eq!(
        report("source", json!([])).await?,
        json!([["Direct / None", 1, 0.0, null], ["Google", 1, 30.0, 15.0]])
    );
    assert_eq!(report("goal", json!([])).await?, json!([["Purchase", 2, 30.0, 15.0]]));
    assert_eq!(
        report("hour", json!([])).await?,
        json!([
            ["2026-05-05 10:00:00", 2, 0.0, null],
            ["2026-05-05 11:00:00", 0, 30.0, 15.0]
        ])
    );
    assert_eq!(
        report("", json!([["source", "is_not", "Google"]])).await?,
        json!([[1, 0.0, null]])
    );
    assert_eq!(
        report("", json!([["goal", "is", "Purchase"]])).await?,
        json!([[2, 30.0, 15.0]])
    );

    Ok(())
}

#[laravel::test]
async fn a_long_period_has_the_same_revenue(app: Application) -> laravel::Result<()> {
    let site = shop(&app).await?;
    app.travel(10.days());
    assert!(rollup::run(&site, None).await?);
    let body = |by: &str| json!({ "metrics": ["visitors", "revenue"], "period": "28d", "by": [by], "limit": 10 });

    assert_eq!(
        query(&app, &site, body("source")).await?,
        json!([["Direct / None", 1, 0.0], ["Google", 1, 30.0]])
    );
    assert_eq!(query(&app, &site, body("goal")).await?, json!([["Purchase", 2, 30.0]]));

    Ok(())
}

#[laravel::test]
async fn only_a_person_with_access_sees_the_revenue(app: Application) -> laravel::Result<()> {
    let site = shop(&app).await?;
    let user = User::factory().create().await?;
    let path = format!("/sites/{}", site.domain);
    let body = json!({ "metrics": ["revenue"], "period": "today" });

    app.post(format!("{path}/query")).json(&body).await.assert_bad_request();
    app.get(&path).await.assert_see_html(r#""has_revenue":false"#);
    app.post(format!("{path}/query"))
        .acting_as(&user)
        .json(&body)
        .await
        .assert_ok();
    app.get(&path)
        .acting_as(&user)
        .await
        .assert_see_html(r#""has_revenue":true"#);

    app.put(format!("{path}/settings"))
        .acting_as(&user)
        .form(json!({ "timezone": "UTC", "public": true, "currency": "euro" }))
        .await
        .assert_invalid(&["currency"]);
    app.put(format!("{path}/settings"))
        .acting_as(&user)
        .form(json!({ "timezone": "UTC", "public": true, "currency": "eur" }))
        .await
        .assert_redirect();
    assert_eq!(query(&app, &site, body).await?, json!([[100.0]]));

    Ok(())
}
