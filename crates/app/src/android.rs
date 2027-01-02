//! What only Android can do for the store, asked for through its Java side.
//!
//! The store is a native program inside one Android activity. Handing something to
//! another app (a page to Google Play or the browser) is done the way every Android
//! app does it: an intent to view an address, started from the activity.
//!
//! [Run for real in an Android 14 emulator. Not tried on a phone or an Android TV.]

use crumpet_fetch::{Error, Result};
use jni::objects::{JClass, JObject, JString, JValue};
use jni::refs::Global;
use jni::{jni_sig, jni_str, Env};
use slint::android::AndroidApp;
use std::sync::{Mutex, OnceLock};

/// The activity there is now. Android makes a new one while the program goes on (the
/// language is changed, say, or Crumpet Market was swiped away during a download and is
/// opened again), and the one before then answers for nothing on screen.
static APP: Mutex<Option<AndroidApp>> = Mutex::new(None);

/// Keep hold of the activity, at each start of one.
pub fn remember(app: &AndroidApp) {
    *APP.lock().unwrap() = Some(app.clone());
}

/// The activity as it is now.
fn here() -> Option<AndroidApp> {
    APP.lock().unwrap().clone()
}

/// Run `work` with the activity of now: whoever waits long looks at it anew each time.
fn with_activity_now<T>(env: &mut Env, before: &JObject, work: impl FnOnce(&mut Env, &JObject) -> T) -> T {
    match here() {
        Some(app) => {
            let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
            work(env, &activity)
        }
        None => work(env, before),
    }
}

/// Do something through Java, with the activity. The virtual machine and the activity
/// are Android's own and outlive the call. Whatever Java throws on the way is caught
/// and comes back as the error (`CaughtJavaException`, with the exception's name).
fn with_java<T>(
    app: &AndroidApp,
    work: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>,
) -> jni::errors::Result<T> {
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        work(env, &activity)
    })
}

/// Is this device a TV, as Android itself says? Its package manager has the leanback
/// feature (Android TV, Google TV) or the television one, or its UI mode is the
/// television's. Anything Java throws counts as no.
/// [Run on the Lab's Google TV and Android TV images.]
pub fn is_tv(app: &AndroidApp) -> bool {
    let feature = |env: &mut Env, activity: &JObject, name: &str| -> jni::errors::Result<bool> {
        let manager = env
            .call_method(
                activity,
                jni_str!("getPackageManager"),
                jni_sig!("()Landroid/content/pm/PackageManager;"),
                &[],
            )?
            .l()?;
        let name = env.new_string(name)?;
        env.call_method(
            &manager,
            jni_str!("hasSystemFeature"),
            jni_sig!("(Ljava/lang/String;)Z"),
            &[JValue::Object(&name)],
        )?
        .z()
    };
    with_java(app, |env, activity| {
        if feature(env, activity, "android.software.leanback")?
            || feature(env, activity, "android.hardware.type.television")?
        {
            return Ok(true);
        }
        // UiModeManager: UI_MODE_TYPE_TELEVISION is 4.
        let service = env.new_string("uimode")?;
        let manager = env
            .call_method(
                activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&service)],
            )?
            .l()?;
        if manager.is_null() {
            return Ok(false);
        }
        let mode = env.call_method(&manager, jni_str!("getCurrentModeType"), jni_sig!("()I"), &[])?.i()?;
        Ok(mode == 4)
    })
    .unwrap_or(false)
}

/// Tell the engine whether this connection is paid for by the megabyte, as Android says
/// it is: what is large and can wait then does. Android not answering leaves it as it was.
pub fn note_metered() {
    let Some(app) = here() else { return };
    let metered = with_java(&app, |env, activity| {
        let service = env.new_string("connectivity")?;
        let manager = env
            .call_method(
                activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&service)],
            )?
            .l()?;
        if manager.is_null() {
            return Ok(false);
        }
        env.call_method(&manager, jni_str!("isActiveNetworkMetered"), jni_sig!("()Z"), &[])?.z()
    });
    if let Ok(metered) = metered {
        crumpet_fetch::fdroid::on_metered_connection(metered);
    }
}

/// Ask Android to show an address: a web page in the browser, an app's page in
/// Google Play. Only https addresses; the caller has checked which.
pub fn view(url: &str) -> Result<()> {
    if !url.starts_with("https://") || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(Error::Unsupported(format!("Refusing to open \"{url}\": not an https link")));
    }
    show(url, None)
}

