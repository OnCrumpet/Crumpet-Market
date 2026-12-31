//! How the device's own system is shown: its name, its version, its edition and the day it
//! was made told apart (they came as one long line, "Fedora Linux 45.20261229.0
//! (Kinoite)"), its own logo where the system has one on the device, and what is known of
//! the device laid out in boxes.

use crate::cards::{tint_for, SYSTEM_CARD};
use crate::text::{initials, said_date};
use crate::{l, App, AppCard, AppWindow, Fact, PreviewChip, Store, SystemTile};
use crumpet_fetch::platform::Os;
use crumpet_fetch_install::os::{Host, Report};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;

/// Names of Fedora's image-based desktops, which systems built on one of them carry in
/// their own version ("45.20261203 (Kinoite)" on Bazzite): the base's name, not theirs.
const FEDORA_BASES: [&str; 5] = ["Kinoite", "Silverblue", "Sericea", "Onyx", "Cosmic Atomic"]; // (not shown)

/// What Crumpet OS puts after its version when the person has changed the system.
const WITH_CHANGES: &str = " with your changes"; // (not shown)

/// The system's name in its parts. What is not known is empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Face {
    /// "Fedora Linux".
    pub name: String,
    /// "45", "24.04.1 LTS".
    pub version: String,
    /// "Kinoite", "Noble Numbat".
    pub edition: String,
    /// The day this image or snapshot was made: "2026-12-29".
    pub built: String,
    /// It has no versions: it is always the newest there is.
    pub rolling: bool,
}

/// A value from an `os-release` file, without its quotes.
fn value(release: &str, key: &str) -> Option<String> {
    release.lines().find_map(|line| {
        let value = line.strip_prefix(key)?.strip_prefix('=')?;
        let value = value.trim().trim_matches('"').trim_matches('\'').trim();
        (!value.is_empty()).then(|| value.to_string())
    })
}

/// Is this word where a version begins ("45.20261229.0", "v26.06", "(Kinoite)")?
fn begins_version(word: &str) -> bool {
    let word = word.strip_prefix(['v', 'V']).unwrap_or(word);
    word.starts_with(|c: char| c.is_ascii_digit() || c == '(')
}

/// "20261229" as "2026-12-29", where it is a day.
fn as_day(digits: &str) -> Option<String> {
    if digits.len() != 8 || !digits.starts_with("20") || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (month, day): (u32, u32) = (digits[4..6].parse().ok()?, digits[6..].parse().ok()?);
    ((1..=12).contains(&month) && (1..=31).contains(&day))
        .then(|| format!("{}-{}-{}", &digits[..4], &digits[4..6], &digits[6..]))
}

/// A name with its version in it, taken apart: "macOS 15.1", "postmarketOS v26.06".
/// The first word is always the name's own ("4MLinux").
fn name_and_version(whole: &str) -> (String, String) {
    let words: Vec<&str> = whole.split_whitespace().collect();
    let at = words.iter().skip(1).position(|word| begins_version(word)).map_or(words.len(), |at| at + 1);
    (words[..at].join(" "), words[at..].join(" "))
}

