<p align="center">
  <img src="docs/social-preview.png" width="880" alt="Banner: Crumpet Market, the app store for every app store, beside its Discover page">
</p>

<h1 align="center">
  <img src="docs/logo.png" width="40" alt="Crumpet Market logo: a shopping cart carrying app tiles, coming out of a round portal on a blue tile"> Crumpet Market
</h1>

**Crumpet Market is a free, open-source app store that brings Flathub, Steam, GOG, Epic Games, GitHub
releases and other stores together in one place, and only shows apps that run on your device.**
It works on Linux, Windows, macOS and Android, on a desktop, a phone or a TV, with no account
and no tracking. (Formerly Crumpet Store, and before that Bilby.)

<p align="center">
  <b>One store for all your software, wherever it comes from.</b><br>
  Stores, package managers, developers' release pages and torrents, in one place,<br>
  with a plain word on how far each of them can be trusted.<br>
  For Linux, Windows, macOS and Android, on a desktop, a phone or a TV.<br>
  Serverless and client-only: no Crumpet Market account, no server of ours, no tracking.
</p>

<p align="center">
  <a href="https://github.com/OnCrumpet/Crumpet-Market/releases/latest"><img src="https://img.shields.io/github/v/release/OnCrumpet/Crumpet-Market?label=release" alt="Latest release"></a>
  <a href="https://github.com/OnCrumpet/Crumpet-Market/actions/workflows/ci.yml"><img src="https://github.com/OnCrumpet/Crumpet-Market/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--only-blue" alt="Licence: GPL-3.0-only"></a>
</p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#what-you-can-do">What it does</a> ·
  <a href="#know-what-you-are-installing">Safety</a> ·
  <a href="#where-apps-come-from">Sources</a> ·
  <a href="#how-ready-is-it">Status</a> ·
  <a href="docs/DEVELOPMENT.md">Build it</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

