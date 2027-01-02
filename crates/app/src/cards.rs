//! Tiles: one app as the lists on every page show it.

use crate::pictures::{large_picture_for, own_icon, picture_for};
use crate::state::{Favourite, InstalledApp};
use crate::text::{counted, initials, l, ratings_text};
use crate::{i18n, App, AppCard, AppWindow, OptionRow, Store};
use crumpet_fetch::catalog::UpdateStatus;
use crumpet_fetch::model::{human_size, AppId, AppSummary, Discount, InstallOption, SourceKind};
use crumpet_fetch_install::install::{self, Action};
use slint::{Model, ModelRc, SharedString, VecModel};
use std::collections::HashMap;
use std::sync::Arc;

/// What a source said of an app when it was last on a card: what it costs, or its version
/// where it costs nothing; and on sale, the usual price and how much is off ("−50%").
#[derive(Clone, Default)]
pub(crate) struct SourceFact {
    pub(crate) fact: String,
    pub(crate) was: String,
    pub(crate) off: String,
}

/// How much is off, as it is said beside every price on sale: "−50%". Worked out from the
/// two prices where the store gave the old one and no figure; empty where that cannot be.
pub(crate) fn cut_said(cut: &Discount, price: &str) -> String {
    let cents = crumpet_fetch::safety::price_cents;
    let percent = match cut.percent {
        0 => cents(&cut.was)
            .zip(cents(price))
            .filter(|(was, now)| now < was)
            .map_or(0, |(was, now)| (u128::from(was - now) * 100 + u128::from(was / 2)) / u128::from(was)),
        said => said.into(),
    };
    if percent == 0 {
        return String::new();
    }
    format!("−{percent}%")
}

/// What an app is, in the language in use where Crumpet wrote it: word for word one of our
/// own texts, or of an AI model all of them, which have the size and the maker in them.
/// Everything else is its maker's or its store's, and stays as they wrote it.
pub(crate) fn summary_shown(id: &AppId, summary: &str) -> SharedString {
    match id.source {
        SourceKind::HuggingFace => l(summary),
        _ => i18n::exact(summary).into(),
    }
}

fn shown_by_id(id: &str, summary: &str) -> SharedString {
    AppId::parse(id).map_or_else(|| i18n::exact(summary).into(), |id| summary_shown(&id, summary))
}

/// How a listing shows something for adults: the card as it is, but for its logo,
/// which is covered, and what it says about itself, which gives way to a warning
/// until it is chosen.
pub(crate) fn covered(card: AppCard) -> AppCard {
    AppCard {
        summary: format!("{}. {}", i18n::tr("Adult content"), i18n::tr("Select to view")).into(),
        initials: "A".into(), // (not shown)
        tint: slint::Color::from_rgb_u8(0x55, 0x5b, 0x68),
        icon: Default::default(),
        adult: true,
        byline: card.author.clone(),
        foot: SharedString::new(),
        more: SharedString::new(),
        ..card
    }
}

/// A source's place in `Theme.source-hues`, the colour its cards are marked with.
/// The theme lists the colours in this order, after an empty place 0 for "no source".
pub(crate) fn source_hue(kind: SourceKind) -> i32 {
    match kind {
        SourceKind::GitHub => 1,
        SourceKind::Flathub => 2,
        SourceKind::Codeberg => 3,
        SourceKind::Aur => 4,
        SourceKind::Pacman => 5,
        SourceKind::Apt => 6,
        SourceKind::Dnf => 7,
        SourceKind::Zypper => 8,
        // (No device has both: openSUSE's colour serves Alpine's too.)
        SourceKind::Apk => 8,
        SourceKind::Web => 9,
        SourceKind::GitLab => 10,
        SourceKind::Homebrew => 11,
        // (No device has both: Homebrew's programs have no place on Ubuntu Touch, whose store
        // this is.)
        SourceKind::OpenStore => 11,
        SourceKind::Winget => 12,
        SourceKind::Snap => 13,
        SourceKind::FDroid => 14,
        SourceKind::Steam => 15,
        SourceKind::MacAppStore => 16,
        SourceKind::MicrosoftStore => 17,
        SourceKind::Gog => 18,
        SourceKind::GooglePlay => 19,
        // (Stores the person added, whatever their format, share a colour.)
        SourceKind::Own | SourceKind::FlatpakStore => 20,
        SourceKind::Recipe => 21,
        SourceKind::Torrent => 22,
        // Repositories in F-Droid's format (IzzyOnDroid, makers' own): each is a source
        // of its own, so not in F-Droid's colour.
        SourceKind::Repo => 23,
        // (No device has both: those are Android's, and Epic's games are a computer's.)
        SourceKind::Epic => 23,
        // (Nor F-Droid and Amazon's games, in the same way.)
        SourceKind::Amazon => 14,
        // (Nor Google Play and a computer's launchers.)
        SourceKind::Launchers => 19,
        // (Nor what other people made for a game or an app.)
        SourceKind::AddOns | SourceKind::Extensions => 13,
        // (The Microsoft Store's: it is the same shop's.)
        SourceKind::XboxCloud => 17,
        // (Nor openSUSE's packages, except on openSUSE itself.)
        SourceKind::HuggingFace => 8,
        // The person's own games for older consoles: Crumpet Games shows them, not this.
        SourceKind::Retro => 0,
        // (Not offered yet: see `not_yet`.)
        SourceKind::Itch | SourceKind::Elsewhere | SourceKind::FreeToGame => 0,
        // (No device has both: these run on Linux, and that is a Mac's store.)
        SourceKind::Server => 16,
        // (Of these, too, no device has both: Scoop is Windows', the Snap Store Linux's;
        // deb-get is Debian's kin's, the AUR Arch's; AppImages are Linux's, the App Store a Mac's;
        // the Macs' own updates are not on Windows, nor winget on a Mac.)
        SourceKind::Scoop => 13,
        SourceKind::DebGet => 4,
        SourceKind::AppImageHub => 16,
        SourceKind::Sparkle => 12,
        // (Two that can be beside each other on one device, but never as sources of one
        // app: nothing is both a font and a game, or both an Android app and one of
        // Xbox's streamed games.)
        SourceKind::Fonts => 18,
        SourceKind::Obtainium => 17,
    }
}

/// What the source an app id names is called on its card: an Android app
/// repository by its own name ("IzzyOnDroid", or the name one the person added gave
/// itself), never by the kind's, and so any store the person added; the rest by their
/// kind's name. The settings are passed in, since a caller may already hold the state.
pub(crate) fn source_name(id: &str, settings: &crate::state::Settings) -> String {
    let Some(id) = AppId::parse(id) else { return String::new() };
    if id.source == SourceKind::Repo {
        let repository = id.key.split_once('/').map_or("", |(repository, _)| repository);
        let listed = crumpet_fetch::fdroid::listed(&settings.repositories.for_fetch());
        if let Some(listed) = listed.into_iter().find(|listed| listed.id == repository) {
            return listed.name;
        }
    }
    let store = id.key.split_once('/').map_or("", |(store, _)| store);
    let added = match id.source {
        SourceKind::Own => settings
            .own_sources
            .iter()
            .find(|own| crumpet_fetch::source::own::slug(&own.name) == store)
            .map(|own| &own.name),
        SourceKind::FlatpakStore => {
            settings.flatpak_stores.iter().find(|kept| kept.remote == store).map(|kept| &kept.name)
        }
        _ => None,
    };
    if let Some(name) = added {
        return name.clone();
    }
    id.source.label().to_string()
}