/// Hand a station or an episode to the player the person has for it. (Some stations have
/// no https address.)
pub(crate) fn play(url: &str) -> Result<()> {
    let web = url.starts_with("https://") || url.starts_with("http://");
    if !web || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(Error::Unsupported(format!("Refusing to open \"{url}\": not a web address")));
    }
    show(url, Some("audio/*")) // (not shown)
}

/// Show an address the caller vouches for: a server's page at home is plain http.
pub(crate) fn show_page(url: &str) -> Result<()> {
    let web = url.starts_with("https://") || url.starts_with("http://");
    if !web || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(Error::Unsupported("Nothing on this device can show that address.".to_string()));
    }
    show(url, None)
}

/// Start whatever shows this address, as this kind of thing where one is given.
fn show(url: &str, kind: Option<&str>) -> Result<()> {
    let app = here().ok_or_else(|| Error::Unsupported("Android is not ready to open things yet.".to_string()))?;
    let outcome = with_java(&app, |env, activity| {
        let address = env.new_string(url)?;
        let uri = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(&address)],
            )?
            .l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        if let Some(kind) = kind {
            let kind = env.new_string(kind)?;
            env.call_method(
                &intent,
                jni_str!("setDataAndType"),
                jni_sig!("(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;"),
                &[JValue::Object(&uri), JValue::Object(&kind)],
            )?;
        }
        // A new task: the page belongs to the app that shows it, not to the store.
        const NEW_TASK: i32 = 0x1000_0000;
        env.call_method(
            &intent,
            jni_str!("addFlags"),
            jni_sig!("(I)Landroid/content/Intent;"),
            &[JValue::Int(NEW_TASK)],
        )?;
        env.call_method(
            activity,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    });
    match outcome {
        Ok(()) => Ok(()),
        // Nothing on the device can show it (no browser, no store): Java says so by
        // throwing.
        Err(jni::errors::Error::CaughtJavaException { .. }) => {
            Err(Error::Unsupported("Nothing on this device can show that address.".to_string()))
        }
        Err(e) => Err(Error::Unsupported(format!("Android could not open it: {}", in_short(&e)))),
    }
}

/// Have Moonlight show what one of the person's computers has ready, by the id it gives
/// itself. (Moonlight's own way for the shortcuts it puts on the home screen.)
pub(crate) fn show_in_moonlight(computer: &str) -> Result<()> {
    let app = here().ok_or_else(|| Error::Unsupported("Android is not ready to open things yet.".to_string()))?;
    let outcome = with_java(&app, |env, activity| {
        let intent = env.new_object(jni_str!("android/content/Intent"), jni_sig!("()V"), &[])?;
        let package = env.new_string("com.limelight")?;
        let class = env.new_string("com.limelight.ShortcutTrampoline")?;
        env.call_method(
            &intent,
            jni_str!("setClassName"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&package), JValue::Object(&class)],
        )?;
        let (key, id) = (env.new_string("UUID")?, env.new_string(computer)?);
        env.call_method(
            &intent,
            jni_str!("putExtra"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&key), JValue::Object(&id)],
        )?;
        const NEW_TASK: i32 = 0x1000_0000;
        env.call_method(
            &intent,
            jni_str!("addFlags"),
            jni_sig!("(I)Landroid/content/Intent;"),
            &[JValue::Int(NEW_TASK)],
        )?;
        env.call_method(
            activity,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    });
    outcome.map_err(|e| Error::Unsupported(format!("Android could not open it: {}", in_short(&e))))
}

/// What went wrong, in a line for the person. What Java threw is given by its own
/// message: the whole error would put a page of stack trace on the screen.
fn in_short(error: &jni::errors::Error) -> String {
    match error {
        jni::errors::Error::CaughtJavaException { name, msg, .. } if msg.is_empty() => name.clone(),
        jni::errors::Error::CaughtJavaException { msg, .. } => msg.clone(),
        other => other.to_string(),
    }
}

