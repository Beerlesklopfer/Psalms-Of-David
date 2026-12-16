// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Times as UPnP writes them, the title out of DIDL-Lite metadata, and the formats the renderer takes.

use std::time::Duration;

/// What the renderer can play (`GetProtocolInfo`, `SinkProtocolInfo`): everything psalm-audio decodes, over HTTP.
pub const SINK_PROTOCOLS: &[&str] = &[
    "http-get:*:audio/mpeg:*",
    "http-get:*:audio/mp3:*",
    "http-get:*:audio/flac:*",
    "http-get:*:audio/x-flac:*",
    "http-get:*:audio/wav:*",
    "http-get:*:audio/x-wav:*",
    "http-get:*:audio/wave:*",
    "http-get:*:audio/ogg:*",
    "http-get:*:audio/x-ogg:*",
    "http-get:*:application/ogg:*",
    "http-get:*:audio/mp4:*",
    "http-get:*:audio/x-m4a:*",
    "http-get:*:audio/aac:*",
    "http-get:*:audio/x-aac:*",
];

/// `H:MM:SS` (hours not padded), as AVTransport writes positions and durations.
pub fn format_time(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Reads `H:MM:SS`, `H:MM:SS.mmm`, `H:MM:SS.F0/F1`, `MM:SS` or plain seconds.
pub fn parse_time(text: &str) -> Option<Duration> {
    let text = text.trim().trim_start_matches('+');
    let (whole, fraction) = match text.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (text, None),
    };
    let mut seconds: u64 = 0;
    for part in whole.split(':') {
        let v: u64 = part.parse().ok()?;
        seconds = seconds.checked_mul(60)?.checked_add(v)?;
    }
    if whole.split(':').count() > 3 {
        return None;
    }
    let millis = match fraction {
        None | Some("") => 0,
        Some(f) => match f.split_once('/') {
            Some((num, den)) => {
                let (n, d): (u64, u64) = (num.parse().ok()?, den.parse().ok()?);
                if d == 0 || n >= d {
                    return None;
                }
                n * 1000 / d
            }
            None => {
                let digits: String = f.chars().take(3).collect();
                let v: u64 = digits.parse().ok()?;
                v * 10u64.pow(3 - digits.len() as u32)
            }
        },
    };
    Some(Duration::from_secs(seconds) + Duration::from_millis(millis))
}

/// The `dc:title` of the first item in DIDL-Lite metadata, unescaped.
pub fn didl_title(didl: &str) -> Option<String> {
    let start = didl.find("<dc:title")?;
    let open_end = start + didl[start..].find('>')? + 1;
    let close = open_end + didl[open_end..].find("</dc:title>")?;
    let title = crate::soap::unescape(didl[open_end..close].trim());
    (!title.is_empty()).then_some(title)
}

/// The artist of the first item (`upnp:artist`, else `dc:creator`).
pub fn didl_artist(didl: &str) -> Option<String> {
    for tag in ["upnp:artist", "dc:creator"] {
        let open = format!("<{tag}");
        let Some(start) = didl.find(&open) else { continue };
        let Some(gt) = didl[start..].find('>') else { continue };
        let open_end = start + gt + 1;
        let Some(close) = didl[open_end..].find(&format!("</{tag}>")) else { continue };
        let v = crate::soap::unescape(didl[open_end..open_end + close].trim());
        if !v.is_empty() {
            return Some(v);
        }
    }
    None
}

/// A file name extension for the downloaded file, from the content type, else from the URL path. It is only a hint:
/// psalm-audio also looks at the content.
pub fn extension(content_type: Option<&str>, url: &str) -> &'static str {
    let ct = content_type.unwrap_or("").split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    match ct.as_str() {
        "audio/mpeg" | "audio/mp3" | "audio/mpeg3" => return "mp3",
        "audio/flac" | "audio/x-flac" => return "flac",
        "audio/wav" | "audio/x-wav" | "audio/wave" | "audio/vnd.wave" => return "wav",
        "audio/ogg" | "audio/x-ogg" | "application/ogg" | "audio/vorbis" => return "ogg",
        "audio/mp4" | "audio/x-m4a" | "audio/m4a" | "audio/aac" | "audio/x-aac" => return "m4a",
        _ => {}
    }
    let path = url.split(['?', '#']).next().unwrap_or("");
    let ext = path.rsplit('/').next().and_then(|name| name.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("mp3") => "mp3",
        Some("flac") => "flac",
        Some("wav") => "wav",
        Some("ogg" | "oga" | "opus") => "ogg",
        Some("m4a" | "m4b" | "mp4" | "aac") => "m4a",
        _ => "bin",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(format_time(Duration::from_millis(3_723_900)), "1:02:03");
        assert_eq!(format_time(Duration::ZERO), "0:00:00");
        assert_eq!(parse_time("1:02:03"), Some(Duration::from_secs(3723)));
        assert_eq!(parse_time("0:00:12.5"), Some(Duration::from_millis(12_500)));
        assert_eq!(parse_time("00:01:00.250"), Some(Duration::from_millis(60_250)));
        assert_eq!(parse_time("0:00:01.1/4"), Some(Duration::from_millis(1250)));
        assert_eq!(parse_time("2:30"), Some(Duration::from_secs(150)));
        assert_eq!(parse_time("42"), Some(Duration::from_secs(42)));
        assert_eq!(parse_time("abc"), None);
        assert_eq!(parse_time("1:2:3:4"), None);
        assert_eq!(parse_time("0:00:01.4/4"), None);
    }

    #[test]
    fn didl() {
        let d = r#"<DIDL-Lite xmlns:dc="http://purl.org/dc/elements/1.1/"><item id="1"><dc:title>Der Panther</dc:title><dc:creator>Duo Camillo</dc:creator><upnp:artist role="Performer">Duo Camillo</upnp:artist></item></DIDL-Lite>"#;
        assert_eq!(didl_title(d).as_deref(), Some("Der Panther"));
        assert_eq!(didl_artist(d).as_deref(), Some("Duo Camillo"));
        assert_eq!(didl_title("<DIDL-Lite/>"), None);
        assert_eq!(didl_title("<dc:title>Tom &amp; Jerry</dc:title>").as_deref(), Some("Tom & Jerry"));
    }

    #[test]
    fn extensions() {
        assert_eq!(extension(Some("audio/mpeg"), "http://x/a"), "mp3");
        assert_eq!(extension(Some("audio/x-flac; charset=binary"), "http://x/a"), "flac");
        assert_eq!(extension(Some("application/octet-stream"), "http://x/b/song.M4A?t=1"), "m4a");
        assert_eq!(extension(None, "http://x/stream"), "bin");
    }
}
