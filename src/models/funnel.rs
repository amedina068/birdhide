use laravel::db;
use laravel::model::model;
use serde::{Deserialize, Serialize};

#[model]
pub struct Funnel {
    pub id: i64,
    pub site_id: i64,
    pub name: String,
    pub steps: Steps,
}

/// Goal names in the order that a visitor reaches them.
#[derive(Clone, Debug, Serialize, Deserialize, db::Json)]
pub struct Steps(pub Vec<String>);