/// The Java part that installs an APK (`android/java/…/Installer.java`, built into
/// this file by `scripts/android-dex.sh`), for a debug package built by cargo-apk alone.
/// A released package carries it as its own code and has none of this: an app that
/// writes code out and loads it while running looks like a harmful one. (Slint's Android
/// backend still loads its own small Java helper from memory, in every build.)
#[cfg(debug_assertions)]
static INSTALLER_DEX: &[u8] = include_bytes!("../android/installer.dex");
/// The classes loaded from it, by name ("Installer", "Working"...).
static CLASSES: Mutex<Vec<(&'static str, Global<JClass<'static>>)>> = Mutex::new(Vec::new());
/// What loads them: the package's own code where the package carries it (a package
/// finished by `scripts/android-finish.py`, where Android itself must find the
/// service), else, in a debug build only, the file above, written out and loaded.
static LOADER: OnceLock<Global<JObject<'static>>> = OnceLock::new();

/// One of Crumpet Market's own Java classes, loaded once.
fn our_class(env: &mut Env, activity: &JObject, name: &'static str) -> jni::errors::Result<Global<JClass<'static>>> {
    if let Some((_, class)) = CLASSES.lock().unwrap().iter().find(|(known, _)| *known == name) {
        return env.new_global_ref(class);
    }
    let loader = match LOADER.get() {
        Some(loader) => loader,
        None => {
            let made = make_loader(env, activity)?;
            LOADER.get_or_init(|| made)
        }
    };
    let full = env.new_string(format!("io.github.andrewgbest.bilby.{name}"))?;
    let class = env
        .call_method(
            loader,
            jni_str!("loadClass"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
            &[JValue::Object(&full)],
        )?
        .l()?;
    let class = JClass::cast_local(env, class)?;
    let class = env.new_global_ref(class)?;
    CLASSES.lock().unwrap().push((name, env.new_global_ref(&class)?));
    Ok(class)
}

/// Where an install or a removal stands with Android, for the page to say while it
/// waits (see `asking`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asking {
    /// Nothing is waiting on the person.
    Nothing,
    /// Android's setting that lets Crumpet Market install apps is open: once the person
    /// allows it, the install goes on by itself.
    Leave,
    /// Android's own question is on screen.
    OnScreen,
    /// Android's question came while Crumpet Market was away: it waits in a
    /// notification, and comes up when Crumpet Market is back. (So does its setting
    /// that lets Crumpet Market install apps, when that is needed while it is away.)
    Later,
}

static ASKING: Mutex<Asking> = Mutex::new(Asking::Nothing);
/// The person pressed Cancel while Android was asking.
static STOP_ASKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The package the APK last installed held: what the library keeps, to open it, to
/// see it is still there and to remove it. (One install at a time.)
static INSTALLED: Mutex<Option<String>> = Mutex::new(None);

/// What waits on the person, if anything.
pub fn asking() -> Asking {
    *ASKING.lock().unwrap()
}

/// Cancel pressed: whatever Android is asking about is given up.
pub fn stop_asking() {
    if asking() != Asking::Nothing {
        STOP_ASKING.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

/// The package the APK just installed held ("org.example.app"), once: taken by
/// whoever records the install.
pub fn take_installed_package() -> Option<String> {
    INSTALLED.lock().unwrap().take()
}

/// Wait for Android's answer about session `session` (an install or a removal),
/// nudging it on the way: a question that waited for Crumpet Market to be on screen
/// is shown when it is. `Ok(0)` is done; `Ok(other)` is PackageInstaller's status.
fn await_answer(env: &mut Env, activity: &JObject, class: &JClass, session: i32) -> jni::errors::Result<Result<i32>> {
    let started = std::time::Instant::now();
    STOP_ASKING.store(false, std::sync::atomic::Ordering::SeqCst);
    let answer = loop {
        // The session thrown away, and Android's question and its notification with it.
        let give_up = |env: &mut Env| {
            with_activity_now(env, activity, |env, activity| {
                env.call_static_method(
                    class,
                    jni_str!("cancel"),
                    jni_sig!("(Landroid/app/Activity;I)V"),
                    &[JValue::Object(activity), JValue::Int(session)],
                )
                .map(|_| ())
            })
        };
        if STOP_ASKING.swap(false, std::sync::atomic::Ordering::SeqCst) {
            give_up(env)?;
            break Err(Error::Cancelled);
        }
        let status = with_activity_now(env, activity, |env, activity| {
            env.call_static_method(
                class,
                jni_str!("nudge"),
                jni_sig!("(Landroid/app/Activity;I)I"),
                &[JValue::Object(activity), JValue::Int(session)],
            )?
            .i()
        })?;
        *ASKING.lock().unwrap() = match status {
            -2 => Asking::Later,
            -1 => Asking::OnScreen,
            _ => Asking::Nothing,
        };
        match status {
            // Not answered yet, or the person is being asked.
            -999 | -1 | -2 if started.elapsed() < std::time::Duration::from_secs(30 * 60) => {
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            // Nobody waits for the answer any more: left there, the question could still
            // be answered, and the app installed without the library knowing of it.
            -999 | -1 | -2 => {
                give_up(env)?;
                break Err(Error::Unsupported("Android gave no answer.".to_string()));
            }
            // Turned down on Android's screen.
            3 => break Err(Error::Cancelled),
            other => break Ok(other),
        }
    };
    *ASKING.lock().unwrap() = Asking::Nothing;
    Ok(answer)
}

/// Install an APK through Android's own installer, which asks the person first, and
/// wait for the answer: `Ok` once it is installed. Where Crumpet Market is not yet allowed to
/// install apps, Android's setting for that is opened, and the install goes on once
/// the person has allowed it there.
/// [Run on the Lab's Android 13-17 phone and Google TV images.]
pub fn install_apk(apk: &std::path::Path) -> Result<()> {
    let app = here().ok_or_else(|| Error::Unsupported("Android is not ready to install things yet.".to_string()))?;
    let failed = |what: &str| Error::Unsupported(format!("Android could not install it: {what}"));
    // What Android answered, or what went wrong on the way to asking it.
    let asked = with_java(&app, |env, activity| -> jni::errors::Result<Result<()>> {
        let class = &our_class(env, activity, "Installer")?; // (not shown)
        let allowed = |env: &mut Env| -> jni::errors::Result<bool> {
            with_activity_now(env, activity, |env, activity| {
                env.call_static_method(
                    class,
                    jni_str!("allowed"),
                    jni_sig!("(Landroid/app/Activity;Z)Z"),
                    &[JValue::Object(activity), JValue::Bool(false)],
                )?
                .z()
            })
        };
        if !allowed(env)? {
            // Android's setting is opened once; the person allows it there and comes
            // back, and the install carries on (it stopped there, and had to be
            // downloaded again). Opened only while Crumpet Market is on screen: from
            // behind, Android blocks it ("Background activity launch blocked") and the
            // page said "Allow installs on the screen that opened" over no screen at
            // all, for good (retest 4, Google TV, Home pressed during the download).
            // Until the person is back it waits for them, as an install question does.
            let front = |env: &mut Env| -> jni::errors::Result<bool> {
                env.call_static_method(class, jni_str!("foreground"), jni_sig!("()Z"), &[])?.z()
            };
            STOP_ASKING.store(false, std::sync::atomic::Ordering::SeqCst);
            let mut started = std::time::Instant::now();
            let mut opened = false;
            let mut given = false;
            // (Away: as long as an install question waits. Opened: 15 minutes from then.)
            while started.elapsed() < std::time::Duration::from_secs(if opened { 15 * 60 } else { 30 * 60 }) {
                if STOP_ASKING.swap(false, std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                if allowed(env)? {
                    given = true;
                    break;
                }
                if !opened && front(env)? {
                    with_activity_now(env, activity, |env, activity| {
                        env.call_static_method(
                            class,
                            jni_str!("allowed"),
                            jni_sig!("(Landroid/app/Activity;Z)Z"),
                            &[JValue::Object(activity), JValue::Bool(true)],
                        )
                        .map(|_| ())
                    })?;
                    opened = true;
                    started = std::time::Instant::now();
                }
                *ASKING.lock().unwrap() = if opened { Asking::Leave } else { Asking::Later };
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            *ASKING.lock().unwrap() = Asking::Nothing;
            if !given {
                return Ok(Err(crumpet_fetch::told::Told::new(
                    "Allow Crumpet Market to install apps, then try again.",
                )
                .detail(
                    "Android lets an app install others only once you allow it, in Android's settings for that app.",
                )
                .into()));
            }
        }
        *INSTALLED.lock().unwrap() = None;
        let path = env.new_string(apk.to_string_lossy())?;
        // Which app it is, kept for the library: the package Android knows it by.
        let package = env
            .call_static_method(
                class,
                jni_str!("packageOf"),
                jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(activity), JValue::Object(&path)],
            )
            .and_then(|value| value.l())
            .ok()
            .and_then(|text| JString::cast_local(env, text).ok())
            .and_then(|text| text.try_to_string(env).ok())
            .unwrap_or_default();
        env.exception_clear();
        let session = env
            .call_static_method(
                class,
                jni_str!("install"),
                jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)I"),
                &[JValue::Object(activity), JValue::Object(&path)],
            )?
            .i()?;
        // The person is asked by Android; their answer, and then Android's, come later.
        let other = match await_answer(env, activity, class, session)? {
            Ok(0) => {
                *INSTALLED.lock().unwrap() = Some(package).filter(|package| !package.is_empty());
                return Ok(Ok(()));
            }
            Ok(other) => other,
            Err(e) => return Ok(Err(e)),
        };
        let said = said_of(env, class, session);
        // No room: the way on is to make some, one press away.
        if other == 6 {
            use crumpet_fetch::told::{Action, Told, NAME};
            return Ok(Err(Told::new(format!("Free some room to install {NAME}."))
                .plain("Free some room to install this.")
                .detail("Android says there is not enough room on the device.")
                .action(Action::FreeRoom)
                .into()));
        }
        Ok(Err(Error::Unsupported(match other {
            5 => "An app of the same name, signed by someone else, is already installed.".to_string(),
            7 => "Android says it is not made for this device.".to_string(),
            _ if !said.is_empty() => format!("Android could not install it: {said}"),
            _ => format!("Android could not install it (status {other})."),
        })))
    });
    asked.map_err(|e| failed(&in_short(&e)))?
}

/// What Android said of a session, when it said anything.
fn said_of(env: &mut Env, class: &JClass, session: i32) -> String {
    let said = env
        .call_static_method(class, jni_str!("message"), jni_sig!("(I)Ljava/lang/String;"), &[JValue::Int(session)])
        .and_then(|value| value.l())
        .ok()
        .and_then(|text| JString::cast_local(env, text).ok())
        .and_then(|text| text.try_to_string(env).ok())
        .unwrap_or_default();
    // Trouble asking for the words must not hide what the number says.
    env.exception_clear();
    said
}

/// Remove an app through Android, which asks the person first, and wait for the
/// answer. `Ok` only once Android says it is gone and its package manager agrees:
/// the store said "removed" over an app that stayed.
/// [Run on the Lab's Android 15 and 16 phone images.]
pub fn uninstall(package: &str) -> Result<()> {
    let app = here().ok_or_else(|| Error::Unsupported("Android is not ready yet.".to_string()))?;
    let asked = with_java(&app, |env, activity| -> jni::errors::Result<Result<()>> {
        let class = &our_class(env, activity, "Installer")?; // (not shown)
        let name = env.new_string(package)?;
        let session = env
            .call_static_method(
                class,
                jni_str!("uninstall"),
                jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)I"),
                &[JValue::Object(activity), JValue::Object(&name)],
            )?
            .i()?;
        match await_answer(env, activity, class, session)? {
            Ok(0) => Ok(Ok(())),
            Ok(other) => {
                let said = said_of(env, class, session);
                Ok(Err(Error::Unsupported(if said.is_empty() {
                    format!("Android did not remove it (status {other}).")
                } else {
                    format!("Android did not remove it: {said}")
                })))
            }
            Err(e) => Ok(Err(e)),
        }
    });
    asked.map_err(|e| Error::Unsupported(format!("Android could not remove it: {}", in_short(&e))))??;
    // Android said so; its package manager is asked too.
    match has_package(package) {
        Some(true) => Err(Error::Unsupported("Android still has it installed.".to_string())),
        _ => Ok(()),
    }
}

/// Can this installed app be started (it has an entry in the launcher, or a TV's)?
pub fn can_launch(package: &str) -> bool {
    launch_or_look(package, false).unwrap_or(false)
}

/// Start an installed app, the way its launcher entry does.
pub fn launch(package: &str) -> Result<()> {
    match launch_or_look(package, true) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Error::Unsupported("It has nothing to open: Android lists no way to start it.".to_string())),
        Err(e) => Err(Error::Unsupported(format!("Android could not open it: {}", in_short(&e)))),
    }
}

fn launch_or_look(package: &str, start: bool) -> jni::errors::Result<bool> {
    let app = here().ok_or(jni::errors::Error::JavaException)?;
    with_java(&app, |env, activity| {
        let class = &our_class(env, activity, "Installer")?; // (not shown)
        let name = env.new_string(package)?;
        env.call_static_method(
            class,
            jni_str!("launch"),
            jni_sig!("(Landroid/app/Activity;Ljava/lang/String;Z)Z"),
            &[JValue::Object(activity), JValue::Object(&name), JValue::Bool(start)],
        )?
        .z()
    })
}

/// The device's features, as its package manager lists them
/// ("android.software.leanback", "android.hardware.camera"); empty where Android
/// could not be asked.
pub fn features() -> Vec<String> {
    let Some(app) = here() else { return Vec::new() };
    with_java(&app, |env, activity| {
        let class = our_class(env, activity, "Installer")?; // (not shown)
        let all = env
            .call_static_method(
                &class,
                jni_str!("features"),
                jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"),
                &[JValue::Object(activity)],
            )?
            .l()?;
        JString::cast_local(env, all)?.try_to_string(env)
    })
    .map(|all| all.lines().map(String::from).collect())
    .unwrap_or_default()
}

/// Is this app installed and switched on? (Google Play: a device without it, or with
/// it switched off, cannot be handed an app to install.) `false` when Android could
/// not be asked.
pub fn enabled(package: &str) -> bool {
    let Some(app) = here() else { return false };
    with_java(&app, |env, activity| {
        let class = &our_class(env, activity, "Installer")?; // (not shown)
        let name = env.new_string(package)?;
        env.call_static_method(
            class,
            jni_str!("enabled"),
            jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)Z"),
            &[JValue::Object(activity), JValue::Object(&name)],
        )?
        .z()
    })
    .unwrap_or(false)
}

