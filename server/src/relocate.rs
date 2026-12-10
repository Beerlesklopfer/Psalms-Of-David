// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Moves albums that are really audiobooks out of the music folders into the audiobook folder
//! (project owner, 2026-10-28: "David muss, wenn es ein Hörbuch erkennt, es auch nach Audiobooks
//! verschieben"). An album counts as an audiobook when the genre tag of its first file says so. It
//! goes to `<audiobook folder>/<author>/<title>`, named by its tags, and the book keeps its id, so
//! the listening progress stays. `plan` only looks; nothing moves before `execute`.
//! The other way, `plan_to_music`: an album that the import took for an audiobook but is music (project owner,
//! 2026-12-08: "Der Messias ist kein Hörbuch") goes to `<music folder>/<artist>/<title>`, also with its id.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::store::Store;

/// Does the genre tag contain one of the words that make an album an audiobook? The words are a
/// setting (`audiobook_genres`), already in lower case.
pub fn is_audiobook_genre(genre: &str, words: &[String]) -> bool {
    let g = genre.to_lowercase();
    words.iter().any(|w| g.contains(w.as_str()))
}

/// What would happen to one album. Albums of one work that are split into CDs (`Title (CD 1)`,
/// `Title CD2`, ...) are put together: they become one audiobook `Author/Title` with a folder `CD n`
/// for each disc, and the book of the first disc stays (with its id and progress).
#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub id: i64,
    pub genre: String,
    pub author: String,
    /// The title of the book it ends up in (without a CD number if CDs are put together).
    pub title: String,
    pub from: PathBuf,
    /// Where this album's folder goes: `<audiobook folder>/Author/Title`, or `.../Title/CD n`.
    pub to: PathBuf,
    /// The place of the book below the audiobook folder (`Author/Title`), as the database keeps it.
    pub new_folder: String,
    /// The disc this album becomes when CDs are put together.
    pub disc: Option<i64>,
    /// The book that remains: this one, or the first disc of the group.
    pub keep: i64,
    /// Why it cannot be moved; the album stays where it is.
    pub problem: Option<String>,
    /// The kind the book has afterwards: `music` for `move_to_music`, the kind of the CDs put together by hand (`merge_albums`);
    /// `None`: an audiobook, as `move_to_audiobooks` makes it.
    pub kind: Option<String>,
    /// The folder below `from` that the files lie in, if they lie in one (an album of one CD in `CD 6/`): only that folder moves,
    /// and the files lose it in the library.
    pub inner: Option<String>,
    /// The album stays where and as it is (`merge_albums` with a first album that has CDs already: the others go into it).
    pub stays: bool,
}

/// A name that is safe as one folder name.
fn folder_name(raw: &str) -> Option<String> {
    let cleaned: String = raw.chars().map(|c| if c == '/' || c == '\\' || c == ':' || c.is_control() { '-' } else { c }).collect();
    let cleaned = cleaned.trim().trim_matches('.').trim().to_owned();
    let cleaned: String = cleaned.chars().take(150).collect();
    (!cleaned.is_empty()).then_some(cleaned)
}

/// `CD 3`, `cd3`, `Disc 2`, `Teil 4` -> the number.
fn disc_number(word: &str) -> Option<i64> {
    let w = word.trim().to_lowercase();
    let rest = ["cd", "disc", "disk", "teil"].iter().find_map(|p| w.strip_prefix(p))?;
    let digits = rest.trim().trim_end_matches('.');
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())).then(|| digits.parse().ok()).flatten().filter(|n| *n >= 1)
}

