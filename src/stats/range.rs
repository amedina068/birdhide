use laravel::time::civil::{Date, DateTime};
use laravel::time::{Timestamp, ToSpan, tz::TimeZone};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Minute,
    Hour,
    Day,
    Week,
    Month,
}

impl Unit {
    /// The shortest length of one interval.
    pub fn seconds(self) -> i64 {
        match self {
            Self::Minute => 60,
            Self::Hour => 3_600,
            Self::Day => 86_400,
            Self::Week => 7 * 86_400,
            Self::Month => 28 * 86_400,
        }
    }
}

/// A half-open time range, `start..end`, in Unix seconds.
#[derive(Clone, Debug)]
pub struct Range {
    pub start: i64,
    pub end: i64,
    pub first: Date,
    pub last: Date,
    /// Imported rows have a day but no time, so a range that does not use full days cannot include them.
    pub full_days: bool,
    pub tz: TimeZone,
}

impl Range {
    /// Accepts a named period, a number of days or months, one day, or a list with the first and the last day.
    /// `earliest` is the first day with data. The period `all` starts there.
    pub fn parse(value: &Value, tz: &TimeZone, now: Timestamp, earliest: Option<Date>) -> Result<Self, String> {
        let today = now.to_zoned_datetime(tz.clone()).date();
        let invalid = || {
            format!(
                "The period {value} is not valid. Use for example \"today\", \"28d\", \"12mo\" or [\"2026-01-01\", \"2026-01-31\"]."
            )
        };
        let back = |days: i64| today.checked_sub(days.days()).map_err(|_| invalid());

        let (first, last) = match value {
            Value::String(period) => match period.as_str() {
                "realtime" => return Self::trailing(now, 30 * 60, tz),
                "24h" => return Self::trailing(now, 86_400, tz),
                "today" => (today, today),
                "yesterday" => (back(1)?, back(1)?),
                "month" => (today.first_of_month(), today),
                "last_month" => {
                    let last = today.first_of_month().yesterday().map_err(|_| invalid())?;
                    (last.first_of_month(), last)
                }
                "year" => (today.first_of_year(), today),
                "all" => (earliest.unwrap_or(today).min(today), today),
                period => {
                    // A span with a larger number stops the request with a panic.
                    let count = |suffix: &str| -> Option<i64> {
                        let count = period.strip_suffix(suffix)?.parse().ok()?;
                        (0..=100_000).contains(&count).then_some(count)
                    };
                    if let Some(months) = count("mo") {
                        let month = today.first_of_month();
                        let first = month.checked_sub(months.months()).map_err(|_| invalid())?;
                        (first, month.yesterday().map_err(|_| invalid())?)
                    } else if let Some(days) = count("d") {
                        (back(days)?, back(1)?)
                    } else {
                        (
                            period.parse().map_err(|_| invalid())?,
                            period.parse().map_err(|_| invalid())?,
                        )
                    }
                }
            },
            Value::Array(bounds) => {
                let [Value::String(from), Value::String(to)] = bounds.as_slice() else {
                    return Err(invalid());
                };
                if from.contains('T') {
                    let start: Timestamp = from.parse().map_err(|_| invalid())?;
                    let end: Timestamp = to.parse().map_err(|_| invalid())?;
                    return Self::between(start.as_second(), end.as_second() + 1, tz).ok_or_else(invalid);
                }
                (from.parse().map_err(|_| invalid())?, to.parse().map_err(|_| invalid())?)
            }
            _ => return Err(invalid()),
        };

        Self::days(first, last, tz).ok_or_else(invalid)
    }

    pub fn days(first: Date, last: Date, tz: &TimeZone) -> Option<Self> {
        let midnight = |date: Date| Some(date.to_zoned_datetime(tz.clone()).ok()?.timestamp().as_second());

        (first <= last).then_some(Self {
            start: midnight(first)?,
            end: midnight(last.tomorrow().ok()?)?,
            first,
            last,
            full_days: true,
            tz: tz.clone(),
        })
    }

    fn trailing(now: Timestamp, seconds: i64, tz: &TimeZone) -> Result<Self, String> {
        let end = now.as_second() + 1;
        Self::between(end - seconds, end, tz).ok_or_else(|| "The period is not valid.".to_owned())
    }

    fn between(start: i64, end: i64, tz: &TimeZone) -> Option<Self> {
        (start < end).then_some(Self {
            start,
            end,
            first: local(start, tz)?.date(),
            last: local(end - 1, tz)?.date(),
            full_days: false,
            tz: tz.clone(),
        })
    }