/// Something is downloading or installing: Android is told, with a notification, so
/// that it does not freeze Crumpet Market when the person leaves it (Android 14 and
/// newer do so within seconds). `percent` below 0 when there is no count. The first
/// time, Android 13 and newer ask the person's leave for notifications.
pub fn working(title: &str, text: &str, percent: i32) {
    static ASKED_LEAVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some(app) = here() else { return };
    let _ = with_java(&app, |env, activity| {
        if !ASKED_LEAVE.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let notices = our_class(env, activity, "Notices")?; // (not shown)
            let words = [
                crate::text::l("Downloads and installs"),
                crate::text::l("Installs waiting for you"),
                crate::text::l("Confirm the install"),
                crate::text::l("Android asks whether to install it. Tap to answer."),
            ];
            let mut strings = Vec::new();
            for word in &words {
                strings.push(env.new_string(word.as_str())?);
            }
            env.call_static_method(
                &notices,
                jni_str!("words"),
                jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"),
                &[
                    JValue::Object(&strings[0]),
                    JValue::Object(&strings[1]),
                    JValue::Object(&strings[2]),
                    JValue::Object(&strings[3]),
                ],
            )?;
            env.call_static_method(
                &notices,
                jni_str!("askLeave"),
                jni_sig!("(Landroid/app/Activity;)V"),
                &[JValue::Object(activity)],
            )?;
        }
        let class = our_class(env, activity, "Working")?;
        let (title, text) = (env.new_string(title)?, env.new_string(text)?);
        env.call_static_method(
            &class,
            jni_str!("show"),
            jni_sig!("(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;I)Z"),
            &[JValue::Object(activity), JValue::Object(&title), JValue::Object(&text), JValue::Int(percent)],
        )?;
        Ok(())
    });
}

