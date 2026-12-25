use super::*;
use sha2::Digest;

/// A place that gives this pack, whatever it is asked for.
struct Gives(Vec<u8>);

impl crumpet_fetch::http::Http for Gives {
    fn get(&self, _: &str) -> Result<String> {
        Err(Error::Unsupported("not asked".to_string()))
    }

    fn download(&self, _: &str, dest: &Path, progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<String> {
        if !progress(self.0.len() as u64, None) {
            return Err(Error::Cancelled);
        }
        std::fs::write(dest, &self.0)?;
        Ok(crumpet_fetch::http::hex(&sha2::Sha256::digest(&self.0)))
    }
}

#[test]
fn a_soundtrack_is_kept_only_when_it_is_the_one_that_was_asked_for() {
    let folder = mixer::tests::tones();
    let into = super::folder(&folder);
    let tones = include_bytes!("../../tests/music/tones.tar").to_vec();
    let sum: &'static str = crumpet_fetch::http::hex(&sha2::Sha256::digest(&tones)).leak();
    let pack = Pack { name: PACK.name, url: "", size: tones.len() as u64, sha256: sum };
    let nothing_left = || std::fs::read_dir(into.parent().unwrap()).unwrap().count() == 0;

    let mut changed = tones.clone();
    changed[600] ^= 1;
    assert!(fetch(&Gives(changed), &pack, &into, &mut |_| {}).is_err() && nothing_left());
    let longer = [&tones[..], b"more"].concat();
    // (Let go of while it comes, not refused once it is all here: it might never end.)
    assert!(matches!(fetch(&Gives(longer), &pack, &into, &mut |_| {}), Err(Error::Cancelled)) && nothing_left());

    let mut so_far = 0;
    fetch(&Gives(tones), &pack, &into, &mut |now| so_far = now).unwrap();
    assert_eq!(so_far, pack.size);
    assert!(mixer::Mixer::open(&into).is_ok());
    // Only it: nothing of the fetching is left beside it.
    assert_eq!(std::fs::read_dir(into.parent().unwrap()).unwrap().count(), 1);
    assert!(!into.join("pack.tar").exists());
    std::fs::remove_dir_all(folder).unwrap();
}

/// The soundtrack may arrive after the person has gone to another window: the player that
/// begins then stays silent.
#[test]
#[cfg(not(target_os = "android"))]
fn a_player_that_begins_late_hears_what_it_missed() {
    let music = Music::default();
    let folder = PathBuf::from("c4-1");
    let here = Say::Here(folder.clone());
    let first = [here.clone(), Say::Video(false), Say::Busy(false), Say::Away(false)];
    assert_eq!(music.so_far(folder.clone(), false), first);
    music.away.store(true, Ordering::SeqCst);
    *music.install.lock().unwrap() = Some("github:tidewave/tidewave".to_string());
    let later = [here, Say::Video(true), Say::Busy(false), Say::Away(true), Say::Started];
    assert_eq!(music.so_far(folder, true), later);
}

/// What the store fetched goes when it is damaged; a folder the person named is theirs.
#[test]
fn a_damaged_soundtrack_goes_and_is_fetched_again_later() {
    let (ours, theirs) = (mixer::tests::tones(), mixer::tests::tones());
    let music = Music::default();
    music.broke(&theirs, &ours);
    assert!(theirs.exists() && ours.exists() && music.failed.load(Ordering::SeqCst));
    music.broke(&ours, &ours);
    assert!(!ours.exists() && music.player.lock().unwrap().is_none());
    std::fs::remove_dir_all(theirs).unwrap();
}

/// One app's ending is not another's: Steam may say what it does with a game long after
/// the next app has begun.
#[test]
fn an_ending_leaves_the_bells_of_another_alone() {
    let told = Arc::new(Mutex::new(Vec::new()));
    let tells = told.clone();
    let music = Music::told_to(Some(Arc::new(move |say| tells.lock().unwrap().push(say))));
    let heard = || std::mem::take(&mut *told.lock().unwrap());
    *music.install.lock().unwrap() = Some("steam:1".to_string());
    music.ended("github:other/other", End::Finished);
    assert_eq!(heard(), []);
    music.ended("Steam:1", End::Finished);
    music.ended("steam:1", End::Stopped);
    assert_eq!(heard(), [Say::Ended(End::Finished)], "once");
    // With nothing under way, one that was never announced still has its chime.
    music.ended("github:other/other", End::Failed);
    assert_eq!(heard(), [Say::Ended(End::Failed)]);
}
