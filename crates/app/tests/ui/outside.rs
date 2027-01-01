//! Apps on the device that the store did not install: their updates.

use super::*;
use crumpet_fetch_install::os::FakeHost;

/// The made-up machine of `preset`, kept so the test can read what was run on it.
fn machine(preset: &str, change: impl FnOnce(FakeHost) -> FakeHost) -> Arc<FakeHost> {
    Arc::new(change(crumpet_fetch_install::os::demo_host(&Platform::preset(preset).unwrap())))
}

fn start_there(preset: &str, shell: Shell, host: &Arc<FakeHost>) -> Session {
    let s = start_on(preset, shell, Some(r#"{"settings":{"welcomed":true}}"#), Some(host.clone()));
    looked(&s);
    s
}

/// What is on the device and what is waiting for it have both been looked up. (The
/// real app redraws its lists a moment after the look for updates, on a timer that
/// does not run here.)
fn looked(s: &Session) {
    s.app.scan_installed(&s.ui);
    s.app.check_system(&s.ui, false);
    s.app.refresh(&s.ui);
}

fn also_installed(s: &Session) -> Vec<(String, bool, String)> {
    s.store().get_also_installed().iter().map(|c| (c.id.to_string(), c.has_update, c.summary.to_string())).collect()
}

#[test]
fn an_app_the_system_installed_is_updated_by_itself_from_the_library() {
    // apt has a newer harbor waiting, among the system's other updates.
    let host = machine("linux-x64-debian", |host| host);
    let s = start_there("linux-x64-debian", Shell::Desktop, &host);
    let listed = also_installed(&s);
    assert_eq!(
        listed[0],
        ("apt:harbor".to_string(), true, "5.0.3+ds1-2ubuntu1 → 5.3.1+ds1-1".to_string()),
        "first in the list, with what changes: {listed:?}"
    );

    // Its row has the button; apt is asked for that one package, behind the password.
    s.store().set_page(2);
    s.activate("Update harbor");
    assert_eq!(
        *host.streamed.lock().unwrap(),
        ["pkexec env DEBIAN_FRONTEND=noninteractive apt-get -y -o Dpkg::Options::=--force-confold install --only-upgrade harbor"]
    );
    assert_eq!(s.store().get_toast(), "harbor updated");
    assert!(!s.store().get_details_open(), "the Library stays where it was");
    assert!(also_installed(&s).iter().all(|(_, waiting, _)| !waiting), "and nothing is waiting for it now");
    assert!(!s.has("Update harbor"));
    assert!(s.store().get_system_log().contains("Updating through apt"));
}

#[test]
fn its_page_offers_the_update_and_says_when_it_did_not_go_in() {
    // The password prompt is closed: nothing changes, and that is said.
    let host = machine("linux-x64-debian", |host| FakeHost { install_code: 126, ..host });
    let s = start_there("linux-x64-debian", Shell::Desktop, &host);
    s.app.open(&s.ui, "apt:harbor");
    assert!(s.store().get_outside_update());
    assert_eq!(s.store().get_outside_change(), "5.0.3+ds1-2ubuntu1 → 5.3.1+ds1-1");
    s.click("Manage");
    assert!(s.has("Update available  ·  5.0.3+ds1-2ubuntu1 → 5.3.1+ds1-1"));
    s.click("Update harbor");
    assert_eq!(host.streamed.lock().unwrap().len(), 1);
    let said = s.store().get_toast().to_string();
    assert!(said.starts_with("harbor was not updated.") && said.contains("the password wasn't given"), "{said}");
    assert!(s.store().get_toast_is_error());

    // An app that is not on the device, or has nothing waiting, has no such offer.
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    assert!(!s.store().get_outside_update());
}

#[test]
fn where_packages_only_move_together_the_whole_system_is_offered() {
    // pacman: bringing one package forward alone can break it or what uses it.
    let host = machine("linux-x64-arch", |host| host);
    let s = start_there("linux-x64-arch", Shell::Desktop, &host);
    let harbor = also_installed(&s).into_iter().find(|(id, _, _)| id == "pacman:harbor").unwrap();
    assert_eq!((harbor.1, harbor.2.as_str()), (true, "5.2.0-1 → 5.3.1-1"));
    s.store().set_page(2);
    s.activate("Update harbor");
    assert!(host.streamed.lock().unwrap().is_empty(), "nothing is run before the person agrees");
    assert_eq!(s.store().get_gate_title(), "Update the whole system?");
    assert!(s.store().get_gate_text().contains("harbor is updated together with everything else pacman looks after"));

    // "Later" changes nothing; "Update everything" is the system's own update.
    s.store().invoke_gate_answer(false);
    assert!(host.streamed.lock().unwrap().is_empty());
    s.activate("Update harbor");
    s.store().invoke_gate_answer(true);
    assert!(host.streamed.lock().unwrap()[0].contains("pacman -Syuw --noconfirm"));
    assert!(also_installed(&s).iter().all(|(_, waiting, _)| !waiting));
}

#[test]
fn a_flatpak_from_somewhere_else_is_updated_from_its_page_on_a_tv() {
    let listing = "Looking for updates…\n\n 1.\t   \tio.quillpad.Quillpad\tstable\tu\tflathub\t< 2.1 MB\n\nProceed with these changes to the user installation? [Y/n]: n\n";
    let host = machine("linux-tv", |host| host.program("flatpak").command("flatpak update --user", 1, listing));
    let s = start_on("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true}}"#), Some(host.clone()));
    let flatpak = s.dirs.flatpak_roots[0].join("app/io.quillpad.Quillpad/current/active/export/share/applications");
    std::fs::create_dir_all(&flatpak).unwrap();
    std::fs::write(flatpak.join("io.quillpad.Quillpad.desktop"), "[Desktop Entry]\nName=Quillpad\n").unwrap();
    looked(&s);

    // The Library's row of updates has it, whoever installed it.
    let rows: Vec<(String, Vec<String>)> = s
        .store()
        .get_tv_library_rows()
        .iter()
        .map(|row| (row.title.to_string(), row.apps.iter().map(|c| c.name.to_string()).collect()))
        .collect();
    let waiting = rows.iter().find(|(title, _)| title == "Updates available").expect("a row of updates");
    assert!(waiting.1.contains(&"Quillpad".to_string()), "{rows:?}");
    let also = rows.iter().find(|(title, _)| title == "Installed").map(|(_, apps)| apps.clone());
    assert!(!also.unwrap_or_default().contains(&"Quillpad".to_string()), "and is listed once");

    // On its page the first button is Update, and Flatpak is asked for that app alone.
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    assert!(s.store().get_outside_update());
    assert!(s.has("Update"), "the main button");
    s.press(Key::Return);
    assert_eq!(*host.streamed.lock().unwrap(), ["flatpak update -y --noninteractive io.quillpad.Quillpad"]);
    assert_eq!(s.store().get_toast(), "Quillpad updated");
    assert!(!s.store().get_outside_update(), "the page no longer offers it");
}

#[test]
fn an_app_in_the_store_s_own_library_is_not_updated_this_way() {
    // The store installed harbor itself: its own look for updates is what counts.
    let host = machine("linux-x64-debian", |host| host);
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"apt:harbor","name":"harbor","version":"5.0.3+ds1-2ubuntu1"}]}"#;
    let s = start_on("linux-x64-debian", Shell::Desktop, Some(seed), Some(host.clone()));
    looked(&s);
    assert!(also_installed(&s).iter().all(|(id, _, _)| id != "apt:harbor"));
    s.app.open(&s.ui, "apt:harbor");
    assert!(!s.store().get_outside_update());
}