/// A station or an episode is on, heard or paused: Android is told, with a notification,
/// so that it plays on when the person leaves, and other apps' sound makes way for it.
pub(crate) fn playing(name: &str, line: &str, heard: bool) {
    static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some(app) = here() else { return };
    let _ = with_java(&app, |env, activity| {
        let class = our_class(env, activity, "Playing")?; // (not shown)
        if !TOLD.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let notices = our_class(env, activity, "Notices")?; // (not shown)
            let channel = env.new_string(crate::text::l("Radio and podcasts").as_str())?;
            env.call_static_method(
                &notices,
                jni_str!("playWord"),
                jni_sig!("(Ljava/lang/String;)V"),
                &[JValue::Object(&channel)],
            )?;
            let mut words = Vec::new();
            for word in [crate::text::l("Play"), crate::text::l("Pause"), crate::text::l("Stop")] {
                words.push(env.new_string(word.as_str())?);
            }
            env.call_static_method(
                &class,
                jni_str!("words"),
                jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"),
                &[JValue::Object(&words[0]), JValue::Object(&words[1]), JValue::Object(&words[2])],
            )?;
            env.call_static_method(
                &notices,
                jni_str!("askLeave"),
                jni_sig!("(Landroid/app/Activity;)V"),
                &[JValue::Object(activity)],
            )?;
        }
        let (name, line) = (env.new_string(name)?, env.new_string(line)?);
        env.call_static_method(
            &class,
            jni_str!("show"),
            jni_sig!("(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;Z)Z"),
            &[JValue::Object(activity), JValue::Object(&name), JValue::Object(&line), JValue::Bool(heard)],
        )?;
        Ok(())
    });
}

