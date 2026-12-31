#!/bin/sh
# Check that a screen reader can see Crumpet Market: run the real app on a private session bus
# with the accessibility bus beside it, as Orca would find it, and look for a button
# by the name a screen reader reads out. A second one runs beside it in the TV layout,
# where the focus stays with the page and only the remote's highlight moves: what the
# highlight is on must be told as the thing with the focus, before a move and after.
#
#   scripts/screen-reader.sh                 (after cargo build -p crumpet-market)
#
# Needs xvfb-run, dbus-run-session, at-spi2-core and Python with GObject's Atspi
# (Debian and Ubuntu: at-spi2-core python3-gi gir1.2-atspi-2.0). Nothing of the
# person's own is touched: the app runs in a throw-away home, in demo mode.
# PYTHON=path names the Python that has them, where it is not the first on the PATH.
# CRUMPET_MARKET=path/to/crumpet-market checks another build (default: target/debug/crumpet-market).
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
store=${CRUMPET_MARKET:-$root/target/debug/crumpet-market}

if [ "${1:-}" != "--inside" ]; then
    [ -x "$store" ] || { echo "No program at $store: run 'cargo build -p crumpet-market' first." >&2; exit 1; }
    # What the check finds is said on 3; the programs' own chatter is left out.
    status=0
    timeout 120 dbus-run-session -- "$0" --inside 3>&1 >"${LOG:-/dev/null}" 2>&1 </dev/null || status=$?
    exit $status
fi

# Where the system keeps the accessibility bus's programs differs between systems.
for folder in /usr/libexec /usr/lib /usr/lib/at-spi2-core /usr/libexec/at-spi2-core; do
    [ -x "$folder/at-spi-bus-launcher" ] && launcher=$folder/at-spi-bus-launcher
    [ -x "$folder/at-spi2-registryd" ] && registry=$folder/at-spi2-registryd
done
[ -n "${launcher:-}" ] && [ -n "${registry:-}" ] || { echo "at-spi2-core is not installed." >&3; exit 1; }

home=${KEEP_HOME:-$(mktemp -d)}
# A runtime folder of its own: the accessibility bus puts its socket in
# $XDG_RUNTIME_DIR/at-spi, and started in the person's own it took the place of the
# socket their desktop's screen reader was using, until they next signed in.
XDG_RUNTIME_DIR=$home/run
export XDG_RUNTIME_DIR
mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
"$launcher" --launch-immediately >/dev/null 2>&1 &
started=$!
sleep 1
# What a screen reader does when it starts: say that one is listening, so that apps
# show what they hold. Waited for: an app started before it is said is never seen.
dbus-send --session --print-reply --dest=org.a11y.Bus /org/a11y/bus org.freedesktop.DBus.Properties.Set \
    string:org.a11y.Status string:IsEnabled variant:boolean:true >/dev/null
AT_SPI_BUS_ADDRESS=$(dbus-send --session --print-reply=literal --dest=org.a11y.Bus /org/a11y/bus \
    org.a11y.Bus.GetAddress | tr -d ' ')
export AT_SPI_BUS_ADDRESS
# Started by hand: the bus would ask systemd for it, and there is none on this bus.
"$registry" >/dev/null 2>&1 &
started="$started $!"
sleep 1
# Each on a display of its own, so that each has the keyboard, and in a home of its own.
for layout in desktop tv; do
    mkdir -p "$home/$layout"
    echo '{"settings":{"welcomed":true}}' > "$home/$layout/state.json"
    [ $layout = tv ] && display=160 || display=99
    env -u WAYLAND_DISPLAY HOME="$home/$layout" XDG_CONFIG_HOME="$home/$layout/.config" \
        XDG_CACHE_HOME="$home/$layout/.cache" SLINT_BACKEND=winit-software \
        timeout 90 xvfb-run -a -n $display "$store" --state "$home/$layout/state.json" --demo --ui $layout \
        >"$home/$layout/crumpet-market.log" 2>&1 &
    started="$started $!"
done

status=1
# The window takes some seconds to come up, more on a busy machine.
sleep 12
for _ in 1 2 3; do
    if timeout 20 "${PYTHON:-python3}" -I - <<'PY' >&3 2>/dev/null
import sys, time, gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

def nodes(node, depth=0):
    if depth > 40:
        return
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child is not None:
            yield from nodes(child, depth + 1)

def told(app):
    """What has the focus: its kind and its name."""
    for node in nodes(app):
        node.clear_cache_single()
        if node.get_state_set().contains(Atspi.StateType.FOCUSED):
            return node.get_role_name(), node.get_name()
    return "nothing", ""

def tab(app, name):
    return next((n for n in nodes(app) if n.get_role_name() == "page tab" and n.get_name() == name), None)

def tv_is_told(app):
    """The highlight on the TV's Home, then moved to another page by pressing its name."""
    before = told(app)
    print(f"On a TV it is told of the {before[0]} “{before[1]}”", end="")
    tab(app, "Settings").do_action(0)
    for _ in range(20):
        time.sleep(0.25)
        after = told(app)
        if after != before:
            break
    print(f", and after a move of the {after[0]} “{after[1]}”.")
    return "button" in before[0] and before[1] != "" and after != before and after[0] != "frame" and after[1] != ""

desk = Atspi.get_desktop(0)
found = {}
for i in range(desk.get_child_count()):
    app = desk.get_child_at_index(i)
    if app is None or "crumpet" not in (app.get_name() or "").lower():
        continue
    if tab(app, "Home") is not None:
        found["tv"] = tv_is_told(app)
        continue
    buttons = [n.get_name() for n in nodes(app) if "button" in n.get_role_name() and n.get_name()]
    print(f"Crumpet Market shows a screen reader {len(list(nodes(app)))} things, {len(buttons)} of them buttons.")
    # A demo game's card, which opens its page, read out by the game's name: the first of
    # those given away. (The rows under that banner are below the window, and not drawn yet.)
    # Where no game is offered, as on an ARM computer, there is no banner: the first app's.
    found["desk"] = "Ferry Nights" in buttons or "Tidewave" in buttons
sys.exit(0 if found.get("desk") and found.get("tv") else 1)
PY
    then
        status=0
        break
    fi
    sleep 5
done
kill $started 2>/dev/null || true
# And what the bus started for the app (the desktop's portals), which would
# otherwise outlive it: everything that was given this bus's address.
for environ in /proc/[0-9]*/environ; do
    # By the bus's socket alone: what the bus starts is given its address without the rest.
    if tr '\0' '\n' < "$environ" 2>/dev/null | grep -qF "DBUS_SESSION_BUS_ADDRESS=${DBUS_SESSION_BUS_ADDRESS%%,*}"; then
        pid=${environ#/proc/}; pid=${pid%/environ}
        [ "$pid" != $$ ] && kill "$pid" 2>/dev/null || true
    fi
done
rm -rf "$home"
[ $status -eq 0 ] || echo "A screen reader could not find Crumpet Market's buttons, or was not told of the TV's highlight." >&3
exit $status
