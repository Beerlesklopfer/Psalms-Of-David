// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Archives uploaded in the administration interface (ZIP, TAR, TAR.GZ, RAR, 7z), and the
//! queue that unpacks them.
//!
//! An upload is stored in `<data dir>/uploads/<id>/`, a row in `upload_job` records it, and one
//! worker takes the jobs one after the other: list the archive and refuse a bomb, unpack it
//! into the job's folder, keep only audio files and pictures, put every album into
//! `<import folder>/<Author>/<Title>/` and run the import if it is unlocked.
//!
//! Unpacking is done by `7z` (7-Zip), which reads all the formats above including RAR. It is
//! started without a shell and with the archive after `--`. What it writes is checked again here:
//! links are removed, nothing outside the job's folder is used, names are cleaned.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tokio::sync::mpsc;

use crate::store::Store;
use crate::tags;

/// Largest archive accepted. Audiobooks run to several GB, so the limit is generous; the file is
/// streamed to disk while it arrives and never held in memory, and the unpacking needs room for
/// the archive and its content at the same time.
pub const MAX_UPLOAD_BYTES: u64 = 32 * 1024 * 1024 * 1024;
/// Largest content of an archive once unpacked, and the most entries in it (a "zip bomb" guard).
const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 20_000;

// What an album folder may hold, as the library reads it: audio files, pictures (the cover), and documents (e-books: sheet music, a
// booklet), which become documents of the album. Every other file is left out.
const AUDIO: &[&str] = crate::scan::AUDIO_EXTENSIONS;
const PICTURES: &[&str] = &["jpg", "jpeg", "png"];
const DOCUMENTS: &[&str] = crate::ebooks::FORMATS;
/// The endings that are accepted for an upload.
pub const ARCHIVE_ENDINGS: &[&str] = &["zip", "tar", "gz", "tgz", "bz2", "tbz2", "xz", "txz", "rar", "7z"];

/// The queue: where uploads are stored and how the worker is told about a new one.
#[derive(Clone)]
pub struct Uploads {
    dir: PathBuf,
    tx: mpsc::UnboundedSender<i64>,
}

impl Uploads {
    /// Starts the worker. Jobs that were waiting or running when the server stopped are taken up again.
    pub fn start(store: Store, data_dir: &Path) -> Uploads {
        let dir = data_dir.join("uploads");
        let (tx, mut rx) = mpsc::unbounded_channel::<i64>();
        let worker_dir = dir.clone();
        let again = tx.clone();
        tokio::spawn(async move {
            match store.requeue_uploads().await {
                Ok(ids) => ids.into_iter().for_each(|id| {
                    let _ = again.send(id);
                }),
                Err(e) => tracing::warn!(error = %e, "could not read the upload queue"),
            }
            while let Some(id) = rx.recv().await {
                let (state, message) = match process(&store, &worker_dir, id).await {
                    Ok(message) => ("done", message),
                    Err(message) => ("failed", message),
                };
                tracing::info!(job = id, state, %message, "upload processed");
                if let Err(e) = store.set_upload_state(id, state, &message).await {
                    tracing::warn!(job = id, error = %e, "could not record the state of an upload");
                }
                let _ = fs::remove_dir_all(worker_dir.join(id.to_string()));
            }
        });
        Uploads { dir, tx }
    }

    /// Where the archive of a job is written. The ending decides how it is read.
    pub fn archive_path(&self, id: i64, ending: &str) -> PathBuf {
        self.dir.join(id.to_string()).join(format!("archive.{ending}"))
    }

    /// Where the files of a job that was dropped as loose files and folders (no archive) are kept.
    pub fn files_dir(&self, id: i64) -> PathBuf {
        self.dir.join(id.to_string()).join("unpacked")
    }

    /// Where the files of a data CD are copied while it is read (`datacd.rs`); renamed to `files_dir` when every file is there.
    pub fn reading_dir(&self, id: i64) -> PathBuf {
        self.dir.join(id.to_string()).join("reading")
    }

    pub fn enqueue(&self, id: i64) {
        let _ = self.tx.send(id);
    }
}

/// The ending of an uploaded file name if it is one of the accepted kinds ("a.tar.gz" gives "gz").
pub fn archive_ending(name: &str) -> Option<String> {
    let ending = name.rsplit_once('.')?.1.to_ascii_lowercase();
    ARCHIVE_ENDINGS.contains(&ending.as_str()).then_some(ending)
}

