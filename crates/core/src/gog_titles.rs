//! The names of what a GOG account owns.
//!
//! Signing in tells the store which products an account owns, as numbers (see
//! `gog_account`). To show them as a list of games, each number needs its name and
//! picture. GOG's public listing gives those for many products in one answer, to
//! anyone, with no key: so the person's sign-in is not used for this at all.
//!
//! That listing knows nothing of some products an account owns (ones GOG no
//! longer sells, among others). For those, and only for those, GOG is asked for the
//! account's own list with the person's sign-in (see [`of_account`]), once.
//!
//! What was learnt is kept in the cache folder, so each product is asked about
//! once. It can be thrown away: it is asked for again.
//!
//! [Run against api.gog.com on 2026-12-05: four products in one answer, each with
//! `id`, `title`, `game_type` and `images.logo2x`; sixty in one request were refused
//! (400), so they are asked for fifty at a time.]

use crate::http::Http;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// How many products one request asks about.
const AT_A_TIME: usize = 50;

/// One product an account owns, as much of it as a list needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Title {
    pub id: u64,
    /// Empty where GOG had nothing to say of the number (it no longer lists it).
    #[serde(default)]
    pub title: String,
    /// Its picture, at one of GOG's own picture addresses; empty with none.
    #[serde(default)]
    pub picture: String,
    /// `game`, `pack` or `dlc`, as GOG writes them.
    #[serde(default)]
    pub kind: String,
    /// The account's own list was asked about it too, and did not name it either:
    /// not to be asked again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked_as_account: bool,
}

impl Title {
    /// Something to install and play by itself: not extra content for another game
    /// (found on that game's page), and not a number GOG says nothing of.
    pub fn is_a_game(&self) -> bool {
        !self.title.is_empty() && self.kind != "dlc"
    }

    fn unknown(id: u64) -> Title {
        Title { id, title: String::new(), picture: String::new(), kind: String::new(), asked_as_account: false }
    }

    /// Nothing is known of it yet, and the account's own list has not been asked.
    fn open_question(&self) -> bool {
        self.title.is_empty() && !self.asked_as_account
    }
}

/// Is any of these one the public listing could not name, with the account's own
/// list still to be asked? Then [`of_account`] is worth the person's sign-in.
pub fn any_unnamed(titles: &[Title]) -> bool {
    titles.iter().any(Title::open_question)
}

fn kept_in(kept: &Path) -> HashMap<u64, Title> {
    std::fs::read_to_string(kept)
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<Title>>(&text).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|title| (title.id, title))
        .collect()
}

/// Only what the account owns now is kept. Written beside and moved into place, so
/// that a half-written file is never read.
fn keep(kept: &Path, owned: &[u64], known: &HashMap<u64, Title>) {
    let mut keep: Vec<&Title> = owned.iter().filter_map(|id| known.get(id)).collect();
    keep.sort_by_key(|title| title.id);
    if let (Some(folder), Ok(text)) = (kept.parent(), serde_json::to_string(&keep)) {
        let beside = kept.with_extension("writing");
        if std::fs::create_dir_all(folder).is_ok() && std::fs::write(&beside, text).is_ok() {
            let _ = std::fs::rename(&beside, kept);
        }
    }
}

/// GOG's address for one page of an account's own list of games, asked with the
/// account's working key.
pub fn account_url(page: u32) -> String {
    format!("https://embed.gog.com/account/getFilteredProducts?mediaType=1&page={page}")
}

/// The most pages of an account's list that are read: far more than any account has.
const MOST_PAGES: u32 = 400;