/// A title without its CD number, and the number: `Foo (CD 2)` and `Foo CD02` give `Foo` and 2.
pub(crate) fn strip_disc(title: &str) -> (String, Option<i64>) {
    let t = title.trim();
    let trim = |s: &str| s.trim().trim_end_matches(['-', ',', ' ']).trim().to_owned();
    let bracketed = t.strip_suffix(')').and_then(|x| x.rsplit_once('(')).or_else(|| t.strip_suffix(']').and_then(|x| x.rsplit_once('[')));
    if let Some(inner) = bracketed
        && let Some(n) = disc_number(inner.1)
    {
        return (trim(inner.0), Some(n));
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    if let Some(last) = words.last() {
        if let Some(n) = disc_number(last) {
            return (trim(&words[..words.len() - 1].join(" ")), Some(n));
        }
        if words.len() >= 2
            && last.chars().all(|c| c.is_ascii_digit())
            && let Some(n) = disc_number(&format!("{}{last}", words[words.len() - 2]))
        {
            return (trim(&words[..words.len() - 2].join(" ")), Some(n));
        }
    }
    (t.to_owned(), None)
}

/// The folder of an album on the disk (the folder above its first track, however deep the track lies).
pub(crate) async fn book_dir(store: &Store, library: Option<&Path>, id: i64) -> Option<(PathBuf, PathBuf, bool)> {
    let folder = store.book_folder(id).await.ok()??;
    let tracks = store.tracks_of(id).await.ok()?;
    let first = tracks.first()?;
    let path = crate::api::resolve(store, library, &folder, &first.file).await?;
    let depth = first.file.split('/').count();
    // Tracks in folders of their own (`CD 1/01.mp3`), or on several discs, make merging unsafe.
    let flat = tracks.iter().all(|t| !t.file.contains('/') && t.disc == first.disc);
    Some((path.ancestors().nth(depth)?.to_path_buf(), path, flat))
}

struct Candidate {
    id: i64,
    genre: String,
    author: Option<String>,
    title: String,
    dir: PathBuf,
    dir_name: String,
    flat: bool,
}

/// Looks at the music albums (only `ids` if given) and says which are audiobooks and where they would go.
pub async fn plan(store: &Store, library: Option<&Path>, ids: Option<&[i64]>) -> Result<Vec<Plan>, String> {
    let state = store.import_state().await.map_err(|e| e.to_string())?;
    let root = PathBuf::from(state.roots.first().ok_or("no audiobook folder is set in the import settings")?);
    let music_roots: Vec<PathBuf> = state.music_roots.iter().filter_map(|r| std::fs::canonicalize(r).ok()).collect();
    let words = store.audiobook_genres().await.map_err(|e| e.to_string())?;
    let placeholders = store.placeholder_tags().await.map_err(|e| e.to_string())?;
    let rows = store.admin_book_rows().await.map_err(|e| e.to_string())?;
    let mut found: Vec<Candidate> = Vec::new();
    for row in rows.into_iter().filter(|r| r.kind == "music" && ids.is_none_or(|ids| ids.contains(&r.id))) {
        let Some((dir, first_file, flat)) = book_dir(store, library, row.id).await else { continue };
        let fields = tokio::task::spawn_blocking({
            let f = first_file.clone();
            move || crate::tags::read_fields(&f).unwrap_or_default()
        })
        .await
        .map_err(|e| e.to_string())?;
        let value = |name: &str| fields.iter().find(|(n, _)| n == name).and_then(|(_, v)| v.first()).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
        let genre = value("Genre").unwrap_or_default();
        if !is_audiobook_genre(&genre, &words) && ids.is_none() {
            continue;
        }
        // The author comes from the tags only: the folder above an album is often "Hörbücher" or "Schule".
        let author = placeholders.real(value("AlbumArtist")).or_else(|| placeholders.real(value("TrackArtist")));
        let title = value("AlbumTitle").unwrap_or_else(|| row.title.clone());
        let dir_name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        found.push(Candidate { id: row.id, genre, author, title, dir, dir_name, flat });
    }

    // CDs of one work: the same author and the same title without the CD number.
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, c) in found.iter().enumerate() {
        let key = format!("{}\u{1}{}", c.author.as_deref().unwrap_or("").to_lowercase(), strip_disc(&c.title).0.to_lowercase());
        match groups.iter_mut().find(|g| g.0 == key) {
            Some(g) => g.1.push(i),
            None => groups.push((key, vec![i])),
        }
    }

    let mut plans: Vec<Plan> = Vec::new();
    for (_, members) in groups {
        let first = &found[members[0]];
        // Disc numbers: from the titles, else from the folder names.
        let mut numbered: Vec<(usize, Option<i64>)> = members.iter().map(|&i| (i, strip_disc(&found[i].title).1.or_else(|| strip_disc(&found[i].dir_name).1))).collect();
        let mut seen = std::collections::HashSet::new();
        // Without a CD number on every album, or with a number twice, the albums are copies of each
        // other rather than the CDs of one work: they are not put together.
        let unnumbered = numbered.iter().any(|(_, n)| n.is_none_or(|n| !seen.insert(n)));
        let together = members.len() > 1 && first.author.is_some() && !unnumbered;
        let base = if together { strip_disc(&first.title).0 } else { first.title.clone() };
        numbered.sort_by_key(|(_, n)| *n);
        let keep = found[numbered[0].0].id;
        let mut group_plans: Vec<Plan> = Vec::new();
        for (i, disc) in numbered {
            let c = &found[i];
            let mut plan = Plan {
                id: c.id,
                genre: c.genre.clone(),
                author: c.author.clone().unwrap_or_default(),
                title: base.clone(),
                from: c.dir.clone(),
                to: PathBuf::new(),
                new_folder: String::new(),
                disc: together.then_some(disc).flatten(),
                keep: if together { keep } else { c.id },
                problem: None,
                kind: None,
                inner: None,
                stays: false,
            };
            match (c.author.as_deref().and_then(folder_name), folder_name(&base)) {
                (Some(a), Some(t)) => {
                    plan.new_folder = format!("{a}/{t}");
                    plan.to = if together { root.join(&a).join(&t).join(format!("CD {}", disc.unwrap_or(1))) } else { root.join(&a).join(&t) };
                }
                (None, _) => plan.problem = Some("the tags name no author (AlbumArtist or TrackArtist); set it first".into()),
                _ => plan.problem = Some("the tags give no usable title".into()),
            }
            if plan.problem.is_none() && members.len() > 1 && unnumbered {
                plan.problem = Some("another album has the same author and title but there are no CD numbers: probably a copy, see find_duplicates".into());
            }
            if plan.problem.is_none() && !is_audiobook_genre(&plan.genre, &words) {
                plan.problem = Some("the genre tag does not say audiobook".into());
            }
            if plan.problem.is_none() && together && !c.flat {
                plan.problem = Some("the album has folders or discs of its own, so it cannot be put together with its CDs".into());
            }
            if plan.problem.is_none() {
                plan.problem = blocked(&c.dir, &plan.to, &music_roots, &plans);
            }
            group_plans.push(plan);
        }
        // One blocked CD blocks the whole book: it is moved complete or not at all.
        if let Some(why) = group_plans.iter().find_map(|p| p.problem.clone()).filter(|_| group_plans.len() > 1) {
            for p in group_plans.iter_mut().filter(|p| p.problem.is_none()) {
                p.problem = Some(format!("another CD of this book is blocked: {why}"));
            }
        }
        plans.extend(group_plans);
    }
    plans.sort_by_key(|p| p.id);
    Ok(plans)
}

/// The title of the first CD without the number at its end (`Die schönsten Heimatlieder 1` -> `Die schönsten Heimatlieder`).
fn without_number(title: &str) -> String {
    let t = title.trim();
    let stripped = t.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
    if stripped.is_empty() || stripped.len() == t.len() { t.to_owned() } else { stripped.trim_end_matches(['-', ',', ':']).trim_end().to_owned() }
}

