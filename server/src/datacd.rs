// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A data CD with audio files on it (an MP3 CD) is read into the library like a dropped folder (project owner, 2026-12-08: "Es gibt
//! keine Funktion eine MP3 CD einzulesen"). The server runs without root and cannot mount, so it reads the ISO 9660 file system
//! itself (`cdrip::iso`), copies the audio files and pictures with their folders into an upload job and hands the job to the upload
//! queue (`upload.rs`), which files them by their tags as it does a dropped folder.
//!
//! The files are copied into `<uploads>/<id>/reading` and renamed to `unpacked` only when every file is there: a server that stops
//! halfway leaves a job without files, which the queue marks failed, never half a CD in the library. While a disc is being read the
//! drive may not be ejected nor read by a rip.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;

use crate::cdrive::{Medium, Tray};
use crate::store::Store;
use crate::upload::Uploads;

/// A disc that is being read.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Reading {
    pub device: String,
    /// The name of the disc, or of its first folder.
    pub label: String,
    pub done: usize,
    pub total: usize,
}

static READING: Mutex<Vec<Reading>> = Mutex::new(Vec::new());

fn reading_list() -> std::sync::MutexGuard<'static, Vec<Reading>> {
    READING.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The discs being read now.
pub fn reading() -> Vec<Reading> {
    reading_list().clone()
}

/// Is a disc being read in this drive (any drive for an empty name)?
pub fn is_reading(device: &str) -> bool {
    reading_list().iter().any(|r| device.is_empty() || r.device == device)
}

/// What a disc holds that can go into the library: the audio files and pictures with their safe paths, and the name of the disc.
pub struct Found {
    pub label: String,
    pub files: Vec<(cdrip::iso::Entry, Vec<String>)>,
    pub bytes: u64,
}

/// Looks at the file system of a disc (or an image file). The error is the code shown to the user.
pub fn look(device: &Path) -> Result<Found, &'static str> {
    let mut f = File::open(device).map_err(|_| "data_unreadable")?;
    let volume = cdrip::iso::read(&mut f).map_err(|_| "data_unreadable")?;
    let files: Vec<_> = volume.files.into_iter().filter_map(|e| crate::upload::dropped_path(&e.path.join("/")).map(|p| (e, p))).collect();
    if !files.iter().any(|(e, _)| crate::upload::is_audio(e.path.last().map_or("", String::as_str))) {
        return Err("data_no_audio");
    }
    let bytes = files.iter().map(|(e, _)| e.size).sum();
    let label = if volume.label.is_empty() { files[0].1.first().cloned().unwrap_or_default() } else { volume.label };
    Ok(Found { label, files, bytes })
}

/// Copies the files into `dir` (made fresh). `progress` is told after every file.
pub fn copy_all(device: &Path, found: &Found, dir: &Path, mut progress: impl FnMut(usize)) -> std::io::Result<()> {
    let mut f = File::open(device)?;
    std::fs::create_dir_all(dir)?;
    for (n, (entry, parts)) in found.files.iter().enumerate() {
        let target = parts.iter().fold(dir.to_path_buf(), |p, c| p.join(c));
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = BufWriter::new(File::create(&target)?);
        let written = cdrip::iso::copy(&mut f, entry, &mut out)?;
        std::io::Write::flush(&mut out)?;
        if written != entry.size {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, format!("{} ends early", parts.join("/"))));
        }
        progress(n + 1);
    }
    Ok(())
}

