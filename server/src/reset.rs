// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A forgotten PIN or password, reset by the person through a link sent by mail (project owner, 2026-12-08).
//!
//! - The link carries a token of 32 random bytes (64 hex digits); only its SHA-256 is stored (`password_reset`, schema 0071).
//! - A link is good for 30 minutes and once; a newer request of the same person ends the older links.
//! - At most 3 mails per person and hour, and a few requests per address of a browser; more are dropped without a word, so
//!   the answer never tells whether a name or address exists.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use sea_orm::{ConnectionTrait, DbBackend, Statement, Value};

use crate::error::{Error, Result};
use crate::store::{Store, now_ms};

/// How long a link is good.
pub const VALID_MS: i64 = 30 * 60 * 1000;
/// How many mails one person gets in an hour.
pub const MAILS_PER_HOUR: i64 = 3;
/// How many requests one browser address may make in an hour (for any names).
pub const REQUESTS_PER_IP_HOUR: usize = 10;
const HOUR_MS: i64 = 60 * 60 * 1000;
/// How long the rows of old requests are kept (for the audit, and they count for the limit only an hour).
const KEEP_MS: i64 = 30 * 24 * HOUR_MS;

/// The requests of the last hour per browser address, in memory (a restart forgets them; the limit per person is in the database).
#[derive(Default)]
pub struct IpLimiter {
    seen: Mutex<HashMap<String, Vec<i64>>>,
}

impl IpLimiter {
    /// Counts a request of this address; `false` if it has made too many in the last hour (the request is dropped).
    pub fn allow(&self, ip: &str, now: i64) -> bool {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.retain(|_, times| {
            times.retain(|t| now - t < HOUR_MS);
            !times.is_empty()
        });
        let times = seen.entry(ip.to_owned()).or_default();
        if times.len() >= REQUESTS_PER_IP_HOUR {
            return false;
        }
        times.push(now);
        true
    }
}

