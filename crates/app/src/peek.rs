//! On a computer, the panel beside the tile the pointer rests on: the same a TV's Home says
//! of what the remote is on (see `App::preview`), and a few of its pictures.

use crate::{App, AppCard, AppWindow, Store};
use crumpet_fetch::model::{AppId, SourceKind};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// As many pictures of one app.
const SHOTS: usize = 4;
/// The most one is drawn at (316 by 178), on a screen of twice the usual sharpness.
pub(crate) const DRAWN: (u32, u32) = (640, 360);
/// How many apps' pictures are kept decoded: whoever compares goes back and forth.
const KEPT: usize = 6;

/// Counts the large banners come to and left, so that only the last one's trailer plays.
static BANNER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Counts the tiles rested on, so that only the last one's pictures are fetched and shown.
/// (Not `preview_turn`: the preview counts once more when its own answer comes.)
static RESTED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A decoded picture, which (unlike an `Image`) may go from one thread to another.
type Shot = SharedPixelBuffer<Rgba8Pixel>;

/// Does a source show pictures of what it has, and say more of it than a tile does? Beside a
/// website or a package there would be a panel with its icon and its maker alone.
fn has_more(source: SourceKind) -> bool {
    use SourceKind::*;
    crate::preview::game(Some(source))
        || matches!(source, Flathub | FlatpakStore | Snap | FDroid | OpenStore | MacAppStore | MicrosoftStore)
}

fn images(shots: &[Shot]) -> ModelRc<Image> {
    ModelRc::new(VecModel::from(shots.iter().cloned().map(Image::from_rgba8).collect::<Vec<_>>()))
}

thread_local! {
    /// By language, country and the app's id, the newest last.
    static SHOWN: RefCell<Vec<(String, Vec<Shot>)>> = const { RefCell::new(Vec::new()) };
}

impl App {
    /// The pointer has rested on this tile: what the panel beside it says. False where that is
    /// no more than the tile does, as its source may not be asked (see `preview::may_ask`).
    pub(crate) fn peek(self: &Arc<Self>, ui: &AppWindow, card: &AppCard) -> bool {
        let asked = AppId::parse(&card.id)
            .filter(|id| !card.adult && has_more(id.source) && crate::preview::may_ask(&self.catalog(), id.source));
        let Some(id) = asked else { return false };
        let store = ui.global::<Store>();
        let turn = RESTED.fetch_add(1, Ordering::SeqCst) + 1;
        self.preview(ui, card, "", -1);
        let key = self.asked_as(&card.id);
        let known =
            SHOWN.with(|all| all.borrow().iter().find(|(kept, _)| *kept == key).map(|(_, shots)| shots.clone()));
        let found = known.is_some();
        store.set_peek_shots(images(&known.unwrap_or_default()));
        if found {
            return true;
        }

        self.job(
            move |app| {
                // (Moving over a page passes many: those are not asked about.)
                if !app.inline {
                    std::thread::sleep(std::time::Duration::from_millis(350));
                }
                if RESTED.load(Ordering::SeqCst) != turn {
                    return None;
                }
                let catalog = app.catalog();
                // A list may not know that something is for adults, which its page says: with no
                // page there are no pictures.
                let (page, _) = crate::preview::page_of(&catalog, &id)?;
                if page.adult && !app.adult_uncovered() {
                    return None;
                }
                let mut urls = crate::pictures::of_app(app, &catalog, &id);
                urls.truncate(SHOTS);
                Some((urls, page.adult))
            },
            move |app, _, found| {
                let (urls, adult) = found.unwrap_or_default();
                // (What is for adults is not kept: covered again, it would be shown all the same.)
                app.next_shot((!adult).then_some(key), turn, urls, Vec::new());
            },
        );
        true
    }