/// Starts reading the data CD in `device` (the drive of the settings when empty) into an upload job of `kind` (audiobook or music).
/// Returns the id of the job; the copying goes on in the background. The error is the code shown to the user.
pub async fn start(store: &Store, cd: &crate::cdimport::CdService, uploads: &Uploads, device: &str, user_id: i64, kind: &str) -> Result<i64, &'static str> {
    let set = crate::cd_settings::CdSettings::load(store).await.map_err(|_| "internal")?;
    let wanted = if device.is_empty() { set.device } else { device.to_owned() };
    let (states, _) = cd.drives.snapshot();
    let drive = states
        .iter()
        .find(|s| (wanted.is_empty() || s.device == wanted) && s.medium == Medium::Other && s.tray == Tray::Closed)
        .ok_or("data_no_disc")?
        .clone();
    if drive.ripping || drive.denied {
        return Err("data_busy");
    }
    let kind = if kind == "music" { "music" } else { "audiobook" };
    let path = PathBuf::from(&drive.device);
    let found = {
        // Claimed before the disc is looked at, so that a second click does not read it twice.
        if !claim(&drive.device) {
            return Err("data_busy");
        }
        let p = path.clone();
        match tokio::task::spawn_blocking(move || look(&p)).await {
            Ok(Ok(found)) => found,
            other => {
                release(&drive.device);
                return Err(other.unwrap_or(Err("internal")).err().unwrap_or("internal"));
            }
        }
    };
    // The files are moved into the import folder afterwards, so the room is needed twice.
    let reserve = crate::diskspace::reserve(store).await;
    let base = uploads.reading_dir(0);
    let base = base.parent().and_then(Path::parent).map(Path::to_path_buf).unwrap_or_default();
    if !crate::diskspace::fits(&base, found.bytes.saturating_mul(2), reserve) {
        release(&drive.device);
        return Err("data_disk");
    }
    let id = match store.create_upload_job("files", user_id, kind).await {
        Ok(id) => id,
        Err(_) => {
            release(&drive.device);
            return Err("internal");
        }
    };
    let name = crate::upload::clean_name(&format!("CD {} ({} files)", found.label, found.files.len()), "CD");
    let _ = store.set_upload_name(id, &name).await;
    let _ = store.set_upload_size(id, found.bytes as i64).await;
    let _ = store.set_upload_state(id, "working", "reading the CD").await;
    update(&drive.device, |r| {
        r.label = found.label.clone();
        r.total = found.files.len();
    });
    tracing::info!(job = id, device = %drive.device, files = found.files.len(), bytes = found.bytes, "reading a data CD");

    let (store, uploads, device) = (store.clone(), uploads.clone(), drive.device.clone());
    tokio::spawn(async move {
        let reading = uploads.reading_dir(id);
        let (dir, dev) = (reading.clone(), device.clone());
        let copied = tokio::task::spawn_blocking(move || {
            copy_all(&path, &found, &dir, |n| update(&dev, |r| r.done = n))
        })
        .await
        .map_err(|e| std::io::Error::other(e.to_string()))
        .and_then(|r| r)
        .and_then(|()| std::fs::rename(&reading, uploads.files_dir(id)));
        release(&device);
        match copied {
            Ok(()) => {
                tracing::info!(job = id, device = %device, "data CD read");
                uploads.enqueue(id);
            }
            Err(e) => {
                tracing::warn!(job = id, device = %device, error = %e, "the data CD could not be read");
                let _ = store.set_upload_state(id, "failed", &format!("the CD could not be read: {e}")).await;
                let _ = std::fs::remove_dir_all(reading.parent().unwrap_or(&reading));
            }
        }
    });
    Ok(id)
}

/// Marks the drive as being read; false if it is already.
fn claim(device: &str) -> bool {
    let mut list = reading_list();
    if list.iter().any(|r| r.device == device) {
        return false;
    }
    list.push(Reading { device: device.to_owned(), label: String::new(), done: 0, total: 0 });
    true
}

fn update(device: &str, f: impl FnOnce(&mut Reading)) {
    if let Some(r) = reading_list().iter_mut().find(|r| r.device == device) {
        f(r);
    }
}

fn release(device: &str) {
    reading_list().retain(|r| r.device != device);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(files: &[(&str, &[u8])]) -> Option<(tempfile::TempDir, PathBuf)> {
        let dir = tempfile::TempDir::new().unwrap();
        let src = dir.path().join("src");
        for (path, data) in files {
            let p = src.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, data).unwrap();
        }
        let iso = dir.path().join("disc.iso");
        let out = std::process::Command::new("xorriso").args(["-as", "mkisofs", "-quiet", "-R", "-V", "Eulennest"]).arg("-o").arg(&iso).arg(&src).output().ok()?;
        assert!(out.status.success());
        Some((dir, iso))
    }

    #[test]
    fn the_audio_files_and_pictures_of_a_disc_are_copied_with_their_folders() {
        let Some((d, iso)) = image(&[("CD1/01 Anfang.mp3", b"mp3 one"), ("CD1/folder.jpg", b"jpg"), ("autorun.inf", b"x"), ("CD1/readme.txt", b"y")]) else { return };
        let found = look(&iso).unwrap();
        assert_eq!(found.label, "Eulennest");
        assert_eq!(found.files.iter().map(|(_, p)| p.join("/")).collect::<Vec<_>>(), ["CD1/01 Anfang.mp3", "CD1/folder.jpg"], "only audio and pictures");
        assert_eq!(found.bytes, 10);
        let out = d.path().join("out");
        let mut seen = 0;
        copy_all(&iso, &found, &out, |n| seen = n).unwrap();
        assert_eq!(seen, 2);
        assert_eq!(std::fs::read(out.join("CD1/01 Anfang.mp3")).unwrap(), b"mp3 one");
        assert!(out.join("CD1/folder.jpg").is_file() && !out.join("autorun.inf").exists());
    }

    #[test]
    fn a_disc_without_audio_or_without_a_file_system_is_refused() {
        if let Some((_d, iso)) = image(&[("Bilder/a.jpg", b"jpg"), ("text.txt", b"t")]) {
            assert_eq!(look(&iso).err(), Some("data_no_audio"));
        }
        let dir = tempfile::TempDir::new().unwrap();
        let blank = dir.path().join("blank");
        std::fs::write(&blank, vec![0u8; 100_000]).unwrap();
        assert_eq!(look(&blank).err(), Some("data_unreadable"));
        assert_eq!(look(&dir.path().join("missing")).err(), Some("data_unreadable"));
    }
}
