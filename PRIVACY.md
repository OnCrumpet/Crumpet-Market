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
  torrents you brought, the licences you accepted, and, if you signed in to Steam, GOG,
  Epic or Amazon, the list of what you own there. Every Crumpet program on the device reads this
  one file, so the `crumpet-fetch` command sees the same library as the store.
- **The address of a server of your own**, if you gave one, and whether a server may be asked
  at all, in `server.json`, for every Crumpet program on the device.

If you signed in to Epic, what Epic says of the games you own is also kept by Legendary, the
program that speaks to Epic for you, in the folder `Epic` where the programs Crumpet Market
installs go (`~/Applications` on Linux). For Amazon it is Nile, in the folder `Amazon`
there. Signing out removes it.

Uninstalling Crumpet Market and removing Crumpet's folder removes the rest. On a computer where
Bilby (as Crumpet Market was called until 0.5.2) was used, its folder is moved to
Crumpet's the first time Crumpet Market starts. On Android, Crumpet Market is a new app
and brings nothing across from Bilby.

Sign-ins (a GitHub sign-in, GOG's, Epic's and Amazon's keys to your accounts there, a Steam Web API key if you
chose to keep one, a torrent client's password, a Prowlarr or Jackett key) are
kept in your system's keyring where there is one: encrypted, opened by your login, and
not in Crumpet's own files, so not in a backup or a synced folder of them either. Where
no keyring answers, they are kept in files only you can read, in the same folder: the
GitHub sign-in, the torrent client's password and the Prowlarr or Jackett key in
`library.json`, GOG's, Epic's and Amazon's keys and the Steam key in `secrets.json`. Settings › Accounts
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

- the stores and sources switched on in Settings, when you search, open, install or
  update an app;
- the Internet Archive, with every search, unless switched off;
- when you open an app's page, places that know more about it: Wikidata, Wikipedia,
  OSV.dev, OpenSSF Scorecard, Repology, endoflife.date and GitLab, and SteamGridDB
  and IsThereAnyDeal only with a key of your own. They learn which app it was. Apps
  from lists you added yourself are never asked about, and one switch turns all of it
  off (Settings, Privacy);
- when you open a game's page, once you give Crumpet Market the address of a server
  (Settings, Privacy): that server learns the game's number, your language and your network
  address, and asks Twitch and Kick who is streaming the game. They learn nothing of you from that. Only when you
  open "Live" on the page do the streams' pictures come from Twitch and Kick, which then learn
  your network address. None of it is kept on your device. The switch for the server and the
  one for what others know of an app both turn it off, and it is never asked in Family mode;
- when you open "Videos" on an app's or a game's page, which is there only once you give
  Crumpet Market the address of a server: nothing before you agree, there and once, to
  [YouTube's terms of service](https://www.youtube.com/t/terms). Then that server learns
  whose videos they are and your network address, and asks YouTube for the newest, through what Google calls YouTube
  API Services. The videos' pictures come from YouTube, which learns your network address
  ([Google's privacy policy](https://www.google.com/policies/privacy)). Crumpet Market sends
  YouTube nothing else, and keeps the videos nowhere; what it keeps is that you agreed, and
  when. "Stop showing videos from YouTube", under them, takes that back. The two switches
  above turn it off too, and it is never asked in Family mode;
- when you open "Physical copies" on a game's page, which is there only once you give
  Crumpet Market the address of a server (Settings, Privacy): that server learns
  your network address, the game's name and your country, and passes the last two on to
  Shopify, where the shops are found. The pictures come from Shopify and the shops, which learn your network address.
  What was found is not kept on your device. A switch beside the address turns it off, and
  it is never asked in Family mode;
- for the home page, the stores and code hosts of a few of your games and apps, for
  their news, unless looking for updates at start-up is switched off, and the ratings
  services, for a review, unless ratings are;
- YouTube, for the still picture of a video in a Steam news post you see;
- when you update your system: whatever its own updater contacts, its makers' news,
  Fedora's list of releases, or the place a system's image is kept;
- when you look for one of Arch Linux's packages to add to Crumpet OS (in Settings):
  archlinux.org, which learns the words you typed;
- a Linux distribution's own list of torrents, when a search names it;
- GitHub, on a TV, for the site profiles of Crumpet Browser, once a day;
- GitHub, for the list of which apps Crumpet's testers tried, once a day, unless "Show
  Crumpet's own tests" is switched off;
- ProtonDB, the ratings service GNOME and KDE use, and Cisco (once, for the trailer
  decoder), as described there;
- GitHub, for a language pack, the first time you ask for a review to be translated
  from or into a language: GitHub learns that a pack was fetched and for which two
  languages (the review itself is translated on your device and goes nowhere);
- GitHub, for the music, once, the first time it is on (on a TV it is from the start):
  GitHub learns that this device fetched it;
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
- Steam, with your own Steam Web API key, if you chose to keep one (Settings,
  Steam): about once a day, what your account owns and how long you have played
  each game, and, when you open the page of one, your achievements in it. The key is kept where your sign-ins are kept: your system's keyring,
  or, where there is none, a file only you can read;
- Epic, if you sign in to it: what you own there, a few times a day, the files of the
  games you install, and, when you start one, a one-time code for it. Legendary, the
  program that does this, comes from GitHub, and asks a server of its makers
  (`api.legendary.gl`), at most once a day, for the numbers Epic's launcher goes by;
- Amazon, if you sign in to it: what you own there, a few times a day, and the files of the
  games you install. Nile, the program that does this, comes from GitHub, and signs in as
  Amazon's own app does, so this device is on your account's list of devices until you
  sign out;
- the umu database (Open Wine Components), when a Windows game from your GOG, Epic or Amazon
  library is installed or updated on Linux: asked, with GOG's or Amazon's number or
  Epic's name for the game, whether it knows that game;
- GitHub and Flathub, when the first Android game is installed on Linux, which is off
  until you switch it on: that this device fetched the engine such games run in,
  and again when there is a newer one;
- nobody, for three things that stay with you: a TV's page for typing on a phone is
  answered only on your own network, and never for a password; a list of your apps
  kept in a synced folder is a file there, readable by whoever can read that folder;
  and how long you have played your Steam games is read from the Steam app's own
  files on this device, with nothing asked of Steam;
- for a torrent, everyone else sharing it: they see your network address and which
  torrent you are fetching, in public;
- Steam, GOG and Epic, for the games of theirs among your favourites that you do not have
  yet: about every six hours while Crumpet Market is open, each is asked what those
  games cost now, so that you can be told when one goes on sale. The store learns
  which games (by its own numbers for them) and the country prices are asked for; no
  sign-in is sent with it;
- Steam, GOG, Epic, Amazon and GitHub, only if you sign in to them, and only for what the README
  says.

## Reviews

A review written in Crumpet Market for an app the GNOME and KDE ratings service covers goes to
that service, with the name you chose and a random number made on your device. To have
your reviews removed, give the service that number (Settings › Privacy shows it), as
[its privacy page](https://odrs.gnome.org/privacy) describes. A review posted on Steam
or GOG is under your account there, and is removed there.

## Questions

Open an issue at https://github.com/OnCrumpet/Crumpet-Market/issues. For anything you would
rather not say in public, see [SECURITY.md](SECURITY.md).