    /// The pointer, the keyboard or a TV's remote has come to the large banner of this app on
    /// Home, or left it: its trailer plays in it, silent, where its source has one this can play.
    pub(crate) fn play_banner(self: &Arc<Self>, ui: &AppWindow, id: &str, on: bool) {
        let store = ui.global::<Store>();
        if !on {
            if store.get_banner_video() == id {
                self.leave_banner(ui);
            }
            return;
        }
        // (A player that is open keeps what it plays. And what another banner played is stopped,
        // its picture too: it would else be seen in this one.)
        if store.get_video_open() {
            return;
        }
        self.leave_banner(ui);
        // (Switched off, Cisco's decoder is never fetched: the pictures take turns instead.)
        let Some(parsed) = AppId::parse(id).filter(|_| !self.state().settings.no_openh264) else { return };
        store.set_banner_video(id.into());
        let turn = BANNER.load(Ordering::SeqCst);
        self.job(
            move |app| {
                if !app.inline {
                    std::thread::sleep(std::time::Duration::from_millis(450));
                }
                let videos = (BANNER.load(Ordering::SeqCst) == turn).then(|| app.catalog().videos(&parsed))?;
                videos.into_iter().map(|video| video.url).find(|url| {
                    url.split('?').next().is_some_and(|path| path.ends_with(".m3u8") || path.ends_with(".mp4"))
                })
            },
            move |_app, _ui, url| {
                // (Another page's opening stops what plays, and says no more than that.)
                let still =
                    BANNER.load(Ordering::SeqCst) == turn && !_ui.global::<Store>().get_banner_video().is_empty();
                let Some(_url) = url.filter(|_| still) else { return };
                #[cfg(not(target_os = "android"))]
                _app.play_silently(_ui, &_url);
            },
        );
    }

    /// What plays in a banner stops, and what was still to come for it is not waited for. (A
    /// player that is open goes on.)
    pub(crate) fn leave_banner(&self, ui: &AppWindow) {
        BANNER.fetch_add(1, Ordering::SeqCst);
        if !ui.global::<Store>().get_video_open() {
            self.stop_video(ui);
        }
        ui.global::<Store>().set_banner_video(Default::default());
    }

    /// The same once its banner is no longer on the page, which then tells nobody that it was
    /// left: the person was not interested, or another day has other picks.
    pub(crate) fn leave_banner_gone(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let playing = store.get_banner_video();
        let large = |rows: ModelRc<crate::Section>| {
            rows.iter()
                .any(|row| row.look == 4 && row.marked && row.apps.row_data(0).is_some_and(|app| app.id == playing))
        };
        if !playing.is_empty() && !large(store.get_sections()) && !large(store.get_tv_rows()) {
            self.leave_banner(ui);
        }
    }

    /// The play button of a phone's large banner: the trailer, as the app's page plays it.
    pub(crate) fn play_trailer(self: &Arc<Self>, id: &str) {
        let Some(id) = AppId::parse(id) else { return };
        self.job(
            move |app| app.catalog().videos(&id).into_iter().next(),
            // (Gone on to another page meanwhile, nobody is waiting for it.)
            move |app, ui, video| match video {
                _ if ui.global::<Store>().get_page() != 0 || ui.global::<Store>().get_details_open() => {}
                Some(video) => app.play_url(ui, video.url),
                None => app.toast(ui, "The trailer could not be loaded.", true),
            },
        );
    }

    /// Fetch the first of `urls` and show it after those there are, then the next: the first
    /// picture is not kept waiting for the last, and no more are fetched once the pointer has
    /// gone to another tile.
    fn next_shot(self: &Arc<Self>, key: Option<String>, turn: u64, mut urls: Vec<String>, mut shots: Vec<Shot>) {
        if RESTED.load(Ordering::SeqCst) != turn {
            return;
        }
        if urls.is_empty() {
            // (Only what is whole is kept; what has none is asked about again another time.)
            if let Some(key) = key.filter(|_| !shots.is_empty()) {
                SHOWN.with(|all| {
                    let mut all = all.borrow_mut();
                    all.push((key, shots));
                    if all.len() > KEPT {
                        all.remove(0);
                    }
                });
            }
            return;
        }
        let url = urls.remove(0);
        self.job(
            move |app| {
                let dir = app.dirs.cache.join("screenshots");
                let path =
                    crumpet_fetch::screenshots::fetch(app.catalog().http().as_ref(), &dir, &url).ok().flatten()?;
                crate::pictures::decode_shot(&path, DRAWN)
            },
            move |app, ui, shot| {
                if RESTED.load(Ordering::SeqCst) != turn {
                    return;
                }
                if let Some(shot) = shot {
                    shots.push(shot);
                    ui.global::<Store>().set_peek_shots(images(&shots));
                }
                app.next_shot(key, turn, urls, shots);
            },
        );
    }
}
