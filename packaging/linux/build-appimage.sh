#!/bin/sh
# Wrap the built program in an AppImage: one file that runs on any recent Linux.
#   build-appimage.sh <path to crumpet-market> <path to appimagetool> <output file> [runtime]
#
# With a runtime (AppImage's type2-runtime), that is the one put at the head of the
# AppImage; without, appimagetool downloads whichever is newest as it builds.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
binary=$1
tool=$2
out=$3
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
app="$dir/CrumpetMarket.AppDir"
mkdir -p "$app/usr/bin" "$app/usr/share/applications" "$app/usr/share/icons/hicolor/512x512/apps"
cp "$binary" "$app/usr/bin/crumpet-market"
chmod 755 "$app/usr/bin/crumpet-market"
# The sign-in window, when it was built: crumpet-market looks for it beside itself.
if [ -f "$(dirname "$binary")/crumpet-fetch-signin" ]; then
  cp "$(dirname "$binary")/crumpet-fetch-signin" "$app/usr/bin/crumpet-fetch-signin"
  chmod 755 "$app/usr/bin/crumpet-fetch-signin"
fi
# Crumpet Market's licence, and the notices owed to what it is built from where a release
# made them (scripts/notices.py), where a system keeps such things.
mkdir -p "$app/usr/share/doc/crumpet-market"
cp "$here/../../LICENSE" "$app/usr/share/doc/crumpet-market/"
if [ -f "$here/../../THIRD-PARTY-NOTICES.md" ]; then
  cp "$here/../../THIRD-PARTY-NOTICES.md" "$app/usr/share/doc/crumpet-market/"
fi
# What app centres read of it (KDE Discover, GNOME Software), where a system keeps it.
mkdir -p "$app/usr/share/metainfo"
cp "$here/io.github.oncrumpet.market.metainfo.xml" "$app/usr/share/metainfo/io.github.oncrumpet.market.metainfo.xml"
cp "$here/io.github.oncrumpet.market.desktop" "$app/io.github.oncrumpet.market.desktop"
cp "$here/io.github.oncrumpet.market.desktop" "$app/usr/share/applications/io.github.oncrumpet.market.desktop"
cp "$here/../crumpet-market.png" "$app/io.github.oncrumpet.market.png"
cp "$here/../crumpet-market.png" "$app/usr/share/icons/hicolor/512x512/apps/io.github.oncrumpet.market.png"
ln -s io.github.oncrumpet.market.png "$app/.DirIcon"
cat > "$app/AppRun" <<'RUN'
#!/bin/sh
exec "$(dirname "$(readlink -f "$0")")/usr/bin/crumpet-market" "$@"
RUN
chmod 755 "$app/AppRun"
# The tool is itself an AppImage; unpacking it first works where FUSE is missing.
if [ -n "${4:-}" ]; then
  ARCH=x86_64 "$tool" --appimage-extract-and-run --no-appstream --runtime-file "$4" "$app" "$out"
else
  ARCH=x86_64 "$tool" --appimage-extract-and-run --no-appstream "$app" "$out"
fi
chmod 755 "$out"