/// From a Linux's own `os-release`. `known` is what it is called where that says nothing.
fn linux(release: &str, known: &str) -> Face {
    let pretty = value(release, "PRETTY_NAME").or_else(|| value(release, "NAME"));
    let (name, said) = name_and_version(pretty.as_deref().unwrap_or(known));
    let version = value(release, "VERSION")
        .or_else(|| value(release, "VERSION_ID"))
        .filter(|version| begins_version(version))
        .unwrap_or(said);
    // "24.04.1 LTS (Noble Numbat)", and once "18.04, Bionic Beaver".
    let (version, edition) = match version.split_once(['(', ',']) {
        Some((version, edition)) => (version.trim(), edition.trim().trim_end_matches(')').trim()),
        None => (version.trim(), ""),
    };
    // Changed by whoever has it, and said so by Crumpet OS (its `own-version`).
    let (version, own) = match version.strip_suffix(WITH_CHANGES) {
        Some(version) => (version.trim(), true),
        None => (version, false),
    };
    let parts: Vec<&str> = version.split('.').collect();
    let day = parts.iter().position(|part| as_day(part).is_some());
    let built = day.and_then(|at| as_day(parts[at])).unwrap_or_default();
    let id = value(release, "ID").unwrap_or_default();
    let rolling = value(release, "BUILD_ID").as_deref() == Some("rolling") || id == "opensuse-tumbleweed"; // (not shown)
                                                                                                           // "45.20261229.0" is 45 to whoever has it. Where the day is all of the version there
                                                                                                           // is ("20261229.123", Crumpet OS), it is the version; a system that rolls has none.
    let version = match day {
        Some(0) if rolling => String::new(),
        Some(at) if at > 0 => parts[..at].join("."),
        _ => version.to_string(),
    };
    let of_base = id != "fedora" && FEDORA_BASES.contains(&edition); // (not shown)
    let repeated = name.to_lowercase().contains(&edition.to_lowercase());
    let mut letters = edition.chars();
    let edition = match letters.next() {
        _ if own => l("With your changes").to_string(),
        // (Debian writes its own small: "trixie".)
        Some(first) if !of_base && !repeated => first.to_uppercase().chain(letters).collect(),
        _ => String::new(),
    };
    let rolling = rolling && version.is_empty();
    Face { name, version, edition, built, rolling }
}

impl Face {
    /// Of the system this runs on.
    pub(crate) fn of(host: &dyn Host, os: Os, report: &Report) -> Face {
        match os {
            Os::Linux => {
                let release =
                    host.read("/etc/os-release").or_else(|| host.read("/usr/lib/os-release")).unwrap_or_default();
                linux(&release, &report.name)
            }
            // "Windows 11" is its name whole; "25H2 (10.0.26200.7462)" its version.
            Os::Windows => {
                let version = report.facts.iter().find(|fact| fact.name == "Version").map(|fact| fact.value.as_str());
                let version = version.and_then(|version| version.split(" (").next()).unwrap_or_default();
                Face { name: report.name.clone(), version: version.to_string(), ..Face::default() }
            }
            _ => {
                let (name, version) = name_and_version(&report.name);
                Face { name, version, ..Face::default() }
            }
        }
    }

    /// Its version and edition, each a small plate beside the name.
    fn chips(&self) -> Vec<PreviewChip> {
        let version = match (self.version.is_empty(), self.rolling) {
            (false, _) => Some(crate::i18n::tr("Version {}").replacen("{}", &self.version, 1)),
            (true, true) => Some(crate::i18n::tr("Rolling release")),
            _ => None,
        };
        let edition = Some(self.edition.clone()).filter(|edition| !edition.is_empty());
        version
            .into_iter()
            .chain(edition)
            .map(|text| PreviewChip { text: text.into(), tone: 0, hue: -1, ..Default::default() })
            .collect()
    }
}

/// How much of a disk is taken, from "212.4 GB free of 465.6 GB": 0 to 1. And what is
/// free of it, "212.4 GB".
fn taken(storage: &str) -> Option<(f32, String)> {
    let bytes = |said: &str| -> Option<f64> {
        // (Fetch has no words for nothing at all: " free of 466 GB" is a disk quite full.)
        let (number, unit) = match said.trim() {
            "" => ("0", "B"),
            said => said.split_once(' ')?,
        };
        let times = ["B", "KB", "MB", "GB", "TB", "PB"].iter().position(|known| *known == unit)?; // (not shown)
        Some(number.parse::<f64>().ok()? * 1024f64.powi(times as i32))
    };
    let (free, all) = storage.split_once(" free of ")?; // (not shown)
    let (left, all) = (bytes(free)?, bytes(all)?);
    (all > 0.0).then(|| ((1.0 - left / all).clamp(0.0, 1.0) as f32, some_room(free)))
}

/// "212.4 GB", and "0 B" where it is none.
fn some_room(free: &str) -> String {
    match free.trim() {
        "" => "0 B".to_string(),
        free => free.to_string(),
    }
}

/// The room on the disk as Fetch says it, with a disk that is quite full put in words too.
pub(crate) fn room_said(storage: &str) -> String {
    let full = storage.starts_with(" free of "); // (not shown)
    match full {
        true => format!("0 B{storage}"),
        false => storage.to_string(),
    }
}

