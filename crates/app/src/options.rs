//! What the program is started with: the command line, and the stand-ins tests pass
//! in place of the real system.

use crate::state::Settings;
use crate::{sound, Shell};
use crumpet_fetch::platform::PRESETS;
use crumpet_fetch::{Catalog, Error, Platform};
use crumpet_fetch_install::install::Dirs;
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) const USAGE: &str = "\
Crumpet Market - an app store that only shows what runs on your device

USAGE:
    crumpet-market [OPTIONS] [a magnet link, or a .torrent file, to show the page of]

OPTIONS:
    --ui <desktop|mobile|tv>   Force an interface (default: detected; desktop and mobile
                               also switch with the window width)
    --as <platform>            Preview the store as another machine (crumpet-fetch --list-platforms);
                               <platform>+noflatpak for one without Flatpak
    --steam-library <folder>   Take this folder for Steam's library, as though Steam were here
    --demo                     Built-in fictional catalog, no network
    --open <id or link>        Start on an app's page (github:owner/repo, aur:package, URL)
    --search <words>           Start with a search
    --page <name>              Start on discover, search, library, settings, system, tips, plugins or categories
    --theme <system|light|dark>  Override the saved appearance for this run
    --lang <code>              Override the language for this run (en, es, fr, de, ...)
    --size <WxH>               Initial window size
    --state <file>             Keep the settings in this file, and the library beside it
                               (library.json), instead of in the usual places
    --screenshot <file.png>    Render one frame to a PNG and exit
    --script <steps>           With --screenshot: replay input first. Steps are separated by
                               spaces: up down left right ok back tab wait click:X,Y
                               text:WORD install:N pause resume:ID
                               until:loaded until:installed
    --settle <ms>              With --screenshot: wait after the script (default 600)
    --report <file>            With --screenshot: also write the interface's state as text
    -V, --version              Print the version

ENVIRONMENT:
    GITHUB_TOKEN               Raises GitHub's API limit from 60 to 5,000 requests per hour
                               (a token saved in Settings does the same)
";

