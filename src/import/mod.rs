//! Brings the history of another tool into the `imported` table, as sums for each day.

pub mod files;
pub mod google;

use std::collections::{BTreeMap, BTreeSet};

use laravel::db;
use laravel::time::civil::Date;
use serde_json::json;

use crate::models::Site;

#[derive(Debug, Default)]
pub struct Summary {
    pub days: usize,
    pub visitors: i64,
    pub skipped: usize,
}

impl Summary {
    pub fn message(&self) -> String {
        let mut text = format!("Imported {} days and {} visitors.", self.days, self.visitors);
        if self.skipped > 0 {
            text.push_str(" Skipped the days that the site already measured itself.");
        }

        text
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sums {
    pub visitors: i64,
    pub visits: i64,
    pub pageviews: i64,
    pub events: i64,
    pub started: i64,
    pub bounces: i64,
    pub duration: i64,
    pub scroll_sum: i64,
    pub scroll_n: i64,
    pub engaged: i64,
    pub engaged_n: i64,
}

impl Sums {
    /// The order of the columns in `imported` and in an export.
    pub fn to_array(self) -> [i64; 11] {
        [
            self.visitors,
            self.visits,
            self.pageviews,
            self.events,
            self.started,
            self.bounces,
            self.duration,
            self.scroll_sum,
            self.scroll_n,
            self.engaged,
            self.engaged_n,
        ]
    }
}

impl From<[i64; 11]> for Sums {
    fn from(sums: [i64; 11]) -> Self {
        let [
            visitors,
            visits,
            pageviews,
            events,
            started,
            bounces,
            duration,
            scroll_sum,
            scroll_n,
            engaged,
            engaged_n,
        ] = sums;

        Self {
            visitors,
            visits,
            pageviews,
            events,
            started,
            bounces,
            duration,
            scroll_sum,
            scroll_n,
            engaged,
            engaged_n,
        }
    }
}

/// The limits of one import. They protect the memory of the server.
const MAX_ROWS: usize = 3_000_000;
const MAX_VALUE: usize = 4_000;

/// Sums by report, day and value.
pub struct Rows {
    /// The first day that the site measured itself. Two sources for one day count each visitor two times.
    measured: Option<Date>,
    sums: BTreeMap<(&'static str, Date, String), Sums>,
    skipped: usize,
}

impl Rows {
    pub async fn new(site: &Site) -> laravel::Result<Self> {
        let site_id = site.id;
        let first = db::query!("SELECT started_at FROM visits WHERE site_id = {site_id} ORDER BY started_at LIMIT 1")
            .scalar::<i64>()
            .await?;

        Ok(Self {
            measured: first
                .and_then(|second| laravel::time::Timestamp::from_second(second).ok())
                .map(|at| at.to_zoned_datetime(site.tz()).date()),
            sums: BTreeMap::new(),
            skipped: 0,
        })
    }

    pub fn measured(&self) -> Option<Date> {
        self.measured
    }

    pub fn add(
        &mut self,
        kind: &'static str,
        day: &str,
        value: String,
        fill: impl FnOnce(&mut Sums),
    ) -> Result<(), String> {
        let day: Date = day.parse().map_err(|_| format!("The date {day:?} is not valid."))?;
        if self.measured.is_some_and(|measured| day >= measured) {
            self.skipped += 1;
        } else {
            if value.len() > MAX_VALUE {
                return Err("One value has more than 4000 bytes.".to_owned());
            }
            if self.sums.len() >= MAX_ROWS {
                return Err("The file has more than 3 million rows. Import a shorter period.".to_owned());
            }
            fill(self.sums.entry((kind, day, value)).or_default());
        }

        Ok(())
    }

    /// Save the rows. For each day of this import, they replace the rows of an older import.
    pub async fn save(self, site: &Site) -> laravel::Result<Summary> {
        const CHUNK: usize = 2_000;

        let site_id = site.id;
        let totals = self.sums.iter().filter(|((kind, ..), _)| *kind == "total");
        let summary = Summary {
            days: totals.clone().count(),
            visitors: totals.map(|(_, sums)| sums.visitors).sum(),
            skipped: self.skipped,
        };
        let days: BTreeSet<String> = self.sums.keys().map(|(_, day, _)| day.to_string()).collect();
        let days = json!(days).to_string();
        let rows: Vec<_> = self
            .sums
            .iter()
            .map(|((kind, day, value), sums)| json!([kind, day.to_string(), value, sums.to_array()]))
            .collect();
        let chunks: Vec<String> = rows.chunks(CHUNK).map(|chunk| json!(chunk).to_string()).collect();

        db::transaction(async |tx| {
            db::query!(
                tx,
                "DELETE FROM imported WHERE site_id = {site_id} AND day IN (SELECT value FROM json_each({days}))"
            )
            .delete()
            .await?;
            for chunk in &chunks {
                db::query!(
                    tx,
                    "INSERT INTO imported (
                        site_id, kind, day, value, visitors, visits, pageviews, events, started, bounces, duration,
                        scroll_sum, scroll_n, engaged, engaged_n
                     )
                     SELECT {site_id}, value ->> 0, value ->> 1, value ->> 2,
                        value ->> '$[3][0]', value ->> '$[3][1]', value ->> '$[3][2]', value ->> '$[3][3]',
                        value ->> '$[3][4]', value ->> '$[3][5]', value ->> '$[3][6]', value ->> '$[3][7]',
                        value ->> '$[3][8]', value ->> '$[3][9]', value ->> '$[3][10]'
                     FROM json_each({chunk})"
                )
                .insert()
                .await?;
            }
            laravel::Result::Ok(())
        })
        .await?;

        Ok(summary)
    }
}
