// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Discogs as a second source for the details and the cover of a CD, beside MusicBrainz (docs/spec-cd-ripping.md, "Discogs").
//!
//! Discogs knows no Disc ID, so it never answers for a disc by itself. It is asked in two ways only (project owner, 2026-12-08):
//!
//! * the barcode of the case is known and MusicBrainz knows nothing of the disc: the releases with that barcode are offered, but
//!   only those with a disc of as many tracks as this one whose lengths fit (`fits`);
//! * a person searches by hand (catalogue number, barcode or words) and chooses a release.
//!
//! A search by title and artist is never made by itself: no guesses. Everything needs the personal access token of the owner
//! (setting `discogs_token`); without it Discogs is not asked at all.
//!
//! This file holds the pure part: the addresses, the reading of the answers and the comparison with the disc. The requests go through
//! `musicbrainz::Lookup` (`Service::Discogs`), so that tests put a fake there; `cdimport` does the asking and the caching.

use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::musicbrainz::{CandTrack, Candidate, Credit};

/// The public API of Discogs (https://www.discogs.com/developers).
pub const DEFAULT_URL: &str = "https://api.discogs.com";
/// Discogs allows 60 requests a minute with a token; one at a time and a little more than a second apart stays below it.
pub const MIN_GAP: Duration = Duration::from_millis(1100);
/// The largest answer of Discogs that is read.
pub const MAX_JSON_BYTES: usize = 4 * 1024 * 1024;
/// How far the length of a track may be from the length on the disc, in milliseconds. Discogs gives lengths in whole seconds, often
/// rounded or taken from the cover; a disc measures to 1/75 s. Five seconds lets the usual rounding through and stops another edition.
pub const TOLERANCE_MS: u64 = 5000;
/// How many releases of one barcode are looked at (each one is a request).
pub const MAX_BARCODE_RELEASES: usize = 5;
/// How many results of a search by hand are shown.
pub const MAX_HITS: usize = 15;

/// The User-Agent: the program and where it comes from, never a name or an address of the owner.
pub fn user_agent() -> String {
    format!("David/{} +https://github.com/Beerlesklopfer/Psalms-Of-David", env!("CARGO_PKG_VERSION"))
}

/// The value of the `Authorization` header.
pub fn auth_value(token: &str) -> String {
    format!("Discogs token={token}")
}

/// Is this a usable access token? Discogs makes them of 40 letters and digits; a little room is left.
pub fn is_token(s: &str) -> bool {
    (8..=200).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// What a search by hand asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Query {
    /// An EAN/UPC with a right check digit (the digits).
    Barcode(String),
    /// A catalogue number: one word with letters and digits, or digits with spaces or dashes that are no barcode (`CDP 7 47065 2`).
    Catno(String),
    /// Words.
    Text(String),
}

impl Query {
    /// What a person typed into the one field: a barcode, else a catalogue number, else words. `None` for too little or too much.
    pub fn of(typed: &str) -> Option<Query> {
        let t = typed.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.chars().count() < 2 || t.chars().count() > 200 || t.chars().any(char::is_control) {
            return None;
        }
        if let Some(code) = crate::gtin::parse(&t) {
            return Some(Query::Barcode(code));
        }
        let has_digit = t.chars().any(|c| c.is_ascii_digit());
        let words = t.split(' ').count();
        let catno_like = t.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '.' | '/'));
        // A number of the label is short and has digits: `SK 47185`, `437 044-2`, `CDP7470652`.
        if has_digit && catno_like && words <= 4 && t.chars().count() <= 24 {
            return Some(Query::Catno(t));
        }
        Some(Query::Text(t))
    }

    /// The part of the cache key.
    pub fn key(&self) -> String {
        match self {
            Query::Barcode(c) => format!("barcode:{c}"),
            Query::Catno(c) => format!("catno:{}", c.to_lowercase()),
            Query::Text(t) => format!("q:{}", t.to_lowercase()),
        }
    }
}

/// Percent-encodes `s` for a query string.
fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The address of a search for releases.
pub fn search_url(base: &str, q: &Query) -> String {
    let (name, value) = match q {
        Query::Barcode(c) => ("barcode", c.as_str()),
        Query::Catno(c) => ("catno", c.as_str()),
        Query::Text(t) => ("q", t.as_str()),
    };
    format!("{base}/database/search?type=release&{name}={}&per_page=25", encode(value))
}

/// The address of one release with its tracks and pictures.
pub fn release_url(base: &str, id: u64) -> String {
    format!("{base}/releases/{id}")
}

