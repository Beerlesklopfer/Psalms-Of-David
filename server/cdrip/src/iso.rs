// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The file system of a data CD (ISO 9660), read straight from the drive without mounting it (project owner, 2026-12-08: an MP3 CD
//! has to be read in; the server runs without root, so it cannot mount).
//!
//! The long names come from Rock Ridge (the `NM` entries of the system use area, as Linux writes them) or else from Joliet (the
//! supplementary volume descriptor with names in UCS-2); without either the plain 8.3 names are used, without their `;1`. UDF is
//! not read. Everything is read through `Read + Seek`, so the tests use image files.
//!
//! Guards: at most `MAX_DEPTH` folders deep, at most `MAX_ENTRIES` entries, every directory read once (a broken disc cannot loop).

use std::collections::HashSet;
use std::io::{self, Read, Seek, SeekFrom, Write};

/// A logical sector of a data CD.
pub const SECTOR: u64 = 2048;
const MAX_DEPTH: usize = 8;
const MAX_ENTRIES: usize = 20_000;
/// A directory larger than this is not a directory of a CD.
const MAX_DIR_BYTES: u32 = 16 * 1024 * 1024;

/// One file of the disc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The folders and the name, from the root of the disc.
    pub path: Vec<String>,
    /// The first sector of the file.
    pub extent: u32,
    pub size: u64,
}

/// What is on the disc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    /// The name of the disc (volume identifier), trimmed; may be empty.
    pub label: String,
    /// Which names were used: `rock_ridge`, `joliet` or `iso9660`.
    pub names: &'static str,
    pub files: Vec<Entry>,
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn read_at<R: Read + Seek>(r: &mut R, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    r.seek(SeekFrom::Start(offset))?;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    Ok(buf)
}

/// The kind of names a tree carries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Names {
    Plain,
    Joliet,
}

/// One record of a directory.
struct Record {
    extent: u32,
    size: u32,
    dir: bool,
    /// The name as recorded (bytes), and the Rock Ridge name if there is one.
    raw: Vec<u8>,
    rr: Option<String>,
    /// `.` or `..`.
    special: bool,
}

/// Reads the table of contents of the file system: the volume descriptors from sector 16 on, then the tree of the names that
/// carry the most (Rock Ridge, else Joliet, else ISO 9660).
pub fn read<R: Read + Seek>(r: &mut R) -> io::Result<Volume> {
    let mut primary: Option<Vec<u8>> = None;
    let mut joliet: Option<Vec<u8>> = None;
    for n in 16..48u64 {
        let d = read_at(r, n * SECTOR, SECTOR as usize)?;
        if &d[1..6] != b"CD001" {
            break;
        }
        match d[0] {
            1 if primary.is_none() => primary = Some(d),
            // A supplementary descriptor with the escape sequence of UCS-2 level 1, 2 or 3 is Joliet.
            2 if joliet.is_none() && d[88] == 0x25 && d[89] == 0x2f && matches!(d[90], 0x40 | 0x43 | 0x45) => joliet = Some(d),
            255 => break,
            _ => {}
        }
    }
    let primary = primary.ok_or_else(|| invalid("no ISO 9660 file system on the disc"))?;
    let label = String::from_utf8_lossy(&primary[40..72]).trim().to_owned();
    let root = |d: &[u8]| (le32(&d[156 + 2..]), le32(&d[156 + 10..]));

    // The primary tree with Rock Ridge names, if the disc has them.
    let (extent, size) = root(&primary);
    let plain = walk(r, extent, size, Names::Plain)?;
    if plain.1 {
        return Ok(Volume { label, names: "rock_ridge", files: plain.0 });
    }
    if let Some(j) = joliet {
        let (extent, size) = root(&j);
        let label_j = ucs2(&j[40..72]).trim().to_owned();
        let files = walk(r, extent, size, Names::Joliet)?.0;
        return Ok(Volume { label: if label_j.is_empty() { label } else { label_j }, names: "joliet", files });
    }
    Ok(Volume { label, names: "iso9660", files: plain.0 })
}

