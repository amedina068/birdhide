//! The second step of the login: a code of six digits from an authenticator app (RFC 6238), or a recovery code.

use aws_lc_rs::hmac;
use laravel::rate_limit::{self, Limit};
use laravel::{crypt, db};
use sha2::{Digest, Sha256};

use crate::models::{User, setting};

const STEP: i64 = 30;
const RECOVERY_CODES: usize = 8;
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Accepted,
    Wrong,
    /// The person sent too many wrong codes. A recovery code still works.
    TooMany,
}

pub async fn is_on(user: &User) -> laravel::Result<bool> {
    let id = user.id;
    let found = db::query!("SELECT 1 FROM two_factor WHERE user_id = {id} AND is_on = 1")
        .scalar::<i64>()
        .await?;

    Ok(found.is_some())
}

/// The name of the setting that each person must have a second step.
const REQUIRED: &str = "two_factor_required";

pub async fn is_required() -> laravel::Result<bool> {
    Ok(setting::get(REQUIRED).await?.is_some())
}

pub async fn set_required(required: bool) -> laravel::Result<()> {
    if required {
        setting::set(REQUIRED, "1").await
    } else {
        setting::delete(REQUIRED).await
    }
}

/// `true` when the person must add a second step before Plume opens. The provider does this for its own people.
pub async fn is_missing(user: &User) -> laravel::Result<bool> {
    Ok(user.provider.is_none() && is_required().await? && !is_on(user).await?)
}

/// `true` when only the provider can log this person in, because a password login has no second step.
pub async fn needs_provider(user: &User) -> laravel::Result<bool> {
    Ok(user.provider.is_some() && is_required().await? && !is_on(user).await?)
}

/// Store a new secret and return it. It has no effect before the person sends a code of it.
pub async fn start(user: &User) -> laravel::Result<String> {
    let mut bytes = [0_u8; 20];
    aws_lc_rs::rand::fill(&mut bytes).map_err(|_| laravel::Error::msg("The system has no random numbers."))?;
    let id = user.id;
    let encrypted = crypt::encrypt_string(&base32(&bytes))?;
    db::query!(
        "INSERT INTO two_factor (user_id, secret) VALUES ({id}, {encrypted})
         ON CONFLICT (user_id) DO UPDATE SET secret = excluded.secret, last_step = 0 WHERE is_on = 0"
    )
    .insert()
    .await?;

    Ok(base32(&bytes))
}

/// The address that an authenticator app reads from the QR code.
pub fn address(user: &User, secret: &str) -> String {
    let account: String = url::form_urlencoded::byte_serialize(user.email.as_bytes()).collect();

    format!("otpauth://totp/Plume:{account}?secret={secret}&issuer=Plume")
}

/// Turn the second step on. Returns the recovery codes, or `None` when the code is wrong.
pub async fn confirm(user: &User, code: &str) -> laravel::Result<Option<Vec<String>>> {
    if is_on(user).await? || accept_code(user, code).await? != Answer::Accepted {
        return Ok(None);
    }
    let codes: Vec<String> = (0..RECOVERY_CODES)
        .map(|_| laravel::str::random(16).to_lowercase())
        .collect();
    let hashes = serde_json::to_string(&codes.iter().map(|code| hash(code)).collect::<Vec<_>>())?;
    let id = user.id;
    db::transaction(async |tx| {
        db::query!(tx, "UPDATE two_factor SET is_on = 1 WHERE user_id = {id}")
            .update()
            .await?;
        db::query!(tx, "DELETE FROM recovery_codes WHERE user_id = {id}")
            .delete()
            .await?;
        db::query!(
            tx,
            "INSERT INTO recovery_codes (user_id, code_hash) SELECT {id}, value FROM json_each({hashes})"
        )
        .insert()
        .await?;
        Ok(())
    })
    .await?;

    Ok(Some(codes))
}