/// How wide a text is, counted in letters: a Chinese, Japanese or Korean one takes the
/// room of two.
fn breadth(text: &str) -> usize {
    text.chars().map(|c| if c >= '\u{1100}' { 2 } else { 1 }).sum()
}

/// The facts as boxes, two to a line in the order they come; one of more than `letters`
/// has a line to itself. One left alone before a long one is joined by the next short one,
/// so that no line has a hole in it. The system's whole name is left out where its version
/// is among them: both stand over them, in their parts.
pub(crate) fn tiles(letters: usize, facts: &[Fact], storage: f32) -> Vec<SystemTile> {
    let (system, version) = (l("Operating system"), l("Version"));
    let versioned = facts.iter().any(|fact| fact.name == version);
    // (A whole line is two halves and what is between them.)
    let line = letters * 2 + 4;
    let named = l("Storage");
    let mut laid: Vec<SystemTile> = Vec::new();
    let mut waiting: Option<usize> = None;
    let mut row = 0;
    for fact in facts.iter().filter(|fact| fact.name != system || !versioned) {
        let wide = breadth(&fact.value).max(breadth(&fact.name)) > letters;
        let share = if fact.name == named { storage } else { -1.0 };
        let lines = if breadth(&fact.value) > line { 2 } else { 1 };
        let mut tile = SystemTile {
            name: fact.name.clone(),
            value: fact.value.clone(),
            row,
            column: 0,
            wide,
            share,
            lines,
            above: 0,
        };
        match (wide, waiting.take()) {
            (false, Some(beside)) => {
                tile.row = laid[beside].row;
                tile.column = 1;
            }
            (false, None) => {
                waiting = Some(laid.len());
                row += 1;
            }
            (true, kept) => {
                waiting = kept;
                row += 1;
            }
        }
        laid.push(tile);
    }
    // The last one alone has its whole line.
    if let Some(alone) = waiting {
        laid[alone].wide = true;
    }
    // (In the order they are looked at, which is the order they are read out.)
    laid.sort_by_key(|tile| (tile.row, tile.column));
    let mut above = 0;
    for tile in &mut laid {
        tile.above = above;
        above += tile.lines - 1;
    }
    laid
}

/// The system's own logo as it is drawn: at a tile's size, large, and its colour.
struct Logo {
    whole: image::RgbaImage,
    /// How many pixels across, and the logo that large.
    small: (u32, slint::Image),
    large: slint::Image,
    tint: Option<slint::Color>,
}

thread_local! {
    /// How much of the disk is taken and what is free, as of the last time it was looked at.
    static TAKEN: RefCell<Option<(f32, String)>> = const { RefCell::new(None) };
    /// The system's logo, once looked for (`Some(None)`: it has none here).
    static LOGO: RefCell<Option<Option<Logo>>> = const { RefCell::new(None) };
}

/// Where the system keeps its own logo: the name its `os-release` gives, then the names
/// others use for it, in the places icons are kept. Nothing is fetched, and Crumpet
/// Market carries no system's logo of its own.
fn logo_file(host: &dyn Host) -> Option<PathBuf> {
    let release = host.read("/etc/os-release").or_else(|| host.read("/usr/lib/os-release"))?;
    let id = value(&release, "ID").unwrap_or_default();
    let mut names: Vec<String> = Vec::new();
    if let Some(logo) = value(&release, "LOGO") {
        names.push(format!("{logo}-icon"));
        names.push(logo);
    }
    if !id.is_empty() {
        names.extend([format!("{id}-logo-icon"), format!("{id}-logo"), format!("distributor-logo-{id}")]);
    }
    names.push("distributor-logo".to_string());
    // (A name, never a path out of those folders.)
    names.retain(|name| !name.contains('/') && !name.starts_with('.'));
    let shares = host.env("XDG_DATA_DIRS").unwrap_or_default();
    let mut shares: Vec<&str> = shares.split(':').filter(|share| share.starts_with('/')).collect();
    for usual in ["/usr/local/share", "/usr/share"] {
        if !shares.iter().any(|share| share.trim_end_matches('/') == usual) {
            shares.push(usual);
        }
    }
    let places = [
        "icons/hicolor/scalable/apps/{}.svg",
        "icons/hicolor/scalable/places/{}.svg",
        "pixmaps/{}.svg",
        "icons/hicolor/512x512/apps/{}.png",
        "icons/hicolor/256x256/apps/{}.png",
        "icons/hicolor/128x128/apps/{}.png",
        "pixmaps/{}.png",
        "icons/hicolor/96x96/apps/{}.png",
        "icons/hicolor/64x64/apps/{}.png",
        "icons/hicolor/48x48/apps/{}.png",
    ]; // (not shown)
    names.iter().find_map(|name| {
        shares.iter().find_map(|share| {
            places.iter().find_map(|place| {
                let path = format!("{}/{}", share.trim_end_matches('/'), place.replacen("{}", name, 1));
                host.exists(&path).then(|| PathBuf::from(path))
            })
        })
    })
}