/// A Discogs release number as it is accepted: a whole number above 0 that fits the ids Discogs gives.
pub fn is_release_id(id: u64) -> bool {
    (1..=999_999_999).contains(&id)
}

/// A name as Discogs writes it, without its marks: ` (2)` tells apart two artists of the same name, `*` marks a name as credited
/// (an ANV) that differs from the artist's own.
pub fn clean_name(name: &str) -> String {
    let mut n = name.trim().trim_end_matches('*').trim_end().to_owned();
    if let Some(open) = n.rfind(" (")
        && n.ends_with(')')
        && n[open + 2..n.len() - 1].chars().all(|c| c.is_ascii_digit())
        && n.len() > open + 3
    {
        n.truncate(open);
    }
    n.trim().to_owned()
}

/// One result of a search: what a person needs to tell the releases apart.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Hit {
    pub id: u64,
    pub artist: String,
    pub title: String,
    pub year: String,
    pub country: String,
    pub label: String,
    pub catno: String,
    pub format: String,
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}

fn texts(v: &Value, key: &str) -> Vec<String> {
    v.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

/// A year as Discogs gives it (a number or a text; 0 and empty are none).
fn year_of(v: &Value) -> Option<String> {
    let y = match v.get("year")? {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.trim().to_owned(),
        _ => return None,
    };
    (y.len() == 4 && y.bytes().all(|b| b.is_ascii_digit()) && y != "0000").then_some(y)
}

/// The answer of a search: the releases in it (other kinds of result are left out).
pub fn parse_search(json: &str) -> Result<Vec<Hit>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("not JSON: {e}"))?;
    let list = v.get("results").and_then(Value::as_array).ok_or("no list of results in the answer")?;
    Ok(list
        .iter()
        .filter(|r| r.get("type").and_then(Value::as_str).is_none_or(|t| t == "release"))
        .filter_map(|r| {
            let id = r.get("id").and_then(Value::as_u64).filter(|id| is_release_id(*id))?;
            let whole = text(r, "title")?;
            // The title of a result is "Artist - Title".
            let (artist, title) = match whole.split_once(" - ") {
                Some((a, t)) => (clean_name(a), t.trim().to_owned()),
                None => (String::new(), whole),
            };
            Some(Hit {
                id,
                artist,
                title,
                year: year_of(r).unwrap_or_default(),
                country: text(r, "country").unwrap_or_default(),
                label: texts(r, "label").into_iter().next().unwrap_or_default(),
                catno: text(r, "catno").filter(|c| c != "none").unwrap_or_default(),
                format: texts(r, "format").join(", "),
            })
        })
        .take(MAX_HITS)
        .collect())
}

/// One track of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub title: String,
    pub length_ms: Option<u64>,
}

/// A release, read: its discs with their real tracks, and its picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub id: u64,
    pub title: String,
    pub credits: Vec<Credit>,
    pub year: Option<String>,
    pub date: Option<String>,
    pub barcode: Option<String>,
    /// The tracks by disc, in the order of the release (a release of one CD has one list).
    pub discs: Vec<Vec<Track>>,
    /// The address of the picture: the primary one, else the first.
    pub image: Option<String>,
    /// Discogs files the release under the style "Audiobook" (genre "Non-Music").
    pub audiobook: bool,
}

/// `4:35`, `1:02:03` or `275` as milliseconds; empty or rubbish is none.
pub fn parse_duration(d: &str) -> Option<u64> {
    let parts: Vec<&str> = d.trim().split(':').collect();
    if parts.is_empty() || parts.len() > 3 || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) || p.len() > 4) {
        return None;
    }
    let secs = parts.iter().try_fold(0u64, |acc, p| p.parse::<u64>().ok().map(|n| acc * 60 + n))?;
    (secs > 0).then_some(secs * 1000)
}

/// The disc of a position: `1-3`, `CD2-3`, `2.3` (disc 2), else none (`3`, `A1`, empty).
fn disc_of(position: &str) -> Option<u32> {
    let p = position.trim();
    let (head, tail) = p.split_once(['-', '.'])?;
    let digits = head.trim_start_matches(|c: char| c.is_ascii_alphabetic()).trim();
    if tail.trim().is_empty() || !tail.trim().chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    digits.parse::<u32>().ok().filter(|n| (1..=99).contains(n))
}