#[derive(Default)]
pub struct Options {
    pub demo: bool,
    pub platform: Option<Platform>,
    pub shell: Option<Shell>,
    pub open: Option<String>,
    pub search: Option<String>,
    pub page: Option<i32>,
    pub theme: Option<String>,
    /// The language to run in for this once, as a code such as `fr`.
    pub language: Option<String>,
    pub size: Option<(u32, u32)>,
    /// How large a TV's interface is drawn, 1 being the usual. Looked up when not given
    /// (see `text_size`).
    pub text_size: Option<f32>,
    pub screenshot: Option<PathBuf>,
    /// Input to replay before the screenshot: `down right ok back click:640,300 ...`.
    pub script: Vec<String>,
    /// Milliseconds to wait after the script before the screenshot is taken.
    pub settle_ms: u64,
    /// With a screenshot: also write what the interface is showing, as `key=value` lines.
    pub report: Option<PathBuf>,
    /// Overrides where downloads, cache and settings go (Android passes its app directories).
    pub dirs: Option<Dirs>,
    pub state_file: Option<PathBuf>,
    /// Run catalog work on the calling thread instead of workers. For tests.
    pub inline: bool,
    /// How downloaded files are handed to the system. Defaults to the desktop's own
    /// handler; tests record the call instead of launching installers.
    pub opener: Option<Opener>,
    /// What one window leaves for the next, where the program outlives its window (Android).
    pub carried: Arc<crate::carried::Carried>,
    /// Tests: a Windows whose winget is missing or too old (see `winget::ready`).
    pub winget_missing: bool,
    /// How an installed app is started ([`install::launch`] unless a test says otherwise).
    pub launcher: Option<Opener>,
    /// How another program is started with arguments (Crumpet Browser on an address,
    /// Flatpak to run or remove an app): the program and what to pass it.
    pub runner: Option<Runner>,
    /// How the person signs in to Steam on its own page: given a folder for the
    /// browser's data, returns the line the browser handed back, or nothing when the
    /// window was closed. Defaults to the store's sign-in window; tests pass a stand-in.
    pub signin: Option<SignIn>,
    /// Told the address a code on screen stands for, when one is shown for the
    /// person's phone to scan. For tests, which play the phone.
    pub scanned: Option<Scanned>,
    /// What itch.io calls this app, without which nobody can sign in there and nothing offers
    /// it. For tests; else as Crumpet Fetch has it (`itch_account::client`).
    pub itch_client: Option<String>,
    /// Where the sounds of moving about go, instead of the speakers. For tests.
    pub heard: Option<Heard>,
    /// Who is told what the music is told, instead of its player. For tests.
    pub tune: Option<crate::music::Tune>,
    /// How an address is opened in the person's browser. For tests.
    pub browser: Option<Browser>,
    /// How the person is asked for a folder: where to begin, and what for. For tests.
    pub picker: Option<Picker>,
    /// What the system has of FUSE (looked up when not given). For tests.
    pub fuse: Option<crumpet_fetch_install::needs::Fuse>,
    /// `rpm-ostree`, on a system that is one read-only image. For tests; looked up
    /// otherwise.
    pub layering: Option<PathBuf>,
    /// How the device is restarted. Tests record it instead.
    pub restart: Option<Restart>,
    /// How the system is asked to stay on while something is installed, and let go
    /// after. Tests record it instead.
    pub awake: Option<crate::power::Awake>,
    /// Shows one of the desktop's notifications: its title and what it says. A real
    /// start uses the system's own; a demo or a test shows none unless given one.
    pub notifier: Option<Notifier>,
    /// The machine whose system details and updates are shown. Defaults to this
    /// computer; the demo and previews of other devices get a made-up one.
    pub host: Option<Arc<dyn crumpet_fetch_install::os::Host>>,
    /// Whether a game controller is attached (looked up when not given). For tests.
    pub controller: Option<bool>,
    /// Steam's library folders, instead of the usual places. For tests.
    pub steam_libraries: Option<Vec<PathBuf>>,
    /// The file the store itself runs from, when that is one it can put in the app menu
    /// (an AppImage). `run` fills this in; tests pass a stand-in.
    pub self_program: Option<PathBuf>,
    pub catalog_factory: Option<CatalogFactory>,
    /// Where sign-ins are kept, instead of the system's keyring (see
    /// `crumpet_fetch_accounts::secrets`). For tests: the real keyring is asked only on the real
    /// device, never by the demo or a preview of another device.
    pub vault: Option<std::sync::Arc<dyn crumpet_fetch_accounts::secrets::Vault>>,
    /// The app id the store looks at for its own updates. Defaults to its GitHub
    /// repository; the demo catalog has no such project, so tests name a stand-in.
    pub store_app: Option<String>,
    /// What keeps this copy up to date, instead of finding out from where it runs. For
    /// tests.
    pub kept_by: Option<crate::updates::KeptBy>,
}

/// How large the person set text to be on the TV's home screen: Crumpet OS starts every
/// app with it in `CRUMPET_SIZE`, from 0.8 to 1.6. Anything that is no number is the usual
/// size. The TV layout is drawn up to 1.3 times as large and no more: beyond that a row of
/// apps no longer fits under the search bar.
pub(crate) fn text_size(said: Option<&str>) -> f32 {
    match said.and_then(|said| said.trim().parse::<f32>().ok()) {
        Some(size) if size.is_finite() => size.clamp(0.8, 1.3),
        _ => 1.0,
    }
}

/// High contrast as the program that started Crumpet Market says it in `CRUMPET_CONTRAST`:
/// `1` is on and `0` is off, whatever the system's own setting is. Anything else is no
/// answer, and the system is asked (see `contrast`).
pub(crate) fn high_contrast(said: Option<&str>) -> Option<bool> {
    match said?.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

pub type Opener = Arc<dyn Fn(&std::path::Path) -> crumpet_fetch::Result<()> + Send + Sync>;

pub type SignIn = Arc<dyn Fn(&str, &std::path::Path) -> crumpet_fetch::Result<Option<String>> + Send + Sync>;

/// What a test's stand-in for the person's phone is given: the address the code on
/// screen stands for.
pub type Scanned = Arc<dyn Fn(&str) + Send + Sync>;

/// The answer to "which folder?".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    Folder(PathBuf),
    Cancelled,
    /// This system has no dialog to ask with.
    NoDialog,
}
/// Where to begin, and the question, in the person's language.
pub type Picker = Arc<dyn Fn(&std::path::Path, &str) -> Picked + Send + Sync>;

