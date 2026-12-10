// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A forgotten PIN or password, reset through a link sent by mail (`crate::reset`), and the tab "Mail" of the settings
//! (`crate::mail`). See docs/spec-discovery-profiles-roles.md, "Forgotten password by mail".
//!
//! The pages of the reset have no session. Like the sign-in they are protected by the sign-in cookie: the form carries
//! a value derived from it, and a request that does not come from our own page is refused (`super::login_token`).

use std::collections::HashMap;
use std::net::SocketAddr;

use axum::extract::{ConnectInfo, Form, Query, State};
use axum::http::{Extensions, HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use super::{AdminSession, AppState, Failure, csrf_token, finish, lang_of, login_cookie, login_token, plain_failure, public_address, same_secret, view};
use crate::admin::i18n::{Catalog, Lang};
use crate::admin::pages::{MessageKind, View};

/// A page of the reset, with a sign-in token for its form (the one of the request if it has a good one, else a new one
/// with its cookie).
fn page(state: &AppState, headers: &HeaderMap, status: StatusCode, stage: &str, token: &str, error: Option<&str>) -> Response {
    let lang = lang_of(headers);
    let (login, fresh) = match login_token(headers) {
        Some(t) => (t, false),
        None => (crate::auth::new_token(), true),
    };
    let csrf = csrf_token(&login);
    let mut view = View::new(lang).csrf(&csrf);
    if let Some(key) = error {
        view = view.message(MessageKind::Error, key);
    }
    let mut res = match state.ui.forgot_page(view, stage, token) {
        Ok(html) => (status, Html(html)).into_response(),
        Err(e) => {
            tracing::error!(error = %e, "the page of a forgotten password failed");
            return plain_failure(StatusCode::INTERNAL_SERVER_ERROR, "err.server", lang, false);
        }
    };
    if fresh {
        res.headers_mut().append(header::SET_COOKIE, login_cookie(&login, 3600, state.secure_cookie));
    }
    res
}

/// Does the form come from our own page (its token belongs to the sign-in cookie)?
fn from_our_page(headers: &HeaderMap, csrf: &str) -> bool {
    login_token(headers).is_some_and(|t| same_secret(csrf, &csrf_token(&t)))
}

/// The address of the browser, if the server knows it.
fn client_ip(ext: &Extensions) -> Option<String> {
    ext.get::<ConnectInfo<SocketAddr>>().map(|ConnectInfo(a)| a.ip().to_canonical().to_string())
}

/// Where the link in the mail points: the address the request came in on, but only if it is one of the names and
/// addresses of this server (a forged `Host` must not put another site into the mail); else the address devices are told.
pub(crate) fn link_base(state: &AppState, headers: &HeaderMap) -> String {
    let scheme = if state.https() { "https" } else { "http" };
    let fallback = format!("{scheme}://{}", public_address(state));
    let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()).map(str::trim) else { return fallback };
    if host.is_empty() || host.len() > 260 || !host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c)) {
        return fallback;
    }
    // `name`, `name:port`, `[v6]`, `[v6]:port`.
    let (name, port) = if let Some(rest) = host.strip_prefix('[') {
        let Some((v6, after)) = rest.split_once(']') else { return fallback };
        (v6, after.strip_prefix(':'))
    } else {
        match host.rsplit_once(':') {
            Some((n, p)) => (n, Some(p)),
            None => (host, None),
        }
    };
    if port.is_some_and(|p| p.parse::<u16>().is_err()) {
        return fallback;
    }
    let name = name.to_ascii_lowercase();
    let mut known: Vec<String> = crate::tls::certificate_names(state.listen).into_iter().map(|n| n.to_ascii_lowercase()).collect();
    known.push(state.listen.ip().to_string());
    if let Some(ca) = &state.ca_host {
        known.push(ca.to_ascii_lowercase());
    }
    let public = public_address(state);
    if let Some((h, _)) = public.rsplit_once(':') {
        known.push(h.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase());
    }
    if known.contains(&name) { format!("{scheme}://{host}") } else { fallback }
}

pub async fn forgot_page(State(state): State<AppState>, headers: HeaderMap) -> Response {
    page(&state, &headers, StatusCode::OK, "ask", "", None)
}

#[derive(Deserialize)]
pub struct ForgotForm {
    #[serde(default)]
    name: String,
    #[serde(default)]
    csrf: String,
}

