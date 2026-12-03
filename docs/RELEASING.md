# Where Bilby is published, and setting each place up

A release (`/release`, or a `v*` tag) builds every file on GitHub and attaches it to a
GitHub release. That stays the main place. From there, Bilby goes to the places below.
Each needs an account of the maintainer's once; after that, most follow each release
by themselves.

| Where | For | Once set up |
|---|---|---|
| GitHub releases | Everything | Every release, as now |
| SignPath | Signing the Windows programs | Every release, once its token is a secret |
| winget | Windows | Every release, once the first version is listed and its token is a secret |
| Scoop (own bucket) | Windows | Every release, by the bucket's own workflow |
| AUR (`bilby-bin`) | Arch Linux | By hand at each release: three commands |
| IzzyOnDroid | Android | Every release, by IzzyOnDroid itself |
| Android developer verification | Android, from 2027 | Once |

A copy that winget, Scoop or the system's package manager installed leaves updating to
that manager: Bilby says how, instead of putting a second copy beside it
(`bilby_core::install::placed_by`).

## SignPath: signed Windows programs

SignPath signs open-source projects' programs for free, with the SignPath Foundation's
certificate. Windows' SmartScreen then knows whose they are, and warns less.

1. Turn on two-factor authentication for your GitHub account, if it is not on.
2. Apply at <https://signpath.org/> for the project: its repository, its licence
   (GPL-3.0-only), and what it is. They check the project; this takes a while.
3. Once accepted, in SignPath's web app:
   - make a project with the slug **`bilby`**, built by GitHub Actions from this
     repository;
   - give it a signing policy with the slug **`release-signing`**, with yourself as
     its approver;
   - give it an artifact configuration for a zip holding `bilby.exe` and
     `bilby-cli.exe`, both signed as Windows programs (Authenticode);
   - make an API token for a user that may submit signing requests.
4. In this repository on GitHub, Settings › Secrets and variables › Actions:
   - a **secret** `SIGNPATH_API_TOKEN`, the token;
   - a **variable** `SIGNPATH_ORGANIZATION_ID`, your organisation's id at SignPath.
5. Make a release. The workflow hands the two programs to SignPath, waits, and packs
   the signed ones. Approve the request in SignPath if your policy asks for it.

`docs/CODE-SIGNING.md` is the policy SignPath asks each project to publish. Once
accepted, the README's download section should say "Free code signing provided by
SignPath.io, certificate by SignPath Foundation".

## winget

The first version goes in by hand; every later one is offered by the release workflow.

1. Fork <https://github.com/microsoft/winget-pkgs> to your account.
2. In the fork, make a branch and add the three files in
   `packaging/winget/manifests/a/AndrewGBest/Bilby/0.2.1/` at the same path
   (`manifests/a/AndrewGBest/Bilby/0.2.1/`). The web page can do it: Add file ›
   Upload files, after typing the path.
3. Open a pull request to `microsoft/winget-pkgs` titled
   `New package: AndrewGBest.Bilby version 0.2.1`.
4. A bot asks you to accept Microsoft's contributor licence agreement, by a comment it
   gives; then the checks run (they install Bilby in a test machine and scan it), and
   a moderator merges it. Answer anything the bot or a moderator asks. It usually
   takes a few days.
5. For the next releases: GitHub › Settings › Developer settings › Personal access
   tokens › Tokens (classic), a token with only the **`public_repo`** scope. Add it to
   this repository as the secret **`WINGET_TOKEN`**. The release workflow then opens
   each new version's pull request from your fork by itself.

People then install it with `winget install AndrewGBest.Bilby`.

## Scoop

A bucket of Bilby's own, which updates itself. (Scoop's Extras bucket, where most
programs with windows are, takes better-known apps; it can come later.)

1. Make a public repository on GitHub named **`bilby-scoop`**.
2. Put in it everything in `packaging/scoop/`: `bucket/bilby.json`, `README.md` and
   `.github/workflows/excavator.yml`.
3. In that repository, Settings › Actions › General: allow actions, and give the
   workflow token **read and write** permission.

The workflow looks for a new Bilby release every four hours and updates the manifest,
checksum and all. People install it with:

```powershell
scoop bucket add bilby https://github.com/AndrewGBest/bilby-scoop
scoop install bilby/bilby
```

## AUR (`bilby-bin`)

1. Make an account at <https://aur.archlinux.org> and add your SSH public key to it.
2. Then, once:

   ```sh
   git clone ssh://aur@aur.archlinux.org/bilby-bin.git
   cp packaging/aur/bilby-bin/PKGBUILD packaging/aur/bilby-bin/.SRCINFO bilby-bin/
   cd bilby-bin && git add PKGBUILD .SRCINFO && git commit -m "Bilby 0.2.1" && git push
   ```

3. At each release, in that folder: set `pkgver` in `PKGBUILD` to the new version and
   `pkgrel=1`, then

   ```sh
   updpkgsums && makepkg --printsrcinfo > .SRCINFO && makepkg -f
   git commit -am "Bilby <version>" && git push
   ```

   (`makepkg -f` builds it once to check; `updpkgsums` comes with `pacman-contrib`.)

## IzzyOnDroid (Android)

IzzyOnDroid lists APKs that projects publish on GitHub, for F-Droid's app and others.
It reads the description and pictures from `fastlane/metadata/android/` in this
repository.

1. Open an issue at <https://gitlab.com/IzzyOnDroid/repo/-/issues> (a GitLab account is
   needed) asking for Bilby to be included: its name, the repository's address, and
   that the APK is attached to each release, signed with the project's key.
2. Answer what they ask. They mark what an app does that some people care about (for
   Bilby, that it uses services that are not free software, such as Steam), and list
   it.

Each new release is then picked up by itself. F-Droid's own list builds every app
from source; Bilby's Android build (Rust, the NDK and cargo-apk) needs a build recipe
for that, which can follow once IzzyOnDroid works.

## Android developer verification

From 2027, Android on certified devices installs apps only from verified developers,
also when they come from outside Google Play.

1. Register in Google's Android Developer Console with your identity.
2. Register the package name **`io.github.andrewgbest.bilby`**, and prove the
   project's signing key is yours, as the console asks.

Do it well before 2027; the release key is in the repository's secrets
(`ANDROID_KEYSTORE_BASE64`), and its certificate's fingerprint is printed by each
release's Android job (`apksigner verify --print-certs`).

## Later: macOS

A Developer ID certificate (Apple Developer Program, US$99 a year) lets the `.dmg` be
signed and notarised, so macOS stops warning, and Homebrew takes casks only when they
are.