/// Name what the public listing could not, from the account's own list of its
/// games: asked of GOG with the account's working key, page by page. Only products
/// the account owns that are still unnamed are taken from it. When every page was
/// read, what is still unnamed is marked as asked, and is not asked about again.
/// Says how many were named.
///
/// [The shape of the answer is the one Heroic and Minigalaxy read:
/// `{"totalPages":N,"products":[{"id":..,"title":"..","image":"//images-…/hash"}]}`,
/// the picture's address wanting `_392.jpg` after it.]
pub fn of_account(
    http: &dyn Http,
    access: &str,
    kept: &Path,
    owned: &[u64],
    going: &dyn Fn() -> bool,
) -> crate::error::Result<usize> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Page {
        #[serde(default)]
        total_pages: u32,
        #[serde(default)]
        products: Vec<serde_json::Value>,
    }
    #[derive(Deserialize)]
    struct Product {
        id: u64,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        image: Option<String>,
    }
    let unreadable = || crate::error::Error::Parse("GOG's answer could not be read.".into());
    let mut known = kept_in(kept);
    let mut named = 0;
    let mut page = 1;
    let whole = loop {
        if !going() {
            break false;
        }
        let answer = http.get_signed(&account_url(page), &format!("Bearer {access}"))?;
        let read: Page = serde_json::from_str(&answer).map_err(|_| unreadable())?;
        // An account that owns things has a list with something in it. An answer
        // with nothing in it is not that list (another shape than was expected,
        // or GOG saying something else): not taken for "asked, and not named".
        if page == 1 && read.products.is_empty() {
            return Err(unreadable());
        }
        for product in read.products.into_iter().filter_map(|one| serde_json::from_value::<Product>(one).ok()) {
            let title: String = product.title.unwrap_or_default().trim().chars().take(200).collect();
            let unnamed = known.get(&product.id).is_none_or(|have| have.title.is_empty());
            if title.is_empty() || !unnamed || !owned.contains(&product.id) {
                continue;
            }
            let image =
                product.image.filter(|image| !image.is_empty()).map(|image| picture(&format!("{image}_392.jpg")));
            let kind = "game".to_string(); // (not shown)
            known.insert(
                product.id,
                Title { id: product.id, title, picture: image.unwrap_or_default(), kind, asked_as_account: true },
            );
            named += 1;
        }
        if page >= read.total_pages.min(MOST_PAGES) {
            break true;
        }
        page += 1;
    };
    if whole {
        for id in owned {
            known.entry(*id).or_insert_with(|| Title::unknown(*id));
        }
        for title in known.values_mut().filter(|title| title.title.is_empty()) {
            title.asked_as_account = true;
        }
    }
    if going() && (whole || named > 0) {
        keep(kept, owned, &known);
    }
    Ok(named)
}

/// GOG's public address for what it says of several products at once.
pub fn url(ids: &[u64]) -> String {
    let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
    format!("https://api.gog.com/products?ids={}", ids.join(","))
}

/// One of GOG's own picture addresses, as a full one; nothing for any other.
fn picture(address: &str) -> String {
    let full = if address.starts_with("//") { format!("https:{address}") } else { address.to_string() };
    let host = full.strip_prefix("https://").and_then(|rest| rest.split('/').next()).unwrap_or("");
    // A host is letters, digits, dots and dashes: nothing that could make the part
    // looked at here not be where the address leads (a name before an "@").
    let plain_host = host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    let own = plain_host
        && full.strip_prefix("https://").is_some_and(|rest| rest.contains('/'))
        && (host == "images.gog.com"
            || host == "images.gog-statics.com"
            || (host.starts_with("images-") && host.ends_with(".gog-statics.com")));
    let plain = !full.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '?' | '#' | '@' | '\\'));
    if own && plain && full.len() <= 300 {
        full
    } else {
        String::new()
    }
}

/// What one answer says of the products asked about. Only those asked about are
/// taken from it, each once. Nothing where the answer is not a list at all: that is
/// not GOG speaking (a sign-in page of the network's own, say), and says nothing of
/// what GOG knows.
fn read(answer: &str, asked: &[u64]) -> Option<Vec<Title>> {
    #[derive(Deserialize)]
    struct Product {
        id: u64,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        game_type: Option<String>,
        #[serde(default)]
        images: Option<Images>,
    }
    #[derive(Deserialize)]
    struct Images {
        #[serde(default)]
        logo2x: Option<String>,
    }
    let products: Vec<serde_json::Value> = serde_json::from_str(answer).ok()?;
    let mut found: Vec<Title> = Vec::new();
    for product in products.into_iter().filter_map(|one| serde_json::from_value::<Product>(one).ok()) {
        if !asked.contains(&product.id) || found.iter().any(|have| have.id == product.id) {
            continue;
        }
        let title: String = product.title.unwrap_or_default().trim().chars().take(200).collect();
        let kind = product.game_type.unwrap_or_default();
        found.push(Title {
            id: product.id,
            title,
            picture: product
                .images
                .and_then(|images| images.logo2x)
                .map(|address| picture(&address))
                .unwrap_or_default(),
            kind: if matches!(kind.as_str(), "game" | "pack" | "dlc") { kind } else { String::new() },
            asked_as_account: false,
        });
    }
    Some(found)
}