    /// The range to compare with: the same length just before this range, or the same days one year before.
    pub fn compared(&self, mode: &str) -> Result<Self, String> {
        let error = || "This range has no comparison range.".to_owned();
        let days = i64::from((self.last - self.first).get_days()) + 1;
        match mode {
            "previous_period" if self.full_days => {
                let last = self.first.yesterday().map_err(|_| error())?;
                let first = self.first.checked_sub(days.days()).map_err(|_| error())?;
                Self::days(first, last, &self.tz).ok_or_else(error)
            }
            "previous_period" => {
                Self::between(self.start - (self.end - self.start), self.start, &self.tz).ok_or_else(error)
            }
            "year_over_year" => {
                let first = self.first.checked_sub(1.year()).map_err(|_| error())?;
                let last = first.checked_add((days - 1).days()).map_err(|_| error())?;
                Self::days(first, last, &self.tz).ok_or_else(error)
            }
            _ => Err(format!("The comparison {mode} is not valid.")),
        }
    }

    /// Today is not complete, so its comparison stops at the same time of the day. In a long range, one part of a day
    /// has almost no effect, and full days can use the daily totals.
    pub fn until_same_time(self, current: &Self, now: Timestamp) -> Self {
        let elapsed = now.as_second() + 1 - current.start;
        let days = (current.last - current.first).get_days();
        if !current.full_days || days >= 7 || now.as_second() >= current.end {
            return self;
        }

        Self::between(self.start, (self.start + elapsed).min(self.end), &self.tz).unwrap_or(self)
    }

    pub fn default_unit(&self) -> Unit {
        match (self.last - self.first).get_days() {
            _ if self.end - self.start <= 3_600 => Unit::Minute,
            0 | 1 => Unit::Hour,
            2..=92 => Unit::Day,
            _ => Unit::Month,
        }
    }

    /// The offset of local time from UTC, as a SQL expression. It has one branch for each clock change in the range.
    fn offset_sql(&self, column: &str) -> String {
        let offset =
            |second: i64| Timestamp::from_second(second).map_or(0, |at| i64::from(self.tz.to_offset(at).seconds()));
        let mut sql = String::new();
        let mut current = offset(self.start);
        let start = Timestamp::from_second(self.start).unwrap_or(Timestamp::MIN);
        for transition in self.tz.following(start) {
            let at = transition.timestamp().as_second();
            if at >= self.end {
                break;
            }
            if at > self.start {
                sql.push_str(&format!("WHEN {column} < {at} THEN {current} "));
            }
            current = offset(at);
        }

        if sql.is_empty() {
            current.to_string()
        } else {
            format!("CASE {sql}ELSE {current} END")
        }
    }

    /// The local time bucket of a column, as an integer. [`Range::label`] turns it into text.
    pub fn bucket_sql(&self, unit: Unit, column: &str) -> String {
        let local = format!("({column} + {})", self.offset_sql(column));
        match unit {
            Unit::Minute => format!("{local} / 60"),
            Unit::Hour => format!("{local} / 3600"),
            Unit::Day => format!("{local} / 86400"),
            // 1970-01-01 was a Thursday, and weeks start on Monday.
            Unit::Week => format!("({local} / 86400 + 3) / 7"),
            Unit::Month => format!("CAST(strftime('%Y%m', {local}, 'unixepoch') AS INTEGER)"),
        }
    }

    pub fn label(&self, unit: Unit, bucket: i64) -> String {
        let at = |second: i64| local(second, &TimeZone::UTC).unwrap_or_default();
        match unit {
            Unit::Minute => time_label(at(bucket * 60)),
            Unit::Hour => time_label(at(bucket * 3_600)),
            Unit::Day => at(bucket * 86_400).date().to_string(),
            Unit::Week => self.week_label(at((bucket * 7 - 3) * 86_400).date()),
            Unit::Month => format!("{:04}-{:02}-01", bucket / 100, bucket % 100),
        }
    }

    /// The label of the bucket that holds a local day.
    pub fn day_label(&self, unit: Unit, day: Date) -> String {
        match unit {
            Unit::Week => {
                let monday = day.checked_sub(i64::from(day.weekday().to_monday_zero_offset()).days());
                self.week_label(monday.unwrap_or(day))
            }
            Unit::Month => day.first_of_month().to_string(),
            _ => day.to_string(),
        }
    }

