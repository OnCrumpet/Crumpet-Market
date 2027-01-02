//! What a plugin looks like and what there is to read of it: its own picture in place of
//! its letters, who makes it, and what Wikipedia says of it, as an app's page has them.
//! And which of them are apps themselves, whose page is then the plugin's.
//!
//! A picture comes from the place's own website, and is kept. One that is switched off is
//! not asked for its picture either: it has the one kept from before, or its letters.

use crate::borrowed::{credit_of, facts_of};
use crate::i18n::{tr, trn};
use crate::information::{information_page, INFORMATION};
use crate::pictures::{decode_pixels, own_icon};
use crate::plugins::{view, PAGE, REPOSITORY, STORE, THEME};
use crate::{App, AppWindow, Credit, FactRow, PluginRow, Store};
use crumpet_fetch::http::Http;
use crumpet_fetch::icons;
use crumpet_fetch::library::now_unix;
use crumpet_fetch::meta::{self, Ask, Known, Meta, Section};
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch::recipe::host_of;
use crumpet_fetch::source::steam::steam_itself;
use slint::{ComponentHandle, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

type Pixels = SharedPixelBuffer<Rgba8Pixel>;

/// How many are asked for at a time.
const AT_ONCE: usize = 6;
/// The largest a picture of a plugin is drawn, on a screen with twice the dots.
const EDGE: u32 = 144;
const MOST_BYTES: u64 = 2 * 1024 * 1024;
/// How long one that could not be had is left alone.
const AGAIN_AFTER: u64 = 60;

/// Where the picture of one of Crumpet Market's own plugins is from.
#[derive(Clone, Copy)]
enum From {
    /// What the website at this address shows as its own.
    Site(&'static str),
    /// This very picture, where the website has none or only a tiny one.
    At(&'static str),
    /// This system's own logo.
    System,
    /// Crumpet Market's.
    Own,
    /// None, and its letters stand for it: CISA's list is anyone's to use, and its logo and
    /// its department's seal are not.
    Letters,
    /// No one place: a drawing (`Marks` in ui/plugin-settings.slint).
    Mark(i32),
}

struct Look {
    /// A source's short name, or `info:`, `listen:` or `run:` and a place's.
    id: &'static str,
    from: From,
    /// Its website, where a place's own is not the one.
    page: &'static str,
    /// What Wikidata knows it as. Named here, and never guessed from its name.
    item: &'static str,
}

const fn look(id: &'static str, from: From, page: &'static str, item: &'static str) -> Look {
    Look { id, from, page, item }
}

const LOOKS: &[Look] = &[
    look("github", From::Site("github.com"), "https://github.com/", "Q364"), // (not shown)
    look("flathub", From::Site("flathub.org"), "https://flathub.org/", "Q43089335"), // (not shown)
    look("codeberg", From::Site("codeberg.org"), "https://codeberg.org/", "Q106102182"), // (not shown)
    look("aur", From::At("https://github.com/archlinux.png"), "https://aur.archlinux.org/", "Q17521339"), // (not shown)
    look("pacman", From::System, "", ""),                                    // (not shown)
    look("apt", From::System, "", "Q230724"),                                // (not shown)
    look("dnf", From::System, "", "Q18851353"),                              // (not shown)
    look("zypper", From::System, "", "Q1823191"),                            // (not shown)
    look("apk", From::System, "", ""),                                       // (not shown)
    look("web", From::Mark(1), "", ""),                                      // (not shown)
    look("gitlab", From::Site("gitlab.com"), "https://gitlab.com/", "Q16639197"), // (not shown)
    look("brew", From::Site("brew.sh"), "https://brew.sh/", "Q11223506"),    // (not shown)
    look(
        "winget",                                               // (not shown)
        From::At("https://github.com/microsoft.png"),           // (not shown)
        "https://learn.microsoft.com/windows/package-manager/", // (not shown)
        "Q95225611",                                            // (not shown)
    ),
    look("snap", From::Site("snapcraft.io"), "https://snapcraft.io/", "Q22908866"), // (not shown)
    look("openstore", From::Site("open-store.io"), "https://open-store.io/", ""),   // (not shown)
    look("fdroid", From::Site("f-droid.org"), "https://f-droid.org/", "Q1386210"),  // (not shown)
    look("steam", From::Site("store.steampowered.com"), "https://store.steampowered.com/", "Q337535"), // (not shown)
    look("mas", From::Site("apps.apple.com"), "https://apps.apple.com/", "Q932688"), // (not shown)
    look("msstore", From::Site("apps.microsoft.com"), "https://apps.microsoft.com/", "Q135288"), // (not shown)
    look("gog", From::Site("www.gog.com"), "https://www.gog.com/", "Q1486288"),     // (not shown)
    look("play", From::Site("play.google.com"), "https://play.google.com/", "Q79576"), // (not shown)
    look("recipe", From::Mark(2), "", ""),                                          // (not shown)
    look("torrent", From::Mark(3), "", "Q133862"),                                  // (not shown)
    look("repo", From::Mark(4), "", ""),                                            // (not shown)
    look("retro", From::Mark(5), "", ""),                                           // (not shown)
    look("launcher", From::Mark(5), "", ""),                                        // (not shown)
    look("addon", From::Mark(5), "", ""),                                           // (not shown)
    look("ext", From::Letters, "", ""),                                             // (not shown)
    look("server", From::Letters, "", ""),                                          // (not shown)
    look("hf", From::Site("huggingface.co"), "https://huggingface.co/", ""),        // (not shown)
    look("scoop", From::At("https://github.com/ScoopInstaller.png"), "https://scoop.sh/", ""), // (not shown)
    look("appimage", From::At("https://github.com/AppImage.png"), "https://appimage.github.io/", ""), // (not shown)
    look("debget", From::At("https://github.com/wimpysworld.png"), "https://github.com/wimpysworld/deb-get", ""), // (not shown)
    look("obtainium", From::Site("obtainium.imranr.dev"), "https://obtainium.imranr.dev/", ""), // (not shown)
    look("font", From::Site("fontsource.org"), "https://fontsource.org/", ""),                  // (not shown)
    look("sparkle", From::Site("sparkle-project.org"), "https://sparkle-project.org/", ""),     // (not shown)
    look("epic", From::At("https://github.com/EpicGames.png"), "https://store.epicgames.com/", "Q59510068"), // (not shown)
    look("amazon", From::Site("www.amazon.com"), "", ""), // (not shown)
    look("xcloud", From::Site("www.xbox.com"), "https://www.xbox.com/play", "Q64487188"), // (not shown)
    look(
        "run:teacake",                                // (not shown)
        From::At("https://github.com/OnCrumpet.png"), // (not shown)
        "https://github.com/OnCrumpet/Teacake",       // (not shown)
        "",
    ),
    look(
        "run:proton",                                     // (not shown)
        From::At("https://github.com/ValveSoftware.png"), // (not shown)
        "https://github.com/ValveSoftware/Proton",        // (not shown)
        "Q60982120",                                      // (not shown)
    ),
    look("listen:radio", From::Site("www.radio-browser.info"), "", ""), // (not shown)
    look("listen:podcasts", From::Site("podcastindex.org"), "", ""),    // (not shown)
    look("info:wikidata", From::Site("www.wikidata.org"), "", "Q2013"), // (not shown)
    look("info:wikipedia", From::Site("www.wikipedia.org"), "", "Q52"), // (not shown)
    look("info:doesitarm", From::At("https://doesitarm.com/images/mark.png"), "", ""), // (not shown)
    look("info:osv", From::Site("osv.dev"), "", ""),                    // (not shown)
    look("info:funding", From::Site("github.com"), "", ""),             // (not shown)
    look("info:endoflife", From::Site("endoflife.date"), "", ""),       // (not shown)
    look("info:fdroid", From::Site("f-droid.org"), "", "Q1386210"),     // (not shown)
    look("info:scorecard", From::At("https://github.com/ossf.png"), "", ""), // (not shown)
    look("info:cisa", From::Letters, "", "Q5205058"),                   // (not shown)
    look("info:izzyondroid-rebuilt", From::Site("izzyondroid.org"), "", "Q114865093"), // (not shown)
    look("info:trackers", From::At("https://github.com/Exodus-Privacy.png"), "", "Q60348651"), // (not shown)
    look("info:haveibeenpwned", From::Site("haveibeenpwned.com"), "", "Q23214788"), // (not shown)
    look("info:tosdr", From::At("https://github.com/tosdr.png"), "", "Q17085066"), // (not shown)
    look("info:2fa-directory", From::Site("2fa.directory"), "", ""),    // (not shown)
    look("info:justdeleteme", From::Site("justdeleteme.xyz"), "", ""),  // (not shown)
    look("info:repology", From::Site("repology.org"), "", "Q107409859"), // (not shown)
    look("info:protondb", From::Site("www.protondb.com"), "", "Q111496408"), // (not shown)
    look("info:steamgriddb", From::Site("www.steamgriddb.com"), "", "Q125001208"), // (not shown)
    look("info:isthereanydeal", From::Site("isthereanydeal.com"), "", "Q125180978"), // (not shown)
    look("info:package-pictures", From::System, "", ""),                // (not shown)
    look("info:ratings", From::Site("www.gnome.org"), "", ""),          // (not shown)
    look("info:tests", From::Own, "", ""),                              // (not shown)
];

fn look_of(id: &str) -> Option<&'static Look> {
    LOOKS.iter().find(|look| look.id == id)
}

/// Where to fetch one from.
#[derive(Clone, Debug, PartialEq)]
enum Picture {
    Site(String),
    At(String),
    /// The person's or organisation's at GitHub that shares it.
    Owner(AppId),
    System,
}

impl Picture {
    /// The name it is kept under: a person's at GitHub is kept once for all they share.
    fn kept_as(&self, key: String) -> String {
        match self {
            Picture::Owner(id) => icons::icon_key(id).unwrap_or(key),
            _ => key,
        }
    }
}

/// What is known of how plugins look, while Crumpet Market is open.
#[derive(Default)]
pub(crate) struct Looks {
    pictures: Mutex<HashMap<String, Pixels>>,
    /// Those that were asked for, whatever came of it, and whether they were on then: one
    /// that was off was only looked for on this device.
    asked: Mutex<HashSet<(String, bool)>>,
    /// Those the network let down, and when that last was.
    failed: Mutex<(HashSet<String>, u64)>,
    under_way: Mutex<usize>,
    /// What other places say of each, by its id.
    said: Mutex<HashMap<String, Meta>>,
}

/// One value of the system's description of itself.
fn os_release(text: &str, name: &str) -> Option<String> {
    let line = text.lines().find_map(|line| line.trim().strip_prefix(name)?.strip_prefix('='))?;
    let value = line.trim().trim_matches(['"', '\'']);
    (!value.is_empty()).then(|| value.to_string())
}

/// The system's description of itself. (Inside Flatpak the system's own is elsewhere.)
fn system_text() -> String {
    ["/run/host/os-release", "/etc/os-release", "/usr/lib/os-release"] // (not shown)
        .iter()
        .find_map(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default()
}

fn system_page() -> String {
    os_release(&system_text(), "HOME_URL").filter(|page| page.starts_with("http")).unwrap_or_default()
    // (not shown)
}

/// The system's logo, which most have on disk.
fn system_logo(text: &str, root: &Path) -> Option<PathBuf> {
    let name = os_release(text, "LOGO").filter(|name| !name.contains(['/', '\\']))?; // (not shown)
    let sizes = ["256x256", "128x128", "96x96", "64x64", "48x48"]; // (not shown)
    let mut places = vec![format!("usr/share/pixmaps/{name}.png")]; // (not shown)
    for size in sizes {
        for kind in ["apps", "places"] {
            places.push(format!("usr/share/icons/hicolor/{size}/{kind}/{name}.png"));
            // (not shown)
        }
    }
    places.into_iter().map(|place| root.join(place)).find(|path| path.is_file())
}

fn fetch(http: &dyn Http, dir: &Path, key: &str, from: &Picture) -> crumpet_fetch::Result<Option<PathBuf>> {
    match from {
        Picture::Site(host) => icons::fetch_site(http, dir, key, host),
        Picture::At(url) => icons::fetch_picture(http, dir, key, url, MOST_BYTES),
        Picture::Owner(id) => icons::fetch(http, dir, id),
        Picture::System => match (system_logo(&system_text(), Path::new("/")), host_of(&system_page())) {
            (Some(path), _) => Ok(Some(path)),
            (None, Some(host)) => icons::fetch_site(http, dir, key, &host),
            (None, None) => Ok(None),
        },
    }
}

/// The name its picture is kept under.
fn key_of(id: &str) -> String {
    let safe = |c: char| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' };
    format!("app-plugin-{}", id.chars().map(safe).take(120).collect::<String>())
}

/// Who shares a plugin on GitHub, as an app's owner is asked for their picture.
fn owner_of(id: &str) -> Option<Picture> {
    AppId::parse(&format!("github:{id}")).map(Picture::Owner) // (not shown)
}

/// Its website.
fn page_of(id: &str) -> String {
    match look_of(id) {
        Some(Look { from: From::System, .. }) => system_page(),
        Some(look) if !look.page.is_empty() => look.page.to_string(),
        _ => match crumpet_fetch::listen::credits(id) {
            Some((_, page)) => page.to_string(),
            None => id.strip_prefix(INFORMATION).map(information_page).unwrap_or_default().to_string(),
        },
    }
}

impl App {
    /// The app a plugin is, on this device. Its page is then the plugin's too.
    pub(crate) fn plugin_app(&self, id: &str) -> Option<AppId> {
        match id {
            "steam" => steam_itself(&self.platform.read().unwrap(), &self.catalog().active_sources()), // (not shown)
            _ => None,
        }
    }

    /// The plugin whose app this is, wherever that was got.
    fn plugin_of_app(&self, app: &str) -> Option<&'static str> {
        let plugin = "steam"; // (not shown)
        let id = self.plugin_app(plugin)?.to_string();
        let same = |other: &str| other.eq_ignore_ascii_case(&id);
        (same(app) || self.sources_of(app).iter().any(|(member, _)| same(member))).then_some(plugin)
    }

    /// Say on an app's page that it is a plugin as well, or that it is none.
    pub(crate) fn show_page_plugin(&self, store: &Store, app: &str) {
        let plugin = self.plugin_of_app(app).unwrap_or_default();
        store.set_page_plugin(plugin.into());
        if !plugin.is_empty() && store.get_plugin().id != plugin {
            // (Another's page may be open under this one, which shows this one from now on.)
            if store.get_plugins_view() == view::ONE {
                store.set_plugins_view(view::YOURS);
            }
            store.set_plugin(PluginRow { id: plugin.into(), ..Default::default() });
            self.show_plugins(store);
        }
    }

    /// Where a plugin's picture is from.
    fn picture_from(&self, id: &str) -> Option<Picture> {
        if let Some(theme) = id.strip_prefix(THEME) {
            return owner_of(theme);
        }
        let address = if let Some(added) = id.strip_prefix(STORE) {
            Some(self.store_at(added).0)
        } else if let Some(added) = id.strip_prefix(REPOSITORY) {
            let listed = crumpet_fetch::fdroid::listed(&self.state().settings.repositories.for_fetch());
            listed.into_iter().find(|listed| listed.id == added).map(|listed| listed.address)
        } else {
            None
        };
        if let Some(address) = address {
            return match self.plugin_at(&address) {
                Some(plugin) => owner_of(&plugin.id),
                None => host_of(&address).map(Picture::Site),
            };
        }
        match look_of(id)?.from {
            From::Site(host) => Some(Picture::Site(host.to_string())),
            From::At(url) => Some(Picture::At(url.to_string())),
            From::System => Some(Picture::System),
            From::Own | From::Letters | From::Mark(_) => None,
        }
    }

    /// Give a row its picture, where there is one.
    pub(crate) fn dress(&self, row: &mut PluginRow) {
        row.app = self.plugin_app(&row.id).map(|app| app.to_string()).unwrap_or_default().into();
        match look_of(&row.id).map(|look| look.from) {
            Some(From::Own) => row.icon = own_icon(),
            Some(From::Mark(mark)) => row.drawing = mark,
            _ => row.icon = self.plugin_picture(&row.id),
        }
    }

    pub(crate) fn plugin_picture(&self, id: &str) -> slint::Image {
        let pictures = self.plugin_looks.pictures.lock().unwrap();
        pictures.get(id).cloned().map(slint::Image::from_rgba8).unwrap_or_default()
    }

    /// Fetch the pictures of the plugins in sight that have none yet: while Plugins, or a
    /// page of one of them, is what is shown.
    pub(crate) fn load_plugin_pictures(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if store.get_page() != PAGE {
            return;
        }
        let looks = &self.plugin_looks;
        {
            let mut failed = looks.failed.lock().unwrap();
            if !failed.0.is_empty() && now_unix().abs_diff(failed.1) >= AGAIN_AFTER {
                let mut asked = looks.asked.lock().unwrap();
                failed.0.drain().for_each(|id| {
                    asked.remove(&(id, true));
                });
            }
        }
        let mut wanted: Vec<(String, bool, Option<Picture>)> = Vec::new();
        for group in store.get_plugin_groups().iter() {
            wanted.extend(group.rows.iter().map(|row| (row.id.to_string(), row.on, self.picture_from(&row.id))));
        }
        wanted.extend(store.get_community().iter().map(|row| (row.id.to_string(), true, owner_of(&row.id))));
        // The one whose page is open comes first: it is what is being looked at.
        let open = store.get_plugin().id;
        wanted.sort_by_key(|(id, ..)| open != *id);
        for (id, on, from) in wanted {
            let Some(from) = from else { continue };
            if *looks.under_way.lock().unwrap() >= AT_ONCE {
                return;
            }
            let there = looks.pictures.lock().unwrap().contains_key(&id);
            if there || !looks.asked.lock().unwrap().insert((id.clone(), on)) {
                continue;
            }
            *looks.under_way.lock().unwrap() += 1;
            let asked_for = id.clone();
            self.job(
                move |app| {
                    let dir = app.dirs.cache.join("icons");
                    let key = key_of(&asked_for);
                    let found = match on {
                        true => fetch(app.catalog().http().as_ref(), &dir, &key, &from),
                        false => Ok(icons::cached(&dir, &from.kept_as(key)).flatten()),
                    };
                    found.map(|path| path.and_then(|path| decode_pixels(&path, EDGE)))
                },
                move |app, ui, found| {
                    let looks = &app.plugin_looks;
                    *looks.under_way.lock().unwrap() -= 1;
                    match found {
                        Ok(Some(pixels)) => {
                            looks.pictures.lock().unwrap().insert(id.clone(), pixels);
                            app.show_plugin_picture(&ui.global::<Store>(), &id);
                        }
                        Ok(None) => {}
                        Err(_) => {
                            let mut failed = looks.failed.lock().unwrap();
                            failed.0.insert(id);
                            failed.1 = now_unix();
                        }
                    }
                    if !app.inline {
                        app.load_plugin_pictures(ui);
                    }
                },
            );
        }
    }

    /// Put a picture that has come on every row it belongs to. (The rows stay the same
    /// ones, so whoever is on one of them with the keyboard stays there.)
    fn show_plugin_picture(&self, store: &Store, id: &str) {
        let icon = self.plugin_picture(id);
        let put = |rows: &ModelRc<PluginRow>| {
            for n in 0..rows.row_count() {
                if let Some(mut row) = rows.row_data(n).filter(|row| row.id == id) {
                    row.icon = icon.clone();
                    rows.set_row_data(n, row);
                }
            }
        };
        store.get_plugin_groups().iter().for_each(|group| put(&group.rows));
        put(&store.get_information());
        put(&store.get_account_plugins());
        put(&store.get_my_themes());
        put(&store.get_app_plugins());
        put(&store.get_source_plugins());
        put(&store.get_runner_plugins());
        if let Some(ui) = self.ui.upgrade() {
            put(&ui.global::<crate::Air>().get_plugins());
        }
        let community = store.get_community();
        for n in 0..community.row_count() {
            if let Some(mut row) = community.row_data(n).filter(|row| row.id == id) {
                row.icon = icon.clone();
                community.set_row_data(n, row);
            }
        }
        let mut open = store.get_plugin();
        if open.id == id {
            open.icon = icon.clone();
            store.set_plugin(open);
        }
        let mut shared = store.get_shared_plugin();
        if shared.id == id {
            shared.icon = icon;
            store.set_shared_plugin(shared);
        }
    }

    // ---- what there is to read of one ----

    /// Which places are asked, or in which language, is another than it was: what they
    /// said is asked for again, at once for the plugin whose page is open.
    pub(crate) fn plugin_details_changed(self: &Arc<Self>, ui: &AppWindow) {
        self.plugin_looks.said.lock().unwrap().clear();
        let store = ui.global::<Store>();
        if store.get_page() == PAGE && !store.get_plugin().id.is_empty() {
            self.load_plugin_details(ui, &store.get_plugin().id);
        }
    }

    /// Ask Wikidata and Wikipedia what the plugin whose page was opened is, as far as
    /// those are asked at all.
    pub(crate) fn load_plugin_details(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let Some(item) = look_of(id).map(|look| look.item).filter(|item| !item.is_empty()) else { return };
        let settings = self.state().settings;
        if !settings.asks("wikidata") || self.plugin_looks.said.lock().unwrap().contains_key(id) {
            return;
        }
        let dir = self.dirs.cache.join("meta");
        let choices = dir.join("plugins.json"); // (not shown)
        let app = format!("plugin:{id}"); // (not shown)
        let known = Known { app: app.clone(), name: ui.global::<Store>().get_plugin().name.into(), ..Known::default() };
        let mut leave_out = settings.left_out();
        leave_out.extend(Section::ALL.into_iter().filter(|part| !matches!(part, Section::Identity | Section::About)));
        let ask = Ask {
            language: crate::i18n::language().to_string(),
            country: self.country(),
            choices: choices.clone(),
            price_record: PathBuf::new(),
            steamgriddb_key: None,
            itad_key: None,
            apple_chips: false,
            leave_out,
        };
        let id = id.to_string();
        self.job(
            move |app_| {
                let _ = std::fs::create_dir_all(&dir);
                meta::choose(&choices, &app, Some(meta::Choice::Item(item.to_string()))).ok()?;
                let found = meta::gather(app_.catalog().http().as_ref(), &dir, &known, &ask, &|_: &Meta| {});
                found.identity.is_some().then_some(found)
            },
            move |app, ui, found| {
                let Some(found) = found else { return };
                app.plugin_looks.said.lock().unwrap().insert(id.clone(), found);
                let store = ui.global::<Store>();
                if store.get_plugin().id == id.as_str() {
                    app.show_plugin_details(&store, &id);
                }
            },
        );
    }

    /// Who makes the open plugin, what it is, and the facts about it.
    pub(crate) fn show_plugin_details(&self, store: &Store, id: &str) {
        let settings = self.state().settings;
        let found = self.plugin_looks.said.lock().unwrap().get(id).cloned().unwrap_or_default();
        // (Switched off since: what they said is not shown any more.)
        let identity = found.identity.as_ref().filter(|_| settings.asks("wikidata"));
        let about = found.about.as_ref().filter(|_| identity.is_some() && settings.asks("wikipedia"));
        let page = page_of(id);
        let mut facts = match identity {
            Some(_) => facts_of(&found, "", "", None),
            None => Vec::new(),
        };
        if let Some(kind) = crate::settings::source_named(id) {
            let installed = self.state().shared.library.iter().filter(|app| installed_from(&app.id, kind)).count();
            if installed > 0 {
                facts.push(FactRow {
                    name: tr("Installed from it").into(),
                    value: trn("{n} app", "{n} apps", installed).into(),
                    ..Default::default()
                });
            }
        }
        let host = host_of(&page).unwrap_or_default();
        let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
        if !page.is_empty() {
            facts.push(FactRow {
                name: tr("Website").into(),
                value: host.clone().into(),
                link: page.clone().into(),
                ..Default::default()
            });
        }
        let makers = identity.map(|identity| identity.developers.join(", ")).unwrap_or_default();
        store.set_plugin_by(if makers.is_empty() { host } else { makers }.into());
        let (text, credit) = match (about, identity) {
            (Some(about), _) if !about.text.trim().is_empty() => (about.text.trim(), credit_of(&about.credit)),
            (_, Some(identity)) => (identity.description.trim(), credit_of(&identity.credit)),
            _ => ("", Credit::default()),
        };
        store.set_plugin_text(SharedString::from(text));
        store.set_plugin_text_credit(credit);
        store.set_plugin_more(ModelRc::new(VecModel::from(facts)));
        store.set_plugin_site(page.into());
    }
}

/// Is an installed app from this source?
fn installed_from(id: &str, kind: SourceKind) -> bool {
    AppId::parse(id).is_some_and(|id| id.source == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_says_what_its_logo_is_and_where_it_lives() {
        let text = "NAME=\"Arch Linux\"\nHOME_URL=\"https://archlinux.org/\"\nLOGO=archlinux-logo\n";
        assert_eq!(os_release(text, "HOME_URL").as_deref(), Some("https://archlinux.org/"));
        assert_eq!(os_release(text, "URL"), None);
        let root = std::env::temp_dir().join(format!("crumpet-logo-{}", std::process::id()));
        assert_eq!(system_logo(text, &root), None);
        let at = root.join("usr/share/pixmaps");
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("archlinux-logo.png"), b"x").unwrap();
        assert_eq!(system_logo(text, &root), Some(at.join("archlinux-logo.png")));
        assert_eq!(system_logo("LOGO=../../etc/secret", &root), None, "a name, not a path");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn every_source_has_a_look_and_each_once() {
        for kind in SourceKind::ALL {
            // (What Market has no page for yet needs one when it gets there.)
            let own = matches!(kind, SourceKind::Own | SourceKind::FlatpakStore) || crate::not_yet::is(kind);
            assert!(own || look_of(kind.prefix()).is_some(), "{}", kind.prefix());
        }
        for (n, look) in LOOKS.iter().enumerate() {
            assert!(LOOKS[..n].iter().all(|other| other.id != look.id), "{}", look.id);
            assert!(look.item.is_empty() || meta::wikidata::is_item(look.item), "{}", look.item);
        }
    }

    /// CISA lets anyone use its list, and nobody its logo: no picture is fetched for it.
    #[test]
    fn cisa_goes_by_its_letters() {
        assert!(matches!(look_of("info:cisa").unwrap().from, From::Letters));
    }

    #[test]
    fn pictures_are_kept_apart() {
        assert_ne!(key_of("store:https://a.example/x"), key_of("store:https://b.example/x"));
        assert_eq!(key_of("info:wikipedia"), "app-plugin-info-wikipedia");
    }
}
