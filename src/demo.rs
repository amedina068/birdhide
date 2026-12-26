//! Fills a site with random visits, for a first look at the dashboard.

use laravel::db;

use crate::models::Site;

const VISITS: i64 = 9_000;

/// Each list has the frequent values more than one time.
const SOURCES: &str = r#"[["Organic Search","Google"],["Organic Search","Google"],["Organic Search","Google"],["Direct",""],["Direct",""],["Direct",""],["AI Assistants","ChatGPT"],["Organic Social","Hacker News"],["Organic Social","Reddit"],["Organic Search","DuckDuckGo"],["Email","newsletter"]]"#;
const PAGES: &str = r#"["/","/","/","/","/pricing","/pricing","/blog/sqlite-in-production","/blog/sqlite-in-production","/docs","/docs/install","/blog/no-cookies","/about"]"#;
const PLACES: &str = r#"[["US","California","San Francisco"],["US","New York","New York"],["US","Texas","Austin"],["MX","Mexico City","Mexico City"],["MX","Jalisco","Guadalajara"],["DE","Berlin","Berlin"],["GB","England","London"],["ES","Madrid","Madrid"],["IN","Karnataka","Bengaluru"],["BR","São Paulo","São Paulo"]]"#;
const AGENTS: &str = r#"[["Desktop","Chrome","140","Windows","10"],["Desktop","Chrome","140","Mac","15"],["Desktop","Firefox","143","GNU/Linux",""],["Desktop","Safari","18","Mac","15"],["Mobile","Safari","18","iOS","18"],["Mobile","Safari","18","iOS","18"],["Mobile","Chrome","140","Android","15"],["Desktop","Microsoft Edge","140","Windows","10"]]"#;

/// Add the visits of the last 60 days. More visits have a recent date, so the comparison shows growth.
pub async fn fill(site: &Site) -> laravel::Result<()> {
    let (id, domain) = (site.id, &site.domain);
    let now = laravel::now().timestamp().as_second();

    db::transaction(async |tx| {
        let last: i64 = db::query!(tx, "SELECT ifnull(MAX(id), 0) FROM visits")
            .scalar()
            .await?
            .unwrap_or(0);
        db::query!(
            tx,
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {VISITS}),
             picks AS MATERIALIZED (
                SELECT min(abs(random() % 1000), abs(random() % 1000)) / 1000.0 AS age,
                    json_extract({SOURCES}, '$[' || abs(random() % 11) || ']') AS source,
                    json_extract({PLACES}, '$[' || abs(random() % 10) || ']') AS place,
                    json_extract({AGENTS}, '$[' || abs(random() % 8) || ']') AS agent,
                    json_extract({PAGES}, '$[' || abs(random() % 12) || ']') AS page,
                    max(1, abs(random() % 9) - 3) AS views, abs(random() % 86400) AS second, random() AS visitor
                FROM n
             )
             INSERT INTO visits (
                site_id, visitor, started_at, last_at, duration, pageviews, events, bounce, hostname, entry_page,
                exit_page, channel, source, referrer, utm_source, utm_medium, utm_campaign, utm_content, utm_term,
                country, region, city, device, browser, browser_version, os, os_version
             )
             SELECT {id}, visitor, at, at + (views - 1) * 45, (views - 1) * 45, views, views, views = 1, {domain}, page,
                page, source ->> 0, source ->> 1, '', '', '', '', '', '', place ->> 0, place ->> 1, place ->> 2,
                agent ->> 0, agent ->> 1, agent ->> 2, agent ->> 3, agent ->> 4
             FROM (SELECT *, {now} - 60 - CAST(age * 59 AS INTEGER) * 86400 - second AS at FROM picks)
             ORDER BY at"
        )
        .insert()
        .await?;
        db::query!(
            tx,
            "WITH RECURSIVE views(visit_id, visitor, at, path, step, total) AS (
                SELECT id, visitor, started_at, entry_page, 1, pageviews FROM visits WHERE site_id = {id} AND id > {last}
                UNION ALL
                SELECT visit_id, visitor, at + 45, json_extract({PAGES}, '$[' || abs(random() % 12) || ']'), step + 1, total
                FROM views WHERE step < total
             )
             INSERT INTO events (site_id, visit_id, visitor, at, name, hostname, path, scroll, engaged)
             SELECT {id}, visit_id, visitor, at, 'pageview', {domain}, path, 30 + abs(random() % 70),
                5000 + abs(random() % 70000)
             FROM views ORDER BY at"
        )
        .insert()
        .await?;
        db::query!(
            tx,
            "INSERT INTO events (site_id, visit_id, visitor, at, name, hostname, path, props)
             SELECT {id}, visit_id, visitor, at + 20, 'Signup', {domain}, path,
                json_object('plan', CASE abs(random() % 3) WHEN 0 THEN 'team' ELSE 'free' END)
             FROM events WHERE site_id = {id} AND visit_id > {last} AND path = '/pricing' AND abs(random() % 6) = 0"
        )
        .insert()
        .await?;
        db::query!(
            tx,
            "INSERT INTO events (site_id, visit_id, visitor, at, name, hostname, path, revenue, currency)
             SELECT {id}, visit_id, visitor, at + 60, 'Purchase', {domain}, '/pricing',
                CASE abs(random() % 3) WHEN 0 THEN 99000 ELSE 29000 END, 'USD'
             FROM events WHERE site_id = {id} AND visit_id > {last} AND name = 'Signup' AND abs(random() % 4) = 0"
        )
        .insert()
        .await?;
        db::query!(
            tx,
            "UPDATE visits SET exit_page = (
                SELECT path FROM events WHERE visit_id = visits.id AND name = 'pageview' ORDER BY events.id DESC LIMIT 1
             ) WHERE site_id = {id} AND id > {last}"
        )
        .update()
        .await?;
        laravel::Result::Ok(())
    })
    .await
}