/// The artists of a release (or a track) as credits: the name as credited (`anv`) if there is one, without the marks of Discogs, and
/// the joining text (`,` becomes `, `, a word gets spaces round it).
fn credits_of(list: Option<&Value>) -> Vec<Credit> {
    let Some(list) = list.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Credit> = list
        .iter()
        .filter_map(|a| {
            let name = text(a, "anv").or_else(|| text(a, "name")).map(|n| clean_name(&n)).filter(|n| !n.is_empty())?;
            let join = a.get("join").and_then(Value::as_str).unwrap_or("").trim();
            let join = match join {
                "" => " & ".to_owned(),
                "," => ", ".to_owned(),
                j => format!(" {j} "),
            };
            Some(Credit { name, join })
        })
        .collect();
    if let Some(last) = out.last_mut() {
        last.join.clear();
    }
    out
}

/// The credits as one text: `Anne-Sophie Mutter & Herbert von Karajan`.
pub fn credit_text(credits: &[Credit]) -> String {
    credits.iter().map(|c| format!("{}{}", c.name, c.join)).collect::<String>().trim().to_owned()
}

/// The answer for `/releases/<id>`. Headings (`type_` heading) are not tracks and are left out. An index (`type_` index, a work
/// with its movements) is not a track of its own: its sub-tracks are, each titled "Work: Movement". A track with sub-tracks (a medley
/// on one track) is one track, under its own title. Tracks are put on their disc by their position (`2-5` is on CD 2).
pub fn parse_release(json: &str) -> Result<Release, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("not JSON: {e}"))?;
    let id = v.get("id").and_then(Value::as_u64).filter(|id| is_release_id(*id)).ok_or("no release id in the answer")?;
    let title = text(&v, "title").ok_or("no title in the answer")?;
    let mut flat: Vec<(Option<u32>, Track)> = Vec::new();
    for t in v.get("tracklist").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default() {
        let kind = t.get("type_").and_then(Value::as_str).unwrap_or("track");
        let own = text(t, "title").unwrap_or_default();
        match kind {
            "heading" => {}
            "index" => {
                for sub in t.get("sub_tracks").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default() {
                    if sub.get("type_").and_then(Value::as_str).is_some_and(|k| k != "track") {
                        continue;
                    }
                    let part = text(sub, "title").unwrap_or_default();
                    let title = match (own.is_empty(), part.is_empty()) {
                        (false, false) => format!("{own}: {part}"),
                        (true, _) => part,
                        (false, true) => own.clone(),
                    };
                    let position = text(sub, "position").unwrap_or_default();
                    flat.push((disc_of(&position), Track { title, length_ms: text(sub, "duration").and_then(|d| parse_duration(&d)) }));
                }
            }
            _ => {
                let position = text(t, "position").unwrap_or_default();
                flat.push((disc_of(&position), Track { title: own, length_ms: text(t, "duration").and_then(|d| parse_duration(&d)) }));
            }
        }
    }
    // Several discs only when every track names one; else the whole list is one disc.
    let discs: Vec<Vec<Track>> = if !flat.is_empty() && flat.iter().all(|(d, _)| d.is_some()) {
        let mut numbers: Vec<u32> = flat.iter().filter_map(|(d, _)| *d).collect();
        numbers.sort_unstable();
        numbers.dedup();
        numbers.iter().map(|n| flat.iter().filter(|(d, _)| *d == Some(*n)).map(|(_, t)| t.clone()).collect()).collect()
    } else if flat.is_empty() {
        Vec::new()
    } else {
        vec![flat.into_iter().map(|(_, t)| t).collect()]
    };
    let images = v.get("images").and_then(Value::as_array).cloned().unwrap_or_default();
    let image = images
        .iter()
        .find(|i| i.get("type").and_then(Value::as_str) == Some("primary"))
        .or(images.first())
        .and_then(|i| text(i, "uri"))
        .filter(|u| u.starts_with("https://"));
    let barcode = v
        .get("identifiers")
        .and_then(Value::as_array)
        .and_then(|list| list.iter().filter(|i| i.get("type").and_then(Value::as_str) == Some("Barcode")).find_map(|i| text(i, "value").and_then(|b| crate::gtin::parse(&b))));
    let styles: Vec<String> = texts(&v, "styles").into_iter().chain(texts(&v, "genres")).map(|s| s.to_lowercase()).collect();
    Ok(Release {
        id,
        title,
        credits: credits_of(v.get("artists")),
        year: year_of(&v),
        date: text(&v, "released").filter(|d| !d.starts_with('0')),
        barcode,
        discs,
        image,
        audiobook: styles.iter().any(|s| s == "audiobook"),
    })
}

