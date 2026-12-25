use app::alerts::TrafficAlert;
use app::models::{Segment, Site, User};
use app::reports::TrafficReport;
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::Visitor;

#[laravel::test]
async fn the_weekly_report_goes_out_one_time_on_monday(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let settings = |weekly: &str| json!({ "timezone": "UTC", "public": false, "weekly_to": weekly });
    let url = format!("/sites/{}/settings", site.domain);
    app.put(&url)
        .acting_as(&user)
        .json(settings("not-an-address"))
        .await
        .assert_invalid(&["weekly_to"]);
    app.put(&url)
        .acting_as(&user)
        .json(settings("ana@a.test, ben@b.test"))
        .await
        .assert_redirect();

    let mail = mail::fake();
    app.travel_to("2026-03-11T12:00:00Z".parse::<laravel::time::Timestamp>()?);
    Visitor::new(&app, &site, 1).view("/pricing").await;
    app.tick("email-reports").await?;
    mail.assert_nothing_sent();

    app.travel_to("2026-03-16T07:59:00Z".parse::<laravel::time::Timestamp>()?);
    app.tick("email-reports").await?;
    mail.assert_nothing_sent();

    app.travel_to("2026-03-16T08:00:00Z".parse::<laravel::time::Timestamp>()?);
    app.tick("email-reports").await?;
    app.tick("email-reports").await?;
    mail.assert_sent_times::<TrafficReport>(2);
    mail.assert_sent_where::<TrafficReport>(|sent| {
        sent.has_to("ana@a.test") && sent.html().is_some_and(|html| html.contains("/pricing"))
    });

    Ok(())
}

#[laravel::test]
async fn a_user_saves_and_deletes_a_segment(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let url = format!("/sites/{}/segments", site.domain);
    let save = async |filters| {
        app.post(&url)
            .acting_as(&user)
            .json(json!({ "name": "Mexico", "filters": filters }))
            .await
    };

    save(json!([["planet", "is", ["Mars"]]]))
        .await
        .assert_invalid(&["filters"]);
    save(json!([["country", "is", ["MX"]]])).await.assert_redirect();
    save(json!([["country", "is", ["MX"]]])).await.assert_invalid(&["name"]);

    let segment = Segment::query().first().await?.expect("the segment exists");
    let rename = async |site: &Site, name: &str| {
        app.put(format!("/sites/{}/segments/{}", site.domain, segment.id))
            .acting_as(&user)
            .json(json!({ "name": name }))
            .await
    };
    rename(&site, "North").await.assert_redirect();
    rename(&site, "").await.assert_invalid(&["name"]);
    let other = Site::factory().create().await?;
    rename(&other, "South").await.assert_not_found();
    assert_eq!(
        Segment::query().first().await?.expect("the segment exists").name,
        "North"
    );
    app.delete(format!("{url}/{}", segment.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    assert!(Segment::query().first().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn an_alert_goes_out_one_time_in_twelve_hours(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    app.put(format!("/sites/{}/settings", site.domain))
        .acting_as(&user)
        .json(json!({
            "timezone": "UTC", "public": false,
            "alert_to": "ana@a.test", "alert_above": 2, "alert_below": 1,
        }))
        .await
        .assert_redirect();
    let mail = mail::fake();

    Visitor::new(&app, &site, 1).view("/").await;
    app.tick("traffic-alerts").await?;
    mail.assert_nothing_sent();

    Visitor::new(&app, &site, 2).view("/").await;
    app.tick("traffic-alerts").await?;
    app.tick("traffic-alerts").await?;
    mail.assert_sent_times::<TrafficAlert>(1);

    app.travel(13.hours());
    app.tick("traffic-alerts").await?;
    app.tick("traffic-alerts").await?;
    mail.assert_sent_times::<TrafficAlert>(2);
    mail.assert_sent_where::<TrafficAlert>(|sent| {
        sent.html()
            .is_some_and(|html| html.contains("had 0 visitors in the last 12 hours"))
    });

    Ok(())
}
