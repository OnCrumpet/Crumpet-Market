use super::*;

/// What GitHub answered for v0.2.1's AppImage, kept as it was (its bundles are
/// signed, and expire nowhere: the log entry records when they were made).
const ANSWER: &str = include_str!("v0.2.1-appimage.json");
const APPIMAGE: &str = "76fb04cf4efcae6402969bdc92a034968f6a97f30493b3de57fa41ffeef0fde7";

struct Answers(&'static str);
impl Http for Answers {
    fn get(&self, url: &str) -> Result<String> {
        match url.ends_with(&format!("sha256:{APPIMAGE}")) {
            true => Ok(self.0.to_string()),
            false => Err(Error::NotFound(url.to_string())),
        }
    }
    fn download(&self, url: &str, _: &std::path::Path, _: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<String> {
        Err(Error::NotFound(url.to_string()))
    }
}

/// Who built v0.2.1, which the kept record says: Crumpet Market's workflow, before it became
/// Crumpet Market. Taken for it here, to check the record itself.
fn bilbys(identity: &str) -> bool {
    identity.starts_with("https://github.com/AndrewGBest/Bilby/.github/workflows/release.yml@refs/")
}

#[test]
fn an_update_is_taken_only_when_the_stores_release_workflow_built_it() {
    let github = Answers(ANSWER);
    check_built_by(&github, "AndrewGBest/Bilby", Some(APPIMAGE), "v0.2.1", bilbys).unwrap();
    // Built by Crumpet Market's old workflow, which is not where the store is built now.
    assert!(check(&github, "AndrewGBest/Bilby", Some(APPIMAGE), "v0.2.1").is_err());
    // Said to be of another version than the one it was signed as.
    for other in ["v0.2.2", "0.2.10", "v0.2", ""] {
        assert!(check_built_by(&github, "AndrewGBest/Bilby", Some(APPIMAGE), other, bilbys).is_err(), "{other}");
    }
    check_built_by(&github, "AndrewGBest/Bilby", Some(APPIMAGE), "0.2.1", bilbys).unwrap();
    // Another file, no checksum, or no record: not taken.
    let other = "0".repeat(64);
    assert!(check_built_by(&github, "AndrewGBest/Bilby", Some(&other), "v0.2.1", bilbys).is_err());
    assert!(check_built_by(&github, "AndrewGBest/Bilby", None, "v0.2.1", bilbys).is_err());
    // A record changed by a single character no longer holds.
    let tampered: &'static str = Box::leak(ANSWER.replace("\"payload\":\"", "\"payload\":\"e").into_boxed_str());
    assert!(check_built_by(&Answers(tampered), "AndrewGBest/Bilby", Some(APPIMAGE), "v0.2.1", bilbys).is_err());
}

#[test]
fn only_bilbys_own_workflow_counts() {
    assert!(ours("https://github.com/OnCrumpet/Crumpet-Store/.github/workflows/release.yml@refs/heads/main"));
    // Where it is to be, once renamed.
    assert!(ours("https://github.com/OnCrumpet/Crumpet-Market/.github/workflows/release.yml@refs/heads/main"));
    // From main only: a tag can stand on any commit.
    assert!(!ours("https://github.com/OnCrumpet/Crumpet-Market/.github/workflows/release.yml@refs/tags/v0.10.0"));
    assert!(!ours("https://github.com/OnCrumpet/Crumpet-Store/.github/workflows/release.yml@refs/tags/v0.3.0"));
    assert!(!ours("https://github.com/OnCrumpet/Crumpet-Market/.github/workflows/release.yml@refs/heads/other"));
    assert!(!ours("https://github.com/OnCrumpet/Crumpet-Market/.github/workflows/ci.yml@refs/tags/v0.10.0"));
    assert!(!ours("https://github.com/someone/Crumpet-Market/.github/workflows/release.yml@refs/tags/v0.10.0"));
    // Not where the repository was: someone could make one under that name now.
    assert!(!ours("https://github.com/AndrewGBest/Bilby/.github/workflows/release.yml@refs/tags/v0.6.1"));
    assert!(!ours("https://github.com/AndrewGBest/Bilby/.github/workflows/release.yml@refs/heads/other"));
    assert!(!ours("https://github.com/AndrewGBest/Bilby/.github/workflows/ci.yml@refs/heads/main"));
    assert!(!ours("https://github.com/someone/Bilby/.github/workflows/release.yml@refs/heads/main"));
    assert!(!ours("https://github.com/AndrewGBest/Bilby/.github/workflows/release.yml@refs/tags/v"));
    assert!(!ours("https://github.com/OnCrumpet/Crumpet-Store/.github/workflows/ci.yml@refs/tags/v0.6.0"));
    assert!(!ours("https://github.com/OnCrumpet/Crumpet-Fetch/.github/workflows/release.yml@refs/tags/v0.6.0"));
}

#[test]
fn the_signed_name_says_which_version_a_file_is() {
    let signed = br#"{"subject":[{"name":"crumpet-market-v0.11.0-beta.1-x86_64.AppImage","digest":{"sha256":"ab"}},
        {"name":"crumpet-market-v0.11.0-x86_64.AppImage","digest":{"sha256":"cd"}},
        {"name":"crumpet-market-v0.11.0-aarch64-unknown-linux-gnu.tar.gz","digest":{"sha256":"ef"}}]}"#;
    assert!(is_of_version(signed, "ab", "v0.11.0-beta.1"));
    assert!(!is_of_version(signed, "ab", "v0.11.0"), "a beta is not the release after it");
    assert!(is_of_version(signed, "CD", "0.11.0") && is_of_version(signed, "ef", "v0.11.0"));
    assert!(!is_of_version(signed, "cd", "v0.11.1") && !is_of_version(signed, "00", "v0.11.0"));
    assert!(!is_of_version(b"no statement", "cd", "v0.11.0"));
}
