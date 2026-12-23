# winget, Scoop and the AUR

How Crumpet Market is offered through three package managers. GitHub's releases stay the
place everything comes from: each of the three only points at a release's file and its
checksum. **None of them has Crumpet Market yet**: offering it needs an account of the
maintainer's, and the steps below.

They need a release made after 0.10.4. Up to that one, a copy from Scoop or the AUR
fetched a second copy of itself as its update, the installer opened Crumpet Market after
winget had run it, and the Linux archive had no menu entry in it.

| | What people type | What it installs | Newer versions |
|---|---|---|---|
| winget | `winget install OnCrumpet.CrumpetMarket` | The Windows installer | From winget, or Crumpet Market itself: both run the same installer, and winget reads the version it leaves in Windows' list of apps |
| Scoop | `scoop install crumpet/crumpet-market` | The Windows archive | From Scoop only |
| AUR | `crumpet-market-bin` | The Linux archive (x86_64, aarch64) | From the AUR only; Crumpet Market's own Library offers it like any AUR package |

A copy Scoop or a system's package manager placed knows it (`kept_by` in
`crates/app/src/updates.rs`), says so in Settings, and never updates itself.

## The files

They are in `packaging/winget`, `packaging/scoop` and `packaging/aur`, with the version
and the checksums left open. Each release fills them in and keeps them with its run, as
the artifact `packages` (on the run's page, for 90 days). By hand, for any release:

```sh
python3 scripts/packages.py v<version> out/
```

## winget

1. Fork <https://github.com/microsoft/winget-pkgs>.
2. On Windows, look the files over and try them:
   `winget validate out\winget\manifests\o\OnCrumpet\CrumpetMarket\<version>`, then
   `winget settings --enable LocalManifestFiles` (as administrator) and
   `winget install --manifest` with the same folder.
3. Add that folder to the fork, on a branch, at the same path, and open a pull request
   named `New package: OnCrumpet.CrumpetMarket version <version>`.
4. A bot asks for Microsoft's contributor licence agreement, then installs and scans it;
   a moderator merges it.

Each later release is the same pull request with its own folder, named
`New version: OnCrumpet.CrumpetMarket version <version>`. It can be automated with a
token of the maintainer's; the release does not do that.

## Scoop

1. Make a public repository `OnCrumpet/Crumpet-Scoop`, and put in it what is in
   `out/scoop/`, the `.github` folder too.
2. In its Settings › Actions › General, give workflows read and write permission.

Its Excavator workflow then looks for a new release every four hours and changes the
version and the checksum by itself.

## AUR

1. Make an account at <https://aur.archlinux.org>, with an SSH key of its own.
2. On Arch, for the first version and each one after it:

   ```sh
   git clone ssh://aur@aur.archlinux.org/crumpet-market-bin.git
   cp out/aur/* crumpet-market-bin/ && cd crumpet-market-bin
   makepkg -f && makepkg --printsrcinfo > .SRCINFO
   git add PKGBUILD LICENSE .SRCINFO && git commit -m "<version>" && git push
   ```

The `LICENSE` there is for the build script, as the AUR asks; Crumpet Market's own is the
GPL.
