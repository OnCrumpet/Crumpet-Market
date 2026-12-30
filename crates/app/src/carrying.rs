//! What an install that Crumpet Fetch carries out (`crumpet_fetch_install::carry`) borrows
//! of this app, and the installs that only Crumpet Market does: a website, a build from the
//! AUR, a torrent, and its own update.

use crate::text::l;
use crate::{App, AppWindow, Store};
use crumpet_fetch::error::Result;
use crumpet_fetch::http::Http;
use crumpet_fetch::library::InstalledApp;
use crumpet_fetch::model::{AppDetails, AppId};
use crumpet_fetch_accounts::gog_keys::Working;
use crumpet_fetch_accounts::{epic_account, store_account};
use crumpet_fetch_install::carry::{Carrier, Progress, Wanted};
use crumpet_fetch_install::install::{self, Action, Dirs, Outcome};
use crumpet_fetch_install::os::Host;
use crumpet_fetch_install::{qbittorrent, said};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// A change to what is on screen, made there.
pub(crate) type OnScreen = Box<dyn FnOnce(AppWindow) + Send>;

pub(crate) struct Carrying {
    pub app: Arc<App>,
    /// Where the person said to save this one.
    pub folder: Option<PathBuf>,
    pub cancel: Arc<AtomicBool>,
    /// Changes what is on screen, from the install's thread.
    pub on_screen: Box<dyn Fn(OnScreen)>,
}

impl Carrier for Carrying {
    fn http(&self) -> Arc<dyn Http> {
        self.app.catalog().http()
    }
    /// The machine the store asks of its system updates: on a TV, a package file's password
    /// is asked for on screen; in the demo and the tests, the machine is made up.
    fn host(&self) -> &dyn Host {
        self.app.host.as_ref()
    }
    fn dirs(&self) -> Dirs {
        self.app.dirs_with(self.folder.clone())
    }
    fn open(&self, what: &Path) -> Result<()> {
        (self.app.opener)(what)
    }
    fn installed(&self, id: &str) -> Option<InstalledApp> {
        self.app.state().installed(id).cloned()
    }
    fn details(&self, id: &AppId) -> Result<AppDetails> {
        self.app.catalog().details(id)
    }
    fn gog_key(&self) -> Result<Working> {
        self.app.gog_key_to_lend()
    }
    fn epic_account(&self) -> Result<Arc<dyn epic_account::Kept>> {
        match self.app.epic.read().unwrap().is_some() {
            true => Ok(self.app.clone()),
            false => Err(said::sign_in_to_epic()),
        }
    }
    fn store_key(&self, address: &str) -> Result<store_account::Loan> {
        self.app.lend_store_key(address)
    }
    fn accepted(&self) -> Vec<String> {
        self.app.accepted_keys()
    }
    fn going(&self) -> bool {
        // (A test's stand-in for Pause pressed while it is going.)
        if self.app.pause_next.swap(false, Ordering::SeqCst) {
            self.app.pausing.store(true, Ordering::SeqCst);
            return false;
        }
        !self.cancel.load(Ordering::SeqCst)
    }
    fn layer_fuse(&self, tool: &Path) -> bool {
        self.app.stage_fuse(tool)
    }
    fn instead(&self, wanted: &Wanted, progress: &mut Progress) -> Option<Result<Outcome>> {
        match wanted.option.plan.action {
            Action::WebApp => self.before_a_website(wanted, progress).err().map(Err),
            Action::BuildFromAur => Some(self.build(wanted, progress)),
            Action::Torrent => self.torrent(wanted),
            _ => self.is_our_own(wanted).err().map(Err),
        }
    }
}

impl Carrying {
    /// For what is put in with nothing shown of how far it is.
    pub fn quietly(app: &Arc<App>) -> Carrying {
        Carrying { app: app.clone(), folder: None, cancel: Default::default(), on_screen: Box::new(|_| {}) }
    }