/// Puts albums together as the CDs of one work, **with the CD numbers the caller gives** (project owner, 2026-10-30: "we cannot set a CD number by hand").
/// `discs` has one number for every album of `ids`, else they are 1, 2, 3 ... in the order of `ids`. The book of the first album remains (its id, its
/// progress, its owner); the others go into it. The folders move to `<folder above the first album>/<Title>/CD n`. Author and title are the ones
/// given, else the author of the first album and its title without the number. Nothing moves before `execute`.
pub async fn plan_merge(store: &Store, library: Option<&Path>, ids: &[i64], discs: Option<&[i64]>, author: Option<&str>, title: Option<&str>) -> Result<Vec<Plan>, String> {
    if ids.len() < 2 {
        return Err("a work of several CDs needs at least two albums".into());
    }
    let mut sorted = ids.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() != ids.len() {
        return Err("an album is named twice".into());
    }
    if let Some(d) = discs {
        let mut nums = d.to_vec();
        nums.sort_unstable();
        nums.dedup();
        if d.len() != ids.len() || nums.len() != d.len() || d.iter().any(|n| !(1..=99).contains(n)) {
            return Err("discs holds one number from 1 to 99 for every album, each number once".into());
        }
    }
    let rows = store.admin_book_rows().await.map_err(|e| e.to_string())?;
    let mut picked = Vec::new();
    for id in ids {
        picked.push(rows.iter().find(|r| r.id == *id).ok_or_else(|| format!("no album with the id {id}"))?);
    }
    // The work gets the kind of the first album: a CD read as music that goes into an audiobook becomes a part of it.
    let kind = picked[0].kind.clone();
    let shapes: Vec<Shape> = {
        let mut v = Vec::new();
        for id in ids {
            v.push(shape(store, *id).await);
        }
        v
    };
    // A first album with CDs of its own stays as it is, and the others go into it as further CDs.
    let into_work = matches!(shapes[0], Shape::Discs | Shape::DiscFolders(_));
    if !into_work && picked.iter().any(|r| r.kind != kind) {
        return Err("the albums are of different kinds (audiobook and music)".into());
    }
    let state = store.import_state().await.map_err(|e| e.to_string())?;
    let roots: Vec<PathBuf> = (if into_work {
        state.roots.iter().chain(state.music_roots.iter()).collect::<Vec<_>>()
    } else if kind == "music" {
        state.music_roots.iter().collect()
    } else {
        state.roots.iter().collect()
    })
    .into_iter()
    .filter_map(|r| std::fs::canonicalize(r).ok())
    .collect();
    let author = author.map(str::trim).filter(|a| !a.is_empty()).map(str::to_owned).unwrap_or_else(|| picked[0].author.clone());
    let title = title.map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned).unwrap_or_else(|| without_number(&picked[0].title));
    let title_dir = folder_name(&title).ok_or("the title gives no usable folder name")?;
    let first_folder = store.book_folder(ids[0]).await.map_err(|e| e.to_string())?.ok_or("no such album")?;
    let parent_rel = first_folder.rsplit_once('/').map(|(p, _)| p.to_owned()).unwrap_or_default();
    let new_folder = if into_work {
        first_folder.clone()
    } else if parent_rel.is_empty() {
        title_dir.clone()
    } else {
        format!("{parent_rel}/{title_dir}")
    };
    // The CDs the work has already: a CD that goes into it needs another number.
    let taken: std::collections::BTreeSet<i64> = if into_work {
        store.tracks_of(ids[0]).await.map_err(|e| e.to_string())?.iter().map(|t| t.disc).collect()
    } else {
        Default::default()
    };
    let mut plans: Vec<Plan> = Vec::new();
    let mut base: Option<PathBuf> = None;
    for (i, id) in ids.iter().enumerate() {
        let Some((dir, _, _)) = book_dir(store, library, *id).await else {
            return Err(format!("the files of album {id} cannot be found on the disk"));
        };
        let base_dir = base
            .get_or_insert_with(|| if into_work { dir.clone() } else { dir.parent().map(|p| p.join(&title_dir)).unwrap_or_else(|| PathBuf::from(&title_dir)) })
            .clone();
        let disc = discs.map_or(i as i64 + 1, |d| d[i]);
        let stays = into_work && i == 0;
        // An album of several CDs in folders of their own (`CD 5/`, `CD 6/`) goes into the work folder by folder, each with the number of its tracks.
        if into_work && i > 0 && let Shape::DiscFolders(folders) = &shapes[i] {
            for (sub, disc) in folders {
                let to = base_dir.join(format!("CD {disc}"));
                let from = dir.join(sub);
                let problem = if taken.contains(disc) { Some(format!("the work has a CD {disc} already")) } else { blocked(&from, &to, &roots, &plans) };
                plans.push(Plan {
                    id: *id,
                    genre: String::new(),
                    author: author.clone(),
                    title: title.clone(),
                    from,
                    to,
                    new_folder: new_folder.clone(),
                    disc: Some(*disc),
                    keep: ids[0],
                    problem,
                    kind: Some(kind.clone()),
                    inner: Some(sub.clone()),
                    stays: false,
                });
            }
            continue;
        }
        let (from, inner) = match &shapes[i] {
            Shape::OneFolder(sub) => (dir.join(sub), Some(sub.clone())),
            _ => (dir.clone(), None),
        };
        let mut plan = Plan {
            id: *id,
            genre: String::new(),
            author: author.clone(),
            title: title.clone(),
            from: from.clone(),
            to: if stays { dir.clone() } else { base_dir.join(format!("CD {disc}")) },
            new_folder: new_folder.clone(),
            disc: Some(disc),
            keep: ids[0],
            problem: None,
            kind: Some(kind.clone()),
            inner,
            stays,
        };
        plan.problem = if stays {
            None
        } else if matches!(shapes[i], Shape::Discs | Shape::DiscFolders(_)) {
            Some("the album has CDs of its own; only the first album may have them (the others go into it)".into())
        } else if taken.contains(&disc) {
            Some(format!("the work has a CD {disc} already"))
        } else {
            blocked(&from, &plan.to, &roots, &plans)
        };
        plans.push(plan);
    }
    // One blocked CD blocks the whole work: it is put together complete or not at all.
    if let Some(why) = plans.iter().find_map(|p| p.problem.clone()) {
        for p in plans.iter_mut().filter(|p| p.problem.is_none()) {
            p.problem = Some(format!("another CD of this work is blocked: {why}"));
        }
    }
    Ok(plans)
}

