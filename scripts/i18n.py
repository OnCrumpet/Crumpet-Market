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

# Crumpet Fetch's crates, whose words the store shows: finding, accounts, installing.
FETCH = ("crumpet-fetch", "crumpet-fetch-accounts", "crumpet-fetch-install")

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP = os.path.join(ROOT, "crates/app")
# Messages the code puts together from parts, which no one literal holds.
PUT_TOGETHER = [
    "Makers' websites",
    # The first row of Home and its chip, which Crumpet Fetch names in one word
    # (`essentials::rows`): it stood in English in every language.
    "Essentials",
    # A maker's own torrent's badge in the Torrents list.
    "Official · {}",
    # ProtonDB's tiers, as its pages write them (see `meta::protondb::tier_label`).
    "Platinum", "Gold", "Silver", "Bronze", "Borked", "ProtonDB: {}",
    # Under the two figures beside an app's main button, and where a log was saved.
    "reviews on {}", "stars on {}", "votes on {}", "installs a month", "downloads", "recommend it",
    "sharing it", "downloading it", "Saved to {}", "Made for this system",
    # The steps of a new image of the whole system, two of them in one word (Crumpet
    # Fetch's `os::image_steps`).
    "Downloading", "Unpacking",
    # Under the figures in a TV's home preview (see preview.rs).
    "played", "since last played", "installed", "price", "installed size",
    # One of the things that take room, in Settings.
    "Crumpet Market's cache",
    # How many players a game's "runs on Linux" answer rests on.
    "{} players reported on it at ProtonDB.",
    # How another source of an app differs, and what an app costs where nothing does.
    "reviewed", "sandboxed", "Free", "newer version ({})", "older version ({})", "Checksum (SHA-256)",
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
    # A word on a tile for an app its source calls deprecated.
    "Deprecated",
    "today", "yesterday",
    # The answers to whether to share what one downloads (see torrents.rs).
    "Don't share", "Share",
    # How bad a known vulnerability is, as its advisory says (see borrowed.rs).
    "critical", "high", "moderate", "low",
    # What kind of match found a search's result, in a word on its card.
    "Name", "Developer", "Tag", "Description", "Family", "Source",
    # Texts the gathering below passes over: a one-letter word, a semicolon, a line
    # that starts like a command, one word in the core.
    "C library", "Interface", "of recent versions", "Show it in your downloads folder; unpack and run it from there",
    # An achievement earned before its store noted when.
    "Earned",
    # Kinds of what comes with a GOG game.
    "Music", "Manual", "Wallpapers", "Artwork", "Guide", "Video", "Avatars", "Add-ons",
]
# Counts the code makes without naming both forms where it does (`plural(n, "app")`,
# and how long ago a date was, in the core). The rest are found by `counted(` and
# `trn(` in the Rust code.
COUNTED = [
    ("{n} app", "{n} apps"), ("{n} update", "{n} updates"),
    ("{n} day ago", "{n} days ago"), ("{n} week ago", "{n} weeks ago"), ("{n} month ago", "{n} months ago"), ("{n} year ago", "{n} years ago"),
]
# What the gathering takes for words, and nobody is shown: how a line of pacman's own
# output starts, which Crumpet Fetch looks for, and what a test in the middle of
# its `window.rs` writes in a file.
NOT_FOR_PEOPLE = {":: unable to satisfy"} | {"signed in", "someone else"}
# Parts of the app whose text nobody is shown: they talk to the system, not the person.
NOT_SHOWN = {"main.rs", "askpass.rs", "instance.rs", "i18n.rs"}


def inside(crate):
    """Every Rust file of a crate, wherever Cargo has it."""
    return glob.glob(os.path.join(folder(crate), "src/**/*.rs"), recursive=True)


def rust_strings():
    """Text the engine and the store put on screen from Rust."""
    app = os.path.join(APP, "src")
    paths = []
    for crate in FETCH:
        paths += sorted(inside(crate))
    paths += sorted(os.path.join(app, name) for name in os.listdir(app) if name.endswith(".rs") and name not in NOT_SHOWN)
    # recipe.rs speaks to whoever writes a recipe, at a terminal; categories/map.rs
    # holds other stores' names for kinds of app, and handheld.rs makers' names for
    # their machines: compared and never shown. retro/systems.rs holds the names of old
    # consoles, and of the folders they are kept in: the same in every language.
    passed_over = ("demo.rs", "i18n.rs", "tests.rs", "recipe.rs", "handheld.rs", os.path.join("categories", "map.rs"), os.path.join("retro", "systems.rs"))
    found = words.rust_strings(
        [path for path in paths if not path.endswith(passed_over)],
        one_word=lambda path: os.path.dirname(path) == app or path.endswith(("lib.rs", "os.rs", "categories.rs")),
    )
    return [text for text in found if text not in NOT_FOR_PEOPLE]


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
    )