/// From how light on a logo is a white one, made for a dark ground. (A system's logo in
/// colour is made for a white one: what is cut out of it, Fedora's "f", is white there.)
const WHITE: u64 = 200;

/// The logo in that file with room around it, which its plate then shows through: some
/// run to the very edge of their picture.
#[cfg(target_os = "linux")]
fn drawn_logo(path: &std::path::Path) -> Option<image::RgbaImage> {
    const ACROSS: u32 = 256;
    const LARGEST: u64 = 4 << 20;
    if std::fs::metadata(path).ok()?.len() > LARGEST {
        return None;
    }
    let picture = match path.extension().is_some_and(|kind| kind == "svg") {
        true => image::load_from_memory(&crate::pictures::draw_svg(&std::fs::read(path).ok()?)?).ok()?,
        false => crate::pictures::read_picture(path)?,
    }
    .into_rgba8();
    let inside = ACROSS * 7 / 10;
    let (width, height) = picture.dimensions();
    let scale = inside as f32 / width.max(height).max(1) as f32;
    let (w, h) = (((width as f32 * scale) as u32).max(1), ((height as f32 * scale) as u32).max(1));
    let picture = image::imageops::resize(&picture, w, h, image::imageops::FilterType::Lanczos3);
    let mut whole = image::RgbaImage::new(ACROSS, ACROSS);
    image::imageops::overlay(&mut whole, &picture, ((ACROSS - w) / 2) as i64, ((ACROSS - h) / 2) as i64);
    Some(whole)
}

/// (No other system keeps its logo where an app may look for it.)
#[cfg(not(target_os = "linux"))]
fn drawn_logo(_path: &std::path::Path) -> Option<image::RgbaImage> {
    None
}

/// Drawn at that many pixels across: shrunk here, where it stays smooth.
fn little(whole: &image::RgbaImage, across: u32) -> (u32, slint::Image) {
    let size = across.clamp(24, whole.width().max(24));
    (across, as_image(&image::imageops::resize(whole, size, size, image::imageops::FilterType::Lanczos3)))
}

fn as_image(picture: &image::RgbaImage) -> slint::Image {
    slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(
        picture.as_raw(),
        picture.width(),
        picture.height(),
    ))
}

/// The system's logo at the size a layout asks for (see `pictures::picture_drawn`): at a
/// tile's own, or large. `given` where the device has none.
pub(crate) fn logo_drawn(given: slint::Image, size: i32) -> slint::Image {
    LOGO.with(|logo| match logo.borrow().as_ref() {
        Some(Some(logo)) if size == 0 => logo.small.1.clone(),
        Some(Some(logo)) => logo.large.clone(),
        _ => given,
    })
}

/// What the system's own card is drawn with: its logo (or the plain sign of a device, so
/// that no two letters stand for it) and its colour.
pub(crate) fn card_picture(ui: &AppWindow) -> (slint::Image, Option<slint::Color>) {
    let across = crate::pictures::picture_sizes(ui).small;
    LOGO.with(|logo| match logo.borrow_mut().as_mut() {
        Some(Some(logo)) => {
            // (The logo is there before the window has its size: a TV's tile had it at half.)
            if logo.small.0 != across {
                logo.small = little(&logo.whole, across);
            }
            (logo.small.1.clone(), logo.tint)
        }
        _ => (ui.global::<Store>().get_system_plain_logo(), Some(ui.global::<Store>().get_system_tint())),
    })
}

