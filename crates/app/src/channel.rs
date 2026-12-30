//! The newest videos of a game's or an app's makers on YouTube, on its page: the tab
//! "Videos".
//!
//! Which channel is theirs comes from what other places say of it (see `borrowed`); what is
//! on it from YouTube, asked through Crumpet's server (see `server`). Unlike who streams a
//! game (see `live`), nothing is asked before the person opens the tab, and not even then
//! before they agreed to YouTube's terms, once for good: YouTube wants that of everybody
//! who is shown any. The agreement is kept with those of installs (see `agreements`), and
//! can be taken back under the videos. None of the videos are kept on the disk.
//!
//! (An app's own trailers, from its store, are `Store.videos` and have nothing to do with
//! this.)

use crate::i18n::tr;
use crate::text::{l, said_date};
use crate::{App, AppWindow, Store};
use crumpet_fetch::error::Error;
use crumpet_fetch::meta::wikidata::Channel;
use crumpet_fetch::meta::Meta;
use crumpet_fetch::told::Action;
use crumpet_fetch::videos::{self, Video};
use crumpet_kit::ui::{StreamLook, ToRead};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// How far the looking has got, as `Store.channel-state` has it.
const NOT_ASKED: i32 = 0;
const LOOKING: i32 = 1;
const FOUND: i32 = 2;
const TROUBLE: i32 = 3;
/// The person has not agreed to YouTube's terms.
const TO_AGREE: i32 = 4;
/// It did not work, nor will it another time.
const NO_USE: i32 = 5;

/// Crumpet Market's own, which YouTube wants to be read there too.
const PRIVACY: &str = "https://github.com/OnCrumpet/Crumpet-Market/blob/main/PRIVACY.md"; // (not shown)

/// How high a video's picture is (`crumpet_fetch::videos`).
const HEIGHT: u32 = 180;

/// Whose videos the page offers.
#[derive(Default, Clone, PartialEq)]
pub(crate) struct Wanted {
    channels: Vec<Channel>,
    /// What the game or app goes by.
    names: Vec<String>,
}

impl App {
    /// The server to ask, if any may be: as for streams, not in Family mode, and not where
    /// nothing is to be looked up of an app.
    pub(crate) fn videos_server(&self) -> Option<String> {
        let settings = self.state().settings;
        self.server().filter(|_| videos::allowed(settings.family_mode) && !settings.no_look_ups)
    }

    /// Offer the tab once a channel is known. `all` says that nothing more will be found out
    /// of the app: one without a channel then has none, or is not what it was taken for.
    pub(crate) fn offer_videos(&self, store: &Store, about: &Meta, all: bool) {
        let mut wanted = Wanted::default();
        if let Some(identity) = &about.identity {
            wanted.channels = videos::channels(identity).to_vec();
            wanted.names = vec![store.get_app().name.to_string(), identity.name.clone()];
        }
        if wanted.channels.is_empty() {
            if !all {
                return;
            }
            wanted = Wanted::default();
        }
        // (More is found out of an app in several steps, and each says its channels again.)
        if *self.videos_of.lock().unwrap() == wanted {
            return;
        }
        self.forget_videos(store);
        if wanted.channels.is_empty() || self.videos_server().is_none() {
            return;
        }
        *self.videos_of.lock().unwrap() = wanted;
        store.set_channel_state(self.before_asking());
        store.set_channel_there(true);
    }

    /// Another page is opened, or they are not wanted any more: nothing of the last ones.
    pub(crate) fn forget_videos(&self, store: &Store) {
        *self.videos_of.lock().unwrap() = Wanted::default();
        store.set_channel_there(false);
        self.clear_videos(store, NOT_ASKED);
    }

    fn clear_videos(&self, store: &Store, state: i32) {
        // (An answer still on its way is to one that nobody waits for.)
        self.videos_generation.fetch_add(1, Ordering::SeqCst);
        store.set_channel_state(state);
        store.set_channel_said(SharedString::new());
        store.set_channel_name(SharedString::new());
        store.set_channel_videos(ModelRc::default());
    }

    fn before_asking(&self) -> i32 {
        match videos::agreed(&self.state().shared.accepted) {
            true => NOT_ASKED,
            false => TO_AGREE,
        }
    }

