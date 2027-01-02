# Changelog

What changed in each release, for people who use Crumpet Market (Crumpet Store, up to
0.9.0, and Bilby, up to 0.5.2). The newest is first. Versions follow
[semantic versioning](https://semver.org); while Crumpet Market is at 0.x, any release
may change how something works.

## Unreleased

## 0.13.0 (2027-01-01)

What stands out: one press installs everything an app needs, radio and podcasts, a Library
page for each of your stores, a Compare that sets an app's sources side by side, plugins in
a section of their own, and twice as many categories.

### Home and finding apps

- Nobody chooses by hand any more what Crumpet Market puts forward. The home page starts
  with what is most used, worked out on your own device from public numbers: the installs
  Flathub and Homebrew count, how much websites are visited, and in how many languages
  Wikipedia tells of an app. So do the rows of each kind of app. Apps that no
  list of ours names are among them where Flathub's own numbers put them there.
- Today's picks come from the same numbers, and each says why it is there: among the most
  used, on the rise, because of an app you have, updated lately and rated well, or known to
  few and rated very highly. None comes back within two weeks while there is enough to
  choose from. What you have is only looked at on your device.
- Tabs at the top of Discover, on a computer and a phone: Apps shows only the apps, Games only
  the games. Pressing the chosen one again shows everything. They take the place of the row of
  categories, which has its own page.
- On a computer the search field is at the top right of every page, and no longer in the
  sidebar as well. Press Ctrl+K to go to it.
- A row opened with "Show all" has a Back button, starts at its top, and leads back to where
  the page was.
- Radio and podcasts: a Music tab on the home page has radio stations from around the
  world, and nearly 50,000 shows with every episode straight from its makers. Crumpet
  Market plays them itself, in a bar that stays while you look about, and remembers how
  far you listened, the stations you keep and the shows you follow. Anything can be handed to another
  player instead. On a TV and a handheld they are under Categories. Each can be switched
  off under Plugins. In Family mode, shows and stations marked as explicit are left out.
- The categories are drawn: each has a picture and a colour of its own, on a page of their
  own in the sidebar of a computer, on a phone's search page, and on a TV, where what is
  in the one pointed at, a few of its apps and its sources stand beside the tiles. A
  category's page opens with its picture and what is in it, and rows on the home page
  carry it beside their title.
- There are 28 categories where there were 14, taken from what the sources file apps under.
  New are AI tools, Notes and planning, Files and sharing, Privacy and security, Maps and
  travel, Food and drink, Money, Sports and scores, Themes and wallpapers and
  Accessibility; news, books, photo and video editing, making music, and science now stand
  by themselves. Games have six more kinds, among them horror, survival and fighting.
- Paid games that are free for a limited time have a banner of their own near the top of Home,
  on a computer, a phone and a TV: Epic's free games, what makers give away on Epic, and games
  Steam gives away to keep. Each shows its usual price struck through and how long is left. What
  you have installed is left out, and what you own where you are signed in to that store.
- The tiles on Home use all of their room. A website's tile shows its address and that it
  opens in a browser, and an app without a rating or with a short description shows its
  maker, its kind, its licence or how many use it, instead of an empty line.
- Today's picks fill their banner in a wide window: more screenshots, facts about the app,
  the start of its description and, in a very wide one, all of the day's picks by name.
  About half of it was empty. A long name takes two lines; it was cut off.
- "On sale now" on Home tells about its games: a larger picture, who made it, what players
  think of it and, where there is room, the store it is from and what it is. A small
  picture, a name and a price stood in an empty tile.
- Everywhere a price is on sale, Crumpet Market shows how much is off, the usual price in
  grey and struck through, and the price now in green: on tiles, banners and search
  results, on the button that buys it, and on an app's prices, add-ons and comparisons.
- "Yours, not on this device" on Home has games from each of your stores and your
  favourites in turn, and not from one store alone.
- On a computer, in a small window, a search's results no longer run past its edge.

### An app's page

- Compare sets an app's sources side by side: price, version and age, who publishes and
  checks it, sandbox, updates, copy protection, download size, ratings and more, with what
  differs in the table and what is the same in one line. What other stores ask and the
  lowest price it has been are there too, in place of the Prices tab.
- Choosing another source on an app's page no longer empties the page: it stays as it is
  until that source has answered, and changes in one go. The part you were reading stays
  open.
- Every source on an app's page says what it asks for the app, not only the one the page
  is on.
- As many sources stand on an app's page as there is room for: "more" is only for those
  that do not fit.
- An app's Safety says more of what others know: a flaw attackers have used, leaks at its
  service, how volunteers grade its terms, whether an account there can have a second step
  and how hard it is to delete, each with a link to who says so. Each place it comes from
  has a switch in Plugins.
- An Android app says which known trackers are in it, and whether IzzyOnDroid got the same
  file from its code. On Windows, an app you installed says who signed it, and a program
  changed after it was signed is not opened, unless its source vouches for the file.
- "Similar apps" on an app's page is a row of large cards that scrolls sideways, on a
  desktop, a phone and a TV. Each shows the game's art or a picture of the app at work,
  what it does, its licence, how safe its source is, what people think of it and what it
  costs.
- On a desktop, a row of pictures and videos that is wider than the page shows that it goes
  on: arrows at its sides, a dot for each part of it, and a shade over the picture that is
  cut off. The Left and Right keys move along it too.
- The page of a well-known app suggests others that can stand in for it, picked by
  switching.software and Awesome Privacy.
- An app's page says where its makers take donations and how often its Wikipedia article is
  read, each with where it is from.
- What Wikipedia says of one app is no longer on the page of the next while that loads.
- A game that is announced and not out yet says when it comes out, and no longer that it was
  released on that day.
- On Linux, a system package's page shows what your distribution's own catalog says of the
  app: its description, what is new, who makes it and the age it is for, all read from your
  computer. Pictures come from the distribution's own server or GitHub, where it has any.
  A package whose makers rate it for adults asks first, like any other app.
- On Debian and Ubuntu, the system's packages are filed under their kinds of app.
- On a Mac with one of Apple's chips, an app's page says how it runs
  there (Does It ARM, which can be switched off in Plugins).
- On a Windows computer with an Arm processor, an app's page says whether the app is made
  for it, runs slower, or does not run.

### Games

- **Can my computer run it?** A game's page compares what the game asks for with this computer:
  memory, graphics card, processor, free disk space and more. It says what falls short, and
  where it cannot tell it says that too.
- A game's page says more about it: its genre, whether you play it alone, against others or
  as a team, and what critics gave it, each with where that is from (Wikidata).
- A game's page shows what Steam knows about playing it: accessibility (captions, text size,
  playing with the keyboard alone), HDR, which controllers it knows, and whether it can
  be shared with your Steam family.
- It also says which engine a game is made with, who wrote its music, how many can play, and on
  a desk or a phone links to its trailer (Wikidata). For a game you have installed, its own files say whether it
  has DLSS, FSR or XeSS and anti-cheat, by SteamDB's rules. Nothing leaves your computer for that.
- World of Warcraft, Hearthstone and other games found only in their maker's launcher used
  to open on a nearly empty page. Now, where a store says nothing about a game, what
  Wikipedia and Wikidata say of it is on the Overview, not only under About.
- Games from the EA app, Ubisoft Connect and Rockstar's launcher show their picture in a
  search and on Home straight away. Before, it came only once you had opened the game's page.
- A game's tile names the store it is from over its art, on a TV too, where only a dot of
  the store's colour stood ("Continue playing" now says Steam or GOG in words). In a TV's
  Library, what something else installed shows its source the same way.
- The Library has a page for each store you are signed in to: Steam, GOG and Epic. All your games
  there stand in a grid, with letters to jump to, a search, and a mark on those that are
  installed. Steam's opens with what you played last. They take the place of the long rows "Yours
  on GOG" and "Yours on Epic", and work with a remote, a keyboard, a mouse and a finger.
- A game's page at GOG or Epic now says so when you are not signed in there, as Steam's did:
  sign in from the page itself, and a game you own that installs here can be installed at once.
- A game that closes again with an error right after you open it says so, and isn't counted
  as played.
- With hundreds of games from GOG and Epic, Market is no longer busy for a minute after each
  start: the Library fetches the pictures near what you look at.
- GOG no longer says "Sign in" to somebody who is signed in, when the computer's keyring
  is slow to answer.
- Steam games that Steam has no last day of play for no longer say they were played in 1970.
- Updating or installing again a game from GOG for Linux deletes nothing you saved in its
  folder. Where something could not be moved into the new version, Crumpet says where it is.
- Before a game from GOG or Epic is removed, it says that what was saved in the game's own
  folder goes with it, and which other folders of the game go too.
- **Proton-CachyOS can be chosen for Windows games**, beside the standard Proton and
  GE-Proton: for all of them or for one, on Proton's page in Plugins. Market fetches it, shows
  how far it is, and keeps it up to date.

### Installing

- **One press installs everything an app needs.** Where a game needs its launcher (World of
  Warcraft needs Battle.net), or an app needs Flatpak, Python, FUSE or a torrent app, Market
  installs that first and then carries on by itself. It no longer tells you to go and
  install something. It still asks before it accepts a licence or changes the system, and
  where a PIN is set.
- A new Ubuntu or Debian that has not fetched its list of packages yet gets Flatpak all the
  same, and Steam comes from Flathub there, with what controllers need ("steam-devices").
- Turning on GameMode or MangoHud installs it, adding a search plugin brings Python, and a
  Windows without winget gets it from Market.

### Plugins

- Plugins is a section of its own on a TV and on a phone too: in the TV's top bar and in
  the phone's bottom bar, where it was inside Settings. There you add plugins, switch
  sources on and off, and open one source to see only what it has.
- Every place Crumpet Market asks about apps is a plugin now, with a switch of its own:
  Wikipedia, Wikidata, ProtonDB, the ratings service and the others, in the group
  "Information about apps". They were behind a few shared switches in Settings. What you
  had switched off there stays off.
- You can sign in to GitHub, Steam, GOG and Epic Games on their own cards in
  Plugins. Accounts in Settings still has them all in one place.
- Plugins have their own icons, and a page like an app's: who runs it, what Wikipedia
  says of it, its website, and how many of your apps came from it.
- A plugin that is an app too, such as Steam, has its switch, sign-in and settings on the
  app's own page, under "Plugin".
- The source "Makers' websites" is called "Direct" now.
- Proton, which runs Windows apps on Linux, is a plugin beside Teacake: its switch, the
  choice of GE-Proton and the choices of each Windows app are on its page in Plugins, and no
  longer in Settings.
- What you switch on and off in Plugins (sources, information about apps, Proton and
  Teacake) is kept where other Crumpet apps on the device find it, so that each is one
  choice for all of them. What you had chosen is carried over.
- Make Crumpet better suggests much more: signing in to Epic too, plugins and
  themes other people share, more places to get apps from, a second kernel, a keyring,
  Family mode and more, each only where it applies. The first few are on the home page as
  small banners, each with its button and "Not now".

### On a TV

- On a TV, every account (GitHub, Steam, GOG, Epic and the stores you added) is
  signed in to from one screen, with a code to scan, a link with a code to type on any
  device, and a button to sign in on the TV itself. Epic could only be signed in
  to on the TV before, and GitHub had no code to scan.
- On a TV, Manage is a button beside Open, no longer a tab further down. It opens a menu of
  what can be done to the app, with Remove last. Remove still asks to be pressed again, and
  moving away takes it back.
- On a TV, the other ways to use a service (VacuumTube or FreeTube for YouTube) are behind
  "More ways", a button beside Open or Install, instead of under a tab. Its list shows
  every one of them with its picture, and what is known of the one the remote is on, in
  the language Crumpet Market is in.
- On a TV, everything under an app's Safety and About can be pressed, and is seen whole. Its
  description, Wikipedia's and the security review each open on a page of their own to
  be read, in place of a part of the page that had to be found before it could be scrolled.
- An app's technical details on a TV now begin with what will happen when it is installed.
  "Compare side by side" is under Overview, and an address that several buttons led to has one.
- The banners between the rows on a TV's home page are told apart at a glance: the week's top
  chart counts its places, news shows the posts themselves, a review is quoted beside its
  app, apps that do the same job stand side by side with their facts, and "Room on this
  device" draws how full the disk is. Each has its own colour and sign.
- At the top of a TV's home page, a name too long for its place moves along until it was
  shown whole, and the price stands with the facts under the name. The boxes beside it are
  always about the app itself: how it is rated and used, who makes it, when it came out,
  whether a controller works with it, its size, its age rating and more.
- On a TV's home page the row "Browse one source" stands among the first rows, where the
  remote can reach it. It was the last one, and more rows kept coming in above it.
- In a TV's Settings the list holds only what can be pressed. Everything there is to read is
  in the panel on the right, beside the setting it belongs to: what a source does to keep
  you safe, what leaves this device, where sign-ins are kept, what takes room. A panel
  longer than the screen is read on with Right.
- On a TV with a PIN, a sign-in that opens in Crumpet Browser asks for the PIN and installs
  the browser, where it used to send you to the browser's page.
- On a TV that nobody has touched for five minutes, the music now fades out. It used to leave
  a low hum with a faint hiss playing for another five.
- The sounds of moving about are always equally loud. They no longer fade when the music
  does, or follow how loud the music is set in Settings.

### Android

- On Linux, Android apps are apps of all kinds now and not only F-Droid's games: the rest of
  F-Droid's, those of other repositories, and those that makers publish themselves with a
  checksum. A version made for Linux still comes first, and an update never swaps one for the
  other.
- What concerns Android apps on Linux is in Plugins now, and no longer in Settings: a plugin
  named Teacake switches them on and off. F-Droid and the app repositories, IzzyOnDroid among
  them, are listed also while Android apps are off, and switching one on switches them on.
- Where you set up Droidloom, new Android apps go there. More of them work in it.
- An Android app that could not be removed stays in your Library, also where a version for Linux
  had taken its place.
- On Linux, an Android app's page now says beside Uninstall that what you saved in the app goes
  with it. On a TV it is said as Remove asks to be pressed again. Until now only the Library
  did. Where a version for Linux took the Android app's place, both say which of the two loses
  what you saved.
- On Android, well-known apps from Google Play show their icons on Home and in the library
  without their pages being opened. The icons come from Flathub or the makers' own websites,
  not from Google Play.

### Settings and this device

- In Settings, the language, the browser web apps open in and the country for prices are
  each chosen from a list that drops down, in place of rows of buttons. Typing the
  beginning of a name goes to it.
- On a wide screen, Settings, This device, Library, Plugins and Make Crumpet better stand
  in the middle of the window, as an app's page does.
- The page about your device shows your system's own logo and its name by itself, with the
  version and edition beside it. What is known of the device stands in boxes, with how full
  the disk is. In a TV's Library the system's card has the same, and its name is no longer
  cut short.
- Settings says more plainly what the game controller switch is for.

### What is gone, and security

- Crumpet Market no longer uses three sources whose terms do not allow an app that earns
  money. What you already have from them stays.
  - **Xbox Game Pass and Xbox Cloud Gaming.** Their games are no longer listed or searched,
    and a game no longer says that it is included with Game Pass. Xbox Cloud Gaming itself is
    among the web apps and opens at Xbox's own page. A cloud game you put among your apps or
    favourites still opens, and can be removed.
  - **Google Play's pages.** Well-known Android apps are still found by name, and any app by its
    link, but only with their name: Google Play has their description, pictures, rating
    and price, one press away. With an age chosen in Family mode they are no longer offered,
    since nothing here says for what age they are.
  - **Signing in to Amazon Games.** Crumpet Market no longer shows what you own there and no
    longer installs or updates it. Games you installed stay, start and can be removed, but
    Crumpet no longer updates them, and cannot install one again that you removed: it says so
    first. If you were signed in, Amazon is asked to take this device
    off your account and the key is deleted, the next time Crumpet Market opens.
- Another program on the same computer can no longer cut Crumpet Market off from the desktop's
  message bus with a broken message (RUSTSEC-2026-0724).

## 0.12.0 (2026-12-27)

What stands out: Epic Games, Amazon Games and Xbox Cloud Gaming join your other stores,
the places apps come from have a section of their own, Plugins, where people can share
theirs too, a search says when an app isn't offered on your device, and pressing a tag on a
game finds the best games of its kind.

### Games

- **Epic Games is a source.** Its shop can be searched and browsed like the others, with
  prices in your country, what is discounted and new, and the games Epic is giving away
  right now. Favourites from it are watched for sales.
- **Sign in to Epic to have your games there in your Library** (Settings, Accounts), to
  install them and to start them, on a computer or a TV. Epic has no official way for
  other apps to do this: Crumpet Market uses Legendary, an open program, and it can stop
  working when Epic changes something. On Linux the games run through Proton.
- **In Family mode the games you own on GOG and Epic and have not installed are not
  listed**: their lists do not say which are for adults, or for what age. A game's own page
  still opens, if Family mode lets it.
- With several hundred games in a store's library, Crumpet Market opens sooner and stays
  responsive while their pictures are loaded, and the page you open gets its picture first.
- **Sign in to Amazon to have your Amazon Games in your Library** (Settings, Accounts), such
  as those that came with Prime, to install them and to start them, on a computer or a TV.
  Amazon has no official way for other apps to do this: Crumpet Market uses Nile, an open
  program, and it can stop working when Amazon changes something. On Linux the games run
  through Proton. Signing out also takes this device off your Amazon account's list. They are
  not listed while Family mode has an age limit.
- **Games of Battle.net, Ubisoft Connect, the EA app and Rockstar Games** are in search,
  beside the same games at Steam and Epic. "Open in Battle.net" opens the maker's own
  launcher on the game, where you sign in and install it; where the launcher is not on this
  device yet, Crumpet Market shows you its page first. On Linux both run through Proton.
- **Xbox Cloud Gaming is a source.** The games your Xbox Game Pass membership streams to a
  browser are in search, and can be added to your apps and opened from there. Which ones
  there are depends on your country. A copy to have on your device is shown first.
- **What is on PC Game Pass**, and what is new to it, are lists of their own on Windows.
- On a 64-bit Linux, Crumpet Market can offer F-Droid's Android games beside the others,
  through [Teacake](https://github.com/OnCrumpet/Teacake), which it sets up (on 64-bit ARM
  it must be there already). It is off until you switch it on in Settings › What is shown.
  Each says that it is made for Android, a version made for Linux goes first, and a TV is
  offered only those made for a controller or a TV.
- Pressing a tag on a game's page ("Roguelite", "Open World") lists the best games of that
  kind, from Steam, GOG and Flathub, in every language. It used to look for the word, and
  found games with "Roguelite" in their name.

### Finding apps

- A search for an app that isn't offered on your device now says so, above the results:
  whether it is there for other devices, has closed, or is only on its makers' own
  website, with a button that goes there. It also says when no app of the name you typed
  was found, so that the closest names aren't taken for it.
- A search no longer finds a website by the ending of its address ("recip" gave one that
  ends in ".recipes"), and websites recognised as offering films, comics, broadcasts or
  programs with no sign of a right to are no longer suggested.
- A game that has to be bought no longer comes before a free app because the half word you
  typed begins a later word of its name, and a well-known website comes before a little-used
  project of the same name ("bbc").
