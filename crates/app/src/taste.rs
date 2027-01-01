//! "Your suggestions": what Home's suggestions go by, as the person sees and changes it. What
//! is remembered and what follows from it is decided in `crumpet_fetch::taste`; here it is
//! shown, asked for, and told what was pressed. None of it is ever sent to anyone: nothing
//! in this file asks the network for anything.

use crate::i18n;
use crate::state::now_unix;
use crate::text::{l, said_date};
use crate::{App, AppWindow, Store, TasteRow};
use crumpet_fetch::error::Result;
use crumpet_fetch::library::InstalledApp;
use crumpet_fetch::model::{AppId, AppSummary};
use crumpet_fetch::taste::{kind_of, may_be_kept, Leaning, Signs, Taste};
use slint::{ComponentHandle, Model, SharedString};
use std::collections::HashSet;

/// How many lines of each group are shown before the rest is asked for.
const FEW: usize = 5;

/// What a line is (`TasteRow.what`).
const KIND: i32 = 0;
const LIKED: i32 = 1;
const HIDDEN: i32 = 2;
const LOOKED: i32 = 3;
const LEFT: i32 = 4;
const ALL: i32 = 5;

/// What can be said of a kind, as its chips have them (`TasteRow.leaning`).
const LEANINGS: [Leaning; 4] = [Leaning::Never, Leaning::Less, Leaning::Normal, Leaning::More];

/// A kind in the person's language: "Games: Racing", "Office and notes".
fn kind_name(kind: &str) -> SharedString {
    use crumpet_fetch::categories::{by_key, GAME_KINDS};
    let (whole, part) = kind.split_once('/').unwrap_or((kind, ""));
    let title = by_key(whole).map_or_else(|| whole.to_string(), |category| i18n::tr(category.title));
    match GAME_KINDS.iter().find(|game| game.key == part) {
        Some(game) => format!("{title}: {}", i18n::tr(game.title)).into(),
        None => title.into(),
    }
}

impl App {
    /// Is anything remembered and suggested now? Only once the person has said yes.
    fn taste_is_on(&self, taste: &Taste) -> bool {
        taste.is_on(self.state.lock().unwrap().settings.family_mode, false)
    }

    fn taste_on_now(&self) -> bool {
        let taste = self.taste.lock().unwrap().clone();
        self.taste_is_on(&taste)
    }

    /// Has the person yet to say whether suggestions may go by what they like?
    pub(crate) fn taste_unasked(&self, family_mode: bool) -> bool {
        !family_mode && self.taste.lock().unwrap().on.is_none()
    }

    /// Everything that speaks for something, for the day's picks.
    pub(crate) fn taste_signs(&self) -> Signs {
        let taste = self.taste.lock().unwrap().clone();
        let on = self.taste_is_on(&taste);
        let played: Vec<(AppId, u64)> = (self.store_played.lock().unwrap().iter())
            .filter_map(|(id, played)| Some((AppId::parse(id)?, played.seconds)))
            .collect();
        taste.signs(on, &self.state.lock().unwrap().shared, &played, now_unix())
    }

    /// Change what is kept, and show it. False, with the reason said, where it could not be.
    fn change_taste(&self, ui: &AppWindow, change: impl FnOnce(&mut Taste)) -> bool {
        self.keep_taste(ui, Taste::change(&self.state_path.library, change))
    }

    fn keep_taste(&self, ui: &AppWindow, changed: Result<Taste>) -> bool {
        match changed {
            Ok(taste) => {
                *self.taste.lock().unwrap() = taste;
                self.show_taste(ui);
                true
            }
            Err(e) => {
                self.show_taste(ui);
                self.toast(ui, &format!("Couldn't save your suggestions: {e}"), true);
                false
            }
        }
    }

    /// What another Crumpet app on the device changed meanwhile.
    pub(crate) fn look_at_taste(&self, ui: &AppWindow) {
        let now = Taste::read(&self.state_path.library);
        let changed = std::mem::replace(&mut *self.taste.lock().unwrap(), now.clone()) != now;
        if changed {
            self.show_taste(ui);
            self.refresh(ui);
        }
    }

    /// Every list that Home is made of, with what each app in it is.
    fn listed_apps(&self) -> Vec<AppSummary> {
        let mut lists = self.catalog().featured_at_once();
        lists.extend(self.collections.lock().unwrap().iter().cloned());
        lists.extend(self.later.lock().unwrap().iter().cloned());
        lists.into_iter().flat_map(|list| list.apps).collect()
    }

    /// What is known of an app on a page or in a list, with its kind.
    fn known_app(&self, ui: &AppWindow, id: &str) -> Option<AppSummary> {
        let parsed = AppId::parse(id)?;
        let open = self.current.lock().unwrap().details.as_ref().map(|details| details.summary.clone());
        let mut known = open.filter(|app| app.id == parsed);
        for other in self.listed_apps().into_iter().filter(|app| app.id == parsed) {
            match &mut known {
                Some(app) => {
                    crate::cards::filled_from(app, &other);
                    app.adult |= other.adult;
                    app.restricted |= other.restricted;
                }
                None => known = Some(other),
            }
        }
        // (A pick kept since this morning may be in none of them any more.)
        known.or_else(|| {
            let store = ui.global::<Store>();
            let card =
                store.get_picks().iter().find(|pick| pick.id == id).or_else(|| crate::cards::find_card(&store, id))?;
            Some(AppSummary { adult: card.adult, ..AppSummary::new(parsed, card.name.as_str()) })
        })
    }

