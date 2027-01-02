#!/usr/bin/env python3
"""The checks a change needs while it is being worked on: minutes where all of them take long.

    python3 scripts/quick.py            what goes with the files changed since main
    python3 scripts/quick.py --list     only say what that is
    python3 scripts/quick.py tv sales   and these parts of crates/app/tests/ui as well

Not in place of the full check in CLAUDE.md, which comes once, after the last edit: a change
can break a part of the store that nobody would think of beside it.
"""
import argparse
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TESTS = os.path.join(ROOT, "crates/app/tests")
# Which parts of tests/ui go with a file of src/ or ui/ that has no part of its own name.
# A line that names a part which is gone is an error, so that this stays true.
ALSO = {
    "activity": "library updates", "added": "web_apps library", "app-safety": "details", "askpass": "first",
    "borrowed": "plugin_pages details", "browsers": "dropdowns web_apps", "cards": "discover search",
    "categories": "discover", "compare": "details", "dropdown": "dropdowns", "epic": "accounts shelf",
    "extras": "details", "focus": "keyboard remote", "gate": "family questions", "giveaways": "discover",
    "home-tabs": "discover", "information": "details plugin_pages", "installing": "details flatpak fuse first",
    "listen-tv": "listen tv", "lists": "discover search library sideways", "models": "details", "needs": "first",
    "not-yet": "plugins", "one": "switching", "overlays": "dialogs questions", "pages": "discover remote keyboard",
    "pictures": "discover details", "plugin-looks": "plugins plugin_pages", "plugin-settings": "plugin_pages",
    "preview": "details sideways", "protons": "details settings", "recipes": "details", "room": "listen music",
    "safety": "details", "same": "switching search", "settings-page": "settings dropdowns",
    "settings-words": "settings", "state": "settings library", "steam-key": "accounts", "system": "device",
    "system-changes": "device", "torrents": "search details", "translating": "reviews", "tv": "tv_remote remote",
    "tv-banners": "tv sales", "tv-listen": "listen", "tv-shelf": "shelf", "video": "sideways details",
    "widgets": "layouts keyboard spoken",
}
# What all of the store stands on, and what is asked where no other part is known: the pages
# that are opened most.
WIDELY = "discover details library search settings"
# A change that is seen: nothing off the edge, everything reachable and named for a screen reader.
SEEN = "layouts spoken"


def parts():
    return {name[:-3] for name in os.listdir(os.path.join(TESTS, "ui")) if name.endswith(".rs")} - {"main"}


def chosen(changed, known):
    """For these files: the parts of tests/ui, the other test programs, whether the tests
    inside the app's own code are wanted, other checks, and the files that none of it is for."""
    ui, programs, inside, others, passed_over = set(), set(), False, set(), []
    for path in changed:
        found = re.fullmatch(r"crates/app/(src|ui|tests/ui|tests)/(.+)\.(rs|slint)", path)
        beside = re.sub(r"(_test)?\.py$", "_test.py", path)
        if not found:
            if path.startswith("crates/app/i18n/"):
                programs |= {"languages", "cjk_font", "german"}
            elif path == "crates/app/tests/tv-owed.txt":
                programs.add("parity")
            elif path.startswith("crates/app/ui/fonts/"):
                programs |= {"cjk_font", "languages"}
            elif path.startswith(("crates/app/ui/", "crates/app/art/")):
                ui |= set(SEEN.split())
            elif re.fullmatch(r"(crates/app/)?(Cargo\.(toml|lock)|build\.rs)", path):
                ui |= set(WIDELY.split())
                inside = True
            elif path.startswith("crates/signin/"):
                others.add("cargo test -p crumpet-market-signin --locked")
            elif path.startswith("site/signin/"):
                others.add("node site/signin/check.mjs")
            elif path.endswith(".py") and os.path.exists(os.path.join(ROOT, beside)):
                others.add(f"{sys.executable} {beside}")
            elif path == ".github/workflows/ci.yml":
                others.add(f"{sys.executable} scripts/join_test.py")
            elif not path.endswith(".md"):
                passed_over.append(path)
            continue
        where, name = found[1], found[2]
        if where == "tests":
            programs.add(name.split("/")[0])
            continue
        if where == "tests/ui":
            ui |= known if name == "main" else {name}
            continue
        name = name.split("/")[0]
        mine = {name.replace("-", "_")} & known | set(ALSO.get(name.replace("_", "-"), "").split())
        ui |= mine or set(WIDELY.split())
        if where == "ui":
            ui |= set(SEEN.split())
            programs |= {"parity", "contrast", "glyphs"}
        else:
            inside = True
    return sorted(ui & known), sorted(programs), inside, sorted(others), passed_over


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout


def changes():
    """Every file that differs from where this branch left main, committed or not."""
    began = git("merge-base", "HEAD", "origin/main").strip()
    new = git("ls-files", "--others", "--exclude-standard", "-z")
    return sorted({path for path in (git("diff", "--name-only", "-z", began) + new).split("\0") if path})


def main():
    asked = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument("--list", action="store_true", help="say what would be run, and run nothing")
    asked.add_argument("parts", nargs="*", help="parts of crates/app/tests/ui to run as well")
    asked = asked.parse_args()
    known = parts()
    if unknown := set(asked.parts) - known:
        sys.exit(f"No such part of crates/app/tests/ui: {', '.join(sorted(unknown))}")
    ui, programs, inside, others, passed_over = chosen(changes(), known)
    ui = sorted({*ui, *asked.parts})
    # (One that the change took away cannot be run.)
    programs = [name for name in programs if os.path.exists(os.path.join(TESTS, f"{name}.rs"))]
    steps = [
        ["cargo", "fmt", "--all", "--", "--check"],
        [sys.executable, "scripts/i18n.py", "--check"],
        [sys.executable, "scripts/changelog.py", "--check"],
    ]
    steps += [check.split(" ") for check in others]
    test = ["cargo", "test", "-p", "crumpet-market", "--locked"]
    if ui:
        # (Before the tests inside: making those takes as long again.)
        steps.append([*test, "--test", "ui", "--", *(f"{part}::" for part in ui)])
    if programs:
        steps.append([*test, *(word for name in programs for word in ("--test", name))])
    if inside:
        steps.append([*test, "--lib"])
    if passed_over:
        print("No check here is for these: " + ", ".join(passed_over), flush=True)
    for step in steps:
        print("+ " + " ".join(step), flush=True)
        if not asked.list and subprocess.run(step, cwd=ROOT).returncode:
            sys.exit("Stopped at the first that failed.")
    if not asked.list:
        print("These pass" + (", but see above what they are not for" if passed_over else "") + ". The full check (CLAUDE.md) comes once, after the last edit.")


if __name__ == "__main__":
    main()
