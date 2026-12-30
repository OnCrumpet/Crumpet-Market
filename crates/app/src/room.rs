//! How much room is left on the device, and how much the person's apps take: for
//! Home's "Room on this device", a way in to removing what is no longer wanted.
//!
//! What an app takes is what is on disk of its own: a Flatpak app's own folder (not
//! the runtimes it shares with others), what Crumpet Market put in place for it, and the size
//! Steam records for a game it installed.

use std::path::{Path, PathBuf};

/// The room left for the person on the disk that holds `path`, and all the room it has,
/// in bytes. What is left is what an ordinary user may still write, not what only the
/// system may.
#[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
pub fn disk_space(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut said: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `name` is a valid C string and `said` a place the call fills in.
    if unsafe { libc::statvfs(name.as_ptr(), &mut said) } != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)] // (the fields' types differ between systems)
    Some((said.f_bavail as u64 * said.f_frsize as u64, said.f_blocks as u64 * said.f_frsize as u64))
}

/// The same on Windows. [Not run on Windows here: written from the documented call,
/// `GetDiskFreeSpaceExW`, and left to CI's Windows build and tests.]
#[cfg(windows)]
pub fn disk_space(path: &Path) -> Option<(u64, u64)> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            directory: *const u16,
            free_to_caller: *mut u64,
            total: *mut u64,
            free_in_all: *mut u64,
        ) -> i32;
    }
    // (It is asked of a folder only: of a file, as an app that is one, it says nothing.)
    let folder = if path.is_dir() { path } else { path.parent()? };
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let (mut free, mut total, mut all) = (0u64, 0u64, 0u64);
    // SAFETY: `wide` ends in a zero, and the three numbers are places the call fills in.
    let done = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, &mut all) };
    (done != 0).then_some((free, total))
}

#[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos", windows)))]
pub fn disk_space(_path: &Path) -> Option<(u64, u64)> {
    None
}

/// Is `path` on the disk that measured as `disk` ([`disk_space`])? A game may be on a
/// drive or a memory card of its own. Told by the size of the disk and what is left on
/// it, and not by the number the system gives it: the parts one disk is kept in (`/home`
/// and `/var` on Btrfs) each have another. Where nothing was measured, all are alike.
pub fn on_disk(disk: Option<(u64, u64)>, path: &Path) -> bool {
    // (What is written to it between the two times it is asked.)
    const WRITTEN: u64 = 1 << 30;
    let Some((free, total)) = disk else { return true };
    disk_space(path).is_some_and(|(left, all)| all == total && left.abs_diff(free) < WRITTEN)
}

/// What share of all the room each app takes, of those largest first in `taken` (its
/// size, and whether it is on this disk: one that is not takes nothing of it), and what
/// share is free. Of what all the apps take (`total`) where the disk's size is not
/// known; what is free is then below 0. They never come to more than the whole: sizes
/// that others record may count what a disk keeps compressed or only once.
pub fn shares(disk: Option<(u64, u64)>, total: u64, taken: &[(u64, bool)]) -> (Vec<f32>, f32) {
    let all = disk.map_or(total, |(_, all)| all).max(1) as f64;
    let free = disk.map_or(-1.0, |(free, _)| (free as f64 / all).min(1.0));
    let parts: Vec<f64> = taken.iter().map(|&(bytes, here)| if here { bytes as f64 / all } else { 0.0 }).collect();
    let (sum, room) = (parts.iter().sum::<f64>(), 1.0 - free.max(0.0));
    let fit = if sum > room { room / sum } else { 1.0 };
    (parts.into_iter().map(|part| (part * fit) as f32).collect(), free as f32)
}

/// What the files under `path` take, or the file's own size: links are not followed,
/// so nothing is counted twice or outside it. A very large tree is cut short rather
/// than read for long: the answer is then a little under the truth.
pub fn size_on_disk(path: &Path) -> u64 {
    const MOST_ENTRIES: usize = 200_000;
    let Ok(first) = std::fs::symlink_metadata(path) else { return 0 };
    if !first.is_dir() {
        return first.len();
    }
    let mut total = 0u64;
    let mut seen = 0usize;
    let mut waiting: Vec<PathBuf> = vec![path.to_path_buf()];
    while let Some(folder) = waiting.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            seen += 1;
            if seen > MOST_ENTRIES {
                return total;
            }
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                waiting.push(entry.path());
            } else if meta.is_file() {
                total += meta.len();
            }
        }
    }
    total
}