/// Is this file name that of an audio file the import takes?
pub fn is_audio(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| AUDIO.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
}

/// A path that was dropped as a file of a folder (`Album/CD 1/01.mp3`), as safe components below the job's folder:
/// no `..`, no empty parts, cleaned names, at most 8 levels. `None` if it is no audio file, picture or document.
pub fn dropped_path(raw: &str) -> Option<Vec<String>> {
    let parts: Vec<String> = raw.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".").map(|p| clean_name(p, "file")).collect();
    let last = parts.last()?;
    let ending = Path::new(last).extension()?.to_string_lossy().to_ascii_lowercase();
    ([AUDIO, PICTURES, DOCUMENTS].iter().any(|kind| kind.contains(&ending.as_str())) && parts.len() <= 8).then_some(parts)
}

/// Does the whole job; the text is the result shown to the administrator.
async fn process(store: &Store, dir: &Path, id: i64) -> Result<String, String> {
    store.set_upload_state(id, "working", "").await.map_err(|e| e.to_string())?;
    let job_dir = dir.join(id.to_string());
    // An archive, or (when files and folders were dropped) the files already lying in `unpacked`.
    let archive = fs::read_dir(&job_dir)
        .map_err(|_| "the uploaded file is gone".to_owned())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.file_stem().is_some_and(|s| s == "archive"));
    if archive.is_none() && !job_dir.join("unpacked").is_dir() {
        return Err("the uploaded file is gone".to_owned());
    }

    let state = store.import_state().await.map_err(|e| e.to_string())?;
    let target_root = if store.upload_kind(id).await.map_err(|e| e.to_string())? == "music" { &state.music_roots } else { &state.roots }
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_dir())
        .unwrap_or_default();
    // Audiobooks go into the first audiobook folder, music into the first music folder.
    let music = store.upload_kind(id).await.map_err(|e| e.to_string())? == "music";
    let (folders, what) = if music { (&state.music_roots, "music folder") } else { (&state.roots, "import folder") };
    let root = folders
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_dir())
        .ok_or_else(|| format!("there is no {what}; set one in the settings first"))?;

    let unpacked = job_dir.join("unpacked");
    // Unpacking needs room next to the archive, and the albums need room in the import folder
    // unless they stay on the same disk. A reserve is always kept free.
    let reserve = crate::diskspace::reserve(store).await;
    let staging = job_dir.clone();
    let roomy = move |need: u64| -> Result<(), String> {
        let mut places = vec![staging.clone()];
        if !crate::diskspace::same_disk(&staging, &target_root) {
            places.push(target_root.clone());
        }
        for place in places {
            if !crate::diskspace::fits(&place, need, reserve) {
                return Err(format!("not enough free disk space for this archive (needs about {} MB and a reserve of {} MB)", need / 1_048_576, reserve / 1_048_576));
            }
        }
        Ok(())
    };
    let target = root.clone();
    let albums = tokio::task::spawn_blocking(move || -> Result<Vec<String>, String> {
        if let Some(archive) = &archive {
            unpack(archive, &unpacked, &roomy)?;
        }
        place(&unpacked, &target)
    })
    .await
    .map_err(|_| "internal error".to_owned())??;
    if albums.is_empty() {
        return Err("the upload holds no audio files".to_owned());
    }
    let list = albums.join(", ");
    if !state.enabled {
        return Ok(format!("stored in the import folder ({list}); the import is locked, so it was not run"));
    }
    let report = store.run_import().await.map_err(|e| format!("stored ({list}), but the import failed: {e}"))?;
    Ok(format!("{list}: {} tracks added, {} changed", report.tracks_added, report.tracks_updated))
}

