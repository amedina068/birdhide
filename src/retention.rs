//! Deletes the old data of the sites that have a limit.

use laravel::time::ToSpan;
use laravel::time::civil::Date;

use crate::models::Site;
use crate::stats;
use crate::stats::range::Range;
use crate::stats::sql::delete_in_steps;

/// The first day that a site keeps, or `None` for no limit. The limit is always the start of a month, because the
/// totals of a month have no days.
pub fn first_kept_day(site: &Site) -> laravel::Result<Option<Date>> {
    if site.keep_months <= 0 {
        return Ok(None);
    }
    let today = laravel::now().timestamp().to_zoned_datetime(site.tz()).date();

    Ok(Some(today.first_of_month().checked_sub(site.keep_months.months())?))
}

pub async fn run_due() -> laravel::Result<()> {
    for site in Site::query().filter(Site::keep_months.gt(0)).get().await? {
        run(&site).await?;
    }

    Ok(())
}

pub async fn run(site: &Site) -> laravel::Result<()> {
    let Some(first) = first_kept_day(site)? else {
        return Ok(());
    };
    if stats::first_day(site).await?.is_none_or(|day| day >= first) {
        return Ok(());
    }
    let start = Range::days(first, first, &site.tz())
        .ok_or_else(|| laravel::Error::msg("the first day is not valid"))?
        .start;
    let month = i64::from(first.year()) * 100 + i64::from(first.month());

    // The visits and the imported totals go last. They show that old data exists, so a stopped deletion continues.
    for (table, key, column, limit) in [
        (
            "daily",
            "site_id, report, day, value",
            "day",
            stats::rollup::epoch_day(first),
        ),
        ("monthly", "site_id, report, month, value", "month", month),
        ("events", "id", "at", start),
    ] {
        delete_in_steps(table, key, |sql| {
            sql.push("site_id = ")
                .int(site.id)
                .push(&format!(" AND {column} < "))
                .int(limit);
        })
        .await?;
    }
    for kind in ["kind <> 'total'", "kind = 'total'"] {
        delete_in_steps("imported", "site_id, kind, day, value", |sql| {
            sql.push(&format!("{kind} AND site_id = "))
                .int(site.id)
                .push(" AND day < ")
                .text(first.to_string());
        })
        .await?;
    }

    delete_in_steps("visits", "id", |sql| {
        sql.push("site_id = ")
            .int(site.id)
            .push(" AND started_at < ")
            .int(start);
    })
    .await
}