- Apps that Crumpet's own testers tried say so: "Tested on Fedora Linux" on the tile,
  and on the page which version, on what, when, how it went and whether a person or an
  AI did it. One that did not work in a test says that too. It counts a little in a
  search, nobody can pay for it, and Settings can switch it off ("Show Crumpet's own
  tests").
- Search results keep their place once you are among them: what other sources find
  while you look is added after it, and OK does nothing for a moment on a result
  that has just taken another's place. A picture arriving no longer sends a TV's
  remote back to the first result.
- Apps that share one project on GitHub, such as Ente's Auth and Photos or Bitwarden and its
  command-line tool, each have a page of their own, with their own name, versions and updates.
  One you have already moves to its own page with its next update, or when you open its page.

### Plugins and other stores

- Sources have moved out of Settings into a section of their own, Plugins: a card and a
  switch for each place apps come from, and a page for each that says how safe it is and
  what it is sent. Everything about torrents is on the Torrents page. On a TV, Plugins is
  a section of Settings.
- Each store you added can be switched off by itself and kept.
- Community lists plugins other people share on GitHub: sources of apps, recipes,
  which say how to find apps on their makers' own websites, and themes. Before one is
  added, Crumpet Market shows who made it, what it can do and what to know first, and
  says that it doesn't check it. For recipes it names the websites. Those that can't be
  used here are named with the reason, and so are those reported for harm. If one you
  added is reported later, Crumpet Market tells you. In Family mode Community shows
  nothing.
- A theme changes Crumpet Market's colours, for light pages, dark ones or both. One that
  would make text hard to read is hidden, and colours that carry a meaning, such as a
  warning's, stay as they are. You can keep several and use one.
- Settings has one box to add a store somebody else runs, by its address: a Flatpak
  store, a store in Crumpet's own signed format, a list of apps, or on Android an
  F-Droid repository. Crumpet Market says who runs it, shows its key and asks before
  adding it. A `.flatpakrepo` file opens the same question.
- A store you added can have accounts of its own: sign in with a short code or your
  phone, install what you bought there, and send it your review.
- Apps installed from a Flatpak store other than Flathub are opened, updated and
  uninstalled from the Library.
- An app's makers can say how it should be shown, in a `crumpet.json` in their
  project: its name, description, icon and pictures.

### Your apps and what is installed

- On a TV, Start on a controller searches for what you typed, as the Menu key does.
- An install from Flathub no longer stands at 99% while it is being put in place, and
  one that the system ended because memory ran out says so.
- "The install stopped" goes from an app's page as soon as you try again.
- While Flatpak is still asked what an app brings with it, the button says "127 MB or
  more" and not the app's own size alone, which was then several times as much.
- "Opening…" stays until another window comes to the front, for up to 25 seconds, and
  not only for four: a large app takes longer than that to show itself.

### Family mode and privacy

- With a PIN set, switching on "Offer Windows apps" asks for it, as switching on any other
  place apps come from does. Switching it off needs no PIN.
- With an age chosen in Family mode, apps from GitHub, GitLab and Codeberg, where nothing is
  rated, are left out, except those people picked for Crumpet's own list.
- Family mode and the PIN stay as you last set them when you go back to an older
  Crumpet Market for a while and then to the newer one again.
- **A sign-in to a store is no longer lost where the system's keyring is locked**, as on a
  computer or a TV that logs in by itself: it waits in a file only you can read, and moves
  into the keyring once that is open when Crumpet Market starts.
- What leaves this device now names archlinux.org, which is told the words you type
  when you look for one of Arch Linux's packages on Crumpet OS.

### Windows programs and Windows

- Remove in the Library uninstalls winget apps also on a Windows where nobody has agreed
  to the Microsoft Store's terms. The app was taken off the list and stayed installed.
- An app stays in the Library until winget, or the system's own package manager, has
  taken it off, and Crumpet Market says so where that did not work. Until then it is not
  offered to open, and no update puts it back.
- An app that winget installed can be opened from Crumpet Market. Its page offered only to
  install it again.
- **A Windows program that opens itself once it is installed**, as Battle.net and the EA
  app do, no longer keeps its installing going on Linux until you close it.

### On a TV

- On a TV a game's picture is as wide as its tile, and under it are what players think of
  the game and what it costs. "Continue playing" says what players think of a game too,
  beside how long you played it.
- GOG games show their wide picture, where some kept the small upright cover that an
  earlier version had fetched.
- On a TV the first page's View button has a ring round it when the remote is on it, and
  notes and small print are lighter (a theme of your own keeps its colours).
- High contrast: on Linux, Crumpet Market turns black, white and firm lines when the
  desktop's setting for more contrast is on, and back when it is off. A home screen can say
  it as well, with `CRUMPET_CONTRAST=1`.
- Soft music on a TV while you look about, made for Crumpet Market. It steps back for the bells
  of an install, which end with a chime that says how it went, and only its ambience stays
  while you type or read a long text. It is silent during a video or behind another window.
  Settings has three levels and Off, and a computer and a phone can switch it on too. It is
  fetched from GitHub once, 8 MB, the first time it is on.
- On a TV, the list of everything known of an app shows as many as there is room for,
  and a bar beside it says when there are more: "All 8 things" opened seven.
- With animations off, the description on a chosen card with a long name is no longer
  drawn across where the app is from.

### Android and Ubuntu Touch

- Crumpet Market can be installed on Android devices with a 32-bit system, as many TV
  sticks and boxes have: they get a package of their own, `…-android-armv7.apk`.
- The licences of FreeType and of Android's cpufeatures, which are part of Crumpet Market
  on Android, are among the notices in About.
- On Android, Remove says that it uninstalls the app. It said that it only forgets it.
- On Ubuntu Touch, OpenStore's apps can be searched, installed, opened and removed in
  Crumpet Market, without a password.
- On Ubuntu Touch, tapping a text field brings up the phone's keyboard, Crumpet Market
  no longer draws a second title bar under the phone's own, and it knows the device for
  what it is.

### Help in getting started

- A new page, "Make Crumpet better", suggests a few things that would make Crumpet
  Market work better for you: signing in to GitHub, Steam or GOG, updating apps
  automatically, or the TV layout when a controller is connected. It is worked out on your
  device and sends nothing. "Not now" puts a suggestion away for 30 days, and the second
  time for good.

## 0.11.0 (2026-12-25)

What stands out: your apps and settings are better protected, an app updated while it is
open is offered a restart, the app you typed comes first, and Crumpet Market on a TV can be
read by a screen reader and used throughout with a remote.

### Your apps and what is installed

- An app that was open while it was updated went on as its old version with no word of
  it. Crumpet Market now asks whether to restart it, once everything has been updated. An
  app that does not close is left open, so that nothing unsaved is lost. For Flatpaks,
  AppImages and the system's packages, on Linux.
- A Flatpak file from a project's page never takes the place of another app you have
  without asking, and cannot add a place to install from or change the shared parts other
  Flatpak apps run on. Apps from Flathub only ever come from Flathub.
- An app from GitHub, GitLab or Codeberg whose project now belongs to somebody else is not
  updated before you have said yes. What comes over an unencrypted address with nothing to
  check it against is never updated by itself.
- A question before an install belongs to the app it was asked about. When a link opens
  another app's page meanwhile, the question goes away with the first one's.
- An app that another one needs first shows the licences its install accepts, and asks,
  before it is installed.
- When Crumpet Market updates itself, the file from before stays until the new one has
  started. An AppImage of your own is only replaced once the whole new one is on the disk.
- An app's page can be left while it installs, and an install that ended no longer keeps
  Crumpet Market from closing or holds up updates. When one update from the AUR fails, the
  ones behind it still go in.
- An app from a project that releases several programs is updated to its own next version.
- Remove says what it does: that it uninstalls an app from this device, where it does. A
  Flatpak stays in the Library until Flatpak has uninstalled it.
- Apps from Flathub show how far their download has got in every language, and how much
  comes down in all, with the parts they share with other apps where those are missing.
- An app installed with the `crumpet-fetch` command stays in the Library when the disk was
  full for a moment.
- "Save my list" does not write over a list from another device that waits in the downloads
  folder.

### Finding apps

- A search puts the app you typed first, and finds more of them: about 190 more well-known
  Android apps by name, and Arch and Windows packages that go by exactly that name.
- Different programs that share a name are no longer offered as one, and one app that was
  listed two or three times is one result.
- A project on GitHub, GitLab or Codeberg is shown as one of an app's sources only where
  the app's own listing names it, or Crumpet Market's lists do. Any other is a result of
  its own, so some real projects that no listing names now stand beside their app.
- Apps that have closed, were replaced or are far behind say so, and so do Windows programs
  that can't do their job on Linux.
- Descriptions with a letter such as "é" or "：" right before a picture are shown again,
  with their pictures and reviews. Release notes written as one endless line no longer
  freeze the window.
- The page of one of Crumpet's own apps says that Crumpet makes it and that nobody else
  has reviewed it.
- Pictures are shown whole, in their own shape, on a desk, a phone and a TV. They were cut
  to fit, and a black bar lay over the lower part of a game's card.
- An app that is not from a store of games says when it was last opened and how long it
  was used, not when it was "played".
- An Android app repository you add shows its address, and its apps are described in the
  language Crumpet Market is shown in.
- Torrent files from Prowlarr and Jackett can be fetched again where they ask for their key.

### Privacy, Family mode and sign-ins

- A new switch in Settings, Privacy decides whether Wikidata, OSV.dev, ProtonDB and other
  places are asked about the apps you look at. Apps from lists you added yourself are never
  asked about.
- "What leaves this device" in Settings, the README and the privacy policy name every place
  Crumpet Market asks by itself, and what each is told. Six kinds were missing.
- With the update check at start-up switched off, the home page does not ask for news of
  your apps either.
- With a PIN set, setting up Steam, Flatpak or snapd, and turning on Flathub or multilib,
  ask for it. The wait after three wrong PINs goes on when Crumpet Market is closed.
- Family mode also holds for apps that are only shown because apps for other devices are,
  and with an age chosen, choosing another country asks for the PIN.
- When the Family mode settings cannot be read, or a PIN could not be saved, you are told.
- Signing out of Steam or GOG clears the sign-in window's session on every system. A Steam
  key Crumpet Market made is only ever taken away from the account it was made for.

### Linux

- Crumpet Market shows its first page sooner on a system with a long package list and no
  Flathub, takes about a quarter less memory, and does next to nothing while left open.
- On Crumpet OS, Settings › Updates can change the system itself: add Arch Linux's own
  packages, remove them, move everything to Arch's newest, and go back to the tested
  system. An update that does not go together with a package you added says which one.
- On Crumpet OS, Crumpet Browser is shown as installed, with Open. It is part of the
  system, and was offered for installing all the same.
- On a system that updates as one whole image (Fedora Kinoite and Silverblue), the update
  shows which step it is on, how much has come down and how fast, with its log from the
  first line.
- On Arch, Repair works when only the update itself could see that the kernel's files are
  missing, waits while Discover or another updater is at work, and leaves kernels and
  drivers you hold back at their version. A restart is offered to finish it.
- The sidebar, a phone's heading and a TV's top bar say when an earlier update did not
  finish.
- Torrents work on a system where IPv6 is switched off.
- A long link or file name opened while Crumpet Market is running, or still starting,
  arrives whole in that window.

### Windows programs and Windows

- On Linux, about 780 more of winget's Windows programs can be installed through Proton,
  TIDAL and Robo 3T among them. One that only comes in Windows' own app package format
  (MSIX), as Microsoft Teams does, says that this is why it cannot be installed.
- An update of a Windows program on Linux keeps its settings and everything saved in it.
  Each program has a folder of its own, which goes only when you remove the app.
- While a Windows program is being set up on Linux, its page, the Activity list and the
  corner say what is being done instead of standing at "Downloading · 100%".
- Run recipes say which program they start and with what, and one you chose that is no
  longer on the list can be changed for another, or none.
- After a GOG game ends, you are told when its saves here and in GOG's cloud have both
  changed. A game you removed and install again gets its saves back.
- On Windows, an installed Crumpet Market updates itself without opening its installer. A
  copy that Scoop or the system's package manager installed leaves updating to it.

### Android

- Crumpet Market is built for Android 16, and an install is confirmed once: it no longer
  asks again while Android is still working on it.
- A download goes on when Crumpet Market is swiped away, and the app is in your library
  when you come back. Changing the text size no longer starts the page again.
- Android's own backup leaves Crumpet Market's files out, so sign-ins and keys stay on the
  device they were made on. "Save my list" in Settings takes your apps to a new phone.
- On a tablet, Crumpet Market's name and search field no longer lie under the status bar.
- On Android 10 and 11, names in Hindi, Arabic, Chinese, Japanese, Korean and other
  alphabets no longer show as empty boxes.
- Google Play Protect refuses to install or update Crumpet Market on devices with Google's
  services for now.

### On a TV

- A screen reader says what the remote's highlight is on as it moves, what is typed, a
  question that comes up and a message at the foot of the screen. Before, it said nothing.
- Holding OK down or pressing it twice counts as one press: it no longer removes an app,
  signs out, pauses an install or starts an update nobody chose. "Press OK again to remove"
  stays until the remote moves away.
- Everything can be read to its end with the remote: a long review, the log of an install,
  waiting system updates, Wikipedia's text, a long list of torrents, the last settings.
- "Sign in to GitHub" shows its code wherever it is pressed, and "Connect your Steam
  account" and "Free up room" open Settings on the row they are about.
- The question for the system's password is no longer hidden behind an update's log.
- Crumpet Market is drawn at the size of text set on Crumpet OS's home screen, up to 1.3
  times the usual, and nothing runs off the screen in languages with longer words.
- The on-screen keyboard has a language's own letters: ä, ö, ü and ß in German, and those
  of French, Italian, Portuguese and Spanish. The downloads folder is typed with it too.
- With a real keyboard, capitals and signs made with Shift can be typed.
- A search that finds nothing says so, and the highlight no longer goes out of sight.
- Today's picks stop turning by themselves once you turn them with the remote.
- An app's page says "Made for TVs" or "Works on TVs".

### Keyboard, screen readers and languages

- For a screen reader, buttons begin with the words drawn on them, a card says its price,
  rating and sale, and what is chosen, short messages, results and errors are read out.
- The keyboard is not lost any more once a button takes itself away or a window closes, and
  the browser list, "Which of these is it?", an update's log and the PIN can be used with
  the keyboard, a controller and Android's Back.
- Page Up, Page Down, Home, End and Space move a page along.
- Words on today's picks can be read whatever colour the app's icon is.
- On a narrow phone, Settings and an app's buttons fit the screen in languages with long
  words.
- About 150 translated texts that said something else than the English are put right,
  across all eleven languages, and texts that had stayed in English are translated.
- Numbers of games, days, hours, stars and tries are said in the form each language has for
  them. In Arabic, the two versions of an update are no longer turned round.

## 0.10.4 (2026-12-22)

- A misspelt name ("streamio") brings up what was meant (Stremio) even when one of the
  stores cannot be reached.
- On Crumpet OS, Crumpet Market shows and installs the system's updates, offers to go
  back to the version before, and says when a new version did not start. It never
  uses pacman there, and is itself updated with the system.
- Crumpet Market is there for Linux on 64-bit ARM (`aarch64`) too: an AppImage that keeps
  itself up to date, and an archive of the program.
- Crumpet Market is in the Library once. After its project was renamed, an update was
  listed as a second app beside "Crumpet-Store", the older file stayed on the disk, and
  an older copy opened by hand no longer handed over to the newest one.
- An app whose project is renamed on GitHub, GitLab or Codeberg keeps its one place in the
  Library, with what you chose for it, instead of being listed twice after an update.
- "Restart Crumpet Market now" after an update could close Crumpet Market and leave
  nothing on screen, on a computer where its window takes a few seconds to come. It had
  been updated, and opened when it was started again by hand. It opens by itself now.
- An app or game opened from Crumpet Market could close by itself some time after
  Crumpet Market was closed. It stays open now.
- Newer Steam games have their wide picture on their page, where most had none, and a
  GOG game has its picture in full colour instead of a grey one.

## 0.10.3 (2026-12-22)

- On a phone, the page of an app with many words for its kind is no longer wider than the
  screen: it had lost its right margin.
- What an app is made for now comes from its makers' own word, read from your
  distribution's app catalog as well as Flathub's: a phone app on postmarketOS or Mobian
  is shown as made for phones, and an app is called "made for a desk"
  only where its makers say it needs a mouse, a keyboard or a large screen (every
  package on postmarketOS read "Desk" before).
- On a TV, an app nothing is known of says "Not checked on TVs" on its page and in
  the preview, instead of "Desktop app"; what its makers say needs a mouse comes after
  the rest in a search, as phone apps already did.
- What is installed counts too: each installed app's own AppStream file and its menu
  entry's phone keys (the ones Phosh goes by) say what it is for, so on postmarketOS,
  which has no catalog until its software centre fetches one, GNOME Calls, Chatty and
  the rest are known as phone apps.
- On a phone, "Made for phones" is said as the good news it is there, no longer as a
  warning that the app needs a touch screen.
- On a phone, an app LinuxPhoneApps.org's testers found to work well on one says
  "Works on phones", with their name, and comes a little ahead in a search; what its
  makers say needs a desk stands back. LinuxPhoneApps.org is credited in About.
- A gaming handheld (Steam Deck, ROG Ally, Legion Go and others) is known as one: "This
  handheld" instead of "This TV" or "This Linux computer", and its own controller no
  longer brings up the question whether you are on a TV. There, an app says "Works on
  handhelds" where a gamepad drives it or Valve found it playable on the Steam Deck, and
  "Unsupported on Steam Deck" where Valve lists it so. It has the layout driven with a
  controller, in Steam's gaming mode and on its desktop alike; there its title bar and
  the taskbar stay, and a finger or the trackpad can press the top bar and move through
  the page. Settings has the desktop layout for who prefers it.
- In the TV layout, the words for an app's kind over the rows no longer run under the
  figures beside them: those that fit are shown.

## 0.10.2 (2026-12-21)

- When a full disk cuts a system update while a kernel is being written, the page
  says your computer may not start, also on CachyOS, where it cannot look inside
  /boot, and says it again when Repair has to wait for room. Repair also puts back a
  kernel whose modules the full disk left unindexed. After Repair, a restart is asked
  for when the kernel you are running was replaced.
- A disk that fills during a system update no longer closes Crumpet Market without a
  word: the graphics driver's cache on disk, which it wrote into, is left off for
  Crumpet Market itself (the games and apps it opens keep theirs).
- On Android, when allowing Crumpet Market to install apps is needed while you are
  elsewhere, the setting opens once you are back (it opened behind, and the page
  waited for good).
- On Android TV and Google TV, Crumpet Market opens in the TV layout by itself, the
  TV's home screen shows its banner, its quiet sounds play, and only its own keyboard
  comes up for the remote (Android's took the letters). In the other layouts the
  D-pad's arrows move between buttons, as Tab does.
- On Android, an installed app has Open, and Uninstall asks Android, which asks you:
  the app leaves the library only once Android has removed it, and one removed in
  Android's settings leaves it too.
- On Android, a download goes on when you leave Crumpet Market, with a notification
  while it lasts. When Android asks about an install while you are elsewhere, a
  notification asks, and the question comes up again when you are back; the page
  says what it is waiting for, and Cancel works there. Allowing Crumpet Market to
  install apps carries the install on, with no second download.
- On a TV, a search puts the TV's own build of an app first. A device without
  Google Play is no longer offered Google Play's apps, and a GitHub app on Android
  is no longer called a desktop app or said to run without a sandbox.
- On Arch and CachyOS, "Restart now" is never offered while a kernel's files are
  missing, and a healthy system is no longer told that an earlier update did not
  finish (packages with no files of their own, such as `base`, looked like a cut).
- Repair puts back a kernel a full disk or a power cut broke: an empty start-up image
  or preset, a kernel whose files went with its record, or a record pacman cannot read
  any more, which left Repair stuck. GRUB's menu is only written once every kernel has
  its start-up image, and the kernel that still works is not touched in the same step.
- After "Keep a second kernel", the kernel you had stays the one GRUB starts first.
  The advice on which kernel to choose names one that starts, never the one running.
  When the disk fills part way through an update, it no longer says nothing was
  changed, and snapper's snapshots are named as what may be holding the room.
  "Update all" waits until the system is repaired. If a full disk cuts short a file
  Crumpet Market is reading, it starts again and says why, instead of vanishing.
- A software source that stops every system update now has its "Switch it off"
  button: in the update's dialog, on the system's card and on a TV's row. Check again
  names that source instead of saying, over and over, that the list of updates has
  not been fetched yet, and that line is no longer shown beside updates that were
  found.
- On postmarketOS and Alpine, apps from the system's own repositories can be
  installed; their source is called apk, and their manuals and translations are no
  longer listed as apps. On Bazzite, a package added live can be uninstalled straight
  away. The system's page shows how much room is left as of the last check, and on
  Arch, which kernel the computer was started from after the usual one failed.
- On an Arch with multilib switched off, as a fresh one has it, Steam and other apps
  that need 32-bit libraries are shown from multilib with "Turn on multilib" as the
  main button, and Steam's page no longer leads with a Windows build. Turning it on
  edits only multilib's own two lines in pacman.conf (the file as it was is kept
  beside it), with one password; Settings › Sources offers it too, on the desk, the
  phone and the TV.
- Uninstalling a Flatpak also removes the runtimes no other app uses any more, which
  stayed behind (1.7 to 2.5 GB each time).
- On CachyOS and Arch, Crumpet Market no longer says the kernel's files are missing
  when it only cannot look inside /boot (CachyOS keeps it for the administrator), and
  it knows where Limine, GRUB, systemd-boot and unified images keep their kernels. The
  update and Repair check them themselves, as the administrator.
- A system update installs each kernel by itself, after everything else, and checks
  it before the next: a power cut or a full disk can no longer take away every kernel
  at once. The page names the second kernel to choose in the start menu if the
  computer doesn't start, and "Keep a second kernel" puts it in GRUB's menu.
- Repair does nothing on a nearly full disk and says so, rebuilds start-up images with
  the system's own tool (Limine's on CachyOS), leaves a healthy kernel alone, mends
  package records a cut emptied, and no longer reports success after pacman failed.
- Removing a second kernel takes its headers and modules with it.
- The Library says "Your apps are up to date" where the system has updates of its own.
- Installing Steam on an Arch without an NVIDIA card no longer brings NVIDIA's driver:
  the one that fits the device is named for each kind of driver pacman would pick.