impl App {
    /// The system's own card, first in a TV's Library.
    pub(crate) fn system_card(&self, ui: &AppWindow) -> AppCard {
        let store = ui.global::<Store>();
        let (icon, tint) = card_picture(ui);
        let (which, how) = card_words(&store);
        let name = match store.get_system_name().is_empty() {
            true => store.get_device_name(),
            false => store.get_system_name(),
        };
        AppCard {
            id: SYSTEM_CARD.into(),
            initials: initials(&name).into(),
            name,
            // Its version, where it has one: its name says no more than what it is.
            byline: which.clone(),
            author: which,
            summary: how,
            has_update: store.get_system_state() == 3,
            // (Not "Installed": of what the device runs on that goes without saying.)
            tint: tint.unwrap_or(tint_for(SYSTEM_CARD)),
            icon,
            ..Default::default()
        }
    }

    /// What the system's card says is true again, there and at the top of the page: its state
    /// changes with a check or an update that nothing else on the page hears of.
    pub(crate) fn renew_card(&self, ui: &AppWindow) {
        let rows = ui.global::<Store>().get_tv_library_rows();
        // (First in its row. An update of the system has a card of the same name before it,
        // in the row of what is going on, which says other things.)
        let own = |cards: &ModelRc<AppCard>| cards.row_data(0).filter(|card| card.id == SYSTEM_CARD);
        let Some((cards, card)) = rows.iter().filter_map(|row| own(&row.apps).map(|card| (row.apps, card))).last()
        else {
            return;
        };
        let now = self.system_card(ui);
        if now != card {
            cards.set_row_data(0, now);
        }
    }

    /// Put the system's name in its parts on screen, and look for its logo the first time.
    pub(crate) fn show_face(&self, ui: &AppWindow, storage: Option<&str>) {
        let store = ui.global::<Store>();
        let os = self.platform.read().unwrap().os;
        let face = Face::of(self.host.as_ref(), os, &self.system);
        let taken = storage.and_then(taken);
        store.set_system_taken(taken.as_ref().map_or(-1.0, |(share, _)| *share));
        TAKEN.with(|kept| *kept.borrow_mut() = taken);
        store.set_system_name(face.name.as_str().into());
        store.set_system_version(face.version.as_str().into());
        store.set_system_chips(ModelRc::new(VecModel::from(face.chips())));
        store.set_system_built(match face.built.is_empty() {
            true => SharedString::new(),
            false => said_date(&face.built).into(),
        });
        self.look_for_logo(ui);
    }

    fn look_for_logo(&self, ui: &AppWindow) {
        if LOGO.with(|logo| logo.borrow().is_some()) {
            return;
        }
        let store = ui.global::<Store>();
        store.set_system_logo(store.get_system_plain_logo());
        let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) else { return };
        // (Looked for once: another call while it is being drawn has nothing to do.)
        LOGO.with(|logo| *logo.borrow_mut() = Some(None));
        me.job(
            |app| Some(crate::pictures::on_plate_from(drawn_logo(&logo_file(app.host.as_ref())?)?, WHITE)),
            |app: &Arc<App>, ui, drawn| {
                let Some(whole) = drawn else { return };
                let large = as_image(&whole);
                let tint = large.to_rgba8().and_then(|pixels| crate::pictures::icon_colour(pixels.as_slice()));
                let store = ui.global::<Store>();
                store.set_system_logo(large.clone());
                if let Some(tint) = tint {
                    store.set_system_tint(tint);
                }
                let small = little(&whole, crate::pictures::picture_sizes(ui).small);
                LOGO.with(|logo| *logo.borrow_mut() = Some(Some(Logo { whole, small, large, tint })));
                // Its card in a TV's Library was made without it.
                app.renew_card(ui);
            },
        );
    }
}

/// "212.4 GB free": what a tile and a small box have room for.
fn room() -> Option<SharedString> {
    TAKEN.with(|kept| kept.borrow().as_ref().map(|(_, free)| crate::i18n::tr("{} free").replacen("{}", free, 1).into()))
}