/// Asks for a link. The answer is always the same, whether the name exists, has an address, or the limits were reached:
/// it must not tell which names or addresses exist. The mail is sent after the answer, so its time does not tell either.
pub async fn forgot_submit(State(state): State<AppState>, headers: HeaderMap, ext: Extensions, Form(f): Form<ForgotForm>) -> Response {
    if !from_our_page(&headers, &f.csrf) {
        return page(&state, &headers, StatusCode::FORBIDDEN, "ask", "", None);
    }
    let lang = lang_of(&headers);
    let ip = client_ip(&ext);
    if let Err(e) = request_link(&state, &headers, ip.as_deref(), f.name.trim(), lang).await {
        tracing::error!(error = %e, "a link for a forgotten password could not be made");
    }
    page(&state, &headers, StatusCode::OK, "sent", "", None)
}

async fn request_link(state: &AppState, headers: &HeaderMap, ip: Option<&str>, name: &str, lang: Lang) -> crate::error::Result<()> {
    if !state.store.reset_limiter.allow(ip.unwrap_or("unknown"), crate::store::now_ms()) {
        tracing::info!(from = ip.unwrap_or("unknown"), "password link: too many requests from this address, dropped");
        return Ok(());
    }
    let Some(who) = state.store.reset_recipient(name).await? else {
        tracing::info!(from = ip.unwrap_or("unknown"), "password link: no such account with an e-mail address");
        return Ok(());
    };
    if state.store.resets_last_hour(who.id).await? >= crate::reset::MAILS_PER_HOUR {
        tracing::info!(user = who.id, "password link: three mails this hour already, dropped");
        return Ok(());
    }
    let settings = crate::mail::MailSettings::load(&state.store).await?;
    if !settings.ready() {
        tracing::warn!(user = who.id, "password link asked for, but there is no sender address in the mail settings");
        return Ok(());
    }
    let token = state.store.create_reset(who.id, ip).await?;
    let link = format!("{}/admin/reset?token={token}", link_base(state, headers));
    let (subject, text, html) = crate::reset::mail_text(lang, &who.name, &link);
    tracing::info!(user = who.id, from = ip.unwrap_or("unknown"), "password link made, sending the mail");
    tokio::spawn(async move {
        let mail = crate::mail::Mail { to: &who.email, subject: &subject, text, html: Some(html) };
        match crate::mail::send(&settings, mail).await {
            Ok(answer) => tracing::info!(user = who.id, %answer, "password link sent"),
            Err(e) => tracing::warn!(user = who.id, error = %e, "the mail with the password link could not be sent"),
        }
    });
    Ok(())
}

#[derive(Deserialize)]
pub struct TokenQuery {
    #[serde(default)]
    token: String,
}

/// The link of the mail: the form for the new PIN or password, or a plain message if the link is not good.
pub async fn reset_page(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<TokenQuery>) -> Response {
    match state.store.reset_owner(q.token.trim()).await {
        Ok(Some(_)) => page(&state, &headers, StatusCode::OK, "form", &q.token.trim().to_ascii_lowercase(), None),
        Ok(None) => page(&state, &headers, StatusCode::NOT_FOUND, "bad", "", None),
        Err(e) => {
            tracing::error!(error = %e, "a password link could not be checked");
            plain_failure(StatusCode::INTERNAL_SERVER_ERROR, "err.server", lang_of(&headers), false)
        }
    }
}

#[derive(Deserialize)]
pub struct ResetForm {
    #[serde(default)]
    token: String,
    #[serde(default)]
    new: String,
    #[serde(default)]
    repeat: String,
    #[serde(default)]
    csrf: String,
}

/// Sets the new PIN or password with a good link: once, ending every session of the person and lifting a lock.
pub async fn reset_submit(State(state): State<AppState>, headers: HeaderMap, ext: Extensions, Form(f): Form<ResetForm>) -> Response {
    let token = f.token.trim().to_ascii_lowercase();
    // The form again, with the reason above it; the link stays good.
    let again = |status: StatusCode, key: &str| page(&state, &headers, status, "form", &token, Some(key));
    if !from_our_page(&headers, &f.csrf) {
        return again(StatusCode::FORBIDDEN, "err.csrf");
    }
    // The link first: a link that is not good gets the plain message, whatever was typed.
    let owner = match state.store.reset_owner(&token).await {
        Ok(Some(id)) => id,
        Ok(None) => return page(&state, &headers, StatusCode::NOT_FOUND, "bad", "", None),
        Err(e) => {
            tracing::error!(error = %e, "a password link could not be checked");
            return plain_failure(StatusCode::INTERNAL_SERVER_ERROR, "err.server", lang_of(&headers), false);
        }
    };
    if f.new != f.repeat {
        return again(StatusCode::UNPROCESSABLE_ENTITY, "err.pin_mismatch");
    }
    if !crate::auth::valid_secret(&f.new) {
        return again(StatusCode::UNPROCESSABLE_ENTITY, "err.invalid_pin");
    }
    // The change is made by the person themself: the audit fields of the profile and of the link say so.
    crate::actor::set(crate::actor::profile(owner));
    match state.store.use_reset(&token, &f.new).await {
        Ok(Some(id)) => {
            tracing::info!(user = id, from = client_ip(&ext).as_deref().unwrap_or("unknown"), "PIN or password reset with a link from a mail; every session ended");
            page(&state, &headers, StatusCode::OK, "done", "", None)
        }
        Ok(None) => page(&state, &headers, StatusCode::NOT_FOUND, "bad", "", None),
        Err(crate::error::Error::InvalidPin) => again(StatusCode::UNPROCESSABLE_ENTITY, "err.invalid_pin"),
        Err(e) => {
            tracing::error!(error = %e, "a PIN could not be reset with a link");
            plain_failure(StatusCode::INTERNAL_SERVER_ERROR, "err.server", lang_of(&headers), false)
        }
    }
}

