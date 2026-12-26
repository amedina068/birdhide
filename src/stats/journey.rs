//! What the visitors do after an action, or before it.

use std::collections::HashMap;

use laravel::stream::TryStreamExt;
use serde::{Deserialize, Serialize};

use super::funnel::reaches;
use super::query::{Body, Query};
use super::sql::{Source, Sql};
use crate::models::Site;
use crate::models::goal::VISIT_PREFIX;

const MAX_STEPS: usize = 10;
const MAX_ROWS: usize = 10;
/// The longest path of an event has 2,000 bytes.
const MAX_STEP: usize = 2_100;
const MAX_STARS: usize = 10;
/// The actions of one visit that the server reads. A longer visit is not a person.
const MAX_ACTIONS: usize = 1_000;

/// The query gives the period and the filters.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Path {
    pub query: Body,
    /// The actions that follow each other: a page such as `Visit /pricing`, or the name of an event.
    pub steps: Vec<String>,
    /// Read each visit from its end to its start.
    #[serde(default)]
    pub back: bool,
}

impl Path {
    pub fn check(&self) -> Result<(), String> {
        if self.steps.is_empty() || self.steps.len() > MAX_STEPS {
            return Err(format!("A journey must have 1 to {MAX_STEPS} steps."));
        }
        // A guest can send a journey. The server compares each step with each action.
        if self
            .steps
            .iter()
            .any(|step| step.len() > MAX_STEP || step.matches('*').count() > MAX_STARS)
        {
            return Err(format!(
                "A step can have {MAX_STEP} bytes and {MAX_STARS} signs of the type *."
            ));
        }

        Ok(())
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Journey {
    /// The visits with these steps.
    pub visits: usize,
    /// The visits with no other action after the steps.
    pub ends: usize,
    pub next: Vec<Next>,
}

#[derive(Debug, Serialize)]
pub struct Next {
    pub step: String,
    pub visits: usize,
}

/// Each visit counts one time, for the first place where its actions match the steps.
pub async fn run(site: &Site, query: &Query, steps: &[String], back: bool) -> laravel::Result<Journey> {
    let _turn = super::turn().await?;
    let order = if back { " DESC" } else { "" };
    let mut sql = Sql::default();
    sql.push("SELECT visit_id, name, path FROM events WHERE visit_id IN (SELECT e.visit_id FROM events e ")
        .push(super::visits_of(query))
        .push("WHERE e.site_id = ")
        .int(site.id)
        .push(" AND e.at >= ")
        .int(query.range.start)
        .push(" AND e.at < ")
        .int(query.range.end)
        .push(" AND ")
        .goal(&steps[0], false, Source::Events);
    if !query.filters.is_empty() {
        sql.push(" AND ").filters(&query.filters, Source::Events, &query.range);
    }
    sql.push(") ORDER BY visit_id, at").push(order).push(", id").push(order);

    let mut count = Count::new(steps);
    let mut visit = None;
    let mut actions: Vec<(String, String)> = Vec::new();
    let mut rows = sql.cursor()?;
    while let Some(row) = rows.try_next().await? {
        let id: i64 = row.try_get(0)?;
        if visit != Some(id) {
            count.add(&actions);
            actions.clear();
            visit = Some(id);
        }
        let action = (row.try_get(1)?, row.try_get(2)?);
        // A second load of the same page is not a new action.
        if actions.len() < MAX_ACTIONS && actions.last() != Some(&action) {
            actions.push(action);
        }
    }
    count.add(&actions);

    Ok(count.finish())
}

struct Count<'a> {
    steps: &'a [String],
    visits: usize,
    ends: usize,
    next: HashMap<String, usize>,
}

impl<'a> Count<'a> {
    fn new(steps: &'a [String]) -> Self {
        Self {
            steps,
            visits: 0,
            ends: 0,
            next: HashMap::new(),
        }
    }

    fn add(&mut self, actions: &[(String, String)]) {
        let steps = self.steps;
        let start = actions.windows(steps.len()).position(|part| {
            part.iter()
                .zip(steps)
                .all(|((name, path), step)| reaches(step, name, path))
        });
        let Some(start) = start else {
            return;
        };
        self.visits += 1;
        let step = match actions.get(start + steps.len()) {
            Some((name, path)) if name == "pageview" => format!("{VISIT_PREFIX}{path}"),
            Some((name, _)) => name.clone(),
            None => {
                self.ends += 1;
                return;
            }
        };
        *self.next.entry(step).or_default() += 1;
    }

    fn finish(self) -> Journey {
        let mut next: Vec<Next> = self
            .next
            .into_iter()
            .map(|(step, visits)| Next { step, visits })
            .collect();
        next.sort_by(|left, right| right.visits.cmp(&left.visits).then_with(|| left.step.cmp(&right.step)));

        Journey {
            visits: self.visits,
            ends: self.ends,
            next: next.into_iter().take(MAX_ROWS).collect(),
        }
    }
}