/// A found app's source, said the same way, from what the app says of itself.
pub(crate) fn summary_source_name(app: &AppSummary) -> String {
    match (app.id.source, app.origin.as_deref()) {
        (SourceKind::Repo, Some(origin)) if !origin.trim().is_empty() => origin.to_string(),
        _ => app.id.source.label().to_string(),
    }
}

/// What a tile says besides its name, its description and its figures: the line under
/// the name, what stands in the figures' place where there are none, and what goes in the
/// lines a short description leaves free. Whatever an app has nothing to say of (many
/// have no maker, no rating or a description of three words), its tile fills with
/// something else that is known, and nothing is said twice.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Fillers {
    pub byline: String,
    pub foot: String,
    pub more: String,
}

/// `figures`: a rating or a count stands on the tile's last line. `used`: how many use it,
/// where the rating has the place that would have been in.
pub(crate) fn fillers(app: &AppSummary, figures: bool, used: &str) -> Fillers {
    const MOST: usize = 2;
    let web = app.id.source == SourceKind::Web;
    // What the card's chip says already: a store's list that names no maker gives the
    // store's name in their place, and a website's chip may be its address. (And some makers
    // are named as their app is.)
    // (A torrent's says only that it is one: where it was found is worth the line.)
    let chip = match app.id.source {
        SourceKind::Torrent => "Torrent",
        source => app.origin.as_deref().unwrap_or(source.label()),
    };
    let said = |name: &str| [chip, app.id.source.label(), app.name.trim()].contains(&name);
    let maker = Some(app.author.trim()).filter(|maker| !said(maker)).unwrap_or_default();
    // (A website's address, which a list kept by hand gives no maker for.)
    let host = if web { app.id.key.trim_start_matches("www.") } else { "" };
    let host = if said(host) { "" } else { host };
    let game = app.game_kind.and_then(|key| crumpet_fetch::categories::GAME_KINDS.iter().find(|kind| kind.key == key));
    // (Of what is only sold at a store of games, "Games" says nothing.)
    let of_games = app.id.source.has_only_games() || app.id.source == SourceKind::AddOns;
    let filed = app.categories.first().filter(|key| !(**key == "games" && of_games));
    let filed = filed.and_then(|key| crumpet_fetch::categories::by_key(key));
    let mut kind = game.map(|kind| kind.title).or(filed.map(|kind| kind.title)).map(i18n::tr).unwrap_or_default();
    let byline = match (maker.is_empty(), host.is_empty()) {
        (false, _) => maker.to_string(),
        (true, false) => host.to_string(),
        (true, true) => std::mem::take(&mut kind),
    };
    // (Of what the system has, some say only that it is "installed".)
    let version = app.version.as_deref().map(str::trim).filter(|said| said.contains(|c: char| c.is_ascii_digit()));
    let version =
        version.map(|version| i18n::tr("Version {}").replacen("{}", version.trim_start_matches(['v', 'V']), 1));
    // (Which browser is on its page: with its name the line was too long for a TV's tile in
    // most languages.)
    let opens = if web { i18n::tr("Opens in a browser") } else { String::new() };
    let licence = i18n::tr(crumpet_fetch::advice::licence_kind(app.license.as_deref().unwrap_or_default()));
    // The most telling first.
    let mut known: Vec<String> = [opens, kind, licence, used.to_string(), version.unwrap_or_default()]
        .into_iter()
        .filter(|said| !said.is_empty())
        .collect();
    let foot = if figures || known.is_empty() { String::new() } else { known.remove(0) };
    known.truncate(MOST);
    Fillers { byline, foot, more: known.join(BETWEEN) }
}

/// Between two of the things a tile says on one line.
const BETWEEN: &str = "  ·  ";

/// A card in a row of this name: it does not say the row's own name again ("Web browsers"
/// on every tile under "Web browsers"). Nor, in a search, the word it was found by.
pub(crate) fn under(card: AppCard, heading: &str) -> AppCard {
    let mut said: std::collections::VecDeque<&str> =
        card.more.split(BETWEEN).filter(|said| !said.is_empty() && *said != heading).collect();
    let foot = match card.foot == heading && !heading.is_empty() {
        true => said.pop_front().unwrap_or_default().into(),
        false => card.foot.clone(),
    };
    let more = Vec::from(said).join(BETWEEN).into();
    let byline = if card.byline == heading { SharedString::new() } else { card.byline.clone() };
    AppCard { byline, foot, more, ..card }
}

/// The same for an app known by little more than its name: one in the library, or a favourite.
pub(crate) fn fillers_of(id: &str, name: &str, author: &str, version: &str) -> Fillers {
    let Some(id) = AppId::parse(id) else { return Fillers { byline: author.to_string(), ..Default::default() } };
    let mut app = AppSummary::new(id, name);
    app.author = author.to_string();
    app.version = Some(version.to_string());
    fillers(&app, false, "")
}

/// What a source's own list says of an app that Crumpet Market's own rows name with
/// little more than its name: its maker, its licence, how many use it. The list is on the
/// device already, but its entry gives way to the row's, and what it said went with it.
pub(crate) fn filled_from(app: &mut AppSummary, listed: &AppSummary) {
    if app.author.trim().is_empty() {
        app.author = listed.author.clone();
    }
    app.license = app.license.take().or_else(|| listed.license.clone());
    app.version = app.version.take().or_else(|| listed.version.clone());
    app.popularity = app.popularity.or(listed.popularity);
    app.downloads = app.downloads.or(listed.downloads);
    app.space = app.space.or(listed.space);
    app.installed_size = app.installed_size.or(listed.installed_size);
    app.game_kind = app.game_kind.or(listed.game_kind);
    app.verified |= listed.verified;
}

/// The colour of the source an app id names, or 0 where it names none.
pub(crate) fn hue_of(id: &str) -> i32 {
    AppId::parse(id).map_or(0, |id| source_hue(id.source))
}

/// The colours of an app's other sources, for the dots beside its source's name: at
/// most two, each source once, and not the colour of the one it is shown from.
pub(crate) fn other_hues(lead: SourceKind, others: &[AppSummary]) -> ModelRc<i32> {
    hues_beside(lead, others.iter().map(|other| other.id.source))
}

/// The same, from the sources themselves.
pub(crate) fn hues_beside(lead: SourceKind, others: impl Iterator<Item = SourceKind>) -> ModelRc<i32> {
    let mut hues: Vec<i32> = Vec::new();
    for hue in others.map(source_hue) {
        if hue != source_hue(lead) && !hues.contains(&hue) && hues.len() < 2 {
            hues.push(hue);
        }
    }
    // The same hues are the same list each time: a card made again with nothing
    // different is then equal to the one on screen, which is left as it is (see
    // `models::put`) and not drawn again.
    thread_local! {
        static KEPT: std::cell::RefCell<std::collections::HashMap<Vec<i32>, ModelRc<i32>>> = Default::default();
    }
    KEPT.with(|kept| {
        kept.borrow_mut().entry(hues.clone()).or_insert_with(|| ModelRc::new(VecModel::from(hues))).clone()
    })
}

pub(crate) const TINTS: [u32; 10] =
    [0x5b8def, 0x8e6cf0, 0xe0679a, 0xe8804a, 0xd9a521, 0x4fb477, 0x2fa7a0, 0x3d9bd8, 0x7a86a8, 0xc65fd0];