/// The lengths of the tracks of a disc in milliseconds, from its table of contents (75 sectors a second).
pub fn toc_lengths_ms(toc: &crate::musicbrainz::Toc) -> Vec<u64> {
    let mut ends: Vec<u32> = toc.starts_lba.iter().skip(1).copied().collect();
    ends.push(toc.leadout_lba);
    toc.starts_lba.iter().zip(ends).map(|(s, e)| u64::from(e.saturating_sub(*s)) * 1000 / 75).collect()
}

/// Do the tracks of a disc of the release fit the disc? As many tracks, and every track whose length Discogs gives within
/// `TOLERANCE_MS` of the length on the disc. A track without a length cannot be compared and does not count against the release; the
/// barcode and the number of tracks are then what speaks for it.
pub fn fits(tracks: &[Track], disc_ms: &[u64]) -> bool {
    tracks.len() == disc_ms.len() && tracks.iter().zip(disc_ms).all(|(t, d)| t.length_ms.is_none_or(|l| l.abs_diff(*d) <= TOLERANCE_MS))
}

impl Release {
    /// The numbers of tracks of the discs, for a person: `12` or `12 + 14`.
    pub fn counts(&self) -> String {
        self.discs.iter().map(|d| d.len().to_string()).collect::<Vec<_>>().join(" + ")
    }

    /// The release as a candidate, with the disc chosen by `pick` (its number, from 1) and its tracks; without a disc, with no tracks.
    pub fn candidate(&self, pick: Option<usize>) -> Candidate {
        let tracks: Vec<CandTrack> = pick
            .and_then(|i| self.discs.get(i.checked_sub(1)?))
            .map(|d| d.iter().enumerate().map(|(i, t)| CandTrack { number: i as u32 + 1, title: t.title.clone(), length_ms: t.length_ms }).collect())
            .unwrap_or_default();
        Candidate {
            release_id: self.id.to_string(),
            title: self.title.clone(),
            author: credit_text(&self.credits),
            narrators: Vec::new(),
            credits: self.credits.clone(),
            date: self.date.clone(),
            year: self.year.clone(),
            barcode: self.barcode.clone(),
            language: None,
            disc: pick.map(|p| p as u32),
            discs_total: self.discs.len().max(1) as u32,
            disc_id_matched: false,
            tracks,
            cover_available: self.image.is_some(),
            audiobook: self.audiobook,
            from_cd_text: false,
            from_discogs: true,
        }
    }

    /// The disc (from 1) with exactly `count` tracks; with several such discs the first.
    pub fn disc_with(&self, count: usize) -> Option<usize> {
        self.discs.iter().position(|d| d.len() == count).map(|i| i + 1)
    }

