use std::fs;

use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::{Visitor, query};
use app::models::{Site, User};

#[laravel::test]
async fn it_creates_a_user(app: Application) -> laravel::Result<()> {
    app.command("user:create --email Ana@Example.com --password correct-horse")
        .await
        .assert_successful();
    assert!(User::query().filter(User::email.eq("ana@example.com")).exists().await?);
    app.command("user:create --email a@b.co --password short")
        .await
        .assert_failed();

    Ok(())
}

#[laravel::test]
async fn it_adds_a_site_with_the_script_id_of_plausible(app: Application) -> laravel::Result<()> {
    app.command("site:add example.com --timezone America/Mexico_City --script-id pa-e5ZFBCWaUa4BOWfMgoDXH")
        .await
        .assert_successful();
    let site = Site::by_domain("example.com").await?.expect("the site exists");
    assert_eq!(site.script_id, "e5ZFBCWaUa4BOWfMgoDXH");

    Ok(())
}

#[laravel::test]
async fn it_imports_a_plausible_export(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    app.travel_to("2026-05-03T10:00:00Z".parse::<Timestamp>()?);
    Visitor::new(&app, &site, 1)
        .view_from("/", "https://www.google.com/")
        .await;

    let folder = std::env::temp_dir().join(format!("birdhide-{}", site.script_id));
    fs::create_dir_all(&folder)?;
    let files = [
        (
            "imported_visitors_20260501_20260503.csv",
            "date,visitors,pageviews,bounces,visits,visit_duration\n\
             2026-05-01,10,30,5,12,1200\n2026-05-02,20,40,10,20,2000\n2026-05-03,99,99,99,99,99\n",
        ),
        (
            "imported_sources_20260501_20260503.csv",
            "date,source,referrer,utm_source,utm_medium,utm_campaign,utm_content,utm_term,pageviews,visitors,visits,visit_duration,bounces\n\
             2026-05-01,Google,google.com,,,,,,20,7,8,800,4\n2026-05-01,Direct / None,,,,,,,10,3,4,400,1\n",
        ),
        (
            "imported_pages_20260501_20260503.csv",
            "date,hostname,page,visits,visitors,pageviews,total_scroll_depth,total_scroll_depth_visits,total_time_on_page,total_time_on_page_visits\n\
             2026-05-01,a.test,/,12,10,30,600,12,240,12\n",
        ),
        (
            "imported_custom_events_20260501_20260503.csv",
            "date,name,link_url,path,visitors,events\n2026-05-01,Signup,,,2,3\n",
        ),
    ];
    for (name, content) in files {
        fs::write(folder.join(name), content)?;
    }

    // A second import must not add the same visitors again.
    for _ in 0..2 {
        app.command_args(["import:file", &site.domain, &folder.to_string_lossy()])
            .await
            .assert_successful();
    }
    fs::remove_dir_all(&folder)?;

    let range = json!(["2026-05-01", "2026-05-03"]);
    let body = json!({ "metrics": ["visitors", "visits", "pageviews", "bounce_rate"], "date_range": range });
    assert_eq!(query(&app, &site, body).await?, json!([[31, 33, 71, 48]]));

    let body = json!({ "metrics": ["visitors"], "date_range": range, "dimensions": ["time:day"] });
    assert_eq!(
        query(&app, &site, body).await?,
        json!([["2026-05-01", 10], ["2026-05-02", 20], ["2026-05-03", 1]])
    );

    let body = json!({ "metrics": ["visitors"], "date_range": range, "dimensions": ["visit:source"] });
    assert_eq!(
        query(&app, &site, body).await?,
        json!([["Google", 8], ["Direct / None", 3]])
    );

    let body = json!({
        "metrics": ["visitors", "scroll_depth", "time_on_page"],
        "date_range": range,
        "dimensions": ["event:page"],
    });
    assert_eq!(query(&app, &site, body).await?, json!([["/", 11, 50, 20]]));

    let body = json!({ "metrics": ["visitors", "events"], "date_range": range, "dimensions": ["event:goal"] });
    assert_eq!(query(&app, &site, body).await?, json!([["Signup", 2, 3]]));

    Ok(())
}

#[laravel::test]
async fn the_demo_command_fills_a_site(app: Application) -> laravel::Result<()> {
    app.command("demo").await.assert_successful();
    app.command("demo").await.assert_failed();

    let site = Site::by_domain("demo.example").await?.expect("the site exists");
    let body = json!({ "metrics": ["visits", "pageviews"], "date_range": "all" });
    let totals = query(&app, &site, body).await?;
    assert_eq!(totals[0][0], 9_000);
    assert!(totals[0][1].as_i64() > Some(9_000));

    Ok(())
}

#[laravel::test]
async fn the_server_keeps_seven_daily_backups(app: Application) -> laravel::Result<()> {
    Site::factory().create().await?;
    let folder = std::env::temp_dir().join(format!("birdhide-test-{}", laravel::str::random(8)));
    for _ in 0..9 {
        app::backup::run(&folder).await?;
        app::backup::run(&folder).await?;
        app.travel(1.days());
    }

    let mut files: Vec<_> = std::fs::read_dir(&folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    files.sort();
    assert_eq!(files.len(), 7);
    let header = std::fs::read(&files[0])?;
    assert!(header.starts_with(b"SQLite format 3"));
    std::fs::remove_dir_all(&folder)?;

    Ok(())
}

#[laravel::test]
async fn the_doctor_command_finds_problems(app: Application) -> laravel::Result<()> {
    app.command("doctor").await.assert_failed();
    app.command("user:create --email ana@example.com --password correct-horse")
        .await
        .assert_successful();
    app.command("doctor").await.assert_successful();

    Ok(())
}

#[laravel::test]
async fn a_command_adds_and_deletes_a_site(app: Application) -> laravel::Result<()> {
    app.command("site:add 'not a domain'").await.assert_failed();
    app.command("site:add example.com").await.assert_successful();
    app.command("site:list").await.assert_successful();
    app.command("site:delete example.com --force").await.assert_successful();
    assert!(Site::by_domain("example.com").await?.is_none());
    app.command("key:create agent").await.assert_successful();
    app.command("key:create agent").await.assert_failed();
    app.command("backup /missing/copy.sqlite").await.assert_failed();

    Ok(())
}