/// What is known of each product the account owns, in the order of their names:
/// read from `kept` (a file in the cache folder), and GOG asked about the rest,
/// fifty at a time, for as long as `going` says to. What GOG answered is kept,
/// also that it had nothing to say of a number; what it did not answer (no network)
/// is asked for again next time.
pub fn of(http: &dyn Http, kept: &Path, owned: &[u64], going: &dyn Fn() -> bool) -> Vec<Title> {
    let mut known = kept_in(kept);
    let missing: Vec<u64> = owned.iter().copied().filter(|id| !known.contains_key(id)).collect();
    let mut learnt = false;
    for some in missing.chunks(AT_A_TIME) {
        if !going() {
            break;
        }
        let Some(said) = http.get(&url(some)).ok().and_then(|answer| read(&answer, some)) else { break };
        for id in some {
            let title = said.iter().find(|title| title.id == *id).cloned();
            known.insert(*id, title.unwrap_or(Title::unknown(*id)));
        }
        learnt = true;
    }
    // Not written once told to stop: signed out meanwhile, nothing of the account is
    // to be kept.
    if learnt && going() {
        keep(kept, owned, &known);
    }
    let mut titles: Vec<Title> = owned.iter().filter_map(|id| known.get(id).cloned()).collect();
    titles.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()).then(a.id.cmp(&b.id)));
    titles.dedup_by_key(|title| title.id);
    titles
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{Error, Result};
    use std::sync::Mutex;

    /// Answers as GOG does for the numbers it knows (odd ones here), and notes what
    /// it was asked.
    #[derive(Default)]
    struct Gog {
        asked: Mutex<Vec<String>>,
        down: Mutex<bool>,
        garbled: Mutex<bool>,
    }

    impl Http for Gog {
        fn get(&self, url: &str) -> Result<String> {
            self.asked.lock().unwrap().push(url.to_string());
            if *self.down.lock().unwrap() {
                return Err(Error::Network("no network".to_string()));
            }
            if *self.garbled.lock().unwrap() {
                return Ok("<html>Sign in to this network</html>".to_string());
            }
            let ids =
                url.strip_prefix("https://api.gog.com/products?ids=").ok_or_else(|| Error::NotFound(url.into()))?;
            let products: Vec<String> = ids
                .split(',')
                .filter_map(|id| id.parse::<u64>().ok())
                .filter(|id| id % 2 == 1)
                .map(|id| {
                    let kind = if id == 9 { "dlc" } else { "game" };
                    format!(
                        r#"{{"id":{id},"title":" Game {id} ","game_type":"{kind}","images":{{"logo2x":"//images-4.gog-statics.com/p{id}.jpg"}}}}"#
                    )
                })
                .collect();
            // And something nobody asked about, which is not to be taken.
            Ok(format!(r#"[{},{{"id":4242,"title":"Not asked for","game_type":"game"}}]"#, products.join(",")))
        }
        fn download(&self, url: &str, _: &Path, _: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<String> {
            Err(Error::NotFound(url.to_string()))
        }
        /// The account's own list, in two pages, to whoever shows its key: it names
        /// the even numbers 2 and 4, a product the account does not own, one it does
        /// and the public listing named already, and one with no name.
        fn get_signed(&self, url: &str, authorization: &str) -> Result<String> {
            self.asked.lock().unwrap().push(format!("signed {url}"));
            if authorization == "Bearer EMPTY" {
                return Ok(r#"{"message":"something else"}"#.to_string());
            }
            if authorization != "Bearer WORKING" {
                return Err(Error::Status { code: 401, url: url.to_string() });
            }
            if *self.down.lock().unwrap() {
                return Err(Error::Network("no network".to_string()));
            }
            match url.rsplit_once("page=").map(|(_, page)| page) {
                Some("1") => Ok(r#"{"totalPages":2,"products":[
                    {"id":2,"title":" Old Game Two ","image":"//images-2.gog-statics.com/hash2"},
                    {"id":1,"title":"Another name for one","image":"//images-2.gog-statics.com/hash1"},
                    {"id":4242,"title":"Not owned","image":""}]}"#
                    .to_string()),
                Some("2") => Ok(r#"{"totalPages":2,"products":[
                    {"id":4,"title":"Old Game Four","image":"https://example.org/elsewhere"},
                    {"id":6,"title":"  "}, "not a product"]}"#
                    .to_string()),
                _ => Err(Error::NotFound(url.to_string())),
            }
        }
    }

    #[test]
    fn what_an_account_owns_is_named_once_and_kept() {
        let folder = std::env::temp_dir().join(format!("bilby-gog-titles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let kept = folder.join("cache").join("gog-owned.json");
        let gog = Gog::default();
        let owned: Vec<u64> = (1..=120).collect();
        let titles = of(&gog, &kept, &owned, &|| true);
        // Asked fifty at a time, and nothing but numbers goes into the address.
        let asked = gog.asked.lock().unwrap().clone();
        assert_eq!(asked.len(), 3);
        assert!(asked[0].starts_with("https://api.gog.com/products?ids=1,2,3,") && asked[0].ends_with(",50"));
        assert_eq!(asked[2].matches(',').count(), 19);
        // All 120 are known of, the even ones as numbers GOG says nothing of.
        assert_eq!(titles.len(), 120);
        let games: Vec<&Title> = titles.iter().filter(|title| title.is_a_game()).collect();
        assert_eq!(games.len(), 59, "sixty odd numbers, one of them extra content");
        assert!(games.iter().all(|title| title.id % 2 == 1 && title.id != 9 && title.id != 4242));
        // By name, as people read them; trimmed; with a full picture address.
        assert_eq!(games[0].title, "Game 1");
        assert_eq!(games[1].title, "Game 101");
        assert_eq!(games[0].picture, "https://images-4.gog-statics.com/p1.jpg");
        // A second time nothing is asked: it is all in the file.
        assert_eq!(of(&gog, &kept, &owned, &|| true), titles);
        assert_eq!(gog.asked.lock().unwrap().len(), 3);
        // One more owned: only that one is asked about. One no longer owned is dropped.
        let mut now: Vec<u64> = (2..=121).collect();
        let more = of(&gog, &kept, &now, &|| true);
        assert_eq!(gog.asked.lock().unwrap().last().unwrap(), "https://api.gog.com/products?ids=121");
        assert!(more.iter().any(|title| title.id == 121) && !more.iter().any(|title| title.id == 1));
        // With no network, what is known is still shown, and the rest is asked for
        // again next time rather than written down as unknown.
        *gog.down.lock().unwrap() = true;
        now.push(123);
        let offline = of(&gog, &kept, &now, &|| true);
        assert_eq!(offline.len(), 120);
        *gog.down.lock().unwrap() = false;
        assert!(of(&gog, &kept, &now, &|| true).iter().any(|title| title.id == 123 && title.is_a_game()));
        // An answer that is not GOG's list (a network's own sign-in page) is not
        // taken for "GOG knows nothing of these": they are asked about again.
        *gog.garbled.lock().unwrap() = true;
        now.push(127);
        assert!(!of(&gog, &kept, &now, &|| true).iter().any(|title| title.id == 127));
        *gog.garbled.lock().unwrap() = false;
        assert!(of(&gog, &kept, &now, &|| true).iter().any(|title| title.id == 127 && title.is_a_game()));
        // Told to stop, nothing is asked.
        let before = gog.asked.lock().unwrap().len();
        now.push(125);
        of(&gog, &kept, &now, &|| false);
        assert_eq!(gog.asked.lock().unwrap().len(), before);
        // A file that is not ours is passed over, not trusted.
        std::fs::write(&kept, "not json").unwrap();
        assert_eq!(of(&gog, &kept, &[1, 3], &|| true).len(), 2);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn what_the_public_listing_cannot_name_is_asked_of_the_account_once() {
        let folder = std::env::temp_dir().join(format!("bilby-gog-titles-account-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let kept = folder.join("gog-owned.json");
        let gog = Gog::default();
        let owned: Vec<u64> = (1..=8).collect();
        let public = of(&gog, &kept, &owned, &|| true);
        // The even ones are unnamed, and worth asking the account about.
        assert_eq!(public.iter().filter(|title| title.is_a_game()).count(), 4);
        assert!(any_unnamed(&public));
        // The wrong key, or no network: nothing changes, and it is still to be asked.
        assert!(of_account(&gog, "WRONG", &kept, &owned, &|| true).is_err());
        *gog.down.lock().unwrap() = true;
        assert!(of_account(&gog, "WORKING", &kept, &owned, &|| true).is_err());
        *gog.down.lock().unwrap() = false;
        assert!(any_unnamed(&of(&gog, &kept, &owned, &|| true)));
        // Asked: two are named, from both pages. What the public listing named keeps
        // its name, and nothing the account does not own comes in.
        assert_eq!(of_account(&gog, "WORKING", &kept, &owned, &|| true).unwrap(), 2);
        let now = of(&gog, &kept, &owned, &|| true);
        let name = |id: u64| now.iter().find(|title| title.id == id).unwrap().title.clone();
        assert_eq!(
            (name(2), name(4), name(1), name(6)),
            ("Old Game Two".into(), "Old Game Four".into(), "Game 1".into(), String::new())
        );
        assert!(!now.iter().any(|title| title.id == 4242));
        let two = now.iter().find(|title| title.id == 2).unwrap();
        assert_eq!(two.picture, "https://images-2.gog-statics.com/hash2_392.jpg");
        assert!(two.is_a_game());
        assert_eq!(now.iter().find(|title| title.id == 4).unwrap().picture, "", "a picture from elsewhere");
        // What neither could name is not asked about again; and a product bought
        // later that the public listing cannot name is.
        assert!(!any_unnamed(&now));
        let signed = |gog: &Gog| gog.asked.lock().unwrap().iter().filter(|url| url.starts_with("signed ")).count();
        assert_eq!(signed(&gog), 4, "one refused, one without network, then two pages");
        let more: Vec<u64> = (1..=10).collect();
        assert!(any_unnamed(&of(&gog, &kept, &more, &|| true)));
        // An answer with no list in it is not "asked, and not named".
        assert!(of_account(&gog, "EMPTY", &kept, &more, &|| true).is_err());
        assert!(any_unnamed(&of(&gog, &kept, &more, &|| true)));
        // Told to stop (signed out meanwhile): nothing is asked, nothing written.
        let before = std::fs::read_to_string(&kept).unwrap();
        assert_eq!(of_account(&gog, "WORKING", &kept, &more, &|| false).unwrap(), 0);
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), before);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn only_gogs_own_pictures_and_kinds_are_taken() {
        assert_eq!(picture("//images-1.gog-statics.com/a.png"), "https://images-1.gog-statics.com/a.png");
        assert_eq!(picture("https://images.gog.com/a.png"), "https://images.gog.com/a.png");
        for not in [
            "https://images-@evil.org#.gog-statics.com",
            "https://images-x@evil.org/.gog-statics.com/a",
            "https://images.gog.com",
            "http://images.gog.com/a.png",
            "https://example.org/a.png",
            "//images-1.gog-statics.com.evil.org/a",
            "https://images.gog.com/a?b",
            "file:///etc/passwd",
            "",
        ] {
            assert_eq!(picture(not), "", "{not}");
        }
        let said = read(
            r#"[{"id":1,"title":"A","game_type":"script","images":{"logo2x":"https://example.org/x"}},{"id":1,"title":"Again"},{"no":"id"},7,{"id":2}]"#,
            &[1, 2],
        );
        let said = said.unwrap();
        assert_eq!(said.len(), 2);
        assert_eq!((said[0].title.as_str(), said[0].kind.as_str(), said[0].picture.as_str()), ("A", "", ""));
        assert!(!said[1].is_a_game());
        assert!(read("not json", &[1]).is_none() && read(r#"{"id":1}"#, &[1]).is_none());
        assert_eq!(read("[]", &[1]), Some(Vec::new()));
    }
}
