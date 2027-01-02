#!/usr/bin/env python3
"""Crumpet Market's translations: gather the English, write what Slint reads.

    python3 scripts/i18n.py          gather, then write the .po files
    python3 scripts/i18n.py --check  the same, but fail if anything would change or
                                     any translation is missing, left over or broken

The English text is written once, where it is used:
  * `@tr("...")` in crates/app/ui/*.slint (the interface);
  * string literals in the app's and the core's Rust code (notices, errors, what an
    install did), and the summaries in the lists the store carries.

It is gathered into crates/app/i18n/en.json. Each other language is a file beside
it, English text to translated text (a list of forms for text that counts things).
From those, crates/app/i18n/po/<language>/LC_MESSAGES/crumpet-market.po is written for Slint (Slint looks for the package's own name),
which builds the translations into the program.

How text is found and checked is Crumpet Kit's `scripts/words.py`. So are the words of
the buttons and fields it shares: those are translated there and not here.
"""
import glob, json, os, re, sys

from crates import folder

sys.path.insert(0, os.path.join(folder("crumpet-kit"), "scripts"))
import words

# Crumpet Fetch's crates, whose words the store shows: finding, accounts, installing, playing.
FETCH = ("crumpet-fetch", "crumpet-fetch-accounts", "crumpet-fetch-install", "crumpet-fetch-listen")

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP = os.path.join(ROOT, "crates/app")
# Messages the code puts together from parts, which no one literal holds.
PUT_TOGETHER = [
    # The order of the Library's page of a store (`shelf.rs`): too short a text to be found.
    "A to Z",
    # The source of apps fetched from their makers' own websites.
    "Direct",
    # The first row of Home and its chip, which Crumpet Fetch names in one place
    # (`essentials::MOST_POPULAR`): it stood in English in every language.
    "Most popular",
    # A maker's own torrent's badge in the Torrents list.
    "Official · {}",
    # ProtonDB's tiers, as its pages write them (see `meta::protondb::tier_label`).
    "Platinum", "Gold", "Silver", "Bronze", "Borked", "ProtonDB: {}",
    # How a game is played (see `meta::wikidata::MODES`).
    "Single-player", "Multiplayer", "Co-op", "Ways to play", "Genre", "Critics' score",
    # What Steam marks a game with (Crumpet Fetch's `marks`), and over each kind of them.
    "Accessibility", "Sound", "Sharing", "Controllers", "Picture",
    "Text size can be changed",
    "Subtitles can be adjusted",
    "Captions for speech and sounds",
    "Does not rely on color alone",
    "Contrast can be changed",
    "Camera shake and motion can be reduced",
    "Difficulty can be changed",
    "Can be played without timed button presses",
    "Play at your own pace",
    "Save at any time",
    "Can be played without sight",
    "Menus are read aloud",
    "Can be played with the keyboard alone",
    "Can be played with the mouse alone",
    "Can be played by touch alone",
    "Voice chat is shown as text",
    "Text chat is read aloud",
    "Separate volume controls",
    "Stereo sound",
    "Surround sound",
    "Extra high-quality sound",
    "Can be shared with your Steam family",
    "Friends can join over the internet without owning it",
    "Best with a controller",
    "PlayStation 4 controller (DualShock)",
    "PlayStation 5 controller (DualSense)",
    "Brighter picture on screens with HDR",
    # The parts of a computer a game asks for, and whether they are here (`needs`).
    "System version", "64-bit system", "Processor", "Memory", "Graphics card", "Graphics memory", "Free disk space",
    "Solid-state drive (SSD)", "Hard disk",
    "Strong enough to run it well", "Strong enough to run it", "This computer is not enough for it",
    "Not enough free disk space for it", "Cannot tell if this computer is strong enough",
    # What an installed game's files hold (`made`), and an app on Apple's chips (`meta::arm`).
    "Game engine", "Upscaling and frame generation", "Anti-cheat",
    "Made for Apple's chips", "Runs on Apple's chips through Rosetta 2",
    "Was reported not to run on Apple's chips. The report may be old.",
    "Players", "Trailer", "On Apple's chips",
    # Under the two figures beside an app's main button, and where a log was saved.
    "reviews on {}", "stars on {}", "votes on {}", "installs a month", "downloads", "recommend it",
    # Crumpet Fetch 0.14's `install/signature.rs`, where it stands below what is only for
    # tests, which the gathering stops at.
    "This file was changed after its maker signed it, so it was not opened. Try again, or get it from another source.",
    # What a leak held, in one word (see `app_safety`).
    "names", "passwords", "purchases",
    "sharing it", "downloading it", "Saved to {}", "Made for this system",
    # The steps of a new image of the whole system, two of them in one word (Crumpet
    # Fetch's `os::image_steps`).
    "Downloading", "Unpacking",
    # Under the figures in a TV's home preview (see preview.rs).
    "played", "since last played", "installed", "price", "installed size", "released", "comes out", "Controller", "website",
    # One of the things that take room, in Settings.
    "Crumpet Market's cache",
    # How another source of an app differs, and what an app costs where nothing does.
    "reviewed", "sandboxed", "Free", "newer version ({})", "older version ({})", "Checksum (SHA-256)", "Checksum (SHA-512)",
    # The security details in a word, and a licence's kind.
    "Sandboxed", "Proprietary",
    # Buttons to the other pages an app's makers name.
    "Donate", "Help",
    # What an app's permissions are about, on its security details.
    "Files", "Network", "Devices", "Programs",
    # What a post of an app's makers carries beside its words.
    "video",
    # What a review on Steam says of a game, in place of stars.
    "Recommended",
    "Installed",
    # Which of an app's packages from one source it is (Crumpet Fetch's `merge::which_package`).
    "prebuilt",
    # A word on a tile for an app its source calls deprecated.
    "Deprecated",
    "today", "yesterday",
    # The answers to whether to share what one downloads (see torrents.rs).
    "Don't share", "Share",
    # How bad a known vulnerability is, as its advisory says (see borrowed.rs).
    "critical", "high", "moderate", "low",
    # What kind of match found a search's result, in a word on its card.
    # The groups of sources (Crumpet Fetch's `SourceGroup`), and whose a plugin on GitHub is.
    "Sources: apps", "Sources: games",
    "by {}",
    "Name", "Developer", "Tag", "Description", "Family", "Source", "Recipes", "Theme",
    # Texts the gathering below passes over: a one-letter word, a line that ends in a
    # command's way, one word in the core, an address in the middle.
    "C library", "Interface", "of recent versions", "Show it in your downloads folder; unpack and run it from there",
    # An achievement earned before its store noted when.
    "Earned",
    # What a stopped download or install answers (Crumpet Fetch's `Error::Cancelled`).
    "Stopped.",
    "A repository's link looks like https://example.org/fdroid/repo?fingerprint=… or starts with fdroidrepos://.",
    # What a source says it does not have, each word in its own sentence: put into
    # "{} has no {} called …" by itself, it was taken for a name and stayed English.
    "{} has no project called “{}”.", "{} has no package called “{}”.",
    # Kinds of what comes with a GOG game.
    "Music", "Manual", "Wallpapers", "Artwork", "Guide", "Video", "Avatars", "Add-ons",
]
# Counts the code makes without naming both forms where it does (`plural(n, "app")`,
# and how long ago a date was, in the core). The rest are found by `counted(` and
# `trn(` in the Rust code.
COUNTED = [
    ("{n} app", "{n} apps"), ("{n} update", "{n} updates"),
    # In Crumpet Fetch, which has no `counted` and says "in 3 years" as it is.
    ("No new version in {n} year. It may no longer be maintained.", "No new version in {n} years. It may no longer be maintained."),
    ("A torrent of {n} file, {} in all.", "A torrent of {n} files, {} in all."),
    ("{n} update was left half-installed.", "{n} updates were left half-installed."),
    ("{n} player reported on it at ProtonDB.", "{n} players reported on it at ProtonDB."),
    ("{n} hour played", "{n} hours played"),
    ("refills in {n} minute", "refills in {n} minutes"),
    ("{n} day ago", "{n} days ago"), ("{n} week ago", "{n} weeks ago"), ("{n} month ago", "{n} months ago"), ("{n} year ago", "{n} years ago"),
]
# Which words of ours go into a gap, by the gap's name in the code: how long ago something
# was, where that is one word (Crumpet Fetch's `age_label`). Any other single word in a gap
# is a name. A gap that takes something else must not be called this.
FILLS = {"age": ["today", "yesterday"]}
# Parts of Crumpet Fetch whose words Crumpet Market never shows, so that nobody translates
# them for it: the person's own files of games for older consoles, which are Crumpet
# Games' alone (Crumpet Market puts no `Retro` source in its catalogue), and the two texts
# that name that source in the list of every source.
NOT_SHOWN_OF_FETCH = ("retro.rs", os.path.join("retro", "retroarch.rs"), os.path.join("retro", "systems.rs"), os.path.join("retro", "emulators.rs"), "cores.rs")
NOT_SHOWN_TEXTS = {"Retro games", "Games for older consoles, from your own folders"}
# What the gathering takes for words, and nobody is shown: how a line of pacman's own
# output starts and what Flatpak and a French winget say, which Crumpet Fetch looks for, and what a
# test in the middle of its `window.rs` writes in a file.
NOT_FOR_PEOPLE = {":: unable to satisfy", "requires the runtime", "ID de l’Editeur", "Took {} back: {}"} | {"signed in", "someone else", "hip hop"} | {
    # (Names, a made-up computer, and what other programs answer.)
    "Moonlight", "Moonshine", "LibreOffice Writer", "Study PC", "PRIMARY KEY", "Steam App ", "invalid key"}
