//! Reads the history of a Google Analytics 4 property with the Google Analytics Data API.
//!
//! The key of the service account signs one token request. Birdhide does not store the key.

use laravel::http::client;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use super::{Rows, Sums};
use crate::google::ServiceAccount;
use crate::ingest::source;
use crate::models::Site;

const SCOPE: &str = "https://www.googleapis.com/auth/analytics.readonly";
/// The first day that the API accepts.
const FIRST_DAY: &str = "2015-08-14";
const PAGE: usize = 100_000;

/// Events that Google Analytics creates itself.
const AUTOMATIC: &[&str] = &["page_view", "session_start", "first_visit", "user_engagement", "scroll"];

struct Report {
    /// The dimensions after the date.
    dimensions: &'static [&'static str],
    metrics: &'static [&'static str],
    add: fn(&mut Rows, &Line<'_>) -> Result<(), String>,
}

struct Line<'a> {
    day: String,
    dimensions: Vec<&'a str>,
    metrics: Vec<i64>,
}

impl Line<'_> {
    /// Google writes `(not set)`, `(none)` and `(direct)` for an empty value.
    fn text(&self, index: usize) -> String {
        let value = self.dimensions.get(index).copied().unwrap_or_default();
        if value.starts_with('(') && value.ends_with(')') {
            ""
        } else {
            value
        }
        .to_owned()
    }

    fn metric(&self, index: usize) -> i64 {
        self.metrics.get(index).copied().unwrap_or(0)
    }

    /// Add the columns of [`VISITS`].
    fn visits(&self, sums: &mut Sums) {
        sums.visitors += self.metric(0);
        sums.visits += self.metric(1);
        sums.pageviews += self.metric(3);
        self.quality(sums);
    }

    fn quality(&self, sums: &mut Sums) {
        sums.started += self.metric(1);
        sums.bounces += (self.metric(1) - self.metric(2)).max(0);
        sums.duration += self.metric(4);
    }

    fn add(&self, rows: &mut Rows, kind: &'static str, value: &str) -> Result<(), String> {
        rows.add(kind, &self.day, value.to_owned(), |sums| self.visits(sums))
    }
}

const VISITS: &[&str] = &[
    "totalUsers",
    "sessions",
    "engagedSessions",
    "screenPageViews",
    "userEngagementDuration",
];

const REPORTS: &[Report] = &[
    Report {
        dimensions: &[],
        metrics: VISITS,
        add: |rows, line| {
            rows.add("total", &line.day, String::new(), |sums| {
                line.visits(sums);
                sums.events += line.metric(3);
            })
        },
    },
    Report {
        dimensions: &["sessionSource", "sessionMedium", "sessionCampaignName"],
        metrics: VISITS,
        add: |rows, line| {
            let (tag, medium, campaign) = (line.text(0), line.text(1), line.text(2));
            let source = source::resolve((!tag.is_empty()).then_some(tag.as_str()), None, "").source;
            line.add(rows, "channel", source::channel(&source, &medium, &campaign))?;
            line.add(rows, "source", &source)?;
            // Google sets these two mediums itself. They do not come from a UTM tag.
            if !matches!(medium.as_str(), "" | "organic" | "referral") {
                line.add(rows, "utm_source", &tag)?;
                line.add(rows, "utm_medium", &medium)?;
                line.add(rows, "utm_campaign", &campaign)?;
            }
            Ok(())
        },
    },
    Report {
        dimensions: &["pagePath"],
        metrics: &[
            "totalUsers",
            "sessions",
            "screenPageViews",
            "userEngagementDuration",
            "activeUsers",
        ],
        add: |rows, line| {
            rows.add("page", &line.day, line.text(0), |sums| {
                sums.visitors += line.metric(0);
                sums.visits += line.metric(1);
                sums.pageviews += line.metric(2);
                sums.events += line.metric(2);
                sums.engaged += line.metric(3) * 1_000;
                sums.engaged_n += line.metric(4);
            })
        },
    },
    Report {
        dimensions: &["landingPage"],
        metrics: VISITS,
        add: |rows, line| {
            line.add(rows, "entry_page", &line.text(0))?;
            // The bounce rate of a page is the bounce rate of the visits that start on it.
            rows.add("page", &line.day, line.text(0), |sums| line.quality(sums))
        },
    },
    Report {
        dimensions: &["countryId"],
        metrics: VISITS,
        add: |rows, line| line.add(rows, "country", &line.text(0)),
    },
    Report {
        dimensions: &["region"],
        metrics: VISITS,
        add: |rows, line| line.add(rows, "region", &line.text(0)),
    },
    Report {
        dimensions: &["city"],
        metrics: VISITS,
        add: |rows, line| line.add(rows, "city", &line.text(0)),
    },
    Report {
        dimensions: &["deviceCategory"],
        metrics: VISITS,
        add: |rows, line| {
            let device = match line.text(0).as_str() {
                "mobile" => "Mobile",
                "tablet" => "Tablet",
                "desktop" => "Desktop",
                _ => "",
            };
            line.add(rows, "device", device)
        },
    },
    Report {
        dimensions: &["browser"],
        metrics: VISITS,
        add: |rows, line| {
            let name = line.text(0);
            let browser = match name.as_str() {
                "Edge" => "Microsoft Edge",
                "Samsung Internet" => "Samsung Browser",
                "Android Webview" | "Safari (in-app)" => "Mobile App",
                name => name,
            };
            line.add(rows, "browser", browser)
        },
    },
    Report {
        dimensions: &["operatingSystem"],
        metrics: VISITS,
        add: |rows, line| {
            let name = line.text(0);
            let os = match name.as_str() {
                "Macintosh" => "Mac",
                "Linux" => "GNU/Linux",
                name => name,
            };
            line.add(rows, "os", os)
        },
    },
    Report {
        dimensions: &["eventName"],
        metrics: &["totalUsers", "eventCount"],
        add: |rows, line| {
            let name = line.text(0);
            if name.is_empty() || AUTOMATIC.contains(&name.as_str()) {
                return Ok(());
            }
            rows.add("event", &line.day, name, |sums| {
                sums.visitors += line.metric(0);
                sums.events += line.metric(1);
            })
        },
    },
];