/// A new token: 32 random bytes as 64 hex digits.
pub fn new_token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| Error::WriteFailed(format!("no random numbers: {e}")))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Is this the form of a token (so that nothing else is looked up)?
pub fn is_token(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The person a mail would go to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipient {
    pub id: i64,
    pub name: String,
    pub email: String,
}

impl Store {
    /// Sets or removes the e-mail address of a person. The form is checked; another person with the same address (in any
    /// case) is refused with `EmailTaken`.
    pub async fn set_email(&self, user_id: i64, email: Option<&str>) -> Result<()> {
        let email = email.map(str::trim).filter(|e| !e.is_empty());
        if let Some(e) = email {
            if !crate::mail::valid_address(e) {
                return Err(Error::InvalidEmail);
            }
            let taken = self
                .db
                .writer
                .query_one_raw(Statement::from_sql_and_values(
                    DbBackend::Sqlite,
                    "SELECT 1 FROM profile WHERE lower(email) = lower(?) AND id <> ?",
                    [Value::from(e.to_owned()), Value::from(user_id)],
                ))
                .await?;
            if taken.is_some() {
                return Err(Error::EmailTaken);
            }
        }
        let done = self
            .db
            .writer
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "UPDATE profile SET email = ? WHERE id = ? AND email IS NOT ?",
                [Value::from(email.map(str::to_owned)), Value::from(user_id), Value::from(email.map(str::to_owned))],
            ))
            .await
            .map_err(Error::from_db)?;
        if done.rows_affected() == 0 && self.profile_by_id(user_id).await?.is_none() {
            return Err(Error::Db(sea_orm::DbErr::RecordNotUpdated));
        }
        Ok(())
    }

    /// The person with this nickname or e-mail address, if they have an address and their account has not run out.
    pub async fn reset_recipient(&self, name_or_email: &str) -> Result<Option<Recipient>> {
        let key = name_or_email.trim();
        if key.is_empty() || key.chars().count() > 254 {
            return Ok(None);
        }
        let row = self
            .db
            .reader
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT id, name, email FROM profile \
                 WHERE (name = ? COLLATE NOCASE OR lower(email) = lower(?)) AND email IS NOT NULL \
                   AND (expires_at IS NULL OR expires_at > ?) \
                 ORDER BY id LIMIT 1",
                [Value::from(key.to_owned()), Value::from(key.to_owned()), Value::from(now_ms())],
            ))
            .await?;
        let Some(row) = row else { return Ok(None) };
        Ok(Some(Recipient { id: row.try_get_by_index(0)?, name: row.try_get_by_index(1)?, email: row.try_get_by_index(2)? }))
    }

    /// How many links were made for this person in the last hour.
    pub async fn resets_last_hour(&self, user_id: i64) -> Result<i64> {
        let row = self
            .db
            .writer
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT count(*) FROM password_reset WHERE profile_id = ? AND created_at > ?",
                [Value::from(user_id), Value::from(now_ms() - HOUR_MS)],
            ))
            .await?
            .ok_or_else(|| Error::WriteFailed("count returned no row".into()))?;
        Ok(row.try_get_by_index(0)?)
    }

    /// Makes a link for this person and ends the links they had before. Returns the token (only its hash is kept).
    pub async fn create_reset(&self, user_id: i64, requested_from: Option<&str>) -> Result<String> {
        let token = new_token()?;
        let now = now_ms();
        let w = &self.db.writer;
        w.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "UPDATE password_reset SET replaced_at = ? WHERE profile_id = ? AND used_at IS NULL AND replaced_at IS NULL",
            [Value::from(now), Value::from(user_id)],
        ))
        .await?;
        w.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO password_reset (profile_id, token_hash, requested_from, created_at) VALUES (?, ?, ?, ?)",
            [Value::from(user_id), Value::from(crate::auth::sha256_hex(&token)), Value::from(requested_from.map(str::to_owned)), Value::from(now)],
        ))
        .await?;
        // Old rows go after a month.
        w.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite, "DELETE FROM password_reset WHERE created_at < ?", [Value::from(now - KEEP_MS)])).await?;
        Ok(token)
    }

    /// The person a link belongs to, if it is still good (not used, not replaced, not older than 30 minutes).
    pub async fn reset_owner(&self, token: &str) -> Result<Option<i64>> {
        if !is_token(token) {
            return Ok(None);
        }
        let row = self
            .db
            .writer
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT profile_id FROM password_reset WHERE token_hash = ? AND used_at IS NULL AND replaced_at IS NULL AND created_at > ?",
                [Value::from(crate::auth::sha256_hex(&token.to_ascii_lowercase())), Value::from(now_ms() - VALID_MS)],
            ))
            .await?;
        Ok(row.map(|r| r.try_get_by_index(0)).transpose()?)
    }

    /// Uses a link: sets the new PIN or password (which also lifts a lock), ends every session of the person and marks
    /// the link used, so it cannot be used again. `Ok(None)` if the link is not good (any more); `InvalidPin` if the new
    /// secret breaks the rules (the link stays good then).
    pub async fn use_reset(&self, token: &str, new: &str) -> Result<Option<i64>> {
        if !crate::auth::valid_secret(new) {
            return Err(Error::InvalidPin);
        }
        if !is_token(token) {
            return Ok(None);
        }
        // Marked used in one statement first: two tries with the same link cannot both pass.
        let row = self
            .db
            .writer
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "UPDATE password_reset SET used_at = ? \
                 WHERE token_hash = ? AND used_at IS NULL AND replaced_at IS NULL AND created_at > ? \
                 RETURNING profile_id",
                [Value::from(now_ms()), Value::from(crate::auth::sha256_hex(&token.to_ascii_lowercase())), Value::from(now_ms() - VALID_MS)],
            ))
            .await?;
        let Some(row) = row else { return Ok(None) };
        let user_id: i64 = row.try_get_by_index(0)?;
        self.set_pin(user_id, new).await?;
        self.end_sessions_of(user_id).await?;
        Ok(Some(user_id))
    }
}

/// The mail with the link, in the language of the page it was asked on: subject, plain text, HTML.
pub fn mail_text(lang: crate::admin::i18n::Lang, name: &str, link: &str) -> (String, String, String) {
    let cat = crate::admin::i18n::Catalog::new(lang);
    let fill = |key: &str| cat.t(key).replace("{name}", name).replace("{minutes}", &(VALID_MS / 60_000).to_string());
    let subject = fill("reset.mail.subject");
    let (hello, body, ignore) = (fill("reset.mail.hello"), fill("reset.mail.body"), fill("reset.mail.ignore"));
    let text = format!("{hello}\n\n{body}\n\n{link}\n\n{ignore}\n\n-- \nDavid\n");
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let html = format!(
        "<!doctype html><html lang=\"{}\"><body><p>{}</p><p>{}</p><p><a href=\"{}\">{}</a></p><p>{}</p><p>David</p></body></html>",
        lang.code(),
        esc(&hello),
        esc(&body),
        esc(link),
        esc(&fill("reset.mail.button")),
        esc(&ignore)
    );
    (subject, text, html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_32_random_bytes_in_hex() {
        let (a, b) = (new_token().unwrap(), new_token().unwrap());
        assert!(is_token(&a) && is_token(&b) && a != b);
        assert!(!is_token("abc") && !is_token(&"g".repeat(64)));
    }

    #[test]
    fn an_address_may_ask_ten_times_an_hour() {
        let limiter = IpLimiter::default();
        for _ in 0..REQUESTS_PER_IP_HOUR {
            assert!(limiter.allow("192.168.1.5", 1_000));
        }
        assert!(!limiter.allow("192.168.1.5", 2_000));
        assert!(limiter.allow("192.168.1.6", 2_000), "another address has its own count");
        assert!(limiter.allow("192.168.1.5", 1_000 + HOUR_MS), "after an hour it may ask again");
    }
}
