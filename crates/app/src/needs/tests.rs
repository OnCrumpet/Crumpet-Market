use super::*;
use crumpet_fetch::platform::{Os, Platform};

const GB: u64 = 1_000_000_000;

fn needs() -> Needs {
    let list = "<ul><li>Memory: 8 GB RAM</li><li>Storage: 100 GB available space</li>\
                <li>Additional Notes: SSD required</li></ul>";
    let needs = crumpet_fetch::needs::read(Os::Linux, list, "").unwrap();
    assert!(needs.minimum.ssd && needs.minimum.space.is_some(), "the list is read as meant: {needs:?}");
    needs
}

/// A computer with a quick disk that has 300 GB left, a hard disk with 2 TB, and one of
/// which only the room is known.
fn read(folder: &Path) -> Option<Computer> {
    let (free, ssd) = match folder.to_str()? {
        "/quick" => (300, Some(true)),
        "/full" => (20, Some(true)),
        "/large" => (2000, Some(false)),
        "/odd" => (400, None),
        _ => return None,
    };
    let platform = Platform::preset("linux-x64-arch").unwrap();
    Some(Computer { memory: Some(32 << 30), free: Some(free * GB), ssd, ..Computer::unknown(&platform) })
}

/// What falls short of it, whatever cannot be told.
fn short(disk: Disk) -> Vec<crumpet_fetch::needs::Part> {
    let answer = compare(needs(), &disk, read, Path::new("/large")).unwrap();
    answer.minimum.iter().filter(|line| line.verdict == Verdict::NotEnough).map(|line| line.part).collect()
}

/// A game that needs a solid-state drive goes on the one there is, though a hard disk has
/// more room.
#[test]
fn the_disk_that_serves_a_game_best_counts() {
    use crumpet_fetch::needs::Part;
    let to = |folders: &[&str]| Disk::Free(folders.iter().map(PathBuf::from).collect());
    assert_eq!(short(to(&["/large", "/quick"])), []);
    assert_eq!(short(to(&["/large"])), [Part::Ssd]);
    // Room can be made; a disk stays what it is.
    assert_eq!(short(to(&["/large", "/full"])), [Part::Space]);
    // One that cannot be told is better than one that will not do.
    assert_eq!(short(to(&["/large", "/odd"])), []);
    // A disk that cannot be read is passed over.
    assert_eq!(short(to(&["/gone", "/quick"])), []);
    assert!(compare(needs(), &to(&["/gone"]), read, Path::new("/large")).is_none());
}

/// What is here already is held against the disk it is on, and has its room; where nobody
/// says which disk that is, nothing is said of one.
#[test]
fn a_game_that_is_here_is_held_against_its_own_disk() {
    use crumpet_fetch::needs::Part;
    let on = |disk| {
        let answer = compare(needs(), &disk, read, Path::new("/large")).unwrap();
        let of = |part| answer.minimum.iter().find(|line| line.part == part).map(|line| line.verdict);
        (of(Part::Space), of(Part::Ssd))
    };
    assert_eq!(on(Disk::Taken("/full".into())), (None, Some(Verdict::Enough)));
    // (It could be moved to another disk: that is not the computer falling short.)
    assert_eq!(on(Disk::Taken("/large".into())), (None, Some(Verdict::CannotTell)));
    assert_eq!(on(Disk::Unknown), (None, Some(Verdict::CannotTell)));
}

/// A launcher may put a game on another disk than this one: what this one lacks cannot be
/// told, and is never left out.
#[test]
fn a_launchers_game_may_go_to_another_disk() {
    use crumpet_fetch::needs::Part;
    let on = |own: &str| {
        let answer = compare(needs(), &Disk::Asked, read, Path::new(own)).unwrap();
        let of = |part| answer.minimum.iter().find(|line| line.part == part).map(|line| line.verdict);
        (of(Part::Space), of(Part::Ssd))
    };
    assert_eq!(on("/quick"), (Some(Verdict::Enough), Some(Verdict::Enough)));
    assert_eq!(on("/full"), (Some(Verdict::CannotTell), Some(Verdict::Enough)));
    assert_eq!(on("/large"), (Some(Verdict::Enough), Some(Verdict::CannotTell)));
}

#[test]
fn which_disk_a_game_goes_to() {
    let base = std::env::temp_dir().join(format!("bilby-disks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (more, second) = (base.join("more"), base.join("second"));
    std::fs::create_dir_all(&more).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let own = PathBuf::from("/own");
    let disk = |source, found: Option<&str>, installed, libraries: &[&Path]| {
        let libraries = libraries.iter().map(|folder| folder.to_path_buf()).collect();
        // (One disk with two libraries on it, and one with more room.)
        let room = |folder: &Path| match folder.ends_with("more") {
            true => Some((2000 * GB, 4000 * GB)),
            false => Some((300 * GB, 1000 * GB)),
        };
        disk_of(source, found.map(PathBuf::from), installed, libraries, own.clone(), room)
    };
    let steam = SourceKind::Steam;
    assert_eq!(disk(steam, Some("/quick/game"), true, &[&base]), Disk::Taken("/quick/game".into()));
    assert_eq!(disk(steam, None, true, &[&base]), Disk::Unknown);
    assert_eq!(disk(steam, None, false, &[&base]), Disk::Free(vec![base.clone()]));
    assert_eq!(disk(steam, None, false, &[&base, &second, &more]), Disk::Free(vec![more.clone(), base.clone()]));
    // (No library yet, or on a drive that is not plugged in.)
    assert_eq!(disk(steam, None, false, &[]), Disk::Free(vec![own.clone()]));
    assert_eq!(disk(steam, None, false, &[&base.join("gone")]), Disk::Free(vec![own.clone()]));
    // Another store's games do not go to Steam's libraries, and a launcher asks where to.
    assert_eq!(disk(SourceKind::Gog, None, false, &[&base]), Disk::Free(vec![own.clone()]));
    assert_eq!(disk(SourceKind::Launchers, None, false, &[&base]), Disk::Asked);
    assert_eq!(disk(SourceKind::Launchers, None, true, &[]), Disk::Unknown);
    std::fs::remove_dir_all(&base).unwrap();
}