![Crumpet Market's Discover page on a desktop](docs/screenshots/desktop-discover.png)

## The idea

Software is scattered. One app is in your system's package manager, another on a
store, a third is a page of 18 download files where you have to work out which one is
yours, a fourth is a torrent somebody linked to.

**Crumpet Market is one store over all of them.** It does not keep a list of approved apps of
its own. It searches the places your device can install from, live, and shows what it
finds as one catalog:

- **Package managers**: winget, Scoop, Homebrew, Flathub, the Snap Store, your Linux
  distribution's repositories, the AUR.
- **Other stores**: Steam, GOG, Epic Games, makers' own launchers (Battle.net, Ubisoft
  Connect, the EA app, Rockstar's), the Mac App Store, the Microsoft Store, Google Play,
  F-Droid.
- **Developers' own release pages**: GitHub, GitLab, Codeberg, and apps fetched from
  their makers' websites. The lists AppImageHub, deb-get and Obtainium's users keep help
  find more of them.
- **Fonts**: the open-source ones Fontsource gathers.
- **What you bring yourself**: a store somebody else runs, a list of apps on your
  own server, a website added like an app, a magnet link or a `.torrent` file.
- **What other people share**: sources of apps, recipes for finding apps on their
  makers' websites, and themes, published on GitHub as plugins, which Crumpet Market
  finds and does not check.

Each has its card, its switch and a page about how safe it is under **Plugins**. So
does each place that only tells you about apps: Wikipedia, ProtonDB, the ratings service
and the rest. You sign in to a store there too, on its card.

For each app it works out what fits your system, your processor and the kind of
device you are on, shows only what runs there, and gives it one **Install** button.
One app is one result, however many sources have it. The
[full list of sources](#where-apps-come-from) is below.

| On a desktop | On a phone | On a TV |
|:---:|:---:|:---:|
| <img src="docs/screenshots/desktop-details.png" alt="An app's page on a desktop"> | <img src="docs/screenshots/mobile-details.png" width="220" alt="An app's page on a phone"> | <img src="docs/screenshots/tv-home.png" alt="The home screen on a TV"> |
| Mouse and keyboard | Touch | Remote only |

<sub>The screenshots show the built-in demo catalog. The apps in it are made up.</sub>

## Know what you are installing

Sources are not equally careful, and a store that mixes them should say so. Every
app's page has a card of security details about the source it comes from, in plain
sentences and always in the same order: its review process, how the app is built, how
the download is checked, what the app can reach once installed, and who keeps it up
to date. A tick is a protection, a dash is worth knowing, a triangle is a risk, and
the card's heading counts each.

![The security details of a Flathub app and of an app from GitHub, one above the other: what protects you, what is a risk, and what is worth knowing](docs/screenshots/desktop-safety.png)

- **It follows the file, not only the source.** A system package from GitHub says it
  installs with administrator rights; an AppImage says it is not sandboxed; a Flathub
  app lists its permissions under Access (Files, Network, Devices); a snap says
  whether it is confined.
- **Sources can be compared.** Where the same app comes from several, their cards
  open side by side, with a button to switch.
- **Plugins has the same cards** for every source, next to the switch that turns
  the source off.
- **The first install from a source nobody reviews** (GitHub, GitLab, Codeberg,
  AppImageHub, the AUR, a list of your own, a recipe, a torrent) is preceded, once, by a short word on
  what is different there.
- **The source's own page is one press away**, so the code or the build script can be
  read before it runs. On a TV it opens in Crumpet Browser.
- **The verdict is in view, the evidence one press below.** Under an app's figures a
  line says the card in a few words ("Reviewed by Flathub · Sandboxed", "Not reviewed
  · Not sandboxed"), and pressing it opens the card. For a torrent, an AUR package, a
  maker's website and your own lists the card starts open.
- **A change of hands does not pass unnoticed.** Crumpet Market remembers who published each
  app it installs and, for an AUR package, where its build downloads from and
  whether it runs a script on install. If that is different at the next update, the
  page says so, the update asks first, and Crumpet Market does not make it by itself.

Each line is a fact about the place or the file, written by Crumpet Market from how each
source describes itself. It is not a verdict on any one app, and nobody at those
sources has reviewed the wording.

## Download

Get the newest version from the [releases page](https://github.com/OnCrumpet/Crumpet-Market/releases/latest).
One file per system:

| Your system | File to download | To start it |
|---|---|---|
| **Linux** (x86_64) | `crumpet-market-…-x86_64.AppImage` | Make it executable (`chmod +x`, or tick "executable" in the file's Properties), then open it |
| **Linux** (64-bit ARM) | `crumpet-market-…-aarch64.AppImage` | The same |
| **Windows** (x64) | `crumpet-market-…-x86_64-windows.exe` | Open it and follow the installer; it needs no administrator's password. Windows will warn about an unknown publisher: choose *More info*, then *Run anyway*. (Without installing: unpack `crumpet-market-…-x86_64-pc-windows-msvc.zip` and open `crumpet-market.exe`, keeping the files beside it.) |
| **macOS** (Apple silicon) | `crumpet-market-…-aarch64-macos.dmg` | Open it and drag Crumpet Market to Applications. The first time, right-click the app and choose *Open* |
| **Android** phone, tablet or TV (64-bit ARM) | `crumpet-market-…-android-arm64.apk` | Open it and allow your browser or file manager to install apps when Android asks |
| **Android** TV stick or box, or an older phone (32-bit ARM) | `crumpet-market-…-android-armv7.apk` | The same. Many TV sticks and boxes run a 32-bit Android, most Fire TV sticks among them, where Android says that the other package is not made for the device ([more](docs/ANDROID.md#32-bit-devices)) |

On Linux, Crumpet Market adds itself to your app menu the first time it runs.

> [!NOTE]
> The files are not signed by a registered developer yet, which is what the Windows and
> macOS warnings are about.

There is no Flatpak ([why not](docs/DESIGN.md#appearing-among-the-devices-apps)).
Google Play Protect currently refuses to install or update the Android package, calling
it harmful ([what is known](docs/ANDROID.md#what-works)). The package is new and has only
been run in emulators (phones, a tablet, Android TV and Google TV); see [how ready it is](#how-ready-is-it).

Each release lists a `SHA256SUMS` file to check a download against, and
[SECURITY.md](SECURITY.md) says how to check where a file was built.

## What you can do

**Choose between apps**

- Every app's page lists **similar apps**: others that do the same job, found from
  each source's own tags (Flathub's categories and keywords, a GitHub project's
  topics, the AUR's keywords, the Snap Store's categories, GOG's genres, Steam's
  "more like this") and from groups of apps of a kind that Crumpet Market keeps. Each says
  its rating, price, licence and how its source keeps you safe, and on a computer
  they can be set side by side with the app on the page.
- One line says whether anyone still looks after an app: actively maintained and
  how often versions come, quiet, or no longer maintained.
- Where an app has several sources, its page says why the one shown was shown
  first and what would be different from each of the others.
- A Windows game on Steam says whether it runs on Linux, in green, amber or red,
  by what players report.

**Find an app**

- Search whole catalogs at once, not a hand-made list: everything in winget and the
  Microsoft Store on Windows, Homebrew and the Mac App Store on a Mac, Flathub, the Snap Store and your
  distribution's repositories on Linux (tens of thousands of packages on a typical
  system), plus Steam and every project with releases on GitHub and GitLab.
- Or browse the home page. It opens with the apps and sites people use most, each in the
  version for your device and in the order that suits the kind of device it is: things to
  watch and play on a TV, a browser and the usual first installs on a computer. Nobody
  picks them by hand: your device works them out from public numbers (the installs Flathub and
  Homebrew count, how much websites are visited, and in how many languages Wikipedia tells
  of an app), and you can switch it off in Settings. Below it are
  web apps by purpose and, on Linux, what is popular and trending on Flathub.
- Five picks a day, each saying why it is there: much used, on the rise, because of an app
  you have, or rated very well and known to few.
- One app is one result, even when several sources have it. Its page shows which
  source the button uses and lets you switch.
- Different ways to use the same service are gathered on one page: for YouTube,
  Spotify, Discord and ten or so others, the website as a web app, the service's own
  app and the best-known ones by others, so you can pick what suits your device.
- A search forgives a slip of the fingers and says which name it used instead, and
  one that describes a job ("edit a pdf") starts with the apps known for it. Every
  kind of app can be browsed from the Search page.
- Narrow a search to one source, or switch off under Plugins the sources you never
  want. The app with exactly the name you typed comes first; after that, how many
  people use an app counts for more than how its name is spelt. On a TV a search
  fills the page: top results, then rows for apps, games, web apps and packages.
- Adult content is part of the catalog and handled with care. In a search it has a
  section of its own, each item covered until you choose it, and choosing one asks
  you to confirm you are an adult. It appears on the home page only if you ask for
  that. Those who want no cover at all can switch it off.
- **Family mode** removes adult content altogether, and gambling and piracy sites
  with it: not listed, not covered, not openable. It can be set for an age (up to 7,
  12 or 16), which also leaves out what is
  rated for older children, and from GitHub, GitLab and Codeberg, where nothing is rated,
  all but what people picked. A four-digit **PIN** can guard that, the other family settings, adult
  content, and, if you want, installing or removing anything.

**Install it**

- One button installs it. For a downloaded file, Crumpet Market fetches the right one for your
  device and hands it to your system's installer: an `.exe` or `.msi` on Windows, a
  `.dmg` or `.pkg` on macOS, a package, AppImage or Flatpak on Linux. For a package
  from winget, the Snap Store or your distribution, it runs the install itself, and
  your system asks for your password when one is needed.
- Packages from the AUR are built by Crumpet Market itself, with no terminal: it fetches the
  build script, installs what the build needs, builds the package and installs it,
  saying which step it is at. The only thing to answer is your system's password.
  What a script needs from the AUR is built first.
- A torrent you bring (a pasted magnet link, or a `.torrent` file by its place or
  address) gets a page like any app's, and **Download** fetches it with Crumpet Market's own
  torrent client into your downloads folder, saying how far it has got. Nothing in
  a torrent is opened or run by Crumpet Market without asking.
- Crumpet Market adds no torrent sites of its own. A search finds torrents in three places
  only: the torrents makers publish for their own software, the Internet Archive
  (below, on until you switch it off), and what you add yourself. In Family mode it
  finds none but the makers' own.
- Crumpet Market hosts nothing. If you own something it shows and want it removed,
  [docs/COPYRIGHT.md](docs/COPYRIGHT.md) says where it comes from and how to have it
  removed there. Each torrent's tab says where it came from too, and an app whose
  Torrents tab holds an upload to the Internet Archive says first that Crumpet Market
  doesn't host it, with **Report to the Internet Archive**, which opens the Archive's
  own [Copyright Policy](https://archive.org/about/terms.php).
- To search for torrents, add search plugins made for qBittorrent under Plugins: each
  is a small program for one site, written by somebody else and chosen by you. What
  they find shows in a search beside everything else. They need Python, and on Linux
  they are run shut in, with the network and none of your files or other programs.
- A search also covers the software the Internet Archive offers by torrent. The
  Archive is a non-profit library, and what it holds is other people's uploads:
  each is marked "Someone's upload, not checked", and what its uploader marked it
  with is said as the uploader's word ("Marked by the uploader as CC BY-SA 4.0"),
  never as a licence, since uploaders can get that wrong or misuse the service. What
  an uploader stated no rights for is left out unless you switch it on in Plugins,
  and is then marked "Uploader stated no rights". Plugins switches the Archive off
  too.
- If you run Prowlarr or Jackett, give Plugins its address and API key and a search
  also asks it, with every site you set up there.
- Another client can take them instead: the torrent app on the device, or your own
  qBittorrent. Give Plugins the address, name and password of its web interface, and
  torrents go straight to it, their pages show how far they have got, and a search
  also asks the plugins installed in it. [Crumpet Market's own client is not on Android yet.]
- Downloads are checked against the checksum the source publishes, when there is one.
- Crumpet Market checks what an app needs before you download it. An AppImage on a Linux system
  without FUSE 2 says so on its page, and Crumpet Market deals with it: it installs the missing
  piece from your distribution along with the app, or, where that cannot be done,
  unpacks the app so that it runs without it. On a read-only system such as Fedora
  Kinoite or Silverblue, Crumpet Market adds FUSE on top of the system image with the system's
  own tool and offers to restart now or later, since it works from the next restart.
  Either way there is nothing for you to go and do. [The read-only path is written
  from Fedora's documentation and has not yet been run on such a system.] An app that closes the moment it starts is reported with
  the reason.
- Every other file and every older version is one press away, never hidden for good.
- For things only another store can install (Steam, the Mac App Store, the Microsoft
  Store), Crumpet Market opens
  that store's app on the right page and lets it take over. Buying, downloading and
  updating happen there, not in Crumpet Market. If Steam itself is missing, Crumpet Market offers to
  install it.
- Optionally, sign in to Steam, GOG or Epic to have the games you already own marked
  Owned. For Steam you choose how on every device: scan a QR code with the Steam app
  on your phone, or sign in on Steam's own page in a small browser window (Crumpet Browser
  on a TV). Crumpet Market never sees your password. It keeps the list of what you own and how
  long you have played, and the keys it needs, where your sign-ins are kept: GOG's
  and Epic's keys to your account, and for Steam a Web API key if you agree; Steam's sign-in window
  also stays signed in, until you sign out.
- On Linux, Windows programs from winget's catalog can be installed too. They run
  through Proton, the compatibility layer Steam uses, which Crumpet Market sets up.
  Its switch and its choices, such as GE-Proton or Proton-CachyOS, are on its page in
  Plugins.
- On a 64-bit Linux, Android apps can be installed too, once you switch them on
  (Plugins, Teacake): F-Droid's, those of repositories like it
  (IzzyOnDroid's is on from the start, the others are off), and those that makers publish with a checksum. They run through [Teacake](https://github.com/OnCrumpet/Teacake),
  which Crumpet Market sets up; on 64-bit ARM it must be there already.
  They are marked as made for Android, and a version made for Linux goes before them.
- Websites can be added like apps. On a computer they open in a window of their own,
  in your default browser when it can do that and otherwise in another browser that
  can; on a Linux TV they open in
  [Crumpet Browser](https://github.com/OnCrumpet/Crumpet-Browser), a browser made for remotes.

**Say what you think of it**

- Read ratings and reviews on an app's page, and write a review of your own from a
  desktop or a TV. Where an app can be reviewed in more than one place, you choose
  which, or all of them.
- Reviews come in your language first, and one in another language can be translated
  where it stands. The translating is done on your device, by the open models
  Firefox's translator uses; the first translation from a language asks before it
  fetches that language's pack (15 to 37 MB), and no part of a review is sent anywhere.
- A review of a Steam or GOG game is posted on Steam or GOG itself, under your own
  account there: you write it and press "Post on Steam". The store's own page sends
  it, inside Crumpet Market's small sign-in window, so Crumpet Market never holds your sign-in; the
  window only shows itself when you need to sign in. The App Store, Google Play
  and the Microsoft Store take reviews only in their own box, so for those Crumpet Market
  copies your words and opens the page.

**Keep everything up to date**

- The Library lists what you installed through Crumpet Market and tells you when something
  newer is out. On a desktop it also lists the apps that got onto the device some
  other way, and can remove them.
- Update one app or all of them, skip a version you do not want, or keep an app at
  the version you have: with "Other versions and files" that is the way back to one
  that worked.
- The Library starts with an Activity list: what is being installed, what waits its
  turn, the system's update, your downloads, and how the last installs ended. On a
  computer, what is under way shows at the foot of the sidebar on every page.
- Settings says what Crumpet Market's own files take up, clears installers left behind once
  their apps are installed, and saves your list of apps to carry to another device
  of any system, where they arrive as favourites.
- That includes what came from the AUR: every AUR package on the computer is in the
  Library, and one with a newer version there is rebuilt from the Update button.
  Snaps are listed too, and update themselves.
- On Linux, Crumpet Market can update the system itself too, through pacman, apt, dnf, zypper
  and Flatpak, and the device's firmware where fwupd is installed. "Update all" does
  everything (apps, system, firmware); the system, the firmware and the apps each have
  a button of their own as well. On Ubuntu it says when a newer release is out.
- On Linux, an app that was open while it was updated goes on as its old version, so
  Crumpet Market asks whether to restart it once the updates are done. It asks the app
  to close and never forces it to.
- A download can be paused and carried on later, and each app can be set to update by
  itself or never, whatever the setting for all of them says.
- Your list of apps can live in a folder you keep in sync between your devices
  (Syncthing, Nextcloud, Dropbox): what one device adds, the others offer. A list from
  a Windows computer (`winget export`) can be brought in from Settings; either way the
  apps arrive as favourites, which can be installed in one go.

**Use it from the sofa**

- The TV layout is driven with a remote: arrows, OK and Back. Home opens on a wide
  search bar with the apps below it; Library, Categories, Plugins, Make Crumpet better,
  Settings and the device's own page are tabs along the top. An app's page is a column to move down through: its
  buttons, a row of pictures (OK shows one large), the description (OK opens it, with
  any links to follow), a row of reviews, and its details. Today that means a
  computer connected to a TV, or an Android TV.
- Typing, the system's password and writing a review all work with the remote, on a
  keyboard drawn on screen.

## Where apps come from

Each source only appears on devices it applies to. A Windows user never sees the AUR.

| Source | Shown on | What you get |
|---|---|---|
| **GitHub Releases** | Everywhere | Any project, open source or not, that publishes files with its releases |
| **GitLab** | Everywhere | The same, for projects on GitLab.com |
| **winget** | Windows; Linux through Proton | The Windows Package Manager's catalog. On Linux, the programs whose installers Proton can run |
| **Homebrew** | macOS | Thousands of Mac apps. Crumpet Market downloads each from its publisher and checks it; Homebrew itself is not needed |
| **Homebrew's command-line tools** | Linux | Thousands of programs for the terminal. Homebrew installs them into a folder of its own, and Crumpet Market sets Homebrew up the first time |
| **Scoop** | Windows | Programs that go into a folder of your own and ask for no administrator password. Crumpet Market sets Scoop up the first time |
| **Mac app updates** | macOS | Newer versions of the apps already on your Mac that say where their maker publishes them (through Sparkle). Each update must be signed with the key the app you have knows, and by the same developer |
| **AppImageHub** | Linux | Its list of apps that are one file each, fetched from their makers |
| **deb-get** | Debian and Ubuntu | Packages that makers publish themselves, by the list its volunteers keep. Crumpet Market reads the list; deb-get itself is not needed |
| **Obtainium's list** | Android | Apps fetched from their makers, by the settings Obtainium's users share. Obtainium itself is not needed |
| **Fonts** | Windows, macOS, Linux | The open-source fonts Fontsource gathers, put among your own with their licence |
| **Flathub** | Linux with Flatpak | Its whole catalog, with ratings, reviews and install counts. An app's add-ons (another Proton for Steam, a plugin) are listed on its page, each installed and removed from a page of its own |
| **Your distribution** | Arch (pacman), Debian and Ubuntu (apt), Fedora (dnf), openSUSE (zypper), and Alpine and postmarketOS (apk) families | Every package your system is already set up to install |
| **The AUR** | Arch-based systems | Community build scripts, built and updated by Crumpet Market without a terminal |
| **Snap Store** | Linux with snapd | Its whole catalog |
| **OpenStore** | Ubuntu Touch | Its apps made for your phone's version of Ubuntu Touch, except those for adults |
| **F-Droid** | Android; Linux through Teacake, once you switch it on | Its catalog of free Android apps. On Linux without those that stand in for a phone's home screen or keyboard or need a phone connection or NFC, and only on a 64-bit computer. On 64-bit ARM, only where [Teacake](https://github.com/OnCrumpet/Teacake) is there already |
| **F-Droid-format repositories** | Android; Linux as F-Droid | IzzyOnDroid's apps, and those of makers' own repositories you switch on or add by their link |
| **Steam** | Windows, macOS, Linux | Games and apps, free and paid, with their prices. Crumpet Market hands over to the Steam app, which sells, installs and runs them |
| **Mac App Store** | macOS | Its catalog, free and paid, with prices and ratings. Crumpet Market hands over to the App Store app |
| **Microsoft Store** | Windows | Its catalog of apps, and the PC games the Xbox app sells, with prices and ratings. Crumpet Market hands over to the Store app |
| **GOG** | Windows, macOS, Linux | Games sold without copy protection, with prices, ratings and reviews; each device is offered the games made for it. A game is bought on its page on gog.com, which Crumpet Market opens. One you already own, once you have signed in to GOG, Crumpet Market fetches and sets up itself |
| **Epic Games** | Windows, macOS, Linux (Windows games, through Proton) | Epic's shop, with prices, what is discounted and new, and the games Epic is giving away right now, with the day that ends. A game is bought, or a free one claimed, on its page on epicgames.com, which Crumpet Market opens. One you already own, once you have signed in to Epic, Crumpet Market installs through Legendary, an open program made for this. Epic publishes no way for other apps to do that, so this part is unofficial and can stop working when Epic changes something |
| **AI models** | Windows, macOS, Linux, Android | Models from Hugging Face that run on your own device, opened in an app that runs them: Jan on a computer, PocketPal AI on a phone. Each says how well it fits the device's memory |
| **Game add-ons** | Windows, macOS, Linux | Free add-ons that other players made, for World of Warcraft, Balatro, Hollow Knight, Kerbal Space Program and Luanti, each put into the game with what it needs and taken out again |
| **App add-ons** | Windows, macOS, Linux | Free extensions for VSCodium, Blender, Kodi and GNOME |
| **Game launchers** | Windows, macOS, Linux (through Proton) | About fifty games played through Battle.net, Ubisoft Connect, the EA app and Rockstar's launcher. Their makers publish no list, so this one is [kept by hand](https://github.com/OnCrumpet/Crumpet-Fetch-Run-Recipes/tree/main/launchers) and has the best known. Crumpet Market opens the launcher on the game; you sign in, buy and install there. It cannot tell which of them you own or have installed |
| **Google Play** | Android | About 75 well-known apps found by name, and any app by its link. Google's terms let no other app show what is on its pages, so Crumpet Market gives an app's name and hands over to Google Play, which has its description, rating and price, and installs it |
| **Codeberg** | Everywhere | Projects by link and from the home page. Codeberg is turning away searches at the moment |
| **Direct** | Everywhere | Apps that are on no store, fetched from where their maker publishes them by following a shared recipe ([how recipes work, and how to write one](https://github.com/OnCrumpet/Crumpet-Fetch/blob/main/docs/RECIPES.md)) |
| **Torrents** | Windows, macOS, Linux | The ones you bring (a magnet link or a `.torrent` file), the Internet Archive's software (on unless switched off), and what search plugins, Prowlarr, Jackett or qBittorrent you add find. Handed to your torrent client. A torrent whose title names an app, with one more fact that agrees (a size that could be it, its year, its maker, its system), is offered in that app's Torrents tab as one more source of it, never the first; a maker's own comes first there, and the tab says that anyone can name a torrent anything |
| **Other stores** | Everywhere; Flatpak stores on Linux, F-Droid repositories where Android apps can be installed | Stores other people run, added by their address: Flatpak stores, stores in Crumpet's own signed format, F-Droid repositories, and plain lists of apps. Crumpet Market shows who runs a store and its key, and asks before it adds it. It does not check the store or its apps ([how to publish one](https://github.com/OnCrumpet/Crumpet-Fetch/blob/main/docs/STORES.md)) |
| **Community plugins** | Everywhere | Sources of apps, recipes that say how to find apps on their makers' own websites, and themes (other colours), which people share as a small file in a public GitHub repository, listed under Plugins, Community. A plugin holds only data and cannot run a program; the apps it leads to can. Crumpet Market checks neither the plugin nor its apps and says so before one is added (of a theme it measures that the text can be read), and names each one it hides with the reason ([how to make one](https://github.com/OnCrumpet/Crumpet-Fetch/blob/main/docs/PLUGINS.md)) |
| **Web apps** | Everywhere | Websites added like apps: about ninety well-known ones recommended, a thousand more found by name, and any address you type. They open in your own browser, or in Crumpet Browser on a Linux TV |
| **Radio and podcasts** | Everywhere | Not apps: Crumpet Market plays them itself. Stations from Radio Browser, a directory anyone can add to, and shows from the Podcast Index, each episode straight from its makers. Both can be switched off under Plugins |

## Your privacy

Crumpet Market is serverless: it runs entirely on your device, with no server and no account of
its own, so there is nobody for it to report to. Your library and your settings are
files on your device ([which, and where sign-ins are kept](PRIVACY.md#what-stays-on-your-device)).
Crumpet Market talks directly to the sources, and what leaves your device is what those
requests carry. Each names the program that asks, `crumpet-fetch` and its version, as some
of these services want: together with your network address, that can tell your requests
from other people's, since few people use it.

| When you | Crumpet Market contacts | It learns |
|---|---|---|
| Search or open an app, or let a TV's remote rest on one | Every source switched on for your device (a search), or that app's source (opening it, or resting on it for a moment, which fills the space at the top of a TV's Home; opening a game also asks Steam, where Steam has it too, what it needs of a computer; a source you switched off is not asked, nor GitHub while nobody is signed in to it) | What you searched for, opened or rested on, and your network address, as with any website |
| Search or browse, with these switched on | GitHub, for the lists of Scoop, deb-get and Obtainium's users; `formulae.brew.sh`, for Homebrew's; `appimage.github.io`, for AppImageHub's; `api.fontsource.org`, for Fontsource's | That someone fetched those lists, now and then. The search itself runs on your device, so none of them learns what you searched for. For what AppImageHub's list has of it, the code host of up to a few of those projects (GitHub, GitLab or Codeberg) is asked for its newest version, as in a search of that host |
| Check for updates on a Mac | The makers of the apps you have that say where their newest version is (Sparkle) | That this device asked for the newest version of that app, as the app itself does |
| Search | The Internet Archive, unless switched off (Plugins › Torrents); and the search plugins, Prowlarr, Jackett or qBittorrent you added, which pass it on to the sites they search | What you searched for |
| See prices | The stores that sell (Steam, GOG, Epic, Microsoft, Apple) | The country prices are asked for: the one chosen in Settings, or this device's |
| Keep a Steam, GOG or Epic game among your favourites | Steam, GOG or Epic, a minute after Crumpet Market opens and then about every six hours while it is open | Which of its games are asked about (the store's own numbers for them, up to fifty in one request) and the country prices are asked for, so that Crumpet Market can tell you when one goes on sale. No sign-in is sent with it, and a game you already have is not asked about |
| Open an app's page | Wikidata and Wikipedia (what it is, and where else it is found), OSV.dev and OpenSSF Scorecard (its security), Repology and endoflife.date (how current it is), GitLab (F-Droid's notes on it), GitHub (its known security holes, by OSV.dev's switch, and where its makers take donations), Wikimedia (how often its Wikipedia article is read; by Wikipedia's switch), ToS;DR (its service's terms), and Codeberg for an Android app (whether IzzyOnDroid built it again), as far as each has something to say of it; on a Mac with one of Apple's chips GitHub as well (Does It ARM's list of what runs on them, without saying which app); SteamGridDB and IsThereAnyDeal only with a key of your own | Which app: its store's id, the address of its code or website, its name and version, and your language. What they answered is kept on your device, from a day to a month. An app from a list you added yourself is never asked about. Each has a switch of its own under Plugins |
| Open an app's page | CISA (flaws used in attacks), Have I Been Pwned (leaks), 2FA Directory, and GitHub for the list of JustDeleteMe (accounts there) | That someone fetched their lists, whole and about once a day. They are searched on your device, so none of them learns which app. Each has a switch of its own under Plugins |
| Open an Android app's page | The app's own source, for the small part of its file that names what is in it | Which app's file was asked for. It is searched on your device for known trackers. With "Trackers in Android apps" off, under Plugins, none are looked for; the part may still be fetched to see which app it is or whether it suits a TV |
| Open a system package's page, or see one among the home page's picks or similar apps | Your distribution's own picture server (`appstream.debian.org`, `appstream.ubuntu.com`) or GitHub, for the app's pictures where the distribution's catalog names them there. What the catalog says of the app is read from your device. The places asked about any app's page are asked about it too | Which app's pictures were fetched. Can be switched off: "Pictures of system packages", under Plugins |
| Search where AI models can run, or open a model's page | Hugging Face; and Flathub, or on Android GitHub, for how new the app that runs them is | Hugging Face: the words you search for, and which model. Flathub or GitHub: that Jan or PocketPal AI was asked about. "Hugging Face" under Plugins switches it off |
| Install an AI model | Hugging Face; and for the app that runs it, Flathub or Jan's makers, or on Android GitHub for PocketPal AI | That this device fetched them. What you ask the model stays on your device |
| Open the page of a game or an app that others make add-ons for, search while the app is on your device or by the name of its game or app, or open an add-on | The place that keeps its add-ons. World of Warcraft, Balatro, Hollow Knight and Kerbal Space Program: GitHub, and for Kerbal's `spacedock.info` too. Luanti: `content.luanti.org`. VSCodium: `open-vsx.org`. Blender: `extensions.blender.org`. Kodi: `mirrors.kodi.tv`. GNOME: `extensions.gnome.org` | The words you search for, which game or app, or which add-on, was asked about, and that this device fetched one you add. "Game add-ons" and "App add-ons" under Plugins switch it off |
| Open a Steam game on Linux, or see its tile | ProtonDB, besides Steam | Which game (its Steam number), to say how well it runs on Linux. The tiles are covered by the same switch, ProtonDB's under Plugins |
| Open Crumpet Market, or check for updates | The sources of the apps in your library, and GitHub for Crumpet Market's own releases | Which apps were checked for updates. Can be switched off for start-up |
| Use Crumpet Market | GitHub (AreWeAntiCheatYet's list of games their anti-cheat keeps off Linux, the list of which apps Crumpet's testers tried, the shared lists of recipes, and the list of launchers' games), and Microsoft for winget's index where Windows apps are offered | That someone fetched those lists: the anti-cheat list and the testers' once a day, the others when the copy kept on your device is old. The anti-cheat list and the testers' are not fetched with their plugins off (Plugins, "Are We Anti-Cheat Yet?" and "Crumpet's own tests") |
| Open Crumpet Market | The stores switched on that keep lists of their own (Flathub, Steam, F-Droid, the Microsoft Store), for what is popular, new or on sale | That someone fetched those lists. Nothing about you or your device |
| Open Crumpet Market | Flathub (once a day) and Homebrew (once a week), for how many install each of their most used apps, unless "Recommend the most used apps" or that store is switched off. On every system | That someone fetched those lists, the same ones for everyone (Flathub's in your language). What you have installed is compared on your device |
| Have Crumpet Market open | Epic and Steam, where they are switched on, for the games they give away for a while: when it opens, then about once an hour, and when one of them ends | The country prices are asked for: the one chosen in Settings, or this device's. Not which games you have |
| See the home page | Steam, for news of up to five of your games, and the code hosts, for that of up to five projects you installed; the ratings service GNOME and KDE use, or the app's own store, for a review of up to ten of the apps shown | Which apps were asked about. The news follows the switch for looking for updates at start-up, and is not asked for in Family mode; the review follows the one for ratings |
| See a Steam news post with a video in it | YouTube (i.ytimg.com) | Which video's still picture was fetched |
| Update your system | What the system's own updater contacts, and, for the news its makers want read first, Arch Linux's site (and CachyOS's, there); on Fedora, its list of releases; on a system that comes as an image, the place that image is kept; the firmware service of `fwupd`, where the system has it | Which system is asked about |
| Look for one of Arch Linux's packages to add to Crumpet OS (in Settings) | Arch Linux's site (archlinux.org) | The words you typed. Nobody is asked until you do |
| Search for Debian, Ubuntu, Fedora, Arch or Kali by name | That project's own list of torrents | That someone read the list. What you searched for is not sent there |
| Use Crumpet Market on a TV | GitHub, for the site profiles of Crumpet Browser, at most once a day | That someone fetched them |
| Use Family mode with an age | Steam and Flathub | Steam: the country its age ratings are asked for (the same as for prices), and, for a game your country does not rate, that Germany's rating was asked for. Flathub: which of its apps would be shown, since only an app's own page there tells its age |
| Type on a phone for a TV | Nobody outside your home: the TV answers a page to phones on your own network, at an address with a long random part, while its keyboard is open | Anyone on your home network who could watch its traffic could read what is typed, which is why passwords and keys are never offered this way |
| Keep your list in a synced folder | Nobody: Crumpet Market only writes a file into the folder you chose | Whoever can read that folder (a sync service, the other people it is shared with) can read which apps you have and your favourites |
| See a web app's tile, or open a category that lists it | That website, and wherever it keeps its icon | That someone fetched its front page and icon, once; the icon is then kept on your device |
| Have a well-known app from Google Play in a list | Flathub (`dl.flathub.org`, `flathub.org`) where it has the same app, else the app's own website and wherever it keeps its icon. Not Google Play | That someone fetched the icon, which is then kept on your device. Flathub is asked again after a week whether it has changed. A website is asked when a row the app is in comes into view on the home page, when the app is one of the day's picks or in your library or favourites, and when its page, or that of an app like it, is open; and again another day where it gave no icon |
| Play a store's trailer for the first time | Cisco | That this device fetched Cisco's OpenH264, the video decoder Crumpet Market plays trailers with: Cisco's licence for it covers only a copy fetched from Cisco. Once; it is then kept on your device. Can be switched off in Settings › Privacy, and trailers then open in another player |
| Have the music on, the first time | GitHub, where Crumpet Market keeps it (the repository `Crumpet-BGM`) | That this device fetched it. Once, 8 MB; it is then kept on your device. On a TV the music is on from the start, so this happens soon after Crumpet Market is first opened there; on a computer or a phone, only if you switch it on |
| Open Music on the home page (on a TV, Radio and podcasts under Categories), search there or start a station | Radio Browser, a public directory of stations, through one of the servers its volunteers run; and the station | Radio Browser: the country prices are asked for, the words you search for, the kind you pick, and the number of a station you start, which it counts to know what is popular. Never who you are. The station: that this device listens, as with any player. A station that is only there without encryption is played once you agree to it: others on your network could then see which one it is. Radio can be switched off under Plugins |
| The same, for podcasts | GitHub, where the list Crumpet Market made from the Podcast Index's public download is kept; and a show's own servers, once you open it | GitHub: that this device fetched the list, about 8 MB, once a week while you use it. It is searched on your device; what you type on the front of Music is looked for among radio stations too, while Radio is on. A show's servers: that this device fetched its picture, read its list of episodes, and which one you play. What you follow and how far you listened is kept on your device alone. Podcasts can be switched off under Plugins |
| The same, for the pictures | Wherever each station and show keeps its picture | That this device fetched it, as when any page shows it |
| Download a torrent | Everyone sharing that torrent, the trackers it names, and the network of torrent clients that finds them (the DHT) | **Your network address, and which torrent you are fetching: in public, to anyone who looks**, which is what copyright holders watch for. Crumpet Market tells the others it is "Crumpet Market" and its version. It never waits for others to connect, tells the local network nothing, and stops sharing when the download ends, unless you choose to keep sharing |
| Have ratings switched on | The ratings service GNOME and KDE use | That *someone* downloaded the full list of ratings, once a day |
| Open an app that has reviews | The same service | Which app's reviews were asked for. No user id is sent |
| Translate a review, the first time for a language | GitHub, where Crumpet Market keeps its copies of Mozilla's translation models (the repository `Crumpet-Market-Language-Packs`) | That this device fetched a language pack, and for which two languages. Asked first. The review itself is translated on your device and goes nowhere |
| Write a review | The ratings service GNOME and KDE use, for apps it covers | Your review, the name you chose to sign it with, your language, which system you use and which version of the app, and a random number made on this device, which the service needs to tell reviewers apart. The service keeps your network address in its log for five years ([its privacy page](https://odrs.gnome.org/privacy)); to have your reviews removed, give it that number, which Settings › Privacy shows. For a store that takes reviews only on its own page, Crumpet Market sends nothing: it opens the page |
| Post a review on Steam or GOG | Steam or GOG, from their own page in Crumpet Market's sign-in window | Your review, posted in public under your account there, as if you had written it on their site. The sign-in stays inside that window's own storage on this device, limited to that store's addresses; Crumpet Market hands the window your words and hears back only "posted" or why not. Sign out removes it |
| Sign in to Steam | Steam | That this device signed in, as with any browser or app. Optional. With a QR code, Steam gives Crumpet Market a key to the account, which Crumpet Market uses once to read the list (with how long you have played each game) and then discards; in a browser, no key leaves the sign-in window or is kept: the window asks Steam itself and hands on only the list and those times, and about once a day it asks again, unseen, for as long as Steam keeps that window signed in. Either way only the list of what you own, how long you have played each and what each is called is kept, on this device (the names are asked of Steam's public listing, without your sign-in, when you open your Library), and Sign out removes it with the window's own Steam session. After a sign-in in Crumpet Market's window, Crumpet Market offers to keep a Steam Web API key for your account, to keep your hours up to date: only if you say yes, after you accept Steam's terms and approve it in the Steam app; it is kept where your sign-ins are kept (your system's keyring, or where there is none or it is locked a file only you can read, which Settings then says), cannot buy or sell anything or change your account (whoever holds one can also see and decline your trade offers), and Sign out takes away a key Crumpet Market made |
| Sign in to GOG | GOG | That this device signed in. Optional. On a TV the sign-in page is shown by Crumpet Browser, which a remote can drive, and Crumpet Browser asks before it hands Crumpet Market the sign-in. GOG gives Crumpet Market a key to your account there, which Crumpet Market keeps where your sign-ins are kept (your system's keyring, or where there is none or it is locked a file only you can read) and uses to read what you own, to fetch a game's installer from GOG when you install one of those games, when you open the page of a game you own, to ask GOG how long you have played it, and, for a game run through Proton that has cloud saves, to bring its saves from GOG's cloud before it starts and send them there after it ends, and, on Linux, to hand to Comet while a GOG game you started from Crumpet Market runs and to tell GOG how long you played it (see below); signing out removes it |
| Sign in to Epic | Epic; GitHub, where Legendary's makers publish it; and Legendary's own server (`api.legendary.gl`) | Optional. Epic learns that this device signed in, as its own launcher would, since Legendary speaks to Epic as that launcher does. On a TV the sign-in page is shown by Crumpet Browser, which asks before it hands Crumpet Market the sign-in. Your sign-in is kept where your other sign-ins are kept and lent to Legendary while it lists, installs or starts your games; what you own is asked for about every six hours while Crumpet Market is open. GitHub learns that this device fetched Legendary. Legendary asks its own server, at most once a day, for the numbers Epic's launcher goes by; nothing of your account is in that. Signing out removes the sign-in |
| Open Crumpet Market once after signing in to Amazon with version 0.12 or older | Amazon | Crumpet Market no longer signs in to Amazon. It asks Amazon to take this device off your account's list, then deletes the key it kept. Where Amazon cannot be reached it tries again each time you open Crumpet Market, for a week, and then deletes the key without Amazon being told, and says so. A key in a locked keyring is deleted the next time Crumpet Market opens with it unlocked |
| Have "Add wishlist games to Favourites" on (Settings, Accounts) while signed in to GOG or Steam | GOG; Steam | Your wishlist is asked for under your account: GOG's about a minute after Crumpet Market starts and then about every six hours while it is open, with the key GOG gave Crumpet Market; Steam's each time the list of what you own is read. Games new on it are added to your Favourites, on this device. GOG's is not asked in family mode, nor either with the switch off |
| Sign in to GOG, Epic or Steam on a TV with your phone or a computer | GitHub Pages, where the small page your phone opens is kept (`site/signin` in this repository; not for Steam's own code to scan, which its app reads); the store, from your phone's own browser | GitHub learns that the page was opened, as any website does. **Not** which TV, nor the key: those come after the `#` of the address, which a browser sends to no server. What the store's sign-in ends with is sealed in your phone's browser with a key that was shown only in the code on your TV's screen, and handed to your TV on your home network. A code you type has room for a shorter key than one you scan: somebody on your home network who kept what went by could work it out with weeks to years of computing, long after the one-time code it protects was used. For Steam the code you type is the address where Steam's own app asks you to approve, and nothing of yours comes back that way. Whoever sees that code on the screen has the key too, so scan it where you would type a password |
| Add a store by its address | That store, and Flathub where a Flatpak store's app needs something from it | As with any source: what you open there and your network address, and what you search for where the store has a search of its own, which the question before you add it says |
| Open Plugins | The website of each plugin that is switched on, your system's own for its package manager where the logo is not on your device, or GitHub for the AUR, winget, Epic Games, Proton, Teacake, OpenSSF Scorecard, Exodus Privacy's trackers, ToS;DR and what people shared there | That someone fetched its front page and icon. The icon is then kept on your device; one from GitHub is asked for again after a week. A plugin that is switched off is not asked |
| Open a plugin's page, or rest a TV's remote on one | Wikidata and Wikipedia, unless switched off | Which plugin, by its number at Wikidata, and your language, to say what it is and who runs it. The answer is kept on your device for up to a month |
| Open Community under Plugins, or add a plugin from it | GitHub; where a plugin's apps are, once you look at that plugin | That this device asked which plugins there are, and for each one's small file and the picture of who shares it. Nothing is asked before you open Community. Once you have added a plugin from there, Crumpet Market also reads the public list of reported plugins on GitHub while it is open, so that it can tell you if yours is on it; which one you have is not sent |
| Sign in to a store you added | That store | That this device signed in, what you ask it for under your account (what you bought, a file you install), and a review you send it. Optional. Its key to your account is kept where your sign-ins are kept, and is sent only to the addresses the store's signed file names |
| Open the page of a game you own, signed in to GOG or with a Steam Web API key kept | GOG; Steam | Which game's achievements were asked for, under your account |
| Have GOG games in your library or among your favourites | GOG's public listing, without your sign-in | The numbers of these games, to find their pictures and, of up to ten you played last, what players think of them |
| Have a GOG library in Crumpet Market | GOG's public listing, without your sign-in | The numbers of the games you own, to give each its name |
| Sign in to GitHub | GitHub | Which account is asking. Optional; it raises GitHub's hourly limit, and for that asks for no access to the account. Reporting a problem with a recipe, or voting on one, asks for more: GitHub's `public_repo`, which can write to your public repositories, because GitHub has no narrower way to let an app open an issue. The sign-in is kept where your sign-ins are kept (your system's keyring, or where there is none or it is locked your library file, which only you can read), and Sign out removes it |
| Play a GOG game you started from Crumpet Market, on Linux, with "Record achievements in GOG games" on (Settings, Accounts) | GitHub, where Comet's makers publish it (when a GOG game is first installed or started); GOG | GitHub learns that this device fetched Comet, an open program that stands in for GOG Galaxy, and the stand-in for Galaxy's service that some Windows games look for first (put into each Windows game's own Windows once). GOG learns your account's name (Crumpet Market asks it once, to pass on to games) and gets what the game records while you play (achievements, statistics, leaderboard scores) under your account, as Galaxy would send it. While it runs, Comet also keeps a connection to GOG's notification service open, as Galaxy does, and each time it starts checks for GOG's own Galaxy files, which some games need, fetching them where they are missing or GOG has updated them (about 100 MB). Comet is given your GOG sign-in through a pipe, never on its command line or a disk, and ends once the last such game has, after sending GOG what the game recorded (it is given up to 20 seconds for that, and 3 when you sign out of GOG), or with Crumpet Market. It does not tell GOG how long you played: Crumpet Market does that (next row) |
| Play a GOG game you started from Crumpet Market, on Linux, with "Tell GOG how long you play" on (Settings, Accounts) | GOG | When the game ends, GOG learns under your account that you played it, when you started and for how many whole minutes, as GOG Galaxy and Heroic tell it; under a minute is not sent. Until GOG has it, that is kept on this device in a file only you can read, and sent when a game next ends, Crumpet Market next opens or you next sign in to GOG; signing out of GOG or switching this off deletes what was waiting, unsent |
| Install or update a Windows game from your GOG or Epic library on Linux | The umu database (Open Wine Components), which Proton's shared fixes for games are found by | GOG's number or Epic's name for that game, to ask whether the database knows it. Nothing of you or the device |
| Install or start a Windows app on Linux | GitHub, where umu and Proton, which run it, are published; and Valve, for the Steam Runtime they run in | That this device fetched them the first time (about 700 MB) and, each time a Windows app starts, that it asked whether there is a newer Proton or Steam Runtime. Which app it is for is not told. Proton-CachyOS, where you choose it, is fetched from GitHub at once, and GitHub is asked for a newer one at each check for updates |
| Have Crumpet Market set up winget, on a Windows without it | Microsoft, and its PowerShell Gallery, where the module that installs winget is published | That this device fetched them |
| Install or update an app for a home server | GitHub, whose registry its makers publish it on, and your system's repositories where Podman is needed for it | That the app was fetched. What it keeps stays on the computer it runs on |
| Add another computer at home for server apps | That computer alone | Your name and password there, once, over an encrypted connection. The password is not kept: a key of this device's is left there instead, until you take the computer off the list |
| Open Crumpet Market once you have added one | That computer alone | It is asked which server apps are on it and whether they run |
| Install the first Android app on Linux (off until you switch it on) | GitHub, where Teacake's makers publish it and the engine the apps run in; and Flathub, for what that engine needs | That this device fetched them: up to about 650 MB. Which app it is for is not told. The same places are asked again when Teacake has a newer engine |
| Report a problem with a recipe, or vote on one | GitHub, in public, on the recipes' repository | Your GitHub name, and what the window says it will send before it does: the kind of system, and the Proton used |

Ratings and reviews can be switched off under Plugins (Open Desktop Ratings), which stops both
requests.
[PRIVACY.md](PRIVACY.md) says the same in short, as a privacy policy.

Some installs accept a licence for you: winget's, a Windows program's whose installer
Crumpet Market runs quietly through Proton, and Microsoft's for the runtimes and fonts a run
recipe puts in. None is accepted unseen. The app's page lists each with where to read
it, Crumpet Market asks before the first install that accepts one, and Settings › Privacy keeps
every one you accepted, to read again.

### What may come later, and what will not change

None of this exists yet. It is planned, and written here so that it surprises nobody:

- **A Crumpet Market account, for those who want one.** It would be added in Settings like the
  sign-ins Crumpet Market already has (GitHub, Steam, GOG, Epic), and would bring extra features, some
  free and some paid. Crumpet Market will never ask you to make one.
- **Affiliate links and sponsored apps**, to help pay for Crumpet Market. An affiliate link tells
  a store that you came from Crumpet Market when you go there; a sponsored app is one its maker
  paid to have shown. Both can be switched off completely in Settings.

What does not change: the store itself (finding, installing and updating apps, your
library, your settings) works serverless and client-only, with no account and nothing
of Crumpet Market's to rely on. Anything that uses a server of Crumpet Market's own is optional, has its
own switch in Settings, and sends nothing while it is off.


Crumpet Market is not made by, endorsed by or affiliated with any of the stores and projects it
shows. Their names, logos and apps belong to their owners.

## How ready is it

Crumpet Market is early. It works on Linux, where it has been tried for real; much of the rest
is written and tested but not yet tried on a real machine. Plainly:

| | State |
|---|---|
| **Linux** | Works. Tried on Debian 13 and on Arch: real searches on GitHub, GitLab, Flathub, apt and Steam, and real installs. Search and package details also run for real on Fedora and openSUSE. On 64-bit ARM: real searches and two real installs on Arch Linux ARM, on a server without a screen; not yet on a phone or a small board |
| **Arch** | Installed for real through the app from every source it has there: the repositories, the AUR (plain builds, ones that need other packages, a long build, updates, "Update all"), Flathub, the Snap Store, GitHub (AppImage, archive, Flatpak bundle, pacman package), GitLab, Codeberg, a recipe, a list of one's own and a web app. The password prompt was answered by a stand-in, so the prompt itself has not been exercised |
| **Installing distribution packages** | Run for real on Arch; the install commands were run for real on Fedora and openSUSE. Through the system's own password prompt it has not been tried on a real desktop |
| **Torrents** | Pages for a real magnet link and a real `.torrent` file work. Search plugins were run for real with a plugin written for the test, not yet with ones other people publish. Handing over to a torrent client has not been tried on a machine that has one |
| **Steam, Mac App Store, Microsoft Store** | Searching Steam and the Microsoft Store works for real. Handing over to the Steam, App Store or Microsoft Store app has not been tried on a machine that has them. The Microsoft Store is read through the service its own app uses, which Microsoft does not document for others and may change |
| **Signing in to Steam** | Done for real by the maintainer on Arch, in the browser way: the sign-in, the hours brought from it and the account's existing Web API key read from it. Making a new key there, and signing in by QR code, have not been tried yet. On a TV, the browser way also waits on a Crumpet Browser release |
| **Windows, macOS** | Downloads are published and the tests pass on both. On a Windows 11 virtual machine, version 0.11.0 was installed and updated itself to 0.12.0 with its library and settings kept, and the window was looked at there. On a Mac nobody has checked the window by eye yet, so expect rough edges |
| **winget** (Windows) | Searching and reading an app's page were run for real on a Windows 11 virtual machine, with Crumpet Fetch's command: in English and French, and searches also in German, Japanese, Korean, Russian and traditional Chinese. Spanish, Italian, Brazilian Portuguese and simplified Chinese go by winget's published translations only. Uninstalling was run there too, and finding what opens an installed program. None of these were tried from Crumpet Market's own window |
| **Homebrew** (macOS) | Searching and choosing the right download work against the real catalog. Installing from it has not been tried on a Mac |
| **Android** (phone, tablet, TV) | A package is published, but Google Play Protect currently refuses to install or update it on devices with Google's services ([what is known](docs/ANDROID.md#what-works)). It has been run in emulators of Android 13 to 17 phones, a tablet, a foldable, Android TV and Google TV, not on a real phone or TV. The package for 32-bit devices has been run in an emulator of Android 11 only, slowly: it opens, its pages answer, and the TV layout takes OK and Back. Apps from F-Droid and GitHub are installed, opened and uninstalled through Android's own installer, which asks you each time ([details](docs/ANDROID.md)) |
| **Ubuntu Touch** | Tried on Ubuntu Touch 24.04's PC image, in phone mode, not on a real phone: an app from OpenStore was found, installed, opened and removed. The phone's own keyboard took Crumpet Market's requests, but what it types was tried with a stand-in. There is no package for Ubuntu Touch yet: the program was copied over and started by hand. An AppImage and a website were added and opened there too. Snaps and Windows programs are not offered |
| **Windows programs on Linux** | One program from winget has been installed and opened through Proton on Arch, and another (Robo 3T) on Ubuntu. Programs that winget has only as a `.zip` or in Windows' own app format (MSIX) are not offered, and an `.msi` has not been tried |
| **Android apps on Linux** | Off until you switch it on. On one Ubuntu 26.04 computer with an NVIDIA card, a note app from GitHub, a sudoku game from F-Droid and an updater from IzzyOnDroid were installed and opened for real in Crumpet Market's window, where Crumpet Market fetched [Teacake](https://github.com/OnCrumpet/Teacake) itself. The note app was also updated and removed, with Android apps switched off again. On one Arch desktop, a game that was updated kept its data, but closed with an error the first time it was opened and started normally the second time; why is not known. In Droidloom, the same note app was installed, opened, updated and removed by Crumpet Fetch, not in Crumpet Market's window. The TV layout was looked at on a computer: on a TV only apps known to work with a controller are offered. On 64-bit ARM Teacake is not fetched: the switch is there only where it already is. Other systems, AMD and Intel graphics, 64-bit ARM, a real TV, a controller and sound have not been tried, and most Android apps have not been started here |
| **Signing in to GOG** | Done for real by the maintainer: the sign-in, the list of what the account owns, and GOG's key kept in the keyring |
| **Installing GOG games you own** | Done for real on Arch with the maintainer's account: two games for Linux and one for Windows (through Proton) were fetched, checked, set up and started. All three are small and old. Updating one from the Library was tried the same way and worked. A larger one (570 MB, for Windows) was fetched, checked and set up, and Proton took it for the game the umu database says it is. A Windows game in three files (5 GB) and add-on content (a Linux one laid over its game, two Windows ones in their game's Proton setup) were fetched, checked and set up the same way; whether the games then show that content has not been looked at. On Windows and macOS, Crumpet Market fetches and checks the installer and opens it for you to follow; that has not been tried |
| **Epic Games** | Searching, prices, the lists and the free games were read from Epic's real shop. Done for real on one Arch desktop with the maintainer's account: the sign-in, the list of the several hundred games it owns, and signing out; one small Windows game (56 MB) was fetched, set up, started through Proton and removed. Larger games, updating one, Windows, macOS and a TV have not been tried with a real account. Epic's sign-in page can first ask you to show that you are human; whether a TV's remote can answer that has not been tried. Family mode's age limit goes by Epic's own ratings, which nearly all of its newest games have, and hides the few without one |
| **Forgetting a sign-in to Amazon Games** | Up to version 0.12 Crumpet Market could sign in to Amazon. Ending that was tried only with a stand-in for Nile, the program that spoke to Amazon: nobody signed in to a real Amazon account here |
| **Game launchers** | Battle.net, Ubisoft Connect and the EA app were installed on Arch Linux through Proton and opened from a game's page in Crumpet Fetch, as far as their sign-in pages. Nobody has signed in or installed a game there yet, Rockstar's launcher has not been tried, nor Windows or a Mac, nor whether they can be used with a TV's remote. The EA app and Rockstar's launcher are opened, but not on the game chosen |
| **Games in Xbox Cloud Gaming** | Crumpet Market no longer lists them. One you put among your apps or favourites before opens at the address it had; that address was taken from links to it, not opened |
| **Achievements in GOG games** | Comet's own source was read, and the hand-over of the sign-in was tried with a stand-in for Comet. Galaxy's service was registered for real in a Proton prefix and started there. With the maintainer's account, DOOM 3: BFG Edition (for Windows, through Proton) started that service and stayed connected to Comet, and an achievement earned in it (finishing a DOOM II level) reached the account. It reached GOG only when the game was next started: Crumpet Market had ended Comet outright as the game closed, before Comet sent it. Crumpet Market now asks Comet to end instead, which has it send first: with DOOM 3, Comet then ended within a second of the game, but sending an achievement at that moment has not been watched yet. On Windows and macOS, where Crumpet Market does not start GOG games itself, nothing changes |
| **Telling GOG how long you play** | Done for real with the maintainer's account: DOOM 3: BFG Edition (for Windows, through Proton) was started from Crumpet Market and closed after three minutes, and GOG then said three minutes for it where it had none before. A longer session, still waiting to be told when Crumpet Market was closed before the game, reached GOG when Crumpet Market was next opened. Whether GOG counts the same time twice, if Crumpet Market is closed just after GOG took it, has not been tried |
| **Other stores** | Flathub's beta store was added in Crumpet Market's window for real with Flatpak on Linux, and searched, installed from and removed with Crumpet Fetch's own command. Stores in Crumpet's own format, with their search, sign-in, paid apps and reviews, have only been tried with made-up stores: nobody runs a real one yet, and no real payment has been made |
| **Community plugins** | Tried only with made-up plugins. GitHub's search for real ones has not been tried from the app, nobody has published one yet, and the public list of reported plugins does not exist yet |
| **Writing reviews** | Written and tested against stand-ins. Nobody has yet sent a real review |
| **iOS** | Could only ever browse, not install ([why](docs/DESIGN.md#ios)) |
| **System updates** | A real update of over a hundred packages was installed through the app on Arch. Finds updates correctly on Debian. On openSUSE Tumbleweed the one update waiting was installed for real inside a container, and Ubuntu's notice of a newer release was seen in one. Fedora's have not been installed through the app. Firmware updates were run against fwupd's own test device, never on real firmware |
| **Restarting apps updated while open** | On Linux only. Tried for real on Ubuntu 24.04, in a container with a stand-in for the password prompt: a Flatpak and a package were each updated while open, one at a time and together, then closed and opened again in the new version. An open AppImage (Crumpet Browser) was updated through Crumpet Market and restarted in the new version, in a container too, not on a real desktop. pacman, dnf, zypper and apk are tested only against stand-ins. Windows programs run through Proton or Wine are not covered |
| **TV** | Works with arrow keys, OK and Back. Used on a Linux TV with a physical remote by the project's owner, whose reports shaped the layout; not tried on other TVs or remotes |
| **Music on a TV** | New. Recorded from the running app on Linux, where the music, an install's bells and its chime came as they should. In an emulator of Android 17 it plays, stops when the app is left and goes on when it is back. Heard on one real TV, where what was left of it after five minutes alone sounded wrong; it is silent then now, which has not been tried on a TV yet. Not yet heard on Windows or macOS |

Crumpet's testers try apps, and an app they tried says so: "Tested on Fedora
Linux", or "Did not work in our test", with the version, the system, the day and whether
a person or an AI did it. That is a trial of one copy on one device, not a review, and
nearly every app has none. A test that went well moves an app up a little in a search,
never into it or out of it, and nobody can pay for one.

Crumpet Market does not review apps itself. Some sources do (Flathub, Steam, the Mac App Store,
your distribution); a release page on GitHub and a torrent are checked by nobody.
Crumpet Market [says which is which](#know-what-you-are-installing) on every app's page, and
warns about test versions, abandoned projects and out-of-date packages, but an app is
only as trustworthy as whoever published it.

## Good to know

- **GitHub's limit.** Without signing in, GitHub allows 60 requests an hour for
  everyone on your network. Crumpet Market tells you when it runs out. Signing in to GitHub in
  Settings (you type a short code on GitHub's site) raises it to 5,000. Flathub and your distribution's packages have no such limit.
- **Where things go.** Downloaded files are saved in `Downloads/crumpet` in your home
  folder unless you choose another folder in Settings, where you can also have Crumpet Market
  ask each time. AppImages are then moved to `Applications` in your home folder;
  packages, Flatpaks and store apps go where your system puts them. Your settings and
  library are in Crumpet's folder (`~/.config/crumpet` on Linux;
  [the others](docs/DEVELOPMENT.md#where-crumpet-market-keeps-things)).
- **Your language.** Crumpet Market comes in English, Spanish, French, German, Portuguese,
  Italian, Russian, Chinese, Japanese, Korean, Hindi and Arabic. It starts in your
  system's language; Settings can change it. Flathub's apps are described in that
  language where their makers have translated them. The translations have not been
  checked by native speakers yet, and Arabic is not laid out right to left.
- **Reduce motion.** Settings can turn animations off.
- **Sounds.** A quiet tick or pop as you move about and press things. Settings can
  turn them off.
- **Music.** Soft music while you look about: on quietly on a TV, off on a computer and
  a phone until you switch it on. While something installs, bells join in, and a chime
  says how it ended. While you type or read a long text, only its ambience stays. It is silent
  during a video or behind another window, thins out after a minute without a key
  press, and stops after five. Settings
  has three levels and Off.
- **Your preferred kind of app.** Where an app comes more than one way on Linux
  (a Flatpak, an AppImage, a system package), Crumpet Market offers first what suits the
  system: its own packages on most, Flatpak on a read-only system such as Fedora
  Kinoite. Settings lets you choose which kind leads instead.
- **From a terminal.** `crumpet-fetch` can search, show, install, update your apps
  (`upgrade`) and the system (`system update`), and export your library to move it to
  another device. It is not among Crumpet Market's downloads: it is the command of
  [Crumpet Fetch](https://github.com/OnCrumpet/Crumpet-Fetch), the engine Crumpet Market
  is built on, and comes with
  [Fetch's own releases](https://github.com/OnCrumpet/Crumpet-Fetch/releases). The two
  share your library (one file, which both read and write) and a GitHub sign-in made
  in Crumpet Market, which the command uses too. It does not do
  everything the app does: signing in is in the app only, and the command keeps the
  few settings of its own apart from the store's.
- **Coming from Bilby.** Crumpet Market was called Bilby until 0.5.2. On Linux, Windows
  and macOS, Bilby's folders (settings and library, cache, downloads) are moved to
  Crumpet's the first time Crumpet Market starts. On Android, Crumpet Market is a new app
  beside Bilby, and nothing comes across from it.

## Learn more

| | |
|---|---|
| [How Crumpet Market compares](docs/COMPARISON.md) | Next to Komi Store, Obtainium, GNOME Software and others, and what it leaves out on purpose |
| [Design notes](docs/DESIGN.md) | How it decides what runs on your device, and every trade-off made along the way |
| [Building and testing](docs/DEVELOPMENT.md) | Run it from source, try it as another device, and work on it |
| [Contributing](CONTRIBUTING.md) | How to report a problem, fix one, or check a translation |
| [What changed](CHANGELOG.md) | Each release, newest first |
| [Security](SECURITY.md) | How to report a problem privately, and how the release files can be checked |
| [Crumpet Market on Android](docs/ANDROID.md) | What works there and how the package is built |
| [Stores](https://github.com/OnCrumpet/Crumpet-Fetch/blob/main/docs/STORES.md) | Run a store that people can add to Crumpet Market |
| [Plugins](https://github.com/OnCrumpet/Crumpet-Fetch/blob/main/docs/PLUGINS.md) | Make a plugin and share it on GitHub |
| [Your own sources](https://github.com/OnCrumpet/Crumpet-Fetch/blob/main/docs/OWN-SOURCES.md) | Publish a list of apps on your own server |
| [crumpet.json](https://github.com/OnCrumpet/Crumpet-Fetch/blob/main/docs/CRUMPET-JSON.md) | Say how your app should be shown |
| [Recipes](https://github.com/OnCrumpet/Crumpet-Fetch/blob/main/docs/RECIPES.md) | Get an app from its maker's website, and share how |
| [Run recipes](https://github.com/OnCrumpet/Crumpet-Fetch/blob/main/docs/RUN-RECIPES.md) | What a Windows program needs in order to run on Linux, and how that is shared |

## Taking part

Crumpet Market is early and has one maintainer, and the most useful thing anyone can do is
try it on a real device and say what happened. Questions and ideas go in
[Discussions](https://github.com/OnCrumpet/Crumpet-Market/discussions); problems in
[Issues](https://github.com/OnCrumpet/Crumpet-Market/issues/new/choose). To change the code,
start with [CONTRIBUTING.md](CONTRIBUTING.md). Everyone taking part is expected to
follow the [code of conduct](CODE_OF_CONDUCT.md).

## How Crumpet Market is made

Most of Crumpet Market's code is written by an AI, Anthropic's Claude, working under the
maintainer's direction: the maintainer decides what Crumpet Market does and how it should
look and behave, reviews the work, and has it tried on real devices before it ships.
Each commit an AI wrote says so (`Co-Authored-By: Claude`), so the history shows who
did what.

In some countries, the United States among them, code without enough human
authorship is not protected by copyright. Crumpet Market's licence covers what is: its design,
the choices made in it, and the work as a whole. Using, sharing and changing Crumpet Market is
the same either way.

## Licence

Crumpet Market is free software under the [GNU General Public License, version 3](LICENSE)
(GPL-3.0-only). You may use, study, share and change it; if you share a changed
version, it must be under the same licence. It comes with no warranty.

That licence covers Crumpet Market itself. The music it plays on a TV is not part of it:
Crumpet Market downloads it from
[Crumpet-BGM](https://github.com/OnCrumpet/Crumpet-BGM), where all rights are
reserved, with permission for Crumpet's apps to play it. The apps it lists are not part
of Crumpet Market and have whatever licences their publishers chose, including paid and
closed-source ones.

Why this licence: the interface toolkit, Slint, is used under GPLv3
([details](docs/DESIGN.md#10-ui-toolkit)).
