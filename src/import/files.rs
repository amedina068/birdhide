//! Reads the ZIP file or the CSV files of a Plausible export, or the CSV file of a Plume export.
//!
//! Plausible exports one file for each report, with sums for each day. It does not export single visits. Regions and
//! cities have only numeric or ISO codes in the export, so this import reads only countries.

use std::cell::Cell;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::rc::Rc;

use super::{Rows, Sums};
use crate::export;
use crate::ingest::source;

/// A ZIP file can expand to much more than its own size. This is the limit for all its files together.
const MAX_SIZE: u64 = 32 * 1024 * 1024 * 1024;

/// The CSV reader keeps one record in memory. A small ZIP file can have a record of many gigabytes.
const MAX_RECORD: u64 = 1024 * 1024;
/// A larger number is an error of the file, and the sums of SQLite cannot hold many of them.
const MAX_NUMBER: i64 = 100_000_000_000_000;

/// Stops when the CSV reader asks for more than [`MAX_RECORD`] bytes without a complete record.
struct Limited<R> {
    input: R,
    read: Rc<Cell<u64>>,
}

impl<R: Read> Read for Limited<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.read.get() > MAX_RECORD {
            return Err(std::io::Error::other("one row has more than 1 MB"));
        }
        let size = self.input.read(buffer)?;
        self.read.set(self.read.get() + size as u64);

        Ok(size)
    }
}

/// Read a ZIP file, a CSV file or a folder with CSV files. The error is a message for the user.
pub fn read(path: &Path, name: &str, rows: &mut Rows) -> Result<(), String> {
    let failed = |error: &dyn std::fmt::Display| format!("Could not read {name}: {error}.");
    let mut files = 0;

    if path.is_dir() {
        for entry in std::fs::read_dir(path).map_err(|error| failed(&error))? {
            let entry = entry.map_err(|error| failed(&error))?;
            let file = File::open(entry.path()).map_err(|error| failed(&error))?;
            files += usize::from(read_csv(&entry.file_name().to_string_lossy(), file, rows)?);
        }
    } else {
        let file = File::open(path).map_err(|error| failed(&error))?;
        if name.to_lowercase().ends_with(".zip") {
            let mut archive = zip::ZipArchive::new(file).map_err(|error| failed(&error))?;
            let mut size = 0;
            for index in 0..archive.len() {
                size += archive.by_index_raw(index).map_err(|error| failed(&error))?.size();
            }
            if size > MAX_SIZE {
                return Err(format!("The files in {name} have more than 32 GB."));
            }
            rows.expect(size);
            for index in 0..archive.len() {
                let entry = archive.by_index(index).map_err(|error| failed(&error))?;
                let limit = entry.size();
                let name = entry.name().map_err(|error| failed(&error))?;
                let name = name.rsplit('/').next().unwrap_or_default().to_owned();
                files += usize::from(read_csv(&name, entry.take(limit), rows)?);
                rows.finish_file(limit);
            }
        } else {
            rows.expect(file.metadata().map_or(0, |file| file.len()));
            files += usize::from(read_csv(name, file, rows)?);
        }
    }

    if files == 0 {
        return Err("Found no report. Use the ZIP file of Plausible or the CSV file of Plume.".to_owned());
    }
    rows.send_blocking()
}

/// Returns `false` for a file that is not a report.
fn read_csv(name: &str, input: impl Read, rows: &mut Rows) -> Result<bool, String> {
    if !name.to_lowercase().ends_with(".csv") {
        return Ok(false);
    }
    let read = Rc::new(Cell::new(0));
    let mut reader = csv::Reader::from_reader(Limited {
        input,
        read: Rc::clone(&read),
    });
    let headers = reader
        .headers()
        .map_err(|error| format!("The file {name} is not valid: {error}."))?;
    if headers == export::HEADER.as_slice() {
        let mut records = reader.records();
        while let Some(record) = records.next() {
            read.set(0);
            rows.read_to(records.reader().position().byte())?;
            let record = record.map_err(|error| format!("The file {name} is not valid: {error}."))?;
            let kind = export::kinds()
                .find(|kind| *kind == &record[0])
                .ok_or_else(|| format!("The file {name} has an unknown report: {}.", &record[0]))?;
            let mut sums = [0; 11];
            for (sum, text) in sums.iter_mut().zip(record.iter().skip(3)) {
                *sum = text
                    .parse()
                    .ok()
                    .filter(|number| (0..=MAX_NUMBER).contains(number))
                    .ok_or_else(|| format!("The file {name} has a wrong number: {text:?}."))?;
            }
            rows.add(kind, &record[1], export::unescape(&record[2]), |row| {
                *row = Sums::from(sums)
            })?;
        }
        return Ok(true);
    }

    let Some(report) = name.strip_prefix("imported_") else {
        return Ok(false);
    };
    let report = report
        .trim_end_matches(".csv")
        .trim_end_matches(|char: char| char.is_ascii_digit() || char == '_');
    read_plausible(report, name, reader, &read, rows)
}