/// What a Flatpak app's own folder takes, in the first of `roots` (the system's and
/// the person's) that has it, and where that is.
pub fn flatpak_app_size(roots: &[PathBuf], id: &str) -> Option<(u64, PathBuf)> {
    if id.is_empty() || id.contains(['/', '\\']) || id.starts_with('.') {
        return None;
    }
    roots
        .iter()
        .map(|root| root.join("app").join(id).join("current").join("active").join("files"))
        .find(|files| files.is_dir())
        .map(|files| (size_on_disk(&files), files))
        .filter(|(bytes, _)| *bytes > 0)
}

/// What Steam records each installed game as taking (its `SizeOnDisk`), by its
/// number at Steam, and the library it is in.
pub fn steam_game_sizes(libraries: &[PathBuf]) -> Vec<(String, u64, PathBuf)> {
    let mut found: Vec<(String, u64, PathBuf)> = Vec::new();
    for library in libraries {
        let Ok(entries) = std::fs::read_dir(library) else { continue };
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().to_string();
            let Some(id) = file.strip_prefix("appmanifest_").and_then(|rest| rest.strip_suffix(".acf")) else {
                continue;
            };
            if found.iter().any(|(seen, ..)| seen == id) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(entry.path()) else { continue };
            let size = text.lines().find_map(|line| {
                let mut parts = line.split('"').skip(1).step_by(2);
                (parts.next()? == "SizeOnDisk").then(|| parts.next()?.parse::<u64>().ok())?
            });
            if let Some(size) = size.filter(|bytes| *bytes > 0) {
                found.push((id.to_string(), size, library.clone()));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_app_takes_is_what_is_on_disk_of_its_own() {
        let root = std::env::temp_dir().join(format!("bilby-room-{}", std::process::id()));
        let files = root.join("app").join("org.example.App").join("current").join("active").join("files");
        std::fs::create_dir_all(files.join("bin")).unwrap();
        std::fs::write(files.join("bin").join("app"), vec![0u8; 3000]).unwrap();
        std::fs::write(files.join("data"), vec![0u8; 1000]).unwrap();
        assert_eq!(
            flatpak_app_size(&[PathBuf::from("/nowhere"), root.clone()], "org.example.App"),
            Some((4000, files))
        );
        assert_eq!(flatpak_app_size(std::slice::from_ref(&root), "../etc"), None);
        // Steam's record of a game, as it writes it.
        let steam = root.join("steamapps");
        std::fs::create_dir_all(&steam).unwrap();
        std::fs::write(
            steam.join("appmanifest_620.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"620\"\n\t\"SizeOnDisk\"\t\t\"12945235093\"\n}\n",
        )
        .unwrap();
        assert_eq!(
            steam_game_sizes(std::slice::from_ref(&steam)),
            [("620".to_string(), 12_945_235_093, steam.clone())]
        );
        assert!(on_disk(disk_space(&root), &steam), "the same disk");
        assert!(on_disk(disk_space(&root), &steam.join("appmanifest_620.acf")), "and a file on it");
        assert!(!on_disk(Some((1, 2)), &steam), "another");
        assert!(disk_space(&root).is_some_and(|(free, total)| free > 0 && total >= free));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_bar_of_a_disk_holds_what_is_on_that_disk() {
        const GB: u64 = 1_000_000_000;
        let near = |is: &[f32], want: &[f32]| {
            is.len() == want.len() && is.iter().zip(want).all(|(is, want)| (is - want).abs() < 0.001)
        };
        // Two games on a drive of their own, larger than the system's disk together.
        let taken = [(200 * GB, false), (100 * GB, false), (64 * GB, true)];
        let (parts, free) = shares(Some((128 * GB, 256 * GB)), 364 * GB, &taken);
        assert!(near(&parts, &[0.0, 0.0, 0.25]) && near(&[free], &[0.5]), "{parts:?}, {free}");
        // Sizes that come to more than what is not free.
        let (parts, free) = shares(Some((50 * GB, 100 * GB)), 80 * GB, &[(60 * GB, true), (20 * GB, true)]);
        assert!(near(&parts, &[0.375, 0.125]) && near(&[free], &[0.5]), "{parts:?}, {free}");
        // The disk's size is not known: of what the apps take.
        let (parts, free) = shares(None, 100, &[(75, true), (20, true)]);
        assert!(near(&parts, &[0.75, 0.2]) && free < 0.0, "{parts:?}, {free}");
    }
}
