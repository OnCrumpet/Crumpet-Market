---
name: release
description: Release a new version of Crumpet Market - the Crumpet Fetch tag it is built on, changelog, version, CI, the Release workflow, and checking what was published. Only when the maintainer asks for a release.
disable-model-invocation: true
argument-hint: "[version, like 0.1.41; default: the next patch version]"
---

# Release Crumpet Market

Version asked for: `$ARGUMENTS` (if empty, the patch version after the one in
`Cargo.toml`).

A published release and its tag cannot be changed or removed afterwards (the
repository makes them immutable). If something is wrong after publishing, the fix is a
new version. So stop and say so at the first step that fails; never retry by deleting.

1. **Start clean.** On `main`, up to date with `origin/main`, nothing uncommitted. If
   there is unreleased work on another branch, ask before going on.
2. **Crumpet Fetch first.** The store is built from a tag of Crumpet Fetch, named
   under `[workspace.dependencies]` in the root `Cargo.toml` (once for each of Fetch's
   crates). A release is never built from a branch or from a `[patch]`: if those lines
   say `branch = …`, or the store needs anything of Fetch's that no tag has yet, Fetch
   is tagged and released first. In a checkout of Fetch, on its `main`: its own
   checks pass, its changelog and `version` say the new version, then push the tag
   `vA.B.C` (its Release workflow starts from the tag and publishes the
   `crumpet-fetch` command). That is a push and a release too: ask before it, as for
   this one. Then here: write `tag = "vA.B.C"` on every Fetch line in `Cargo.toml`,
   run `cargo update -p crumpet-fetch -p crumpet-fetch-accounts -p crumpet-fetch-install -p crumpet-fetch-signin`
   so `Cargo.lock` follows, and make sure no `.cargo/config.toml` is pointing Cargo
   at a copy beside this one (`git status --ignored` shows it). Commit that by itself.
   If Fetch's tag is already the one named and nothing newer is needed, say so and go on.
3. **Changelog.** Nobody writes under "Unreleased" by hand: each change left a file
   of its own in `changelog.d/`. `python3 scripts/changelog.py --check` first, then
   `python3 scripts/changelog.py --release X.Y.Z` joins every waiting change (those
   files, and any lines still under "Unreleased") under a new heading
   `## X.Y.Z (YYYY-MM-DD)` in `CHANGELOG.md` and removes the files, leaving the
   folder's README. Then read the new section: put related lines together, and compare
   with `git log <last tag>..HEAD`, adding anything a person using Crumpet Market would
   notice that is missing, a newer Fetch among them where it changes what they see.
   This section becomes the release's notes.
4. **Version.** Change `version` under `[workspace.package]` in `Cargo.toml`, then
   `cargo update --workspace --offline` so `Cargo.lock` follows.
5. **Check.** The full check from `CLAUDE.md`, and build the Android library
   (`cargo apk build --lib` in `crates/app`), because the release builds it signed.
6. **Commit** as `Version X.Y.Z` on a branch, push that, and open a pull request: main takes
   nothing else once the merge queue is on (`docs/MERGING.md`).
7. **Wait for CI** on it: `gh run list --workflow ci.yml --commit <sha>`, then
   `gh run watch <id>`. Every job must pass. Then it goes through the queue, which tries it
   once more as main will be. Nothing else goes into the queue until the release is out.
8. **Look that main is still the version's merge:** `git fetch origin main`, then
   `git log -3 --first-parent origin/main`. If anything came after it, stop and ask: it would be
   released without being in the notes.
   **Start the release:** `gh workflow run release.yml --ref main -f version=vX.Y.Z`,
   then watch it. It checks the version against `Cargo.toml`, builds Linux, Windows,
   macOS and Android, and publishes.
9. **Look at what was published:** `gh release view vX.Y.Z`. There should be twelve
   files: two AppImages (x86_64 and aarch64), the Windows `.exe`, the macOS `.dmg`, the
   two Android `.apk` files (arm64 and armv7), five archives of the program (Linux on x86_64, on aarch64 and with
   musl, Windows, macOS), and `SHA256SUMS` (the command-line tool comes with Crumpet
   Fetch's own releases). The notes should be the changelog section. Say so plainly if the `.apk` files are missing (the signing key was not
   available) or anything else differs.
   The run also keeps an artifact `packages`: the winget, Scoop and AUR files filled in
   for this version. Submitting them is the maintainer's (`docs/PACKAGES.md`).
10. **Report** the link, which tag of Crumpet Fetch it was built on, what passed, and
    anything that needed fixing on the way.