    /// The release as a candidate for this disc if one of its discs fits it (`fits`), else none.
    pub fn matching(&self, disc_ms: &[u64]) -> Option<Candidate> {
        let i = self.discs.iter().position(|d| fits(d, disc_ms))?;
        Some(self.candidate(Some(i + 1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE: &str = include_str!("../tests/data/discogs-release.json");
    const SEARCH: &str = include_str!("../tests/data/discogs-search.json");

    #[test]
    fn the_marks_of_discogs_are_taken_off_names() {
        assert_eq!(clean_name("Herbert von Karajan (2)"), "Herbert von Karajan");
        assert_eq!(clean_name("Karajan*"), "Karajan");
        assert_eq!(clean_name("Boney M. (12)*"), "Boney M.");
        assert_eq!(clean_name("Area (2) (Live)"), "Area (2) (Live)");
        assert_eq!(clean_name("Sade (1984)"), "Sade");
        assert_eq!(clean_name("  The Band  "), "The Band");
    }

    #[test]
    fn what_was_typed_decides_what_is_searched() {
        assert_eq!(Query::of("4 010276 005247"), Some(Query::Barcode("4010276005247".into())));
        assert_eq!(Query::of("SK 47185"), Some(Query::Catno("SK 47185".into())));
        assert_eq!(Query::of("437 044-2"), Some(Query::Catno("437 044-2".into())));
        assert_eq!(Query::of("Ken Follett Sturz der Titanen"), Some(Query::Text("Ken Follett Sturz der Titanen".into())));
        assert_eq!(Query::of("Abba Gold"), Some(Query::Text("Abba Gold".into())));
        assert_eq!(Query::of("x"), None);
        assert_eq!(search_url("https://d", &Query::Text("a b&c".into())), "https://d/database/search?type=release&q=a%20b%26c&per_page=25");
        assert_eq!(search_url("https://d", &Query::Barcode("4010276005247".into())), "https://d/database/search?type=release&barcode=4010276005247&per_page=25");
        assert_eq!(release_url("https://d", 42), "https://d/releases/42");
    }

    #[test]
    fn durations_and_positions_are_read() {
        assert_eq!(parse_duration("4:35"), Some(275_000));
        assert_eq!(parse_duration("1:02:03"), Some(3_723_000));
        assert_eq!(parse_duration(""), None);
        assert_eq!(parse_duration("4:3x"), None);
        assert_eq!(parse_duration("0:00"), None);
        assert_eq!((disc_of("1-3"), disc_of("CD2-3"), disc_of("2.3"), disc_of("3"), disc_of("A1"), disc_of("")), (Some(1), Some(2), Some(2), None, None, None));
    }

    #[test]
    fn a_release_has_its_real_tracks_its_discs_and_its_primary_picture() {
        let r = parse_release(RELEASE).unwrap();
        assert_eq!((r.id, r.title.as_str(), credit_text(&r.credits).as_str()), (1234567, "Die Zauberflöte (Auszüge)", "Wiener Philharmoniker & Herbert von Karajan"));
        assert_eq!((r.year.as_deref(), r.barcode.as_deref()), (Some("1991"), Some("4010276005247")));
        // Disc 1: a heading is left out, an index is its movements, a medley is one track. Disc 2 has one track.
        assert_eq!(r.discs.len(), 2);
        let titles: Vec<&str> = r.discs[0].iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["Ouvertüre", "Akt 1: Der Vogelfänger bin ich ja", "Akt 1: Dies Bildnis ist bezaubernd schön"]);
        assert_eq!(r.discs[0].iter().map(|t| t.length_ms).collect::<Vec<_>>(), [Some(120_000), Some(121_000), Some(118_000)]);
        assert_eq!(r.discs[1].len(), 1);
        assert_eq!(r.image.as_deref(), Some("https://i.discogs.com/primary.jpg"));
        assert_eq!(r.counts(), "3 + 1");
        let c = r.candidate(r.disc_with(3));
        assert_eq!((c.disc, c.discs_total, c.tracks.len(), c.from_discogs, c.release_id.as_str()), (Some(1), 2, 3, true, "1234567"));
    }

    #[test]
    fn only_a_disc_with_as_many_tracks_and_fitting_lengths_matches() {
        let r = parse_release(RELEASE).unwrap();
        assert!(r.matching(&[120_000, 121_000, 118_000]).is_some());
        assert!(r.matching(&[124_000, 117_000, 122_900]).is_some(), "within five seconds each");
        assert!(r.matching(&[126_000, 121_000, 118_000]).is_none(), "six seconds off");
        assert!(r.matching(&[120_000, 121_000]).is_none(), "another number of tracks");
        let one = r.matching(&[599_000]).unwrap();
        assert_eq!((one.disc, one.tracks.len()), (Some(2), 1));
        // Lengths that Discogs does not give are not held against a release.
        let mut bare = r.clone();
        for t in &mut bare.discs[0] {
            t.length_ms = None;
        }
        assert!(bare.matching(&[10_000, 20_000, 30_000]).is_some());
    }

    #[test]
    fn a_search_gives_the_releases_with_their_details() {
        let hits = parse_search(SEARCH).unwrap();
        assert_eq!(hits.len(), 2, "the master is left out");
        assert_eq!((hits[0].id, hits[0].artist.as_str(), hits[0].title.as_str(), hits[0].year.as_str()), (1234567, "Herbert von Karajan", "Die Zauberflöte (Auszüge)", "1991"));
        assert_eq!((hits[0].catno.as_str(), hits[0].label.as_str(), hits[0].format.as_str()), ("431 080-2", "Deutsche Grammophon", "CD, Album"));
        assert!(parse_search("{}").is_err() && parse_search("no").is_err());
    }

    #[test]
    fn the_user_agent_names_no_person() {
        let ua = user_agent();
        assert!(ua.starts_with("David/") && ua.contains("github.com") && !ua.contains('@'), "{ua}");
        assert!(is_token("AbCdEf0123456789AbCdEf0123456789AbCdEf01") && !is_token("short") && !is_token("with space inside it"));
    }
}