/// Unpacks into `out`. A tarball of a compressed kind comes out as one `.tar`, which is unpacked in turn.
fn unpack(archive: &Path, out: &Path, room: &dyn Fn(u64) -> Result<(), String>) -> Result<(), String> {
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    room(check_listing(archive)?)?;
    extract(archive, out)?;
    for _ in 0..2 {
        let entries: Vec<PathBuf> = fs::read_dir(out).map_err(|e| e.to_string())?.filter_map(|e| e.ok().map(|e| e.path())).collect();
        let [only] = entries.as_slice() else { break };
        // The one file is the tar inside a .gz, .bz2 or .xz (its name may have no ending any more).
        // If 7-Zip cannot read it as an archive, it is an ordinary file and stays.
        let Some(inner_size) = (if only.is_file() { check_listing(only).ok() } else { None }) else { break };
        room(inner_size)?;
        let inner = only.clone();
        let next = out.join("inner");
        extract(&inner, &next)?;
        fs::remove_file(&inner).map_err(|e| e.to_string())?;
        for e in fs::read_dir(&next).map_err(|e| e.to_string())?.filter_map(|e| e.ok()) {
            fs::rename(e.path(), out.join(e.file_name())).map_err(|e| e.to_string())?;
        }
        fs::remove_dir(&next).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn seven_zip() -> Command {
    // Both names are in use; the first that starts is taken.
    for name in ["7z", "7zz", "7za"] {
        if Command::new(name).arg("--help").output().is_ok() {
            return Command::new(name);
        }
    }
    Command::new("7z")
}

/// Lists the archive without unpacking and refuses one that is too big or has too many entries.
fn check_listing(archive: &Path) -> Result<u64, String> {
    let out = seven_zip()
        .args(["l", "-slt", "-ba", "--"])
        .arg(archive)
        .output()
        .map_err(|_| "7-Zip is not installed on the server (package 7zip or p7zip-full)".to_owned())?;
    if !out.status.success() {
        return Err("the archive cannot be read (damaged, encrypted or an unsupported kind)".to_owned());
    }
    let (mut entries, mut total) = (0usize, 0u64);
    let mut size = 0u64;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some(v) = line.strip_prefix("Size = ") {
            size = v.trim().parse().unwrap_or(0);
        } else if line.starts_with("Path = ") {
            entries += 1;
            total += size;
            size = 0;
        }
    }
    total += size;
    if entries > MAX_ENTRIES || total > MAX_UNPACKED_BYTES {
        return Err("the archive is too large once unpacked".to_owned());
    }
    Ok(total)
}

fn extract(archive: &Path, out: &Path) -> Result<(), String> {
    let mut out_arg = std::ffi::OsString::from("-o");
    out_arg.push(out);
    let result = seven_zip()
        .args(["x", "-y", "-bd", "-aos"])
        .arg(out_arg)
        .arg("--")
        .arg(archive)
        .output()
        .map_err(|_| "7-Zip is not installed on the server".to_owned())?;
    if result.status.success() {
        Ok(())
    } else {
        Err("the archive could not be unpacked (damaged or password protected)".to_owned())
    }
}

/// Moves the audio files, pictures and documents of every album folder under `unpacked` into
/// `root/<Author>/<Title>/` and returns the names of the albums. Documents in a folder without audio files (a CD with the folders
/// `MP3` and `PDF`) go to the album of the nearest folder above them with audio files, else to the first album of the upload.
fn place(unpacked: &Path, root: &Path) -> Result<Vec<String>, String> {
    let base = unpacked.canonicalize().map_err(|e| e.to_string())?;
    let mut folders: Vec<PathBuf> = Vec::new();
    collect(&base, &base, &mut folders)?;
    folders.sort();
    let mut albums = Vec::new();
    // Where each folder's album went, and the documents still without an album.
    let mut placed: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut loose: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for folder in folders {
        let mut audio: Vec<PathBuf> = Vec::new();
        let mut pictures: Vec<PathBuf> = Vec::new();
        let mut documents: Vec<PathBuf> = Vec::new();
        for entry in fs::read_dir(&folder).map_err(|e| e.to_string())?.filter_map(|e| e.ok()) {
            let path = entry.path();
            // Links are not followed and not kept.
            if !entry.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            match ending(&path) {
                Some(e) if AUDIO.contains(&e.as_str()) => audio.push(path),
                Some(e) if PICTURES.contains(&e.as_str()) => pictures.push(path),
                Some(e) if DOCUMENTS.contains(&e.as_str()) => documents.push(path),
                _ => {}
            }
        }
        if audio.is_empty() {
            if !documents.is_empty() {
                documents.sort();
                loose.push((folder, documents));
            }
            continue;
        }
        documents.sort();
        audio.sort();
        let first = tags::read(&audio[0]).ok();
        let author = first.as_ref().and_then(|t| t.album_artist.clone().or_else(|| t.artist.clone()));
        let title = first.as_ref().and_then(|t| t.album.clone());
        let relative = folder.strip_prefix(&base).unwrap_or(&folder);
        let names: Vec<String> = relative.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let (folder_author, folder_title) = match names.as_slice() {
            [.., a, t] => (Some(a.clone()), Some(t.clone())),
            [t] => (None, Some(t.clone())),
            [] => (None, None),
        };
        let author = clean_name(&author.or(folder_author).unwrap_or_default(), "Unknown");
        let title = clean_name(&title.or(folder_title).unwrap_or_default(), "Unknown");
        let files: Vec<(&PathBuf, String)> = distinct_names(
            audio.iter().chain(pictures.iter()).chain(documents.iter()).map(|p| (p, p.file_name().map(|n| clean_name(&n.to_string_lossy(), "file")).unwrap_or_default())),
        );
        // Never over an album that is there already: two uploads with the same tags (or two without tags, both
        // `Unknown/Unknown`) would replace each other's files. The second one goes to `Title (2)` and so on; the
        // administrator sees the name in the result and can merge or rename.
        let (title, dest) = free_place(root, &author, &title, files.iter().map(|(_, n)| n.as_str()));
        fs::create_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        for (path, name) in &files {
            move_file(path, &dest.join(name))?;
        }
        placed.push((folder, dest));
        albums.push(format!("{author} - {title}"));
    }
    for (folder, documents) in loose {
        let home = placed.iter().filter(|(f, _)| folder.starts_with(f)).max_by_key(|(f, _)| f.components().count()).or(placed.first());
        let Some((_, dest)) = home else { break };
        for path in documents {
            let name = path.file_name().map(|n| clean_name(&n.to_string_lossy(), "file")).unwrap_or_default();
            move_file(&path, &free_name(dest, &name))?;
        }
    }
    Ok(albums)
}

/// A free name in [dir] for a file: [name], or `name (2).ending` and so on when that is taken.
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let (stem, ending) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_owned(), format!(".{e}")),
        _ => (name.to_owned(), String::new()),
    };
    let mut candidate = dir.join(name);
    let mut n = 2;
    while candidate.symlink_metadata().is_ok() {
        candidate = dir.join(format!("{stem} ({n}){ending}"));
        n += 1;
    }
    candidate
}

