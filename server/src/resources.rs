// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What David costs the machine, for the start page: the process (memory, processor time, threads, open
//! files) and the disk (the database and the data folder). The process is read from `/proc/self` on Linux;
//! elsewhere the values are missing and the page says so. Measuring the data folder walks every file
//! (picture cache, transcodes), so the result is kept for ten minutes.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

/// The process as the start page shows it. Every value is `None` where the system does not tell.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Process {
    /// Memory in use now (resident set).
    pub memory_bytes: Option<u64>,
    /// The most memory the process held since it started.
    pub memory_peak_bytes: Option<u64>,
    /// The memory of the machine, to put the use into proportion.
    pub machine_memory_bytes: Option<u64>,
    /// Processor time used since the start, in seconds (user and system).
    pub cpu_seconds: Option<f64>,
    /// Processor load since the previous look (at least a second ago), in percent of one core.
    pub cpu_now_percent: Option<f64>,
    /// Processor load on average since the start, in percent of one core.
    pub cpu_average_percent: Option<f64>,
    pub threads: Option<u64>,
    pub open_files: Option<u64>,
    /// The number of processor cores of the machine.
    pub cores: Option<u64>,
}

/// The disk David itself uses (not the library, which belongs to the family).
#[derive(Debug, Clone, Default, Serialize)]
pub struct Disk {
    /// `david.db` with its write-ahead log and shared memory file.
    pub database_bytes: u64,
    /// Everything in the data folder, the database included.
    pub data_bytes: u64,
    /// The largest folders of the data folder, biggest first.
    pub parts: Vec<(String, u64)>,
    /// Free space on the disk of the data folder.
    pub free_bytes: Option<u64>,
    /// When it was measured (milliseconds since 1970).
    pub measured_ms: i64,
}

/// The previous look at the processor time, for the load "now".
static LAST_CPU: Mutex<Option<(Instant, f64)>> = Mutex::new(None);

/// How long a measurement of the data folder is kept.
const DISK_TTL: Duration = Duration::from_secs(600);

static DISK: Mutex<Option<(Instant, PathBuf, Disk)>> = Mutex::new(None);

/// Reads the process now. `uptime_s` is how long the server has been running.
pub fn process(uptime_s: Option<f64>) -> Process {
    #[cfg(target_os = "linux")]
    {
        linux_process(uptime_s)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = uptime_s;
        Process { cores: std::thread::available_parallelism().ok().map(|n| n.get() as u64), ..Default::default() }
    }
}

#[cfg(target_os = "linux")]
fn linux_process(uptime_s: Option<f64>) -> Process {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kib = |key: &str| status_kib(&status, key).map(|k| k * 1024);
    let threads = status.lines().find_map(|l| l.strip_prefix("Threads:")).and_then(|v| v.trim().parse().ok());
    let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let cpu_seconds = std::fs::read_to_string("/proc/self/stat").ok().and_then(|s| cpu_seconds(&s, clock_ticks()));
    let open_files = std::fs::read_dir("/proc/self/fd").ok().map(|d| d.count() as u64);
    Process {
        memory_bytes: kib("VmRSS:"),
        memory_peak_bytes: kib("VmHWM:"),
        machine_memory_bytes: status_kib(&meminfo, "MemTotal:").map(|k| k * 1024),
        cpu_seconds,
        cpu_now_percent: cpu_seconds.and_then(cpu_now),
        cpu_average_percent: match (cpu_seconds, uptime_s) {
            (Some(cpu), Some(up)) if up >= 1.0 => Some(cpu / up * 100.0),
            _ => None,
        },
        threads,
        open_files,
        cores: std::thread::available_parallelism().ok().map(|n| n.get() as u64),
    }
}

/// A line `Key:   1234 kB` of `/proc/self/status` or `/proc/meminfo`, in KiB.
fn status_kib(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|l| l.strip_prefix(key)).and_then(|v| v.split_whitespace().next()).and_then(|n| n.parse().ok())
}

/// User and system time from `/proc/self/stat`, in seconds. The name of the program (field 2) is in parentheses
/// and may hold spaces, so the fields are counted after the last `)`: utime and stime are fields 14 and 15.
fn cpu_seconds(stat: &str, ticks_per_s: f64) -> Option<f64> {
    let rest = &stat[stat.rfind(')')? + 1..];
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // After the name, field 3 (state) is index 0, so field n is index n - 3.
    let utime: f64 = fields.get(11)?.parse().ok()?;
    let stime: f64 = fields.get(12)?.parse().ok()?;
    Some((utime + stime) / ticks_per_s)
}