/// How the files of an album lie: straight in its folder, all in one folder below it (`CD 6/`, one CD), or on several CDs or folders.
#[derive(Debug, PartialEq, Eq)]
enum Shape {
    Flat,
    OneFolder(String),
    /// Several CDs, each in a folder of its own straight below the album: (folder, disc).
    DiscFolders(Vec<(String, i64)>),
    Discs,
}

async fn shape(store: &Store, id: i64) -> Shape {
    let Ok(tracks) = store.tracks_of(id).await else { return Shape::Discs };
    let Some(first) = tracks.first() else { return Shape::Discs };
    let folder_of = |file: &str| file.rsplit_once('/').map(|(dir, _)| dir.to_owned()).filter(|dir| !dir.contains('/'));
    if tracks.iter().all(|t| !t.file.contains('/')) {
        return if tracks.iter().all(|t| t.disc == first.disc) { Shape::Flat } else { Shape::Discs };
    }
    // Every file one folder deep, and every folder holds one CD that no other folder holds.
    let mut folders: Vec<(String, i64)> = Vec::new();
    for t in &tracks {
        let Some(sub) = folder_of(&t.file) else { return Shape::Discs };
        match folders.iter().find(|(f, _)| *f == sub) {
            Some((_, d)) if *d != t.disc => return Shape::Discs,
            Some(_) => {}
            None if folders.iter().any(|(_, d)| *d == t.disc) => return Shape::Discs,
            None => folders.push((sub, t.disc)),
        }
    }
    folders.sort_by_key(|(_, d)| *d);
    if folders.len() == 1 {
        Shape::OneFolder(folders.remove(0).0)
    } else {
        Shape::DiscFolders(folders)
    }
}

/// Why `from` cannot go to `to`, if it cannot.
fn blocked(from: &Path, to: &Path, source_roots: &[PathBuf], earlier: &[Plan]) -> Option<String> {
    blocked_from(from, to, source_roots, "a music folder", earlier)
}

/// Why `from` cannot go to `to`, if it cannot; `source` names the folders it has to lie in (`a music folder`).
fn blocked_from(from: &Path, to: &Path, source_roots: &[PathBuf], source: &str, earlier: &[Plan]) -> Option<String> {
    let real = std::fs::canonicalize(from).ok()?;
    if !source_roots.iter().any(|r| real.starts_with(r)) {
        return Some(format!("the album does not lie in {source}"));
    }
    if to.exists() {
        return Some(format!("{} exists already", to.display()));
    }
    if earlier.iter().any(|p| p.problem.is_none() && p.to == to) {
        return Some("another album would go to the same place".into());
    }
    let parent = from.parent()?;
    if !crate::access::may(parent, crate::access::WRITE | crate::access::ENTER) {
        return Some(format!("the server may not change {} (see the warning about rights)", parent.display()));
    }
    let mut existing = to.parent();
    while let Some(p) = existing {
        if p.exists() {
            break;
        }
        existing = p.parent();
    }
    match existing {
        Some(p) if crate::access::may(p, crate::access::WRITE | crate::access::ENTER) => None,
        Some(p) => Some(format!("the server may not write in {} (see the warning about rights)", p.display())),
        None => Some("the target folder cannot be reached".into()),
    }
}

/// Looks at the audiobooks of `ids` that are music and says where they would go: `<first music folder>/<artist>/<title>`, named by
/// their tags (AlbumArtist, else TrackArtist; AlbumTitle). The whole folder moves, with discs or folders of its own; nothing is put
/// together. Only albums named by id: which album is music is the family's decision, no genre word decides it. Nothing moves before `execute`.
pub async fn plan_to_music(store: &Store, library: Option<&Path>, ids: &[i64]) -> Result<Vec<Plan>, String> {
    if ids.is_empty() {
        return Err("ids is required: the albums that are music".into());
    }
    let state = store.import_state().await.map_err(|e| e.to_string())?;
    let root = PathBuf::from(state.music_roots.first().ok_or("no music folder is set in the import settings")?);
    let book_roots: Vec<PathBuf> = state.roots.iter().filter_map(|r| std::fs::canonicalize(r).ok()).collect();
    let placeholders = store.placeholder_tags().await.map_err(|e| e.to_string())?;
    let rows = store.admin_book_rows().await.map_err(|e| e.to_string())?;
    let mut plans: Vec<Plan> = Vec::new();
    for id in ids {
        let row = rows.iter().find(|r| r.id == *id).ok_or_else(|| format!("no album with the id {id}"))?;
        let mut plan = Plan {
            id: *id,
            genre: String::new(),
            author: row.author.clone(),
            title: row.title.clone(),
            from: PathBuf::new(),
            to: PathBuf::new(),
            new_folder: String::new(),
            disc: None,
            keep: *id,
            problem: None,
            kind: Some("music".into()),
            inner: None,
            stays: false,
        };
        if row.kind != "audiobook" {
            plan.problem = Some(format!("the album is {} already, not an audiobook", row.kind));
            plans.push(plan);
            continue;
        }
        let Some((dir, first_file, _)) = book_dir(store, library, *id).await else {
            plan.problem = Some("the files of the album cannot be found on the disk".into());
            plans.push(plan);
            continue;
        };
        let fields = tokio::task::spawn_blocking(move || crate::tags::read_fields(&first_file).unwrap_or_default()).await.map_err(|e| e.to_string())?;
        let value = |name: &str| fields.iter().find(|(n, _)| n == name).and_then(|(_, v)| v.first()).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
        plan.genre = value("Genre").unwrap_or_default();
        let author = placeholders.real(value("AlbumArtist")).or_else(|| placeholders.real(value("TrackArtist")));
        plan.title = value("AlbumTitle").unwrap_or_else(|| row.title.clone());
        plan.from = dir.clone();
        match (author.as_deref().and_then(folder_name), folder_name(&plan.title)) {
            (Some(a), Some(t)) => {
                plan.author = author.clone().unwrap_or_default();
                plan.new_folder = format!("{a}/{t}");
                plan.to = root.join(&a).join(&t);
                plan.problem = blocked_from(&dir, &plan.to, &book_roots, "an audiobook folder", &plans);
            }
            (None, _) => plan.problem = Some("the tags name no artist (AlbumArtist or TrackArtist); set it first".into()),
            _ => plan.problem = Some("the tags give no usable title".into()),
        }
        plans.push(plan);
    }
    Ok(plans)
}

