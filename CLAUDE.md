# Crumpet Market

An app store that only shows what runs on the device. Rust workspace, Slint interface.
Start with `docs/DEVELOPMENT.md` (code map, running, testing) and `CONTRIBUTING.md`
(how the code and comments are written). This file is only what those do not make
obvious and what has gone wrong before.

## While working

`python3 scripts/quick.py` runs the tests that go with the files you changed (`--list` only
says which). After a failure run that test alone. Changing only a test builds in seconds;
anything in `src/` or `ui/` builds the app again, about two minutes and 12 GB of memory, so
gather your edits before building, and never run two builds at once.

## Check before saying something is done

Once, after the last edit, with the output in a file:

```sh
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
python3 scripts/i18n.py --check && python3 scripts/changelog.py --check
scripts/screen-reader.sh
```

The first line takes half an hour or so, most of it building. The last asks a real screen
reader (AT-SPI, Linux) for Crumpet Market's buttons, as CI does; it is not part of `cargo test`, and a renamed button has failed
CI on main through it. `cargo test -p crumpet-market --test ui <name>` runs one interface test.
If it can be seen or pressed, also look at it in the real app:
`scripts/try.sh out.png --demo ...` (or the `/try-it` skill), then read the picture.

## Things that have broken a release or CI

- **Android-only code is not compiled on a desktop.** `android_main` in
  `crates/app/src/lib.rs` builds `Options` and `Dirs` by hand. After changing either,
  build it: in `crates/app`, `cargo apk build --lib` (see `docs/ANDROID.md`). CI does
  this too, but only after a push.
- **Tests run on Linux, Windows and macOS.** A test that needs something only one
  system has (Flatpak, a `.desktop` file, `python3`, a colon in a file name) is marked
  `#[cfg(target_os = "linux")]` or `#[cfg(unix)]`.
- **Every text on screen exists in twelve languages.** New or changed text in a
  `.slint` file (`@tr`) or passed through `l(...)` in Rust needs
  `python3 scripts/i18n.py` and then a translation in each `crates/app/i18n/<lang>.json`.
  A one-word Rust text must also be listed in `PUT_TOGETHER` in the script. A literal
  that is not for people gets a `(not shown)` comment on its line. The words of the
  shared buttons and fields are Crumpet Kit's, translated in its `i18n/`.
- **`scripts/i18n.py` stops reading a Rust file at the first `#[cfg(test)]`.** Keep
  `#[cfg(test)] mod tests;` at the bottom of a file.
- **A new field in `Dirs` (in Crumpet Fetch) or `Options`** must be added to every literal: the tests'
  `dirs_in`, Fetch's own tests (`winrun`'s), and `android_main`.
- **Imports of items that exist on one system only** carry the same `#[cfg]` as the
  item.
- **`/tmp` here is small and in memory.** Large downloads for a trial go under
  `~/.cache`, not the scratch folder.

## How things are done here

- Crumpet Fetch (`crumpet-fetch`, its own repository at a tag; see the root
  `Cargo.toml` to work on both) decides, `crates/app` shows; `.slint` files hold no logic. Something
  new the interface can do: declare it in `ui/types.slint`, connect it in
  `src/wiring.rs`, write the method on `App` in the module it belongs to.
- **Every layout can do what the others can.** Something new that can be seen or
  pressed is built for the desk, the phone (`details.slint` and the other shared
  files serve both) and the TV (`ui/tv.slint`, reachable with a remote) in the same
  piece of work. `cargo test -p crumpet-market --test parity` fails otherwise;
  `crates/app/tests/tv-owed.txt` says how a TV shows what it shows another way.
- Comments say why, in plain words, and call whoever uses Crumpet Market "the person". Say
  what was not tried, in square brackets, where code was written without running it
  against the real thing.
- Commit subjects are a short sentence about what is different for someone using
  Crumpet Market. A change they would notice also gets a file of its own in `changelog.d/`
  (see its README), not a line in `CHANGELOG.md`: the release joins them.
- Report honestly what was verified and what was not. Trying it in the real app
  counts; passing tests alone often do not.
- **Words are checked for legal trouble.** Text on screen, comments, tests, demo data,
  commit messages, changelogs and docs never present a source as a way to get paid
  things free or to get round a shop, and never use pirated release names or groups
  as examples. Torrents and other people's uploads are described for what they are.
  Read new wording for this before committing.

## Review before asking for a merge

- A change to code is read by a Claude that did not write it before the maintainer is asked
  to merge: `/code-review high`, which follows `REVIEW.md` as it is on `main`. Where that file
  asks for two reviewers, start one for security and one for the tests, with the file as
  their list, and then a third that tries to prove their findings wrong. Words, pictures and
  translations alone need none.
- Mend what is Important, and have the mend read again: mends have faults of their own.
- **A new test must be seen to fail.** Run it once with the fault put back, and say so.
- The pull request says what the review found and what was left, except a security problem,
  which goes to the maintainer in private. It also lists what you decided without asking:
  what, why, and how to undo it.
- A fault that got past the review sharpens a line of `REVIEW.md`, or adds one.

## What needs the maintainer's word

- **Pushing, merging and releasing.** Commit locally, on a branch for anything large,
  then ask. Several approved changes are joined and tested once, together
  (`docs/MERGING.md`). Releases are made with the `/release` skill, only when asked for.
- Changing repository settings, secrets, or the Android signing key.
- Anything that sends the maintainer's details, or a real review or sign-in, to an
  outside service.