#[cfg(target_os = "linux")]
fn clock_ticks() -> f64 {
    // SAFETY: sysconf only reads a constant of the system.
    let t = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if t > 0 { t as f64 } else { 100.0 }
}

/// The load since the previous look, if that was at least a second ago; the first look only remembers.
fn cpu_now(cpu: f64) -> Option<f64> {
    let now = Instant::now();
    let mut last = LAST_CPU.lock().unwrap_or_else(|e| e.into_inner());
    match *last {
        // Too soon after the previous look: no new value, and that look stays the reference.
        Some((then, _)) if now.duration_since(then) < Duration::from_secs(1) => None,
        Some((then, before)) => {
            *last = Some((now, cpu));
            Some((cpu - before).max(0.0) / now.duration_since(then).as_secs_f64() * 100.0)
        }
        None => {
            *last = Some((now, cpu));
            None
        }
    }
}

/// The disk use of the data folder, measured at most every ten minutes (in a blocking thread).
pub async fn disk(data_dir: &Path) -> Disk {
    {
        let cached = DISK.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, dir, d)) = cached.as_ref()
            && dir == data_dir
            && at.elapsed() < DISK_TTL
        {
            return d.clone();
        }
    }
    let dir = data_dir.to_path_buf();
    let measured = tokio::task::spawn_blocking(move || measure(&dir)).await.unwrap_or_default();
    *DISK.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), data_dir.to_path_buf(), measured.clone()));
    measured
}

/// The bytes the library folders take, measured in the background. `sizes[i]` belongs to `roots[i]`; a folder that
/// lies inside another library folder is counted only for itself, so that the sizes add up without counting twice.
#[derive(Debug, Clone)]
pub struct LibrarySizes {
    pub roots: Vec<PathBuf>,
    pub sizes: Vec<u64>,
    pub measured_ms: i64,
}

/// How long a measurement of the library folders is kept before a new one is started (it walks the whole library).
const LIBRARY_TTL: Duration = Duration::from_secs(1800);

struct LibraryState {
    last: Option<(Instant, LibrarySizes)>,
    running: bool,
}

static LIBRARY: Mutex<LibraryState> = Mutex::new(LibraryState { last: None, running: false });

/// The last measurement of these folders, if there is one. Starts a new one in the background when there is none for
/// them or it is older than half an hour, so the page never waits for the walk; `None` until the first one is done.
pub fn library_sizes(roots: &[PathBuf]) -> Option<LibrarySizes> {
    let mut state = LIBRARY.lock().unwrap_or_else(|e| e.into_inner());
    let current = state.last.as_ref().filter(|(_, l)| l.roots == roots);
    let fresh = current.is_some_and(|(at, _)| at.elapsed() < LIBRARY_TTL);
    let result = current.map(|(_, l)| l.clone());
    if !fresh && !state.running && tokio::runtime::Handle::try_current().is_ok() {
        state.running = true;
        let roots = roots.to_vec();
        tokio::task::spawn_blocking(move || {
            let measured = measure_library(&roots);
            let mut state = LIBRARY.lock().unwrap_or_else(|e| e.into_inner());
            state.last = Some((Instant::now(), measured));
            state.running = false;
        });
    }
    result
}

/// Measures every library folder, leaving out the folders below it that are library folders themselves.
pub fn measure_library(roots: &[PathBuf]) -> LibrarySizes {
    let sizes = roots
        .iter()
        .map(|root| {
            let inner: Vec<&PathBuf> = roots.iter().filter(|other| *other != root && other.starts_with(root)).collect();
            tree_size_without(root, &inner)
        })
        .collect();
    LibrarySizes { roots: roots.to_vec(), sizes, measured_ms: crate::store::now_ms() }
}

/// Walks the data folder: the database files, and the size of every folder directly inside it.
pub fn measure(data_dir: &Path) -> Disk {
    let mut d = Disk { measured_ms: crate::store::now_ms(), free_bytes: crate::diskspace::free_bytes(data_dir), ..Default::default() };
    let Ok(entries) = std::fs::read_dir(data_dir) else { return d };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            let size = tree_size(&entry.path());
            d.data_bytes += size;
            d.parts.push((name, size));
        } else {
            d.data_bytes += meta.len();
            if name.starts_with("david.db") {
                d.database_bytes += meta.len();
            }
        }
    }
    d.parts.retain(|(_, size)| *size > 0);
    d.parts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    d
}

