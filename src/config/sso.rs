use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sso {
    /// The address of the provider, for example `https://login.example.com`. Plume reads the other addresses from its
    /// OpenID Connect discovery document.
    #[env("OIDC_URL")]
    pub oidc_url: Option<String>,

    /// The name on the login button.
    #[env("OIDC_NAME", default = "SSO")]
    pub oidc_name: String,

    /// The email domains whose people get an account at their first login.
    #[env("SSO_DOMAINS")]
    pub domains: Option<String>,

    /// Only an administrator can use a password.
    #[env("SSO_ONLY", default = false)]
    pub only: bool,
}