/// The automatic events of Plausible get the names that the script of Plume uses, so old and new days share one goal.
fn event_name(name: String) -> String {
    match name.as_str() {
        "Outbound Link: Click" => "Outbound link".to_owned(),
        "File Download" => "File download".to_owned(),
        "Form: Submission" => "Form submission".to_owned(),
        _ => name,
    }
}

fn read_plausible(
    report: &str,
    name: &str,
    mut reader: csv::Reader<impl Read>,
    read: &Cell<u64>,
    rows: &mut Rows,
) -> Result<bool, String> {
    let known = [
        "visitors",
        "sources",
        "pages",
        "entry_pages",
        "exit_pages",
        "custom_events",
        "locations",
        "devices",
        "browsers",
        "operating_systems",
    ];
    if !known.contains(&report) {
        return Ok(false);
    }

    let mut records = reader.deserialize::<HashMap<String, String>>();
    while let Some(record) = records.next() {
        read.set(0);
        rows.read_to(records.reader().position().byte())?;
        let record = record.map_err(|error| format!("The file {name} is not valid: {error}."))?;
        let text = |name: &str| record.get(name).cloned().unwrap_or_default();
        let number = |name: &str| {
            record
                .get(name)
                .and_then(|value| value.parse::<i64>().ok())
                .map_or(0, |number| number.clamp(0, MAX_NUMBER / 1_000))
        };
        let day = text("date");
        let mut result = Ok(());
        let mut add = |kind: &'static str, value: String, fill: &dyn Fn(&mut Sums)| {
            if let Err(message) = rows.add(kind, &day, value, fill) {
                result = Err(format!("The file {name} is not valid. {message}"));
            }
        };
        let visits = |sums: &mut Sums| {
            sums.visitors += number("visitors");
            sums.visits += number("visits");
            sums.pageviews += number("pageviews");
            sums.started += number("visits");
            sums.bounces += number("bounces");
            sums.duration += number("visit_duration");
        };

        match report {
            "visitors" => add("total", String::new(), &|sums| {
                visits(sums);
                sums.events += number("pageviews");
            }),
            "sources" => {
                let name = match text("source").as_str() {
                    "Direct / None" => String::new(),
                    name => name.to_owned(),
                };
                let channel = source::channel(&name, &text("utm_medium"), &text("utm_campaign"));
                add("channel", channel.to_owned(), &visits);
                add("source", name, &visits);
                for kind in [
                    "referrer",
                    "utm_source",
                    "utm_medium",
                    "utm_campaign",
                    "utm_content",
                    "utm_term",
                ] {
                    add(kind, text(kind), &visits);
                }
            }
            "pages" => add("page", text("page"), &|sums| {
                sums.visitors += number("visitors");
                sums.visits += number("visits");
                sums.pageviews += number("pageviews");
                sums.events += number("pageviews");
                sums.scroll_sum += number("total_scroll_depth");
                sums.scroll_n += number("total_scroll_depth_visits");
                sums.engaged += number("total_time_on_page") * 1_000;
                sums.engaged_n += number("total_time_on_page_visits");
            }),
            "entry_pages" => {
                add("entry_page", text("entry_page"), &|sums| {
                    visits(sums);
                    sums.visits += number("entrances");
                    sums.started += number("entrances");
                });
                // The bounce rate of a page is the bounce rate of the visits that start on it.
                add("page", text("entry_page"), &|sums| {
                    sums.started += number("entrances");
                    sums.bounces += number("bounces");
                    sums.duration += number("visit_duration");
                });
            }
            "exit_pages" => add("exit_page", text("exit_page"), &|sums| {
                visits(sums);
                sums.visits += number("exits");
                sums.started += number("exits");
            }),
            "custom_events" => add("event", event_name(text("name")), &|sums| {
                sums.visitors += number("visitors");
                sums.events += number("events");
            }),
            "locations" => add("country", text("country"), &visits),
            "devices" => add("device", text("device"), &visits),
            "browsers" => add("browser", text("browser"), &visits),
            _ => add("os", text("operating_system"), &visits),
        }
        result?;
    }

    Ok(true)
}
