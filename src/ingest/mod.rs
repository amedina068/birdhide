//! Turns one event of the script into rows. A visit is a group of events with no gap longer than 30 minutes.

pub mod agent;
pub mod exclude;
pub mod geo;
pub mod payload;
pub mod source;

use std::collections::HashMap;
use std::hash::Hasher;
use std::net::IpAddr;
use std::sync::Mutex;

use laravel::db::{self, Transaction};
use laravel::prelude::*;
use serde_json::Value;
use siphasher::sip::SipHasher24;

use crate::models::Site;
use payload::Payload;

const VISIT_TIMEOUT: i64 = 30 * 60;
const DAY: i64 = 86_400;
/// The events that one address can send in one minute. Many visitors can share an address.
const MAX_PER_MINUTE: u32 = 1_200;

/// The networks that the server counts separately. The other networks of the same minute share one limit.
const MAX_NETWORKS: usize = 50_000;

/// The current minute, and the number of events of each network in it. It stays in memory only.
static RECENT: Mutex<Option<(i64, HashMap<String, u32>)>> = Mutex::new(None);

/// Count an event. Returns `false` when the network sent too many events in this minute. A network is one IPv4 address
/// or one IPv6 `/64`, because one computer can use each address of a `/64`.
pub fn accepts(network: String) -> bool {
    let minute = laravel::now().timestamp().as_second() / 60;
    let Ok(mut recent) = RECENT.lock() else {
        return true;
    };
    let (_, counts) = match recent.as_mut() {
        Some(current) if current.0 == minute => current,
        _ => recent.insert((minute, HashMap::new())),
    };
    let is_known = counts.len() < MAX_NETWORKS || counts.contains_key(&network);
    let count = counts
        .entry(if is_known { network } else { String::new() })
        .or_default();
    *count += 1;

    *count <= MAX_PER_MINUTE
}

pub enum Outcome {
    Stored,
    /// No site kept the event. The text is for the developer of the site.
    Dropped(&'static str),
}

/// Store one event for each known domain in the payload.
pub async fn record(request: &Request, payload: &Payload) -> laravel::Result<Outcome> {
    let user_agent = request.header("user-agent").unwrap_or_default();
    if agent::is_bot(user_agent) {
        return Ok(Outcome::Dropped("bot"));
    }

    // The framework ignores each address that a trusted proxy did not see. A client can write the other addresses.
    let ip = request.ip();
    let mut outcome = Outcome::Dropped("unknown-site");
    for domain in &payload.domains {
        let Some(site) = Site::by_domain(domain).await? else {
            continue;
        };
        if exclude::excludes(&site, ip, &payload.path) {
            if matches!(outcome, Outcome::Dropped(_)) {
                outcome = Outcome::Dropped("excluded");
            }
            continue;
        }
        let visit = NewVisit::new(request, payload, user_agent, ip);
        let identity = format!("{user_agent}{ip}{}", site.domain);

        let saved = db::transaction(async |tx| save(tx, &site, payload, &visit, &identity).await).await?;
        if saved {
            outcome = Outcome::Stored;
        } else if matches!(outcome, Outcome::Dropped(_)) {
            outcome = Outcome::Dropped("no-visit");
        }
    }

    Ok(outcome)
}

struct NewVisit {
    channel: &'static str,
    source: String,
    referrer: String,
    utm: [String; 5],
    location: geo::Location,
    agent: agent::Agent,
}

impl NewVisit {
    fn new(request: &Request, payload: &Payload, user_agent: &str, ip: IpAddr) -> Self {
        let tag = ["utm_source", "source", "ref"]
            .iter()
            .find_map(|name| payload.query(name));
        let referral = source::resolve(tag.as_deref(), payload.referrer.as_deref(), &payload.hostname);
        let utm = |name: &str| payload.query(name).unwrap_or_default();
        // Ad platforms add a click id to each paid click, also when the link has no `utm_medium`.
        let paid = ["gclid", "msclkid"].iter().any(|name| payload.query(name).is_some());
        let medium = payload
            .query("utm_medium")
            .unwrap_or_else(|| if paid { "cpc" } else { "" }.to_owned());
        let campaign = utm("utm_campaign");

        Self {
            channel: source::channel(&referral.source, &medium, &campaign),
            source: referral.source,
            referrer: referral.referrer,
            utm: [
                tag.clone().unwrap_or_default(),
                medium,
                campaign,
                utm("utm_content"),
                utm("utm_term"),
            ],
            location: geo::locate(request, ip),
            agent: agent::parse(user_agent),
        }
    }
}

#[derive(db::FromRow)]
struct OpenVisit {
    id: i64,
    visitor: i64,
}

/// Laravel starts SQLite transactions with a write lock, so two events of one visitor cannot make two visits.
async fn save(
    tx: &mut Transaction<'_>,
    site: &Site,
    payload: &Payload,
    new: &NewVisit,
    identity: &str,
) -> laravel::Result<bool> {
    let now = laravel::now().timestamp().as_second();
    let site_id = site.id;
    let (visitor, previous) = visitor_ids(tx, now.div_euclid(DAY), identity).await?;

    let since = now - VISIT_TIMEOUT;
    // Without the index name, SQLite reads each visit of the last 30 minutes.
    let open: Option<OpenVisit> = db::query!(
        tx,
        "SELECT id, visitor FROM visits INDEXED BY visits_site_visitor
         WHERE site_id = {site_id} AND visitor IN ({visitor}, {previous}) AND last_at >= {since}
         ORDER BY last_at DESC LIMIT 1"
    )
    .select_one_as()
    .await?;

    if payload.name == "engagement" {
        return match open {
            Some(visit) => engage(tx, visit.id, payload, now).await,
            None => Ok(false),
        };
    }

    let path = &payload.path;
    let hostname = &payload.hostname;
    let pageview = i64::from(payload.name == "pageview");
    let page = if pageview == 1 { path.as_str() } else { "" };

    let (visit_id, visitor) = if let Some(visit) = open {
        let id = visit.id;
        // A second page view, or an interactive custom event, ends the bounce.
        let interactive = i64::from(pageview == 0 && payload.interactive);
        db::query!(
            tx,
            "UPDATE visits SET
                last_at = {now},
                duration = {now} - started_at,
                bounce = CASE WHEN {interactive} = 1 OR pageviews + {pageview} >= 2 THEN 0 ELSE bounce END,
                pageviews = pageviews + {pageview},
                events = events + 1,
                entry_page = CASE WHEN entry_page = '' THEN {page} ELSE entry_page END,
                exit_page = CASE WHEN {pageview} = 1 THEN {page} ELSE exit_page END
             WHERE id = {id}"
        )
        .update()
        .await?;

        (id, visit.visitor)
    } else {
        let bounce = i64::from(pageview == 1 || !payload.interactive);
        let NewVisit {
            channel,
            source,
            referrer,
            utm,
            location,
            agent,
        } = new;
        let channel = *channel;
        let [utm_source, utm_medium, utm_campaign, utm_content, utm_term] = utm;
        let id: i64 = db::query!(
            tx,
            "INSERT INTO visits (
                site_id, visitor, started_at, last_at, pageviews, events, bounce, hostname, entry_page, exit_page,
                channel, source, referrer, utm_source, utm_medium, utm_campaign, utm_content, utm_term,
                country, region, city, device, browser, browser_version, os, os_version
             ) VALUES (
                {site_id}, {visitor}, {now}, {now}, {pageview}, 1, {bounce}, {hostname}, {page}, {page},
                {channel}, {source}, {referrer}, {utm_source}, {utm_medium}, {utm_campaign}, {utm_content}, {utm_term},
                {location.country}, {location.region}, {location.city},
                {agent.device}, {agent.browser}, {agent.browser_version}, {agent.os}, {agent.os_version}
             ) RETURNING id"
        )
        .insert_returning_id()
        .await?
        .ok_or_else(|| laravel::Error::msg("the visit has no id"))?;

        (id, visitor)
    };