/// What the system's own card says of it: which version and edition, and how it is doing.
pub(crate) fn card_words(store: &Store) -> (SharedString, SharedString) {
    let chips: Vec<String> = store.get_system_chips().iter().map(|chip| chip.text.to_string()).collect();
    let which = match chips.is_empty() {
        true => l("This device's own software"),
        false => chips.join(" · ").into(),
    };
    let how: Vec<String> =
        [Some(store.get_system_headline()), room()].into_iter().flatten().map(|line| line.to_string()).collect();
    (which, how.join("\n").trim().into())
}

/// The boxes at the top of a TV's page for the system's card: how old this image of it
/// is, and what of the device one would ask first.
pub(crate) fn figures(store: &Store) -> Vec<(SharedString, SharedString)> {
    let mut figures = Vec::new();
    if !store.get_system_built().is_empty() {
        figures.push((store.get_system_built(), l("released")));
    }
    figures.extend(room().map(|room| (room, l("Storage"))));
    let facts = store.get_system_facts();
    for label in [l("Memory"), l("Supported until")] {
        figures.extend(facts.iter().find(|fact| fact.name == label).map(|fact| (fact.value, label)));
    }
    figures
}

#[cfg(test)]
mod tests {
    use super::*;
    use crumpet_fetch_install::os::FakeHost;

    fn face(name: &str, version: &str, edition: &str, built: &str, rolling: bool) -> Face {
        Face { name: name.into(), version: version.into(), edition: edition.into(), built: built.into(), rolling }
    }

    /// What systems really write in their `os-release`, each told apart.
    #[test]
    fn a_systems_name_version_and_edition_are_told_apart() {
        let kinoite = "NAME=\"Fedora Linux\"\nVERSION=\"45.20261229.0 (Kinoite)\"\nID=fedora\nVERSION_ID=45\nPRETTY_NAME=\"Fedora Linux 45.20261229.0 (Kinoite)\"\n";
        assert_eq!(linux(kinoite, ""), face("Fedora Linux", "45", "Kinoite", "2026-12-29", false));
        let bazzite = "NAME=\"Bazzite\"\nVERSION=\"45.20261203 (Kinoite)\"\nID=bazzite\nPRETTY_NAME=\"Bazzite\"\n";
        assert_eq!(linux(bazzite, ""), face("Bazzite", "45", "", "2026-12-03", false), "not its base's name");
        let ubuntu = "PRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nNAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nVERSION=\"24.04.1 LTS (Noble Numbat)\"\nID=ubuntu\n";
        assert_eq!(linux(ubuntu, ""), face("Ubuntu", "24.04.1 LTS", "Noble Numbat", "", false));
        let debian = "PRETTY_NAME=\"Debian GNU/Linux 13 (trixie)\"\nVERSION=\"13 (trixie)\"\nID=debian\n";
        assert_eq!(linux(debian, ""), face("Debian GNU/Linux", "13", "Trixie", "", false));
        let arch = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\nBUILD_ID=rolling\n";
        assert_eq!(linux(arch, ""), face("Arch Linux", "", "", "", true));
        let tumbleweed = "NAME=\"openSUSE Tumbleweed\"\nVERSION_ID=\"20261220\"\nPRETTY_NAME=\"openSUSE Tumbleweed\"\nID=\"opensuse-tumbleweed\"\n";
        assert_eq!(linux(tumbleweed, ""), face("openSUSE Tumbleweed", "", "", "2026-12-20", true));
        let phone = "PRETTY_NAME=\"postmarketOS v26.06\"\nVERSION_ID=\"v26.06\"\nID=\"postmarketos\"\n";
        assert_eq!(linux(phone, ""), face("postmarketOS", "v26.06", "", "", false));
        let own = "PRETTY_NAME=\"Crumpet OS 2\"\nID=crumpetos\n";
        assert_eq!(linux(own, ""), face("Crumpet OS", "2", "", "", false));
        // Its version is a day and a number, and it does not roll.
        let own =
            "NAME=\"Crumpet OS\"\nPRETTY_NAME=\"Crumpet OS 20261229.123\"\nID=crumpetos\nIMAGE_VERSION=20261229.123\n";
        assert_eq!(linux(own, ""), face("Crumpet OS", "20261229.123", "", "2026-12-29", false));
        let changed = own.replace(".123\"", ".123 with your changes\"");
        assert_eq!(linux(&changed, ""), face("Crumpet OS", "20261229.123", "With your changes", "2026-12-29", false));
        // Nothing to read, or nothing that is a version: what is known, and no more.
        assert_eq!(linux("", "4MLinux"), face("4MLinux", "", "", "", false));
        assert_eq!(linux("NAME=Odd\nVERSION_ID=TEMPLATE\n", ""), face("Odd", "", "", "", false));
        assert_eq!(name_and_version("macOS 15.1"), ("macOS".to_string(), "15.1".to_string()));
    }