pub fn check_property(property: &str) -> Result<(), String> {
    if property.is_empty() || !property.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("The property ID has only digits. Find it in the settings of Google Analytics.".to_owned());
    }

    Ok(())
}

/// Read all reports of a property. The inner error is a message for the user.
pub async fn read(
    site: &Site,
    property: &str,
    account: &ServiceAccount,
    rows: &mut Rows,
) -> laravel::Result<Result<(), String>> {
    if let Err(message) = check_property(property) {
        return Ok(Err(message));
    }
    let now = laravel::now().timestamp();
    let token = match account.token(SCOPE).await? {
        Ok(token) => token,
        Err(message) => return Ok(Err(message)),
    };

    let today = now.to_zoned_datetime(site.tz()).date();
    let last = rows.measured().unwrap_or(today).yesterday()?.to_string();
    for report in REPORTS {
        let mut offset = 0;
        loop {
            let names = |names: &[&str]| -> Vec<Value> { names.iter().map(|name| json!({ "name": name })).collect() };
            let mut dimensions = names(&["date"]);
            dimensions.extend(names(report.dimensions));
            let url = format!("https://analyticsdata.googleapis.com/v1beta/properties/{property}:runReport");
            let response = client::post(url)
                .token(&token)
                .timeout(60.seconds())
                .json(json!({
                    "dateRanges": [{ "startDate": FIRST_DAY, "endDate": last }],
                    "dimensions": dimensions,
                    "metrics": names(report.metrics),
                    "orderBys": [{ "dimension": { "dimensionName": "date" } }],
                    "limit": PAGE.to_string(),
                    "offset": offset.to_string(),
                }))
                .await?;
            let body: Value = response.json().unwrap_or_default();
            if response.failed() {
                let reason = body["error"]["message"].as_str().unwrap_or("no reason");
                return Ok(Err(format!("Google Analytics rejected the query: {reason}")));
            }

            let lines = body["rows"].as_array().map_or(&[][..], Vec::as_slice);
            for line in lines.iter().filter_map(parse) {
                if let Err(message) = (report.add)(rows, &line) {
                    return Ok(Err(message));
                }
            }
            if rows.is_full()
                && let Err(message) = rows.send().await
            {
                return Ok(Err(message));
            }
            offset += lines.len();
            let total = body["rowCount"].as_u64().and_then(|count| usize::try_from(count).ok());
            if lines.is_empty() || offset >= total.unwrap_or(0) {
                break;
            }
        }
    }

    Ok(rows.send().await)
}

/// Returns `None` for a row with no date, for example the row `(other)`.
fn parse(line: &Value) -> Option<Line<'_>> {
    let mut dimensions = line["dimensionValues"]
        .as_array()?
        .iter()
        .map(|value| value["value"].as_str().unwrap_or_default());
    let date = dimensions
        .next()
        .filter(|date| date.len() == 8 && date.bytes().all(|byte| byte.is_ascii_digit()))?;

    Some(Line {
        day: format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..]),
        dimensions: dimensions.collect(),
        metrics: line["metricValues"]
            .as_array()?
            .iter()
            .map(|value| {
                // Durations have decimals.
                let text = value["value"].as_str().unwrap_or_default();
                text.split('.').next().and_then(|whole| whole.parse().ok()).unwrap_or(0)
            })
            .collect(),
    })
}
