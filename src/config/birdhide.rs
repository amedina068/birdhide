use laravel::config::Section;

const PRIVATE_NETWORKS: &str = "127.0.0.0/8,::1/128,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,fc00::/7";

#[derive(Debug, Clone, Section)]
pub struct Birdhide {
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

impl Birdhide {
    pub fn proxies(&self) -> Vec<String> {
        self.trusted_proxies
            .as_deref()
            .filter(|list| !list.trim().is_empty())
            .unwrap_or(PRIVATE_NETWORKS)
            .split(',')
            .map(|proxy| proxy.trim().to_owned())
            .collect()
    }
}