    #[test]
    fn a_logo_is_looked_for_where_the_system_keeps_it() {
        let at = |release: &str, files: &[&str]| {
            let host = files
                .iter()
                .fold(FakeHost::default().file("/etc/os-release", release), |host, path| host.file(path, ""));
            logo_file(&host).map(|path| path.to_string_lossy().into_owned())
        };
        let fedora = "/usr/share/icons/hicolor/scalable/apps/fedora-logo-icon.svg";
        let other = "/usr/share/pixmaps/distributor-logo.png";
        assert_eq!(at("ID=fedora\nLOGO=fedora-logo-icon\n", &[other, fedora]).as_deref(), Some(fedora));
        assert_eq!(at("ID=odd\n", &[other]).as_deref(), Some(other));
        assert_eq!(at("ID=odd\n", &[]), None);
        // A name that leads out of the icons' folders is no name.
        assert_eq!(at("ID=odd\nLOGO=../../../etc/secret\n", &["/usr/share/pixmaps/../../../etc/secret.svg"]), None);
    }

    #[test]
    fn boxes_leave_no_hole_and_a_long_fact_has_its_own_line() {
        let fact = |name: &str, value: &str| Fact { name: name.into(), value: value.into() };
        let long = "8 × Intel(R) Core(TM) i7-8086K CPU @ 4.00GHz";
        let facts =
            [fact("Version", "45"), fact("Processor", long), fact("Memory", "16 GB"), fact("Device name", "tv")];
        let laid: Vec<(String, i32, i32, bool)> = tiles(26, &facts, -1.0)
            .into_iter()
            .map(|tile| (tile.name.to_string(), tile.row, tile.column, tile.wide))
            .collect();
        let at = |name: &str, row, column, wide| (name.to_string(), row, column, wide);
        assert_eq!(
            laid,
            [
                at("Version", 0, 0, false),
                at("Memory", 0, 1, false),
                at("Processor", 1, 0, true),
                at("Device name", 2, 0, true)
            ]
        );
        // Where the words are drawn large, only the shortest stand beside each other.
        let narrow = tiles(8, &facts, -1.0);
        assert_eq!(narrow.iter().map(|tile| tile.row).collect::<Vec<_>>(), [0, 0, 1, 2]);
        // (The processor takes a second line there where nothing may move.)
        assert_eq!(
            narrow.iter().map(|tile| (tile.lines, tile.above)).collect::<Vec<_>>(),
            [(1, 0), (1, 0), (2, 0), (1, 1)]
        );
        // A system without a version of its own among the facts keeps its whole name there.
        let whole = [fact("Operating system", "Crumpet OS 20261229.123"), fact("Memory", "16 GB")];
        assert_eq!(tiles(26, &whole, -1.0).len(), 2);
        let both = [fact("Operating system", "Fedora Linux 45"), fact("Version", "45")];
        assert_eq!(tiles(26, &both, -1.0).len(), 1);
    }

    #[test]
    fn how_full_the_disk_is_comes_from_its_words() {
        let (share, free) = taken("116.4 GB free of 465.6 GB").unwrap();
        assert!((share - 0.75).abs() < 0.001);
        assert_eq!(free, "116.4 GB");
        assert!((taken("512 GB free of 1 TB").unwrap().0 - 0.5).abs() < 0.001);
        assert_eq!(taken("plenty"), None);
        // Quite full: that is when it matters.
        assert_eq!(taken(" free of 466 GB"), Some((1.0, "0 B".to_string())));
        assert_eq!(room_said(" free of 466 GB"), "0 B free of 466 GB");
        assert_eq!(room_said("2.1 GB free of 466 GB"), "2.1 GB free of 466 GB");
    }
}
