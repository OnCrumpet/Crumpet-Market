//! The on-screen keyboard of Ubuntu Touch.
//!
//! A phone's window system usually brings up its keyboard when a program says, over
//! Wayland, that text is being typed. Ubuntu Touch's has no such thing to say it to:
//! its programs speak to the keyboard (Maliit) themselves, over a D-Bus connection of
//! its own. This does what they do: it asks for the keyboard while a text field has the
//! focus, and types what the keyboard sends into the window as key presses.
//! [Written to Maliit's own interface files, `com.meego.inputmethod.*`, 2026-12-22.]

use crate::{AppWindow, Store, SystemKeyboard};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, SharedString};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use zbus::blocking::{connection, Connection};
use zbus::zvariant::Value;

/// What is typed in: a password (shown as dots), or several lines.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Field {
    secret: bool,
    lines: bool,
}

/// A text field with the focus says so again and again (see `TextField` in Crumpet Kit); when none has
/// for this long, the keyboard goes. (So one that disappears while typed in, with the
/// dialog it was in, takes the keyboard along.)
const QUIET: Duration = Duration::from_millis(900);

/// One such word of a text field's.
struct Typing {
    field: Field,
    /// It has the focus only just now.
    first: bool,
    at: Instant,
}

/// Let the text fields of this window bring up the system's keyboard.
pub fn serve(ui: &AppWindow) {
    let (ask, asked) = channel::<Typing>();
    // The person put the keyboard away: the field is to let go of the focus.
    let put_away = Arc::new(AtomicBool::new(false));
    let window = Window { ui: ui.as_weak(), put_away: put_away.clone(), sent_away: Arc::default() };
    let started = std::thread::Builder::new().name("keyboard".into()).spawn(move || run(&asked, &window));
    if started.is_err() {
        return;
    }
    let fields = ui.global::<SystemKeyboard>();
    fields.on_typing(move |first, secret, lines| {
        let away = put_away.swap(false, Ordering::SeqCst) && !first;
        if first {
            // A word begun in another field is not to be taken back in this one.
            unfinished().clear();
        }
        // (Asked for as if anew, the keyboard forgets the word too.)
        let first = BEGIN_ANEW.swap(false, Ordering::SeqCst) || first;
        if !away {
            let _ = ask.send(Typing { field: Field { secret, lines }, first, at: Instant::now() });
        }
        !away
    });
    fields.set_asked_for(true);
}

/// The word being put together (Chinese, Japanese), which is typed as it stands and taken
/// back when it changes. (One window, one keyboard.)
static UNFINISHED: Mutex<String> = Mutex::new(String::new());
/// The keyboard still has a word that was left as it stood.
static BEGIN_ANEW: AtomicBool = AtomicBool::new(false);

fn unfinished() -> MutexGuard<'static, String> {
    UNFINISHED.lock().unwrap_or_else(|e| e.into_inner())
}

/// The person touched the window, or pressed a key of another keyboard: the cursor may be
/// elsewhere now, where taking a word back would delete something else. It stays as it is.
pub fn touched() {
    let mut word = unfinished();
    if !word.is_empty() {
        word.clear();
        BEGIN_ANEW.store(true, Ordering::SeqCst);
    }
}

/// Of what the fields said while the keyboard was waited for, only the last counts; and
/// not even that when no field has said anything since: by now none may have the focus.
fn newest(first: Typing, asked: &Receiver<Typing>) -> Option<Typing> {
    let last = asked.try_iter().fold(first, |before, now| Typing { first: before.first || now.first, ..now });
    (last.at.elapsed() < QUIET).then_some(last)
}

