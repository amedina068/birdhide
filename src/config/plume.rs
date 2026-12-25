use laravel::config::Section;

const PRIVATE_NETWORKS: &str = "127.0.0.0/8 ::1/128 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 fc00::/7";
/// The list of <https://www.cloudflare.com/ips/>. `docker/Caddyfile` has the same list.
const CLOUDFLARE: &str = "173.245.48.0/20 103.21.244.0/22 103.22.200.0/22 103.31.4.0/22 141.101.64.0/18 \
    108.162.192.0/18 190.93.240.0/20 188.114.96.0/20 197.234.240.0/22 198.41.128.0/17 162.158.0.0/15 104.16.0.0/13 \
    104.24.0.0/14 172.64.0.0/13 131.0.72.0/22 2400:cb00::/32 2606:4700::/32 2803:f800::/32 2405:b500::/32 \
    2405:8100::/32 2a06:98c0::/29 2c0f:f248::/32";

#[derive(Debug, Clone, Section)]
pub struct Plume {
    /// The path of a MaxMind-format database.
    #[env("GEOIP_DB")]
    pub geoip_db: Option<String>,

    /// The folder for a daily copy of the database.
    #[env("BACKUP_DIR")]
    pub backup_dir: Option<String>,

    /// The number of daily copies in `BACKUP_DIR`.
    #[env("BACKUP_KEEP")]
    pub backup_keep: Option<usize>,

    /// The folder for uploaded files that wait for their import.
    #[env("IMPORT_DIR")]
    pub import_dir: Option<String>,

    #[env("TRUSTED_PROXIES")]
    pub trusted_proxies: Option<String>,
}

impl Plume {
    pub fn proxies(&self) -> Vec<String> {
        let list = match self.trusted_proxies.as_deref() {
            Some(list) if !list.trim().is_empty() => list.to_owned(),
            _ => format!("{PRIVATE_NETWORKS} {CLOUDFLARE}"),
        };

        list.split([',', ' '])
            .filter(|proxy| !proxy.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::CLOUDFLARE;

    #[test]
    fn caddy_trusts_the_same_networks() {
        let caddy = include_str!("../../docker/Caddyfile");
        let line = caddy
            .lines()
            .find_map(|line| line.trim().strip_prefix("trusted_proxies static "));
        assert_eq!(line, Some(CLOUDFLARE));
    }
}
