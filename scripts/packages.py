#!/usr/bin/env python3
"""The files winget, Scoop and the AUR want for one release, filled in from it.

    python3 scripts/packages.py v0.10.5 out/                      its SHA256SUMS, from GitHub
    python3 scripts/packages.py v0.10.5 out/ --sums SHA256SUMS    one at hand

packaging/winget, packaging/scoop and packaging/aur hold them with @VERSION@, @DATE@ and
@SHA256:<end of a file's name>@ where a release's own go. Written out are
    out/winget/manifests/o/OnCrumpet/CrumpetMarket/<version>/   for microsoft/winget-pkgs
    out/scoop/                                                  the bucket's repository
    out/aur/                                                    the AUR's, but for .SRCINFO,
                                                                which only makepkg writes
docs/PACKAGES.md says what is done with each. The release does this too, and keeps the
result with its run.
"""
import argparse
import datetime
import os
import re
import shutil
import sys
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PACKAGING = os.path.join(ROOT, "packaging")
RELEASES = "https://github.com/OnCrumpet/Crumpet-Market/releases/download"


def filled(text, version, date, sums):
    """`text` with this release's version, date and checksums in their places."""
    def checksum(found):
        name = f"crumpet-market-v{version}-{found.group(1)}"
        if name not in sums:
            sys.exit(f"SHA256SUMS has no {name}")
        return sums[name]

    text = text.replace("@VERSION@", version).replace("@DATE@", date)
    text = re.sub(r"@SHA256:([^@]+)@", checksum, text)
    return text


def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("version")
    ask.add_argument("out")
    ask.add_argument("--sums", help="a SHA256SUMS at hand, instead of the release's")
    ask.add_argument("--date", default=datetime.date.today().isoformat(), help="the day it was released (today)")
    given = ask.parse_args()
    version = given.version.removeprefix("v")
    # None of the three takes a pre-release for its ordinary package.
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        sys.exit(f"not a released version: {given.version}")
    if given.sums:
        lines = open(given.sums, encoding="utf-8").read()
    else:
        with urllib.request.urlopen(f"{RELEASES}/v{version}/SHA256SUMS") as answer:
            lines = answer.read().decode()
    sums = {name.lstrip("*"): value for value, name in (line.split() for line in lines.splitlines() if line)}

    places = {
        "winget": os.path.join("winget", "manifests", "o", "OnCrumpet", "CrumpetMarket", version),
        "scoop": "scoop",
        "aur": "aur",
    }
    for kind, place in places.items():
        target = os.path.join(given.out, place)
        shutil.rmtree(target, ignore_errors=True)
        shutil.copytree(os.path.join(PACKAGING, kind), target)
        for folder, _, names in os.walk(target):
            for name in names:
                path = os.path.join(folder, name)
                with open(path, encoding="utf-8") as file:
                    text = file.read()
                with open(path, "w", encoding="utf-8", newline="\n") as file:
                    file.write(filled(text, version, given.date, sums))
        print(target)


if __name__ == "__main__":
    main()