# Parts of the app whose text nobody is shown: they talk to the system, not the person.
NOT_SHOWN = {"main.rs", "askpass.rs", "instance.rs", "i18n.rs"}


def inside(crate):
    """Every Rust file of a crate, wherever Cargo has it."""
    return glob.glob(os.path.join(folder(crate), "src/**/*.rs"), recursive=True)


def rust_paths():
    """The Rust files whose text the store puts on screen: the engine's and its own."""
    app = os.path.join(APP, "src")
    paths = []
    for crate in FETCH:
        paths += sorted(inside(crate))
    paths += sorted(os.path.join(app, name) for name in os.listdir(app) if name.endswith(".rs") and name not in NOT_SHOWN)
    # recipe.rs and themes.rs speak to whoever writes a recipe or a theme, at a terminal; categories/map.rs
    # holds other stores' names for kinds of app, and handheld.rs makers' names for
    # their machines: compared and never shown.
    passed_over = ("demo.rs", "i18n.rs", "tests.rs", "recipe.rs", "themes.rs", "handheld.rs", os.path.join("categories", "map.rs"))
    # (Crumpet Fetch's demo folder is what made-up services say.)
    made_up = (os.sep + "tests" + os.sep, os.sep + "demo" + os.sep)
    return [path for path in paths if not any(folder in path for folder in made_up) and not path.endswith(passed_over + NOT_SHOWN_OF_FETCH)]