/// Ask with the system's own folder dialog. The demo and tests never reach this.
///
/// [None of them was run with the question in it: Crumpet Fetch's own form of the kdialog one,
/// which has none, was, on KDE. The rest is written from their documentation.]
pub(crate) fn system_picker(start: &std::path::Path, question: &str) -> Picked {
    use std::process::{Command, Stdio};
    let on_path = |program: &str| {
        std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
    };
    // (The question goes along as a word of its own, or in the environment: it is never made
    // part of a script.)
    let mut command;
    if cfg!(target_os = "macos") {
        command = Command::new("osascript");
        command
            .args(["-e", "on run asked"]) // (not shown)
            .args(["-e", "POSIX path of (choose folder with prompt (item 1 of asked))"]) // (not shown)
            .args(["-e", "end run"]) // (not shown)
            .arg(question);
    } else if cfg!(target_os = "windows") {
        let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description = $env:CRUMPET_QUESTION; if ($d.ShowDialog() -eq 'OK') { $d.SelectedPath }"; // (not shown)
        command = Command::new("powershell");
        command.args(["-NoProfile", "-Command", script]).env("CRUMPET_QUESTION", question);
    // (not shown)
    } else if on_path("kdialog") {
        command = Command::new("kdialog");
        command.arg("--getexistingdirectory").arg(start).args(["--title", question]);
    } else if on_path("zenity") {
        command = Command::new("zenity");
        command
            .args(["--file-selection", "--directory"])
            .arg(format!("--title={question}"))
            .arg(format!("--filename={}/", start.display()));
    } else {
        return Picked::NoDialog;
    }
    let command = crumpet_fetch::platform::no_window(&mut command);
    let Ok(said) = command.stdin(Stdio::null()).stderr(Stdio::null()).output() else { return Picked::NoDialog };
    // (As it was written: a name that is no proper text is one that is told of, not another.)
    #[cfg(unix)]
    let folder = {
        use std::os::unix::ffi::OsStrExt;
        let end = said.stdout.iter().rposition(|byte| !matches!(byte, b'\r' | b'\n')).map_or(0, |last| last + 1);
        PathBuf::from(std::ffi::OsStr::from_bytes(&said.stdout[..end]))
    };
    #[cfg(not(unix))]
    let folder = PathBuf::from(String::from_utf8_lossy(&said.stdout).trim_end_matches(['\r', '\n']));
    match said.status.success() && folder.is_absolute() && folder.is_dir() {
        true => Picked::Folder(folder),
        false => Picked::Cancelled,
    }
}

/// Ask the system to restart, as its own menu would.
pub(crate) fn restart_device() -> crumpet_fetch::Result<()> {
    let ran = std::process::Command::new("systemctl").arg("reboot").status();
    match ran {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(Error::Unsupported("the system refused".into())),
        Err(e) => Err(Error::Unsupported(e.to_string())),
    }
}

pub type Restart = Arc<dyn Fn() -> crumpet_fetch::Result<()> + Send + Sync>;
pub type Notifier = Arc<dyn Fn(&str, &str) + Send + Sync>;
pub type Heard = Arc<dyn Fn(sound::Sound) + Send + Sync>;
pub type Browser = Arc<dyn Fn(&str) -> crumpet_fetch::Result<()> + Send + Sync>;
pub type Runner = Arc<dyn Fn(&std::path::Path, &[String]) -> crumpet_fetch::Result<()> + Send + Sync>;

/// Builds the catalog for a platform and the current settings. The default talks to the
/// real sources (or the demo); tests substitute one that can go offline on demand.
/// Makes the catalog for a device from the settings, the person's GitHub token (one of
/// the sign-ins every Crumpet client shares; empty where there is none) and the folders.
pub type CatalogFactory = Arc<dyn Fn(&Platform, &Settings, &str, &Dirs) -> Arc<Catalog> + Send + Sync>;

/// The store's own pages, as `--page` calls them and in the order `Store.page` counts them.
const PAGES: [&str; 8] = ["discover", "search", "library", "settings", "system", "tips", "plugins", "categories"];

/// The number of the page with this name.
pub(crate) fn page_named(name: &str) -> Option<i32> {
    PAGES.iter().position(|page| *page == name).map(|page| page as i32)
}

/// The name of the page with this number.
pub(crate) fn page_name(page: i32) -> Option<&'static str> {
    PAGES.get(usize::try_from(page).ok()?).copied()
}