pub(crate) fn tint_for(id: &str) -> slint::Color {
    let key = id.split_once(':').map(|(_, key)| key).unwrap_or(id);
    let hash = key.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    slint::Color::from_argb_encoded(0xff00_0000 | TINTS[hash as usize % TINTS.len()])
}

/// Release notes are Markdown, often with HTML mixed in; show them as readable plain
/// text. Links keep their words, images and tags go, list markers become bullets.
/// `install-index` values from here up mean "the hidden file numbered index - this".
pub(crate) const HIDDEN_BASE: i32 = 1000;

/// The share of an app's ratings at five stars, then four, down to one. Empty when the
/// breakdown is not known.
pub(crate) fn spread_shares(rating: crumpet_fetch::model::Rating) -> ModelRc<f32> {
    let total: u32 = rating.spread.iter().sum();
    if total == 0 {
        return ModelRc::default();
    }
    let shares: Vec<f32> = rating.spread.iter().rev().map(|n| *n as f32 / total as f32).collect();
    ModelRc::new(VecModel::from(shares))
}

pub(crate) fn option_row(o: &InstallOption) -> OptionRow {
    // Something another store installs is not a file: it goes by what pressing it
    // does ("Install with Steam"), with a line on what that means.
    use crumpet_fetch::asset::Format;
    let handover = o.info.format == Format::StoreApp;
    let (label, file) = match (handover, o.plan.verb.starts_with("Install")) {
        // A game its maker's launcher installs and starts: what pressing it does.
        (false, _) if o.info.format == Format::LauncherGame => {
            (l(&o.plan.verb), l("It installs the game there, keeps it up to date and starts it."))
        }
        // (not shown)
        // "Portable archive · x86_64": each part by itself, the kind of file in words
        // and the processor as it is named.
        (false, _) => {
            let parts: Vec<String> = o.label().split(" · ").map(crate::i18n::tr).collect();
            (parts.join(" · ").into(), o.asset.name.clone().into())
        }
        (true, true) => (l(&o.asset.name), l("The store downloads it, installs it and keeps it up to date.")),
        (true, false) => (l(&o.asset.name), l("Opens its page there, where it can be bought or looked at.")),
    };
    OptionRow {
        handover: handover || o.info.format == Format::LauncherGame,
        file,
        label,
        size: human_size(o.asset.size).into(),
        host: SharedString::new(),
        note: l(o.verdict.note.clone().unwrap_or_default()),
        native: o.verdict.level == crumpet_fetch::compat::Level::Native,
        verified: install::checkable_digest(&o.asset).is_some() && o.plan.action != Action::ShowCommand,
        verb: l(&o.plan.verb),
        steps: ModelRc::new(VecModel::from(o.plan.steps.iter().map(l).collect::<Vec<_>>())),
        command: o.plan.command.clone().unwrap_or_default().into(),
        // Filled in once the page knows what holds for the file its button installs.
        safety: ModelRc::default(),
    }
}

/// Why a search found an app, for its card: what kind of match it was, in a word
/// ("Tag"), and what matched ("notes").
pub(crate) fn matched_text(why: &crumpet_fetch::rank::Matched, app: &AppSummary) -> (SharedString, SharedString) {
    use crumpet_fetch::rank::Matched;
    match why {
        Matched::Name => (l("App name"), app.name.clone().into()),
        Matched::Developer => (l("Developer"), app.author.clone().into()),
        Matched::Tag(kind) => (l("Tag"), l(*kind)),
        Matched::Description(word) => (l("Description"), word.clone().into()),
        Matched::Family(service) => (l("App family"), service.clone().into()),
        // (Found by the launcher's name: "battle.net".)
        Matched::Source if app.id.source == SourceKind::Launchers => {
            (l("Source"), app.origin.clone().unwrap_or_default().into())
        }
        // (Found by what it is for: "media server".)
        Matched::Source if app.id.source == SourceKind::Server => (l("Source"), l(app.id.source.label())),
        Matched::Source => (l("Source"), l(format!("{}’s own search", app.id.source.label()))),
    }
}

/// Say of each card in a list whether it is an add-on straight under its game's
/// (`game_of`: which game's card each such card is for). One whose game was left out since
/// (narrowed to a kind, or covered) stands by itself. And a game that nothing on its own
/// card was found by says that its add-on was.
pub(crate) fn mark_under(cards: &mut [AppCard], game_of: &HashMap<SharedString, SharedString>) {
    let mut game: Option<usize> = None;
    for at in 0..cards.len() {
        let mine = game.filter(|game| game_of.get(&cards[at].id) == Some(&cards[*game].id));
        cards[at].under = mine.is_some();
        match mine {
            None => game = Some(at),
            Some(game) if cards[game].matched == l("Source") => {
                cards[game].matched = l("Add-on");
                cards[game].matched_what = cards[at].name.clone();
            }
            Some(_) => {}
        }
    }
}

/// Whether a row's one app is drawn as a banner, with its picture larger than a
/// tile's: a big new version (look 2) and a pick between the rows (look 4).
pub(crate) fn drawn_large(section: &crate::Section) -> bool {
    matches!(section.look, 2 | 4)
}

/// A card for the top of a page: the same app, with its picture at that size.
pub(crate) fn at_the_top(card: AppCard) -> AppCard {
    let large = large_picture_for(&card.id);
    if large.size().width > 0 {
        AppCard { icon: large, ..card }
    } else {
        card
    }
}

pub(crate) fn find_card(store: &Store, id: &str) -> Option<AppCard> {
    let in_sections = store.get_sections().iter().flat_map(|s| s.apps.iter().collect::<Vec<_>>()).find(|c| c.id == id);
    in_sections
        .or_else(|| store.get_results().iter().find(|c| c.id == id))
        .or_else(|| store.get_library().iter().map(|r| r.card).find(|c| c.id == id))
        .or_else(|| store.get_favourites().iter().find(|c| c.id == id))
        .or_else(|| store.get_similar().iter().find(|c| c.id == id))
        .or_else(|| store.get_tv_ways().iter().map(|way| way.card).find(|c| c.id == id))
}

/// The id of the Library's card for the device itself, which opens its page.
pub(crate) const SYSTEM_CARD: &str = "crumpet:this-device";

/// A TV tile that is a category, not an app: what follows is the category's title.
pub(crate) const CATEGORY_CARD: &str = "category:";
/// Tiles of a TV's search page that are not apps: the orders to sort results by
/// (`sort:1`), only what is free (`free:`), only what one source gave
/// (`source:steam`, or `source:` for all), and one source to browse by itself
/// (`browse:steam`, or `browse:` to stop). Pressed like any tile, they do that.
pub(crate) const SORT_CARD: &str = "sort:"; // (not shown)
pub(crate) const FREE_CARD: &str = "free:"; // (not shown)
pub(crate) const SOURCE_CARD: &str = "source:"; // (not shown)
pub(crate) const KIND_CARD: &str = "kind:"; // (not shown)
/// A TV's tile that installs every favourite not here yet.
pub(crate) const INSTALL_ALL_CARD: &str = "install:favourites"; // (not shown)
pub(crate) const BROWSE_CARD: &str = "browse:"; // (not shown)
/// The two tiles that close a TV's home page once every source has no more: back
/// to its top, and everything fetched afresh.
pub(crate) const HOME_TOP_CARD: &str = "home:top"; // (not shown)
pub(crate) const HOME_REFRESH_CARD: &str = "home:refresh"; // (not shown)
/// The button of the banner that says GitHub's allowance is used up, on a TV.
pub(crate) const LIMIT_SIGNIN_CARD: &str = "limit:signin"; // (not shown)
/// Home's banners of what would make Crumpet Market better: the suggestion's id follows, or
/// nothing for the page of all of them.
pub(crate) const TIP_CARD: &str = "tip:"; // (not shown)
/// A TV's tile that searches again for something searched for lately.
pub(crate) const RECENT_CARD: &str = "recent:"; // (not shown)

