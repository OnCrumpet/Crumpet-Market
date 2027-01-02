# Privacy

Crumpet Market is an app store that runs entirely on your device. This is what that means for
what is known about you.

## What Crumpet Market's makers learn

Nothing. Crumpet Market has no server, no account and no tracking of its own, and sends
nothing to the people who make it: no usage figures, no crash reports, no device id.
There is nobody at Crumpet Market to ask for your data, because there is none.

That is how it is today. Three things are planned that would change it for those who
use them, and none exists yet:

- **An optional Crumpet Market account**, added in Settings like the sign-ins to GitHub, Steam
  or GOG, with extra features, some free and some paid. Whoever makes one tells Crumpet Market
  what the account needs; whoever does not tells it nothing.
- **Affiliate links.** Going to a store through one tells that store you came from
  Crumpet Market.
- **Sponsored apps**: apps their makers paid to have shown.

Affiliate links and sponsored apps can be switched off completely in Settings. Each of
the three will have its own switch there and will be described on this page, with
exactly what it sends and to whom, before it ships. With all of them off, and without
an account, Crumpet Market works as it does today and its makers learn nothing.

## What stays on your device

Everything is kept in Crumpet's folder on your device (`~/.config/crumpet` on Linux),
in files only you can read:

- **Crumpet Market's own settings and your recent searches**, in `market/settings.json`
  there.
- **Your library**, in `library.json`: the apps you installed, your favourites, the
  torrents you brought, the licences you accepted, and, if you signed in to Steam, GOG
  or Epic, the list of what you own there. Every Crumpet program on the device reads this
  one file, so the `crumpet-fetch` command sees the same library as the store.
- **What you switched on and off in Plugins**, in `switches.json`: other Crumpet apps on the
  device go by it too, so a place you do not want asked is asked by none of them.

If you signed in to Epic, what Epic says of the games you own is also kept by Legendary, the
program that speaks to Epic for you, in the folder `Epic` where the programs Crumpet Market
installs go (`~/Applications` on Linux). Signing out removes it.

Uninstalling Crumpet Market and removing Crumpet's folder removes the rest. On a computer where
Bilby (as Crumpet Market was called until 0.5.2) was used, its folder is moved to
Crumpet's the first time Crumpet Market starts. On Android, Crumpet Market is a new app
and brings nothing across from Bilby.

