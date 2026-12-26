//! The `smtp` mailer. The framework has only Resend and Amazon SES, and most providers have SMTP.

use std::fmt;
use std::time::Duration;

use laravel::config::Env;
use laravel::mail::{Email, SentMessage, Transport};
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encryption {
    /// TLS from the first byte, usually on port 465.
    Implicit,
    /// The connection stops if the server has no STARTTLS.
    StartTls,
    None,
}

#[derive(Clone)]
pub struct SmtpSettings {
    pub host: String,
    pub port: u16,
    pub credentials: Option<(String, String)>,
    pub encryption: Encryption,
}

impl fmt::Debug for SmtpSettings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SmtpSettings")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("encryption", &self.encryption)
            .finish_non_exhaustive()
    }
}

impl SmtpSettings {
    pub fn from_env(env: &Env) -> Self {
        let text = |name: &str| env.get::<String>(name).filter(|value| !value.trim().is_empty());
        let port = text("MAIL_PORT")
            .and_then(|_| env.get::<u16>("MAIL_PORT"))
            .unwrap_or(587);
        // Each unknown value gets STARTTLS, so a typing error cannot send a password with no encryption.
        let encryption = match text("MAIL_ENCRYPTION").as_deref() {
            Some("none") => Encryption::None,
            Some("ssl") => Encryption::Implicit,
            None if port == 465 => Encryption::Implicit,
            _ => Encryption::StartTls,
        };

        Self {
            host: text("MAIL_HOST").unwrap_or_else(|| "127.0.0.1".to_owned()),
            port,
            credentials: text("MAIL_USERNAME").zip(text("MAIL_PASSWORD")),
            encryption,
        }
    }
}

pub struct SmtpTransport(SmtpSettings);

impl SmtpTransport {
    pub fn new(settings: SmtpSettings) -> Self {
        Self(settings)
    }

    fn connection(&self) -> laravel::Result<AsyncSmtpTransport<Tokio1Executor>> {
        let settings = &self.0;
        let tls = match settings.encryption {
            Encryption::None => Tls::None,
            Encryption::Implicit => Tls::Wrapper(TlsParameters::new(settings.host.clone())?),
            Encryption::StartTls => Tls::Required(TlsParameters::new(settings.host.clone())?),
        };
        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&settings.host)
            .port(settings.port)
            .tls(tls)
            .timeout(Some(COMMAND_TIMEOUT));
        if let Some((username, password)) = settings.credentials.clone() {
            builder = builder.credentials(Credentials::new(username, password));
        }

        Ok(builder.build())
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let recipients = email.to().iter().chain(email.cc()).chain(email.bcc());
        let envelope = Envelope::new(
            Some(email.from().email().parse()?),
            recipients
                .map(|address| address.email().parse())
                .collect::<Result<_, _>>()?,
        )?;
        self.connection()?.send_raw(&envelope, &email.to_mime().await?).await?;

        Ok(SentMessage::new(email.id()))
    }
}