impl App {
    /// The card for a listing. Something for adults is covered: see `covered`.
    pub fn card(&self, app: &AppSummary) -> AppCard {
        // (Read and let go of at once: the card itself looks at the state again.)
        let uncovered = {
            let state = self.state.lock().unwrap();
            state.settings.adult_uncovered && !state.settings.family_mode
        };
        if app.adult && !uncovered {
            return covered(self.card_open(app));
        }
        // Shown as it is: then it is a card like any other.
        let mut card = self.card_open(app);
        card.adult = false;
        // Known at other sources too (a search, a page or a list found so): said on
        // the card wherever it is shown, as a search's own cards say it.
        let id = app.id.to_string();
        let others: Vec<SourceKind> = crumpet_fetch::merge::sources_of(&id)
            .iter()
            .filter(|member| !member.id.eq_ignore_ascii_case(&id))
            .filter_map(|member| AppId::parse(&member.id).map(|id| id.source))
            .collect();
        if !others.is_empty() {
            card.more_sources = others.len() as i32;
            card.more_hues = hues_beside(app.id.source, others.into_iter());
        }
        card.proton = self.proton_badge(app).into();
        self.mark_tested(&mut card, app);
        card
    }

    /// The badge of a Windows game Steam runs here through Proton, on Linux:
    /// "ProtonDB Gold", once ProtonDB has been asked (see `ask_proton`); asked for
    /// next where it has not been.
    fn proton_badge(&self, app: &AppSummary) -> String {
        let linux = self.platform.read().unwrap().os == crumpet_fetch::platform::Os::Linux;
        let asks = self.state.lock().unwrap().settings.asks(crate::information::PROTONDB);
        if !(linux && asks && app.through_proton && app.id.source == SourceKind::Steam) {
            return String::new();
        }
        let mut proton = self.proton.lock().unwrap();
        match proton.0.get(&app.id.key) {
            Some(tier) if !tier.is_empty() => i18n::tr("ProtonDB {}").replacen("{}", &i18n::tr(tier), 1),
            Some(_) => String::new(),
            None => {
                proton.1.insert(app.id.key.clone());
                String::new()
            }
        }
    }

    /// Ask ProtonDB about the games whose cards are waiting for a badge, a few at a
    /// time, each once in a run; the cards are drawn again when they are known.
    pub(crate) fn ask_proton(self: &Arc<Self>, ui: &AppWindow) {
        let wanted: Vec<String> = {
            let asks = self.state().settings.asks(crate::information::PROTONDB);
            let mut proton = self.proton.lock().unwrap();
            if !asks {
                proton.1.clear();
            }
            let asked: Vec<String> = proton.1.iter().take(16).cloned().collect();
            // (Marked as asked at once, so a card drawn meanwhile does not ask again.)
            for key in &asked {
                proton.1.remove(key);
                proton.0.entry(key.clone()).or_default();
            }
            asked
        };
        if wanted.is_empty() {
            return;
        }
        let _ = ui;
        self.job(
            move |app| {
                let http = app.catalog().http();
                wanted
                    .into_iter()
                    .map(|key| {
                        let found = crumpet_fetch::meta::protondb::of_steam_game(http.as_ref(), &key).ok().flatten();
                        let tier =
                            found.map(|found| crumpet_fetch::meta::protondb::tier_label(&found.tier)).unwrap_or("");
                        (key, tier.to_string())
                    })
                    .collect::<Vec<_>>()
            },
            move |app, ui, found| {
                let news = found.iter().any(|(_, tier)| !tier.is_empty());
                app.proton.lock().unwrap().0.extend(found);
                if news {
                    app.refresh(ui);
                }
            },
        );
    }

