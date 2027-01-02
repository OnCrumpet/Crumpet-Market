---
name: newer-fetch
description: Build Market on a newer Crumpet Fetch or Crumpet Kit.
---

# Move Market to a newer Crumpet Fetch or Kit

1. **Which commit:** a tag, or a commit that is in that repository's `main`. Never a branch,
   and never one older than `Cargo.toml` names now. A release needs a tag (the `release` skill).
2. **Name it everywhere.** For Fetch in the root `Cargo.toml`: every `crumpet-fetch…` line,
   and `librqbit-tracker-comms` under `[patch.crates-io]`, which Fetch carries. `tag = "v…"`
   or `rev = "<the whole commit>"`. For Kit: its one line.
3. **The lock file:**
   `cargo update -p crumpet-fetch -p crumpet-fetch-accounts -p crumpet-fetch-install -p crumpet-fetch-listen -p crumpet-fetch-signin -p librqbit-tracker-comms`
   (or `-p crumpet-kit`). Look at `git diff Cargo.lock`: what Fetch or Kit did not
   change should not move. Cargo likes to move the `windows-sys` under `winapi-util`: put that
   line back, and `cargo metadata --locked >/dev/null` says whether the file still holds.
4. `python3 scripts/pins.py` says whether both name one commit, and not an older one.
5. **Its texts are translated here.** `python3 scripts/i18n.py` lists those of every change
   in Fetch since; put them in with the `words` skill.
6. **Build everything, tests too:** `cargo clippy --workspace --all-targets -- -D warnings`.
   What usually breaks: a new field in a struct of Fetch's that the tests or `android_main`
   build by hand (`Dirs`), a new method of `Host` (`src/askpass.rs`, `tests/ui/outside.rs`),
   and a new case of an enum. `android_main` is not compiled
   here: read it, or `cargo apk build --lib` in `crates/app`.
7. What is new in Fetch's `changelog.d/` or `CHANGELOG.md` and shows in Market gets a file in
   `changelog.d/` here.

To work on both at once, see the comment in `Cargo.toml` about `.cargo/config.toml`. That
file is never committed.