impl Options {
    pub fn from_args(args: impl Iterator<Item = String>) -> Result<Options, String> {
        let mut o = Options::default();
        let mut args = args.peekable();
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value\n\n{USAGE}"));
            match arg.as_str() {
                "--demo" => o.demo = true,
                "--ui" => {
                    o.shell = Some(match value("--ui")?.as_str() {
                        "desktop" => Shell::Desktop,
                        "mobile" => Shell::Mobile,
                        "tv" => Shell::Tv,
                        other => return Err(format!("unknown interface \"{other}\" (desktop, mobile, tv)")), // (not shown)
                    })
                }
                "--as" => {
                    let name = value("--as")?;
                    // "linux-x64-arch+windows": a Linux computer on which Windows
                    // programs are offered, as the tests have it.
                    // "…+android": the same for Android apps.
                    // "…+noflatpak": one without Flatpak, to see it offered.
                    let (preset, no_flatpak) = match name.strip_suffix("+noflatpak") {
                        Some(preset) => (preset, true),
                        None => (name.as_str(), false),
                    };
                    let (preset, android) = match preset.strip_suffix("+android") {
                        Some(preset) => (preset, true),
                        None => (preset, false),
                    };
                    let (preset, windows) = match preset.strip_suffix("+windows") {
                        Some(preset) => (preset.to_string(), true),
                        None => (preset.to_string(), false),
                    };
                    let mut platform = Platform::preset(&preset)
                        .ok_or_else(|| format!("unknown platform \"{name}\". Known: {}", PRESETS.join(", ")))?; // (not shown)
                    if let Some(linux) = platform.linux.as_mut().filter(|_| windows) {
                        linux.windows = true;
                    }
                    if let Some(linux) = platform.linux.as_mut().filter(|_| android) {
                        linux.android = true;
                    }
                    if let Some(linux) = platform.linux.as_mut().filter(|_| no_flatpak) {
                        linux.flatpak = false;
                    }
                    o.platform = Some(platform);
                }
                "--open" => o.open = Some(value("--open")?),
                // A folder that stands for Steam's library: as though Steam were here.
                "--steam-library" => o.steam_libraries = Some(vec![PathBuf::from(value("--steam-library")?)]),
                "--search" => o.search = Some(value("--search")?),
                "--page" => {
                    let name = value("--page")?;
                    let unknown = format!("unknown page \"{name}\" ({})", PAGES.join(", ")); // (not shown)
                    o.page = Some(page_named(&name).ok_or(unknown)?);
                }
                "--lang" => o.language = Some(value("--lang")?),
                "--theme" => {
                    let v = value("--theme")?;
                    if !["system", "light", "dark"].contains(&v.as_str()) {
                        let said = format!("unknown theme \"{v}\" (system, light, dark)"); // (not shown)
                        return Err(said);
                    }
                    o.theme = Some(v);
                }
                "--size" => {
                    let v = value("--size")?;
                    let parsed = v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
                    o.size = Some(parsed.ok_or_else(|| format!("--size expects WIDTHxHEIGHT, got \"{v}\""))?);
                }
                "--state" => o.state_file = Some(PathBuf::from(value("--state")?)),
                "--screenshot" => o.screenshot = Some(PathBuf::from(value("--screenshot")?)),
                "--report" => o.report = Some(PathBuf::from(value("--report")?)),
                "--script" => o.script = value("--script")?.split(' ').map(str::to_string).collect(),
                "--settle" => {
                    o.settle_ms = value("--settle")?.parse().map_err(|_| "--settle expects milliseconds".to_string())?
                }
                "-h" | "--help" => return Err(USAGE.to_string()),
                // A torrent the system hands over ("Open with Crumpet Market"): its page.
                other if opens(other) => o.search = Some(handed(other)),
                other => return Err(format!("unknown option \"{other}\"\n\n{USAGE}")),
            }
        }
        Ok(o)
    }
}

/// Is this something handed to Crumpet Market to open, and not an option: a magnet link, a
/// torrent file, a Flathub app's `.flatpakref` or a store's `.flatpakrepo` by its place or its `file://`
/// address, or one of Flathub's install links (`appstream://`, `flatpak+https://`)?
fn opens(argument: &str) -> bool {
    let small = argument.to_lowercase();
    small.starts_with("magnet:?") // (not shown)
        || small.starts_with("appstream:") // (not shown)
        || small.starts_with("flatpak+https://") // (not shown)
        || (!small.starts_with('-') && [".torrent", ".flatpakref", ".flatpakrepo"].iter().any(|end| small.ends_with(end)))
    // (not shown)
}

