//! The person's Epic Games library: showing it, and lending the sign-in to an install or a
//! start. (Signing in, and keeping it up to date: see `signing_in`.)
//!
//! What speaks to Epic is Legendary, a program of its own that Crumpet Fetch fetches and
//! runs (`crumpet_fetch_install::legendary`). The session stays in the keyring; here is
//! only the account's name and what it owns.
//!
//! [Tried with a real account on Arch: signing in, the list, one small game, signing out.
//! Not with one on Windows, macOS or a TV.]

use crate::{App, AppCard};
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use crumpet_fetch_accounts::epic_account::{self, Kept};

/// The keyring, as Fetch is lent it.
impl Kept for App {
    fn session(&self) -> crumpet_fetch::Result<Option<String>> {
        self.keeper.session()
    }
    fn sign_outs(&self) -> u32 {
        Kept::sign_outs(&self.keeper)
    }
    fn keep(&self, session: &str, sign_outs: u32) -> crumpet_fetch::Result<()> {
        self.keeper.keep(session, sign_outs)
    }
}

impl App {
    /// Tell the catalog which games the person owns, so that it offers to install them.
    pub(crate) fn share_epic_library(&self) {
        let owned = self.epic.read().unwrap().as_ref().map(|account| account.owned.clone()).unwrap_or_default();
        self.catalog().set_epic_owned(owned);
    }

    /// Before a game from the person's Epic library is installed: Fetch is lent the
    /// keyring's one entry for it. Whoever calls takes it back (`epic_account::take_back`).
    pub(crate) fn lend_epic(&self) -> crumpet_fetch::Result<()> {
        let me = self.me.get().and_then(std::sync::Weak::upgrade).filter(|_| self.epic.read().unwrap().is_some());
        epic_account::lend(me.ok_or_else(crumpet_fetch_install::said::sign_in_to_epic)?);
        Ok(())
    }

    /// What an Epic game is told when it starts, so that it starts signed in; nothing for
    /// any other app.
    pub fn epic_words(&self, id: &str, program: &std::path::Path) -> Vec<String> {
        match id.starts_with("epic:") {
            true => crumpet_fetch_install::install::epic::words_for(&self.dirs, self, program),
            false => Vec::new(),
        }
    }

    /// The games the account owns, as they are shown.
    pub(crate) fn epic_owned(&self) -> Vec<AppSummary> {
        let account = self.epic.read().unwrap();
        let mut games: Vec<AppSummary> = account
            .iter()
            .flat_map(|account| &account.owned)
            .map(|game| {
                let mut app = AppSummary::new(AppId::new(SourceKind::Epic, &game.namespace), game.title.clone());
                app.categories = vec!["games"];
                app.icon_url = Some(game.picture.clone()).filter(|picture| !picture.is_empty());
                app
            })
            .collect();
        games.sort_by_key(|game| game.name.to_lowercase());
        // (A few games are several downloads under one page.)
        let mut seen = std::collections::HashSet::new();
        games.retain(|game| seen.insert(game.id.clone()));
        games
    }

    /// Those that are not on this device: each opens its page, to install it from there.
    pub(crate) fn epic_owned_cards(&self, state: &crate::state::State) -> Vec<AppCard> {
        self.not_here_yet(state, SourceKind::Epic, self.epic_owned())
    }
}
