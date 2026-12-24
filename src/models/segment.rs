use laravel::db;
use laravel::model::model;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A saved set of filters.
#[model]
pub struct Segment {
    pub id: i64,
    pub site_id: i64,
    pub name: String,
    pub filters: Filters,
}

/// Filters in the format of the Stats API.
#[derive(Clone, Debug, Serialize, Deserialize, db::Json)]
pub struct Filters(pub Vec<Value>);
