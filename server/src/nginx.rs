// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! nginx in front of David (decided 2026-12-21): `david nginx` writes the site
//! `/etc/nginx/sites-available/david.conf` from `/etc/david.toml` (the name `tls_host`, the certificate `tls_cert`
//! and `tls_key`, the port of `listen`), so that `https://<tls_host>/` reaches David without `:8484`. The switch
//! `nginx = true` also links it into `sites-enabled`; `nginx = false` (the default) leaves it there unlinked and
//! takes away a link of ours. The package runs `david nginx` after every install. The apps keep using the port of
//! David directly; the pairing codes carry it.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use crate::system::FileConfig;

/// The name of the site in `sites-available` and `sites-enabled`.
pub const SITE: &str = "david.conf";

/// The first line of the file, so that a file of somebody else is never overwritten.
const MARK: &str = "# Written by `david nginx` from /etc/david.toml";

/// What `apply` did.
#[derive(Debug, PartialEq, Eq)]
pub struct Applied {
    /// The site file was written (new or changed).
    pub written: bool,
    /// The link in `sites-enabled` exists now.
    pub enabled: bool,
    /// Something changed that nginx has to load.
    pub reload: bool,
}

/// The site for the settings of the file. An error says which setting is missing.
pub fn site(file: &FileConfig) -> Result<String, String> {
    let host = file.tls_host.as_deref().filter(|h| !h.is_empty()).ok_or("tls_host is not set in /etc/david.toml (the name nginx answers to)")?;
    let cert = file.tls_cert.as_ref().ok_or("tls_cert is not set in /etc/david.toml (nginx uses the same certificate as David)")?;
    let key = file.tls_key.as_ref().ok_or("tls_key is not set in /etc/david.toml")?;
    let (upstream, tls) = upstream(file)?;
    let scheme = if tls { "https" } else { "http" };
    let tls_name = if tls {
        format!(
            "        # David's certificate names {host}, not the loopback address.\n        proxy_ssl_server_name on;\n        proxy_ssl_name {host};\n"
        )
    } else {
        String::new()
    };
    Ok(format!(
        "{MARK}; changes here are overwritten.
# Change /etc/david.toml (nginx, tls_host, tls_cert, tls_key, listen) and run `david nginx` instead.
# nginx = true in /etc/david.toml links this file into sites-enabled.

map $http_upgrade $david_connection_upgrade {{
    default upgrade;
    ''      close;
}}

server {{
    listen 80;
    listen [::]:80;
    server_name {host};
    return 301 https://$host$request_uri;
}}

server {{
    listen 443 ssl;
    listen [::]:443 ssl;
    http2 on;
    server_name {host};

    ssl_certificate     {cert};
    ssl_certificate_key {key};

    # Uploads (archives, photos) can be large; David checks the size itself.
    client_max_body_size 0;

    location / {{
        proxy_pass {scheme}://{upstream};
{tls_name}
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto https;
        # WebSocket (/api/v1/ws) and the streaming of audio and video.
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection $david_connection_upgrade;
        proxy_buffering off;
        proxy_request_buffering off;
        proxy_read_timeout 1h;
        proxy_send_timeout 1h;
    }}
}}
",
        cert = cert.display(),
        key = key.display(),
    ))
}

/// Where nginx reaches David on this machine, and whether David speaks TLS there. David listens on the addresses of
/// `listen` (default `127.0.0.1:8484`); anything but loopback is served with TLS.
fn upstream(file: &FileConfig) -> Result<(String, bool), String> {
    let joined = file.as_env("DAVID_LISTEN").unwrap_or_else(|| crate::app::DEFAULT_LISTEN.to_owned());
    let addrs: Vec<SocketAddr> = joined.split(',').map(|a| a.trim().parse::<SocketAddr>().map_err(|_| format!("listen in /etc/david.toml: {a} is no address"))).collect::<Result<_, _>>()?;
    let first = addrs.first().ok_or("listen in /etc/david.toml is empty")?;
    // A wildcard is reached through loopback of the same family; a fixed address as it is.
    let target = match first {
        SocketAddr::V4(a) if a.ip().is_unspecified() => format!("127.0.0.1:{}", a.port()),
        SocketAddr::V6(a) if a.ip().is_unspecified() => format!("[::1]:{}", a.port()),
        other => other.to_string(),
    };
    Ok((target, !first.ip().is_loopback()))
}

