# Crumpet Market on Android

The same package serves phones, tablets and TVs. There is one for 64-bit ARM processors
and one for [32-bit ARM](#32-bit-devices), alike but for that. It is the same Rust program
as on a desktop, running inside a single Android activity, with the phone layout on a
phone and the TV layout on a TV.

Crumpet Market is a new app on Android (`io.github.oncrumpet.market`), installed beside
Bilby, as it was called until 0.5.2, where that is there. Nothing comes across from
Bilby: the library, the favourites and the settings start empty, and a sign-in is made
again. (On a computer Bilby's folders are moved; Android keeps each app's files from
every other app.)

## What works

| | State |
|---|---|
| Starting, searching, opening an app's page | Run in the Lab's emulators: Android 13 to 17 phones, a tablet, a foldable, Android TV and Google TV |
| The layout | The phone layout on a phone, the TV layout on a TV (Android's own word: its leanback or television feature), the desktop layout on a wide screen |
| F-Droid and Google Play as sources | Shown. Google Play is handed over to; Crumpet Market does not search it. A device without Google Play (a plain Android) is offered none of its apps |
| Opening a link or another store's page | Through Android's own "view" request (`crates/app/src/android.rs`) |
| Installing a downloaded `.apk` | Through Android's own installer, which asks the person each time. Where Crumpet Market may not install apps yet, Android's setting for that opens, and the install goes on once it is allowed |
| Leaving while it downloads | A notification stays while anything downloads or installs (a foreground service), so Android does not freeze Crumpet Market. Android's question about an install that comes while Crumpet Market is away waits in a notification, and comes up when Crumpet Market is back |
| Closing it while it downloads | Swiped away from the recent apps, or its window made anew by Android (the device's language is changed): the download goes on with its notification, the app is written into the library when it is done, and the next window takes up what is still under way (`crates/app/src/carried.rs`). Not tried on a device |
| Android's backup | Switched off, to the cloud and to a new phone: the app's files hold the person's sign-ins |
| Opening and uninstalling an app | Through Android: its launcher entry (a TV's own first), and Android's own question before it is removed. The library lets an app go only once Android has removed it, and follows what was removed in Android's settings |
| The TV's keyboard | In the TV layout, Android's own keyboard is kept away: the layout has one for the remote, and a real keyboard types as well |
| Sounds | The quiet sounds of moving about, through Android's own player. On a TV they are on from the start |
| Music | On quietly from the start on a TV, off on a phone. Through an `AudioTrack` of its own; silent while another app is on screen, and it does not begin where another app is already playing. Tried in an emulator of Android 17, in the TV layout |
| Radio and podcasts | Through an `AudioTrack` of their own. They play on when the person leaves: a second foreground service keeps a notification with Pause and Stop, which Android also shows on the lock screen and gives to a headset's buttons. They stop for a call and for another app that plays, and end when Crumpet Market is swiped away. Tried in an emulator of Android 14, in the phone layout: real stations and episodes, leaving, the screen off, the notification's and a headset's Pause, going on after a restart. Not with a call, on a TV, before Android 14, or by ear |
| A real phone or a real TV | Not tried |

**Google Play Protect currently refuses to install or update Crumpet Market** on
devices with Google's services, saying "Harmful app blocked. This app can install
potentially harmful apps without your permission." Installing apps is what a store is
for, but it does not do so without permission: every install goes through Android's own
installer, which asks. Seen in December 2026 in the Lab's phone (Android 17) and Google
TV images, for 0.10.0 to 0.10.4. Google holds it against the app's id
(`io.github.oncrumpet.market`): an almost empty app with that id is refused, and this
one under another id is not. A copy already installed kept working.

## Build it

You need the Android SDK and NDK, `cargo-apk`, and a current Rust (`rustup update`): a
release package built with Rust 1.97 closed as it started in an Android 17 emulator, and
the same code built with 1.101 opened.

```sh
rustup target add aarch64-linux-android
cargo install cargo-apk --locked

# With the SDK's command-line tools:
sdkmanager "ndk;30.0.16248370" "platforms;android-36" "build-tools;34.0.0"

export ANDROID_HOME="$HOME/Android/Sdk"
export ANDROID_NDK_ROOT="$ANDROID_HOME/ndk/30.0.16248370"
```

The NDK version matters: the drawing library underneath (Skia) comes ready-built
against that one and no older one.

Then, from `crates/app`:

```sh
cargo apk build --lib            # a debug package, signed with the debug key
cargo apk run --lib              # build, install on the connected device and start it
```

CI builds with `cargo-apk` 0.10.0.

For an emulator on a PC, add `--target x86_64-linux-android` (and the Rust target of
the same name).

Then finish the package, as a release does:

```sh
python3 ../../scripts/android-finish.py ../../target/debug/apk    # signed with the debug key
```

cargo-apk cannot write everything the manifest needs: the TV banner (without it a
TV's home screen shows an empty tile), the foreground services that keep a
download and what is listened to going when the person leaves, and that Android's backup leaves the app out. `scripts/android-finish.py` takes the manifest
cargo-apk wrote, adds those, packages it again and puts the Java part in as the
package's own code. A debug package built by cargo-apk alone still works, without the
banner, the services and the word to the backup: it loads the Java part from a file it
writes out. A release build has no such way in, and must be finished. (`--strip` makes
a debug build small enough to copy about.)

The package's settings (its name, permissions, the launcher entries for a phone and
for a TV's home screen) are in `crates/app/Cargo.toml` under
`[package.metadata.android]`. Its icon and TV banner are in `packaging/android/res`.

The small part that has to be Java (Android's installer, opening and removing apps,
the notifications and their services, the sounds) is `crates/app/android/java`, built
into `crates/app/android/installer.dex`, which is committed so that building needs no
Java. After changing the source, rebuild it with `scripts/android-dex.sh`; CI checks
that the two still match.

## 32-bit devices

Many TV sticks and boxes run a 32-bit Android (`armeabi-v7a`), most Fire TV sticks among
them, and say of the 64-bit package that it is not made for the device. The package for
them is `crumpet-market-…-android-armv7.apk`, in releases after 0.11.0. (The newest Fire TV sticks run Vega OS,
which is not Android and takes neither.)

It is the same program, but takes longer to build: Slint's Android backend always draws
with Skia, which comes ready-built for 64-bit ARM and x86_64 only, so here Skia is built
from its source. The whole package then takes about 45 minutes of one processor core. It
needs `git`, Python 3, and `ninja` and `gn` (on Debian and Ubuntu the packages
`ninja-build` and `generate-ninja`):

```sh
rustup target add armv7-linux-androideabi
scripts/skia-source.sh ~/.cache/skia-source         # Skia's source, about 1 GB
export FORCE_SKIA_BUILD=1 SKIA_SOURCE_DIR="$HOME/.cache/skia-source"
export SKIA_GN_COMMAND=/usr/bin/gn SKIA_NINJA_COMMAND=/usr/bin/ninja
export ANDROID_NDK="$ANDROID_NDK_ROOT"
# The headers are read with the NDK's own compiler library: libclang 18 is too old for them.
export LIBCLANG_PATH="$ANDROID_NDK_ROOT/toolchains/llvm/prebuilt/linux-x86_64/lib"
cd crates/app
cargo apk build --lib --target armv7-linux-androideabi
```

To try it without such a device: Google's Android 11 emulator image for PCs
(`system-images;android-30;google_apis;x86_64`) translates 32-bit ARM. Install the
package with `adb install --abi armeabi-v7a`. Its slimmer `google_atd` image lists
`armeabi-v7a` too, but cannot run it.

## How it differs from the desktop program

- The entry point is `android_main` in `crates/app/src/lib.rs`, not `main.rs`. It
  names the folders Crumpet Market may use (the app's own storage) and builds the same
  `Options` the desktop program does. **It is only compiled for Android**, so a
  change to `Options` or `Dirs` that compiles on a desktop can still break it; CI
  builds the Android library on every push to catch that.
- There is no sign-in window, no system tray, and none of Crumpet Market's own torrent
  client. (The `crumpet-fetch` command is Crumpet Fetch's, and is not released for
  Android.)
- There is no system keyring of the kind a desktop has: sign-ins are kept in the
  app's own storage, which Android keeps from other apps.
- Crumpet Fetch is built in with its real network client. On its own, Fetch must also
  keep compiling for Android without it (`--no-default-features` on `crumpet-fetch`),
  which Fetch's CI checks.

## Releases

The `Release` workflow builds the package and signs it with the project's key, which
is kept in the repository's secrets (`ANDROID_KEYSTORE_BASE64`,
`ANDROID_KEYSTORE_PASSWORD`). It is signed in a job of its own (`sign-android`), on a
machine that runs only Android's own tools: a build runs every library's own build
script, and a later step on the same machine is not out of their reach. Without the key the release goes ahead with no Android
package. A package signed with a different key cannot update an installed one, so the
key must not be replaced.