    /// The first week of a range can start before the range. Its label is then the first day of the range.
    fn week_label(&self, monday: Date) -> String {
        monday.max(self.first).to_string()
    }

    pub fn labels(&self, unit: Unit) -> Vec<String> {
        let mut labels = Vec::new();
        match unit {
            Unit::Minute | Unit::Hour => {
                let step = if unit == Unit::Hour { 1.hour() } else { 1.minute() };
                let Some((mut at, end)) = local(self.start, &self.tz).zip(local(self.end - 1, &self.tz)) else {
                    return labels;
                };
                at = if unit == Unit::Hour {
                    at.date().at(at.hour(), 0, 0, 0)
                } else {
                    at.date().at(at.hour(), at.minute(), 0, 0)
                };
                while at <= end {
                    labels.push(time_label(at));
                    let Ok(next) = at.checked_add(step) else { break };
                    at = next;
                }
            }
            Unit::Day | Unit::Week | Unit::Month => {
                let mut day = self.first;
                while day <= self.last {
                    let label = self.day_label(unit, day);
                    if labels.last() != Some(&label) {
                        labels.push(label);
                    }
                    let Ok(next) = day.tomorrow() else { break };
                    day = next;
                }
            }
        }

        labels
    }
}

fn local(second: i64, tz: &TimeZone) -> Option<DateTime> {
    Some(
        Timestamp::from_second(second)
            .ok()?
            .to_zoned_datetime(tz.clone())
            .datetime(),
    )
}

fn time_label(at: DateTime) -> String {
    at.strftime("%Y-%m-%d %H:%M:%S").to_string()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn range(value: Value, tz: &str) -> Range {
        let now = "2026-03-15T18:30:00Z".parse().unwrap();
        Range::parse(&value, &TimeZone::get(tz).unwrap(), now, None).unwrap()
    }

    fn days(range: &Range) -> (String, String) {
        (range.first.to_string(), range.last.to_string())
    }

    #[test]
    fn relative_ranges_use_full_periods() {
        let cases = [
            ("7d", "2026-03-08", "2026-03-14"),
            ("today", "2026-03-15", "2026-03-15"),
            ("month", "2026-03-01", "2026-03-15"),
            ("last_month", "2026-02-01", "2026-02-28"),
            ("12mo", "2025-03-01", "2026-02-28"),
        ];
        for (period, first, last) in cases {
            assert_eq!(
                days(&range(json!(period), "UTC")),
                (first.to_owned(), last.to_owned()),
                "{period}"
            );
        }
    }

    #[test]
    fn a_day_with_a_clock_change_has_23_hours() {
        let range = range(json!(["2026-03-08", "2026-03-08"]), "America/New_York");
        assert_eq!(range.end - range.start, 23 * 3_600);
        assert!(range.bucket_sql(Unit::Day, "at").contains("CASE WHEN at <"));
    }

    #[test]
    fn the_previous_period_has_the_same_length() {
        let previous = range(json!("7d"), "UTC").compared("previous_period").unwrap();
        assert_eq!(days(&previous), ("2026-03-01".to_owned(), "2026-03-07".to_owned()));
    }

    #[test]
    fn a_day_that_is_not_complete_compares_with_the_same_hours() {
        let now: Timestamp = "2026-03-15T10:00:00Z".parse().unwrap();
        let hours = |period: &str| {
            let current = Range::parse(&json!(period), &TimeZone::UTC, now, None).unwrap();
            let before = current
                .compared("previous_period")
                .unwrap()
                .until_same_time(&current, now);
            (before.end - before.start) / 3_600
        };
        assert_eq!(hours("today"), 10);
        assert_eq!(hours("yesterday"), 24);
        assert_eq!(hours("month"), 15 * 24);
    }

    #[test]
    fn the_first_week_starts_with_the_range() {
        let range = range(json!(["2026-03-04", "2026-03-15"]), "UTC");
        assert_eq!(range.labels(Unit::Week), ["2026-03-04", "2026-03-09"]);
        assert_eq!(range.labels(Unit::Month), ["2026-03-01"]);
    }

    #[test]
    fn it_rejects_bad_ranges() {
        let now = Timestamp::UNIX_EPOCH;
        for value in [
            json!("nope"),
            json!(["2026-02-02", "2026-02-01"]),
            json!([1, 2]),
            json!(null),
        ] {
            assert!(Range::parse(&value, &TimeZone::UTC, now, None).is_err(), "{value}");
        }
    }
}