    /// The card as it is, for the app's own page.
    pub(crate) fn card_open(&self, app: &AppSummary) -> AppCard {
        let id = app.id.to_string();
        let popularity = match (app.popularity, app.id.source) {
            // A count of nothing is left out: it reads as a verdict, and is usually just
            // an app nobody has got round to starring.
            (Some(0), _) | (None, _) => String::new(),
            (Some(n), SourceKind::GitHub | SourceKind::Codeberg | SourceKind::GitLab) => {
                counted(n, "{n} star", "{n} stars")
            }
            (Some(n), SourceKind::Flathub | SourceKind::Homebrew) => {
                counted(n, "{n} install a month", "{n} installs a month")
            }
            (Some(n), SourceKind::Aur) => counted(n, "{n} vote", "{n} votes"),
            (Some(n), SourceKind::Steam) => counted(n, "{n} recommendation", "{n} recommendations"),
            (Some(n), SourceKind::Torrent) => counted(n, "{n} seeder", "{n} seeders"),
            _ => String::new(),
        };
        let downloads = match app.downloads {
            Some(n) if n > 0 => counted(n, "{n} download", "{n} downloads"),
            _ => String::new(),
        };
        let (mut popularity, downloads) = (i18n::tr(&popularity), i18n::tr(&downloads));
        // A torrent a search found: how many were still fetching it, beside how
        // many had all of it.
        if app.id.source == SourceKind::Torrent {
            let known = crumpet_fetch::torrent::remembered(&app.id.key);
            // One from the Internet Archive says what is known of its rights there.
            match known.as_ref().map(|torrent| torrent.rights.as_str()).unwrap_or("") {
                "" => {}
                crumpet_fetch::archive::UNSTATED => popularity = i18n::tr("Uploader stated no rights"),
                // Whatever its uploader marked it with: that is the uploader's word,
                // which nobody checked, and is not passed on as a licence.
                _ => popularity = i18n::tr("Someone's upload, not checked"),
            }
            let leech = known.and_then(|torrent| torrent.leech);
            if let Some(n) = leech.filter(|n| *n > 0) {
                let fetching = i18n::tr(&counted(n, "{n} leecher", "{n} leechers"));
                popularity = if popularity.is_empty() { fetching } else { format!("{popularity} · {fetching}") };
            }
        }
        // Downloads say "people use this" in words everyone knows; stars need explaining.
        let headline = if downloads.is_empty() { popularity.clone() } else { downloads.clone() };
        let rating = app.rating.or_else(|| self.catalog().rating_for(&app.id));
        // The one figure a tile always shows: what people think of it, else how many
        // use it, and what it costs where it costs anything.
        // Nothing named but nothing to pay either (Flathub, GitHub, F-Droid and the
        // other sources that sell nothing) says so, as a store's own free game does.
        // Not a web app: opening one costs nothing, but the service may well not.
        let free = app.price.as_deref().is_none_or(|p| p.trim().is_empty())
            && app.id.source != SourceKind::Web
            && crumpet_fetch::refine::cost(app) == Some(0);
        let price = if self.owns(&app.id) {
            i18n::tr("Owned")
        } else if free {
            i18n::tr("Free")
        } else {
            i18n::tr(&app.price.clone().unwrap_or_default())
        };
        // In its source's own terms: Steam's share who recommend it, never stars.
        let mut stat = match rating {
            Some(r) => rating_said(app.id.source, Some(&r)).to_string(),
            None => headline.clone(),
        };
        // On sale, unless it is already the person's: how much is off, and the usual price.
        let sale = app.discount.as_ref().filter(|_| !self.owns(&app.id));
        let discount = sale.map(|d| cut_said(d, &price)).unwrap_or_default();
        let was = sale.map(|d| d.was.clone()).unwrap_or_default();
        // The store itself and Crumpet Browser are made to be driven from the sofa.
        let made_for_it = crate::updates::is_own(self.store_app.as_ref(), &app.id.to_string())
            || (app.id.source == SourceKind::GitHub
                && app.id.key.eq_ignore_ascii_case(crumpet_fetch::source::web::BROWSER));
        let controls = match (app.controls.remote || made_for_it, app.controls.gamepad || made_for_it) {
            (true, true) => "Works with a remote control and a gamepad.",
            (true, false) => "Works with a remote control.",
            (false, true) => "Works with a gamepad.",
            (false, false) => "",
        };
        if !price.is_empty() {
            let price = if discount.is_empty() { price.clone() } else { format!("{discount}  {price}") };
            stat = if stat.is_empty() { price } else { format!("{price}  ·  {stat}") };
        }
        // Shown although it does not run here: that is the one thing its tile says.
        let not_here = app.install_label.as_deref() == Some(crumpet_fetch::catalog::NOT_HERE);
        if not_here {
            stat = i18n::tr(crumpet_fetch::catalog::NOT_HERE);
        }
        if let Some(url) = &app.icon_url {
            self.icon_urls.lock().unwrap().insert(id.clone(), url.clone());
        }
        // Kept for the switch between an app's sources (see `source_facts`): a
        // price where it has one, else its version.
        let version = version_known(&app.id, app.version.as_deref().unwrap_or_default());
        let fact = if price.is_empty() { version.to_string() } else { i18n::tr(&price) };
        if !fact.is_empty() {
            self.source_facts
                .lock()
                .unwrap()
                .insert(id.to_lowercase(), SourceFact { fact, was: was.clone(), off: discount.clone() });
        }
        if !price.is_empty() {
            self.priced.lock().unwrap().insert(id.to_lowercase());
        }
        // In the store's library, or already installed by the system's package manager.
        // (There by its project's id, it may be, from before each app had its own.)
        let entry = self.state.lock().unwrap().installed_as(&app.id).map(|entry| entry.id.clone());
        let installed =
            entry.is_some() || app.installed_version.is_some() || self.installed_elsewhere(&app.id, &app.name);
        let listed = entry.as_ref().unwrap_or(&id);
        let has_update = matches!(self.updates.lock().unwrap().get(listed), Some(UpdateStatus::Available { .. }));
        let rating_stars: SharedString = rating.map(crumpet_fetch::ratings::stars_text).unwrap_or_default().into();
        // A game whose anti-cheat keeps it from being played here says so first. On a
        // TV, what was made for a computer or a phone says so: it may want a mouse and
        // a keyboard, or a touch screen.
        let platform = self.platform.read().unwrap().clone();
        let alert = self
            .kept_away(&app.id, &app.name, &platform)
            .map(|blocked| blocked.alert())
            .unwrap_or_else(|| alert_of(app.warning.as_deref().unwrap_or("")));
        let alert = match app.made_for_other_than_tv() {
            // (A gaming handheld has a touch screen, and says what needs a mouse itself.)
            Some(other)
                if alert.is_empty()
                    && !platform.handheld
                    && platform.form_factor == crumpet_fetch::platform::FormFactor::Tv =>
            {
                other
            }
            _ => alert,
        };
        // Beside its page's main button: two figures, in the source's own terms.
        // Steam asks whether a game is recommended, not for stars: its share and
        // how many said. A torrent's are who has it and who is fetching it.
        let mut figures: Vec<(String, String)> = Vec::new();
        let on = |words: &str| i18n::tr(words).replace("{}", &i18n::tr(app.id.source.label()));
        match app.id.source {
            SourceKind::Steam => {
                if let Some(r) = rating {
                    figures.push((format!("{}%", (r.stars * 20.0).round() as u32), i18n::tr("recommend it")));
                    figures.push((crumpet_fetch::model::human_count(r.count as u64), on("reviews on {}")));
                } else if let Some(n) = app.popularity.filter(|n| *n > 0) {
                    figures.push((crumpet_fetch::model::human_count(n), i18n::tr("recommend it")));
                }
            }
            SourceKind::Torrent => {
                let known = crumpet_fetch::torrent::remembered(&app.id.key);
                if let Some(n) = app.popularity {
                    figures.push((crumpet_fetch::model::human_count(n), i18n::tr("sharing it")));
                }
                if let Some(n) = known.and_then(|torrent| torrent.leech) {
                    figures.push((crumpet_fetch::model::human_count(n), i18n::tr("downloading it")));
                }
            }
            kind => {
                if let Some(r) = rating {
                    let count = match kind {
                        SourceKind::Steam => crate::text::counted(r.count as u64, "{n} review", "{n} reviews"),
                        _ => ratings_text(r.count),
                    };
                    figures.push((rating_mark(kind, Some(&r)).to_string(), i18n::tr(&count)));
                }
                if let Some(n) = app.popularity.filter(|n| *n > 0) {
                    let what = match kind {
                        SourceKind::GitHub | SourceKind::Codeberg | SourceKind::GitLab => on("stars on {}"),
                        SourceKind::Flathub | SourceKind::Homebrew => i18n::tr("installs a month"),
                        SourceKind::Aur => on("votes on {}"),
                        _ => String::new(),
                    };
                    if !what.is_empty() {
                        figures.push((crumpet_fetch::model::human_count(n), what));
                    }
                }
                if let Some(n) = app.downloads.filter(|n| *n > 0) {
                    figures.push((crumpet_fetch::model::human_count(n), i18n::tr("downloads")));
                }
            }
        }
        figures.truncate(2);
        // Under a rating nothing says how many use it: that is one of the things to add.
        let used = if rating.is_some() { headline.as_str() } else { "" };
        let filled = fillers(app, rating.is_some() || !headline.is_empty() || not_here, used);
        let figure = |n: usize| figures.get(n).cloned().unwrap_or_default();
        AppCard {
            picked_for: SharedString::new(),
            proton: SharedString::new(),
            tested: SharedString::new(),
            tested_short: SharedString::new(),
            tested_bad: false,
            adds_as: match &app.adds_to {
                None => SharedString::new(),
                Some(_) if app.beside == Some(crumpet_fetch::model::Beside::Soundtrack) => l("Soundtrack"),
                Some(_) => l("Add-on"),
            },
            adds_to: app.adds_to.as_ref().map(|to| to.name.as_str()).unwrap_or_default().into(),
            under: false,
            released: app.released.as_deref().map(crate::preview::came_out).unwrap_or_default(),
            to_come: app.to_come,
            fig1: figure(0).0.into(),
            fig1_note: figure(0).1.into(),
            fig2: figure(1).0.into(),
            fig2_note: figure(1).1.into(),
            adult: app.adult,
            stat: l(stat),
            tint: tint_for(&id),
            tinted: false,
            icon: picture_for(&id),
            id: id.into(),
            // The name people know it by, where that is already known (see
            // `spoken_name`): "Heroic", not "HeroicGamesLauncher".
            name: self.spoken_name(app).unwrap_or_else(|| app.name.clone()).into(),
            // A store's list that names no maker gives the store's name in their place,
            // which the card's chip already says.
            author: if app.author == app.id.source.label() { SharedString::new() } else { app.author.clone().into() },
            summary: summary_shown(&app.id, &app.summary),
            whole: SharedString::new(),
            // A repository package says which repository; the rest say which service.
            // (A torrent says it is one, by itself: never a store's name.)
            source: match app.id.source {
                SourceKind::Torrent => l("Torrent"),
                // (Which of its lists, "extras", says nothing: the page has it further down.)
                SourceKind::Scoop => l(app.id.source.label()),
                _ => l(app.origin.clone().unwrap_or_else(|| app.id.source.label().to_string())),
            },
            // As its page's button will say: a file that is only fetched is downloaded.
            download_only: app.id.source == SourceKind::Torrent || app.categories.contains(&"systems") || {
                let os = self.platform.read().unwrap().os;
                app.install_label.as_deref().is_some_and(|label| install::only_downloaded(label, os))
            },
            badge: l(app.install_label.clone().unwrap_or_default()),
            version: version_known(&app.id, app.version.as_deref().unwrap_or_default()).into(),
            popularity: l(popularity),
            initials: initials(&self.spoken_name(app).unwrap_or_else(|| app.name.clone())).into(),
            installed,
            rating_count: l(rating.map(|r| rating_count(app.id.source, &r)).unwrap_or_default()),
            rating_spread: rating.map(spread_shares).unwrap_or_default(),
            // A forge counts the files of the releases it listed; Flathub counts every install.
            // What the figure counts: every install there has been, or the files of
            // the last few releases.
            downloads_note: l(match app.id.source {
                SourceKind::Flathub | SourceKind::GooglePlay | SourceKind::OpenStore => "in total",
                SourceKind::HuggingFace => "in the last 30 days",
                _ => "of recent versions",
            }),
            downloads: downloads.into(),
            price: l(price),
            discount: discount.into(),
            was: was.into(),
            controls: l(controls),
            headline: if not_here { l(crumpet_fetch::catalog::NOT_HERE) } else { l(headline) },
            rating_mark: if not_here { SharedString::new() } else { rating_mark(app.id.source, rating.as_ref()) },
            rating_said: if not_here { SharedString::new() } else { rating_said(app.id.source, rating.as_ref()) },
            rating: if not_here { SharedString::new() } else { rating_stars },
            verified: app.verified,
            alert: l(alert),
            fit: fit_code(app, &platform),
            installed_size: app.installed_size.map(crumpet_fetch::model::human_size).unwrap_or_default().into(),
            // As it is here, once installed; else as its store says it will be.
            size: app.installed_size.or(app.space).map(crumpet_fetch::model::human_size).unwrap_or_default().into(),
            more_sources: 0,
            cheaper: SharedString::new(),
            cheaper_was: SharedString::new(),
            cheaper_off: SharedString::new(),
            source_hue: source_hue(app.id.source),
            more_hues: ModelRc::default(),
            recent: false,
            byline: filled.byline.into(),
            foot: filled.foot.into(),
            more: filled.more.into(),
            matched: SharedString::default(),
            matched_what: SharedString::default(),
            has_update: installed && has_update,
        }
    }

