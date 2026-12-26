use laravel::model::{create, model};
use laravel::time::civil::Date;

use super::Site;

/// A text for one day of the chart, for example the launch of a product.
#[model]
pub struct Note {
    pub id: i64,
    pub site_id: i64,
    /// A local day of the site, for example `2026-05-31`.
    pub day: String,
    pub text: String,
}

/// The characters of a text.
pub const MAX_TEXT: usize = 200;

impl Note {
    /// The inner error is a message for the person.
    pub async fn add(site: &Site, day: &str, text: &str) -> laravel::Result<Result<Self, &'static str>> {
        let Ok(day) = day.parse::<Date>() else {
            return Ok(Err("Enter a day, for example 2026-05-31."));
        };
        let day = day.to_string();
        let note = create!(Note {
            site_id: site.id,
            day,
            text: text.trim()
        })
        .await?;

        Ok(Ok(note))
    }

    pub async fn of(site: &Site) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::site_id.eq(site.id))
            .order_by(Self::day.desc())
            .limit(500)
            .get()
            .await
    }
}