/// The folders below `dir` (and `dir` itself), without following links.
fn collect(base: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    out.push(dir.to_owned());
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())?.filter_map(|e| e.ok()) {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            let path = entry.path();
            // Whatever 7-Zip wrote stays inside; this makes sure.
            if path.canonicalize().is_ok_and(|p| p.starts_with(base)) {
                collect(base, &path, out)?;
            }
        }
    }
    Ok(())
}

fn ending(path: &Path) -> Option<String> {
    path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase())
}

/// A name that is safe as one folder or file name on every system: no separators, no
/// control characters, no leading dots, not too long.
pub fn clean_name(name: &str, fallback: &str) -> String {
    let cleaned: String = clean_chars(name).chars().take(NAME_MAX).collect();
    if cleaned.is_empty() { fallback.to_owned() } else { cleaned }
}

/// The longest name `clean_name` gives, in characters.
pub const NAME_MAX: usize = 120;

/// `clean_name` without the cut at `NAME_MAX`: separators and control characters replaced, leading dots and outer blanks removed.
pub fn clean_chars(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
        .collect();
    cleaned.trim().trim_start_matches('.').trim().to_owned()
}

/// Makes the names of the files of one album distinct: two names that are the same after `clean_name` (cut at 120
/// characters, `:` made `_`, or only differing in case) get ` (2)`, ` (3)` … before the ending, so neither is lost.
fn distinct_names<'a>(files: impl Iterator<Item = (&'a PathBuf, String)>) -> Vec<(&'a PathBuf, String)> {
    let mut taken = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (path, name) in files {
        let (stem, ending) = match name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s.to_owned(), format!(".{e}")),
            _ => (name.clone(), String::new()),
        };
        let mut candidate = name.clone();
        let mut n = 2;
        while !taken.insert(candidate.to_lowercase()) {
            candidate = format!("{stem} ({n}){ending}");
            n += 1;
        }
        out.push((path, candidate));
    }
    out
}