/// Nothing is on any more.
pub(crate) fn playing_done() {
    let Some(app) = here() else { return };
    let _ = with_java(&app, |env, activity| {
        let class = our_class(env, activity, "Playing")?; // (not shown)
        env.call_static_method(
            &class,
            jni_str!("stop"),
            jni_sig!("(Landroid/app/Activity;)V"),
            &[JValue::Object(activity)],
        )?;
        Ok(())
    });
}

/// What was pressed outside Crumpet Market since this was last asked, on a headset or in
/// the notification: 1 go on, 2 pause, 3 stop.
pub(crate) fn playing_pressed() -> i32 {
    let Some(app) = here() else { return 0 };
    with_java(&app, |env, activity| {
        let class = our_class(env, activity, "Playing")?; // (not shown)
        env.call_static_method(&class, jni_str!("pressed"), jni_sig!("()I"), &[])?.i()
    })
    .unwrap_or(0)
}

/// Is Crumpet Market on screen?
pub fn in_front() -> bool {
    let Some(app) = here() else { return false };
    with_java(&app, |env, activity| {
        let class = our_class(env, activity, "Installer")?; // (not shown)
        env.call_static_method(&class, jni_str!("foreground"), jni_sig!("()Z"), &[])?.z()
    })
    .unwrap_or(false)
}