    let name = &payload.name;
    let props = (!payload.props.is_empty()).then(|| Value::Object(payload.props.clone()).to_string());
    let (revenue, currency) = payload.revenue.clone().unzip();
    db::query!(
        tx,
        "INSERT INTO events (site_id, visit_id, visitor, at, name, hostname, path, props, revenue, currency)
         VALUES ({site_id}, {visit_id}, {visitor}, {now}, {name}, {hostname}, {path}, {props}, {revenue}, {currency})"
    )
    .insert()
    .await?;

    Ok(true)
}

/// Add reading time and scroll depth to the page view that they belong to.
async fn engage(tx: &mut Transaction<'_>, visit_id: i64, payload: &Payload, now: i64) -> laravel::Result<bool> {
    let (path, engaged, scroll) = (&payload.path, payload.engaged_ms, payload.scroll);

    db::query!(tx, "UPDATE visits SET last_at = {now} WHERE id = {visit_id}")
        .update()
        .await?;
    let updated = db::query!(
        tx,
        "UPDATE events SET
            engaged = engaged + {engaged},
            scroll = CASE WHEN {scroll} IS NULL THEN scroll ELSE max(ifnull(scroll, 0), {scroll}) END
         WHERE id = (
            SELECT id FROM events WHERE visit_id = {visit_id} AND name = 'pageview' AND path = {path}
            ORDER BY id DESC LIMIT 1
         )"
    )
    .update()
    .await?;

    Ok(updated > 0)
}

/// The visitor id with the salt of today, and with the salt of yesterday for a visit that crosses midnight.
/// Older salts are deleted, so nobody can compute an old id again.
async fn visitor_ids(tx: &mut Transaction<'_>, day: i64, identity: &str) -> laravel::Result<(i64, i64)> {
    let stored = db::query!(tx, "SELECT salt FROM salts WHERE day = {day}")
        .scalar::<String>()
        .await?;
    let current = if let Some(salt) = stored {
        salt
    } else {
        let salt = laravel::str::random(16);
        db::query!(tx, "INSERT INTO salts (day, salt) VALUES ({day}, {salt})")
            .insert()
            .await?;
        db::query!(tx, "DELETE FROM salts WHERE day < {day} - 1")
            .delete()
            .await?;
        salt
    };
    let yesterday = db::query!(tx, "SELECT salt FROM salts WHERE day = {day} - 1")
        .scalar::<String>()
        .await?;

    let id = hash(&current, identity);
    Ok((id, yesterday.map_or(id, |salt| hash(&salt, identity))))
}

fn hash(salt: &str, identity: &str) -> i64 {
    let mut key = [0_u8; 16];
    for (slot, byte) in key.iter_mut().zip(salt.bytes()) {
        *slot = byte;
    }
    let mut hasher = SipHasher24::new_with_key(&key);
    hasher.write(identity.as_bytes());

    hasher.finish().cast_signed()
}