    pub(crate) fn cards(&self, apps: &[AppSummary]) -> ModelRc<AppCard> {
        ModelRc::new(VecModel::from(apps.iter().map(|a| self.card(a)).collect::<Vec<_>>()))
    }

    /// The same for a row with this name over it.
    pub(crate) fn cards_under(&self, heading: &str, apps: &[AppSummary]) -> ModelRc<AppCard> {
        ModelRc::new(VecModel::from(apps.iter().map(|a| under(self.card(a), heading)).collect::<Vec<_>>()))
    }

    /// What players think of a game known from the library alone, where its store has
    /// said so this run (see `merge::rating_noted`), put on its card.
    pub(crate) fn with_noted_rating(&self, card: AppCard) -> AppCard {
        let noted = AppId::parse(&card.id)
            .and_then(|id| crumpet_fetch::merge::rating_noted(&id).map(|rating| (id.source, rating)));
        let Some((source, rating)) = noted.filter(|_| card.rating.is_empty()) else { return card };
        AppCard {
            rating: crumpet_fetch::ratings::stars_text(rating).into(),
            rating_count: l(rating_count(source, &rating)),
            rating_mark: rating_mark(source, Some(&rating)),
            rating_said: rating_said(source, Some(&rating)),
            ..card
        }
    }

    pub(crate) fn library_card(&self, app: &InstalledApp) -> AppCard {
        let update = self.updates.lock().unwrap().get(&app.id).cloned();
        let (version, has_update) = match update {
            Some(UpdateStatus::Available { version, .. }) => (crate::outside::change(&app.version, &version), true),
            _ => (app.version_to_show().to_string(), false),
        };
        let source = source_name(&app.id, &self.state.lock().unwrap().settings);
        let filled = fillers_of(&app.id, &app.name, &app.author, &version);
        AppCard {
            picked_for: SharedString::new(),
            adds_as: SharedString::new(),
            adds_to: SharedString::new(),
            under: false,
            released: SharedString::new(),
            to_come: false,
            proton: SharedString::new(),
            tested: SharedString::new(),
            tested_short: SharedString::new(),
            tested_bad: false,
            // How it is played, where that is known of it (its store's list, or the
            // batch asked for what the person has: see `ask_how_played`).
            fit: AppId::parse(&app.id)
                .map(|id| fit_code(&AppSummary::new(id, app.name.clone()), &self.platform.read().unwrap()))
                .unwrap_or(0),
            id: app.id.as_str().into(),
            name: app.name.as_str().into(),
            author: app.author.as_str().into(),
            summary: shown_by_id(&app.id, &app.summary),
            whole: SharedString::new(),
            source: l(source),
            download_only: false,
            badge: l(&app.label),
            version: version.into(),
            popularity: SharedString::new(),
            fig1: SharedString::new(),
            fig1_note: SharedString::new(),
            fig2: SharedString::new(),
            fig2_note: SharedString::new(),
            initials: initials(&app.name).into(),
            tint: tint_for(&app.id),
            tinted: false,
            icon: if crate::updates::is_own(self.store_app.as_ref(), &app.id) {
                own_icon()
            } else {
                picture_for(&app.id)
            },
            installed: true,
            rating: SharedString::new(),
            rating_count: SharedString::new(),
            rating_mark: SharedString::new(),
            rating_said: SharedString::new(),
            rating_spread: ModelRc::default(),
            downloads: SharedString::new(),
            downloads_note: SharedString::new(),
            price: SharedString::new(),
            discount: SharedString::new(),
            was: SharedString::new(),
            controls: SharedString::new(),
            headline: SharedString::new(),
            verified: false,
            alert: SharedString::new(),
            installed_size: SharedString::new(),
            size: SharedString::new(),
            adult: false,
            stat: SharedString::new(),
            more_sources: 0,
            cheaper: SharedString::new(),
            cheaper_was: SharedString::new(),
            cheaper_off: SharedString::new(),
            source_hue: hue_of(&app.id),
            more_hues: ModelRc::default(),
            recent: false,
            byline: filled.byline.into(),
            foot: filled.foot.into(),
            more: filled.more.into(),
            matched: SharedString::default(),
            matched_what: SharedString::default(),
            has_update,
        }
    }