/// Writes the site into `available` (only when it changed) and links or unlinks it in `enabled` as `nginx` says.
/// A file or link of the same name that is not ours stays as it is, with an error.
pub fn apply(file: &FileConfig, available: &Path, enabled: &Path) -> Result<Applied, String> {
    let text = site(file)?;
    let target = available.join(SITE);
    let link = enabled.join(SITE);
    let old = std::fs::read_to_string(&target).ok();
    if let Some(old) = &old
        && !old.starts_with(MARK)
    {
        return Err(format!("{} was not written by `david nginx`; it stays as it is (move it away to let David write it)", target.display()));
    }
    let written = old.as_deref() != Some(text.as_str());
    if written {
        std::fs::create_dir_all(available).map_err(|e| format!("{}: {e}", available.display()))?;
        let tmp = available.join(format!(".{SITE}.new"));
        std::fs::write(&tmp, &text).and_then(|()| std::fs::rename(&tmp, &target)).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    let ours = |p: &Path| std::fs::read_link(p).is_ok_and(|to| to == relative_target() || to == target);
    let exists = link.symlink_metadata().is_ok();
    let mut changed_link = false;
    if file.nginx {
        if !exists {
            std::fs::create_dir_all(enabled).map_err(|e| format!("{}: {e}", enabled.display()))?;
            symlink(&relative_target(), &link).map_err(|e| format!("{}: {e}", link.display()))?;
            changed_link = true;
        } else if !ours(&link) {
            return Err(format!("{} exists and is not the link of `david nginx`; it stays as it is", link.display()));
        }
    } else if exists && ours(&link) {
        std::fs::remove_file(&link).map_err(|e| format!("{}: {e}", link.display()))?;
        changed_link = true;
    }
    let enabled_now = link.symlink_metadata().is_ok();
    Ok(Applied { written, enabled: enabled_now, reload: changed_link || (written && enabled_now) })
}

/// The link points into `sites-available` relatively, as `ln -s ../sites-available/...` would.
fn relative_target() -> PathBuf {
    Path::new("../sites-available").join(SITE)
}

#[cfg(unix)]
fn symlink(to: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, link)
}

#[cfg(not(unix))]
fn symlink(_to: &Path, _link: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other("nginx sites are linked on Unix only"))
}