/// Moves one book: a single album, or all the CDs of a work (`members` share `keep`). The folders
/// move first; if one cannot, or the database cannot follow, the ones already moved go back.
pub async fn execute(store: &Store, members: &[&Plan]) -> Result<(), String> {
    if let Some(problem) = members.iter().find_map(|p| p.problem.as_ref()) {
        return Err(problem.clone());
    }
    let _library = store.library_lock.lock().await;
    let mut moved: Vec<&Plan> = Vec::new();
    // A CD whose folder becomes the folder of the work (`X` -> `X/CD 1`) moves first, before the other CDs go into `X`.
    let mut order: Vec<&Plan> = members.to_vec();
    order.sort_by_key(|p| !p.to.starts_with(&p.from));
    for plan in order.into_iter().filter(|p| !p.stays) {
        let (from, to) = (plan.from.clone(), plan.to.clone());
        let result = tokio::task::spawn_blocking(move || move_dir(&from, &to)).await.map_err(|e| e.to_string())?;
        if let Err(e) = result {
            undo(&moved).await;
            return Err(e);
        }
        moved.push(plan);
    }
    let first = members[0];
    let outcome = if first.disc.is_none() {
        store.relocate_book(first.id, &first.new_folder, &first.author, &first.title, first.kind.as_deref().unwrap_or("audiobook")).await
    } else {
        // The album that stays keeps its CDs as they are; the others become CDs of it.
        let discs: Vec<crate::scan::MergedDisc> =
            members.iter().filter(|p| !p.stays).map(|p| crate::scan::MergedDisc { id: p.id, disc: p.disc.unwrap_or(1), inner: p.inner.clone() }).collect();
        store.merge_books(first.keep, &discs, &first.new_folder, &first.author, &first.title, first.kind.as_deref().unwrap_or("audiobook")).await
    };
    if let Err(e) = outcome {
        undo(&moved).await;
        return Err(format!("database: {e}"));
    }
    for plan in &moved {
        prune_empty_parents(store, &plan.from).await;
    }
    Ok(())
}

/// What a rename would do to one album: the folder is only the filing (the ID tags decide author and title,
/// project owner 2026-10-28), but it is kept as `<import folder>/.../Author/Title`, so a new author or title
/// means a new place. Only the place changes; author and title stay as the tags say, and the id stays with
/// the listening progress.
#[derive(Debug, Clone, Serialize)]
pub struct Rename {
    pub id: i64,
    pub author: String,
    pub title: String,
    pub from: PathBuf,
    pub to: PathBuf,
    /// The place of the album below its import folder, as the database keeps it.
    pub new_folder: String,
    /// Why it cannot be done; nothing changes then.
    pub problem: Option<String>,
    /// The kind the album gets when the move puts it into an import folder of the other kind (music into the
    /// audiobook folder, or back); `None` keeps it.
    pub kind: Option<String>,
}

/// Looks at what renaming an album (a new `author` and/or `title`) would do. Nothing changes before `execute_rename`.
pub async fn plan_rename(store: &Store, library: Option<&Path>, id: i64, author: Option<&str>, title: Option<&str>) -> Result<Rename, String> {
    let row = store.admin_book_row(id).await.map_err(|e| e.to_string())?.ok_or("no such album")?;
    let (dir, _, _) = book_dir(store, library, id).await.ok_or("the files of the album cannot be found on the disk")?;
    let old_folder = store.book_folder(id).await.map_err(|e| e.to_string())?.ok_or("no such album")?;
    let mut names: Vec<String> = old_folder.split('/').map(str::to_owned).collect();
    let mut plan = Rename { id, author: row.author.clone(), title: row.title.clone(), from: dir.clone(), to: dir.clone(), new_folder: old_folder.clone(), problem: None, kind: None };
    // The author and the title of the book are not touched; only the folder names follow what was asked.
    let clean = |what: &str, raw: &str| folder_name(raw).ok_or_else(|| format!("{what} gives no usable folder name"));
    if let Some(t) = title.map(str::trim).filter(|t| !t.is_empty()) {
        let name = clean("the title", t)?;
        *names.last_mut().expect("a folder has a name") = name;
    }
    if let Some(a) = author.map(str::trim).filter(|a| !a.is_empty()) {
        let name = clean("the author", a)?;
        // The author is the folder above the album; an album straight in the import folder gets one.
        if names.len() >= 2 {
            let at = names.len() - 2;
            names[at] = name;
        } else {
            names.insert(0, name);
        }
    }
    plan.new_folder = names.join("/");
    let depth = old_folder.split('/').count();
    let root = dir.ancestors().nth(depth).ok_or("the import folder of the album cannot be found")?.to_path_buf();
    plan.to = names.iter().fold(root.clone(), |p, n| p.join(n));
    check_place(store, &mut plan, &old_folder).await?;
    Ok(plan)
}