fn run(asked: &Receiver<Typing>, window: &Window) {
    let mut line: Option<Connection> = None;
    let mut calling: Option<Receiver<zbus::Result<Connection>>> = None;
    let mut tried: Option<Instant> = None;
    let mut shown: Option<Field> = None;
    let mut heard = Instant::now();
    loop {
        let said = match shown {
            None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(_) => asked.recv_timeout(QUIET),
        };
        match said {
            Ok(typing) => {
                let Some(Typing { field, first, .. }) = newest(typing, asked) else { continue };
                if shown == Some(field) && !first {
                    // Is it still there? One started anew knows nothing of the field.
                    if heard.elapsed() < Duration::from_secs(5) {
                        continue;
                    }
                    heard = Instant::now();
                    if line.as_ref().is_some_and(|keyboard| tell(keyboard, Some(field), false).is_ok()) {
                        continue;
                    }
                    (line, shown) = (None, None);
                    window.keyboard_is(0);
                }
                // A keyboard that is not there is asked for again, but not at every word.
                if line.is_none() && (calling.is_some() || tried.is_none_or(|at| at.elapsed() > AGAIN)) {
                    tried = Some(Instant::now());
                    line = reach(&mut calling, window);
                }
                let Some(keyboard) = &line else { continue };
                match show(keyboard, field) {
                    Ok(()) => (shown, heard) = (Some(field), Instant::now()),
                    // It was started anew since: a word a little later finds the new one.
                    Err(_) => {
                        (line, shown) = (None, None);
                        window.keyboard_is(0);
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                shown = None;
                window.keyboard_is(0);
                unfinished().clear();
                *window.sent_away.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
                if line.as_ref().is_some_and(|keyboard| hide(keyboard).is_err()) {
                    line = None;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// How long a keyboard that did not answer is left alone.
const AGAIN: Duration = Duration::from_secs(3);

/// The line to the keyboard. It is made on a thread of its own, because nothing limits
/// how long the first words with it may take; one still being made is waited for
/// instead of making another.
fn reach(calling: &mut Option<Receiver<zbus::Result<Connection>>>, window: &Window) -> Option<Connection> {
    let answer = match calling.take() {
        Some(answer) => answer,
        None => {
            let (tell, answer) = channel();
            let window = window.clone();
            let made = move || drop(tell.send(connect(&window)));
            std::thread::Builder::new().name("keyboard-line".into()).spawn(made).ok()?;
            answer
        }
    };
    match answer.recv_timeout(LIMIT) {
        Ok(Ok(line)) => return Some(line),
        Ok(Err(e)) => eprintln!("crumpet-market: the keyboard cannot be reached: {e}"), // (not shown)
        Err(RecvTimeoutError::Timeout) => *calling = Some(answer),
        Err(RecvTimeoutError::Disconnected) => {}
    }
    None
}

/// How long the keyboard may take to answer.
const LIMIT: Duration = Duration::from_secs(2);

fn connect(window: &Window) -> zbus::Result<Connection> {
    connection::Builder::address(address()?.as_str())?
        .p2p()
        .method_timeout(LIMIT)
        .serve_at("/com/meego/inputmethod/inputcontext", window.clone())?
        .build()
}

/// Where the keyboard listens: what the environment says, else Ubuntu Touch's own fixed
/// place, else what Maliit gives out on the session's bus. [The second is Ubuntu Touch's
/// change to Maliit: nothing is on the bus there. Seen on 24.04-2.x.]
fn address() -> zbus::Result<String> {
    if let Some(said) = std::env::var("MALIIT_SERVER_ADDRESS").ok().filter(|said| !said.is_empty()) {
        return Ok(said);
    }
    let place = std::env::var_os("XDG_RUNTIME_DIR").map(|dir| std::path::Path::new(&dir).join("maliit-server"));
    if let Some(place) = place.filter(|place| place.exists()) {
        return Ok(format!("unix:path={}", place.display()));
    }
    let session = connection::Builder::session()?.method_timeout(LIMIT).build()?;
    let said = session.call_method(
        Some("org.maliit.server"),
        "/org/maliit/server/address",
        Some("org.freedesktop.DBus.Properties"),
        "Get", // (not shown)
        &("org.maliit.Server.Address", "address"),
    )?;
    Ok(said.body().deserialize::<Value<'_>>()?.try_into()?)
}

fn call<B: serde::Serialize + zbus::zvariant::DynamicType>(
    line: &Connection,
    name: &str,
    with: &B,
) -> zbus::Result<()> {
    let (path, interface) = ("/com/meego/inputmethod/uiserver1", "com.meego.inputmethod.uiserver1");
    line.call_method(None::<&str>, path, Some(interface), name, with).map(|_| ())
}

/// What the keyboard is told of the field typed in.
fn state(field: Option<Field>) -> HashMap<&'static str, Value<'static>> {
    let mut state = HashMap::from([("focusState", Value::from(field.is_some()))]);
    if let Some(field) = field {
        // What was typed before is not told, so it cannot know where a sentence begins,
        // nor put other words in place of what is there: no guesses, no capitals.
        state.extend([
            ("contentType", Value::from(0i32)),
            ("hiddenText", Value::from(field.secret)),
            ("predictionEnabled", Value::from(false)),
            ("correctionEnabled", Value::from(false)),
            ("autocapitalizationEnabled", Value::from(false)),
            ("hasSelection", Value::from(false)),
        ]);
    }
    state
}

fn tell(line: &Connection, field: Option<Field>, moved: bool) -> zbus::Result<()> {
    call(line, "updateWidgetInformation", &(state(field), moved))
}

fn show(line: &Connection, field: Field) -> zbus::Result<()> {
    call(line, "activateContext", &())?;
    // Whatever word was being put together belonged elsewhere.
    call(line, "reset", &())?;
    tell(line, Some(field), true)?;
    call(line, "showInputMethod", &())
}

fn hide(line: &Connection) -> zbus::Result<()> {
    tell(line, None, true)?;
    call(line, "hideInputMethod", &())
}

/// The window as the keyboard sees it.
#[derive(Clone)]
struct Window {
    ui: slint::Weak<AppWindow>,
    put_away: Arc<AtomicBool>,
    /// When this program itself last sent the keyboard away.
    sent_away: Arc<Mutex<Option<Instant>>>,
}

impl Window {
    fn press(&self, keys: Vec<SharedString>) {
        let _ = self.ui.upgrade_in_event_loop(move |ui| {
            for text in keys {
                let _ = ui.window().dispatch_event_with_result(WindowEvent::KeyPressed { text: text.clone() });
                let _ = ui.window().dispatch_event_with_result(WindowEvent::KeyReleased { text });
            }
        });
    }

    fn write(&self, text: &str, start: i32, length: i32, finished: bool) {
        let mut before = unfinished();
        self.press(presses(&before, text, start, length));
        *before = if finished { String::new() } else { text.to_string() };
    }

    /// So many of the screen's pixels are under the keyboard, from below.
    fn keyboard_is(&self, high: i32) {
        let _ = self.ui.upgrade_in_event_loop(move |ui| {
            covers(&ui, high.max(0) as f32 / ui.window().scale_factor().max(0.1));
        });
    }
}

/// The keyboard covers this much of the window, from below. The page makes room for it, and
/// the field being typed in is brought into view: Slint does that itself for the keyboards
/// it knows of, and for any other only when the window is told its size.
pub fn covers(ui: &AppWindow, height: f32) {
    let store = ui.global::<Store>();
    if store.get_system_keyboard_height() == height {
        return;
    }
    store.set_system_keyboard_height(height);
    let window = ui.window();
    let size = window.size().to_logical(window.scale_factor());
    let _ = window.dispatch_event_with_result(WindowEvent::Resized { size });
}

/// The key presses that put `text` where `before` (the word not finished yet) stands, or
/// in the place of the `length` characters that begin `start` from the cursor.
fn presses(before: &str, text: &str, start: i32, length: i32) -> Vec<SharedString> {
    let back = before.chars().count() + if start < 0 { length.clamp(0, -start) as usize } else { 0 };
    let mut keys = vec![SharedString::from(Key::Backspace); back];
    if !text.is_empty() {
        keys.push(text.into());
    }
    keys
}

/// A key of the keyboard's that is no letter, by Qt's number for it.
fn named(key: i32) -> Option<Key> {
    Some(match key {
        0x0100_0000 => Key::Escape,
        0x0100_0001 => Key::Tab,
        0x0100_0003 => Key::Backspace,
        0x0100_0004 | 0x0100_0005 => Key::Return,
        0x0100_0007 => Key::Delete,
        0x0100_0010 => Key::Home,
        0x0100_0011 => Key::End,
        0x0100_0012 => Key::LeftArrow,
        0x0100_0013 => Key::UpArrow,
        0x0100_0014 => Key::RightArrow,
        0x0100_0015 => Key::DownArrow,
        _ => return None,
    })
}

#[zbus::interface(name = "com.meego.inputmethod.inputcontext1")]
impl Window {
    #[zbus(name = "activationLostEvent")]
    fn activation_lost(&self) {}

    #[zbus(name = "imInitiatedHide")]
    fn put_away(&self) {
        // Sent away by this program, it says so too, once it has slid out of sight. A
        // field that got the focus meanwhile keeps it.
        let sent = self.sent_away.lock().unwrap_or_else(|e| e.into_inner()).take();
        if sent.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.put_away.store(true, Ordering::SeqCst);
        self.keyboard_is(0);
    }

    #[zbus(name = "commitString")]
    fn commit_string(&self, text: &str, start: i32, length: i32, _cursor: i32) {
        self.write(text, start, length, true);
    }

    #[zbus(name = "updatePreedit")]
    fn update_preedit(&self, text: &str, _looks: Vec<(i32, i32, i32)>, start: i32, length: i32, _cursor: i32) {
        self.write(text, start, length, false);
    }

    #[zbus(name = "keyEvent")]
    #[allow(clippy::too_many_arguments)]
    fn key_event(&self, kind: i32, key: i32, _modifiers: i32, text: &str, _again: bool, _count: i32, _asked: u8) {
        const PRESSED: i32 = 6;
        if kind != PRESSED {
            return;
        }
        unfinished().clear();
        match named(key) {
            Some(key) => self.press(vec![key.into()]),
            None if !text.is_empty() => self.press(vec![text.into()]),
            None => {}
        }
    }

    #[zbus(name = "updateInputMethodArea")]
    fn update_area(&self, _x: i32, _y: i32, _width: i32, height: i32) {
        self.keyboard_is(height);
    }

    #[zbus(name = "setGlobalCorrectionEnabled")]
    fn set_correction(&self, _on: bool) {}

    #[zbus(name = "preeditRectangle")]
    fn preedit_rectangle(&self) -> (bool, i32, i32, i32, i32) {
        (false, 0, 0, 0, 0)
    }

    #[zbus(name = "setRedirectKeys")]
    fn set_redirect_keys(&self, _on: bool) {}

    #[zbus(name = "setDetectableAutoRepeat")]
    fn set_auto_repeat(&self, _on: bool) {}

    #[zbus(name = "setSelection")]
    fn set_selection(&self, _start: i32, _length: i32) {}

    #[zbus(name = "selection")]
    fn selection(&self) -> (bool, String) {
        (false, String::new())
    }

    #[zbus(name = "setLanguage")]
    fn set_language(&self, _language: &str) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_word_of_a_field_counts_and_not_for_long() {
        let (ask, asked) = channel();
        let say = |secret, first, at| Typing { field: Field { secret, lines: false }, first, at };
        let now = Instant::now();
        ask.send(say(false, true, now)).unwrap();
        ask.send(say(true, false, now)).unwrap();
        let last = newest(say(false, false, now), &asked).unwrap();
        assert!(last.field.secret && last.first, "the newest field, and that one got the focus on the way");
        assert!(asked.try_recv().is_err(), "nothing is left over");
        let Some(long_ago) = now.checked_sub(Duration::from_secs(5)) else { return };
        assert!(newest(say(false, true, long_ago), &asked).is_none(), "nobody may be typing any more");
    }

    #[test]
    fn a_word_left_unfinished_by_a_touch_is_not_taken_back() {
        touched();
        assert!(!BEGIN_ANEW.load(Ordering::SeqCst), "no word, nothing to begin anew");
        *unfinished() = "ni".into();
        touched();
        assert!(unfinished().is_empty() && BEGIN_ANEW.swap(false, Ordering::SeqCst));
        assert_eq!(presses(&unfinished(), "ha", 0, 0), ["ha"], "nothing is deleted where the cursor is now");
    }

    #[test]
    fn what_the_keyboard_sends_becomes_key_presses() {
        let back = SharedString::from(Key::Backspace);
        assert_eq!(presses("", "a", 0, 0), ["a"]);
        // A word that changes while it is put together, and is then finished.
        assert_eq!(presses("ni", "你", 0, 0), [back.clone(), back.clone(), "你".into()]);
        // The three characters before the cursor give way to another word.
        assert_eq!(presses("", "the", -3, 3), [back.clone(), back.clone(), back, "the".into()]);
        assert_eq!(presses("", "", 0, 0), Vec::<SharedString>::new());
        assert_eq!(named(0x0100_0003), Some(Key::Backspace));
        assert_eq!(named(0x41), None);
    }
}
