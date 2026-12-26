//! The events that a site does not count. A person writes the lists in the settings, with one item on each line.

use std::net::IpAddr;

use ipnet::IpNet;

use crate::models::{Site, goal};

pub fn excludes(site: &Site, ip: IpAddr, path: &str) -> bool {
    site.exclude_pages.lines().any(|page| goal::matches(page, path))
        || site
            .exclude_addresses
            .lines()
            .filter_map(network)
            .any(|network| network.contains(&ip))
}

/// The stored form of a list of addresses. The error is the first item that is not an address or a network.
pub fn parse_addresses(text: &str) -> Result<String, String> {
    parse(text, |item| network(item).is_some())
}

/// The stored form of a list of pages. The error is the first item that is not a path.
pub fn parse_pages(text: &str) -> Result<String, String> {
    parse(text, |item| item.starts_with('/') || item.starts_with('*'))
}

fn parse(text: &str, is_valid: impl Fn(&str) -> bool) -> Result<String, String> {
    let items: Vec<&str> = text
        .split(['\n', ','])
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .collect();

    match items.iter().find(|item| !is_valid(item)) {
        Some(wrong) => Err((*wrong).to_owned()),
        None => Ok(items.join("\n")),
    }
}

/// An address is a network with one address.
fn network(text: &str) -> Option<IpNet> {
    text.parse()
        .ok()
        .or_else(|| text.parse::<IpAddr>().ok().map(IpNet::from))
}

#[cfg(test)]
mod tests {
    use super::{parse_addresses, parse_pages};

    #[test]
    fn a_list_has_one_item_on_each_line() {
        assert_eq!(
            parse_addresses(" 203.0.113.5, 2001:db8::/64\n\n"),
            Ok("203.0.113.5\n2001:db8::/64".to_owned())
        );
        assert_eq!(parse_addresses("203.0.113.5\nhome"), Err("home".to_owned()));
        assert_eq!(parse_pages("/admin/*"), Ok("/admin/*".to_owned()));
        assert_eq!(parse_pages("admin"), Err("admin".to_owned()));
    }
}