    /// The person opened the tab: ask for them, once, and again where that failed.
    pub(crate) fn look_for_videos(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if matches!(store.get_channel_state(), LOOKING | FOUND) {
            return;
        }
        // (Switched off in Settings since the page was opened.)
        let Some(server) = self.videos_server() else { return self.forget_videos(&store) };
        let wanted = self.videos_of.lock().unwrap().clone();
        if wanted.channels.is_empty() {
            return;
        }
        // (Taken back in another Crumpet app, or in another window of this one.)
        if self.before_asking() == TO_AGREE {
            return self.clear_videos(&store, TO_AGREE);
        }
        self.clear_videos(&store, LOOKING);
        store.set_channel_said(tr("Asking YouTube…").into());
        // (Of a maker's channel only what names the game is shown.)
        let none = match wanted.channels.iter().all(|one| one.makers) {
            true => tr("None of its makers' newest videos is about this game."),
            false => tr("There are no videos right now."),
        };
        let time = self.videos_generation.load(Ordering::SeqCst);
        self.job(
            move |app| {
                let names: Vec<&str> = wanted.names.iter().map(String::as_str).collect();
                videos::newest(app.catalog().http().as_ref(), &server, &wanted.channels, &names)
            },
            move |app, ui, found| {
                if app.videos_generation.load(Ordering::SeqCst) != time {
                    return;
                }
                let store = ui.global::<Store>();
                if app.videos_server().is_none() {
                    return app.forget_videos(&store);
                }
                match found {
                    Ok(found) => {
                        store.set_channel_said(if found.videos.is_empty() { none } else { String::new() }.into());
                        store.set_channel_name(found.channel.as_str().into());
                        store.set_channel_videos(ModelRc::new(VecModel::from(
                            found.videos.iter().map(row).collect::<Vec<_>>(),
                        )));
                        store.set_channel_state(FOUND);
                        let pictures = found.videos.into_iter().map(|video| (video.link.clone(), video)).collect();
                        app.fetch_pictures(
                            pictures,
                            HEIGHT,
                            |http, video| videos::picture_of(http, video),
                            |store| store.get_channel_videos(),
                        );
                    }
                    Err(e) => app.show_no_videos(&store, &e),
                }
            },
        );
    }

    /// Why there are none. "Try again" is only there where it may help.
    pub fn show_no_videos(&self, store: &Store, error: &Error) {
        let told = error.told("");
        self.clear_videos(store, if told.action == Action::TryAgain { TROUBLE } else { NO_USE });
        store.set_channel_said(tr(&told.summary).into());
    }

    /// The person agreed to what YouTube wants agreed to: that is kept, and they are asked for.
    pub(crate) fn agree_to_videos(self: &Arc<Self>, ui: &AppWindow) {
        self.accept(ui, videos::agreements());
        self.look_for_videos(ui);
    }

    /// And takes it back: what is shown goes, and nothing more is asked for.
    pub(crate) fn stop_videos(self: &Arc<Self>, ui: &AppWindow) {
        self.update_state(ui, |state| videos::no_longer_agreed(&mut state.accepted));
        self.show_accepted(ui);
        self.clear_videos(&ui.global::<Store>(), self.before_asking());
    }

    /// What there is to read before agreeing.
    pub(crate) fn show_videos_terms(&self, store: &Store) {
        let mut all: Vec<ToRead> = videos::agreements()
            .into_iter()
            .chain([videos::also_to_read()])
            .map(|one| ToRead { name: l(&one.name), link: one.url.as_str().into() })
            .collect();
        all.push(ToRead { name: tr("Crumpet Market's privacy policy").into(), link: PRIVACY.into() });
        store.set_channel_to_read(ModelRc::new(VecModel::from(all)));
    }
}

fn row(video: &Video) -> StreamLook {
    let meta = match (video.live, video.viewers) {
        (true, Some(viewers)) => {
            let shown = crumpet_fetch::model::human_count(viewers);
            crumpet_kit::streams::viewers(viewers, &shown)
        }
        (true, None) => tr("Live"),
        (false, _) => {
            let when = if video.published.is_empty() { String::new() } else { said_date(&video.published) };
            crumpet_kit::streams::said_of_video(&when, video.seconds)
        }
    };
    StreamLook {
        service: "YouTube".into(), // (not shown)
        name: video.title.as_str().into(),
        meta: meta.into(),
        link: video.link.as_str().into(),
        video: true,
        still: !video.live,
        ..Default::default()
    }
}