/// The folder follows new tags (the window Tags of the pages): a new title names the folder of the album; a new author names the folder
/// above it, but only when that folder was named after the old author (`Author/Title`), so that a folder of the filing like `Schule`
/// stays. `None` when nothing is to move. The plan may carry a problem (the place exists, no right to write); then nothing moves.
pub async fn plan_follow_tags(store: &Store, library: Option<&Path>, id: i64, old: (&str, &str), new: (&str, &str)) -> Result<Option<Rename>, String> {
    let ((old_author, old_title), (new_author, new_title)) = (old, new);
    let title = (new_title != old_title).then_some(new_title);
    let folder = store.book_folder(id).await.map_err(|e| e.to_string())?.ok_or("no such album")?;
    let parts: Vec<&str> = folder.split('/').collect();
    let named_after_author = parts.len() >= 2 && folder_name(old_author).as_deref() == Some(parts[parts.len() - 2]);
    let author = (new_author != old_author && named_after_author).then_some(new_author);
    if title.is_none() && author.is_none() {
        return Ok(None);
    }
    let plan = plan_rename(store, library, id, author, title).await?;
    Ok((plan.problem.as_deref() != Some("nothing to change")).then_some(plan))
}

/// Fills in `problem` of a plan: nothing to change, outside the import folders, inside itself, a place that exists, or no right to write.
async fn check_place(store: &Store, plan: &mut Rename, old_folder: &str) -> Result<(), String> {
    if plan.new_folder == old_folder {
        plan.problem = Some("nothing to change".into());
        return Ok(());
    }
    if plan.to != plan.from {
        let state = store.import_state().await.map_err(|e| e.to_string())?;
        let roots: Vec<PathBuf> = state.roots.iter().chain(state.music_roots.iter()).filter_map(|r| std::fs::canonicalize(r).ok()).collect();
        let real = std::fs::canonicalize(&plan.from).map_err(|e| e.to_string())?;
        plan.problem = if !roots.iter().any(|r| real.starts_with(r)) {
            Some("the album does not lie in an import folder".into())
        } else if plan.to.starts_with(&plan.from) {
            Some("the new place lies inside the old one".into())
        } else if plan.to.exists() {
            Some(format!("{} exists already", plan.to.display()))
        } else {
            blocked_write(&plan.from, &plan.to)
        };
    }
    Ok(())
}

/// What moving a whole branch of the filing would do: every album whose place is `from` or lies below it goes to the same place below `to`
/// (`JÖRG/MP3-I/Reinhard Mey/Ikarus` -> `JÖRG/Reinhard Mey/Ikarus` for `from = JÖRG/MP3-I`, `to = JÖRG`). Places are written as the
/// database keeps them: below the import folder, with `/`. An empty `to` is the import folder itself. The ids stay, so progress and releases stay.
/// Nothing changes before `execute_rename` (one album after the other).
pub async fn plan_move_branch(store: &Store, library: Option<&Path>, from: &str, to: &str) -> Result<Vec<Rename>, String> {
    let clean = |raw: &str| -> Result<String, String> {
        let parts: Vec<&str> = raw.split('/').map(str::trim).filter(|p| !p.is_empty()).collect();
        if parts.iter().any(|p| *p == "." || *p == "..") {
            return Err("a place must not contain . or ..".into());
        }
        Ok(parts.join("/"))
    };
    let (from, to) = (clean(from)?, clean(to)?);
    if from.is_empty() {
        return Err("from is required: the place that is moved, below the import folder".into());
    }
    if from == to {
        return Err("from and to are the same place".into());
    }
    if to.starts_with(&format!("{from}/")) {
        return Err("to lies inside from".into());
    }
    let rows = store.admin_book_rows().await.map_err(|e| e.to_string())?;
    let state = store.import_state().await.map_err(|e| e.to_string())?;
    let mut plans: Vec<Rename> = Vec::new();
    let mut claimed: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for row in rows.iter().filter(|r| r.folder == from || r.folder.starts_with(&format!("{from}/"))) {
        let rest = row.folder[from.len()..].trim_start_matches('/');
        let new_folder = [to.as_str(), rest].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join("/");
        let Some((dir, _, _)) = book_dir(store, library, row.id).await else {
            plans.push(Rename { id: row.id, author: row.author.clone(), title: row.title.clone(), from: PathBuf::new(), to: PathBuf::new(), new_folder, problem: Some("the files of the album cannot be found on the disk".into()), kind: None });
            continue;
        };
        let depth = row.folder.split('/').count();
        let Some(root) = dir.ancestors().nth(depth).map(Path::to_path_buf) else {
            plans.push(Rename { id: row.id, author: row.author.clone(), title: row.title.clone(), from: dir, to: PathBuf::new(), new_folder, problem: Some("the import folder of the album cannot be found".into()), kind: None });
            continue;
        };
        let to = new_folder.split('/').fold(root.clone(), |p, n| p.join(n));
        // An import folder can lie inside another (Audiobooks inside the music folder): the place that the album
        // reaches belongs to the innermost one, which also says its kind. Its folder is then kept below that one.
        let canon_root = std::fs::canonicalize(&root).unwrap_or(root.clone());
        let canon_to = new_folder.split('/').fold(canon_root.clone(), |p, n| p.join(n));
        let (new_folder, kind) = match innermost_root(&state, &canon_to) {
            Some((inner, inner_kind)) if inner != canon_root => {
                let rel = canon_to.strip_prefix(&inner).map(|r| r.to_string_lossy().into_owned()).unwrap_or(new_folder);
                (rel, (inner_kind != row.kind).then(|| inner_kind.to_owned()))
            }
            _ => (new_folder, None),
        };
        let mut plan = Rename { id: row.id, author: row.author.clone(), title: row.title.clone(), from: dir.clone(), to, new_folder, problem: None, kind };
        check_place(store, &mut plan, &row.folder).await?;
        // Two albums of the branch must not end in one place.
        if plan.problem.is_none() && !claimed.insert(plan.to.clone()) {
            plan.problem = Some("another album of this move goes to the same place".into());
        }
        plans.push(plan);
    }
    plans.sort_by(|a, b| a.from.cmp(&b.from));
    Ok(plans)
}