/// Nothing is under way any more: the notification goes.
pub fn work_done() {
    let Some(app) = here() else { return };
    let _ = with_java(&app, |env, activity| {
        let class = our_class(env, activity, "Working")?;
        env.call_static_method(
            &class,
            jni_str!("stop"),
            jni_sig!("(Landroid/app/Activity;)V"),
            &[JValue::Object(activity)],
        )?;
        Ok(())
    });
}

/// The Java machine Crumpet Market runs in, for Crumpet Kit's quiet sounds of moving about.
pub fn java() -> Option<jni::JavaVM> {
    // SAFETY: the machine the running app was started with, there for as long as it runs.
    here().map(|app| unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) })
}

/// The music's player, once there is one, to be told what only Android says.
static MUSIC: std::sync::Mutex<Option<std::sync::mpsc::Sender<crate::music::Say>>> = std::sync::Mutex::new(None);

/// The app is not on screen. Kept, for a player that begins while it is not: its
/// soundtrack may arrive after the person has gone.
static AWAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn tell_music(player: std::sync::mpsc::Sender<crate::music::Say>) {
    let mut music = MUSIC.lock().unwrap();
    let _ = player.send(crate::music::Say::Away(AWAY.load(std::sync::atomic::Ordering::SeqCst)));
    *music = Some(player);
}

/// What Android says of the app's window: whether it is the one on screen, and that
/// somebody touched it or pressed a key.
pub(crate) fn happened(event: &slint::android::android_activity::PollEvent) {
    use crate::music::Say;
    use slint::android::android_activity::{MainEvent, PollEvent};
    let PollEvent::Main(event) = event else { return };
    let say = match event {
        MainEvent::Pause => Say::Away(true),
        MainEvent::Resume { .. } => Say::Away(false),
        MainEvent::InputAvailable => Say::Touched,
        _ => return,
    };
    let music = MUSIC.lock().unwrap();
    if let Say::Away(away) = say {
        AWAY.store(away, std::sync::atomic::Ordering::SeqCst);
    }
    if let Some(player) = &*music {
        let _ = player.send(say);
    }
}

