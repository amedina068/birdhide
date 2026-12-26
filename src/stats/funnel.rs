use laravel::stream::TryStreamExt;
use serde::Serialize;

use super::query::Query;
use super::sql::{Source, Sql};
use crate::models::funnel::Kind;
use crate::models::goal::{matches, visited_path};
use crate::models::{Funnel, Site};

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Step {
    pub goal: String,
    pub visitors: usize,
}

/// Count the visitors that reach each step. The range and the filters come from a normal query.
pub async fn run(site: &Site, funnel: &Funnel, query: &Query) -> laravel::Result<Vec<Step>> {
    let _turn = super::turn().await?;
    let steps = &funnel.steps.0;
    let in_range = |sql: &mut Sql| {
        sql.push("FROM events e ")
            .push(super::visits_of(query))
            .push("WHERE e.site_id = ")
            .int(site.id)
            .push(" AND e.at >= ")
            .int(query.range.start)
            .push(" AND e.at < ")
            .int(query.range.end);
        if !query.filters.is_empty() {
            sql.push(" AND ").filters(&query.filters, Source::Events, &query.range);
        }
    };

    let mut sql = Sql::default();
    sql.push("SELECT e.visitor, e.name, e.path ");
    in_range(&mut sql);
    if funnel.kind == Kind::Strict {
        // Another action between two steps matters, so this rule needs all the events of these visitors.
        sql.push(" AND e.visitor IN (SELECT e.visitor ");
        in_range(&mut sql);
        sql.push(" AND ").goal(&steps[0], false, Source::Events).push(")");
    } else {
        sql.push(" AND (");
        for (index, step) in steps.iter().enumerate() {
            if index > 0 {
                sql.push(" OR ");
            }
            sql.goal(step, false, Source::Events);
        }
        sql.push(")");
    }
    sql.push(" ORDER BY e.visitor, e.at, e.id");

    let mut counts = vec![0; steps.len()];
    let mut visitor = None;
    let mut progress = Progress::default();
    // The events of a large site do not fit in the memory.
    let mut rows = sql.cursor()?;
    while let Some(row) = rows.try_next().await? {
        let id: i64 = row.try_get(0)?;
        let (name, path): (String, String) = (row.try_get(1)?, row.try_get(2)?);
        if visitor != Some(id) {
            progress.count(&mut counts);
            progress = Progress::default();
            visitor = Some(id);
        }
        progress.advance(funnel.kind, steps.len(), |step| reaches(&steps[step], &name, &path));
    }
    progress.count(&mut counts);

    Ok(steps
        .iter()
        .zip(counts)
        .map(|(goal, visitors)| Step {
            goal: goal.clone(),
            visitors,
        })
        .collect())
}

/// The steps of one visitor. In a mask, each bit is one step.
#[derive(Default)]
struct Progress {
    reached: u32,
    /// The first step that the visitor can still reach. The strict rule does not use it.
    position: usize,
    /// The mask of the steps that the next event can reach. Only the strict rule uses it.
    next: u32,
}

impl Progress {
    fn advance(&mut self, kind: Kind, steps: usize, reaches: impl Fn(usize) -> bool) {
        let last = match kind {
            Kind::Ordered => steps.min(self.position + 1),
            Kind::Flexible => steps,
            Kind::Strict => return self.advance_strict(steps, reaches),
        };
        if let Some(step) = (self.position..last).find(|step| reaches(*step)) {
            self.reached |= 1 << step;
            self.position = step + 1;
        }
    }

    /// Each event can also start the funnel again.
    fn advance_strict(&mut self, steps: usize, reaches: impl Fn(usize) -> bool) {
        let possible = self.next | 1;
        self.next = 0;
        for step in 0..steps {
            if possible & (1 << step) != 0 && reaches(step) {
                self.reached |= 1 << step;
                self.next |= 1 << (step + 1);
            }
        }
    }

    fn count(&self, counts: &mut [usize]) {
        for (step, count) in counts.iter_mut().enumerate() {
            *count += usize::from(self.reached & (1 << step) != 0);
        }
    }
}

pub(super) fn reaches(goal: &str, name: &str, path: &str) -> bool {
    match visited_path(goal) {
        Some(pattern) => name == "pageview" && matches(pattern, path),
        None => name == goal,
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Progress};

    fn count(kind: Kind, events: &str) -> [usize; 4] {
        let steps = ["a", "b", "a", "c"];
        let mut progress = Progress::default();
        for event in events.split(' ') {
            progress.advance(kind, steps.len(), |step| steps[step] == event);
        }
        let mut counts = [0; 4];
        progress.count(&mut counts);
        counts
    }

    #[test]
    fn each_kind_has_its_own_rule() {
        assert_eq!(count(Kind::Ordered, "a x b x a c"), [1, 1, 1, 1]);
        assert_eq!(count(Kind::Ordered, "b c a"), [1, 0, 0, 0]);
        assert_eq!(count(Kind::Strict, "a x b a c"), [1, 0, 0, 0]);
        // The funnel starts again at the second `a`.
        assert_eq!(count(Kind::Strict, "a b x a b a c"), [1, 1, 1, 1]);
        assert_eq!(count(Kind::Flexible, "b x c"), [0, 1, 0, 1]);
        assert_eq!(count(Kind::Flexible, "c b"), [0, 0, 0, 1]);
    }
}
