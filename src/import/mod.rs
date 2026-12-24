//! Brings the history of another tool into the `imported` table, as sums for each day.

pub mod files;
pub mod google;
pub mod queue;

use std::collections::BTreeMap;

use laravel::time::civil::Date;
use tokio::sync::mpsc::{Receiver, Sender, channel};

use crate::models::Site;
use crate::stats;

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

const MAX_VALUE: usize = 4_000;
/// The rows that stay in memory before they go to the disk.
const MAX_BUFFER: usize = 20_000;

type Batch = BTreeMap<(&'static str, Date, String), Sums>;

/// Collects sums by report, day and value. Full batches go to a channel, so a large file does not fill the memory.
pub struct Rows {
    /// The first day that the site measured itself. Two sources for one day count each visitor two times.
    measured: Option<Date>,
    sums: Batch,
    skipped: usize,
    /// The bytes of the complete file, and the bytes of its parts that are read. They give the progress.
    size: u64,
    done: u64,
    position: u64,
    sender: Sender<(Batch, i64)>,
}

impl Rows {
    pub async fn new(site: &Site) -> laravel::Result<(Self, Receiver<(Batch, i64)>)> {
        let (sender, receiver) = channel(2);
        let rows = Self {
            measured: stats::first_visit_day(site).await?,
            sums: BTreeMap::new(),
            skipped: 0,
            size: 0,
            done: 0,
            position: 0,
            sender,
        };

        Ok((rows, receiver))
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
            fill(self.sums.entry((kind, day, value)).or_default());
        }

        Ok(())
    }

    fn is_full(&self) -> bool {
        self.sums.len() >= MAX_BUFFER
    }

    fn expect(&mut self, size: u64) {
        self.size = size;
    }

    /// Note the position in the current file, and send the batch if it is full.
    fn read_to(&mut self, position: u64) -> Result<(), String> {
        self.position = position;
        if self.is_full() { self.send_blocking() } else { Ok(()) }
    }

    fn finish_file(&mut self, size: u64) {
        self.done += size;
        self.position = 0;
    }

    fn progress(&self) -> i64 {
        let percent = (self.done + self.position) * 100 / self.size.max(1);
        i64::try_from(percent.min(100)).unwrap_or(100)
    }

    /// Send the batch from a thread that can wait. An error means that the import stopped.
    fn send_blocking(&mut self) -> Result<(), String> {
        let batch = (std::mem::take(&mut self.sums), self.progress());
        self.sender
            .blocking_send(batch)
            .map_err(|_| "The import stopped.".to_owned())
    }

    async fn send(&mut self) -> Result<(), String> {
        let batch = (std::mem::take(&mut self.sums), self.progress());
        self.sender
            .send(batch)
            .await
            .map_err(|_| "The import stopped.".to_owned())
    }
}