- A project on GitHub is no longer marked installed only because a system package of
  the same name is (the CachyOS kernel); only apps the system installed count.
- An app that Flathub has, where Flatpak can be set up with one button, no longer
  loses Best here to a Windows build run through Proton.
- A page no longer says "Installed." after its app was removed.
- Going back to the previous system image asks "Restart to go back", not "Updates
  installed".
- On postmarketOS and Alpine, the system's own packages (apk) are offered beside
  Flathub, installed and removed with the system's password prompt, and the system's
  updates are checked and installed through apk. Where apk has not fetched its lists
  yet, the system says so, and Check again fetches them.
- A Linux whose package manager Crumpet Market does not know no longer says "Up to
  date" in green: it points to that system's own updater.
- The AppImage started on a musl system (Alpine, postmarketOS) now says which file
  to use instead of failing with "not found".
- On Windows, Crumpet Market now comes with an installer
  (`crumpet-market-…-x86_64-windows.exe`). It installs for you alone, with no
  administrator's password, into your own Programs folder, with a Start menu entry,
  and the Visual C++ runtime beside it, so it starts on Windows 10 and Server, which
  have none of their own. It is in Windows' list of apps to uninstall; uninstalling
  keeps your settings and library unless you tick that they should go too.
- If you ran an earlier Crumpet Market straight from the downloaded file, updating it
  runs this installer: the installed copy, in the Start menu, is the one to keep. The
  old file stays where you saved it, and you can delete it.
- The .zip of the program, with the same runtime beside it, is still there for anyone
  who wants it without installing.
- While Repair puts right what a cut-off update left, the system's page says
  "Repairing…", not "Installing updates…".
- A password refused at the system's prompt is said as that, not as "wasn't given".
- A system update on Debian or Ubuntu that fails clears what apt downloaded for it, which a full disk needs back.
- On Windows without winget, or with one too old to use (Windows 10's own), winget's
  apps are no longer offered as if it worked, and Settings › Sources offers to set it
  up: it opens App Installer's page in the Microsoft Store.
- On Windows Server, which has no Microsoft Store, the Store is no longer listed as a
  source or as Best here.
- On Windows, an app installed through winget stays in the Library (it was forgotten,
  its page offering Install again), and its Uninstall has winget take it off.
- An app installed from a Windows Installer file (.msi) is uninstalled by Windows
  Installer when it is removed; where that cannot be done, Crumpet Market says it
  is still installed instead of "removed".
- The AppImage starts on desktops without the X11 keyboard library (Debian's and
  Arch's XFCE): it carries its own copy, used only where the system has none.
- Updates apt keeps back (held on purpose, or Ubuntu bringing them out in stages)
  are named on the system's page, which says "Up to date, with updates held back"
  instead of a plain "Up to date".
- The Library's "Check for updates" looks for the system's updates as well, and says
  "Your apps are up to date" of the apps alone.
- On Arch without pacman-contrib, updates are still found: fresh package lists are
  fetched into a copy of pacman's database, as `checkupdates` does, and where that
  cannot be done Crumpet Market says the check couldn't run instead of "Up to date".
- On Arch and CachyOS, installing something that needs a graphics driver (Steam asks
  for a Vulkan driver) brings the one that fits the computer's graphics, by the rules
  CachyOS's chwd follows, instead of whichever pacman lists first. That was mesa-git
  on CachyOS, which stopped Steam installing, and NVIDIA's driver on a computer
  without an NVIDIA card.
- On Arch and CachyOS, before a system update, Crumpet Market reads Arch's news (and
  CachyOS's): an item published since the last update that names a package in this
  one is shown first, with "Read it" and "Update anyway".
- On Arch, settings files an update left to merge by hand (`.pacnew`) are named on
  the system's page, with how to compare them.
- A system's packaging of the same version is no longer called a "newer version"
  (multilib's Steam 1.0.0.87-3 beside Flathub's 1.0.0.87).
- Open starts a package's own app, not another of its menu entries (Octopi, not its
  Cache Cleaner).
- A repository's `-bin` package is joined to the app it packages (CachyOS's
  brave-bin to Brave).
- On Linux, searching for one launcher no longer lists the others' Windows builds
  through Proton ahead of it.
- An AUR package's page shows the command Crumpet Market really runs (the build
  script and makepkg), not "paru -S", which it does not use.
- On Arch and CachyOS with a single kernel, Settings › Updates offers a second one to
  start from (linux-lts, or linux-cachyos-lts on CachyOS) if an update ever stops the
  usual one from starting. It opens that kernel's page; nothing is installed unasked.
- On Arch, uninstalling a package also takes what came along for it and nothing else
  needs (`pacman -Rns`), never what the person installed themselves. Before an
  install, its button says the size of everything that comes down, and its steps how
  many other packages it brings.
- On Linux without Flatpak (a plain Arch), Flathub's apps are still found, and their
  pages offer to set Flatpak up, instead of "Flathub is not available".
- On Fedora Kinoite, Silverblue and Bazzite, the room check before an update
  measures the disk the new image is written to, not the read-only image itself, so
  Update system is no longer refused there for want of room.
- A system that follows a container image (Bazzite, Bluefin) finds a newer image by
  its published digest where rpm-ostree's own check says there is none.
- On Fedora, a cut-off update that left packages recorded twice is noticed, and
  Repair removes the old copies.
- On Fedora, a newer kernel installed beside the running one asks for a restart.
- On a system that is one image, Settings › Updates offers to go back to the image
  before this one (asked first; it starts from the next restart).
- On a system that is one image (Bazzite), Uninstall is offered only for packages
  layered onto it, not for those that are part of the image.
- Settings no longer names Firefox as the system's browser where the system's list
  names it but it is not installed (Bazzite).
- A game controller's D-pad and stick move between controls in the desk and phone
  layouts too (as Tab does), not only on the TV.
- An older system image waiting for the restart (gone back to, or put there by hand)
  is said as "Restart to go back", not as updates installed.
- Bazzite's version no longer carries the name of the Fedora desktop it is built on.
- An app's page opens on the copy that is installed, also when the system installed
  it (pacman's Firefox, where the card was Flathub's).
- A package from a repository its system's makers do not run (Chaotic-AUR, say) says
  so on its page, "Not reviewed", with who builds it, and ranks like a maker's own
  source. Arch's multilib on CachyOS says "Reviewed by Arch Linux".
- A system update that stops says why in plain words, where it was "stopped with an
  error (code 1)": a full disk as pacman and dnf report it, the network as dnf and
  pacman report it, two packages in conflict (nothing changed), or else the tool's
  own last error line.
- Opened while another updater is at work (begun earlier, or the system's own),
  Crumpet Market says the system is being updated instead of "Checking for updates…"
  until it ends; and the files a system update writes stay readable, so the next
  check no longer fails where the system's umask is strict.
- On Windows, the .zip carries the Visual C++ runtime beside the program, so it
  starts on Windows 10 and Windows Server without the runtime installed first.
- On Windows, "Get from the Microsoft Store" opens the app's page in the Store, not
  the Documents folder.
- The device card names Windows 10, Windows 11 or Windows Server and its release,
  and on Windows 10 says that it no longer gets security updates.
- With no internet, a winget install says so instead of "it gave no reason", and a
  search says "No internet connection." instead of "GitHub search failed".
- A game handed to Steam that Steam has not begun after a while says Steam is waiting
  in its own window (its sign-in or its question), instead of waiting without end.
- A Linux phone (postmarketOS, say) is called "This phone" on its device card.
- A check for updates made with no internet no longer says "Last checked just now".
- The clear-search button, the marks in an app's security details and the arrows on
  folded sections use characters every system font has, so Windows 10 no longer shows
  empty boxes for them.
- On Arch and CachyOS, a system update downloads everything first and measures the
  room on the disk again before it replaces anything. If the disk filled up meanwhile,
  it stops there with "Free some room to finish updating", and what was downloaded is
  kept for the next try.
- On Arch and CachyOS, a kernel whose files are missing from where the computer starts
  it (an update cut off after taking them away) is noticed at once, said as "Your
  computer may not start", and put back by Repair, which installs the kernel again and
  builds its start-up image. An update that stopped partway says so and is finished by
  Repair, which also installs again whatever lost its files. "System updated" is never
  said over either.
- A system update holds off suspend and shutdown while it runs.
- An update that was cut off (a power cut, a full disk) is noticed on every Debian,
  Ubuntu and Mint, also where sudo is installed, and Repair is offered wherever it
  stands in the way, installing apps included. Repair also mends a power cut while a
  kernel or a library was being unpacked: it takes one password, carries on through
  every step when one fails, and goes round again until dpkg and apt both find the
  system sound.
- "Update system" works on Debian and Ubuntu with their unattended-upgrades service
  running: it is waited for only while it is really updating.
- An update that leaves packages half-installed says so ("4 updates were left
  half-installed"), with what stopped it, and never "System updated".
- A software source that cannot be read is named by its address and the file it is
  in, with a button that switches off that one entry and nothing else.
- An update stopped by a file two packages both have says which file and which
  package.
- On Mint, where a source's list was never fetched, the system is no longer said to
  be up to date.
- An update started outside a desktop session goes ahead even where the system
  refuses to hold off sleep and shutdown for it, and its log says so.
- The sidebar no longer shows the last run's final line when the next one starts.
- On Linux Mint, packages its Update Manager is told to ignore are held back and left
  out of a system update, as Mint's own updater does.
- Uninstalling never takes off what the computer needs to start: the kernel it runs
  on, its only kernel, its init, its boot loader or what builds its start-up image,
  on Arch, Debian, Ubuntu, Mint and Fedora. It says why instead.
- Where an app comes from several places, the system's own repositories lead, then
  Flathub, then the maker's own package, then the AUR; on a system that is one image,
  Flathub leads.
- The sounds of moving about are off on a desktop and a phone until you switch them
  on, and on (quietly) on a TV, as they were meant to be; a choice you made is kept.
- Offline, winget is said to be unreachable ("No internet connection."), not to have
  no such package, and checking for updates says it couldn't, not that everything is
  up to date.
- winget saying an app is installed already counts as installed, and Windows'
  permission refused is said as that.
- "See the log" opens the log, not only the link to it.
- On a fresh Fedora, the apps of its own repositories are found: dnf is asked as you,
  and keeps its lists in your own cache, where they were looked for only in the
  system's (empty until dnf has run, and root's alone after).
- On a Fedora that ships Flathub turned off, Flathub's apps are not offered as if
  they could be installed, and Settings › Sources has "Turn on Flathub for more
  apps." with a button. On desktop, phone and TV.
- Uninstalling a package on Fedora uses dnf, which takes away with it what nothing
  else needs once it is gone; it is first asked what would go, and nothing that
  other software needs is taken.
- Apps from a source that is set up but turned off are still found, each with the way
  to turn it on as its button: on a Fedora with Flathub off, a Flathub app's page has
  "Turn on Flathub", and Settings offers it too.
- On such a Fedora, an app Fedora's own Flatpak remote has too is installed from there
  ("Fedora Flatpaks"), with nothing to turn on.
- A game handed to Steam to install shows how far Steam has got, in the Activity
  list, the corner and on its page, and joins your apps once Steam has it all,
  without a restart. A game Steam has only begun is no longer shown as installed.
- Uninstalling a Steam game asks Steam to, also for one in your library, and once
  Steam has taken it off the page says so.
- A paid Steam game's page says to sign in to Steam in Settings to see what you own,
  where Steam is on the device and Crumpet Market is not signed in to it.
- "See it in Steam" opens the game's page in Steam and no longer adds a row to the
  Activity list as if something were being installed.
- A Steam game installed but never played no longer says "Last played today".
- A game taken off in Steam itself is no longer marked installed beside its other
  sources when its page is opened.
- A page opened from the Library after a restart has all the sources a search had
  found it at before, not only the one it was installed from.
- The Steam sign-in window is tall enough to show Steam's QR code, where the screen
  has room.
- A build made for trying says which build it is beside its version.
- On a TV, the install corner is drawn over the page, not hidden under its rows.
- On a TV, the Library opens on its first app, so that one OK never starts a system
  update.
- This device's storage is that of the disk the home folder is on: on a system that
  is one image (Kinoite, Bazzite) it said "765 MB free of 766 MB" of its read-only
  root.
- An install that fails because the device is offline says "No internet connection.",
  with the tool's own words behind More info.
- A long name on a TV's card, shown whole where nothing moves, takes at most two lines
  and no longer pushes the card's last line over its edge.
- A maker's package that sets up its maker's own software source is asked about
  ("Add dl.google.com as a software source?") also where its recipe does not say so,
  and the file already downloaded is installed after a yes, not fetched again. A
  source on anybody else's site is still refused.
- A snap with classic confinement (Obsidian, VS Code) installs: it is installed with
  `--classic`, and its page says first that it runs outside the snap sandbox.
- A card in a search or on the home page leads with the source its page calls Best
  here: Ubuntu's own RetroArch rather than winget's, and the copy that is installed
  (Firefox from the snap) rather than another source of it.
- Removing a web app says it is removed from your apps, on a desktop and a phone
  too, no longer "this TV's app list"; and before it is removed, what removing it
  does, no longer that the system's software manager uninstalls it.
- A copy that costs money is never Best here where another source gives the same app
  away: LibreOffice and Krita, which the Microsoft Store sells, lead with winget's
  free copies. One already installed or bought still comes first.
- An AppImage that needs FUSE says so in one line on its page, with the version and
  the password behind More info; one that is unpacked to run without FUSE says so
  among the steps of installing it, not as a warning. On a read-only system the page
  has Restart now once FUSE is added, and the question to restart names the app.
- An AppImage that closes at once for want of FUSE says "Install FUSE to run …" with
  a button to do it. A system update that does not fit on the disk, and an Android
  install with no room, say "Free some room …" with a button to see what takes room.
- A program's page is no longer joined to a game at Steam or GOG that has the same
  name. Audacity's page had a game's cover, tags and Steam tab. Steam's own copies of
  programs, such as Blender, are still one page with the others.
- On Linux without Flatpak, Settings > Sources offers Set up Flatpak: it is installed
  from the system's own packages, Flathub is added, and Flathub's apps are searched
  from then on. On Ubuntu, snapd is offered the same way for the Snap Store. An app
  that comes only as a Flatpak has Set up Flatpak as its button. On desktop, phone
  and TV.
- On Android, Settings > Sources lists Android app repositories in F-Droid's format,
  each with who runs it and a switch: IzzyOnDroid is on from the start, and the
  projects' own (Guardian Project, microG, Bitwarden, Briar, KDE, NewPipe and more)
  can be switched on. Another is added by pasting the link from its own page: before
  it is added, Crumpet Market says how many apps it has, that they are not checked by
  Crumpet Market, and the key its list is signed with. One added can be removed.
  On a TV the same rows are reached with the remote.
  Only those in use are listed until More repositories is pressed.
- On a desktop, a game with wide art (from Steam or GOG) is shown as its art, as on a
  TV: the picture fills the card, and a dark strip under it gives its name, where it
  is from, its rating and its price. Apps' cards stay as they were.
- Apps from their makers' websites are marked in a plum colour: the green of before was
  so near F-Droid's that the two could be taken for each other on Android.
- What is being installed stays in view after leaving its page: a small card in the
  corner of every page on a phone and a TV (on a TV, one press right of This TV), with
  its progress, one press from its page. An install that failed while its page was
  not open stays there too, and in the desk's sidebar, until that page is opened.
- A button that waits for a second press shows how long it still waits, with a line
  under it that empties; on a TV the rows that ask for OK again do the same.
- A `.deb`, `.rpm` or pacman package from a maker's website or a release is installed
  by the system's own package manager, through the password prompt (on a TV, the one
  on screen), instead of being handed to a desktop that may have nothing to open it
  with. It is said to be installed only once the package manager lists it. It opens
  from its menu entry and is uninstalled by the package manager; on apt its system
  settings go with it, which Uninstall says beforehand.
- Before the password is asked for, the package is checked: one made for another
  processor, one whose install would take other software away, and on openSUSE one
  whose signature can't be checked are not installed, each with one line that says so.
