use laravel::db;
use laravel::model::model;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

/// The rule for the order of the steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The visitor reaches the steps in order. Other actions can come between two steps.
    Ordered,
    /// The visitor reaches the steps in order, with no other action between two steps.
    Strict,
    /// The visitor can start at any step and miss steps, but does not go back.
    Flexible,
}

#[model]
pub struct Funnel {
    pub id: i64,
    pub site_id: i64,
    pub name: String,
    pub steps: Steps,
    pub kind: Kind,
}

/// Goal names in the order that a visitor reaches them.
#[derive(Clone, Debug, Serialize, Deserialize, db::Json)]
pub struct Steps(pub Vec<String>);
