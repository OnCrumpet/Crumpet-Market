//! What Crumpet Fetch asks of the store while GOG games are played
//! (`crumpet_fetch_install::gog_play`): who is signed in to GOG, and what they have
//! switched off. What goes with playing one (Comet, telling GOG how long it was
//! played, saves in the cloud) is decided there.

use crate::App;
use crumpet_fetch::error::Error;
use crumpet_fetch::http::Http;
use crumpet_fetch_accounts::secrets::Keeper;
use crumpet_fetch_install::gog_play::time::{Playing, Telling};
use crumpet_fetch_install::gog_play::Player;
use std::sync::Arc;

impl Player for App {
    fn dirs(&self) -> &crumpet_fetch::dirs::Dirs {
        &self.dirs
    }
    fn http(&self) -> Arc<dyn Http> {
        self.catalog().http()
    }
    fn keeper(&self) -> &Keeper {
        &self.keeper
    }
    fn gog_user(&self) -> Option<String> {
        self.gog.read().unwrap().as_ref().map(|account| account.user.clone())
    }
    fn owns_gog(&self, game: u64) -> bool {
        self.gog.read().unwrap().as_ref().is_some_and(|account| account.owns_key(&game.to_string()))
    }
    fn tells_time(&self) -> bool {
        !self.state.lock().unwrap().settings.leave_gog_playtime
    }
    fn uses_comet(&self) -> bool {
        !self.state.lock().unwrap().settings.leave_galaxy
    }
}

impl App {
    /// A GOG game has run `seconds` more: written down, and told to GOG once it has
    /// ended.
    pub(crate) fn gog_played_more(self: &Arc<Self>, playing: &mut Playing, seconds: u64, ended: bool) {
        if let Err(e) = self.gog_play.played(self.as_ref(), playing, seconds, ended) {
            eprintln!("crumpet-market: how long a GOG game was played could not be written down: {e}");
        }
        if ended {
            self.tell_gog_playtime();
        }
    }

    /// Tell GOG of the times played that are waiting. Quietly: GOG has no answer the
    /// person needs to see.
    pub(crate) fn tell_gog_playtime(self: &Arc<Self>) {
        if !self.gog_play.time_waits(self.as_ref()) {
            return;
        }
        self.job(
            |app| app.gog_play.tell_time(app),
            |app, _, told: Telling| {
                // What GOG says of these games' time is asked again on their pages.
                app.store_played.lock().unwrap().retain(|id, _| {
                    !id.strip_prefix("gog:")
                        .and_then(|game| game.parse().ok())
                        .is_some_and(|game| told.games.contains(&game))
                });
                // Said where problems are written down, without the address, which
                // holds the account's number.
                if let Some(e) = told.failed {
                    let why = match e {
                        Error::Status { code, .. } => format!("it answered {code}"), // (not shown)
                        Error::Network(_) => "the network".to_string(),              // (not shown)
                        _ => "something else".to_string(),                           // (not shown)
                    };
                    eprintln!(
                        "crumpet-market: GOG was not told how long a game was played, and is told next time: {why}"
                    );
                }
            },
        );
    }

    /// A GOG game was installed: Comet is fetched now, quietly, so that the game's
    /// first start does not wait on it.
    pub(crate) fn comet_ahead(self: &Arc<Self>) {
        if !self.inline {
            let app = self.clone();
            std::thread::spawn(move || app.gog_play.comet_ahead(app.as_ref()));
        }
    }
}
