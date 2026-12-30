//! Which Proton runs Windows apps: Valve's, GE-Proton or Proton-CachyOS, for all of them or
//! for one. The first two are fetched by what starts the apps, the first time they are used;
//! Proton-CachyOS is fetched here, as soon as it is chosen, and renewed with the updates.
//! (See `crumpet_fetch_install::protons`.)

use crate::{App, AppWindow, Store};
use crumpet_fetch::Error;
use crumpet_fetch_install::protons::{self, CACHYOS};
use crumpet_fetch_install::winrun::{self, Choices, Proton};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Of the choices that wait for Proton-CachyOS (the file each is kept in, and what that said
/// before), those that still say it.
fn still_chosen(chosen: Vec<(PathBuf, Proton)>) -> Vec<(PathBuf, Proton)> {
    chosen.into_iter().filter(|(file, _)| Choices::read(file).proton == Proton::Cachyos).collect()
}

/// Each file these were chosen in says again what it said before, unless something else was
/// chosen there since. (Where it was chosen twice, what counts is what the last time said: the
/// one before was let go of by then.)
fn put_back(chosen: Vec<(PathBuf, Proton)>) {
    for (file, before) in chosen.into_iter().rev() {
        let mut choices = Choices::read(&file);
        if choices.proton == Proton::Cachyos {
            choices.proton = before;
            let _ = choices.write(&file);
        }
    }
}

impl App {
    /// Run Windows apps on this Proton: all of them, or (given an id) one. One that is not
    /// here yet is fetched at once, and until it is, they run as they did.
    pub(crate) fn choose_proton(self: &Arc<Self>, ui: &AppWindow, id: Option<&str>, proton: Proton) {
        let file = match id {
            None => Some(winrun::general_choices(&self.dirs)),
            Some(id) => self.windows_folder(id).map(|folder| winrun::app_choices(&folder)),
        };
        let Some(file) = file else { return };
        let before = Choices::read(&file).proton;
        self.change_windows(ui, id, |choices| choices.proton = proton);
        if proton == Proton::Cachyos && before != proton && self.wants_cachyos() {
            return self.bring_cachyos(Some((file, before)));
        }
        self.let_go_of_cachyos(ui);
    }

    /// Is Proton-CachyOS wanted for anything? Not where the person wants no Windows apps and has
    /// none, whatever was chosen for them once.
    fn wants_cachyos(&self) -> bool {
        protons::is_wanted(&self.dirs, self.state().settings.switches().windows_apps)
    }

    /// Where nobody wants it any more, what is on its way is let go of.
    fn let_go_of_cachyos(&self, ui: &AppWindow) {
        if !self.wants_cachyos() {
            self.cachyos_stop.store(true, Ordering::SeqCst);
            ui.global::<Store>().set_proton_step("".into());
        }
    }

    /// Windows apps were switched on or off. The choice stays either way: off, nothing is
    /// fetched for it, and on again, it is.
    pub(crate) fn windows_apps_switched(self: &Arc<Self>, ui: &AppWindow) {
        self.let_go_of_cachyos(ui);
        if self.wants_cachyos() && protons::here(&self.dirs).is_none() && self.real_device {
            self.bring_cachyos(None);
        }
    }

    /// Fetch the newest Proton-CachyOS, saying how far it is below the choice. Where it
    /// cannot be had, the choice goes back to what it was (`chosen_in`: the file it is kept
    /// in, and what that said), and why is said.
    fn bring_cachyos(self: &Arc<Self>, chosen_in: Option<(PathBuf, Proton)>) {
        self.cachyos_stop.store(false, Ordering::SeqCst);
        // Already on its way: this choice waits for the same.
        if let Some(chosen_in) = chosen_in {
            self.cachyos_chosen.lock().unwrap().push(chosen_in);
        }
        if self.cachyos_coming.swap(true, Ordering::SeqCst) {
            return;
        }
        let quiet = protons::here(&self.dirs).is_some();
        if !quiet {
            self.say_proton_step(format!("Downloading {CACHYOS}"), None);
        }
        self.job(
            move |app| {
                // (A made-up device has it as soon as it is asked for.)
                if !app.real_device {
                    return Ok(());
                }
                let mut last = None;
                let mut progress = |done: u64, total: Option<u64>| {
                    let percent = total.filter(|total| *total > 0).map(|total| (done * 100 / total).min(100));
                    if !quiet && percent != last {
                        last = percent;
                        match percent {
                            Some(100) => app.say_proton_step(format!("Unpacking {CACHYOS}…"), None),
                            _ => app.say_proton_step(format!("Downloading {CACHYOS}"), percent),
                        }
                    }
                    !app.cachyos_stop.load(Ordering::SeqCst)
                };
                protons::put_in(app.catalog().http().as_ref(), &app.dirs, &mut progress).map(|_| ())
            },
            move |app, ui, done| {
                app.cachyos_coming.store(false, Ordering::SeqCst);
                ui.global::<Store>().set_proton_step("".into());
                let chosen = std::mem::take(&mut *app.cachyos_chosen.lock().unwrap());
                match done {
                    Ok(()) if chosen.is_empty() || quiet => {}
                    Ok(()) => {
                        app.toast(ui, &format!("{CACHYOS} is ready. Windows apps you chose it for run on it."), false)
                    }
                    // Stopped. What it is still chosen for goes back to what it was if the next
                    // try fails; and that is now where it was chosen again since.
                    Err(Error::Cancelled) => {
                        drop(app.cachyos_chosen.lock().unwrap().splice(..0, still_chosen(chosen)));
                        if app.wants_cachyos() {
                            return app.bring_cachyos(None);
                        }
                    }
                    // The one that is here goes on being used; the next check tries again.
                    Err(_) if quiet => {}
                    Err(e) => {
                        put_back(chosen);
                        let told = e.told(CACHYOS);
                        let tr = crate::i18n::tr;
                        let said = [tr(&format!("{CACHYOS} could not be installed.")), tr(&told.summary)];
                        app.toast(ui, &said.join(" "), true);
                    }
                }
                app.refresh_settings(ui);
            },
        );
    }

    fn say_proton_step(&self, line: String, percent: Option<u64>) {
        let mut line = crate::i18n::tr(&line);
        if let Some(percent) = percent {
            line = format!("{line}  ·  {percent}%");
        }
        let say = move |ui: AppWindow| ui.global::<Store>().set_proton_step(line.into());
        match self.inline {
            true => {
                if let Some(ui) = self.ui.upgrade() {
                    say(ui);
                }
            }
            false => {
                let _ = self.ui.upgrade_in_event_loop(say);
            }
        }
    }

    /// With the check for updates: Proton-CachyOS is renewed where something runs on it, as
    /// what starts the apps renews the others; and where nothing does any more, it goes.
    pub(crate) fn renew_proton(self: &Arc<Self>) {
        if !self.real_device || self.cachyos_coming.load(Ordering::SeqCst) {
            return;
        }
        match (self.wants_cachyos(), protons::here(&self.dirs)) {
            (true, _) => self.bring_cachyos(None),
            (false, Some(_)) => {
                let (dirs, offered) = (self.dirs.clone(), self.state().settings.switches().windows_apps);
                std::thread::spawn(move || protons::remove(&dirs, offered));
            }
            (false, None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stopped and tried again, a choice that cannot be had still goes back to what it was
    /// before the first try; one that was changed meanwhile stays as it is.
    #[test]
    fn a_choice_that_cannot_be_had_goes_back_also_after_a_stop() {
        let dir = std::env::temp_dir().join(format!("crumpet-proton-choices-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, proton: Proton| {
            let file = dir.join(name);
            Choices { proton, ..Choices::default() }.write(&file).unwrap();
            file
        };
        let (kept, changed) = (file("kept.json", Proton::Cachyos), file("changed.json", Proton::Standard));
        let waiting = still_chosen(vec![(kept.clone(), Proton::Ge), (changed.clone(), Proton::Ge)]);
        assert_eq!(waiting, [(kept.clone(), Proton::Ge)]);
        put_back(waiting);
        assert!(Choices::read(&kept).proton == Proton::Ge && Choices::read(&changed).proton == Proton::Standard);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Where it could not be fetched, every choice of it is what it was before; one that was
    /// changed to something else meanwhile is left alone.
    #[test]
    fn a_choice_that_could_not_be_had_is_put_back() {
        let root = std::env::temp_dir().join(format!("crumpet-protons-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = |name: &str, proton: Proton| {
            let file = root.join(name);
            Choices { proton, ..Choices::default() }.write(&file).unwrap();
            file
        };
        let (all, one, changed) =
            (file("all", Proton::Cachyos), file("one", Proton::Cachyos), file("changed", Proton::Standard));
        let twice = file("twice", Proton::Cachyos);
        put_back(vec![
            (all.clone(), Proton::Ge),
            (one.clone(), Proton::Unset),
            (changed.clone(), Proton::Ge),
            (root.join("never written"), Proton::Ge),
            (twice.clone(), Proton::Standard),
            (twice.clone(), Proton::Ge),
        ]);
        let says = |file: &PathBuf| Choices::read(file).proton;
        assert_eq!((says(&all), says(&one), says(&changed)), (Proton::Ge, Proton::Unset, Proton::Standard));
        assert_eq!(says(&twice), Proton::Ge, "what it was the last time");
        let _ = std::fs::remove_dir_all(root);
    }
}
