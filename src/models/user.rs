use laravel::auth::{Authenticatable, RememberToken};
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use super::Site;

/// What a person can do. An administrator has all sites. The other roles have the sites of `site_users`, or all sites
/// when `all_sites` is true.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Manages the people, the sites and the API keys.
    Admin,
    /// Changes the settings of a site.
    Editor,
    /// Reads the reports of a site.
    Viewer,
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    pub role: Role,
    pub all_sites: bool,
    /// The login provider, and the ID of the person there.
    pub provider: Option<String>,
    #[serde(skip)]
    pub provider_id: Option<String>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.role == Role::Admin
    }

    /// The IDs of the sites that this person can see, or `None` for all sites.
    pub async fn site_ids(&self) -> laravel::Result<Option<Vec<i64>>> {
        if self.is_admin() || self.all_sites {
            return Ok(None);
        }
        let user_id = self.id;
        let ids = db::query!("SELECT site_id FROM site_users WHERE user_id = {user_id}")
            .select_as::<(i64,)>()
            .await?;

        Ok(Some(ids.into_iter().map(|(id,)| id).collect()))
    }

    /// The sites that this person can see, in the order of their domains.
    pub async fn sites(&self) -> laravel::Result<Vec<Site>> {
        let allowed = self.site_ids().await?;
        let mut sites = Site::query().order_by(Site::domain.asc()).get().await?;
        sites.retain(|site| allowed.as_ref().is_none_or(|ids| ids.contains(&site.id)));

        Ok(sites)
    }

    pub async fn has_site(&self, site_id: i64) -> laravel::Result<bool> {
        Ok(self.site_ids().await?.is_none_or(|ids| ids.contains(&site_id)))
    }

    /// Replace the list of sites. An ID that no longer exists is not an error.
    pub async fn set_sites(&self, ids: &[i64]) -> laravel::Result<()> {
        let user_id = self.id;
        let ids = serde_json::to_string(ids)?;
        db::transaction(async |tx| {
            db::query!(tx, "DELETE FROM site_users WHERE user_id = {user_id}")
                .delete()
                .await?;
            db::query!(
                tx,
                "INSERT INTO site_users (site_id, user_id)
                 SELECT id, {user_id} FROM sites WHERE id IN (SELECT value FROM json_each({ids}))"
            )
            .insert()
            .await?;
            Ok(())
        })
        .await
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
            role: Role::Admin,
            all_sites: false,
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn role(self, role: Role) -> Self {
        self.state(move |user, _| user.role(role))
    }
}
