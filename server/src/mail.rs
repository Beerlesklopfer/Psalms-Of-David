// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sending mail (SMTP), for the link that resets a forgotten password (project owner, 2026-12-08).
//!
//! The settings live in the table `setting` (`mail_*`, schema 0071) and are kept on the tab "Mail" of the settings. On this
//! machine and in the local network no encryption and no sign-in are needed; any other mail server must be reached with
//! STARTTLS or TLS (whether it wants a user and password is its own business). TLS is rustls with the roots of webpki-roots.

use std::net::IpAddr;
use std::time::Duration;

use lettre::message::{Mailbox, MultiPart, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::admin::i18n::{Catalog, Lang};
use crate::error::Result;
use crate::store::Store;

/// The settings of the tab "Mail", in the order of the tab.
pub const KEYS: &[&str] = &["mail_host", "mail_port", "mail_security", "mail_user", "mail_password", "mail_sender"];

/// The settings that are secrets: the pages never show their value, only whether one is set.
pub const SECRET_KEYS: &[&str] = &["mail_password"];

/// The ways to talk to the mail server.
pub const SECURITIES: &[&str] = &["none", "starttls", "tls"];

/// How long one step of the conversation with the mail server may take.
pub const STEP_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a whole mail may take (connect, greet, encrypt, sign in, send).
const MAIL_TIMEOUT: Duration = Duration::from_secs(30);

/// How the server sends mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailSettings {
    pub host: String,
    pub port: u16,
    /// `none`, `starttls` or `tls`.
    pub security: String,
    pub user: String,
    pub password: String,
    /// The sender address; empty: no mail is sent.
    pub sender: String,
}

impl MailSettings {
    /// What a new database holds (schema 0071): the mail server of this machine, without encryption.
    pub fn defaults() -> MailSettings {
        MailSettings { host: "localhost".into(), port: 25, security: "none".into(), user: String::new(), password: String::new(), sender: String::new() }
    }

    /// Reads the settings. A value that is missing or fails its check falls back to the default.
    pub async fn load(store: &Store) -> Result<MailSettings> {
        let d = MailSettings::defaults();
        let get = async |key: &str, fallback: String| -> Result<String> {
            let stored = store.setting(key).await?.unwrap_or_default();
            Ok(check(key, &stored).unwrap_or(fallback))
        };
        Ok(MailSettings {
            host: get("mail_host", d.host).await?,
            port: get("mail_port", d.port.to_string()).await?.parse().unwrap_or(25),
            security: get("mail_security", d.security).await?,
            user: get("mail_user", d.user).await?,
            password: get("mail_password", d.password).await?,
            sender: get("mail_sender", d.sender).await?,
        })
    }

    /// Can mail be sent at all? Only with a sender address.
    pub fn ready(&self) -> bool {
        !self.sender.is_empty()
    }
}

/// The check of one value: the value as it is stored, or the reason why it is refused (`mail.verr.<reason>`).
pub fn check(key: &str, raw: &str) -> std::result::Result<String, &'static str> {
    let v = raw.trim();
    let plain = |s: &str, max: usize| s.chars().count() <= max && !s.chars().any(char::is_control);
    match key {
        "mail_host" => {
            let host = v.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(v);
            if host.parse::<IpAddr>().is_ok() || valid_host_name(host) { Ok(host.to_ascii_lowercase()) } else { Err("host") }
        }
        "mail_port" => v.parse::<u16>().ok().filter(|p| *p > 0).map(|p| p.to_string()).ok_or("port"),
        "mail_security" => SECURITIES.contains(&v).then(|| v.to_owned()).ok_or("security"),
        "mail_user" => if plain(v, 200) { Ok(v.to_owned()) } else { Err("text") },
        // A password is taken as it is typed (spaces at its ends may belong to it).
        "mail_password" => if plain(raw, 200) { Ok(raw.to_owned()) } else { Err("text") },
        "mail_sender" => if v.is_empty() || valid_address(v) { Ok(v.to_owned()) } else { Err("address") },
        _ => Err("text"),
    }
}