pub async fn stop(user: &User) -> laravel::Result<()> {
    let id = user.id;
    db::query!("DELETE FROM recovery_codes WHERE user_id = {id}")
        .delete()
        .await?;
    db::query!("DELETE FROM two_factor WHERE user_id = {id}")
        .delete()
        .await?;

    Ok(())
}

/// Use a code of the app or a recovery code. Each code works one time.
pub async fn accept(user: &User, code: &str) -> laravel::Result<Answer> {
    let code: String = code.chars().filter(|sign| sign.is_ascii_alphanumeric()).collect();
    if code.len() == 6 {
        return accept_code(user, &code).await;
    }
    let id = user.id;
    let hash = hash(&code.to_lowercase());
    let used = db::query!("DELETE FROM recovery_codes WHERE user_id = {id} AND code_hash = {hash}")
        .delete()
        .await?;

    Ok(if used > 0 { Answer::Accepted } else { Answer::Wrong })
}

async fn accept_code(user: &User, code: &str) -> laravel::Result<Answer> {
    let id = user.id;
    let attempts = format!("two-factor:{id}");
    if rate_limit::attempt(&attempts, Limit::per_hour(20)).await?.is_err() {
        return Ok(Answer::TooMany);
    }
    let Some(encrypted) = db::query!("SELECT secret FROM two_factor WHERE user_id = {id}")
        .scalar::<String>()
        .await?
    else {
        return Ok(Answer::Wrong);
    };
    let secret = crypt::decrypt_string(&encrypted)?;
    let now = laravel::now().timestamp().as_second() / STEP;
    // The clock of a phone can be some seconds wrong.
    let Some(step) = (now - 1..=now + 1).find(|step| code_at(&secret, *step) == code) else {
        return Ok(Answer::Wrong);
    };
    // The first request that changes the row has the code.
    let used = db::query!("UPDATE two_factor SET last_step = {step} WHERE user_id = {id} AND last_step < {step}")
        .update()
        .await?;
    if used == 0 {
        return Ok(Answer::Wrong);
    }
    rate_limit::clear(&attempts).await?;

    Ok(Answer::Accepted)
}

/// The code of one time step. The tests use it as the app of the person.
pub fn code_at(secret: &str, step: i64) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, &from_base32(secret));
    let tag = hmac::sign(&key, &step.to_be_bytes());
    let bytes = tag.as_ref();
    let start = usize::from(bytes[bytes.len() - 1] & 0xf);
    let number = bytes[start..start + 4]
        .iter()
        .fold(0_u32, |number, byte| (number << 8) | u32::from(*byte));

    format!("{:06}", (number & 0x7fff_ffff) % 1_000_000)
}

fn base32(bytes: &[u8]) -> String {
    bytes
        .chunks(5)
        .flat_map(|chunk| {
            let number = chunk
                .iter()
                .fold(0_u64, |number, byte| (number << 8) | u64::from(*byte));
            (0..8)
                .rev()
                .map(move |index| char::from(BASE32[(number >> (index * 5) & 31) as usize]))
        })
        .collect()
}

fn from_base32(text: &str) -> Vec<u8> {
    let digits: Vec<u64> = text
        .bytes()
        .filter_map(|sign| BASE32.iter().position(|known| *known == sign))
        .map(|digit| digit as u64)
        .collect();

    digits
        .as_chunks::<8>()
        .0
        .iter()
        .flat_map(|chunk| {
            let number = chunk.iter().fold(0, |number, digit| (number << 5) | digit);
            number.to_be_bytes().into_iter().skip(3)
        })
        .collect()
}

fn hash(code: &str) -> String {
    Sha256::digest(code.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{base32, code_at};

    /// The test values of RFC 6238, with the last six digits.
    #[test]
    fn it_makes_the_codes_of_the_standard() {
        let secret = base32(b"12345678901234567890");
        assert_eq!(secret, "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        for (second, code) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_234_567_890, "005924"),
            (20_000_000_000, "353130"),
        ] {
            assert_eq!(code_at(&secret, second / 30), code);
        }
    }
}