/// The folder for an album: `root/author/title`, or `title (2)`, `title (3)` … when one of `names` is there already.
fn free_place<'a>(root: &Path, author: &str, title: &str, names: impl Iterator<Item = &'a str> + Clone) -> (String, PathBuf) {
    for n in 1.. {
        let t = if n == 1 { title.to_owned() } else { format!("{title} ({n})") };
        let dest = root.join(author).join(&t);
        if !names.clone().any(|name| dest.join(name).symlink_metadata().is_ok()) {
            return (t, dest);
        }
    }
    unreachable!("the loop returns")
}

/// Moves a file to a place that must be free; an existing file there is never replaced.
fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    if to.symlink_metadata().is_ok() {
        return Err(format!("{}: there is a file there already", to.display()));
    }
    // A hard link fails if the place is taken, so nothing is replaced even if a file appeared meanwhile.
    if fs::hard_link(from, to).is_ok() {
        let _ = fs::remove_file(from);
        return Ok(());
    }
    // Another file system: copy into a new file, then remove.
    let mut source = fs::File::open(from).map_err(|e| format!("{}: {e}", from.display()))?;
    let mut target = fs::OpenOptions::new().write(true).create_new(true).open(to).map_err(|e| format!("{}: {e}", to.display()))?;
    std::io::copy(&mut source, &mut target).map_err(|e| format!("{}: {e}", to.display()))?;
    let _ = fs::remove_file(from);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_album_with_the_same_place_does_not_replace_the_first() {
        let root = tempfile::tempdir().unwrap();
        for (n, content) in [(1, "first"), (2, "second")] {
            let unpacked = tempfile::tempdir().unwrap();
            // No tags, no folders: both land in Unknown/Unknown with the same file name.
            fs::write(unpacked.path().join("01.mp3"), content).unwrap();
            let albums = place(unpacked.path(), root.path()).unwrap();
            assert_eq!(albums, vec![if n == 1 { "Unknown - Unknown".to_owned() } else { "Unknown - Unknown (2)".to_owned() }]);
        }
        assert_eq!(fs::read_to_string(root.path().join("Unknown/Unknown/01.mp3")).unwrap(), "first");
        assert_eq!(fs::read_to_string(root.path().join("Unknown/Unknown (2)/01.mp3")).unwrap(), "second");
        let elsewhere = tempfile::tempdir().unwrap();
        fs::write(elsewhere.path().join("x"), "new").unwrap();
        assert!(move_file(&elsewhere.path().join("x"), &root.path().join("Unknown/Unknown/01.mp3")).is_err());
        assert_eq!(fs::read_to_string(root.path().join("Unknown/Unknown/01.mp3")).unwrap(), "first");
    }

    #[test]
    fn two_files_whose_names_become_the_same_both_arrive() {
        let root = tempfile::tempdir().unwrap();
        let unpacked = tempfile::tempdir().unwrap();
        fs::write(unpacked.path().join("Teil 1: Anfang.mp3"), "a").unwrap();
        fs::write(unpacked.path().join("Teil 1_ Anfang.mp3"), "b").unwrap();
        place(unpacked.path(), root.path()).unwrap();
        let dest = root.path().join("Unknown/Unknown");
        let mut names: Vec<String> = fs::read_dir(&dest).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, ["Teil 1_ Anfang (2).mp3", "Teil 1_ Anfang.mp3"]);
    }

    #[test]
    fn endings_and_names() {
        assert_eq!(archive_ending("Book.ZIP").as_deref(), Some("zip"));
        assert_eq!(archive_ending("a.tar.gz").as_deref(), Some("gz"));
        assert_eq!(archive_ending("a.exe"), None);
        assert_eq!(archive_ending("noending"), None);
        let bad = clean_name("../../etc/passwd", "x");
        assert!(!bad.contains('/') && !bad.starts_with('.'), "{bad}");
        assert_eq!(clean_name("", "x"), "x");
        assert_eq!(clean_name("a:b*c", "x"), "a_b_c");
        assert_eq!(clean_name(&"x".repeat(300), "x").chars().count(), 120);
    }
}