def rust_strings():
    """Text the engine and the store put on screen from Rust."""
    app = os.path.join(APP, "src")
    found = words.rust_strings(
        rust_paths(),
        one_word=lambda path: os.path.dirname(path) == app or path.endswith(("lib.rs", "os.rs", "categories.rs")),
    )
    return [text for text in found if text not in NOT_SHOWN_TEXTS | NOT_FOR_PEOPLE]


def rust_counted():
    """Every count the store, the engine and its sign-in window name both forms of."""
    paths = glob.glob(os.path.join(APP, "src/**/*.rs"), recursive=True)
    for crate in FETCH + ("crumpet-fetch-signin",):
        paths += inside(crate)
    return words.rust_counted(sorted(path for path in paths if not path.endswith(("demo.rs", "i18n.rs", "tests.rs"))))


def data_strings():
    """The summaries and labels in the lists the store carries."""
    found = []

    def walk(node, keys):
        if isinstance(node, dict):
            for key, value in node.items():
                if key in keys and isinstance(value, str) and re.search(r"[A-Za-z]{2,}", value):
                    found.append(value)
                else:
                    walk(value, keys)
        elif isinstance(node, list):
            for value in node:
                walk(value, keys)

    for name, keys in (("essentials", {"summary"}), ("web", {"summary"}), ("index", {"summary", "description"}), ("related", {"label", "note", "summary"}), ("alike", {"summary"})):
        data = json.load(open(os.path.join(folder("crumpet-fetch"), "data", name + ".json"), encoding="utf-8"))
        data.pop("_comment", None) if isinstance(data, dict) else None
        walk(data, keys)
    # The kinds of station and of podcast, most of them one word.
    for of in ("radio", "podcasts"):
        source = open(os.path.join(folder("crumpet-fetch"), "src", "listen", of + ".rs"), encoding="utf-8").read()
        kinds = source.split("pub const KINDS", 1)[1].split("];", 1)[0]
        found += re.findall(r"""\((?:"[^"]*"|'.'), "([^"]*)"\)""", kinds)
    # What each group of apps of a kind is called ("Video players"), not its members' names.
    alike = json.load(open(os.path.join(folder("crumpet-fetch"), "data", "alike.json"), encoding="utf-8"))
    found += [group["name"] for group in alike.get("groups", [])]
    return found


if __name__ == "__main__":
    words.gather(
        ROOT,
        os.path.join(APP, "i18n"),
        slint=sorted(glob.glob(os.path.join(APP, "ui/*.slint"))),
        messages=rust_strings() + data_strings() + PUT_TOGETHER,
        counted=COUNTED + rust_counted(),
        package="crumpet-market",
        uses=words.shared(),
        filled=words.rust_filled(rust_paths(), FILLS),
    )
