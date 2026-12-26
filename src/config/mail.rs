use laravel::config::mail::{Mail, MailerConfig};
use laravel::config::{self, Env};

use crate::smtp::SmtpSettings;

#[config::section]
fn mail(env: &Env) -> Mail {
    let mut mail = Mail::from_env(env);
    mail.add_mailer(
        "smtp",
        MailerConfig::custom("smtp").settings(SmtpSettings::from_env(env)),
    );

    mail
}