Sign-ins (a GitHub sign-in, GOG's and Epic's keys to your accounts there, a Steam Web API key if you
chose to keep one, a torrent client's password, a Prowlarr or Jackett key, the key this
device signs in to your other computers at home with, and the name and password made up for
Sunshine) are
kept in your system's keyring where there is one: encrypted, opened by your login, and
not in Crumpet's own files, so not in a backup or a synced folder of them either. Where
no keyring answers, they are kept in files only you can read, in the same folder: the
GitHub sign-in, the torrent client's password and the Prowlarr or Jackett key in
`library.json`, GOG's and Epic's keys, the Steam key, the key to your other computers and
Sunshine's password in `secrets.json`. Settings › Accounts
then says so and shows the keyrings your system can install. (On Android they are
always in those files, inside the app's own storage, which Android keeps from other
apps. Android's own backup, to your Google account or to a new phone, is told to leave all
of Crumpet Market's files out: on a new phone the library starts empty.) Signing out removes
a sign-in from the keyring. Removing Crumpet
Market without signing out does not: what is left is listed under "Crumpet" in your
keyring's own app (as "GitHub sign-in", "GOG sign-in" and so on), where it can be
removed.

## Whom Crumpet Market talks to, for you

To find, install and update apps, Crumpet Market talks directly to the stores and sites they
come from, as a web browser would. Each of them sees your network address and what
was asked of it, and its own privacy policy applies. Each also sees that Crumpet asks:
every request names `crumpet-fetch` and its version, as some of these services want.
Few people use it, so together with your network address that can tell your requests
from other people's. The
[README](README.md#your-privacy) lists every one, when, and what it learns; in short:

- the stores and sources switched on in Plugins, when you search, open, install or
  update an app;
- the Internet Archive, with every search, unless switched off;
- when you open an app's page, places that know more about it: Wikidata, Wikipedia
  (and Wikimedia behind it), OSV.dev, OpenSSF Scorecard, Repology, endoflife.date,
  GitLab, GitHub, ToS;DR and, for an Android app, Codeberg, and SteamGridDB and
  IsThereAnyDeal only with a key of your own. They learn which app it was (ToS;DR, its
  website). Apps from lists you added yourself are never asked about, and each place has
  a switch of its own (Plugins, Information about apps). On a Mac with one of Apple's
  chips, Does It ARM's list is fetched from GitHub as well, which is not told which app you
  look at;
- CISA, Have I Been Pwned, 2FA Directory and, at GitHub, JustDeleteMe, for their whole
  lists, about once a day, each with a switch there too. The lists are searched on your
  device, so none of them learns which app you looked at. Who signed a Windows program and
  the trackers in an Android app are also looked for on your device, and sent to nobody.
  A small part of an Android app's file is fetched from its own source, to see which app
  it is, whether it suits a TV and which trackers it names;
- when you open Plugins, the website of each plugin that is switched on (GitHub, for a
  few and for those people share there), for its icon, which is then kept; and when you
  open the page of one, Wikidata and Wikipedia, for what it is, unless they are switched
  off;
- when you open a system package's page, your distribution's own picture server or GitHub,
  for the app's pictures, and for those of one shown on the home page or among similar
  apps, unless "Pictures of system packages" is switched off in Plugins;
- for the home page, the stores and code hosts of a few of your games and apps, for
  their news, unless looking for updates at start-up is switched off, and the ratings
  services, for a review, unless ratings are;
- Epic and Steam, where they are switched on, while Crumpet Market is open, about once an
  hour, for the games they give away for a while. They learn the country prices are asked
  for;
- for the icon of a well-known app from Google Play in the rows you have come to, the
  day's picks, your library, your favourites or beside an open app: Flathub, or that app's
  own website, which learns that someone fetched it. It is then kept on your device;
- YouTube, for the still picture of a video in a Steam news post you see;
- when you update your system: whatever its own updater contacts, its makers' news,
  Fedora's list of releases, or the place a system's image is kept;
- when you look for one of Arch Linux's packages to add to Crumpet OS (in Settings):
  archlinux.org, which learns the words you typed;
- a Linux distribution's own list of torrents, when a search names it;
- Flathub and Homebrew, for how many install each of their most used apps, once a day and
  once a week, unless "Recommend the most used apps" or that store is switched off. Every
  device asks for the same lists (Flathub's in its language); which app is put forward
  because of one you have is worked out on yours;
- GitHub, on a TV, for the site profiles of Crumpet Browser, once a day;
- GitHub, for the list of which apps Crumpet's testers tried, once a day, unless
  "Crumpet's own tests" is switched off in Plugins;
- where these are switched on, GitHub for the lists of Scoop, deb-get and Obtainium's users,
  Homebrew, AppImageHub and Fontsource: that this device fetched their lists, which are
  searched here;
- on a Mac, the makers of the apps you have that say where their newest version is (Sparkle):
  that this device asked for the newest version of that app, as the app itself does;
- Hugging Face, where AI models can run on your device: the words you search for, which
  model's page you open and which you install; and Flathub, or GitHub on Android, for how new
  the app that runs them is. "Hugging Face" in Plugins switches it off;
- the places that keep add-ons for games and apps (GitHub, SpaceDock, Luanti's, Open VSX, Blender's,
  Kodi's and GNOME's), when you open the page of a game or an app that has some, search
  for one, or search for anything while such an app is on your device: the words you search
  for, and which game, app or add-on it was. "Game add-ons" and "App add-ons" in Plugins switch
  them off;
- ProtonDB, the ratings service GNOME and KDE use, and Cisco (once, for the trailer
  decoder), as described there;
- GitHub, for a language pack, the first time you ask for a review to be translated
  from or into a language: GitHub learns that a pack was fetched and for which two
  languages (the review itself is translated on your device and goes nowhere);
- GitHub, for the music, once, the first time it is on (on a TV it is from the start):
  GitHub learns that this device fetched it;
- Radio Browser, a public directory of radio stations, when you open Music or search it:
  your country, the words you search for (on the front of Music those you look for a
  podcast with too), the kind of station you pick and the number of a station you start.
  The station itself, and wherever stations and shows keep their pictures, see your
  network address as any website does;
- GitHub, for the list of podcasts, once a week while you use them: that this device
  fetched it. The list is searched on your device. A show's own servers learn that this
  device opened it and which episode you play; what you follow and how far you listened
  stays on your device;
- GitHub Pages, when you sign in to a store on a TV with your phone: your phone
  opens a small page kept there for Crumpet Market. The page is sent nothing of yours; what
  it hands your TV is sealed with a key shown only in the code on your TV's screen;
- GOG's cloud, for a GOG game Crumpet Market runs through Proton that has cloud saves, when
  you have signed in to GOG: the game's saves are sent there after it ends and
  brought from there before it starts, as GOG's own app does. Nothing is deleted
  there or on your device, and before a save is replaced on either side a copy of
  it is kept on your device;
- GOG, for the names of the games you own there (its public listing, without your
  sign-in) and, when you open the page of one, your achievements in it;
- GOG, for the ratings of the GOG games you played last (up to ten) and the pictures of
  those Crumpet Market shows from your library, your favourites or your account (its public
  listing, without your sign-in), when they are shown: GOG learns which games these are;
- Steam, for the names of everything you own there, when you open your Library signed in to
  Steam (its public listing, without your sign-in), and the pictures of those games that are
  on the screen: Steam learns which games these are. The names are kept on your device until
  you sign out;
- Steam, with your own Steam Web API key, if you chose to keep one (Settings,
  Steam): about once a day, what your account owns and how long you have played
  each game, and, when you open the page of one, your achievements in it. The key is kept where your sign-ins are kept: your system's keyring,
  or, where there is none, a file only you can read;
- Epic, if you sign in to it: what you own there, a few times a day, the files of the
  games you install, and, when you start one, a one-time code for it. Legendary, the
  program that does this, comes from GitHub, and asks a server of its makers
  (`api.legendary.gl`), at most once a day, for the numbers Epic's launcher goes by;
- Amazon, only if you signed in to it with version 0.12 or older: it is asked to take this
  device off your account's list of devices, and the key to your account is then deleted
  here. That is tried when Crumpet Market opens, for a week at most; after that the key is
  deleted without Amazon being told. While your system's keyring is locked the key in it
  cannot be deleted: that is done when Crumpet Market next opens with the keyring unlocked;
- the umu database (Open Wine Components), when a Windows game from your GOG or Epic
  library is installed or updated on Linux: asked, with GOG's number or
  Epic's name for the game, whether it knows that game;
- GitHub and Valve, when a Windows app is installed or started on Linux: that this device
  fetched umu, Proton and the Steam Runtime, which run it, and each time whether there is a
  newer Proton or Steam Runtime; not which app it is for. Where you chose Proton-CachyOS,
  GitHub is asked for it then, and for a newer one at each check for updates;
- Microsoft and its PowerShell Gallery, when you have Crumpet Market set up winget on a
  Windows without it: that this device fetched it;
- GitHub and Flathub, when the first Android app is installed on Linux, which is off
  until you switch it on: that this device fetched the engine such apps run in,
  and again when there is a newer one;
- nobody, for three things that stay with you: a TV's page for typing on a phone is
  answered only on your own network, and never for a password; a list of your apps
  kept in a synced folder is a file there, readable by whoever can read that folder;
  and how long you have played your Steam games is read from the Steam app's own
  files on this device, with nothing asked of Steam;
- when you install or update an app for a home server, the registry its makers publish it
  on (GitHub's): that somebody at your address fetched that app. What the app keeps, such as your
  library and its accounts, is on the computer it runs on. Which computers of yours it can run on
  (their names and addresses, and your name there) is kept in Crumpet's own files. Your password
  there is used once and not kept: a key of this device's takes its place on that computer
  until you take the computer off the list. Each time Crumpet Market opens, it asks those
  computers, and nobody else, which server apps are on them and whether they run;
- for a torrent, everyone else sharing it: they see your network address and which
  torrent you are fetching, in public;
- Steam, GOG and Epic, for the games of theirs among your favourites that you do not have
  yet: about every six hours while Crumpet Market is open, each is asked what those
  games cost now, so that you can be told when one goes on sale. The store learns
  which games (by its own numbers for them) and the country prices are asked for; no
  sign-in is sent with it;
- Steam, GOG, Epic and GitHub, only if you sign in to them, and only for what the README
  says.

## Reviews

A review written in Crumpet Market for an app the GNOME and KDE ratings service covers goes to
that service, with the name you chose and a random number made on your device. To have
your reviews removed, give the service that number (Settings › Privacy shows it,
and on a TV Plugins, under Open Desktop Ratings), as
[its privacy page](https://odrs.gnome.org/privacy) describes. A review posted on Steam
or GOG is under your account there, and is removed there.

## Questions

Open an issue at https://github.com/OnCrumpet/Crumpet-Market/issues. For anything you would
rather not say in public, see [SECURITY.md](SECURITY.md).