- A maker's package that sets up the maker's own software source (Chrome's adds
  Google's) asks first, and its Safety card says it updates with the system from
  there. One that would set up a source its page didn't name is not installed, and a
  source left behind after uninstalling is said.
- On Linux without Flathub, Google Chrome is Google's own package, not the Windows
  build. On Debian and Ubuntu it is checked against the checksum in Google's own
  package index.
- On a phone, Settings' Sources section fits the screen: the kind of app to prefer and
  the torrent client are rows that slide, where before they pushed every card of the
  section past the right edge.
- A button that needs a second press says so: "Press again to uninstall", "Press
  again to sign out", where it said "Really uninstall?".
- On an app installed from a package that set up its maker's own software source,
  its Manage tab says it updates with the system, from that source, in place of a
  choice that had nothing to do with it.
- An app from a maker's website shows its own picture from its recipe, not the
  maker's company logo from the site's front page (Chrome showed Google's "G").
- Where an app can come from several sources, each source's tab offers only what
  that source can do. On the tab of a source it is not installed from, the button
  says Install and the line beside it says where it is installed from ("Installed
  from Flathub"); it no longer says Open for the other source's copy.
- A page opened for one source by name (`--open pacman:steam`, or a result under
  one source's filter) opens on that source, not on whichever is installed.
- An install that fails after you have left the app's page for Home or the
  Library is now said, with "Show": nothing was said at all, because the page you
  had left still counted as open.
- "Essentials", the first row of Home and its chip, is in your language: it was
  in English in every one.
- An install that did not work says so in one short line by its button, with
  "More info" for the reason and "See the log" for everything the installer said,
  where it used to be one long sentence cut off beside the button. Where one
  press would put it right, that is the button: "Update system" when the system's
  own updates have to go in first, "Install Steam" when a game needs it. On a TV
  the main button becomes that, and the reason is on the Safety card.
- A system that has nothing to ask for your password with says so ("This system
  can't ask for your password yet."), and no longer that the prompt was closed.
- An install that fails while its page is not open (during "Update all", or
  after you have gone elsewhere) is said in one short message with "Show", which
  opens the app's page; the page then says why and offers the way on. The message
  used to carry the whole error after the app's name, cut off, for seven seconds.
- What something needs first is said as the thing to do, with a button for it
  where Crumpet Market can do it: "Sign in to GOG to install this game.", "Free
  some room before updating." with "See what takes room", "Plug this device in
  before updating.", "Install the game first." for extra content. The figures
  (how full the battery is, how much room is wanted) are under "More info" or
  with the update's log.
- After a system update that needs a restart (a new kernel, say), the Library's
  system card says "Restart to finish updating" with "Restart now" and "Later",
  and so does the end of the update's log. It used to be said in a message that
  was gone after four seconds, and under System details.
- The update's log says how it ended in its heading: "System updated", "Firmware
  updated" or "The update stopped", where it went on saying "Updating the system".
- While the system is updating, the Library shows its progress once, on the
  system's card, and no longer a second time under Activity.
- Linux Mint, which leaves no note that a restart is needed, now says "Restart to
  finish updating" once an update has brought a newer kernel, as Debian and Ubuntu
  do.
- After a system package is installed from its page, the page offers Open and
  Uninstall at once and its source is marked "Installed", where it used to stay on
  "Reinstall" until Crumpet Market was started again. The message says the app's
  name as its page has it. After it is uninstalled, the page's Manage tab goes
  with the log of the install.
- Uninstalling an app that came from apt removes the packages that came with it
  too, so the program is really gone: apt's VLC was one small package that asks for
  a hundred others, and removing it alone left VLC on the machine while its page
  said "Install" again. Packages that were unused before are left alone. After a
  package manager has removed something, it is asked whether it is gone, and the
  page says "is still on this device" where it is not.
- On Linux, the well-known apps on the home page are offered as the system's own
  packages where there is no Flatpak of them to be had, not as Windows programs
  run through Proton: on a Debian without Flatpak, Firefox, VLC and LibreOffice
  come from apt. Debian's Firefox (`firefox-esr`) shares a card with the other
  sources of Firefox and leads it, and in a search a Windows build no longer
  stands above a package made for the system.
- While something downloads, installs, is paused or waits its turn, its page says
  so in full: the main button keeps the room for its words beside "Log ›" (it read
  "Downloadi…"), and the line on what happens next has its own line under the
  buttons, clear of the card of checks beside them.
- A Steam game's page knows whether Steam is here by what can start it, its own
  program or its Flatpak: a Steam installed and never started no longer asks to be
  installed, and a leftover folder of Steam's name no longer passes for Steam.
  "Install Steam" installs it from the page, with its progress on the button, and
  the page then offers "Install with Steam".
- Back from a page opened from another page goes back to that page.
- An app Crumpet Market installed can be uninstalled from its own page's Manage
  tab, asked twice as in the Library, and the tab goes with it.
- Uninstalling a Flatpak from its page shows it gone as soon as Flatpak has
  removed it, without leaving and coming back, and its Manage tab goes with it.
- "Steam is taking it from here" is said only once Steam has stayed up for a
  moment. Where Steam stops as it starts, the page says so, and "See the log"
  shows what Steam said, which is also kept with Crumpet Market's logs.
- A game another store installs (a Steam game) has "Store page" beside its button,
  and no "Files and versions" tab: none of its choices is a file. Handing it to
  Steam no longer gives its page a Manage tab, as if it were installed here.
- Going back to a page shows what its makers posted at once, not after it has
  been fetched a second time.
- What the system's updater prints can be read as it prints it: "Show log" on the
  Library's card for the system, beside its update in Activity, on its own page and,
  on a TV, on the Library's line for the system and in Settings. It opens over the
  page (on a TV, the whole screen, read with Up and Down and closed with Back),
  follows the newest line, and can be copied or opened as a file. An update that
  fails opens it by itself, with what went wrong at the top. Each run, of the system
  or of its firmware, is kept whole in its own file in the logs folder beside
  Crumpet Market's settings (the last ten of each), and a password in an address an
  updater prints is left out. Logs and commands are in a fixed-width typeface again
  where one is installed.
- On a Wayland desktop, Crumpet Market's window has its own icon in the title bar,
  the task bar and the window switcher, not a stand-in.
- "Install with Steam", a game's page in Steam and playing a Steam game start
  Steam itself, its own program or its Flatpak, instead of asking the desktop: on
  a desktop that had nothing set to open Steam's links, KDE showed "Could not read
  file steam://install/…" while Crumpet Market said Steam was taking it from here.
  Now that is said only once Steam has started, and where it cannot be started the
  page says why and what to do. No other kind of link is handed to the desktop
  unless something there opens it.
- An app's or a game's whole description can be read: "Show all" on a desk or a
  phone, and "Read more" on a TV, no longer stop after its first part with a lone
  "…". In a list, each item's title stays beside its bullet.

## 0.10.1 (2026-12-19)

- When an app's Torrents tab holds an upload to the Internet Archive, the tab first
  says that these are someone's uploads and that Crumpet Market doesn't host them,
  with More info and **Report to the Internet Archive**, which opens the Archive's own
  Copyright Policy. An Archive item's page says the same, and Settings has a link to
  Crumpet Market's page on copyright and takedowns beside the Archive's switch.
- An Internet Archive result is marked "Someone's upload, not checked", and what its
  uploader marked it with is said as the uploader's word ("Marked by the uploader as
  …"), never passed on as a licence.
- In an app's Torrents tab its maker's own torrents come first, whatever the order.
- A project on GitHub, GitLab, Codeberg or the AUR whose own name or description
  says that it gets round a licence or a check that something was bought is not
  listed.
- On Android TV, the banner in the list of apps says Crumpet Market, not Crumpet
  Store.
- Crumpet Market's links lead to its repositories' new names: About's licence and
  copyright pages, and the language packs for translating reviews, which are also
  still taken from where they were published under Crumpet Store's name.

## 0.10.0 (2026-12-15)

- Crumpet Store is now Crumpet Market: it gathers many stores the way a market
  gathers stalls. Next to its logo it says just "Market". Its settings move to
  their new folder by themselves at the first start, its menu entry takes the
  place of Crumpet Store's, and it is still found by searching for "store" or "app
  store" in a desktop's app menu and app centres, in every language it speaks. On
  Android it is a new app beside Crumpet Store, and starts afresh: Android keeps
  each app's settings to itself, so Crumpet Store's stay with it until it is
  removed.
- A search shows only the Internet Archive's software whose uploader stated a
  licence to share it under, marked "Uploader-tagged free to share". What its
  uploader stated no rights for is left out unless you switch it on in Settings ›
  Sources › Torrents; that switch now starts off for everyone.
- A page on copyright and takedowns (docs/COPYRIGHT.md, opened from Settings ›
  About) says that Crumpet Market hosts nothing, where everything it shows comes
  from, and how to have something removed where it is.
- Inside a torrent's tab (one from the Internet Archive too), "Where it came from"
  names the site it was found on and opens its page there, and "How to have it
  removed" opens the Internet Archive's removal page, the site's page, or that page
  on copyright. The Internet Archive's removal button is no longer under the main
  button.
- Searching for a system by its name puts its maker's own first (Debian's page
  from debian.org before a project anyone called "Debian"), with the picture from
  its maker's website, and a maker's website says in its checks that it comes
  from that maker. A torrent's button never says "Free", a maker's own included:
  it says the torrent's size.
- Once all of an official torrent is here, what it brought is checked against
  the checksum its maker published: "Matches Debian's published checksum", or
  "Doesn't match the published checksum: don't open it" with a way to delete it
  (it asks first). Said on its page and in the Library, on a desk, a phone and a
  TV, for Crumpet Market's own client and for qBittorrent where it says where it put
  the files. The makers' signatures over their checksum lists are not checked yet.
- Searching for Debian, Ubuntu, Fedora, Arch Linux or Kali finds the torrents each
  publishes of its own downloads, for this device's processor, read from its own
  site. Each is marked "Official · Debian" with a green check, made by its maker,
  and trusted as its download is: before any torrent from a search site, by the
  usual rules beside the app's other sources. Only a torrent its maker's checksum
  list names (or, for Arch, gives the hash of) is listed, and the torrent file is
  checked again before a client is given it. Debian's join the Debian page its
  website has, under its Torrents tab.
- An app's About has one Information list, with what Wikidata knows among its own
  lines. The date of its newest version is called "Updated" ("Released" stays for a
  shop's game), and "First released" is added where Wikidata knows of an earlier
  year. Reviews are counted once, as at the top of the page.
- The picture across the top of a game's page stays there on every tab.
- A page that only a torrent has is one tab and names no maker: the site it was
  found on is said in that tab. A torrent of an app a store lists keeps the app's
  maker, and its own date is in its row only.
- A system package's page is named as the store names the app, with its maker
  ("SuperTuxKart" by "SuperTuxKart Team", "Arcade Game", "Race"); a repository
  such as "extra" is never named as one.
- Safety says once that a version is no longer supported, with where that is
  from, and its short line leads to the detail below.
- On a TV, a store's game says nothing of its kind of file, and About leaves out
  the HowLongToBeat page, which a TV has no way to open.
- A paid app's page has a Prices tab: what it costs at each store that sells it
  (never a torrent), the lowest the person has seen it cost where it is a
  favourite, and, with their own IsThereAnyDeal key, every authorised store's
  price and the lowest it has been, credited to IsThereAnyDeal. On a TV, the same
  prices are among the facts beside About.
- Settings › Accounts takes the person's own SteamGridDB and IsThereAnyDeal keys,
  kept with their other sign-ins. With a SteamGridDB key, a game that has no
  artwork of its own gets SteamGridDB's. About › Credits names ProtonDB,
  IsThereAnyDeal and SteamGridDB where they gave something.
- On Linux, a Windows game that Steam runs through Proton says how players report
  it runs at ProtonDB, inside "Runs well here": "ProtonDB: Gold · 765 reports",
  credited to ProtonDB under the ODbL with a link. Its card in a search or a list
  has a small "ProtonDB Gold" badge. On a desk, a phone and a TV (there in words).
  Which source is best here is decided as before.
- An app's Torrents tab lists those made for this device, "For this device (2)", until
  you ask for "All (4)"; on Linux a Windows build stays, marked "Through Proton". Where
  none is made for this device, all are listed, saying so. The tab's count, and the
  torrent it opens on, follow what is listed. It is ordered by best fit (then the
  newest version, then the most shared), or most shared, newest or smallest.
- Each torrent says what system and processor it is for ("Linux x86_64", from its
  name, or from its files' endings once those are known), its version, and where it
  came from: a circle of its site's initials in that site's own colour, its search
  plugin's own icon where one sits beside it, or the Internet Archive's mark, with
  the licence its uploader stated. A screen reader says where it is from ("From" and the site's name).
- Before your first torrent download, Crumpet Market asks once whether to share what
  you download, and says what each answer means. "Don't share" is where the keyboard
  starts. Not shared now means nothing of it is ever sent to anyone, also while it
  downloads (it may download more slowly). Before, every torrent was shared while it
  downloaded.
- Each torrent has its own "Share this torrent" switch, inside its Torrents tab and
  on its row in the Library. Settings keeps the choice for new torrents. With
  qBittorrent, or the device's own torrent app, the page says that program decides.
- An app's About says what other places know of it, each with where it is from:
  Wikipedia's few lines about it, and in its Information facts from Wikidata (its publisher, its series,
  when it first came out, what each rating board says, its page at HowLongToBeat),
  its developer where its store names another, and whether its saves are kept in
  Steam's or GOG's cloud. About ends with Credits: each place once, its licence, and
  how the app was matched to it. Where its store says nothing of its own, the
  Overview has Wikipedia's lines. On a desk, a phone and a TV.
- Matched only by its name, About says so, with "Not this one?"; where other places
  know more than one thing by its name, "Which of these is it?" lists them and "None
  of these". What you choose is kept, and the page goes by it.
- An app's Safety says what other places know of it, each with where it is from:
  known vulnerabilities in the version on offer, from OSV.dev and GitHub's
  advisories ("2 known vulnerabilities in version 1.4.2", how bad the worst is, the
  version that fixes them all, and each one, to open); how its project keeps house,
  by OpenSSF Scorecard's score and its three weakest checks in plain words; when
  support for its version ends or ended, from endoflife.date; and F-Droid's
  anti-features. None of it changes the verdict on the source.
- Known vulnerabilities, and support that has ended, are also among the few things
  beside the main button. On a desk, a phone and a TV.
- A torrent is never said to be "Free": it is a way to download files other people
  share, not something offered at a price. No price stands on a torrent's result,
  card, TV preview or button ("Download torrent · 4.1 GB · 951 seeders"), and
  torrents are left out of sorting by price (after everything priced), "Free only",
  Best here's price, the lowest-price setting, "$17.99 on GOG", and the price column
  of the list of sources.
- What kind of thing an app is, in a few words ("Roguelike", "Roguelite", "Hack and
  Slash"), stands under its name on its page and on Today's picks, on a desk, a
  phone and a TV, and on a TV's preview of the tile the remote is on. Pressing one
  searches for it; on a TV it is reached with Up. Steam's words are its players'
  tags, in your language; GOG's its genres and tags; Flathub's its categories and
  keywords; a project's its topics. Words that say nothing of its kind
  ("Singleplayer", "Great Soundtrack") are left out.
- A GOG game's page has its tags even where GOG's catalogue leaves it out; a
  project's topics leave out its own name, and short words read as written ("TV").
  On Today's picks the words stand white on a dark ground on any banner.
- A torrent is offered as a source of an app only on evidence: its name read as a
  release name names the app and its size, year, maker or system agrees, or its
  indexer gave the app's id. Otherwise it is a search result of its own.
- All of an app's torrents are one tab, "Torrents" and how many, that looks like
  any other source's. Inside it, a note says what a torrent is, and each is listed
  with its size, seeders, date, indexer, version and system, the likeliest to work
  here first, to choose from; on a TV the list opens with OK.
- In a search and on a card, an app's torrents count as one more source in its
  "+N"; a torrent by itself says "Torrent", and several torrents of one thing are
  one result under its name, "Torrents · 4". Its button says "Download torrent ·
  7.8 GB · 412 seeders", to a screen reader as well.
- A torrent of an app keeps the app's name, maker and description on its page; the
  site it was found on is said in its list.
- An app's page opened by itself, not from a search, gets its Torrents tab too where
  a torrent indexer is set up: a few seconds after the page, at the end of its tabs,
  with nothing else on it moving.
- A setting, "Best here: always pick the lowest price" (off unless switched on),
  makes Best here the cheapest of an app's sources that work on this device. One
  installed or already owned still comes first, and a Windows version never comes
  before one made for the system. Without it, the cheaper of two sources alike
  is Best here.
- With it on, a search leads an app with that cheapest source too; with it off, an
  app's line says where another of its sources costs less ("$17.99 on GOG").
- An app's page shows each store's price whichever source it was opened from: a
  game opened from GOG showed none.
- A GOG game is rated the same in a search and on its page, and a GOG line in a
  search says which systems it is for.
- A GOG game's summary is what the game is, not GOG's offers about it (The Witcher
  3's was its rewards for playing through GOG GALAXY).
- The lines beside an app's button say their short line whole ("GOG has no Linux
  version of it"), the rest staying in the notice under the tabs, and a long name
  runs to two lines on a phone. A card's description that does not fit ends in "…".
- The column beside an app's button stands with its foot level with the band's, the
  band running on under it, on a desk and on a TV.
- A Steam game's players' verdict is the same number in a search and on its page.
- A TV counts every file under Files and versions, as a desk does.
- Today's picks draw an app's icon behind the words soft instead of in squares.
- A game's page has its store's artwork across the top, fading into the page, and its
  cover in place of its icon. An app without artwork has its first wide screenshot
  behind the header instead, softened to colour. On a wide screen an app's page and
  search results are a column, never stretched across it.
- "Best here" sits on the source that is best for this device, whichever was opened:
  the one an app is installed from or owned at, then one that reviews it and keeps it
  in a sandbox (Flathub), then one the system's updates keep up to date, and says
  why. The page still opens on the source chosen. A search result and Similar apps
  show an app from that same best source.
- A Steam game's description keeps its headings on lines of their own: it read
  "BUILD YOUR OWN VIKING LEGENDBecome Eivor…".
- A Steam game that needs another company's account says so beside its button, and
  how it is played: "Ubisoft account needed · Played through Ubisoft Connect", "EA
  account needed · Played through EA app". The launcher's page is among the page's
  links.
- On a computer a website's page says which browser it opens in, and how ("Opens in
  Firefox · in a tab"), with a way to change it there and in Settings. A browser that
  is not installed can be chosen: Crumpet Market installs it, and web apps open in it
  once it is in. Nothing has to be installed first any more ("Install Chromium").
- The few things beside an app's button are as tall as they are, at the top.
- A website and an app Crumpet Market fetches from its makers' site say where they
  come from by address, on their tiles and tabs ("From netflix.com", "discord.com");
  its Safety tab says whether that address is one Crumpet Market's own list of sites
  vouches for, or which addresses the app's recipe fetches it from. A file fetched
  from a website says from which, and an app's page links to the recipe it is
  fetched by, to read exactly what it does.
- A website's page on a computer says where it opens (in your browser, or in a window
  of its own), not "Opens in Crumpet Browser", which only a TV does; and "Needs Crumpet
  Browser" on a TV is a plain fact, not a warning.
- "1 thing about it", not "All 1 things about it", in every language; and the few
  things beside an app's button sit at the top of their column.
- A project from GitHub and the same app on Flathub or the AUR are one app: its page
  offers every source of it, and calls it by the name people know it by ("Heroic",
  not "HeroicGamesLauncher"). Similar apps list another app once, from whichever
  source.
- What an app is, shown folded (a TV's "What it is", About before "Read more"),
  stops before a line that only says a list follows ("Heroic is built with Web
  Technologies:").
- "Similar apps" (and a TV's "More like this") no longer lists the app itself from
  another source: Heroic's GitHub page listed Heroic from Flathub and from the AUR.
- What a GitHub project is, read from its README, leaves out the README's rows of
  links (in Markdown or HTML), its choice of languages, its table of contents and a
  heading that only says "About" or the app's name again: LocalSend's said
  "Homepage • Discord • GitHub • Codeberg" and "English (Default) •".
- A GitHub project whose makers set a picture of their own for it (its "social
  preview") shows that picture first among its screenshots. Everywhere else, its
  tiles and its page's header among them, it keeps its icon. A see-through one is
  set on a plate so its lettering reads.
- GOG games show as the same wide picture tiles as Steam games on a TV, with their
  key art, and a sale's "−50%" on such a picture has a solid ground of its own.
- A tile's name cut short scrolls slowly into view while the remote is on it (or the
  mouse over it), and back, until the focus leaves. With "reduce motion" on it shows
  its whole name on as many lines as it takes instead.
- The same for an add-on's and a news post's title, the checks beside an app's main
  button, and a row's line under its title on a TV; moving words fade at the edge
  they are hidden behind.
- A playing video's controls, its hint and its close button fade away three seconds
  after the last thing you did, leaving the picture alone, and come straight back at
  a key, a move of the mouse, a click or a touch; while it is paused they stay. On a
  TV the first press of an arrow only brings them back; OK and Back act at once. The
  mouse's pointer hides with them.
- On a TV, a website is TV ready where Crumpet Browser shows it in its own TV
  interface (YouTube: "Its TV interface, in Crumpet Browser"), and TV workable
  otherwise ("Crumpet Browser drives it with a remote"), as the browser's own site
  profiles say.
- On a TV, the games on sale are chosen right on the home page: the remote moves
  along them inside the "On sale now" banner (each with its picture, the usual price
  struck through, the price now and the discount), the preview above shows the one
  it is on with its price, and OK opens its page. "See all" at the end opens the
  whole list.
- On a TV, the app the remote is on is shown above the rows with its picture (a
  game's art whole, an icon on a plate of its colour), coloured chips for where it
  is from, how it suits a TV and whether you have it or an update waits, a line
  about it, and a few figures picked by why it is there: time played and days since
  for a game you have, its rating, place in a ranked row and price for one you do
  not, the new version for an update, stars, downloads and newest version for a
  project on GitHub.
- A GitHub project's description no longer carries its README's badges and their
  addresses as text.
- Steam games' descriptions are in your language where Steam has them.
- A game's page shows its wide picture whole at the top, not a square cut from its
  middle.
- On a TV, the words on a button that is filling up as something downloads read
  against the fill, and a long line ("Your system asks for your password…") goes
  onto a second line rather than being cut.
- "Download checked" is said only where something from that source installs here,
  and for Steam it says that Steam checks what it downloads (Crumpet Market
  downloads nothing itself there).
- Steam is rated in its own terms in the full-screen review reader, search rows,
  compare and a page's figures too ("87% · 1.0M reviews"), never in stars.
- "Best here" never marks a source already installed or one with nothing for this
  device, and an app installed from a source is not called "Not available here"
  there.
- While Steam starts, its button says so and nothing else; what Steam does next is
  said once Steam has the address.
- Flathub apps and GOG games say how well they suit a TV from what their makers
  declare: Kodi is TV ready (a remote), SuperTuxKart and GOG's games with controller
  support TV workable. An app Flathub calls fit for a phone is a phone's app there.
- "See it in Steam" (and installing or playing with Steam) when Steam is not running
  starts Steam and opens the game's page once Steam is ready; the button says
  "Starting Steam…" meanwhile. Steam dropped the page while it started.
- An app shown from a source with no picture of its own (Kodi from its makers'
  website) shows the picture another source of it has, on its page and its cards,
  instead of its initials.
- Steam games are rated as Steam rates them, on every tile, list and page: "87% ·
  139k reviews", the share of players who recommend it, never stars made from it.
- Continue playing says how long and when in a few words that fit on a tile in every
  language ("100 hours · 47 days ago"); the whole sentence is above the row and on
  the game's page.
- Games known from your library or account say how they are played (Balatro: TV, as
  Steam's own tiles say), asked of Steam once a run for all of them together; a
  favourite does too.
- On a game's picture, the "TV" or "Desk" part of a tile's source label has a solid
  ground, so the picture's lettering no longer shows through it.
- The end of Home goes on through each store's many lists in turn, each named for
  what it is ("Strategy games selling well on Steam", "New on GOG", "Popular on
  Flathub: Graphics", "Popular on GitHub: Password managers", the Snap Store's and
  F-Droid's sections), the kinds of app you have first, instead of the same three
  lists numbered over and over. A list followed further says which part of it a
  row is ("101–150"). On a TV, Flathub's games and its audio and video come first,
  so its rows are no longer all left out for not suiting a TV.
- A project's logo, an owner's picture and a Flathub icon are asked for again after a
  week, and replaced when they changed (Crumpet Browser kept its old skateboard
  logo). Asking costs next to nothing when nothing changed; the old picture stays
  until a new one has arrived.
- When a store says to stop asking for a while (GitHub's 60 requests an hour without
  a sign-in, above all), Home says so among its rows, and a page left short by it
  says so where its content would be: until when, and "Sign in to GitHub" where
  that raises the limit. It goes by itself when the time is up, and what came up
  short is asked for again.
- Crumpet Market asks GitHub once at start, not twice, without a sign-in.
- A page opens on a source that installs on this device: one with nothing for it
  (or a Windows version, where the app is also made for this system) is never the
  first, wherever the page was opened from, and is listed after the others. The one
  made for this system is marked "Best here"; a Windows version says it runs
  through Proton.
- Windows programs that come as an .msi (1Password from winget, for one) install
  through Proton like other Windows programs. One only in Windows' app package
  format (MSIX) says that Proton cannot install it.
- Home's "News from apps you have" shows each post as a card of the same size side by
  side: who and when, its title, how it starts and its picture. Pressing one opens
  the app's page at its News, where the whole post is. A patch's whole list of fixes
  no longer makes a card as tall as the page, nor squeezes the next to a sliver.
- "New on Steam" tiles say what each game is, who made it and what players think of
  it, as other tiles do.
- A game opened at its GOG copy says how well it suits a TV as its Steam copy does,
  once Steam has been asked about it, without being opened again.
- A video in a game's news has a "Watch" button of its own. Steam's own short clips
  play in Crumpet Market's window; a YouTube video is opened on YouTube itself (on a
  TV, in Crumpet Browser), and its card has YouTube's mark, so nobody expects it to
  play in the store. "Read it there" still opens the post.
- A game sold on GOG has its changelog as news: each version's notes, newest first.
- News is the game's, not the shop's: a game on Steam and on GOG has both stores'
  news on whichever tab is open, each post saying where it came from.
- The line under an app's name that says what it is wraps once before it is cut,
  and where two lines are still not enough it ends with "Read more", which opens
  the whole description (on a TV, Up from the sources reaches it).

## 0.9.0 (2026-12-12)

- A game says how well it suits a TV the same from every shop that sells it: a
  controller Steam says drives it counts for the copy from GOG too. A Steam game's
  tile in a list says what its page does, and a game Valve verified on the Steam
  Deck counts as playable with a controller even where its makers never said so.
- What Crumpet Store itself warns of on an app's page is named for what it is
  ("Needs Crumpet Browser", "Pre-release version", "An older version"), and a
  source's own warning by its first words, where both read "Worth knowing".
- An app's page shows every source this device has it from, not only games' two
  stores: Firefox from Flathub also has its tab for the system's own package.
- On a TV, "TV" on a tile and "TV workable" on a page are said only where something
  says a controller or a remote drives the app; being a game or a video player is
  no longer enough.
- A tile's source is never cut short ("Fla…"): where room is tight, "Installed" and
  "New version" become a tick and an arrow.
- A small icon shown large (a TV's preview of the app in focus) is sharp: Flathub's
  come at twice the size, and one that is still too small is drawn at its own size.
- A GOG game's page opens with what the game is, not the small print of an offer.
- Every check beside an app's button has a line under its title, and the Safety tab
  on a TV no longer says the same things twice.
- A website's page has no "Files and versions" and no "web" beside its source; the
  other ways to use the service are under "Other ways".
- An app's page on a computer and on a phone is laid out as on a TV. The places it
  can be had from are tabs on a band, each with its price or version (the rest are
  one press away, side by side under "Compare"); one wide button installs, opens
  or updates it, and turns into the progress while it does, with "Log" to watch
  what is being done. Three things worth knowing stand beside it, warnings first,
  and everything else has a tab of its own: Overview, Add-ons, Manage, Achievements,
  Files and versions, Safety, Reviews, News and About. A favourite has a gold star
  by its name.
- Reviewing a game on Steam from a computer asks what Steam asks, whether you
  recommend it, in place of stars.
- On a TV a game's tile shows its picture sharp from the moment it appears. It used
  to come up as a blur, an icon-sized copy stretched across the tile, until a larger
  one had been decoded; on a slow machine that took seconds, and tiles passed long
  ago went blurry again.
- A TV's on-screen keyboard has its letters where a keyboard at a desk has them, with
  shift and delete at the two ends of the last row of letters and one row under them
  of the same few keys every time. A review's words get a key for a new line.
- Typing on a phone instead is asked for, with the keyboard's last key or "On your
  phone" where a review is written. Crumpet Store answers on the home network only
  from then until something is sent or the keyboard is put away.
- The box a review is written in is larger, keeps what was written, and its button
  says what it does: "Post to Linux app stores" where Crumpet Store posts it, "Open
  Steam to post" where the store's own page takes it.
- Tiles say in one word what an app was made for, joined to where it comes from:
  TV, Desk or Mobile. What was not made for a TV but works with a remote has "TV"
  half filled, and a half-filled circle among what is known of it on its page.
- The home page ends with "You have reached the end", how many rows from how many
  sources there were, "Back to top" and "Refresh". On a TV it now goes on to that end
  at all: its page stopped at its first lists.
- A torrent's page says that it is shared in public and checked as it arrives. A
  Steam game known not to be yours has "Buy on Steam". An add-on already yours says
  so. Dates of reviews and news read "3 weeks ago".
- Settings on a TV say what the setting the remote is on is and does, in a panel
  beside the list, in the same words as on a desk.
- On a TV, what is under an app's tabs is laid out to be read from the sofa. Overview
  has its pictures, what it is, and a strip of apps like it. Safety lists what is
  known of the app, warnings first, each opening to its whole story, beside the steps
  an install takes. About has its makers' words and links beside the plain facts.
  Achievements show how far along you are and each one as a tile.
- A game's add-ons have a tab of their own on a TV, each a card with its picture and
  its price, or that you have it.
- What an app's makers have posted has a News tab on a TV: new versions,
  announcements and events, with a post's picture or video shown before it is opened.
  A project on GitHub shows its newest release's notes there.
- Reviews on a TV are shown store by store, each in its own terms: Steam by how many
  recommend the game, with each review marked Recommended or Not recommended; GOG
  and the rest by their stars. Reviews carry on down the page as you read, where the
  store has more.
- On a TV, an app's page shows the three things most worth knowing beside its main
  button, with every one of them one press away, and its figures in its source's own
  terms: on Steam, the share who recommend it.
- What an install is doing can be read while it goes: OK on the progress opens its
  log, which can be saved to a file. The last install's log is under Manage.
- A paused, waiting or failed install says so where the button is, with Resume, "Take
  it out" or "Try again" beside it.
- An app's page has one main button, which is always the next step (Install, Play,
  Open, Update, or what it needs first), and the rest under tabs: Overview, Files and
  versions, Safety, Reviews, About, and Manage for what you have. On a TV this replaces
  the row of look-alike buttons and the "More" list.
- Where an app comes from several places, its page has a switch between them that
  says each one's price or version, with the full list and what sets each apart one
  press away. On a TV the page also says at a glance, on the right, whether it will
  run and how safe it is.
- The home page ends, once every source has no more, with "Back to top" and "Refresh".
- A TV has what the desk and the phone have: the welcome on the first start, the
  "Demo catalog" mark, "What will happen?" and "Compare side by side" under More on
  an app's page, a row of recent searches on Home, and in Settings what leaves the
  device, occasion by occasion.
- A phone can set similar apps side by side too: the table slides sideways.
- A game that is on the device from Steam and owned on GOG is one card in the
  Library, not a second one under "Yours on GOG".
- The home page goes on for as long as its sources have more to show: coming to its
  end brings the next of Steam's top sellers, GOG's best sellers and what is popular
  on Flathub, again and again, until each has no more. It then simply ends. Nothing
  is fetched before you get there, and something already on the page is not shown
  twice.
- On a TV, the words on a game's picture stay readable over the picture's own
  lettering; the Library's top line says what is waiting for the system when the
  remote is on it, where it repeated the system's name; and a source's tile shows
  three different apps.
- A game sold on both Steam and GOG is one page: a switch beside its buttons goes from
  one store's copy to the other's, on a TV too ("From: Steam · GOG"), however the page
  was opened. Its card says it has another source wherever it is shown, the home page
  shows it once, and the page opens on the copy you have.
- A game is recognised as the same one at both stores when one of them sells it as a
  "Game of the Year" or "Definitive" edition.
- On a TV, the remote starts on today's picks. One press Down leaves them for the
  first row, whose app is then shown large at the top as on every other row, and the
  page moves a row at a time from there. Before, the picks covered the first row's
  preview, and the next press jumped two rows as the picture was swapped out.
- On a TV, "Continue playing" comes after the first row of things to get, not before it.
- A TV's Library has the system's own line of buttons ("Update system", "Update
  firmware", "Restart now" or "Repair") above "Update all" and "Update apps", as a
  desk's has. "Update apps" is there whenever an app has an update, and the buttons
  stay in place, greyed, while something is being updated.
- A TV's tiles under "Browse one source" say what each source is and what it does for
  you, in its colour, with a few of its apps; Home's "Where your apps come from" says
  the same on a desk and a phone.
- On a TV, a game's wide picture fills its tile, with the name under it.
- Moving about a TV's pages is smoother: a page is no longer rebuilt whenever
  something finishes in the background, rows off the screen are not drawn, and the
  highlight no longer re-lays-out a tile's words as it grows.
- The device's page says what draws the window ("Drawn with"). Where that is without a
  graphics card, nothing is animated and the wide fades of colour are left flat.
- Steam games show their pictures far more often. A picture Steam refused for a
  moment was remembered as "this game has none" for good; now it is asked for
  again, and a game installed or kept as a favourite gets its picture without its
  page having to be opened first.
- Games' pictures are sharper: Steam's lists come with each game's large picture
  where they had a small strip, a better picture replaces a smaller one kept from
  before, and GOG's games use their large logo.
- On a TV, the picture of the app pointed at, and of what is on sale, is drawn at
  its own size, where a tile's small picture was stretched to four times its size. A
  game's wide art is shown whole there.
- Favourites, the day's picks, add-ons and apps with updates ready get their
  pictures wherever they are listed.
- Moving through pages is smoother while pictures arrive: they are made ready away
  from what draws the screen.
- Updating the system is guarded against being cut off. The device is kept from
  shutting down, sleeping or closing its lid into sleep while anything is installed.
  An update is not begun on a low battery, with too little room left, or while another
  updater is at work, and nothing is installed by itself on the battery. The updater
  carries on if Crumpet Store is closed or stops, and Cancel no longer stops the
  system's package manager half way.
- An update that was cut off (the power went) is noticed the next time: the system's
  page says so and offers Repair. Failures the updater explained itself (locked, no
  room, no network) are told in words.
- A whole-image system (Fedora Kinoite, Silverblue) that comes back from a restart
  without the update is told so, with the system's own reason, where it used to be
  asked to restart again and again. A move to a new release of such a system is never
  begun by "Update automatically".
- A newer Crumpet Store that was damaged as it was saved, or that does not start, is no
  longer handed over to: the copy that works keeps running.
- On Arch, one package is not installed while the system has updates its package lists
  already know of, which could break others; it says to update the system first.
- Starting Crumpet Store again while it is already open (from a TV's home screen, say)
  brings its window to the front, and the launcher stops showing it as starting.
- A website in a TV's list of apps still opens after Crumpet Browser was updated or
  renamed: its entry follows the browser to its new file.
- There is one Crumpet Store in the app list, where `crumpet-fetch` updating it had
  left a second.
- A computer whose firmware only ever takes effect at a restart is no longer told
  "Restart to finish updating" at every check.

## 0.8.1 (2026-12-11)

- What `crumpet-fetch` installs or removes while Crumpet Store is open shows in the
  Library within a few seconds, and is no longer undone the next time Crumpet Store
  saves. The command keeps what Crumpet Store did meanwhile in the same way.

## 0.8.0 (2026-12-11)

- "Paste from Bilby" is gone from Settings on Android. On a phone Crumpet Store is a
  new app beside Bilby, and nothing is carried across.
- Bilby's cache (pictures, downloaded lists) moves to Crumpet's folder with the rest,
  and each of Bilby's folders moves by itself, so one Crumpet folder being there
  already no longer leaves the others behind.
- Crumpet Store checks where its own update was built however its id is written
  (capitals no longer skip the check).
- A file opened from a file manager is found when its name has a space or an accented
  letter in it.
- A run recipe can no longer set a setting that names a command, a library, a folder
  or a file.
- The sign-in page a phone opens for a TV sends only to an address on a home network
  proper, no longer to one a device gave itself.
- The key to your own Prowlarr or Jackett is no longer written into the library's file
  inside a torrent's address.
- The list of apps in a synced folder is private to you from the moment it is
  written, and is named `crumpet-<device>.json` (a device still on Bilby is read too).
- Checking a large library for updates asks a few things at a time, not all at once.
- The licence of the typeface used for Chinese, Japanese and Korean is in the notices.
- The texts about signing in to Steam and GOG to post a review say that the sign-in
  window keeps you signed in to that site.
- Settings no longer runs off the right edge in a window a little under full width:
  the languages take as many to a row as there is room for.
- The number beside Library is the number of updates the Library page gives.
- An app's entry in the app menu is named for Crumpet (`crumpet-….desktop`), and a
  program that runs in a terminal, such as a text editor, opens in one.
- Your sign-ins (the GitHub token, and the keys for your own qBittorrent and Prowlarr or
  Jackett) are kept with the library every Crumpet program shares, so the
  `crumpet-fetch` command uses the sign-in you made in Crumpet Store again.
- A library that another Crumpet program made before Crumpet Store first split its old
  settings file is added to, not put in its place: nothing you had is dropped.

## 0.7.0 (2026-12-10)

- Longboard, the browser websites open in on a TV, is now Crumpet Browser. Crumpet
  Store finds it under either name, fetches it from its new home, and an installed
  Longboard is listed under its new name.
- Your library (what you have, your favourites, the accounts you signed in to) now has
  a file of its own, `library.json` in Crumpet's settings folder, shared by every Crumpet
  program; Crumpet Store's own settings are in `store/settings.json` beside it. The one
  file there was before is shared out the first time this version starts.
- Crumpet Fetch, which Crumpet Store is built on, is now three parts (finding, accounts,
  installing), so that other programs can take only what they need.

## 0.6.1 (2026-12-10)

- "Find apps already on this computer" is offered only on Linux: it looks for
  AppImages, which other systems do not have.
- An app that an old version of Bilby had listed under Bilby's own name gets its own
  name back again: since the store became Crumpet Store it only looked for the new name.

## 0.6.0 (2026-12-10)

- Bilby is now Crumpet Store, part of Crumpet, under github.com/OnCrumpet. It has
  the Crumpet Store icon (Blueberry, a cart of apps coming out of a portal) and a
  Blueberry accent. Its home is github.com/OnCrumpet/Crumpet-Store; GitHub sends Bilby's
  old addresses there.
- Your library, favourites, settings, cache and downloads come with you: on a
  computer, Bilby's folders are moved to Crumpet's the first time Crumpet Store
  starts (`~/.config/crumpet`, `~/.cache/crumpet`, `~/Downloads/crumpet`, and the
  same on Windows and macOS), and your sign-ins move in the system's keyring the
  first time each is used. Bilby's app-menu entry gives way to Crumpet Store's.
- A saved list of apps is now `crumpet-store-apps.json`; one Bilby saved as
  `bilby-apps.json` is still brought in.
- On Android, Crumpet Store is a new app beside Bilby: in Settings, under About,
  "Paste from Bilby" takes what Bilby 0.5.1 or later copied (library, favourites and
  settings). Sign in again where you were signed in; then Bilby can be removed.
- What finds and installs software is now Crumpet Fetch, a project of its own
  (github.com/OnCrumpet/Crumpet-Fetch) that anyone can build another client on. Its
  command-line tool, once `bilby-cli`, is `crumpet-fetch` and comes with Fetch's
  releases rather than Crumpet Store's.
- Updates are only taken when built by github.com/OnCrumpet/Crumpet-Store's own release
  process.

## 0.5.2 (2026-12-10)

- Crumpet Store's home on GitHub is named github.com/OnCrumpet/Crumpet-Store (and its
  language packs and recipes Crumpet-Store-Language-Packs, Crumpet-Fetch-Recipes and
  Crumpet-Fetch-Run-Recipes). This version looks there, and takes Crumpet Store's
  releases built there as its next version.

## 0.5.1 (2026-12-10)

- Bilby is becoming Crumpet Store. This version gets ready for the move: it takes
  Crumpet Store's releases as its next version (still only when built by its own
  release process), and on Linux updates itself into it. Settings says "Bilby is
  now Crumpet Store" when that update is out. Language packs, recipes and bug
  reports find their new home, and still work where they were until then.
- On Android, where Crumpet Store is a new app, Settings has "Copy for Crumpet
  Store": your library, favourites and settings, to paste into it when it first
  starts. Sign-ins and the family PIN are never copied; while family mode is on,
  nothing is.

## 0.5.0 (2026-12-09)

### Home

- The top of Home turns through five of today's picks, one every few seconds.
  Arrows (a swipe on a phone) turn them by hand, and then they stay put; they also
  stay while the pointer or the keyboard is on them, and with "Reduce motion" on
  they turn only when asked. Each shows what its source has to show: a game's wide
  picture (with a mark when it has a trailer), two screenshots beside the words, or
  the app's icon large, with that icon again behind it, large and faint. Each says
  where it comes from, what people think of it and what it costs, and the whole
  banner opens the app. Further down, the day's other picks come back one at a
  time between the rows.
- A banner takes its colour from the app's own icon: Hulu's is green, Visual Studio
  Code's blue. An icon that is only black and white takes the colour of the store
  it comes from.
- "Yours, not on this device": games your GOG and Steam accounts own and your
  favourites that this device can install, as full cards (who makes each, what it
  is, what people think of it, what it costs). Steam's are played last first, by
  the names Steam's store gives them; one its store says will not run here is left
  out. Not in family mode.
- "Top this week": a numbered chart of what is popular now, from Flathub's trending
  list and Steam's and GOG's top sellers, taken in turn, so that each store's first
  counts the same as another's.
- "Side by side": one of your apps beside others that do the same job, in a small
  table of what people think of each, its size, where it comes from and what it
  costs. Which apps are alike is what their stores file them under. A different
  app of yours leads it each day. Not in family mode.
- "News from apps you have": the newest announcement of each of a few Steam games
  you played last, and the newest release of what you installed from GitHub,
  Codeberg or GitLab, with the first of what its notes say. From the last three
  months.
- "What people say": one review of an app Home puts forward, of four or five stars,
  among the most helpful, whole as its writer put it and never cut short, beside
  what everyone who rated the app thinks of it. Not when ratings are hidden.
- "Where your apps come from": each store in its colour (the colours on every card),
  with what it does for you ("212 owned", "16 of yours", "Not signed in"), and a way
  to Settings to manage them.
- "Room on this device": how much room is left and what your apps take, the largest
  first; each opens its page, where it can be removed. What an app takes is what is
  on disk of its own: a Flatpak app's own folder (not the runtimes it shares), what
  Bilby put in place, and what Steam records for a game.
- What a games store has on sale is a banner: how many games are on sale that run on
  this device and from which store, the first four with their usual and sale prices,
  and the rest under "See all".
- A new major version of an app you have (3.0 after 2.8, say) gets a banner of its
  own under the first rows, saying what the new version brings from its release
  notes, with a picture of the app. A smaller update is marked on its card only, and
  a version that is a date (2026.1) never counts as major.
- The updates at the top of Home are one slim strip: their icons, their names, and a
  button to update them all. What is being installed shows in a strip of its own
  until it is done.
- On a computer, the kinds of app stay under the search field however far down Home
  goes. Each row says under its title how it was made: Bilby's own choice, and whose
  lists joined it, or a store's own list, marked in that store's colour.
- Bilby no longer recommends itself: you have it already. A search still finds it.

### Cards and pictures

- Cards look new on the desktop, the phone and the TV, which now share one card. Each
  says where the app comes from, in that store's own colour, with a dot for each
  other store that has it; what people think of it or how many use it; how much room
  it takes, where its store says so before it is installed (Flathub, Steam, the Mac
  App Store) or as it is here once installed; and what it costs, with the usual
  price struck through when it is on sale. One word in the corner says what matters
  first: an update, that it is installed, a caution, or how much is off. What is
  installed steps back a little, and what has an update comes forward.
- A card no longer has an Install button: the whole card opens the app's page, where
  what will be installed can be seen first.
- A card says "Free" where its store sells nothing (Flathub, GitHub, F-Droid and the
  like). A web app's card says nothing of price: the site itself may charge. A card
  from a store's list that names no maker no longer gives the store's name twice.
- Each store's colour is now close to the store's own (GitLab orange, Homebrew amber,
  Debian red, F-Droid green and so on), and the stores one device can show together
  are always told apart: web apps and Homebrew, and the AUR and winget, were all but
  the same before.
- App pictures are sharper: Bilby asks each store for its largest picture (GitHub's
  at 460 pixels rather than 128, Flathub's at 256, Google Play's at 512, Steam's
  616-pixel art rather than its 231-pixel search thumbnail), and a website's icon is
  also looked for in its manifest when the page does not name one. A picture shown
  large is made at the size it is drawn rather than enlarged from a small one.
  Pictures kept from before are fetched again once, at the new size.

### On a TV

- Home recommends only what belongs on a TV: what was made for one, what works with
  a remote or a game controller, and things to watch, listen to and play. That goes
  for today's picks and for your own favourites too, and a row left with a single
  app is not shown. A search still finds everything, and an app made for something
  else says so on its card: "For desktop" or "For phones".
- Today's picks are a picture across the top of Home, behind the bar and the search,
  with the first row of cards under it. The remote starts on the cards, Up reaches
  the picks, and Back from further down goes back to the top. The words of a pick
  with screenshots stop short of them.
- What is on sale is one banner the remote stops on once; OK shows everything on
  sale. A big new version is a stop of its own.
- On narrower cards, an update says "New version", so the store's name beside it is
  no longer cut short.

### Search

- Each result says, under its name, what part of it matched: its name, its
  developer, a tag, a word from its description, or that it is a way to use the
  service named; where none of those, which store's own search found it. On a
  computer, results are shown one to a line under "Results for “…”", with how
  popular each is and its price beside it.

### Linux

- 1Password is offered as its makers' own Flathub app, picture and all, rather than
  its Windows program.

## 0.4.0 (2026-12-08)

### GOG

- Games you own on GOG can be installed from Bilby. Sign in to GOG in Settings, and
  a game of yours has "GOG installer" on its page: Bilby fetches it from GOG, checks
  every file against what GOG says it should be, and sets it up. On Linux a game made
  for Linux is unpacked into your Applications folder, and one made for Windows is set
  up to run through Proton; both get an entry in the app menu. On Windows and macOS
  the checked installer is opened for you to follow. The installer is kept in your
  downloads folder, so installing again needs no second download.
- A Windows game set up from your GOG library on Linux is looked up in the umu
  database, which Lutris and Heroic use too: where it is known there, Proton applies
  the fixes people have already worked out for that game. Bilby asks the database
  with GOG's number for the game and nothing else.
- The note on a GOG game made only for Windows no longer points to other launchers:
  on Linux, Bilby installs and starts those games itself.
- The Library lists the games you own on GOG and have not installed yet, by name
  and picture, once you are signed in to GOG. Open one to install it. On a TV
  they are a shelf of their own.
- Extra content you own on GOG (DLC) installs into its game. Open it from the
  game's page, under its add-ons, and press Install: Bilby fetches it with your
  sign-in, checks it, and puts it into the game it is for. The game has to be
  installed by Bilby first; the content's page says which game that is. Extra
  content leaves your library when its game is removed, and removing the content
  alone says that its files stay in the game.
- A GOG game you own lists what comes with it (its soundtrack, manual, artbook,
  wallpapers), each saved to your downloads folder with a press, on the TV too.
- Saves of GOG games kept in GOG's cloud. For a GOG game Bilby runs through
  Proton, newer saves come from GOG's cloud before it starts, and yours go there
  after it ends. Nothing is ever deleted on either side, a copy of any save that is
  replaced, on either side, is kept on your device, and when the saves changed in
  both places Bilby asks which to keep. GOG has cloud saves only for the Windows and
  Mac versions of games.
- On Linux, achievements, statistics and leaderboard scores you earn in a GOG game
  started from Bilby reach your GOG account: Bilby runs Comet in place of GOG Galaxy
  while the game runs. Windows games that look for GOG Galaxy's service before
  anything else (Cuphead and DOOM 3, among others) find a stand-in for it, set up
  once in the game's own Windows. It can be switched off in Settings, under Accounts.
- On Linux, when a GOG game you started from Bilby ends, Bilby tells GOG how long
  you played, as GOG Galaxy does, so the time shows in your GOG account. Times GOG
  could not be told yet are sent later. It can be switched off in Settings, under
  Accounts.
- A GOG game's page shows its achievements too, where GOG keeps them for you.
- On a TV, signing in to GOG can be done with the remote: GOG's own sign-in page is
  shown by Longboard, which asks before it signs Bilby in and then gets out of the
  way. This needs a Longboard new enough to know how (newer than 0.3.39); with an
  older one Bilby says so and opens its own sign-in window, as before.
- On a TV you can also sign in to GOG with your phone: Settings shows a code to scan,
  your phone signs in on GOG's own page in its own browser, and the result reaches
  the TV sealed with a key that was shown only in the code on the TV's screen. Your
  phone and the TV must be on the same home network.

### Steam

- Signing in to Steam also brings how long you have played each game and when
  last, for games on this device or not. After a sign-in in Bilby's window, your
  library and hours are brought up to date about once a day, with nothing on screen
  and nothing to do; when Steam no longer knows that sign-in, Settings asks you to
  sign in again. After a QR sign-in, sign in again to bring them up to date. Steam's
  key still never reaches Bilby in the browser sign-in, and is still thrown away
  after the QR sign-in. Settings says all of this where you sign in.
- After signing in to Steam in Bilby's window, Bilby can keep a Steam Web API key
  for your account, so that your hours and library stay up to date even when Steam
  signs that window out. Only if you say yes: you accept Steam's terms, approve it in
  the Steam app on your phone, and Bilby keeps it where your sign-ins are kept.
  Removing it, or signing out, takes away a key Bilby made on Steam too. Bringing
  your library up to date with the key keeps the add-ons, soundtracks and other
  things you own, which the key's answer leaves out.
- A Steam game's page shows its achievements: which you have earned and when, and
  how rare each of the others is. It needs the Steam Web API key Bilby can keep for
  your account; hidden ones are counted, not spoiled.
- Steam's lists of games keep their pictures when Steam serves them from another of
  its own picture addresses.

### Playing, favourites and the Library

- Home starts with "Continue playing": the games you played last, newest first,
  each saying how long you have played it. On a TV it is the first row.
- The Library and an app's page say how long you have played what you started
  from Bilby, and when last. Time is counted from now on, only for what Bilby
  starts itself, and stays on this device: it is left out of backups and of the
  list other devices see. Where the store knows longer, its time is shown: for Steam
  games from the Steam app's own files on this device and your sign-in, for a GOG
  game you own from GOG, asked with your sign-in when you open its page.
- Games on your Steam and GOG wishlists join your Favourites. A game you take out of
  your Favourites stays out; a switch in Settings turns it off.
- Your favourites from Steam and GOG show what they cost and how much is off when
  they are on sale, and Bilby tells you when one goes on sale: once for each sale,
  again only when it gets cheaper or comes back. Prices are looked at every six
  hours while Bilby is open, and not for games you already have.

### Reviews

- A review opens where it was written. Press a review from Steam to see it on its
  own page there; one from GOG or the Mac App Store opens the page that holds the
  app's reviews. On a TV, OK on the review being read does the same. Reviews that
  have no page anywhere (those from the service GNOME's and KDE's stores share) stay
  as they are.
- Reviews come in your language first. With Bilby in German, a game's German reviews
  from Steam or GOG, and an app's German reviews from the service Flathub's come from,
  are shown before any others; where there are fewer than five, English ones follow.
  A review that is not in your language says which language it is in.
- A review in another language than yours can be translated where it stands: press
  "Translate" under it (on a TV, OK in the review reader). The translating is done on
  your device, by the open models Firefox's translator uses, and no part of a review
  is sent anywhere. The first translation from a language asks before it fetches that
  language's pack (15 to 37 MB, once); Settings, under Storage, shows the packs and
  removes them.
- Under a game's reviews from GOG, or an app's from the Mac App Store or the Microsoft
  Store, the page says they were written there. It said of every review that it came
  from the service GNOME's and KDE's app stores share.
- A review's title is shown as its writer wrote it: one that began with a word Bilby
  knows ("New") was partly translated.

### Using it

- Bilby can be driven with a game controller: the D-pad or the left stick moves as the
  arrows do, the lower button (A, or the cross) is OK and the right one (B, or the
  circle) is Back. Only while Bilby's window is in front, so a game you are playing
  does not move Bilby about behind it. It can be switched off in Settings. Not on
  Android yet.
- The first time you close Bilby's window on a desktop with a system tray, it asks
  what closing should mean: keep Bilby in the tray, where it goes on looking for
  updates, or close it completely. The answer is kept, and can be changed in Settings
  as before.
- An app from Flathub shows its add-ons on its page (for Steam: other builds of
  Proton, and tools). Each opens a page of its own, where it is installed and removed
  like an app, and which says what it is an add-on for. An add-on's page used to fail
  to load.
- In the demo, an app from Flathub opens in every language, not only in English.

### Safety

- The library Bilby reads JSON with is updated past two security problems found
  in it (RUSTSEC-2026-0649 and RUSTSEC-2026-0650).

## 0.3.1 (2026-12-04)

### Fixed

- Signing in to GOG works again. GOG changed the "are you a human" check on its sign-in
  page, which Bilby's sign-in window was stopping, so "Log in now" did nothing.
- Trailers no longer hitch every few seconds. The next piece of a video was fetched only
  when the one before had been played, so the picture stood still at each join until it
  arrived; pieces are now fetched ahead.
- Text is drawn more evenly, most of all small text in the dark theme, whose thin
  strokes came out fainter than the rest. Bilby now draws with Skia. If a window does
  not appear on some machine, starting Bilby with `SLINT_BACKEND=winit-femtovg` draws
  as before.
- Every download of Bilby carries the licences of Skia and of the libraries built into
  it. The Android package, which has drawn with Skia all along, was missing them.

### New

- Sign-ins (to GitHub, a torrent client's password, a Prowlarr or Jackett key) are kept
  in your system's keyring where there is one, encrypted and out of Bilby's own files;
  those you already have move there by themselves. Where no keyring is found, they
  stay in a private file as before, and Settings › Accounts says so and shows the
  keyrings your system can install.
- Signing in to GOG now keeps GOG's key to your account, where your other sign-ins are
  kept. Nothing uses it yet: it is there so that a later version can install the games
  you own without asking you to sign in each time. Signing out removes it.
- The link beside an app's main button says what really lies behind it. "Other
  versions and files" only where there are some. Where the app comes one way, in one
  version, it is "What will happen?", and one press shows what installing it does.
  Where nothing fits the device, it names the files left out, with how many, and one
  press lists them. On a TV, "Versions and files" is there only where there is a choice.

## 0.3.0 (2026-12-04)

### New

- On Android, Bilby installs apps itself, through Android's own installer: Install
  downloads the APK and Android asks you to confirm. The first time, Android's setting
  for letting Bilby install apps opens, and Bilby says what to do. An app removed
  outside Bilby (from Android's settings, say) leaves its library. The file is kept in
  Bilby's own private storage until Android has it, so no other app can swap it on the
  way.
- An F-Droid app built once for each kind of processor (VLC, for one) is offered in
  the build for this phone: F-Droid's suggested build was taken before, which on an
  ARM phone could be the one for x86 computers.
- A download can be paused and resumed: Pause on its page or in Activity (on a TV, in
  its More list) keeps what has come, and Resume (or installing it again) carries on
  from there. A download the network broke off carries on the same way next time. It is
  carried on only if the server still has the very same file; otherwise it starts again.
  Unfinished parts left behind are counted in Settings › Storage.
- Each app can update by itself or not, whatever the setting for every app says
  ("Updates by itself" on its page: as in Settings, always, never; on a TV, in its More
  list). Settings › Updates says how often to look for updates while Bilby stays open:
  only when it opens, every hour, every 4 hours or every day. With a PIN set, "Always"
  needs automatic updates switched on in Settings first.
- Updates have a button for each kind: "Update all" in the Library is everything (apps,
  the system and firmware), "Update apps" the apps alone, and the system's card and
  page have "Update system" and "Update firmware", each only when it has something to
  do. A question that comes up by itself never brings firmware along.
- Firmware updates: where fwupd is installed, updates for the device's firmware and for
  what is plugged into it are listed with the system's, and installed through fwupd,
  which asks for your password itself. Never with nobody there, and a restart it needs
  is said.
- openSUSE's system updates are checked and installed with zypper: a Leap release takes
  its updates, and Tumbleweed and Slowroll are moved on as a whole, as their makers say to.
- On Ubuntu, the device page says when a newer release of the system is out (by Ubuntu's
  own check, which follows your choice of long-term releases or every one), and that
  Ubuntu's own upgrader moves to it. `bilby-cli system` says it too.
- `bilby-cli system` says what updates wait for the system itself, `bilby-cli
  system update` installs its packages and Flatpaks, and `bilby-cli system firmware`
  its firmware; run as root, they need no password prompt.
- `bilby-cli upgrade [id]...` installs the updates the library's apps have (every one,
  or those named), as the app does, leaving held apps and skipped versions alone; and
  `bilby-cli remove <id>` takes an app out of the library with what the store put on
  the computer for it.
- The Library's favourites can be installed in one go ("Install them all"; on a TV, the
  first tile of the Favourites row): each not here yet, the best file for this device,
  one after another. Those that need you (a password, an installer, an archive to
  unpack) are named, for their own page. An app whose Install button would ask something
  first (a source nobody vets, licences to accept), or that came by a list and has not
  been looked at yet, is left for its own page.
- A list of apps from a Windows computer (`winget export -o bilby-apps.json`) can be
  brought in like Bilby's own: each app becomes this device's version of it (Firefox
  from Flathub on Linux, say), and those with no version here are named.
- Your list of apps can be kept in a folder you keep in sync between your devices (with
  Syncthing, Nextcloud or Dropbox, say; Settings › Storage): each device keeps its own
  list there, and what your other devices have becomes favourites here, each as this
  device has it, once. No server, and nothing goes anywhere but that folder. Settings
  says when the folder cannot be written.
- Flathub's Install button opens the app's page in Bilby: Bilby takes the `.flatpakref`
  file its website gives (and its `appstream://` and `flatpak+https://` links), and
  shows that app, to install from there as usual. Only Flathub's own are taken.
- Discover has a pick of the day: one of Bilby's own suggestions, a different one each
  day, as the banner on a computer, a smaller one on a phone, and a row near the top on a TV.
- Discover shows the games Steam has just brought out that run on this device, and on
  Android the apps F-Droid has added in the last ten days or so. F-Droid's list is
  fetched when you come to the end of Discover, not at every start.
- Family mode can be set for an age (up to 7, 12 or 16): games and apps rated for older
  children are left out too, by Steam's rating in your country (PEGI, the ESRB, the USK
  and others) or a Flathub app's own content rating. Apps with no rating are still
  shown. A younger age needs no PIN; an older one, or none, does. A Steam game your
  country does not rate goes by Germany's rating, and one whose rating cannot be fetched
  is not shown.
- On a TV, anything typed with the on-screen keyboard can be typed on a phone instead: a
  code beside the keys opens a page on any phone on the same network, and what is sent
  there lands in what the TV was typing. The page is at a secret address that changes
  each time, answers only while the keyboard is up, stops once used, and is never
  offered for the system's password. Never a password or a key; and a device on your
  network that only guesses at the page is shut out by itself.
- Search results can be narrowed to one kind of app ("All kinds", then each kind
  found with how many), as chips on a computer and a phone and as tiles in a TV's
  "Sort and narrow" row.
- A category is filled from every source that can list its kind, not only Flathub:
  the system's own packages (read from the distribution's catalogue on disk, with no
  request), Flathub, the Snap Store, Steam, GOG, and on Android F-Droid and Google
  Play. Bilby's own picks come first, then one app from each source in turn; the
  chips above narrow it to one source, and on a TV each source has a row saying whose
  list it is and in what order ("Top sellers on Steam"). Games can be narrowed to a
  kind (strategy, racing, role-playing and so on), with launchers and game tools a
  kind of their own. `bilby-cli category` lists the same in a terminal.
- Every app found is filed under Bilby's kinds of app, from what its own store says
  of it: Flathub's and the system's catalogues (read from disk), the Snap Store,
  Steam, GOG, Google Play, the Mac App Store, the Microsoft Store, winget, GitHub and
  the AUR. Games carry their kind (strategy, role-playing, racing and so on). The home
  page's "Handy tools" and "Chat, calls and mail" rows are now "Utilities" and "Chat
  and social", as the categories are named, and Health and fitness is a category.
- The Games page also lists what is popular on the Microsoft Store (on Windows); and
  when Flathub's service does not answer, a category is filled from the copy of
  Flathub's catalogue that Flatpak keeps on the computer, A to Z.
- A torrent whose title names an app (Audacity 2.4.2) is offered on that app's page as
  one more source, labelled with its version, never the one the page leads with.
  Torrents of the same title are one result. An app with many sources shows them in a
  row that slides, so its description keeps its room.
- Licences an install accepts for you are never accepted unseen: winget's, a Windows
  program's whose installer runs quietly through Proton, and Microsoft's for the
  runtimes and fonts a run recipe puts in. The app's page lists each with where to
  read it, Bilby asks before the first install that accepts one, and Settings ›
  Privacy lists every one you accepted, with the day. Where its licence was not
  accepted, a recipe's piece is not put in.
- Trailers are decoded by Cisco's own build of OpenH264, which Bilby fetches from
  Cisco the first time one plays and checks against the checksum Cisco published;
  Bilby itself no longer contains an H.264 decoder. It can be switched off in Settings
  › Privacy, and trailers then open in another player. About credits Cisco.
- Settings come in nine sections, in the same order on a desktop, a phone and a TV:
  General, Sources, What is shown, Privacy, Accounts, Windows apps, Family, Updates
  and Storage. The device has one page, listed above them and drawn apart, which
  also shows what the store goes by; Settings itself always opens on General. A new
  Privacy section says what leaves the device and where, and is where any later
  optional server feature will be switched. Layout offers Phone as well, and on a
  phone the languages are one row that slides, as two long names no longer fit side
  by side on a small screen.
- On Linux, games whose anti-cheat keeps them from being played say so: their tile
  reads "Blocked on Linux" (League of Legends, VALORANT, Fortnite, Apex Legends,
  Destiny 2, GTA V, Roblox, …) or "Anti-cheat fails on Linux", and their page says in red whose
  report that is and why ("AreWeAntiCheatYet reports that it does not work on Linux
  because its makers have set its anti-cheat, Vanguard, to refuse Proton"), before
  what players say of how the game runs alone, with a button to the report. It covers
  Steam, GOG and Riot's and Roblox's installers at winget, from the list players keep
  at AreWeAntiCheatYet, fetched again once a day.
- A Steam game's page on Linux leads with what Valve found when it tested the game on
  SteamOS: that it works, or that it does not and whether its anti-cheat is why.
  Valve's word comes before the anti-cheat list and players' reports. A game that
  needs another account or launcher as well says so ("Steam says it also needs: EA
  Account").
- The other game launchers are found and grouped the way Battle.net is: GOG Galaxy,
  Amazon Games, the EA app, Ubisoft Connect and the Rockstar Games Launcher each
  list the other ways to play their games (Heroic, Minigalaxy, Lutris); Epic's lists
  Legendary; Xbox lists Xbox Cloud Gaming, the Xbox app and Greenlight. Roblox
  offers Sober on Linux, where Roblox's own app is blocked. On Windows, League of
  Legends and VALORANT offer Riot's installer for each region. On Windows,
  Playnite's GitHub and winget listings are one app. Lutris's and Bottles' own pages are no longer
  taken for versions of Battle.net.
- Battle.net is found: searching "battle.net", "battlenet" or "blizzard" puts
  Blizzard's launcher first, on Linux too, and its page lists the other ways to use
  it (its website, Lutris, Bottles, battlenet-proton). On Linux it is set up the way
  Bottles and Lutris set it up: Microsoft's WebView2 and the other pieces it needs
  are put in first, and it starts with the settings that keep its window from
  coming up blank. winget listings named after their installer ("Battle.net Setup")
  go by the app's name.
- On Linux, searching "epic games" or "epic" finds Epic's own Linux launcher first,
  fetched from Epic's website, with its Flatpak and AUR packages as other sources of
  it. Searching a service by name puts its own app first on a computer or a phone,
  as it already did on a TV.

### Safety and privacy

- On Linux, Bilby installs an update of itself only when GitHub's signed build record
  shows that Bilby's own release workflow built that very file (checked through
  Sigstore and its public log). An update uploaded by hand, or swapped on GitHub, is
  refused with the reason.
- Releases are built with fixed versions of their tools, each checked against its
  checksum (the AppImage's tool and the runtime at the head of every AppImage, the
  Rust toolchain action and cargo-apk), and with exactly the dependencies Bilby's
  lock file names. The Android package is signed in a step of its own, so that the
  key is never in reach of the build.
- Smaller safety fixes:
  - after three wrong PINs in a row, the next is taken only after a wait that grows;
  - adult content opened with the PIN is locked again when the window is closed to
    the tray;
  - a second start of Bilby can reach the running one only with a secret word kept
    in a file only you can read;
  - a program that closes at once is read through a pipe, not a log file in `/tmp`;
  - package names starting with `-` are refused;
  - the sign-in window is only ever the one installed beside Bilby;
  - a GOG sign-in that fails no longer shows its one-time code in the message;
  - on Windows, notifications get their text safely (they most likely never showed);
  - Android no longer asks for permission to install packages, which it does not
    use yet.
- A saved qBittorrent password or Prowlarr/Jackett key is no longer sent to a new
  address you type. The folders where store sign-ins keep their cookies are private
  to you.
- Bilby fetches from the internet over https, redirects included. When something you
  asked for (an install, a search plugin, a list of your own) comes only over plain
  http, Bilby stops and says what that means: anyone on the way can see it and swap
  it, and whether a published checksum will still catch that. You can go on with
  "Download anyway". Devices on your own network (your qBittorrent, Prowlarr or
  Jackett, a list on your NAS) are used over http without asking. Apps from a list
  served over http are never updated by themselves. Links on a Linux TV open in
  Longboard only when they are https, as everywhere else.
- A download never takes the place of a file of the same name in your downloads
  folder: a second one is named like "tool (2).tar.gz". A file is given its name
  there only once its checksum has been checked, so a file that failed the check
  never appears. Two downloads going at once no longer write into one file, and a
  server can no longer send without end. Bilby's torrent client puts each torrent in
  a folder of its own, and no longer tells the local network which torrents it has.
- A website's picture is no longer fetched for an address typed into a search, nor
  ever from a device on your own network, and a site that turned Bilby away is left
  alone for a day instead of being asked again at every start.
- A website's icon is fetched from the site only once its row has been on screen (or
  its page opened): a first start on a computer now contacts 4 websites, where it
  contacted 84.
- Adding a torrent search plugin first shows where it comes from and its SHA-256, to
  compare with what its maker publishes, and says whether it will run shut away from
  your files. Plugins come only from https addresses. On Linux, a plugin now also
  sees nothing of your desktop session, other people's homes or mounted disks.
- With a PIN set, it is also asked for before anything new can bring in apps or
  programs: switching a source on, adding a list of your own, a search plugin,
  qBittorrent, Prowlarr or Jackett, or the Internet Archive search.
- The PIN entered for one install counts for that install only. Stepping back from
  a question after it no longer leaves the next app free to install without it, and
  a program from a torrent is no longer asked about twice when a PIN is set.
- A settings file that is there but cannot be read (no permission, a failing disk)
  is no longer replaced by a fresh one, which lost the library, the PIN and Family
  mode: Bilby says so and saves nothing over it. A damaged one is still set aside,
  now under a name with the time in it, and Bilby says where. Settings are written
  private from the start and flushed to the disk before they replace the old file.
- A Flatpak bundle that would add a place to install from other than Flathub is
  refused, with that place named. Flatpak added such a place for good, often with its
  signatures unchecked, even when the install then failed.
- An AUR build script can no longer name a folder outside Bilby's own, or an option
  for pacman, among what it needs.
- A library backup no longer carries where files are on the device it came from, and
  restoring one ignores any such thing written into it, so a shared backup cannot
  make Open or an update act on a file of its choosing.
- A torrent file a project publishes with its checksum is now fetched and checked by
  Bilby before Bilby's torrent client or qBittorrent gets it. It was marked as checked
  before, but the client fetched it unchecked.
- In Family mode a search no longer asks torrent search plugins, qBittorrent, Prowlarr
  or Jackett, as it already did not ask the Internet Archive: none of them says what
  is for adults. The README and Settings now say plainly where torrents in a search
  come from, the Internet Archive included.
- The README's privacy table now lists everything Bilby sends and to whom, among it
  what a torrent download makes public, and PRIVACY.md says it in short. Settings ›
  Privacy shows the number the ratings service needs to remove your reviews.
- About says whose Bilby is, that it comes with no warranty, and whose lists it
  carries, and opens Bilby's licence with the notices owed to everything it is built
  from. Each release carries them too, inside the program and beside it.
- Bilby asks GitHub less. Once GitHub says its hourly allowance is spent, Bilby
  stops asking until the time GitHub gives, and shows what it fetched before. A
  search checks five GitHub projects rather than eight when you are not signed in,
  and answers are kept for an hour rather than half an hour.

### Searching, and what is offered

- A request that fails because the server had closed a connection it was keeping open
  is asked again by itself, once, instead of ending in "the connection was
  interrupted".
- A search shows what the quicker sources found at once and adds the rest as they
  answer, instead of showing nothing until the slowest has. The list of Windows
  programs from winget (four megabytes) is fetched when Bilby starts, and refreshed
  in the background, rather than inside the first search of the day. No one answer
  may take more than 45 seconds in all.
- Searching does better with what people type: on Linux, an app made for Linux leads
  its card over its Windows installer (GIMP), and an app's numbered versions in winget
  are one result; a slip of the fingers ("firfox") brings up what was meant first even
  when the words found other things; and "edit a pdf" leads to PDF editors (PDF
  Arranger, Xournal++, LibreOffice, PDF24), not PDF readers.
- Search results are grouped more carefully: a torrent or a list of your own named
  like a well-known app is no longer shown as that app, an entry must match every
  other in a group, not only the first, a plugin named "lazy.nvim" is no longer taken
  for Neovim, and a game published once per region (League of Legends) is one result,
  each region named where you choose.
- Fewer things are offered that cannot run here: snaps and Flathub apps not built for
  this processor (Spotify on an arm64 Linux machine), Steam's "more like this" games
  that do not run here, Steam and GOG games on an arm64 Linux machine without Steam
  installed, and Windows programs on Linux that have no installer Proton can run. An
  AppImage that only needs FUSE 3's mounting tool is offered FUSE 3, not FUSE 2, and
  the message about FUSE is now in every language.
- On a Mac, Homebrew apps are offered only where they run (Whisky needs Apple silicon
  and macOS 14), the download meant for this Mac's macOS is the one fetched, and the
  version recorded is that download's own, so updates are found. A Mac App Store app
  that needs a newer macOS says so instead of offering "Get". On Windows 10 on Arm,
  which runs only 32-bit x86 programs, x64 builds are no longer offered. [macOS and
  Windows on Arm not tried.]
- One search result in a shape a store has changed no longer makes the whole store's
  answer fail: it is left out and the rest are shown. Every store is now also asked
  one search each day in CI, which opens an issue when one stops answering as Bilby
  expects.
- Versions are compared properly: a release candidate is newer than a beta, "source"
  in a name is not a test build, an epoch outranks everything ("1:2.0"), and a
  system's own packages are ordered as dpkg or rpm orders them. On Fedora and
  openSUSE, packages with an epoch no longer all say "Update available"; no page calls
  an older version an update; and the highest version is offered, not the first one
  listed. On Debian and Ubuntu the update check counts updates that bring a new
  package along (a new kernel). GitLab turning requests away is said, not taken for
  "no releases", and a system tool that never answers is stopped after three minutes.
- A game whose anti-cheat keeps it from being played on Linux leads with that: the
  warning is said right under its button, the button reads "Install anyway" and is no
  longer the filled one, nothing says it "works on" Linux, and its tile offers no
  quick install. On the TV likewise. A screen reader now reads an app page's main
  button as it is written ("Reinstall", "Queued · take it out"). A game's notices from
  Steam (not released yet, another account it needs) are translated each by itself.
- On Debian, Ubuntu and their relatives, a package shows the version `apt install`
  would actually install: not a newer one from backports (or another archive apt
  takes only when asked), and as the person's own pins in `/etc/apt/preferences` say.
- An app's page no longer calls the version it offers "older" when a fix for an old line
  came out after it (Godot 3.6.3 after 4.7.2): its list of versions is in the same order
  as the one offered is chosen by. Nor when a test build of the next version is out.
- The number of apps a search says it found is the number of tiles it shows.
- Epic's Linux launcher as volunteers package it for Flathub and the AUR is marked
  unofficial, as everything not made by a service's owner is. It is still offered
  right after Epic's own.
- An app recipe or run recipe that came with Bilby is still used when the shared list
  fetched online does not have it yet.
- A GitLab search no longer fails because one of the projects it found has turned off
  its Releases.
- A Steam search no longer fails when Steam's answer writes a critics' score as a
  number.
- Behind an HTTP proxy every source works: the Snap Store used to turn Bilby away
  there (a fault in the network library Bilby used, now replaced). A download that
  stalls for half a minute is stopped and says so, as before.
- Behind a proxy, the hosts your `NO_PROXY` names are reached without it, and devices
  on your own network (your qBittorrent, Prowlarr or Jackett) never go through it.
- Error messages blame the right thing. A website that cannot be reached is no longer
  called a recipe that needs mending. A busy or failing server says so ("…is busy and
  asked Bilby to wait", "…has a problem of its own") rather than "HTTP 503", and what
  was fetched before is shown in the meantime.
- A `.flatpakref` or `.torrent` opened from a folder with spaces or accents in its name is
  read.
- Inside a container, Bilby no longer says a restart is needed because of the host's kernel.

### Looking at it and using it

- Screen readers can read Bilby: every button, tab and switch is announced by its
  name. Before, the names were there but never handed to the system.
- Everything on the desktop and phone pages can be reached with Tab and pressed with
  Return or Space: the links on an app's page ("Show all", "Other versions and
  files", the security and technical details), its pictures and videos, the phone's
  tabs, rows and Back button, the device in the sidebar and the video controls. A
  ring shows where the keyboard is.
- A yes-or-no question can be answered from the keyboard: it starts on "No", Tab
  moves to the other answer, Return answers, and Y or N say which. Asked whether you
  are 18 or over, neither answer is drawn as the expected one.
- Fields, chips and switches have an outline that can be found with weak sight, and
  only a page's main action is a filled button. On a phone, small buttons, chips,
  switches and links take a press a little outside what is drawn, as a finger lands.
  A chosen chip shows the keyboard's ring too, and a button that cannot be pressed
  yet no longer looks like one under the pointer.
- When the system asks for less motion (GNOME, KDE, GTK or macOS), Bilby moves less
  too, and its own setting says why it stays on. [macOS not tried.]
- Every box to type in (Settings, the review form) looks the same, as tall as the
  button beside it, with an outline that can be found and the keyboard's ring.
- An app page's warnings (not for this device, something else needed first, a note
  on the file offered) all look the same: in a tinted box, read out as one.
- On an app's page only the main button is filled: sending a review, a "same app"
  report or leave at GitHub no longer compete with it. "Did it work?" offers both
  answers alike, and "Not now".
- Whether an app can be used here is said right under its main button, on a computer
  and on a phone: not for this device (with what does the same job), what it needs
  first, a caution about the file. It used to come after the pictures.
- An app's page says each thing once: About no longer opens with the line already
  under the name, the age of the last version is not said twice, and the Information
  table leaves out what the top of the page shows. On a phone, the figures that slide
  sideways fade at the edge while there are more, and where it comes from lines up
  with the rest of the page.
- An app has one name wherever it shows: the one in the store's own list ("Kestrel"),
  on its page, in a search and in the install log, not its repository's ("kestrel").
- A double press on Install no longer cancels the install it started: Cancel takes
  presses only after its first second. "Queued" says what a press does ("take it out").
- A tile's button says what its page's will: "Download" for a file that is only
  fetched, as the page always said, not "Install".
- Rows of chips that slide sideways (the order of a search's results, its sources,
  the kinds of app) fade at an edge where there are more, so it is seen that they go on.
- A tile's button stays inside the tile however many marks (stars, a sale price, a
  caution) share its row; what does not fit is cut off at the edge instead.
- GOG games' descriptions no longer show "&nbsp;" and other bits of HTML written out:
  the characters they stand for are shown, as on GOG's own pages.
- Three bits of small text are easier to read: why a file will not work on this
  device, the captions in the security details, and "Featured" on the home page's
  banner.
- The smallest text (on a few labels) is a little larger, the same size as the rest of
  the fine print.
- Removing a source, a plugin or a Prowlarr connection, and signing out of Steam, GOG
  or GitHub, ask first, as removing and uninstalling apps already did. A question
  left unanswered for a few seconds, or asked on another app's page, no longer acts
  on a later press.
- Downloading a file made for another device and installing an app no longer share
  one Cancel: each stops only itself, Bilby does not close in the middle of such a
  download, and when it ends it no longer clears another app's page. A folder chosen
  for one download is used for that one only. A category that finishes loading after
  a search has begun no longer replaces the search's results, and an earlier search
  for "the same app" no longer replaces the answer to a later one.
- An update from the Library, or one Bilby makes by itself, no longer takes over the
  app page you have open, where pressing Install could then install the updated app
  instead. Updates are now checked for a change of hands like any install: one Bilby
  makes by itself is left for you, and one you ask for opens the app's page and asks.
  What was known of who publishes an app is kept when an update cannot find it out.

### On a TV

- On a TV, the file the remote is on in "Versions and files" says what is different about
  its security from what the page says (not sandboxed, say), and whether its download is
  checked, as each file does on a computer or a phone.
- On a TV: no text is smaller than the TV's smallest size any more; the top of the
  page shows the highlighted app's picture beside its name; settings that do not apply
  to the TV show their value dimmed; the Theme row says it is for the computer and
  phone layouts (a TV is always dark); and the moving band of an update of unknown
  length holds still when "Reduce motion" is on.
- On a TV, "More" on an app's page is in groups under headings (this app, related,
  details and links, files for other devices), the highlighted part of a page with
  nothing to press is outlined like everything else, and a page that has scrolled up
  fades out under the bar instead of being cut through a line.
- On a TV, Back goes up one level at a time (from a setting to the list of sections,
  then Home), and Left on an app's page no longer leaves it. Signing out, removing a
  source or a plugin and forgetting Prowlarr ask for a second OK, as on a computer.
- On a TV, nothing is drawn in the bottom edge that many sets cut off, as at the top
  and the sides; a screen reader names the tiles, the buttons and what each setting is
  set to; signing in to Steam in a browser leaves the highlight on Steam's row, not on
  "Remove the PIN"; and the kind of app to offer first no longer changes unseen where
  it does not apply.
- On a TV, only OK changes a setting: Right, pressed on the way somewhere, no longer
  switches it, or leaves the TV layout. Leaving the TV layout now asks first, with
  "Stay" chosen.

### Languages

- Chinese, Japanese and Korean show on a system without a font for them: Bilby carries
  a cut-down Noto Sans CJK (1.2 MB) for its own text, and the language names in
  Settings are always readable, Arabic's no longer turned round. [App names and descriptions in those scripts from
  the stores still need a font on the system.]
- Countries named in Chinese, Japanese or Korean (日本, 대한민국, 中国, 台灣, 香港) show
  in Settings on a system without a font for them, and on a TV the chosen language
  and country do too.
- Counts read correctly in every language: "3 days ago", star and download counts,
  ratings, how many search results do not work here and how old the list of updates
  is now take the form each language needs for that number (Arabic said "34 days" in
  the form for three to ten). A search's note is translated sentence by sentence, so
  it no longer falls back to English when torrents are still being looked for.
  German speaks to the person as "du" throughout.
- Text that stayed in English whatever the language is translated: the kind of file
  on an app's page ("Portable archive"), what a download count covers, the source of
  apps found on the device in the Library, and a few lines on This computer. A test
  now goes through the pages in German and fails on anything left in English.
- Three network messages (a connection interrupted, a download stopped, a proxy
  refusing) are now translated.

## 0.2.1 (2026-11-29)

- The TV layout can do everything the desktop and phone layouts can. An app's page
  has "More" (its add-ons, what its makers wrote, similar apps, its run recipe and
  whether it worked, keeping its version, the same-app report, technical details,
  what a torrent brought); a search has tiles to sort and narrow it and to browse one
  source; and Settings gained the theme, downloads, storage, torrents, your own
  sources, Windows apps and GOG. Addresses and names are typed on the on-screen
  keyboard.

- Search results can be sorted: best match, most popular, lowest or highest price,
  and narrowed to what is free. And one source can be browsed by itself from the
  search page (Steam, Flathub, the AUR, torrents, your own sources…): what it puts
  forward is listed, and a search then shows only what that source has.

- A game's page lists its add-ons (DLC) from Steam or GOG, each with its price and a
  page of its own, and an add-on's page says first which game it needs.

- A game's page offers every store that sells it. On Linux, GOG's games made for
  Windows are no longer left out (they run through Proton, as Steam's do), and a
  game's page opened from anywhere, not only from a search, finds it at the other
  stores.

- Steam's games are placed in a search by how many players reviewed them, like
  everything else: a game with hundreds of thousands of reviews no longer sits
  under one from another store with a few hundred.

- On Linux, a Windows program that needs more than Proton as it comes is set up
  the way its **run recipe** says: which Proton, the pieces put in first, libraries
  switched off, settings written before it first starts. Run recipes are shared in a
  repository of their own, like the recipes for makers' websites, and your own in
  `~/.config/bilby/run-recipes/` come first ([docs/RUN-RECIPES.md](docs/RUN-RECIPES.md)).
  A recipe can name the game in the database Lutris and Heroic share, so that
  Proton applies the community's fixes for it, and `bilby-cli run-recipe from-lutris`
  drafts a recipe from a Lutris install script.
  The program's page says which recipe it is set up with ("Set up with") and lists
  the others that fit, each with how many people say it works on a system like
  yours. One that enough of them vouch for is used by default; any other, or none,
  is yours to choose. After installing with a shared recipe Bilby asks once whether
  it worked and posts your answer on GitHub for you.

- "Is this the same app as another listing?" at the end of an app's page: find the
  other listing, press Send, and Bilby posts it to its makers as an issue on GitHub
  under your GitHub name. You never go to GitHub for it, except once to give
  Bilby GitHub's permission to write in your name, which is asked for only then.

- A Steam game's page has a part "From its makers": their three newest
  announcements, in their own words, each with the way to the rest of it (in the
  Steam app where that is installed).

- On Linux, a service whose own app is a Windows program is offered first as an
  app made for Linux, where there is one. "Epic Games" on the home page and in a
  search leads to Heroic Games Launcher; Epic's own launcher (run through Proton),
  Rare and the AUR's packages are listed on its page as the other ways.
- Two listings that Bilby's own lists know to be one app are shown as one result
  with two sources, whatever they are called: Heroic's AUR package and its Flathub
  app, for one.

- **A review of a Steam or GOG game is posted there for you.** Write it, press
  "Post on Steam" (or GOG), and it goes on the store itself, in public, under your
  own account. The store's own page sends it inside Bilby's sign-in window, which
  shows itself only if you need to sign in; Bilby never sees your password or
  keeps your sign-in. Copying your words and opening the page remains for the
  stores that take a review no other way.

- A Steam game that costs money and is not known to be yours leads with "See it
  in Steam", its page there, where it is bought. "Install with Steam" was first
  before, and Steam answered it with an error for a game the account does not own.
  A free game, and one Bilby knows you own, install as before.
- An install that hands over to another store (Steam, the Microsoft Store) no
  longer leaves a "Starting…" entry standing in the Activity list.
- Reviews from Steam are shown as plain text: their square-bracket marks for
  headings, lists, links, tables and spoilers are read, not shown.
- "Read the full review" of a Steam review opens in the Steam app where it is
  installed. Writing a review comes before the list of reviews, not after it.
- Buttons and tiles no longer change size when pressed, which smeared their words
  on some screens.

- On a computer, the top of an app's page no longer has an empty stretch in the
  middle: what the app is sits on the left under its name, and where it comes from
  and its other versions sit on the right under the button.
- The security details open right under the line that is pressed for them, ahead of
  the pictures, not below them.

## 0.2.0 (2026-11-29)

- **Torrents you bring have a page.** Paste a magnet link, or the place or address
  of a `.torrent` file, where you search, and the torrent gets a page with what is
  in it (where its file says) and what a torrent is and is not checked for.
  Bilby lists no torrents and knows of no place that does; nothing in one is
  opened or run by it.
- **Bilby downloads torrents itself.** "Download" on a torrent's page fetches it
  with a client of Bilby's own, into your downloads folder: no other program is
  needed. The page says how far it has got and, once all of it is here, where it
  is, with a button to show it in its folder. It downloads while Bilby is open and
  goes on where it stopped the next time. A torrent is shared with others while it
  downloads and no longer once it is here, unless you switch on "Keep sharing" in
  Settings. Settings also lets you hand torrents to the torrent app on your device
  instead. Not on Android yet, where they go to the device's torrent app.
- **A search covers the Internet Archive's software.** What the Archive offers by
  torrent, and whose uploader tagged it with a licence to share it under, shows in
  a search marked "Uploader-tagged free to share". Its page names the licence, says
  that nobody has checked the tag, and has a button to the Archive's own page for
  having something removed. What its uploader stated no rights for shows too,
  marked "Uploader stated no rights". Settings, under Stores, switches either off. In
  family mode the Archive is not searched: it does not say what is for adults.
- **Tiles say what an app costs, and warn when something is wrong.** A price shows
  beside the stars on every tile, not only when there is no rating, and a tile
  says "No longer maintained", "No maintainer", "Out of date", "Deprecated" or
  "Not released yet" where its source does.
- A torrent started from a project's or a recipe's page leads, once it is here,
  to installing what it brought ("Install from what it brought"), with the same
  question asked every time.
- A Flathub app's page has buttons to where its makers take reports of problems,
  to their donations page, their source code and their help, where they name them.
- A Steam game's page says the day it came out. A game from Steam or GOG no
  longer shows that day as "last updated".
- After a torrent has arrived, the line under the button says "Downloaded"
  rather than still saying it is downloading.
- A package from the system's repositories says how much room it takes once
  installed, beside its download size. [Read from pacman's lists and seen there;
  apt's is read the same way and not tried.]
- A Steam game's page has its full description, where Steam's is written in words.
- A snap's page shows its screenshots. [Not seen in the app yet.]
- **A Steam game has a rating at a glance.** The share of players who recommend it
  is shown on the same five-star scale as every other store, with how many
  answered, beside its price.
- A build tagged with a word and no number ("continuous", "nightly") is treated as
  a test build, so the newest real release is the one offered.
- A drawing tablet or a virtual pointer is no longer taken for a game controller, so
  the home page no longer asks "Are you using this on a TV?" because of one.
- Settings no longer runs off the side of a narrow phone, and its language choices
  line up.
- A GOG game that is on sale says so on its page too, not only in a search.
- An archived project on Codeberg says it is archived when opened by its link.
- A torrent's page no longer shows a piece of its hash as its version.
- A game in a shop, and a torrent, are no longer said to be "no longer maintained"
  because they are old.
- **A search can ask your Prowlarr or Jackett.** Settings, under Stores, takes its
  address and API key; a search then also shows what the torrent sites you set up
  there have, each under its site's name. Which sites those are is decided in that
  program: Bilby adds none.
- **A program a torrent brought can be installed from its page.** Once a torrent
  has downloaded, a file in it that Bilby knows how to install (an AppImage, a
  package, an installer) is offered on the torrent's page, and installed from where
  it lies in your downloads folder. Bilby asks first, every time: nobody has
  checked such a program. Nothing is ever installed or opened by the download
  itself.
- A download that had finished still says so after Bilby is closed and opened again.
- **The Library lists your downloads, and a finished one says what it brought.**
  Torrents Bilby is fetching, or has fetched, are in a Downloads section of the
  Library, with their progress, a button to show them in their folder, and Stop or
  Clear. A finished torrent's page names its files and says in plain words what
  each is (a disc image, a program for Windows, an archive). Bilby opens none of it.
- **Operating systems, by their makers' own torrents.** A computer's home page
  has an "Operating systems" row: Debian, Ubuntu, Fedora, Linux Mint, Arch Linux,
  Kali Linux and Qubes OS, each
  fetched as an image through the torrent its maker publishes. The torrent comes
  from the maker's own site, so the check of every piece is a real one, and the
  page says so. Recipes can now name `.torrent` files, and a `.torrent` file in a
  project's releases is offered as a torrent of what it is named after.
- A `.torrent` file among a project's release files is no longer taken for a
  program to install.
- On a TV, a torrent's page shows how far its download is, and the Library has a
  row of downloads.
- On a TV, the system page says where the file with everything the updater said
  is kept.
- An AUR build that stops because its files are signed with a key this computer
  does not know says so, and which key, instead of only "could not be built".
- **A download says more than a percentage.** Under its bar: how much is here, how
  fast it is coming, about how long is left, how many people it is connected to,
  and how much has been given to others. A torrent a search found also says how
  many were still downloading it, beside its seeders, and when it was published.
- **A system update keeps everything it says.** What the updater prints shows on
  the system's page while the update is still going, and all of it is written to a
  file as it comes: "Open the full log" opens it, and "Earlier logs" opens the
  folder with the last ten.
- **Restarting or closing no longer cuts an update off.** When Bilby updates itself
  while other things are still being installed, it asks about restarting once they
  have finished; say yes earlier and it restarts then. Quitting Bilby, closing its
  last window, and restarting the device from Bilby are held back the same way.
- **Bilby is offered for opening torrents.** On Linux it is listed under "Open
  with" for `.torrent` files and magnet links, without replacing the program you
  already use, and opening one shows its page. `bilby <magnet link or file>` does
  the same from a terminal. [Windows and macOS do not list it yet.]
- **Torrents can be searched with plugins you add.** Settings, under Stores, takes
  search plugins made for qBittorrent, by file or address: each is a small program
  for one site, written by somebody else. What they find shows in a search beside
  everything else, with its size and how many people have it. They need Python; on
  Linux they are run shut in, with the network and none of your files. A slow
  plugin holds nothing up: the rest of the results show at once, and its own join
  them when it answers. Bilby carries no plugins.
- **qBittorrent can be your torrent client.** Settings, under Stores, has a choice
  of torrent client: Bilby's own, the torrent app on the device, or your own
  qBittorrent, through the web interface you switch on in it. Chosen, "Download" hands the
  torrent straight to it, the torrent's page shows how far it has got and where
  the files went, and a search also asks the search plugins installed in it.
- A long link in the search box no longer pushes the page wider than the window.
- **The security details card is redrawn.** It is headed "Flathub security details"
  with a count of its protections, risks and things to know; each line has a short
  caption (Review process, How it is built, Download check, Access, Updates); and
  what a sandboxed app asks for is listed under Access as Files, Network and Devices.
- **The video player has controls**: pause and carry on, a line to press to move
  about in the video with the time beside it, and how loud it is. Space or OK
  pauses, Left and Right step ten seconds, Up and Down change the sound, Escape or
  Back closes.
- **Steam games show their reviews**: whether each recommends the game, how long its
  writer has played, and when. A long one shows its opening, with "Read the full
  review" leading to it on Steam. Where a Steam account is not connected, the
  reviews say so, with a button to connect it.
- A Steam game's ways to install are named for what they do ("Install with Steam",
  "Its page in Steam") and no longer offer an "Update" that Bilby cannot do.
- The banner on the home page never shows something that is already installed.
- An app's page lists similar apps: others that do the same job, found from each
  source's own tags (Flathub's categories and keywords, a GitHub project's topics,
  the AUR's keywords, the Snap Store's categories, GOG's genres, Steam's "more like
  this") and from Bilby's own groups of apps of a kind. Each says its rating, price,
  licence and how its source keeps you safe, and on a computer they can be compared
  side by side with the app on the page. On a TV they are under "More choices".
- An app's page says in a few words, under its figures, how safe its source is
  ("Reviewed by Flathub", "Sandboxed", "Not reviewed"). The full security details
  open from that line, and start open for a torrent, an AUR package, a maker's
  website and your own lists.
- One line says whether anyone still looks after an app: actively maintained (and
  how often versions come), quiet, or no longer maintained.
- Where an app has several sources, the page says what would be different from
  each of the others: reviewed or not, sandboxed or not, a newer or older version.
- The licence is said as "Open source" or "Proprietary" where its name tells. Its
  exact name, the file, its checksum (which can be copied) and where it is filed
  are under "Technical details" at the end of the Information.
- A Flathub app that has reached the end of its life says so.
- The Search page on a computer and a phone offers every kind of app to browse,
  as the TV's Categories page does. An app that is not for this device is followed
  right away by the ones that do the same job.
- A search forgives a slip of the fingers: when the words typed find nothing and a
  known name is a letter or two away, that name is searched for and the page says
  so. A search that describes a job ("edit a pdf", "play my music") is led by the
  apps Bilby knows for it.
- A Windows game on Steam answers "will it run here?" in one line under its
  figures, green, amber or red by what players report, in place of an amber
  paragraph. Where Steam has to be installed first, that is the page's one main
  button.
- Bilby notices when an app you installed changes hands. It remembers who
  published each app it installs and, for an AUR package, where its build
  downloads from and whether it runs a script on install. If any of that is
  different at the next install or update, the app's page says so, the update asks
  first, and Bilby does not make it by itself.
- Tiles are a little shorter, without the empty line they nearly always had, and
  their figures keep one order: rating or use, price, a word of caution, then
  whether it is installed.
- The Library starts with an Activity list: what is being installed (with a Stop
  button), what waits its turn, the system's update, every download with its
  folder, and how the last few installs ended. It takes the place of the
  separate Downloads box. On a computer, what is under way also
  shows at the foot of the sidebar on every page.
- A language written in other letters is also named in Latin ones ("日本語 ·
  Japanese"), so its choice can be read on a device with no font for it.
- On a phone, an app's figures are all there in a row that slides (the licence
  and "last updated" were left out), and the Library's "Details" and "Remove"
  are small buttons. On a TV, an app's page says why each file for another device
  was left out and shows how its stars are spread.
- Your list of apps moves between devices. Settings, under "Storage and about",
  saves your apps and favourites to a file and brings such a file in on another
  device, of any system: what exists for that device becomes a favourite there,
  one press from installed. Settings and accounts are not in the file.
- Where a search found an app at several sources, the page of the one shown first
  says why it was that one: it matched best, it installs the app where another
  would hand you a file, or Bilby's own list names it for your system.
- On a TV, the Library has an Activity row for what is being installed, what
  waits and how the last installs ended; and an app's links, picked with the
  remote from its description, start with its makers' own page.
- An app can be kept at the version that is installed: "Keep this version" on its
  page stops newer ones being offered or installed, also by "update all" and by
  automatic updates, until you say otherwise. With "Other versions and files"
  that is the way back to a version that worked.
- Settings, under "Storage and about", says what Bilby's own things take on the
  device: its downloads, the apps it placed, Windows apps and its cache, with
  the largest apps named. It also finds installers still lying in the downloads
  folder after their apps were installed, and removes them when asked.
- The demo and a preview of another device (`--demo`, `--as`) no longer list the
  Flatpaks that are really installed on the computer.
- A recipe that offers a torrent is written in form 2, which Bilby before this
  version leaves out. An older Bilby took such a torrent for a program to run.

## 0.1.48 (2026-11-28)

- **Bilby builds AUR packages itself, with no terminal.** "Build and install"
  fetches the build script, installs what the build needs, builds the package and
  installs it, saying which step it is at; the only thing to answer is your
  system's password. What a script needs from the AUR is built first. The build's
  own words are kept in the install log.
- **AUR packages are updated from Bilby.** Every package from the AUR on the
  computer is in the Library, also a tool with no entry in the app menu. One the
  AUR has a newer version of says "Update available", and "Update" or "Update all"
  builds it again. Its page says which version is installed and can uninstall it.
- An AUR package that is already installed says "Reinstall" on its button.
- **Snaps that are installed show in the Library**, also ones that run in a
  terminal, with their version on their page, where they can be uninstalled.
- A project's own build for Linux is offered before its Windows installer, where
  Bilby could run that through Proton.
- A package file for pacman (from a project's releases) is installed by pacman,
  through the password prompt. It used to be "opened", which on Arch does nothing.
- Installing a Windows program no longer makes Bilby think Steam is installed.
- A Steam game on a device without Steam takes you to Steam's page, in place of
  saying Steam had taken over.
- An app installed in its stable version no longer says a nightly build is an
  update for it.
- A Flatpak bundle or package file Bilby installed is listed once in the Library.

- **Each source says what it does to keep you safe.** An app's page has a "What
  to know about" block saying the same five things of every source: who
  checks it, who builds it, whether the download is checked, what it can touch and
  who updates it. A tick is a protection, a dash is worth knowing, a triangle is a
  risk. A Flathub app that asks for all your files or every device says so there.
- The lines follow the file that would be installed: a `.deb` from GitHub says it
  needs administrator rights, an archive that it is only downloaded, a snap whether
  it is confined or has full access. Each other file on the page says what would
  be different for it.
- "See it on GitHub" (or wherever the app comes from) is in that block for every
  source, so its code or build script is a press away. On a TV it is the last stop
  of the app's page, and it opens in Longboard, as every link there now does.
- Where the same app comes from several sources, "Compare with the other sources"
  sets their answers beside each other, with a button to switch.
- Settings, under Stores, has "How safe is it?" beside every source.
- **The first install from GitHub, GitLab, Codeberg, the AUR, your own lists or a
  recipe** is preceded, once for each, by a short word on what is different there:
  nobody checks what is published, and nothing holds the app in.

## 0.1.47 (2026-11-28)

- On a wide window, the mouse wheel scrolls the Library, Settings and system pages
  wherever the pointer is, not only while it is over the list.

- A Steam game's page no longer says to install Steam and come back, where the
  button that installs Steam is right there.

- **Bilby can take on AppImages that are already on the computer.** "Find apps
  already on this computer", under Updates in Settings, looks in your Applications,
  Downloads, AppImages, Apps and Desktop folders and the two `bin` folders. An
  AppImage that says where its updates come from joins the library. It stays where
  it is, and an update is written over it. One that does not say is left alone.
  [Only for projects on GitHub, and not yet on a TV or for Windows programs.]

- **Trailers play inside Bilby.** An app's page shows the videos its store publishes,
  ahead of the pictures; Steam's for now. Pressing one plays it over the page, with
  its sound; pressing beside it, Escape or Back stops it. It plays from start to
  end: there is no pause and no skipping about. On Android, and for a video Bilby
  cannot read, a video player on the device is used instead.
- **"Works with a remote control and a gamepad."** An app's page says so where it is
  known: a website on a TV (Longboard is what makes it so), a Steam game that plays
  fully with a controller, an app built for Android TV, and Bilby and Longboard
  themselves.
- A web app's page only speaks of Longboard on a TV, where Longboard is what opens it.

- **A game on sale says so.** Its card shows how much is off beside the price, and
  its page shows what it cost before. Read from Steam and GOG.
- **An "On sale" row on the home page**, after Games, with what Steam has on sale
  today that runs on this device.

- **The Library is one list of every app on the device**, whoever installed it, with
  those that have an update waiting first. "Also installed here" is gone as a
  separate section, on a TV too.
- While the system or an app it looks after is being updated, the Library shows how
  far it has got. Before, only the system's own page did.
- The page of an app that is already installed another way offers to open it. Steam
  from the system's packages, say, was marked "Installed" on its tile, but its page
  from another source offered to install it again.
- Something for adults is shown in a list as any other app is, but for its logo,
  which is covered, and its description, which gives way to a warning until it is
  chosen. Before, its name and everything else were hidden too.
- A web app says "Web app" on its card, on the home page and in a search.

## 0.1.46 (2026-11-27)

- On a computer and a phone too, "Update all" in the Library is there whenever more
  than one app has an update waiting, whoever installed it, and the count beside it
  includes those apps. It updates Bilby's own apps and then everything the system's
  tools have waiting.

## 0.1.45 (2026-11-27)

- On a TV, "Update all" in the Library is there whenever more than one update is
  waiting, whoever installed the apps. It was only there for apps installed with
  Bilby, so it went missing when the updates were Flatpak's or the system's. It
  updates Bilby's own apps and then everything the system's tools have waiting.

## 0.1.44 (2026-11-27)

- **Apps that are only on their maker's website can be installed and updated.** A
  recipe says where the maker publishes the app and how to read its current version,
  and Bilby follows it. The first thirty-eight cover, on Android, WhatsApp, Signal,
  Zoom, VLC, Kodi, Tor Browser, Vivaldi and Mullvad VPN from their makers' own
  websites, and on Linux, Visual Studio Code, Cursor, Sublime Text, the JetBrains
  IDEs, Slack, Discord, Zoom, Telegram, Google Chrome, Microsoft Edge, Opera, Vivaldi,
  Tor Browser, Dropbox, Docker Desktop, Postman, Zotero, LM Studio, Beeper, Mullvad
  VPN, Proton Mail and Proton Pass. Such an app's page says which website it comes
  from. Where the maker offers only an archive to unpack, Bilby saves it to Downloads
  as it does for any archive.
- Recipes are shared. Anyone can write one and send it to
  [bilby-recipes](https://github.com/AndrewGBest/bilby-recipes); Bilby fetches the
  list from there, so a new or mended recipe arrives without a new version of Bilby.
  A recipe can only read and download from the websites it names, and cannot run
  anything. How to write one is in [docs/RECIPES.md](docs/RECIPES.md).
- `bilby-cli recipe check`, `recipe share` and `recipe index`, for writing recipes.
- The words on an app's tile stay sharp with the pointer over it. The tile grew
  slightly when hovered, which smeared its text.
- **An install's log can be read on the app's page.** After an install, and most
  usefully after one that failed, "Show the install log" under the result opens what
  was fetched, which commands ran and everything they printed, with a way to copy
  it. It stays folded away until asked for. On a TV it is at the end of the app's
  About panel. The log of each app's last install is kept on the device only.
- **Pictures on an app's page open large** on a computer and a phone: press one to see
  it at the size of the window, with arrows (or the arrow keys) for the others and
  Escape to put it away. The TV could already do this.

## 0.1.43 (2026-11-27)

- **A search for an app also lists others of its kind.** Looking for Chrome shows
  Chromium, Ungoogled Chromium, Brave, Vivaldi, Edge and Opera straight after it.
  Thirty kinds of app are covered, from browsers and video players to password
  managers, game launchers and code editors. Names of things Bilby does not have work
  too: "photoshop" leads to GIMP and Krita, "excel" to LibreOffice, "airdrop" to
  LocalSend. It goes with "Recommend the apps everyone knows" in Settings.
- Nothing is looked for or shown while you type in the search box, only when you
  press Enter. The suggestions that appeared with each letter are gone.

## 0.1.42 (2026-11-25)

- On a TV, the Updates section at the end of Settings can be seen. The list stopped
  short of it before, leaving it below the screen.

## 0.1.41 (2026-11-25)

- **Apps that Bilby did not install can be updated from Bilby.** Under "Also installed
  here", an app with an update waiting says so and has an Update button, and so does
  its page. Flatpak, apt and dnf update that one app. pacman updates everything
  together, so there Bilby asks whether to update the whole system.
- Apps the system's package manager installed can be opened from their page.
- After Bilby's logo changes, the app menu and a TV launcher show the new one. They
  kept the old picture before, because it was written over the same file.
- Bilby's own page in the store shows its logo.
- The release files come with a `SHA256SUMS` file and a signed record of where they
  were built.
- `bilby --version` and `bilby-cli --version`.
- For contributors: a contributing guide, a security policy, issue forms, and checks
  for the Android build, dependency licences and security advisories.

## 0.1.40 (2026-11-24)

- **The Library lists apps that were installed some other way**, under "Also
  installed here", and can remove them.
- **winget on Linux.** Windows programs from winget's catalog can be found and
  installed on Linux, where they run through Proton.
- **Web apps choose their browser.** A web app opens in your default browser when it
  can show a site in a window of its own; otherwise in another installed browser
  that can, and if there is none Bilby offers to install one. On a TV they still
  open in Longboard.
- A web app is also put on the desktop as an icon.
- An app's page says which source its download comes from, with a link to its page
  there.

## 0.1.39 (2026-11-23)

- **Write a review** from an app's page, on a desktop and on a TV. Where an app can
  be reviewed in more than one place you choose which, or all of them.
- **Windows apps on Linux**, run through Proton.
- **The first Android package**, for phones, tablets and TVs.
- **GOG** as a source, with sign-in to mark the games you own.
- More stores are shown on the systems they apply to.
- A new logo.

## 0.1.34 to 0.1.38 (2026-11-23)

- Automatic updates, and Bilby can wait in the system tray.
- Categories, with a page of them on the TV.
- A queue for downloads.
- Uninstalling apps that Bilby did not install.
- A switch to show apps that do not run on this device.
- A web app can open on a particular page of its site.
- More web apps for TVs.

## 0.1.28 to 0.1.33 (2026-11-22)

- **Twelve languages.**
- System updates show their progress; systems that are one whole image (Fedora
  Atomic) are updated their own way.
- An on-screen keyboard for the TV, and the system's password can be typed on it.
- A "Made for TV" section, and a service's own TV app comes first on a TV.
- Web apps open in a window of their own on a desktop.
- Many fixes to the desktop layout, icons and categories.

## 0.1.10 to 0.1.27 (2026-11-21)

- **Adult content** has a covered section and an age question; **Family mode**
  removes it, with gambling and piracy sites, and a PIN can guard the settings.
- **Web apps** on every system, with their own icons.
- **Your own sources:** a list of apps on your own server.
- Bilby says what an app needs before it is downloaded. An AppImage on a system
  without FUSE 2 is handled for you.
- Bilby updates itself and offers to restart.
- A recommended list of the apps nearly everyone looks for, chosen for the kind of
  device.
- Choose where downloads go, and which kind of app is offered first.
- Different ways to use one service are gathered on one page.
- The TV layout gained a Settings tab, a search bar on Home, and app pages that
  scroll.
- Sounds, which can be switched off.

## 0.1.0 to 0.1.9 (2026-11-20)

The first releases, as files that run as they are on Linux, Windows and macOS.

- Sources: GitHub, GitLab, Codeberg, the AUR, Flathub, the Snap Store, winget,
  Homebrew, F-Droid, and the package repositories of Arch, Debian, Ubuntu, Fedora and
  openSUSE.
- Steam and the Mac App Store, handed over to; sign in to Steam to mark what you own.
- One result for an app that several sources have.
- Desktop, phone and TV layouts.
- A library with update checks, favourites, skipping a version, export and import.
- Ratings and reviews.
- Updating the operating system from the Library.
- Signing in to GitHub with a code.
