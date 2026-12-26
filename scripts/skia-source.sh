#!/bin/sh
# Get the source of Skia, which Crumpet Market draws with, for the one processor nobody publishes it
# ready-built for: 32-bit ARM on Android (docs/ANDROID.md).
#
#     scripts/skia-source.sh <folder>      then build with SKIA_SOURCE_DIR=<its full path>
#
# `skia-bindings` can fetch it by itself, but by a tag, which can be moved, and with a
# ready-made `gn` that nothing is compared with. Here Skia is taken at one commit and the
# libraries it names at theirs, so that this package is made from the same source every
# time (git holds each to its own checksum), and `gn` and `ninja` are the system's packages.
set -eu

# The version of `skia-bindings` this is the source for, the tag it names in its Cargo.toml
# ([package.metadata]), and the commit that tag was on. All three change together:
#     git ls-remote https://github.com/rust-skia/skia refs/tags/<tag>
FOR=0.157.0
TAG=m157.2
COMMIT=6a8fe80eadfac737c12e64229a1b9530bc78f3d1

folder=${1:?where to put it}
root=$(cd "$(dirname "$0")/.." && pwd)
built=$(sed -n '/^name = "skia-bindings"$/{n;s/^version = "\(.*\)"$/\1/p;}' "$root/Cargo.lock")
if [ "$built" != "$FOR" ]; then
    echo "Cargo.lock has skia-bindings $built, and this fetches Skia $TAG, for $FOR: change both here" >&2
    exit 1
fi

git init -q "$folder"
cd "$folder"
git fetch -q --depth 1 https://github.com/rust-skia/skia "$COMMIT"
git checkout -q --detach FETCH_HEAD
# Skia's own list of libraries and its own way of getting them, without the last step of
# that script, which downloads `gn`.
python3 -c '
import runpy
runpy.run_path("tools/git-sync-deps")["git_sync_deps"]("DEPS", [], True, True)
'
echo "Skia $TAG is in $(pwd)"