    /// The card of an app on this device that the store did not install.
    pub(crate) fn outside_card(&self, state: &crate::state::State, id: &str, name: &str) -> AppCard {
        let source = l(source_name(id, &state.settings));
        let filled = fillers_of(id, name, "", "");
        AppCard {
            id: id.into(),
            name: name.into(),
            source: source.clone(),
            source_hue: hue_of(id),
            author: source,
            byline: filled.byline.into(),
            foot: filled.foot.into(),
            more: filled.more.into(),
            installed: true,
            tint: tint_for(id),
            initials: initials(name).into(),
            icon: picture_for(id),
            ..Default::default()
        }
    }

    pub(crate) fn favourite_card(&self, favourite: &Favourite) -> AppCard {
        // What its store asked for it at the last look (see `check_prices`), and the
        // cut, where it is on sale.
        let priced = self.fav_prices.lock().unwrap().get(&favourite.id).cloned();
        let price = priced.as_ref().map(|priced| priced.price.clone()).unwrap_or_default();
        let sale = priced.as_ref().and_then(|priced| priced.discount.clone()).filter(|cut| cut.percent > 0);
        let discount = sale.as_ref().map(|cut| cut_said(cut, &price)).unwrap_or_default();
        let was = sale.as_ref().map(|cut| cut.was.clone()).unwrap_or_default();
        let stat = if discount.is_empty() { price.clone() } else { format!("{discount}  {price}") };
        let state = self.state.lock().unwrap();
        let installed = state.installed(&favourite.id);
        let missing = self.is_missing(&state, &favourite.id);
        let version = installed.map(|app| app.version.clone()).unwrap_or_default();
        let filled = fillers_of(&favourite.id, &favourite.name, &favourite.author, &version);
        AppCard {
            picked_for: SharedString::new(),
            adds_as: SharedString::new(),
            adds_to: SharedString::new(),
            under: false,
            released: SharedString::new(),
            to_come: false,
            proton: SharedString::new(),
            tested: SharedString::new(),
            tested_short: SharedString::new(),
            tested_bad: false,
            fit: AppId::parse(&favourite.id)
                .map(|id| fit_code(&AppSummary::new(id, favourite.name.clone()), &self.platform.read().unwrap()))
                .unwrap_or(0),
            id: favourite.id.as_str().into(),
            name: favourite.name.as_str().into(),
            author: favourite.author.as_str().into(),
            summary: shown_by_id(&favourite.id, &favourite.summary),
            whole: SharedString::new(),
            source: l(source_name(&favourite.id, &state.settings)),
            download_only: false,
            badge: SharedString::new(),
            version: version.into(),
            popularity: SharedString::new(),
            fig1: SharedString::new(),
            fig1_note: SharedString::new(),
            fig2: SharedString::new(),
            fig2_note: SharedString::new(),
            initials: initials(&favourite.name).into(),
            tint: tint_for(&favourite.id),
            tinted: false,
            icon: picture_for(&favourite.id),
            installed: !missing,
            rating: SharedString::new(),
            rating_count: SharedString::new(),
            rating_mark: SharedString::new(),
            rating_said: SharedString::new(),
            rating_spread: ModelRc::default(),
            downloads: SharedString::new(),
            downloads_note: SharedString::new(),
            price: l(price),
            discount: discount.into(),
            was: was.into(),
            controls: SharedString::new(),
            headline: SharedString::new(),
            verified: false,
            alert: SharedString::new(),
            installed_size: SharedString::new(),
            size: SharedString::new(),
            adult: false,
            stat: l(stat),
            more_sources: 0,
            cheaper: SharedString::new(),
            cheaper_was: SharedString::new(),
            cheaper_off: SharedString::new(),
            source_hue: hue_of(&favourite.id),
            more_hues: ModelRc::default(),
            recent: false,
            byline: filled.byline.into(),
            foot: filled.foot.into(),
            more: filled.more.into(),
            matched: SharedString::default(),
            matched_what: SharedString::default(),
            has_update: false,
        }
    }
}

/// A source's warning, in the few words a tile has room for. Only for what says
/// the app itself may be a poor choice: a note on how it runs here is not one.
fn alert_of(warning: &str) -> &'static str {
    let small = warning.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| small.contains(word));
    let archived = says(&["archived", "no longer maintained"]); // (not shown)
    let orphaned = says(&["orphan", "no maintainer"]); // (not shown)
    let stale = says(&["out of date", "out-of-date"]); // (not shown)
    let deprecated = says(&["deprecated", "disabled"]); // (not shown)
    let unreleased = says(&["not released", "coming soon"]); // (not shown)
    if archived {
        "No longer maintained"
    } else if orphaned {
        "No maintainer"
    } else if stale {
        "Out of date"
    } else if deprecated {
        "Deprecated"
    } else if unreleased {
        "Not released yet"
    } else {
        ""
    }
}

/// What an app was made for, as a card says it: 0 nothing said, 1 made for a TV,
/// 2 workable on one, 3 made for a desk (its makers say so), 4 made for a phone,
/// 5 not checked on TVs (on a TV, where nothing says how it suits one), 6 works on
/// phones (on a phone, by LinuxPhoneApps.org's testers, where its makers say nothing),
/// 7 works on handhelds and 8 unsupported on the Steam Deck (on a gaming handheld),
/// 9 made for phones, on a phone: a plus there, where 4 is a warning on a TV.
///
/// On Android what is offered at all is an Android app, from GitHub as from F-Droid:
/// there it is never "made for a desk" (a GitHub project's APK on a phone said
/// "Desktop app · Needs a mouse or keyboard"). On a TV it is a phone's app; on a
/// phone nothing needs saying.
pub(crate) fn fit_code(app: &AppSummary, platform: &crumpet_fetch::platform::Platform) -> i32 {
    use crumpet_fetch::model::Fit;
    use crumpet_fetch::platform::{FormFactor, Os};
    let mut fit = app.fit_here(platform);
    if platform.os == Os::Android && fit == Some(Fit::Desk) {
        fit = (platform.form_factor == FormFactor::Tv).then_some(Fit::Phone);
    }
    match fit {
        None => 0,
        Some(crumpet_fetch::model::Fit::TvReady) => 1,
        Some(crumpet_fetch::model::Fit::TvWorkable) => 2,
        Some(crumpet_fetch::model::Fit::Desk) => 3,
        Some(crumpet_fetch::model::Fit::Phone) if platform.form_factor == FormFactor::Mobile => 9,
        Some(crumpet_fetch::model::Fit::Phone) => 4,
        Some(crumpet_fetch::model::Fit::NotChecked) => 5,
        Some(crumpet_fetch::model::Fit::WorksOnPhones) => 6,
        Some(crumpet_fetch::model::Fit::WorksOnHandhelds) => 7,
        Some(crumpet_fetch::model::Fit::DeckUnsupported) => 8,
    }
}

/// How many said so: Steam's are reviews, each a yes or a no.
fn rating_count(source: SourceKind, rating: &crumpet_fetch::model::Rating) -> String {
    match source {
        SourceKind::Steam => crate::text::counted(rating.count as u64, "{n} review", "{n} reviews"),
        _ => ratings_text(rating.count),
    }
}

