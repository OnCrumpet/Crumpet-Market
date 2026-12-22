#!/bin/sh
# Wrap the built program in an AppImage: one file that runs on any recent Linux.
# For the processor of the machine it runs on (x86_64 or aarch64).
#   build-appimage.sh <path to crumpet-market> <path to appimagetool> <output file> [runtime]
#
# With a runtime (AppImage's type2-runtime), that is the one put at the head of the
# AppImage; without, appimagetool downloads whichever is newest as it builds.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
binary=$1
tool=$2
out=$3
# What this processor is called by AppImage, by ldconfig, and in the names of the
# loaders of glibc and of musl.
arch=$(uname -m)
case "$arch" in
  x86_64) listed=x86-64; glibc=/lib64/ld-linux-x86-64.so.2 ;;
  aarch64) listed=AArch64; glibc=/lib/ld-linux-aarch64.so.1 ;;
  *) echo "no AppImage is made for $arch" >&2; exit 1 ;;
esac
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
# The keyboard library for X11 windows, which a desktop without it (Debian's and
# Arch's XFCE) does not have: without it the window never opened. Kept apart, used
# only where the system has none of its own (see AppRun), with the one it needs.
# libxkbcommon itself goes with it, and the two are used as a pair: this x11 part
# beside the system's own, much newer libxkbcommon (1.13 on Arch) crashed at start.
mkdir -p "$app/usr/lib/fallback"
for lib in libxkbcommon-x11.so.0 libxkbcommon.so.0 libxcb-xkb.so.1; do
  found=$(ldconfig -p 2>/dev/null | awk -v lib="$lib" -v listed="$listed" '$1 == lib && index($0, listed) { print $NF; exit }')
  if [ -n "$found" ]; then
    cp -L "$found" "$app/usr/lib/fallback/$lib"
  else
    echo "warning: $lib not found on this machine; the AppImage goes without it" >&2
  fi
done
printf '#!/bin/sh\narch=%s\nglibc=%s\n' "$arch" "$glibc" > "$app/AppRun"
cat >> "$app/AppRun" <<'RUN'
here="$(dirname "$(readlink -f "$0")")"
# The bundled keyboard library for X11, only where the system has none: its own is
# always preferred. [Tried with a stand-in ldconfig, not on a real XFCE.]
if ! { ldconfig -p 2>/dev/null || /sbin/ldconfig -p 2>/dev/null; } | grep -q 'libxkbcommon-x11\.so\.0'; then
  LD_LIBRARY_PATH="$here/usr/lib/fallback${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
  export LD_LIBRARY_PATH
fi
# Built against glibc: on a musl system (Alpine, postmarketOS) the program cannot
# start, and the shell said only "not found". Said plainly instead, with where the
# build for it is. [Tried by hand on postmarketOS's loader names, not with this file.]
if [ -e "/lib/ld-musl-$arch.so.1" ] && [ ! -e "$glibc" ]; then
  said="This Crumpet Market is for Linux with glibc. On Alpine or postmarketOS, use the file ending in x86_64-unknown-linux-musl.tar.gz from the same release."
  # Only x86_64 has a musl build so far (release.yml says why).
  [ "$arch" = x86_64 ] || said="This Crumpet Market is for Linux with glibc. There is none for Alpine or postmarketOS on this processor yet."
  echo "$said" >&2
  command -v notify-send >/dev/null 2>&1 && notify-send "Crumpet Market" "$said"
  exit 1
fi
exec "$here/usr/bin/crumpet-market" "$@"
RUN
chmod 755 "$app/AppRun"
# The tool is itself an AppImage; unpacking it first works where FUSE is missing.
if [ -n "${4:-}" ]; then
  ARCH=$arch "$tool" --appimage-extract-and-run --no-appstream --runtime-file "$4" "$app" "$out"
else
  ARCH=$arch "$tool" --appimage-extract-and-run --no-appstream "$app" "$out"
fi
chmod 755 "$out"