/// The innermost import folder that holds `path` (canonical) and its kind, audiobook or music.
fn innermost_root(state: &crate::importer::ImportState, path: &Path) -> Option<(PathBuf, &'static str)> {
    let books = state.roots.iter().map(|r| (r, "audiobook"));
    let music = state.music_roots.iter().map(|r| (r, "music"));
    books
        .chain(music)
        .filter_map(|(r, k)| std::fs::canonicalize(r).ok().map(|c| (c, k)))
        .filter(|(c, _)| path.starts_with(c))
        .max_by_key(|(c, _)| c.components().count())
}

/// Why the server may not move a folder from `from` to `to` (rights), if it may not.
fn blocked_write(from: &Path, to: &Path) -> Option<String> {
    let parent = from.parent()?;
    if !crate::access::may(parent, crate::access::WRITE | crate::access::ENTER) {
        return Some(format!("the server may not change {} (see the warning about rights)", parent.display()));
    }
    let mut existing = to.parent();
    while let Some(p) = existing {
        if p.exists() {
            break;
        }
        existing = p.parent();
    }
    match existing {
        Some(p) if crate::access::may(p, crate::access::WRITE | crate::access::ENTER) => None,
        Some(p) => Some(format!("the server may not write in {} (see the warning about rights)", p.display())),
        None => Some("the folder cannot be reached".into()),
    }
}

/// Does what `plan_rename` showed: the folder moves, then the database follows; if it cannot, the folder goes back.
pub async fn execute_rename(store: &Store, plan: &Rename) -> Result<(), String> {
    if let Some(problem) = &plan.problem {
        return Err(problem.clone());
    }
    let _library = store.library_lock.lock().await;
    let moves = plan.to != plan.from;
    if moves {
        let (from, to) = (plan.from.clone(), plan.to.clone());
        tokio::task::spawn_blocking(move || move_dir(&from, &to)).await.map_err(|e| e.to_string())??;
    }
    let saved = match &plan.kind {
        Some(kind) => store.relocate_book(plan.id, &plan.new_folder, &plan.author, &plan.title, kind).await,
        None => store.rename_book(plan.id, &plan.new_folder, &plan.author, &plan.title).await,
    };
    if let Err(e) = saved {
        if moves {
            let (from, to) = (plan.to.clone(), plan.from.clone());
            let _ = tokio::task::spawn_blocking(move || move_dir(&from, &to)).await;
        }
        return Err(format!("database: {e}"));
    }
    if moves {
        prune_empty_parents(store, &plan.from).await;
    }
    Ok(())
}

/// Removes the folders that a move left empty, from `from` upwards, but never an import folder and never
/// one that holds anything. After an album left `Johannes Steck/Kinder der Freiheit`, the empty
/// `Johannes Steck` goes too; otherwise every import would complain about it.
pub(crate) async fn prune_empty_parents(store: &Store, from: &Path) {
    let Ok(state) = store.import_state().await else { return };
    let roots: Vec<PathBuf> = state.roots.iter().chain(state.music_roots.iter()).filter_map(|r| std::fs::canonicalize(r).ok()).collect();
    let from = from.to_path_buf();
    let _ = tokio::task::spawn_blocking(move || {
        let mut dir = from.parent().map(Path::to_path_buf);
        while let Some(d) = dir {
            let real = std::fs::canonicalize(&d).unwrap_or_else(|_| d.clone());
            // Stop at an import folder, or when there is something in the folder.
            if roots.contains(&real) || !roots.iter().any(|r| real.starts_with(r)) || std::fs::remove_dir(&d).is_err() {
                break;
            }
            tracing::info!(folder = %d.display(), "empty folder removed after a move");
            dir = d.parent().map(Path::to_path_buf);
        }
    })
    .await;
}

/// The folders below the import folders that hold no file at all (only empty folders inside), as
/// far up as possible: what albums that were moved away have left behind. Hidden folders (the
/// quarantine) and the import folders themselves are not listed.
pub async fn empty_folders(store: &Store) -> Result<Vec<PathBuf>, String> {
    let state = store.import_state().await.map_err(|e| e.to_string())?;
    let roots: Vec<PathBuf> = state.roots.iter().chain(state.music_roots.iter()).map(PathBuf::from).collect();
    tokio::task::spawn_blocking(move || {
        fn walk(dir: &Path, roots: &[PathBuf], out: &mut Vec<PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                if !entry.file_type().is_ok_and(|t| t.is_dir()) || name.starts_with('.') || name == "@eaDir" || name == "lost+found" || roots.contains(&path) {
                    continue;
                }
                if crate::scan::is_empty_tree(&path) {
                    out.push(path);
                } else {
                    walk(&path, roots, out);
                }
            }
        }
        let mut out = Vec::new();
        for root in &roots {
            walk(root, &roots, &mut out);
        }
        out.sort();
        out.dedup();
        out
    })
    .await
    .map_err(|e| e.to_string())
}

/// Puts moved folders back where they were.
async fn undo(moved: &[&Plan]) {
    for plan in moved.iter().rev() {
        let (from, to) = (plan.to.clone(), plan.from.clone());
        let _ = tokio::task::spawn_blocking(move || move_dir(&from, &to)).await;
    }
}

