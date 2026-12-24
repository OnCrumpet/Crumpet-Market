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
    assert!(fetch(&Gives(longer), &pack, &into, &mut |_| {}).is_err() && nothing_left());

    let mut so_far = 0;
    fetch(&Gives(tones), &pack, &into, &mut |now| so_far = now).unwrap();
    assert_eq!(so_far, pack.size);
    assert!(mixer::Mixer::open(&into).is_ok());
    // Only it: nothing of the fetching is left beside it.
    assert_eq!(std::fs::read_dir(into.parent().unwrap()).unwrap().count(), 1);
    assert!(!into.join("pack.tar").exists());
    std::fs::remove_dir_all(folder).unwrap();
}