// The tab "Mail" of the settings

/// Saves the mail settings. Every value is checked by its rule, and the encryption against the host: without it only to a
/// mail server on this machine or in the local network. Nothing is saved if one value is refused.
pub async fn mail_settings_save(State(state): State<AppState>, s: AdminSession, Form(f): Form<HashMap<String, String>>) -> Response {
    let outcome = async {
        let mut values: Vec<(String, String)> = Vec::new();
        let mut refused: Vec<(String, String, &'static str)> = Vec::new();
        for key in crate::mail::KEYS {
            // A secret is never shown, so its field comes back empty: empty keeps the value, the box `<key>_clear` takes it away.
            if crate::mail::SECRET_KEYS.contains(key) {
                if f.get(&format!("{key}_clear")).is_some_and(|v| v == "1") {
                    values.push(((*key).to_owned(), String::new()));
                    continue;
                }
                if f.get(*key).is_none_or(String::is_empty) {
                    continue;
                }
            }
            if let Some(raw) = f.get(*key) {
                match crate::mail::check(key, raw) {
                    Ok(v) => values.push(((*key).to_owned(), v)),
                    Err(code) => refused.push(((*key).to_owned(), raw.clone(), code)),
                }
            }
        }
        if refused.is_empty() {
            // The host, port and encryption as they will be after saving.
            let saved = crate::mail::MailSettings::load(&state.store).await?;
            let after = |key: &str, now: String| values.iter().find(|(k, _)| k == key).map_or(now, |(_, v)| v.clone());
            let host = after("mail_host", saved.host);
            let port = after("mail_port", saved.port.to_string()).parse().unwrap_or(25);
            let security = after("mail_security", saved.security);
            if let Err(code) = crate::mail::check_security(&host, port, &security).await {
                refused.push(("mail_security".to_owned(), security, code));
            }
        }
        if refused.is_empty() {
            state.store.save_settings(&values).await?;
            tracing::info!(by = s.user_id, "mail settings saved");
        }
        Ok(state.ui.settings_mail_fragment(&state.store, view(&s), refused.is_empty(), &refused, None).await?)
    }
    .await;
    finish(&s, "/admin/settings?tab=mail", outcome)
}

#[derive(Deserialize)]
pub struct MailTest {
    #[serde(default)]
    to: String,
}

/// Sends a test mail with the saved settings to the typed address and shows what the mail server answered, or why not.
pub async fn mail_test(State(state): State<AppState>, s: AdminSession, Form(f): Form<MailTest>) -> Response {
    let outcome = async {
        let to = f.to.trim();
        if !crate::mail::valid_address(to) {
            return Err(Failure::new(StatusCode::UNPROCESSABLE_ENTITY, "err.invalid_email").at("to"));
        }
        let settings = crate::mail::MailSettings::load(&state.store).await?;
        let cat = Catalog::new(s.lang);
        let mail = crate::mail::Mail { to, subject: cat.t("mail.test_subject"), text: format!("{}\n", cat.t("mail.test_body")), html: None };
        let result = match crate::mail::send(&settings, mail).await {
            Ok(answer) => {
                tracing::info!(by = s.user_id, %answer, "test mail sent");
                (true, format!("{} {answer}", cat.t("mail.test_ok")))
            }
            Err(e) => {
                tracing::warn!(by = s.user_id, error = %e, "test mail failed");
                (false, e.text(s.lang))
            }
        };
        Ok(state.ui.settings_mail_fragment(&state.store, view(&s), false, &[], Some(result)).await?)
    }
    .await;
    finish(&s, "/admin/settings?tab=mail", outcome)
}