/// Is another app playing music (or a film) just now?
pub(crate) fn music_elsewhere() -> bool {
    let Some(app) = here() else { return false };
    with_java(&app, |env, activity| {
        let name = env.new_string("audio")?; // (not shown)
        let audio = env
            .call_method(
                activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        env.call_method(&audio, jni_str!("isMusicActive"), jni_sig!("()Z"), &[])?.z()
    })
    .unwrap_or(false)
}

/// Let Android's own keyboard come up over Crumpet Market, or keep it away: on a TV,
/// in the TV layout, the layout's own keyboard is for the remote, and Android's came up
/// over it and took the letters (Gboard on Google TV). A real keyboard types either way.
pub fn system_keyboard(allowed: bool) {
    let Some(app) = here() else { return };
    let _ = with_java(&app, |env, activity| {
        let class = our_class(env, activity, "Installer")?; // (not shown)
        env.call_static_method(
            &class,
            jni_str!("systemKeyboard"),
            jni_sig!("(Landroid/app/Activity;Z)V"),
            &[JValue::Object(activity), JValue::Bool(allowed)],
        )?;
        Ok(())
    });
}

/// The package's own class loader, which has Crumpet Market's Java in it once
/// `scripts/android-finish.py` has finished the package. In a debug build that was not
/// finished, what `unfinished_loader` makes instead.
fn make_loader(env: &mut Env, activity: &JObject) -> jni::errors::Result<Global<JObject<'static>>> {
    let own = env.call_method(activity, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?.l()?;
    let probe = env.new_string("io.github.andrewgbest.bilby.Installer")?;
    let found = env.call_method(
        &own,
        jni_str!("loadClass"),
        jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
        &[JValue::Object(&probe)],
    );
    if found.is_ok() && env.exception_occurred().is_none() {
        return env.new_global_ref(own);
    }
    // Not in the package (built by cargo-apk alone): ClassNotFoundException, cleared.
    env.exception_clear();
    #[cfg(debug_assertions)]
    return unfinished_loader(env, activity);
    #[cfg(not(debug_assertions))]
    Err(jni::errors::Error::JavaException)
}

/// For trying a debug build without finishing its package (`cargo apk run`): the Java
/// part written beside the app's own code, read-only (Android refuses one that can be
/// written to), and loaded from there. Never in a release (see `INSTALLER_DEX`).
#[cfg(debug_assertions)]
fn unfinished_loader(env: &mut Env, activity: &JObject) -> jni::errors::Result<Global<JObject<'static>>> {
    let dir = env.call_method(activity, jni_str!("getCodeCacheDir"), jni_sig!("()Ljava/io/File;"), &[])?.l()?;
    let dir_path = env.call_method(&dir, jni_str!("getAbsolutePath"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
    let dir_path: String = JString::cast_local(env, dir_path)?.try_to_string(env)?;
    let dex = std::path::Path::new(&dir_path).join("bilby-installer.dex");
    // Written afresh each start: the file in the app is the one to trust.
    let _ = std::fs::remove_file(&dex);
    if std::fs::write(&dex, INSTALLER_DEX).is_err() {
        return Err(jni::errors::Error::JavaException);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dex, std::fs::Permissions::from_mode(0o444));
    }
    let dex_path = env.new_string(dex.to_string_lossy())?;
    let opt_dir = env.new_string(&dir_path)?;
    let parent =
        env.call_method(activity, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?.l()?;
    let loader = env.new_object(
        jni_str!("dalvik/system/DexClassLoader"),
        jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/ClassLoader;)V"),
        &[
            JValue::Object(&dex_path),
            JValue::Object(&opt_dir),
            JValue::Object(&JObject::null()),
            JValue::Object(&parent),
        ],
    )?;
    env.new_global_ref(loader)
}

/// Is this package installed? `None` when Android could not be asked. Android shows an
/// app only the packages it may see: an app store may see them all
/// (`QUERY_ALL_PACKAGES`, in the manifest), without which every one is "not found".
pub fn has_package(name: &str) -> Option<bool> {
    let app = here()?;
    let asked = with_java(&app, |env, activity| {
        let manager = env
            .call_method(
                activity,
                jni_str!("getPackageManager"),
                jni_sig!("()Landroid/content/pm/PackageManager;"),
                &[],
            )?
            .l()?;
        let package = env.new_string(name)?;
        let found = env.call_method(
            &manager,
            jni_str!("getPackageInfo"),
            jni_sig!("(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;"),
            &[JValue::Object(&package), JValue::Int(0)],
        );
        // Not installed: Android throws "NameNotFoundException", which is the answer. It
        // is looked at and cleared here: left to be caught on the way out, every app
        // that is not there would cost a stack trace put into words.
        let Some(thrown) = env.exception_occurred() else { return found.map(|_| Some(true)) };
        env.exception_clear();
        let missing =
            env.is_instance_of(&thrown, jni_str!("android/content/pm/PackageManager$NameNotFoundException"))?;
        // Any other trouble says nothing either way.
        Ok(missing.then_some(false))
    });
    asked.ok().flatten()
}