/// What was handed over, as the search box takes it. A file is named in full: a
/// Crumpet Market that is already running, and is told of it, may be in another folder.
fn handed(argument: &str) -> String {
    let small = argument.to_lowercase();
    if small.starts_with("magnet:?") || small.starts_with("appstream:") || small.starts_with("flatpak+https://") {
        // (not shown)
        return argument.to_string();
    }
    // A file manager hands a file over as an address, its spaces and other letters
    // written as %20 and the like.
    let path = crumpet_fetch::torrent::local_path(argument);
    std::path::absolute(&path).unwrap_or(path).to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file manager hands a file over as an address; a name with a space or an
    /// accent in it once came out as one that is not there.
    #[cfg(unix)]
    #[test]
    fn a_file_handed_over_as_an_address_is_the_file_it_names() {
        assert_eq!(handed("file:///home/me/My%20Linux%20%C3%A9.torrent"), "/home/me/My Linux é.torrent");
        assert_eq!(handed("file:///home/me/a+b.torrent"), "/home/me/a+b.torrent");
        assert_eq!(handed("/home/me/plain.torrent"), "/home/me/plain.torrent");
    }

    #[test]
    fn high_contrast_is_said_with_a_one_or_a_nought_and_nothing_else() {
        assert_eq!([Some("1"), Some(" 1 "), Some("0")].map(high_contrast), [Some(true), Some(true), Some(false)]);
        assert_eq!([None, Some(""), Some("yes"), Some("2")].map(high_contrast), [None; 4]);
    }

    #[test]
    fn the_text_size_of_the_home_screen_is_kept_to_what_it_offers() {
        assert_eq!(text_size(None), 1.0);
        assert_eq!(text_size(Some("1.15")), 1.15);
        assert_eq!(text_size(Some("1.6")), 1.3);
        assert_eq!(text_size(Some("0")), 0.8);
        assert_eq!(text_size(Some("large")), 1.0);
        assert_eq!(text_size(Some("NaN")), 1.0);
    }

    #[test]
    fn options_parse() {
        let args = ["--demo", "--ui", "tv", "--size", "1920x1080", "--as", "android-tv", "--page", "library"];
        let o = Options::from_args(args.map(String::from).into_iter()).unwrap();
        assert!(o.demo);
        assert_eq!(o.shell, Some(Shell::Tv));
        assert_eq!(o.size, Some((1920, 1080)));
        assert_eq!(o.page, Some(2));
        assert!(Options::from_args(["--ui", "watch"].map(String::from).into_iter()).is_err());
        assert!(Options::from_args(["--theme", "pink"].map(String::from).into_iter()).is_err());
        assert!(Options::from_args(["--page", "nowhere"].map(String::from).into_iter()).is_err());
    }

    /// What the system hands over when the person picks "Open with Crumpet Market".
    #[test]
    fn a_torrent_handed_over_is_shown() {
        let magnet = "magnet:?xt=urn:btih:c12fe1c06bba254a9dc9f519b335aa7c1367a88a&dn=Some%20Image";
        let o = Options::from_args([magnet].map(String::from).into_iter()).unwrap();
        assert_eq!(o.search.as_deref(), Some(magnet));
        // A file is named in full, wherever Crumpet Market was started from.
        let o = Options::from_args(["--demo", "Some Image.TORRENT"].map(String::from).into_iter()).unwrap();
        let named = std::path::PathBuf::from(o.search.unwrap());
        assert!(named.is_absolute() && named.ends_with("Some Image.TORRENT"), "{named:?}");
        // Anything else that is no option is still turned away.
        assert!(Options::from_args(["notes.txt"].map(String::from).into_iter()).is_err());
        assert!(Options::from_args(["--x.torrent"].map(String::from).into_iter()).is_err());
        // Flathub's install links and files, handed over by the desktop.
        for handed in
            ["appstream://org.gimp.GIMP", "flatpak+https://dl.flathub.org/repo/appstream/org.gimp.GIMP.flatpakref"]
        {
            let o = Options::from_args([handed].map(String::from).into_iter()).unwrap();
            assert_eq!(o.search.as_deref(), Some(handed));
        }
        let o = Options::from_args(["org.gimp.GIMP.flatpakref"].map(String::from).into_iter()).unwrap();
        let named = o.search.unwrap();
        assert!(
            named.ends_with("org.gimp.GIMP.flatpakref") && std::path::Path::new(&named).is_absolute(),
            "named in full"
        );
    }
}
