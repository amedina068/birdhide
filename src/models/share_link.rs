use laravel::model::model;

use super::Site;

/// An address that opens the dashboard of one site with no account.
#[model]
pub struct ShareLink {
    pub id: i64,
    pub site_id: i64,
    /// Who uses the link. Only the people of the site see this name.
    pub name: String,
    pub token: String,
}

impl ShareLink {
    pub async fn site(token: &str) -> laravel::Result<Option<Site>> {
        let Some(link) = Self::query().filter(Self::token.eq(token)).first().await? else {
            return Ok(None);
        };

        Site::query().filter(Site::id.eq(link.site_id)).first().await
    }
}
