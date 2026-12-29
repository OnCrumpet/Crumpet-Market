//! Who is streaming a game right now, on its page: the tab "Live".
//!
//! Which game it is comes from what other places say of it (see `borrowed`), and who
//! streams it from Twitch and Kick, asked through Crumpet's server (see `server`) when the
//! page opens: a tab for a game nobody streams would be an empty one. Twitch and Kick
//! themselves are asked for nothing before the person opens that tab; then the pictures come
//! from there. None
//! of it is kept on the disk, and it is asked anew each time a page opens, as a stream is
//! over soon.
//!
//! It is extra: where nobody streams the game, where the server does not answer and where
//! the person switched it off, the page has no such tab and says nothing of it.

use crate::{App, AppWindow, Store};
use crumpet_fetch::http::Http;
use crumpet_fetch::live::{self, Service, Stream};
use crumpet_fetch::meta::Meta;
use crumpet_kit::ui::StreamLook;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// What is known of who streams the game on the page.
#[derive(Default)]
pub(crate) struct Live {
    /// The game's numbers they were asked for by. (More is found out of a game in several
    /// steps, and each says its numbers again.)
    asked: Vec<String>,
    found: Vec<Stream>,
    /// The person looked at them, so their pictures were asked for.
    looked: bool,
}

impl App {
    /// The server to ask, if any may be: not in Family mode, since what is in a stream
    /// nobody has looked at, and not where nothing is to be looked up of an app.
    pub(crate) fn streams_server(&self) -> Option<String> {
        let settings = self.state().settings;
        self.server().filter(|_| live::allowed(settings.family_mode) && !settings.no_look_ups)
    }

    /// Another page is opened, or they are not wanted any more: nothing of the last ones.
    pub(crate) fn forget_streams(&self, store: &Store) {
        *self.streams.lock().unwrap() = Live::default();
        store.set_streams(ModelRc::default());
        store.set_streams_on(ModelRc::default());
        store.set_streams_looked(false);
    }

    /// Ask who streams the game on the page, once it is known which game it is. `all` says
    /// that nothing more will be found out of it: what has no number then is no game, or
    /// not the one it was taken for ("Not this one?").
    pub(crate) fn load_streams(self: &Arc<Self>, store: &Store, about: &Meta, all: bool, generation: u64) {
        let numbers = about.identity.as_ref().map(|identity| live::numbers(identity).to_vec()).unwrap_or_default();
        if self.streams.lock().unwrap().asked == numbers || (numbers.is_empty() && !all) {
            return;
        }
        // It is another game than was thought: nothing of that one stays, or is still to come.
        self.forget_streams(store);
        let Some(server) = self.streams_server().filter(|_| !numbers.is_empty()) else { return };
        self.streams.lock().unwrap().asked = numbers.clone();
        let asked = numbers.clone();
        self.job(
            move |app| live::streams(app.catalog().http().as_ref(), &server, &numbers, crate::i18n::language()),
            move |app, ui, found| {
                // Another page is open by now, or it is another game after all.
                if app.details_generation.load(Ordering::SeqCst) != generation
                    || app.streams.lock().unwrap().asked != asked
                {
                    return;
                }
                let store = ui.global::<Store>();
                // (Family mode or the switch was turned while it was asked.)
                if app.streams_server().is_none() {
                    return app.forget_streams(&store);
                }
                let Ok(found) = found else { return };
                let on = [Service::Twitch, Service::Kick].into_iter();
                let on = on.filter(|service| found.iter().any(|stream| stream.service == *service));
                store.set_streams_on(ModelRc::new(VecModel::from(on.map(|one| one.name().into()).collect::<Vec<_>>())));
                store.set_streams(ModelRc::new(VecModel::from(found.iter().map(row).collect::<Vec<_>>())));
                app.streams.lock().unwrap().found = found;
            },
        );
    }

    /// The person looks at them: fetch their pictures, once, each onto its row as it comes.
    pub(crate) fn look_at_streams(self: &Arc<Self>, ui: &AppWindow) {
        // (Switched off in Settings since the page was opened.)
        if self.streams_server().is_none() {
            return self.forget_streams(&ui.global::<Store>());
        }
        let found = {
            let mut live = self.streams.lock().unwrap();
            if live.looked {
                return;
            }
            live.looked = true;
            live.found.clone()
        };
        ui.global::<Store>().set_streams_looked(true);
        let pictures = found.into_iter().map(|stream| (stream.link.clone(), stream)).collect();
        self.fetch_pictures(
            pictures,
            HEIGHT,
            |http, stream| live::picture_of(http, stream),
            |store| store.get_streams(),
        );
    }

    /// Fetch the picture of each of these cards, by the page each leads to, and put it onto
    /// its row in `rows` as it comes, if that is still there. For videos too (see `channel`).
    pub(crate) fn fetch_pictures<T: Send + 'static>(
        self: &Arc<Self>,
        cards: Vec<(String, T)>,
        high: u32,
        picture_of: fn(&dyn Http, &T) -> Option<Vec<u8>>,
        rows: fn(&Store) -> ModelRc<StreamLook>,
    ) {
        let generation = self.details_generation.load(Ordering::SeqCst);
        for (at, (link, card)) in cards.into_iter().enumerate() {
            self.job(
                move |app| {
                    let picture = picture_of(app.catalog().http().as_ref(), &card)?;
                    crate::pictures::decode_bytes(&picture, high)
                },
                move |app, ui, picture| {
                    let streams = rows(&ui.global::<Store>());
                    let row = streams.row_data(at).filter(|row| row.link == link.as_str());
                    if app.details_generation.load(Ordering::SeqCst) != generation {
                        return;
                    }
                    if let (Some(pixels), Some(row)) = (picture, row) {
                        let picture = slint::Image::from_rgba8(pixels);
                        streams.set_row_data(at, StreamLook { picture, pictured: true, ..row });
                    }
                },
            );
        }
    }
}

/// How high a stream's picture is asked for (`crumpet_fetch::live`).
const HEIGHT: u32 = 248;

fn row(stream: &Stream) -> StreamLook {
    let shown = crumpet_fetch::model::human_count(stream.viewers);
    StreamLook {
        service: stream.service.name().into(),
        name: stream.name.as_str().into(),
        title: stream.title.as_str().into(),
        meta: crumpet_kit::streams::said(stream.service.name(), stream.viewers, &shown, &stream.language).into(),
        link: stream.link.as_str().into(),
        ..Default::default()
    }
}
