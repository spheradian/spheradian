#!/usr/bin/env bash
# Installs a Spheradian package on this system, opens the desktop with a terminal in it, and
# removes the package. Needs root and a Debian or Ubuntu that may be changed, such as a container:
#   scripts/test-deb.sh path/to/spheradian.deb
set -euo pipefail

package="$(realpath "$1")"
log="$(mktemp)"
export DEBIAN_FRONTEND=noninteractive

# First only the package, so a library that it forgot to ask for is missing below.
apt-get update -q
apt-get install -y -q --no-install-recommends "$package"
apt-get install -y -q --no-install-recommends foot xvfb xdotool xauth procps desktop-file-utils
desktop-file-validate /usr/share/applications/spheradian.desktop

runtime="$(mktemp -d)"
chmod 700 "$runtime"
export XDG_RUNTIME_DIR="$runtime"
unset WAYLAND_DISPLAY

Xvfb :99 -screen 0 1400x900x24 >/dev/null 2>&1 &
screen=$!
trap 'kill "$screen" 2>/dev/null || true' EXIT
export DISPLAY=:99
for _ in $(seq 50); do
  xdotool getmouselocation >/dev/null 2>&1 && break
  sleep 0.2
done

spheradian --spawn=foot >"$log" 2>&1 &
desktop=$!

fail() {
  echo "$1" >&2
  cat "$log" >&2
  exit 1
}

shows_window() {
  xdotool search --onlyvisible --name '^Spheradian$' >/dev/null 2>&1
}
for _ in $(seq 100); do
  kill -0 "$desktop" 2>/dev/null || fail "The desktop ended early."
  shows_window && break
  sleep 0.2
done
shows_window || fail "The window of the desktop did not open."
# The terminal ends by itself if the desktop does not answer it.
sleep 3
kill -0 "$desktop" 2>/dev/null || fail "The desktop ended early."
pgrep -x foot >/dev/null || fail "The terminal is not running."
kill "$desktop"

apt-get remove -y -q spheradian
[[ ! -e /usr/bin/spheradian ]] || fail "The program is still there after its removal."
echo "The package installs, opens the desktop with a terminal, and can be removed."
