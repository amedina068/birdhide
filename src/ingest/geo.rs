use std::net::IpAddr;
use std::sync::OnceLock;

use laravel::prelude::*;
use maxminddb::{Reader, geoip2};

use crate::config::birdhide::Birdhide;

#[derive(Debug, Default)]
pub struct Location {
    pub country: String,
    pub region: String,
    pub city: String,
}

static READER: OnceLock<Option<Reader<Vec<u8>>>> = OnceLock::new();

pub fn locate(request: &Request, ip: IpAddr) -> Location {
    if let Some(reader) = READER.get_or_init(open) {
        return lookup(reader, ip).unwrap_or_default();
    }

    // Cloudflare describes the address that connected to it. If a site proxies its events through its own server,
    // that address is the server, not the visitor.
    let connecting = request.header("cf-connecting-ip").and_then(|value| value.parse().ok());
    let country = request
        .header("cf-ipcountry")
        .filter(|country| connecting == Some(ip) && country.len() == 2 && !matches!(*country, "XX" | "T1"))
        .unwrap_or_default()
        .to_uppercase();

    Location {
        country,
        ..Location::default()
    }
}

/// Make sure that the file opens.
pub fn check(path: &str) -> Result<(), String> {
    Reader::open_readfile(path).map(drop).map_err(|error| error.to_string())
}

fn open() -> Option<Reader<Vec<u8>>> {
    let path = laravel::config()
        .section::<Birdhide>()
        .geoip_db
        .clone()
        .filter(|path| !path.is_empty())?;

    match Reader::open_readfile(&path) {
        Ok(reader) => Some(reader),
        Err(error) => {
            tracing::error!(path, %error, "Could not open the GEOIP_DB file. Visits have no location.");
            None
        }
    }
}

fn lookup(reader: &Reader<Vec<u8>>, ip: IpAddr) -> Option<Location> {
    let record: geoip2::City<'_> = reader.lookup(ip).ok()?.decode().ok()??;
    let text = |value: Option<&str>| value.unwrap_or_default().to_owned();

    Some(Location {
        country: text(record.country.iso_code),
        region: text(record.subdivisions.first().and_then(|region| region.names.english)),
        city: text(record.city.names.english),
    })
}