pub(crate) fn move_dir(from: &Path, to: &Path) -> Result<(), String> {
    let fail = |what: &str, e: std::io::Error| format!("{what}: {e}");
    // Into a folder of its own (the first CD of a work keeps the name of the work: `X` -> `X/CD 1`), or the way back
    // (`X/CD 1` -> `X`, the folder `X` holding nothing else): no rename does that in one step, it goes by a name beside it.
    if to.starts_with(from) || from.starts_with(to) {
        let outer = if to.starts_with(from) { from } else { to };
        let name = outer.file_name().ok_or("no folder name")?.to_string_lossy().into_owned();
        let aside = outer.with_file_name(format!(".{name}.david-move"));
        if aside.exists() {
            return Err(format!("{} exists already (an earlier move that did not end?)", aside.display()));
        }
        std::fs::rename(from, &aside).map_err(|e| fail("moving aside", e))?;
        if from.starts_with(to) {
            // The way back: what is left of `to` must be empty folders only.
            if let Err(e) = std::fs::remove_dir(to) {
                let _ = std::fs::rename(&aside, from);
                return Err(fail("the folder holds more than the CD", e));
            }
        }
        if let Err(e) = std::fs::create_dir_all(to.parent().ok_or("no parent folder")?).and_then(|()| std::fs::rename(&aside, to)) {
            let _ = std::fs::create_dir_all(from.parent().unwrap_or(from));
            let _ = std::fs::rename(&aside, from);
            return Err(fail("moving", e));
        }
        return Ok(());
    }
    std::fs::create_dir_all(to.parent().ok_or("no parent folder")?).map_err(|e| fail("creating the folder", e))?;
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            // Another disk: copy everything, check the sizes, and only then remove the original.
            copy_tree(from, to).map_err(|e| {
                let _ = std::fs::remove_dir_all(to);
                fail("copying", e)
            })?;
            if tree_size(from) != tree_size(to) {
                let _ = std::fs::remove_dir_all(to);
                return Err("the copy differs from the original; nothing was removed".into());
            }
            std::fs::remove_dir_all(from).map_err(|e| fail("removing the original after copying", e))
        }
        Err(e) => Err(fail("moving", e)),
    }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Number of files and their bytes, to compare a copy with its original.
fn tree_size(dir: &Path) -> (u64, u64) {
    let mut total = (0, 0);
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.filter_map(|e| e.ok()) {
            match e.metadata() {
                Ok(m) if m.is_dir() => {
                    let (n, b) = tree_size(&e.path());
                    total = (total.0 + n, total.1 + b);
                }
                Ok(m) => total = (total.0 + 1, total.1 + m.len()),
                Err(_) => {}
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_moves_into_a_folder_of_its_own_name_and_back() {
        let d = tempfile::tempdir().unwrap();
        let work = d.path().join("National Anthems");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("01.mp3"), b"x").unwrap();
        let cd1 = work.join("CD 1");
        move_dir(&work, &cd1).unwrap();
        assert!(cd1.join("01.mp3").is_file());
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1, "nothing left beside it");
        move_dir(&cd1, &work).unwrap();
        assert!(work.join("01.mp3").is_file() && !cd1.exists());
        // The way back refuses a folder that holds more than the CD, and keeps everything.
        move_dir(&work, &cd1).unwrap();
        std::fs::create_dir_all(work.join("CD 2")).unwrap();
        std::fs::write(work.join("CD 2/01.mp3"), b"y").unwrap();
        assert!(move_dir(&cd1, &work).is_err());
        assert!(cd1.join("01.mp3").is_file() && work.join("CD 2/01.mp3").is_file());
    }

    #[test]
    fn the_genre_decides() {
        let words: Vec<String> = ["hörbuch", "lesung", "hörspiel", "audiobook", "spoken"].iter().map(|w| w.to_string()).collect();
        for g in ["Hörbuch", "Lesung", "Hörspiel", "Audiobook", "Spoken Word"] {
            assert!(is_audiobook_genre(g, &words), "{g}");
        }
        for g in ["Rock", "Christian", "", "Unbekanntes Genre"] {
            assert!(!is_audiobook_genre(g, &words), "{g}");
        }
    }

    #[test]
    fn the_cd_number_comes_off_a_title() {
        assert_eq!(strip_disc("Die Vermessung der Welt (CD 2)"), ("Die Vermessung der Welt".into(), Some(2)));
        assert_eq!(strip_disc("Die Vermessung der Welt CD05"), ("Die Vermessung der Welt".into(), Some(5)));
        assert_eq!(strip_disc("Paolo Coelho - Auf dem Jakobsweg CD1"), ("Paolo Coelho - Auf dem Jakobsweg".into(), Some(1)));
        assert_eq!(strip_disc("Foo - Disc 3"), ("Foo".into(), Some(3)));
        assert_eq!(strip_disc("Klassenhits [Disc 2]"), ("Klassenhits".into(), Some(2)));
        assert_eq!(strip_disc("Kolibri [Disk 1]"), ("Kolibri".into(), Some(1)));
        assert_eq!(strip_disc("Foo CD 4"), ("Foo".into(), Some(4)));
        assert_eq!(strip_disc("Ginger 2-1"), ("Ginger 2-1".into(), None));
        assert_eq!(strip_disc("Abbey Road (Remastered)"), ("Abbey Road (Remastered)".into(), None));
    }

    #[test]
    fn a_folder_name_cannot_leave_its_place() {
        assert_eq!(folder_name("AC/DC: Live").as_deref(), Some("AC-DC- Live"));
        assert_eq!(folder_name("..").as_deref(), None);
        assert_eq!(folder_name("  ").as_deref(), None);
    }

    #[test]
    fn a_tree_is_moved_and_a_cross_disk_copy_is_checked() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("a/Book");
        std::fs::create_dir_all(from.join("CD 1")).unwrap();
        std::fs::write(from.join("CD 1/01.mp3"), b"abc").unwrap();
        let to = dir.path().join("b/Author/Book");
        move_dir(&from, &to).unwrap();
        assert!(!from.exists() && to.join("CD 1/01.mp3").is_file());
        let copy = dir.path().join("c");
        copy_tree(&to, &copy).unwrap();
        assert_eq!(tree_size(&to), tree_size(&copy));
    }
}