    /// A website on a TV opens in Crumpet Browser, which is fetched first when it is not
    /// there; and its entry among the device's apps carries the site's own picture, fetched
    /// now if the page has not got it yet.
    fn before_a_website(&self, wanted: &Wanted, progress: &mut Progress) -> Result<()> {
        let asset = &wanted.option.asset;
        if asset.info.as_ref().is_some_and(|info| info.tv) {
            self.app.ensure_browser(progress)?;
        }
        let host = asset.url.trim_start_matches("https://").trim_end_matches('/');
        if let Some(id) = AppId::parse(&format!("web:{host}")) {
            let key = crumpet_fetch::icons::app_key(&id);
            let icons = self.app.dirs.cache.join("icons");
            let _ = crumpet_fetch::icons::fetch_site(self.http().as_ref(), &icons, &key, &id.key);
        }
        Ok(())
    }

    /// Built on the computer the store looks at (a made-up one in tests), through the same
    /// password prompt as the rest, and said in words as it goes: a build has no size to
    /// count down.
    fn build(&self, wanted: &Wanted, progress: &mut Progress) -> Result<Outcome> {
        let name = wanted.option.asset.name.split_whitespace().next().unwrap_or_default();
        let mut stepping = |done: u64, total: Option<u64>| {
            let doing = match done {
                0 => "Fetching the build script…",
                1 => "Checking what the build needs. Your system may ask for your password…",
                2 => "Building it. This can take a while…",
                _ => "Installing it. Your system asks for your password…",
            };
            (self.on_screen)(Box::new(move |ui| ui.global::<Store>().set_install_step(l(doing))));
            progress(done, total)
        };
        install::aur::carry_out(self.host(), self.http().as_ref(), &self.app.dirs, name, &mut stepping)
    }

    /// Fetched by Crumpet Market's own client, or by the person's own qBittorrent where they
    /// chose that; None where the system opens it with whatever it has. Either takes the
    /// torrent file itself, where its checksum is published, once Crumpet Market checked it.
    fn torrent(&self, wanted: &Wanted) -> Option<Result<Outcome>> {
        let (own, theirs) = (self.app.own_torrents(), self.app.qbittorrent());
        if own.is_none() && theirs.is_none() {
            return None;
        }
        let hand_over = || -> Result<Outcome> {
            let (http, asset) = (self.http(), &wanted.option.asset);
            let checked = install::checked_torrent(http.as_ref(), asset, &self.app.dirs)?;
            // Read as it is added: not needed any more after that, nor where that failed.
            let taken = match (&own, &theirs) {
                (Some(client), _) => {
                    let what = checked.as_ref().map_or(asset.url.clone(), |(file, _)| file.display().to_string());
                    client.add(&wanted.id(), &what)
                }
                (None, Some(theirs)) => {
                    let link = checked.as_ref().map_or(&asset.url, |(_, magnet)| magnet);
                    qbittorrent::sign_in(http.as_ref(), theirs).and_then(|theirs| theirs.add(link))
                }
                (None, None) => Ok(()),
            };
            if let Some((file, _)) = &checked {
                let _ = std::fs::remove_file(file);
            }
            taken?;
            let message = match (checked.is_some(), own.is_some()) {
                (true, true) => "Checksum verified. Crumpet Market is downloading it.",
                (false, true) => "Crumpet Market is downloading it.",
                (true, false) => "Checksum verified. qBittorrent has it, and is downloading it.",
                (false, false) => "qBittorrent has it, and is downloading it.",
            };
            Ok(Outcome {
                message: message.to_string(),
                file: None,
                store_managed: false,
                flatpak_app: None,
                package: None,
                source: None,
            })
        };
        Some(hand_over())
    }

    /// Crumpet Market itself: only a file that its own release workflow built, as GitHub's
    /// signed build record says, is put in place. The download is then held to that file's
    /// checksum. Anything else is fine here.
    fn is_our_own(&self, wanted: &Wanted) -> Result<()> {
        #[cfg(target_os = "linux")]
        if self.app.real_device && crate::updates::is_own(self.app.store_app.as_ref(), &wanted.id()) {
            let checksum = install::checkable_digest(&wanted.option.asset);
            crate::provenance::check(self.http().as_ref(), &wanted.app.id.key, checksum, &wanted.version)?;
        }
        #[cfg(not(target_os = "linux"))]
        let _ = wanted;
        Ok(())
    }
}