/// `david nginx`: applies the site to `/etc/nginx` and, if something changed and nginx is installed, checks the
/// whole configuration (`nginx -t`) and reloads nginx. Without nginx on the machine it does nothing.
pub fn run(file: &FileConfig) -> u8 {
    let etc = Path::new("/etc/nginx");
    if !etc.is_dir() {
        println!("nginx is not installed (no /etc/nginx); nothing to do");
        return 0;
    }
    let applied = match apply(file, &etc.join("sites-available"), &etc.join("sites-enabled")) {
        Ok(a) => a,
        Err(message) => {
            eprintln!("david nginx: {message}");
            return 1;
        }
    };
    let state = if applied.enabled { "enabled" } else { "not enabled (nginx = false in /etc/david.toml)" };
    println!("{} {}, {state}", if applied.written { "Wrote" } else { "Unchanged:" }, etc.join("sites-available").join(SITE).display());
    if !applied.reload {
        return 0;
    }
    let tested = std::process::Command::new("nginx").arg("-t").status();
    if !tested.is_ok_and(|s| s.success()) {
        eprintln!("david nginx: `nginx -t` failed; nginx was not reloaded and keeps its old configuration");
        return 1;
    }
    match std::process::Command::new("systemctl").args(["reload", "nginx"]).status() {
        Ok(s) if s.success() => {
            println!("nginx reloaded");
            0
        }
        _ => {
            eprintln!("david nginx: reloading nginx failed (systemctl reload nginx)");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(text: &str) -> FileConfig {
        toml::from_str(text).unwrap()
    }

    const SETTINGS: &str = "listen = [\"0.0.0.0:8484\", \"[::]:8484\"]\ntls_cert = \"/c/full.pem\"\ntls_key = \"/c/key.pem\"\ntls_host = \"david.example.org\"\n";

    #[test]
    fn the_site_comes_from_the_name_the_certificate_and_the_port_of_david() {
        let s = site(&file(SETTINGS)).unwrap();
        assert!(s.starts_with(MARK));
        assert!(s.contains("server_name david.example.org;") && s.contains("ssl_certificate     /c/full.pem;") && s.contains("ssl_certificate_key /c/key.pem;"), "{s}");
        assert!(s.contains("proxy_pass https://127.0.0.1:8484;") && s.contains("proxy_ssl_name david.example.org;"), "a wildcard is reached through loopback, with TLS: {s}");
        // Plain HTTP when David listens on loopback only (then it has no TLS).
        let s = site(&file("listen = \"127.0.0.1:9000\"\ntls_cert = \"/c\"\ntls_key = \"/k\"\ntls_host = \"h\"\n")).unwrap();
        assert!(s.contains("proxy_pass http://127.0.0.1:9000;") && !s.contains("proxy_ssl_name"), "{s}");
        let s = site(&file("listen = \"[::]:8484\"\ntls_cert = \"/c\"\ntls_key = \"/k\"\ntls_host = \"h\"\n")).unwrap();
        assert!(s.contains("proxy_pass https://[::1]:8484;"), "{s}");
    }

    #[test]
    fn without_name_or_certificate_there_is_no_site() {
        assert!(site(&file("tls_cert = \"/c\"\ntls_key = \"/k\"\n")).unwrap_err().contains("tls_host"));
        assert!(site(&file("tls_host = \"h\"\ntls_key = \"/k\"\n")).unwrap_err().contains("tls_cert"));
    }

    #[cfg(unix)]
    #[test]
    fn the_switch_links_and_unlinks_the_site_and_nothing_of_somebody_else_is_touched() {
        let dir = tempfile::tempdir().unwrap();
        let (avail, enabled) = (dir.path().join("sites-available"), dir.path().join("sites-enabled"));
        // Off: written, not linked.
        let off = file(SETTINGS);
        assert_eq!(apply(&off, &avail, &enabled).unwrap(), Applied { written: true, enabled: false, reload: false });
        assert!(avail.join(SITE).is_file() && enabled.join(SITE).symlink_metadata().is_err());
        // On: linked, nginx has to load it; a second run changes nothing.
        let on = file(&format!("{SETTINGS}nginx = true\n"));
        assert_eq!(apply(&on, &avail, &enabled).unwrap(), Applied { written: false, enabled: true, reload: true });
        assert_eq!(std::fs::read_link(enabled.join(SITE)).unwrap(), Path::new("../sites-available/david.conf"));
        assert_eq!(apply(&on, &avail, &enabled).unwrap(), Applied { written: false, enabled: true, reload: false });
        // A new name while it is on: written and reloaded.
        let renamed = file(&format!("{}nginx = true\n", SETTINGS.replace("david.example.org", "music.example.org")));
        assert_eq!(apply(&renamed, &avail, &enabled).unwrap(), Applied { written: true, enabled: true, reload: true });
        // Off again: the link goes, the file stays.
        assert_eq!(apply(&off, &avail, &enabled).unwrap(), Applied { written: true, enabled: false, reload: true });
        assert!(enabled.join(SITE).symlink_metadata().is_err() && avail.join(SITE).is_file());
        // A file of somebody else is left alone.
        std::fs::write(avail.join(SITE), "server { }\n").unwrap();
        assert!(apply(&on, &avail, &enabled).unwrap_err().contains("not written by"));
        assert_eq!(std::fs::read_to_string(avail.join(SITE)).unwrap(), "server { }\n");
    }
}