/// A host name: labels of letters, digits and hyphens, separated by dots.
fn valid_host_name(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host.split('.').all(|label| !label.is_empty() && label.len() <= 63 && !label.starts_with('-') && !label.ends_with('-') && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

/// Is this the form of an e-mail address? `local@domain`: the local part without spaces, quotes or brackets, the domain
/// a host name (a dot is not required: `root@localhost` is a fine sender on the local machine).
pub fn valid_address(address: &str) -> bool {
    let Some((local, domain)) = address.rsplit_once('@') else { return false };
    let local_ok = !local.is_empty()
        && local.chars().count() <= 64
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local.chars().all(|c| !c.is_control() && !c.is_whitespace() && !"<>()[]\\,;:@\"".contains(c));
    address.chars().count() <= 254 && local_ok && domain.split('.').all(|l| !l.is_empty()) && domain.split('.').all(|label| label.len() <= 63 && !label.starts_with('-') && !label.ends_with('-') && label.chars().all(|c| c.is_alphanumeric() || c == '-'))
}

/// Is this address on this machine or in a local network? IPv4: 127/8, 10/8, 172.16/12, 192.168/16, 169.254/16; IPv6:
/// ::1, fc00::/7, fe80::/10 (and IPv4 addresses written as IPv6).
pub fn ip_is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => ip_is_local(IpAddr::V4(v4)),
            None => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00 || (v6.segments()[0] & 0xffc0) == 0xfe80,
        },
    }
}

/// Is the mail server on this machine or in the local network? `localhost`, a local address, or a name whose addresses
/// are all local. `None`: the name cannot be resolved, so nobody can say.
pub async fn host_is_local(host: &str, port: u16) -> Option<bool> {
    let host = host.trim().trim_start_matches('[').trim_end_matches(']');
    if host.eq_ignore_ascii_case("localhost") || host.to_ascii_lowercase().ends_with(".localhost") {
        return Some(true);
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Some(ip_is_local(ip));
    }
    let found: Vec<IpAddr> = tokio::time::timeout(STEP_TIMEOUT, tokio::net::lookup_host((host, port))).await.ok()?.ok()?.map(|a| a.ip()).collect();
    if found.is_empty() {
        return None;
    }
    Some(found.into_iter().all(ip_is_local))
}

/// The rule of the owner: without encryption only to a mail server on this machine or in the local network. `Err` is the
/// reason (`mail.verr.<reason>`).
pub async fn check_security(host: &str, port: u16, security: &str) -> std::result::Result<(), &'static str> {
    if security != "none" {
        return Ok(());
    }
    match host_is_local(host, port).await {
        Some(true) => Ok(()),
        Some(false) => Err("needs_tls"),
        None => Err("host_unknown"),
    }
}

/// Why a mail was not sent, in a few plain words and the details of the mail server or the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendError {
    /// `mail.err.<kind>`
    pub kind: &'static str,
    pub detail: String,
}

impl SendError {
    fn new(kind: &'static str, detail: impl Into<String>) -> SendError {
        SendError { kind, detail: detail.into() }
    }

    /// The error in the language of the page.
    pub fn text(&self, lang: Lang) -> String {
        let cat = Catalog::new(lang);
        let key = format!("mail.err.{}", self.kind);
        let head = cat.t(&key);
        if self.detail.is_empty() { head.to_owned() } else { format!("{head} ({})", self.detail) }
    }
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.kind, self.detail)
    }
}

/// One mail: plain text and, if given, the same as HTML.
pub struct Mail<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub text: String,
    pub html: Option<String>,
}

/// Sends a mail. The answer is what the mail server said when it took the mail (`250 2.0.0 Ok: queued as …`).
pub async fn send(settings: &MailSettings, mail: Mail<'_>) -> std::result::Result<String, SendError> {
    if !settings.ready() {
        return Err(SendError::new("no_sender", ""));
    }
    if let Err(reason) = check_security(&settings.host, settings.port, &settings.security).await {
        return Err(SendError::new(if reason == "needs_tls" { "needs_tls" } else { "host_unknown" }, settings.host.clone()));
    }
    let from: Mailbox = format!("David <{}>", settings.sender).parse().map_err(|e| SendError::new("address", format!("{}: {e}", settings.sender)))?;
    let to: Mailbox = mail.to.parse().map_err(|e| SendError::new("address", format!("{}: {e}", mail.to)))?;
    let builder = Message::builder().from(from).to(to).subject(mail.subject);
    let message = match mail.html {
        Some(html) => builder.multipart(MultiPart::alternative_plain_html(mail.text, html)),
        None => builder.header(ContentType::TEXT_PLAIN).body(mail.text),
    }
    .map_err(|e| SendError::new("other", e.to_string()))?;

    let tls = || TlsParameters::new(settings.host.clone()).map_err(|e| SendError::new("tls", e.to_string()));
    let tls = match settings.security.as_str() {
        "starttls" => Tls::Required(tls()?),
        "tls" => Tls::Wrapper(tls()?),
        _ => Tls::None,
    };
    let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(settings.host.clone()).port(settings.port).tls(tls).timeout(Some(STEP_TIMEOUT));
    if !settings.user.is_empty() {
        builder = builder.credentials(Credentials::new(settings.user.clone(), settings.password.clone()));
    }
    let transport = builder.build();
    match tokio::time::timeout(MAIL_TIMEOUT, transport.send(message)).await {
        Err(_) => Err(SendError::new("timeout", format!("{}:{}", settings.host, settings.port))),
        Ok(Ok(answer)) => Ok(format!("{} {}", answer.code(), answer.message().collect::<Vec<_>>().join(" ")).trim().to_owned()),
        Ok(Err(e)) => Err(explain(&e, settings)),
    }
}