/// Every file below a root directory; the flag says whether a Rock Ridge name was seen.
fn walk<R: Read + Seek>(r: &mut R, extent: u32, size: u32, names: Names) -> io::Result<(Vec<Entry>, bool)> {
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    let mut rock_ridge = false;
    let mut stack: Vec<(u32, u32, Vec<String>)> = vec![(extent, size, Vec::new())];
    let mut count = 0usize;
    while let Some((extent, size, path)) = stack.pop() {
        if !seen.insert(extent) {
            continue;
        }
        for rec in directory(r, extent, size, names == Names::Plain)? {
            if rec.special {
                continue;
            }
            count += 1;
            if count > MAX_ENTRIES {
                return Err(invalid("too many files on the disc"));
            }
            rock_ridge |= rec.rr.is_some();
            let name = match (&rec.rr, names) {
                (Some(n), _) => n.clone(),
                (None, Names::Joliet) => clean(&ucs2(&rec.raw)),
                (None, Names::Plain) => clean(&String::from_utf8_lossy(&rec.raw)),
            };
            if name.is_empty() {
                continue;
            }
            let mut p = path.clone();
            p.push(name);
            if rec.dir {
                if p.len() < MAX_DEPTH {
                    stack.push((rec.extent, rec.size, p));
                }
            } else {
                files.push(Entry { path: p, extent: rec.extent, size: u64::from(rec.size) });
            }
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok((files, rock_ridge))
}

/// The records of one directory. Records do not cross a sector: a length of 0 means the rest of the sector is empty.
fn directory<R: Read + Seek>(r: &mut R, extent: u32, size: u32, rock_ridge: bool) -> io::Result<Vec<Record>> {
    if size > MAX_DIR_BYTES {
        return Err(invalid("a directory of the disc is too large"));
    }
    let data = read_at(r, u64::from(extent) * SECTOR, size as usize)?;
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < data.len() {
        let len = data[at] as usize;
        if len == 0 {
            at = (at / SECTOR as usize + 1) * SECTOR as usize;
            continue;
        }
        if len < 34 || at + len > data.len() {
            return Err(invalid("a broken directory record"));
        }
        let b = &data[at..at + len];
        let name_len = b[32] as usize;
        if 33 + name_len > len {
            return Err(invalid("a broken directory record"));
        }
        let raw = b[33..33 + name_len].to_vec();
        let special = name_len == 1 && (raw[0] == 0 || raw[0] == 1);
        // The system use area follows the name, after a padding byte when the name length is even.
        let sua_start = 33 + name_len + usize::from(name_len.is_multiple_of(2));
        let rr = if rock_ridge && sua_start < len { rock_ridge_name(r, &b[sua_start..])? } else { None };
        out.push(Record { extent: le32(&b[2..]), size: le32(&b[10..]), dir: b[25] & 0x02 != 0, raw, rr, special });
        at += len;
    }
    Ok(out)
}

/// The Rock Ridge name (`NM`) of a system use area, following a continuation area (`CE`) once.
fn rock_ridge_name<R: Read + Seek>(r: &mut R, sua: &[u8]) -> io::Result<Option<String>> {
    let mut name: Vec<u8> = Vec::new();
    let mut found = false;
    let mut area = sua.to_vec();
    for _ in 0..4 {
        let mut next: Option<(u32, u32, u32)> = None;
        let mut at = 0usize;
        while at + 4 <= area.len() {
            let (sig, len) = (&area[at..at + 2], area[at + 2] as usize);
            if len < 4 || at + len > area.len() {
                break;
            }
            match sig {
                b"NM" if len >= 5 => {
                    let flags = area[at + 4];
                    // 2 = this folder, 4 = the parent: not a name.
                    if flags & 0x06 == 0 {
                        name.extend_from_slice(&area[at + 5..at + len]);
                        found = true;
                    }
                }
                b"CE" if len >= 28 => next = Some((le32(&area[at + 4..]), le32(&area[at + 12..]), le32(&area[at + 20..]))),
                b"ST" => break,
                _ => {}
            }
            at += len;
        }
        match next {
            Some((block, offset, length)) if length > 0 && length <= SECTOR as u32 * 4 => {
                area = read_at(r, u64::from(block) * SECTOR + u64::from(offset), length as usize)?;
            }
            _ => break,
        }
    }
    Ok(found.then(|| String::from_utf8_lossy(&name).into_owned()).filter(|n| !n.is_empty()))
}

fn ucs2(b: &[u8]) -> String {
    let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
    String::from_utf16_lossy(&units)
}

/// A recorded name without its version (`;1`) and without the dot that ISO 9660 puts after a name without an ending.
fn clean(name: &str) -> String {
    let n = name.split(';').next().unwrap_or("").trim_end_matches('\0');
    n.strip_suffix('.').unwrap_or(n).to_owned()
}

/// Copies one file of the disc to `out`; the number of bytes written.
pub fn copy<R: Read + Seek, W: Write>(r: &mut R, entry: &Entry, out: &mut W) -> io::Result<u64> {
    r.seek(SeekFrom::Start(u64::from(entry.extent) * SECTOR))?;
    io::copy(&mut r.by_ref().take(entry.size), out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// Builds an image with xorriso from a folder; `None` where xorriso is not installed.
    /// `options` are those of mkisofs; without `-R` xorriso is told to leave Rock Ridge out (it writes it by default).
    fn image(files: &[(&str, &[u8])], options: &[&str]) -> Option<(tempfile::TempDir, std::path::PathBuf)> {
        let dir = tempfile::TempDir::new().unwrap();
        let src = dir.path().join("src");
        for (path, data) in files {
            let p = src.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, data).unwrap();
        }
        let iso = dir.path().join("disc.iso");
        let mut args = if options.contains(&"-R") { vec![] } else { vec!["-rockridge", "off"] };
        args.extend_from_slice(&["-as", "mkisofs", "-quiet", "-V", "Hoerbuch CD"]);
        args.extend_from_slice(options);
        let (o, s) = (iso.display().to_string(), src.display().to_string());
        args.extend_from_slice(&["-o", &o, &s]);
        let ok = Command::new("xorriso").args(&args).output().ok()?.status.success();
        assert!(ok, "xorriso failed");
        Some((dir, iso))
    }

    const FILES: &[(&str, &[u8])] = &[
        ("Kapitel 01 - Der lange Anfang.mp3", b"first"),
        ("CD 2/Kapitel 02 - Weiter geht es.mp3", b"second file"),
        ("CD 2/cover.jpg", b"jpeg"),
    ];

    fn names(v: &Volume) -> Vec<String> {
        v.files.iter().map(|e| e.path.join("/")).collect()
    }

    #[test]
    fn rock_ridge_names_are_read_and_the_files_copied() {
        let Some((_d, iso)) = image(FILES, &["-R"]) else { return };
        let mut f = std::fs::File::open(iso).unwrap();
        let v = read(&mut f).unwrap();
        assert_eq!((v.label.as_str(), v.names), ("Hoerbuch CD", "rock_ridge"));
        assert_eq!(names(&v), ["CD 2/Kapitel 02 - Weiter geht es.mp3", "CD 2/cover.jpg", "Kapitel 01 - Der lange Anfang.mp3"]);
        let mut out = Vec::new();
        assert_eq!(copy(&mut f, &v.files[0], &mut out).unwrap(), 11);
        assert_eq!(out, b"second file");
    }

    #[test]
    fn joliet_names_are_read_when_there_is_no_rock_ridge() {
        let Some((_d, iso)) = image(FILES, &["-J", "-joliet-long"]) else { return };
        let v = read(&mut std::fs::File::open(iso).unwrap()).unwrap();
        assert_eq!(v.names, "joliet");
        assert_eq!(names(&v), ["CD 2/Kapitel 02 - Weiter geht es.mp3", "CD 2/cover.jpg", "Kapitel 01 - Der lange Anfang.mp3"]);
    }

    #[test]
    fn plain_names_lose_their_version() {
        let Some((_d, iso)) = image(&[("A/TRACK01.MP3", b"x")], &[]) else { return };
        let v = read(&mut std::fs::File::open(iso).unwrap()).unwrap();
        assert_eq!((v.names, names(&v)), ("iso9660", vec!["A/TRACK01.MP3".to_owned()]));
    }

    #[test]
    fn a_disc_without_a_file_system_is_refused() {
        let mut blank = io::Cursor::new(vec![0u8; 40 * SECTOR as usize]);
        assert!(read(&mut blank).is_err());
        let mut short = io::Cursor::new(vec![0u8; 100]);
        assert!(read(&mut short).is_err());
    }
}