#[test]
fn a_tv_offers_to_update_everything_when_the_updates_are_not_the_store_s_own() {
    // Two Flatpaks from somewhere else and a system package have updates, and the store's library is empty.
    let listing = "Looking for updates…\n\n 1.\t   \tio.quillpad.Quillpad\tstable\tu\tflathub\t< 2.1 MB\n 2.\t   \torg.tidepool.Tide\tstable\tu\tflathub\t< 9.0 MB\n\nProceed with these changes to the user installation? [Y/n]: n\n";
    let host = machine("linux-tv", |host| host.program("flatpak").command("flatpak update --user", 1, listing));
    let s = start_on("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true}}"#), Some(host.clone()));
    for (id, name) in [("io.quillpad.Quillpad", "Quillpad"), ("org.tidepool.Tide", "Tide")] {
        let entries = s.dirs.flatpak_roots[0].join(format!("app/{id}/current/active/export/share/applications"));
        std::fs::create_dir_all(&entries).unwrap();
        std::fs::write(entries.join(format!("{id}.desktop")), format!("[Desktop Entry]\nName={name}\n")).unwrap();
    }
    looked(&s);
    assert_eq!(s.store().get_updates_count(), 0, "none of them is the store's own");
    let row: Vec<String> = s
        .store()
        .get_tv_library_rows()
        .iter()
        .filter(|row| row.title == "Updates available")
        .flat_map(|row| row.apps.iter().map(|c| c.name.to_string()).collect::<Vec<_>>())
        .collect();
    assert_eq!(row, ["Quillpad", "Tide", "harbor"], "the system's own package manager has one too");
    assert_eq!(s.store().get_updates_waiting(), 3);

    // The Library says how many, and has the button though the store installed nothing.
    s.store().set_page(2);
    assert!(s.has("Library  ·  3 updates"));
    assert!(s.has("Update all"));
    s.click("Update all");
    let ran = host.streamed.lock().unwrap().clone();
    assert!(ran.iter().any(|command| command.starts_with("flatpak update")), "Flatpak is asked: {ran:?}");
    assert_eq!(s.store().get_updates_waiting(), 0, "and nothing is waiting afterwards");
    assert!(!s.has("Update all"));
}

#[test]
fn a_desktop_and_a_phone_offer_to_update_everything_too() {
    // Two Flatpaks from somewhere else and a system package have updates, and the
    // store's library is empty.
    let listing = "Looking for updates…\n\n 1.\t   \tio.quillpad.Quillpad\tstable\tu\tflathub\t< 2.1 MB\n 2.\t   \torg.tidepool.Tide\tstable\tu\tflathub\t< 9.0 MB\n\nProceed with these changes to the user installation? [Y/n]: n\n";
    for shell in [Shell::Desktop, Shell::Mobile] {
        let host =
            machine("linux-x64-debian", |host| host.program("flatpak").command("flatpak update --user", 1, listing));
        let s = start_on("linux-x64-debian", shell, Some(r#"{"settings":{"welcomed":true}}"#), Some(host.clone()));
        for (id, name) in [("io.quillpad.Quillpad", "Quillpad"), ("org.tidepool.Tide", "Tide")] {
            let entries = s.dirs.flatpak_roots[0].join(format!("app/{id}/current/active/export/share/applications"));
            std::fs::create_dir_all(&entries).unwrap();
            std::fs::write(entries.join(format!("{id}.desktop")), format!("[Desktop Entry]\nName={name}\n")).unwrap();
        }
        looked(&s);
        s.store().set_page(2);
        assert!(s.has("3 updates available"), "counted whoever installed them");
        s.click("Update all");
        let ran = host.streamed.lock().unwrap().clone();
        assert!(ran.iter().any(|command| command.starts_with("flatpak update")), "Flatpak is asked: {ran:?}");
        assert!(ran.iter().any(|command| command.contains("apt-get")), "and so is apt: {ran:?}");
        assert_eq!(s.store().get_updates_waiting(), 0, "and nothing is waiting afterwards");
        assert!(!s.has("Update all"));
    }
}

#[test]
fn the_page_of_an_app_installed_another_way_opens_it() {
    // Kestrel is here as a Flatpak. Its page from GitHub says so on its tile, and
    // offers to open what is installed, not to install it a second time.
    let host = machine("linux-x64-debian", |host| host);
    let s = start_on("linux-x64-debian", Shell::Desktop, Some(r#"{"settings":{"welcomed":true}}"#), Some(host));
    let entries = s.dirs.flatpak_roots[0].join("app/sh.kestrel.Kestrel/current/active/export/share/applications");
    std::fs::create_dir_all(&entries).unwrap();
    std::fs::write(entries.join("sh.kestrel.Kestrel.desktop"), "[Desktop Entry]\nName=Kestrel\n").unwrap();
    looked(&s);
    // On the home page its card is the copy that is here, not the project's.
    let cards: Vec<String> = s
        .store()
        .get_sections()
        .iter()
        .flat_map(|row| row.apps.iter().map(|c| c.id.to_string()).collect::<Vec<_>>())
        .collect();
    assert!(cards.iter().any(|id| id == "flathub:sh.kestrel.Kestrel"), "{cards:?}");
    assert!(!cards.iter().any(|id| id == "github:kestrel-sh/kestrel"), "{cards:?}");
    s.app.open(&s.ui, "github:kestrel-sh/kestrel");
    assert!(s.store().get_can_open());
    s.click("Open");
    let ran = s.web_opened.lock().unwrap().clone();
    assert!(ran.iter().any(|(_, args)| args == "run sh.kestrel.Kestrel"), "{ran:?}");

    // An app that is not here in any form is still offered to install.
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    assert!(!s.store().get_can_open());
}

#[test]
fn the_library_is_one_list_and_shows_a_system_update_going() {
    let host = machine("linux-x64-debian", |host| host);
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:kestrel-sh/kestrel","name":"Kestrel","version":"1.0.0"}]}"#;
    let s = start_on("linux-x64-debian", Shell::Desktop, Some(seed), Some(host));
    looked(&s);
    s.store().set_page(2);
    // The store's own app and what apt installed are rows of the one list, the app
    // with an update waiting first.
    let rows: Vec<(String, bool)> =
        s.store().get_everything().iter().map(|row| (row.card.id.to_string(), row.outside)).collect();
    assert_eq!(rows[0], ("apt:harbor".to_string(), true), "{rows:?}");
    assert!(rows.contains(&("github:kestrel-sh/kestrel".to_string(), false)), "{rows:?}");
    assert!(s.has("Kestrel") && s.has("harbor") && !s.has("Also installed here"));

    // While the system's tools are at work, how far they have got is on this page.
    s.store().set_system_state(4);
    s.store().set_system_progress(0.4);
    s.store().set_system_step("harbor".into());
    assert!(s.has("40%  ·  harbor"));
}

/// An Arch machine with one package from the AUR on it, which builds whatever it is
/// asked to: every command a build runs is answered, and the ones that change the
/// machine are kept, in order.
pub(crate) struct ArchBox {
    inner: FakeHost,
    /// What `pacman -Qm` says: the AUR's packages here, and their versions.
    foreign: Mutex<String>,
    changed: Mutex<Vec<String>>,
    /// The package whose build stops.
    broken: &'static str,
    /// What the person told pacman to leave as it is.
    held: &'static str,
    /// What the person does while a command is running (the command is given).
    meanwhile: Mutex<Option<Meanwhile>>,
}

type Meanwhile = Box<dyn FnMut(&str) + Send>;

/// An Arch with these packages from the AUR on it.
fn arch_box(foreign: &str, broken: &'static str) -> Arc<ArchBox> {
    arch_box_holding(foreign, broken, "")
}

fn arch_box_holding(foreign: &str, broken: &'static str, held: &'static str) -> Arc<ArchBox> {
    Arc::new(ArchBox {
        inner: crumpet_fetch_install::os::demo_host(&Platform::preset("linux-x64-arch").unwrap()),
        foreign: Mutex::new(foreign.to_string()),
        changed: Mutex::default(),
        broken,
        held,
        meanwhile: Mutex::default(),
    })
}

/// The package a build's folder is for.
fn package_in(folder: &str) -> String {
    ["lumen-bin", "lumen-git", "kestrel-git"]
        .into_iter()
        .find(|name| folder.contains(name))
        .unwrap_or("lumen-bin")
        .to_string()
}

impl crumpet_fetch_install::os::Host for ArchBox {
    fn is_this_computer(&self) -> bool {
        self.inner.is_this_computer()
    }
    fn link(&self, path: &str) -> Option<String> {
        self.inner.link(path)
    }
    fn ask_to_close(&self, pid: u32) {
        self.inner.ask_to_close(pid)
    }
    fn read(&self, path: &str) -> Option<String> {
        self.inner.read(path)
    }
    fn exists(&self, path: &str) -> bool {
        self.inner.exists(path)
    }
    fn modified(&self, path: &str) -> Option<u64> {
        self.inner.modified(path)
    }
    fn env(&self, name: &str) -> Option<String> {
        self.inner.env(name)
    }
    fn has(&self, program: &str) -> bool {
        self.inner.has(program)
    }
    fn run(&self, program: &str, args: &[&str]) -> crumpet_fetch::Result<crumpet_fetch_install::os::Output> {
        let said =
            |code: i32, stdout: String| Ok(crumpet_fetch_install::os::Output { code, stdout, stderr: String::new() });
        match (program, args) {
            ("pacman", ["-Qm"]) => said(0, self.foreign.lock().unwrap().clone()),
            // "lumen-bin" and "lumen-git" are two packages of one app: one or the other.
            ("env", ["LC_ALL=C", "pacman", what @ ("-Qi" | "-Qip"), rest @ ..]) => {
                let names: Vec<String> = match rest {
                    [_, name] if *what == "-Qi" => vec![name.to_string()],
                    [_, file] => vec![package_in(file)],
                    _ => {
                        self.foreign.lock().unwrap().lines().filter_map(|l| Some(l.split_once(' ')?.0.into())).collect()
                    }
                };
                let told = |name: &String| {
                    let other = if name == "lumen-bin" { "lumen" } else { "None" };
                    format!("Name            : {name}\nURL             : https://github.com/lumen-labs/lumen\nProvides        : lumen\nDepends On      : None\nRequired By     : None\nConflicts With  : {other}\n\n")
                };
                said(0, names.iter().map(told).collect())
            }
            ("pacman-conf", ["IgnorePkg"]) => said(0, self.held.to_string()),
            ("pacman-conf", _) => said(0, String::new()),
            ("pacman", ["-Qq"]) => said(
                0,
                self.foreign
                    .lock()
                    .unwrap()
                    .lines()
                    .filter_map(|l| Some(format!("{}\n", l.split_once(' ')?.0)))
                    .collect(),
            ),
            // Nothing is missing for the build.
            ("pacman", ["-T", ..]) => said(0, String::new()),
            // The old one is older than anything; what was just built is the newest.
            ("vercmp", [have, _]) => said(0, if have.starts_with("0.") { "-1" } else { "1" }.to_string()),
            ("tar", _) => said(0, String::new()),
            ("env", [.., "--packagelist"]) => {
                said(0, format!("{}/{}-9.9-1-x86_64.pkg.tar.zst\n", args[1], package_in(args[1])))
            }
            _ => self.inner.run(program, args),
        }
    }
    fn stream(&self, program: &str, args: &[&str], line: &mut dyn FnMut(&str)) -> crumpet_fetch::Result<i32> {
        let whole = std::iter::once(program).chain(args.iter().copied()).collect::<Vec<_>>().join(" ");
        line("==> Making package: lumen-bin");
        if let Some(does) = self.meanwhile.lock().unwrap().as_mut() {
            does(&whole);
        }
        if !self.broken.is_empty() && whole.contains(self.broken) && whole.contains("makepkg") {
            self.changed.lock().unwrap().push(whole);
            return Ok(4);
        }
        // Once pacman has installed what was built, that is the version here.
        if whole.contains("pacman -U") {
            let mut foreign = self.foreign.lock().unwrap();
            if whole.contains(" --ask 4 ") {
                *foreign = foreign.replace("lumen-git ", "lumen-bin ");
            }
            let updated = |line: &str| match line.split_once(' ') {
                Some((name, _)) if whole.contains(&format!("/{name}-9.9-1")) => format!("{name} 9.9-1\n"),
                _ => format!("{line}\n"),
            };
            *foreign = foreign.lines().map(updated).collect();
        }
        self.changed.lock().unwrap().push(whole);
        Ok(0)
    }
}

#[test]
fn a_package_from_the_aur_is_updated_from_the_library_with_no_terminal() {
    let host = arch_box("lumen-bin 0.1.0-1\n", "");
    let s = start_on("linux-x64-arch", Shell::Desktop, Some(r#"{"settings":{"welcomed":true}}"#), Some(host.clone()));
    looked(&s);
    // It is in the Library with the others, and says an update is waiting.
    let listed = also_installed(&s);
    let (id, waiting, change) = listed.iter().find(|(id, _, _)| id == "aur:lumen-bin").expect("in the Library").clone();
    assert!(waiting && change.starts_with("0.1.0-1 → "), "{change}");
    let before = s.store().get_updates_waiting();

    // Its page says it is installed, and how it would be built.
    s.app.open(&s.ui, &id);
    assert_eq!(s.store().get_installed_version(), "0.1.0-1");
    assert!(s.store().get_outside_update() && s.store().get_can_uninstall());
    let option = s.store().get_options().row_data(0).unwrap();
    assert_eq!(
        (option.verb.as_str(), option.command.as_str()),
        ("Build and install", "git clone https://aur.archlinux.org/lumen-bin.git && cd lumen-bin && makepkg -si")
    );
    s.click("Back");

    // Update, from the Library: Crumpet Market builds it itself and installs what it built.
    s.store().invoke_update_app(id.as_str().into());
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    assert_eq!(s.store().get_install_message(), "Built and installed.");
    let changed = host.changed.lock().unwrap().clone();
    assert_eq!(changed.len(), 2, "{changed:?}");
    assert!(changed[0].starts_with("env -C ") && changed[0].ends_with(" makepkg -f --noconfirm"), "{changed:?}");
    assert!(!changed[0].contains("elevate"), "the build is never run as administrator");
    assert!(
        changed[1].contains(" pacman -U --noconfirm ") && changed[1].ends_with("lumen-bin-9.9-1-x86_64.pkg.tar.zst")
    );
    assert!(s.opened.lock().unwrap().is_empty(), "no terminal and nothing else was opened");
    // What the build said is in the install's log.
    assert!(s.store().get_install_log().contains("==> Making package: lumen-bin"));

    // Nothing is waiting for it any more, and the store keeps no second record of it.
    s.app.refresh(&s.ui);
    assert_eq!(s.store().get_updates_waiting(), before - 1);
    assert_eq!(s.store().get_installed_version(), "9.9-1");
    assert!(!s.store().get_outside_update());
    assert!(s.saved().shared.library.is_empty());
}

/// Another package of an app that is here from the AUR takes the place of the one that is:
/// said before it is done, and the one that went is not built again by an update that was
/// waiting for it.
#[test]
fn another_of_an_apps_packages_takes_the_place_of_the_one_here() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = arch_box("lumen-git 0.1.0-1\n", "");
        let s = start_on("linux-x64-arch", shell, WELCOMED, Some(host.clone()));
        looked(&s);
        s.app.search(&s.ui, "lumen");
        assert_eq!(s.store().get_results().row_count(), 1, "one app");
        s.app.open(&s.ui, "aur:lumen-git");
        let steps = |s: &Session| -> Vec<String> {
            s.store().get_options().row_data(0).unwrap().steps.iter().map(|step| step.to_string()).collect()
        };
        let says = "It replaces lumen-git, another package of this app".to_string();
        assert!(!steps(&s).contains(&says) && !s.has(&says), "it is this one");
        // (The page opens on the one that is here; the other is a press away.)
        s.app.open(&s.ui, "aur:lumen-bin");
        assert_eq!(s.store().get_app().id, "aur:lumen-git");
        s.app.switch_source(&s.ui, "aur:lumen-bin");
        assert_eq!(s.store().get_app().id, "aur:lumen-bin");
        assert!(steps(&s).contains(&says), "{:?}", steps(&s));
        assert!(s.has(&says), "{shell:?}: and it is said where Install is pressed");
        // An update of the other is put in line while it is being installed.
        let (app, weak) = (s.app.clone(), s.ui.as_weak());
        *host.meanwhile.lock().unwrap() = Some(Box::new(move |ran| {
            if ran.contains("pacman -U") {
                app.build_in_turn(&weak.unwrap(), vec!["aur:lumen-git".into()]);
            }
        }));
        s.store().invoke_install(0);
        assert_eq!(s.store().get_install_message(), "Built and installed, in place of lumen-git.");
        assert!(s.store().get_makes_way().is_empty(), "nothing is left to say");
        assert_eq!(*host.foreign.lock().unwrap(), "lumen-bin 9.9-1\n");
        let changed = host.changed.lock().unwrap().clone();
        assert!(changed.iter().any(|ran| ran.contains("pacman -U --noconfirm --ask 4 -- ")), "{changed:?}");
        assert!(!changed.iter().any(|ran| ran.contains("makepkg") && ran.contains("lumen-git")), "{changed:?}");
    }
}

/// One that the person told pacman to keep is not said to be replaced, and is not. Nor does
/// an update that was waiting for a package that has gone meanwhile bring it back in the
/// place of the one that is here now.
#[test]
fn a_package_that_is_held_stays_and_an_update_takes_no_place() {
    let says = |s: &Session, begins: &str| {
        let steps = s.store().get_options().row_data(0).unwrap().steps;
        steps.iter().any(|step| step.starts_with(begins))
    };
    let host = arch_box_holding("lumen-git 0.1.0-1\n", "", "lumen-git\n");
    let s = start_on("linux-x64-arch", Shell::Desktop, WELCOMED, Some(host.clone()));
    looked(&s);
    s.app.search(&s.ui, "lumen");
    s.app.switch_source(&s.ui, "aur:lumen-bin");
    assert!(says(&s, "Remove lumen-git first") && !says(&s, "It replaces"));
    s.store().invoke_install(0);
    assert!(!host.changed.lock().unwrap().iter().any(|ran| ran.contains("--ask")));

    // Both are here, and it is only the new version of one that cannot be with the other.
    let host = arch_box("lumen-bin 0.1.0-1\nlumen-git 0.1.0-1\n", "");
    let s = start_on("linux-x64-arch", Shell::Desktop, WELCOMED, Some(host.clone()));
    looked(&s);
    s.app.search(&s.ui, "lumen");
    s.app.build_in_turn(&s.ui, vec!["aur:lumen-bin".into()]);
    let changed = host.changed.lock().unwrap().clone();
    assert!(changed.iter().any(|ran| ran.contains("pacman -U")), "{changed:?}");
    assert!(!changed.iter().any(|ran| ran.contains("--ask")), "{changed:?}");
}

/// An update waits behind another download, and the person puts another of the app's
/// packages in its place meanwhile: when its turn comes, it does not take that one's.
#[test]
fn an_update_that_waited_does_not_take_the_place_of_what_was_chosen_since() {
    let host = arch_box("lumen-git 0.1.0-1\n", "");
    let s = start_on("linux-x64-arch", Shell::Desktop, WELCOMED, Some(host.clone()));
    looked(&s);
    s.app.search(&s.ui, "lumen");
    s.app.open(&s.ui, "aur:lumen-git");
    s.app.hold_download(&s.ui, Some(("github:tidewave/tidewave".into(), "Tidewave".into())));
    s.store().invoke_install(0);
    assert!(host.changed.lock().unwrap().is_empty(), "it waits");
    *host.foreign.lock().unwrap() = "lumen-bin 9.9-1\n".into();
    s.app.scan_installed(&s.ui);
    s.app.hold_download(&s.ui, None);
    // (Not even built: it is refused first, and the page says why.)
    assert!(host.changed.lock().unwrap().is_empty(), "{:?}", host.changed.lock().unwrap());
    assert_eq!(*host.foreign.lock().unwrap(), "lumen-bin 9.9-1\n");
    let said = s.store().get_install_problem().summary;
    assert!(said.contains("lumen-git would replace lumen-bin"), "{said}");
}

/// An update that stood in the line is no choice of the person's: where another of the app's
/// packages has come in its place since, it does not take that one's, and its page says why.
#[test]
fn an_update_in_the_line_takes_no_other_packages_place() {
    let host = arch_box("lumen-git 0.1.0-1\n", "");
    let s = start_on("linux-x64-arch", Shell::Desktop, WELCOMED, Some(host.clone()));
    looked(&s);
    *host.foreign.lock().unwrap() = "lumen-bin 9.9-1\n".into();
    s.app.build_in_turn(&s.ui, vec!["aur:lumen-git".into()]);
    assert_eq!(s.store().get_app().id, "aur:lumen-git", "its turn came");
    let changed = host.changed.lock().unwrap().clone();
    assert!(!changed.iter().any(|ran| ran.contains("pacman -U")), "{changed:?}");
    assert_eq!(*host.foreign.lock().unwrap(), "lumen-bin 9.9-1\n");
    let said = s.store().get_install_problem().summary;
    assert!(said.contains("lumen-git would replace lumen-bin"), "{said}");
}

/// Two packages of one app are here: each has its own page, whichever is asked for.
#[test]
fn each_of_two_packages_of_one_app_that_are_here_opens_as_itself() {
    let host = arch_box("lumen-bin 0.1.0-1\nlumen-git 0.1.0-1\n", "");
    let s = start_on("linux-x64-arch", Shell::Desktop, WELCOMED, Some(host));
    looked(&s);
    s.app.search(&s.ui, "lumen");
    for id in ["aur:lumen-bin", "aur:lumen-git"] {
        assert_eq!(s.app.lead_of(id), id);
    }
}

const WELCOMED: Option<&str> = Some(r#"{"settings":{"welcomed":true}}"#);

/// One of several updates from the AUR does not build: the others go in all the same,
/// and nothing goes on counting as under way.
/// Its page is read again as it goes, before the computer has been looked through: what was
/// known of it from before must not bring it back there.
#[test]
#[cfg(target_os = "linux")]
fn a_package_from_the_aur_that_was_removed_is_not_called_installed_again() {
    let host = arch_box("lumen-bin 0.1.0-1\n", "");
    let s = start_on("linux-x64-arch+android", Shell::Desktop, WELCOMED, Some(host.clone()));
    looked(&s);
    s.app.open(&s.ui, "aur:lumen-bin");
    assert_eq!(s.store().get_installed_version(), "0.1.0-1");
    host.foreign.lock().unwrap().clear();
    s.app.remove_from_library(&s.ui, "aur:lumen-bin");
    assert!(s.store().get_toast().ends_with(" uninstalled"), "{}", s.store().get_toast());
    assert_eq!(s.store().get_installed_version(), "");
    assert!(!s.store().get_can_uninstall());
}

#[test]
fn an_update_from_the_aur_that_fails_does_not_hold_up_the_ones_behind_it() {
    let host = arch_box("kestrel-git 0.1.0-1\nlumen-bin 0.1.0-1\n", "kestrel-git");
    let s = start_on("linux-x64-arch", Shell::Desktop, WELCOMED, Some(host.clone()));
    looked(&s);
    // (The demo's AUR answers about one package at a time, so these are put in line here.)
    s.app.build_in_turn(&s.ui, vec!["aur:kestrel-git".into(), "aur:lumen-bin".into()]);
    let changed = host.changed.lock().unwrap().clone();
    assert!(changed.iter().any(|ran| ran.contains("makepkg") && ran.contains("kestrel-git")), "{changed:?}");
    assert!(changed.iter().any(|ran| ran.contains("pacman -U") && ran.contains("lumen-bin")), "{changed:?}");
    assert_eq!(*host.foreign.lock().unwrap(), "kestrel-git 0.1.0-1\nlumen-bin 9.9-1\n");
    // Why the first stopped is on its own page.
    s.app.open(&s.ui, "aur:kestrel-git");
    assert_eq!(s.store().get_install_state(), 3);
    assert!(!s.store().get_install_problem().summary.is_empty());
    // Nothing is left going: closing the window has nothing to wait for.
    assert!(!s.awake.lock().unwrap().last().copied().unwrap_or(false), "the device may sleep again");
}

/// Its page is shut, and another opened, while it is installed: when it is done nothing
/// is said to be under way any more, and the next install goes ahead.
#[test]
fn an_install_whose_page_was_shut_leaves_nothing_under_way() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = arch_box("lumen-bin 0.1.0-1\n", "");
        let s = start_on("linux-x64-arch", shell, WELCOMED, Some(host.clone()));
        looked(&s);
        s.app.open(&s.ui, "aur:lumen-bin");
        let weak = s.ui.as_weak();
        *host.meanwhile.lock().unwrap() = Some(Box::new(move |_| {
            weak.unwrap().global::<Store>().invoke_close_details();
        }));
        s.store().invoke_install(0);
        assert_eq!(*host.foreign.lock().unwrap(), "lumen-bin 9.9-1\n", "{shell:?}: it went in");
        assert!(!s.store().get_details_open());
        assert_eq!(s.store().get_install_state(), 0, "{shell:?}: and nothing is under way");
        assert!(!s.awake.lock().unwrap().last().copied().unwrap_or(false), "{shell:?}");
        *host.meanwhile.lock().unwrap() = None;
        s.app.open(&s.ui, "github:tidewave/tidewave");
        s.store().invoke_install(0);
        assert_eq!(s.store().get_install_state(), 2, "{shell:?}: {}", s.store().get_install_message());
    }
}

/// While the package manager is at work neither Pause nor Stop does anything, and both
/// say so.
#[test]
#[cfg(unix)]
fn pause_says_why_it_waits_for_the_package_manager() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.open(&s.ui, "pacman:swiftkernel");
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    // (Under test it is over at once: as it was while it went on.)
    s.app.hold_download(&s.ui, Some(("pacman:swiftkernel".into(), "Swiftkernel".into())));
    for stop in [false, true] {
        s.store().set_toast("".into());
        // (A press in the first second is one meant for Install.)
        std::thread::sleep(std::time::Duration::from_millis(1100));
        match stop {
            false => s.store().invoke_pause_install(),
            true => s.store().invoke_cancel_install(),
        }
        assert!(s.store().get_toast().starts_with("It will finish first:"), "{stop}: {}", s.store().get_toast());
    }
}

/// A Mac app that says itself where its newer versions are: `version`, the maker's `build`.
fn mac_app(s: &Session, name: &str, bundle: &str, version: &str, build: u32) {
    mac_app_with(s, name, bundle, version, build, "mac.xml");
}

/// The same, whose newest versions are in this list of its maker's.
fn mac_app_with(s: &Session, name: &str, bundle: &str, version: &str, build: u32, list: &str) {
    let contents = s.dirs.applications.join(format!("{name}.app/Contents"));
    std::fs::create_dir_all(&contents).unwrap();
    let plist = format!(
        "<plist><dict><key>CFBundleIdentifier</key><string>{bundle}</string>\
        <key>CFBundleVersion</key><string>{build}</string>\
        <key>CFBundleShortVersionString</key><string>{version}</string>\
        <key>SUFeedURL</key><string>https://larkspur.example/{list}</string>\
        <key>SUPublicEDKey</key><string>AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=</string></dict></plist>"
    );
    std::fs::write(contents.join("Info.plist"), plist).unwrap();
}

#[test]
fn a_mac_app_that_says_where_its_newest_is_can_be_updated_from_the_library() {
    // One of them is in the library already, as it was installed from GitHub: it is not
    // there a second time. The other's website is there too, which is not the app.
    let seed = r#"{"settings":{"welcomed":true,"auto_update":true},"library":[
        {"id":"github:lumen-labs/lumen","name":"Lumen","version":"9.9.9","installed_at":1},
        {"id":"web:larkspur.example","name":"Larkspur","version":"web","installed_at":1}]}"#;
    let s = start_with("macos-arm64", Shell::Desktop, Some(seed));
    mac_app(&s, "Larkspur", "example.larkspur.mac", "4.1.0", 41);
    mac_app(&s, "Lumen", "example.lumen.mac", "4.1.0", 41);
    s.app.scan_installed(&s.ui);
    let here =
        |waiting: bool, version: &str| vec![("sparkle:example.larkspur.mac".to_string(), waiting, version.to_string())];
    assert_eq!(also_installed(&s), here(false, ""), "until it was looked for");
    s.app.check_updates(&s.ui, true);
    assert_eq!(also_installed(&s), here(true, "4.2.0"));
    assert_eq!(s.store().get_toast(), "1 update available");
    assert_eq!((s.store().get_updates_count(), s.store().get_all_waiting()), (1, 1), "and the first page says so");
    assert_eq!(s.store().get_updates_names(), "Larkspur");
    s.store().set_page(2);
    assert!(s.has("Update Larkspur"));
    // Nobody asked: it stays, its own updater may be about to.
    s.app.update_unattended(&s.ui);
    assert_eq!(s.store().get_toast(), "1 update available");
    // Asked to, Crumpet Market sets about it. (No test's device is a Mac it could be put on.)
    s.store().invoke_update_all();
    let said = s.store().get_toast().to_string();
    assert!(said.contains("Larkspur") && s.store().get_updating_id().is_empty(), "{said}");
    // (Neither gone, nor without a file.)
    assert!(!said.contains("no longer"), "{said}");
}

/// Larkspur on a made-up Mac, looked at and found to be behind.
fn a_mac_behind(version: &str, build: u32) -> Session {
    let s = start_with("macos-arm64", Shell::Desktop, Some(r#"{"settings":{"welcomed":true}}"#));
    mac_app(&s, "Larkspur", "example.larkspur.mac", version, build);
    s.app.scan_installed(&s.ui);
    s.app.check_updates(&s.ui, true);
    assert_eq!(s.store().get_updates_count(), 1);
    s
}

#[test]
fn a_mac_app_that_brought_itself_up_to_date_is_not_offered_again() {
    let s = a_mac_behind("4.1.0", 41);
    mac_app(&s, "Larkspur", "example.larkspur.mac", "4.2.0", 42);
    s.store().invoke_update_all();
    assert_eq!(s.store().get_toast(), "Larkspur already has the newest version");
    assert_eq!((s.store().get_updates_count(), s.store().get_all_waiting()), (0, 0));
    assert_eq!(also_installed(&s), vec![("sparkle:example.larkspur.mac".to_string(), false, String::new())]);
    // Its page says so too, and opens it.
    s.store().invoke_open("sparkle:example.larkspur.mac".into());
    assert_eq!(s.store().get_unavailable(), "You have the newest version.");
    assert!(s.store().get_has_newest() && s.store().get_can_open());
    s.store().invoke_launch();
    let app = s.dirs.applications.join("Larkspur.app");
    assert_eq!(*s.opened.lock().unwrap(), [app], "a Mac app is a folder, which the system opens");
}

/// Its maker has a still newer version, which this Mac is not new enough for.
#[test]
fn a_mac_app_with_the_newest_version_for_this_mac_is_not_offered_it_again() {
    let s = start_with("macos-arm64", Shell::Desktop, Some(r#"{"settings":{"welcomed":true}}"#));
    mac_app_with(&s, "Larkspur", "example.larkspur.mac", "4.1.0", 41, "mac-newer.xml");
    s.app.scan_installed(&s.ui);
    s.app.check_updates(&s.ui, true);
    assert_eq!(s.store().get_updates_count(), 1);
    mac_app_with(&s, "Larkspur", "example.larkspur.mac", "4.2.0", 42, "mac-newer.xml");
    s.store().invoke_update_all();
    let said = s.store().get_toast().to_string();
    assert!(said.starts_with("Couldn't update Larkspur: None of "), "{said}");
    assert_eq!((s.store().get_updates_count(), s.store().get_all_waiting()), (0, 0));
    assert_eq!(also_installed(&s), vec![("sparkle:example.larkspur.mac".to_string(), false, String::new())]);
}

#[test]
fn a_mac_app_taken_off_meanwhile_is_said_to_be_gone() {
    let s = a_mac_behind("4.1.0", 41);
    std::fs::remove_dir_all(s.dirs.applications.join("Larkspur.app")).unwrap();
    s.store().invoke_update_all();
    assert_eq!(s.store().get_toast(), "Larkspur is no longer on this device.");
    assert_eq!((s.store().get_updates_count(), also_installed(&s)), (0, vec![]));
}

/// Its maker says that whoever has a version as old as this one is to choose: it may need a
/// new licence, and the old one goes. It is asked, whichever button was pressed.
#[test]
fn a_mac_version_to_be_chosen_is_not_put_in_by_update_all() {
    let s = a_mac_behind("3.9.0", 39);
    s.store().invoke_update_all();
    assert!(s.store().get_details_open());
    assert_eq!(s.store().get_app().id, "sparkle:example.larkspur.mac");
    let asks = || (s.store().get_gate(), s.store().get_gate_title().to_string());
    assert_eq!(asks(), (1, "Replace Larkspur with its new version?".to_string()));
    s.store().invoke_gate_answer(false);
    assert_eq!((s.store().get_gate(), s.store().get_updates_count()), (0, 1), "and it waits");
    assert_eq!(s.store().get_install_state(), 0);
    // The same from its own page.
    s.store().invoke_install(0);
    assert_eq!(asks().0, 1);
    s.store().invoke_gate_answer(true);
    // (Then it is set about. No test's device is a Mac it could be put on.)
    assert_eq!((s.store().get_gate(), s.store().get_install_state()), (0, 3));
}