/// An error of the SMTP conversation in plain words.
fn explain(e: &lettre::transport::smtp::Error, settings: &MailSettings) -> SendError {
    let detail = std::error::Error::source(e).map_or_else(|| e.to_string(), |s| format!("{e}: {s}"));
    if e.is_timeout() {
        SendError::new("timeout", format!("{}:{}", settings.host, settings.port))
    } else if e.is_tls() {
        SendError::new("tls", detail)
    } else if e.is_permanent() || e.is_transient() {
        SendError::new("refused", detail)
    } else if e.is_response() || e.is_client() {
        SendError::new("protocol", detail)
    } else {
        SendError::new("connect", format!("{}:{}: {detail}", settings.host, settings.port))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_checked_by_their_form() {
        for good in ["papa@bernau.family", "root@localhost", "a.b+c@example.org", "Anna-Lena@xn--mller-kva.de"] {
            assert!(valid_address(good), "{good}");
        }
        for bad in ["", "papa", "@bernau.family", "papa@", "pa pa@x.de", "papa@x..de", "<papa@x.de>", "papa@-x.de", "a@b@c", ".a@x.de"] {
            assert!(!valid_address(bad), "{bad}");
        }
    }

    #[test]
    fn local_addresses_are_known() {
        for ip in ["127.0.0.1", "10.1.2.3", "172.16.0.1", "172.31.255.255", "192.168.1.10", "169.254.1.1", "::1", "fd00::1", "fc00::5", "fe80::1", "::ffff:192.168.1.2"] {
            assert!(ip_is_local(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "172.32.0.1", "192.169.0.1", "2001:db8::1", "::ffff:8.8.8.8", "100.64.0.1"] {
            assert!(!ip_is_local(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn values_are_checked() {
        assert_eq!(check("mail_host", " Mail.Example.org "), Ok("mail.example.org".to_owned()));
        assert_eq!(check("mail_host", "[::1]"), Ok("::1".to_owned()));
        assert!(check("mail_host", "mail example").is_err() && check("mail_host", "").is_err() && check("mail_host", "a/b").is_err());
        assert_eq!(check("mail_port", "587"), Ok("587".to_owned()));
        assert!(check("mail_port", "0").is_err() && check("mail_port", "70000").is_err() && check("mail_port", "x").is_err());
        assert!(check("mail_security", "starttls").is_ok() && check("mail_security", "ssl").is_err());
        assert_eq!(check("mail_sender", ""), Ok(String::new()));
        assert!(check("mail_sender", "david@bernau.family").is_ok() && check("mail_sender", "david").is_err());
        assert_eq!(check("mail_password", " a b "), Ok(" a b ".to_owned()));
    }

    #[tokio::test]
    async fn without_encryption_only_to_a_local_mail_server() {
        assert_eq!(check_security("localhost", 25, "none").await, Ok(()));
        assert_eq!(check_security("127.0.0.1", 25, "none").await, Ok(()));
        assert_eq!(check_security("192.168.10.2", 25, "none").await, Ok(()));
        assert_eq!(check_security("fd00::25", 25, "none").await, Ok(()));
        assert_eq!(check_security("8.8.8.8", 25, "none").await, Err("needs_tls"));
        assert_eq!(check_security("8.8.8.8", 587, "starttls").await, Ok(()));
        assert_eq!(check_security("8.8.8.8", 465, "tls").await, Ok(()));
        assert_eq!(check_security("no-such-host.invalid", 25, "none").await, Err("host_unknown"));
    }
}