/// The bytes of every file below `dir`. Links are not followed (a link to the library must not count it).
fn tree_size(dir: &Path) -> u64 {
    tree_size_without(dir, &[])
}

/// Like `tree_size`, but the folders in `skip` (and what is below them) are not counted.
fn tree_size_without(dir: &Path, skip: &[&PathBuf]) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for entry in entries.flatten() {
            let Ok(meta) = entry.path().symlink_metadata() else { continue };
            if meta.is_dir() {
                if skip.iter().any(|s| entry.path() == **s) {
                    continue;
                }
                stack.push(entry.path());
            } else if meta.is_file() {
                total += meta.len();
            }
        }
    }
    total
}

/// Bytes for people: `512 B`, `12.3 MB`, `1.4 GB` (powers of 1024).
pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} B") } else { format!("{value:.1} {}", UNITS[unit]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_processor_time_is_read_after_the_name_even_when_it_has_spaces() {
        let stat = "4242 (david (x) y) S 1 4242 4242 0 -1 4194560 3000 0 0 0 250 50 0 0 20 0 12 0 100 1000 500";
        assert_eq!(cpu_seconds(stat, 100.0), Some(3.0));
        assert_eq!(cpu_seconds("garbage", 100.0), None);
    }

    #[test]
    fn memory_lines_are_read_in_kib() {
        let status = "Name:\tdavid\nVmHWM:\t  204800 kB\nVmRSS:\t  102400 kB\nThreads:\t17\n";
        assert_eq!(status_kib(status, "VmRSS:"), Some(102_400));
        assert_eq!(status_kib(status, "VmHWM:"), Some(204_800));
        assert_eq!(status_kib(status, "VmSwap:"), None);
    }

    #[test]
    fn sizes_read_like_people_write_them() {
        assert_eq!(human(512), "512 B");
        assert_eq!(human(1536), "1.5 KB");
        assert_eq!(human(18_735_104), "17.9 MB");
        assert_eq!(human(3 * 1024 * 1024 * 1024), "3.0 GB");
    }

    #[test]
    fn the_data_folder_is_measured_by_folder_with_the_database_apart() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("david.db"), vec![0u8; 1000]).unwrap();
        std::fs::write(dir.path().join("david.db-wal"), vec![0u8; 200]).unwrap();
        std::fs::create_dir_all(dir.path().join("picture-cache/a")).unwrap();
        std::fs::write(dir.path().join("picture-cache/a/1.jpg"), vec![0u8; 3000]).unwrap();
        std::fs::create_dir(dir.path().join("uploads")).unwrap();
        std::fs::create_dir(dir.path().join("tls")).unwrap();
        std::fs::write(dir.path().join("tls/cert.pem"), vec![0u8; 10]).unwrap();
        let d = measure(dir.path());
        assert_eq!((d.database_bytes, d.data_bytes), (1200, 4210));
        assert_eq!(d.parts, vec![("picture-cache".to_owned(), 3000), ("tls".to_owned(), 10)], "empty folders are left out, the biggest first");
    }

    #[test]
    fn a_library_folder_inside_another_is_counted_only_once() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("Musik");
        let books = music.join("Audiobooks");
        std::fs::create_dir_all(books.join("Ken Follett")).unwrap();
        std::fs::write(music.join("a.mp3"), vec![0u8; 500]).unwrap();
        std::fs::write(books.join("Ken Follett/1.mp3"), vec![0u8; 2000]).unwrap();
        let photos = dir.path().join("Bilder");
        std::fs::create_dir(&photos).unwrap();
        std::fs::write(photos.join("p.jpg"), vec![0u8; 70]).unwrap();
        let l = measure_library(&[books.clone(), music.clone(), photos.clone()]);
        assert_eq!(l.sizes, vec![2000, 500, 70], "the music folder without the audiobooks inside it");
        assert_eq!(l.sizes.iter().sum::<u64>(), 2570);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_tells_its_memory_threads_and_processor_time() {
        let p = process(Some(10.0));
        assert!(p.memory_bytes.is_some_and(|m| m > 0) && p.threads.is_some_and(|t| t >= 1) && p.cpu_seconds.is_some(), "{p:?}");
        assert!(p.machine_memory_bytes.unwrap() >= p.memory_bytes.unwrap());
    }
}