    /// Put "Your suggestions" on screen as they are, and the open page's Like.
    pub(crate) fn show_taste(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let taste = self.taste.lock().unwrap().clone();
        let family = self.state.lock().unwrap().settings.family_mode;
        let chosen = taste.on == Some(true) && !family;
        store.set_taste_on(chosen);
        store.set_taste_paused(taste.paused);
        // (In Family mode whoever has the device isn't shown what somebody else looked at.)
        let rows = if family { Vec::new() } else { self.taste_rows(&taste) };
        // (By the file, not the lines: a damaged one has none to show, and the kinds of what is
        // installed are lines with nothing in the file.)
        store.set_taste_kept(!family && Taste::anything_kept(&self.state_path.library));
        if let Some(made) = crate::models::put(store.get_taste_rows(), rows) {
            store.set_taste_rows(made);
        }
        self.show_taste_marks(ui);
    }

    /// Like and Not interested on the open page: there while suggestions go by them.
    pub(crate) fn show_taste_marks(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let taste = self.taste.lock().unwrap().clone();
        let id = store.get_app().id;
        let app = AppId::parse(&id);
        let may = || self.known_app(ui, &id).is_some_and(|app| may_be_kept(&app));
        store.set_taste_marks(self.taste_is_on(&taste) && app.is_some() && !store.get_app().adult && may());
        store.set_is_liked(app.as_ref().is_some_and(|id| taste.likes(id)));
        store.set_is_hidden(app.as_ref().is_some_and(|id| taste.hides(id)));
    }