/// A rating as one figure, in its source's terms: stars, or for Steam the share of
/// players who recommend it (Steam has no stars: its "4.4" was made from 88%).
pub(crate) fn rating_mark(source: SourceKind, rating: Option<&crumpet_fetch::model::Rating>) -> SharedString {
    match (source, rating) {
        (_, None) => SharedString::new(),
        (SourceKind::Steam, Some(rating)) => format!("{}%", (rating.stars * 20.0).round() as u32).into(),
        (_, Some(rating)) => format!("★ {}", crumpet_fetch::ratings::stars_text(*rating)).into(),
    }
}

/// The same with how many said so: "★ 4.2 · 1.2k ratings", "87% · 139k reviews".
pub(crate) fn rating_said(source: SourceKind, rating: Option<&crumpet_fetch::model::Rating>) -> SharedString {
    let Some(rating) = rating else { return SharedString::new() };
    let mark = rating_mark(source, Some(rating));
    format!("{mark} · {}", l(rating_count(source, rating))).into()
}

/// The version an app's source gives it, without what only stands in for one. Which version
/// Google Play has is not known: "latest" stands for that. A torrent has none: the piece of its
/// hash that stands in for one means nothing to anybody. (One whose name carries a real version
/// shows that.)
pub(crate) fn version_known<'a>(id: &AppId, version: &'a str) -> &'a str {
    match id.source {
        SourceKind::GooglePlay => "",
        SourceKind::Torrent if id.key.starts_with(version) => "",
        _ => version,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is made for phones is a plus on a phone, and a warning on a TV.
    #[test]
    fn made_for_phones_is_good_news_on_a_phone() {
        use crumpet_fetch::platform::Platform;
        let mut app = AppSummary::new(AppId::new(SourceKind::Flathub, "app.drey.Dialect"), "Dialect");
        app.controls.touch = true;
        app.controls.needs_touch = true;
        assert_eq!(fit_code(&app, &Platform::preset("android-arm64").unwrap()), 9);
        assert_eq!(fit_code(&app, &Platform::preset("linux-tv").unwrap()), 4);
    }

    #[test]
    fn how_much_is_off_is_the_stores_figure_or_worked_out() {
        let cut = |percent: u8, was: &str| Discount { percent, was: was.into() };
        assert_eq!(cut_said(&cut(70, "$59.99"), "$17.99"), "−70%");
        assert_eq!(cut_said(&cut(0, "19,99 €"), "9,99 €"), "−50%");
        assert_eq!(cut_said(&cut(0, "$2.99"), "$1.00"), "−67%");
        // (A price of no store: longer than what is worked out has room for.)
        assert_eq!(cut_said(&cut(0, "$99999999999999999"), "$1.00"), "−100%");
        assert_eq!(cut_said(&cut(0, "$19.99"), "Free"), "−100%");
        // Not a cut, or not a price: nothing is made up.
        assert_eq!(cut_said(&cut(0, "$9.99"), "$9.99"), "");
        assert_eq!(cut_said(&cut(0, "$9.99"), "Included"), "");
    }

    #[test]
    fn an_app_keeps_its_tint() {
        assert_eq!(tint_for("github:a/b"), tint_for("github:a/b"));
    }

    #[test]
    fn a_tile_fills_with_what_is_known_and_says_nothing_twice() {
        let said = |app: &AppSummary, figures, used: &str| {
            let Fillers { byline, foot, more } = fillers(app, figures, used);
            (byline, foot, more)
        };
        let texts = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        // A website of Crumpet Market's own rows: its address for its maker, and where it opens.
        let mut web = AppSummary::new(AppId::new(SourceKind::Web, "www.netflix.com"), "Netflix");
        assert_eq!(said(&web, false, ""), texts("netflix.com", "Opens in a browser", ""));
        web.author = "Netflix, Inc.".into();
        assert_eq!(said(&web, false, "").0, "Netflix, Inc.");
        // Its address is on its chip: the kind of thing it is takes that line.
        web.author = "netflix.com".into();
        web.origin = Some("netflix.com".into());
        web.categories = vec!["video"];
        assert_eq!(said(&web, false, ""), texts("Video", "Opens in a browser", ""));
        // Nothing known but its version. (Some say only that it is "installed".)
        let mut app = AppSummary::new(AppId::new(SourceKind::GitHub, "a/b"), "B");
        app.version = Some("v2.1".into());
        assert_eq!(said(&app, false, ""), texts("", "Version 2.1", ""));
        app.version = Some("installed".into());
        assert_eq!(said(&app, false, ""), texts("", "", ""));
        // Rated: how many use it is said in the free lines, with the rest.
        app.author = "Ann".into();
        app.license = Some("MIT".into());
        app.version = Some("2.1".into());
        assert_eq!(said(&app, true, "3k installs"), texts("Ann", "", "Open source  ·  3k installs"));
        // Not rated: the first of them takes the figures' place, and is not said again.
        assert_eq!(said(&app, false, ""), texts("Ann", "Open source", "Version 2.1"));
        // A maker named as the app is.
        app.author = "B".into();
        assert_eq!(said(&app, false, "").0, "");
        app.categories = vec!["games"];
        assert_eq!(said(&app, true, ""), texts("Games", "", "Open source  ·  Version 2.1"));
        // A store's list with no maker gives the store's name for one: the chip says it.
        // "Games", of what a store of games sells, says nothing either.
        let mut game = AppSummary::new(AppId::new(SourceKind::Steam, "620"), "Portal 2");
        game.author = SourceKind::Steam.label().into();
        game.categories = vec!["games"];
        assert_eq!(said(&game, false, ""), texts("", "", ""));
    }

    #[test]
    fn a_tile_does_not_say_its_rows_name_again() {
        let card = |foot: &str, more: &str| AppCard { foot: foot.into(), more: more.into(), ..Default::default() };
        let said = |card: AppCard| {
            let card = under(card, "Web browsers");
            (card.foot.to_string(), card.more.to_string())
        };
        let texts = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(said(card("", "Web browsers  ·  Open source")), texts("", "Open source"));
        assert_eq!(said(card("Web browsers", "Open source  ·  Version 2")), texts("Open source", "Version 2"));
        assert_eq!(said(card("Web browsers", "")), texts("", ""));
        assert_eq!(said(card("Office", "Open source")), texts("Office", "Open source"));
    }

    #[test]
    fn a_row_of_our_own_says_what_the_sources_list_knows() {
        let mut kept = AppSummary::new(AppId::new(SourceKind::Flathub, "org.videolan.VLC"), "VLC");
        kept.summary = "Plays anything".into();
        let mut listed = kept.clone();
        listed.author = "VideoLAN".into();
        listed.summary = "VLC media player, the open source multimedia player".into();
        listed.license = Some("GPL-2.0".into());
        listed.installed_size = Some(48_000_000);
        filled_from(&mut kept, &listed);
        assert_eq!(kept.installed_size, Some(48_000_000), "a package's size, from its distribution");
        assert_eq!((kept.author.as_str(), kept.license.as_deref()), ("VideoLAN", Some("GPL-2.0")));
        assert_eq!(kept.summary, "Plays anything", "the row's own words stay");
        // What the row says itself stays too.
        listed.author = "Somebody".into();
        filled_from(&mut kept, &listed);
        assert_eq!(kept.author, "VideoLAN");
    }
}