    fn taste_rows(&self, taste: &Taste) -> Vec<TasteRow> {
        let whole = self.taste_whole.load(std::sync::atomic::Ordering::SeqCst);
        let day = |at: u64| SharedString::from(said_date(&crumpet_fetch::model::date_from_unix(at as i64)));
        let row = |what: i32, id: &str, name: &str, note: SharedString| TasteRow {
            id: id.into(),
            name: name.into(),
            note,
            what,
            ..Default::default()
        };
        let known = |what: i32, list: &[crumpet_fetch::taste::Known]| -> Vec<TasteRow> {
            list.iter().map(|one| row(what, &one.id, &one.name, day(one.at))).collect()
        };
        // The kinds something is known of, by name: one that is changed stays where it is.
        let mut kinds: Vec<String> = taste.kinds.keys().cloned().collect();
        let of_lists = [&taste.liked, &taste.hidden, &taste.left].into_iter().flatten().map(|known| known.kind.clone());
        let mut others: Vec<String> = of_lists.chain(taste.looked.iter().map(|looked| looked.kind.clone())).collect();
        if self.taste_is_on(taste) {
            let here: HashSet<AppId> =
                self.state.lock().unwrap().library.iter().filter_map(|app| AppId::parse(&app.id)).collect();
            if !here.is_empty() {
                others.extend(self.listed_apps().iter().filter(|app| here.contains(&app.id)).map(kind_of));
            }
        }
        for kind in others {
            if !kind.is_empty() && !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        let mut kinds: Vec<TasteRow> = (kinds.iter())
            .map(|kind| TasteRow {
                leaning: LEANINGS.iter().position(|one| *one == taste.leaning(kind)).unwrap_or(2) as i32,
                ..row(KIND, kind, &kind_name(kind), SharedString::new())
            })
            .collect();
        kinds.sort_by_key(|row| row.name.to_lowercase());
        let looked = (taste.looked.iter())
            .map(|one| {
                let times = i18n::trn("Opened {n} time", "Opened {n} times", one.times as usize);
                row(LOOKED, &one.id, &one.name, format!("{times}  ·  {}", day(one.last)).into())
            })
            .collect();
        let groups: [(SharedString, Vec<TasteRow>); 5] = [
            (l("What you liked"), known(LIKED, &taste.liked)),
            (l("How much of each kind"), kinds),
            (l("Not suggested again"), known(HIDDEN, &taste.hidden)),
            (l("Pages you opened"), looked),
            (l("Removed within a day"), known(LEFT, &taste.left)),
        ];
        let mut rows = Vec::new();
        for (heading, mut group) in groups {
            let all = group.len();
            // (One more than is shown is shown, not asked for.)
            if !whole && all > FEW + 1 {
                group.truncate(FEW);
                group.push(row(ALL, "", &l(format!("{} more", all - FEW)), heading.clone()));
            }
            if let Some(first) = group.first_mut() {
                first.heading = heading;
            }
            rows.extend(group);
        }
        rows
    }

    /// The switch, and the question's answer either way: once given it is not asked again.
    pub fn set_taste(&self, ui: &AppWindow, on: bool) {
        if on && self.state.lock().unwrap().settings.family_mode {
            self.show_taste(ui);
            return self.toast(ui, "This is not available while Family mode is on.", true);
        }
        let kept = self.change_taste(ui, |taste| {
            taste.on = Some(on);
            taste.paused = false;
        });
        self.refresh(ui);
        if kept {
            let left = ui.global::<Store>().get_taste_kept();
            self.toast(
                ui,
                match (on, left) {
                    (true, _) => "Home now goes by what you like. See and change it in Settings, under Privacy.",
                    (false, true) => "Switched off. What was remembered stays on this device until you delete it.",
                    (false, false) => "Nothing is remembered. You can switch this on in Settings, under Privacy.",
                },
                false,
            );
        }
    }

    pub fn set_taste_paused(&self, ui: &AppWindow, on: bool) {
        self.change_taste(ui, |taste| taste.paused = on);
        self.refresh(ui);
    }

    /// Like on the open page; pressed again, taken back.
    pub fn toggle_like(&self, ui: &AppWindow) {
        let Some(app) = self.known_app(ui, &ui.global::<Store>().get_app().id) else { return };
        let was = self.taste.lock().unwrap().likes(&app.id);
        let id = app.id.to_string();
        let kept = self.change_taste(ui, |taste| if was { taste.take_back(&id) } else { taste.like(&app, now_unix()) });
        if kept && !was {
            self.toast(ui, "Liked. Home's suggestions go by it from tomorrow.", false);
        } else {
            self.refresh(ui);
        }
    }

    /// Not interested on the open page; pressed again, taken back.
    pub fn toggle_hide(&self, ui: &AppWindow) {
        let id = ui.global::<Store>().get_app().id;
        if !AppId::parse(&id).is_some_and(|id| self.taste.lock().unwrap().hides(&id)) {
            return self.not_interested(ui, &id);
        }
        self.change_taste(ui, |taste| taste.take_back(&id));
        self.refresh(ui);
    }

    /// Not interested in this one: gone from the suggestions at once.
    pub fn not_interested(&self, ui: &AppWindow, id: &str) {
        let Some(app) = self.known_app(ui, id) else { return };
        if self.change_taste(ui, |taste| taste.hide(&app, now_unix())) {
            self.toast(ui, "Not suggested again. To undo it, see Settings, under Privacy.", false);
        }
        self.refresh(ui);
    }

    /// Its button on one line of "Your suggestions", or the choice made for a kind.
    pub fn change_taste_row(&self, ui: &AppWindow, row: &TasteRow, leaning: i32) {
        match row.what {
            ALL => {
                self.taste_whole.store(true, std::sync::atomic::Ordering::SeqCst);
                return self.show_taste(ui);
            }
            KIND => {
                let Some(leaning) = usize::try_from(leaning).ok().and_then(|at| LEANINGS.get(at)) else { return };
                self.change_taste(ui, |taste| taste.lean(&row.id, *leaning));
            }
            LIKED | HIDDEN => {
                self.change_taste(ui, |taste| taste.take_back(&row.id));
            }
            LOOKED => {
                self.change_taste(ui, |taste| taste.forget_page(&row.id));
            }
            _ => {
                self.change_taste(ui, |taste| taste.forget_removal(&row.id));
            }
        }
        self.refresh(ui);
    }

    pub fn delete_taste(&self, ui: &AppWindow) {
        self.taste_whole.store(false, std::sync::atomic::Ordering::SeqCst);
        // (What the day's picks are kept with names what they go by, too.)
        // Each whatever became of the other, and either's failure is said.
        let reasons = self.forget_why_picked(ui);
        let deleted = Taste::delete_all(&self.state_path.library).and_then(|taste| reasons.map(|()| taste));
        if self.keep_taste(ui, deleted) {
            self.toast(ui, "Everything your suggestions went by is deleted.", false);
        }
        self.refresh(ui);
    }

    /// A page was opened by the person. (Once a visit, whichever of its sources it shows and
    /// however often it is drawn.)
    pub(crate) fn taste_opened(&self, ui: &AppWindow, app: &AppSummary) {
        let page = ui.global::<Store>().get_page_key().to_string();
        let on = self.taste_on_now();
        if on && self.taste_visit.lock().unwrap().insert(page) {
            let app = self.known_app(ui, &app.id.to_string()).unwrap_or_else(|| app.clone());
            self.change_taste(ui, |taste| taste.opened(&app, now_unix()));
        }
    }

    /// The person removed an app: soon after it came, that speaks against its kind.
    pub(crate) fn taste_removed(&self, ui: &AppWindow, entry: &InstalledApp) {
        let on = self.taste_on_now();
        if !on || entry.adult {
            return;
        }
        let Some(app) = self.known_app(ui, &entry.id) else { return };
        self.change_taste(ui, |taste| taste.removed(&app, entry.installed_at, now_unix()));
    }
}
