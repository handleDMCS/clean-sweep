#!/bin/bash
# Installs Clean Sweep on Linux for the current user, or updates it to this source. Needs Rust, no root.
#
#   install.sh                           asks about starting at sign-in
#   install.sh --start-at-sign-in yes|no answers that up front
#   install.sh --uninstall               removes Clean Sweep (your list is kept)
#
# Without a terminal it asks nothing and leaves the start at sign-in as it is.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

bin="${CARGO_HOME:-$HOME/.cargo}/bin"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
autostart="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/clean-sweep.desktop"
menu="$share/applications/clean-sweep.desktop"
icon="$share/icons/hicolor/scalable/apps/clean-sweep.svg"

start_at_sign_in=
case "${1:-}" in
    "") ;;
    --start-at-sign-in)
        start_at_sign_in="${2:-}"
        [[ $start_at_sign_in = yes || $start_at_sign_in = no ]] || { echo "say yes or no after --start-at-sign-in" >&2; exit 2; } ;;
    --uninstall) ;;
    *) sed -n '2,8s/^# \{0,1\}//p' "$0"; exit 2 ;;
esac

# Only the installed copy, matched by its full path. Not in the middle of a clean.
stop_installed() {
    local lock="${CLEAN_SWEEP_HOME:-${XDG_CONFIG_HOME:-$HOME/.config}/clean-sweep}/wipe.lock"
    if [ -e "$lock" ] && ! flock -n "$lock" true; then
        echo "Clean Sweep is cleaning right now. Try again when it is done." >&2
        exit 1
    fi
    local pid
    for pid in $(pgrep -u "$UID" -x clean-sweep || true); do
        case "$(readlink "/proc/$pid/exe" || true)" in
            "$bin/clean-sweep" | "$bin/clean-sweep (deleted)") kill "$pid" ;;
        esac
    done
}

if [ "${1:-}" = --uninstall ]; then
    stop_installed
    rm -f "$bin/clean-sweep" "$bin/sweep" "$bin/wiz" "$menu" "$icon" "$autostart"
    cargo uninstall --quiet clean-sweep wiz 2>/dev/null || true
    echo "Removed. Your list is still in ${XDG_CONFIG_HOME:-$HOME/.config}/clean-sweep."
    exit
fi

trap 'echo; echo "Clean Sweep was NOT installed. The messages above say why." >&2' ERR

echo "[1/3] Building"
cargo build --release --locked --workspace

echo "[2/3] Installing clean-sweep, sweep and wiz into $bin"
stop_installed
cargo install --path crates/clean-sweep --locked --force --quiet
cargo install --path crates/wiz --locked --force --quiet

echo "[3/3] Adding Clean Sweep to the menu, in $share"
install -Dm644 linux/clean-sweep.svg "$icon"
mkdir -p "$share/applications"
sed "s|@BIN@|$bin|" linux/clean-sweep.desktop > "$menu"

if [ -z "$start_at_sign_in" ] && [ -t 0 ] && [ ! -e "$autostart" ]; then
    read -rp "Show the tray icon each time you sign in? It turns red when there is much to clean. [y/N] " answer
    [[ $answer = [yY]* ]] && start_at_sign_in=yes
fi
case "$start_at_sign_in" in
    yes)
        mkdir -p "$(dirname "$autostart")"
        printf '[Desktop Entry]\nType=Application\nName=Clean Sweep\nIcon=clean-sweep\nExec="%s" --tray\n' "$bin/clean-sweep" > "$autostart" ;;
    no) rm -f "$autostart" ;;
esac

# Beside the terminal, not in it: it goes on when that is closed.
systemd-run --user --collect --quiet --slice=app.slice "$bin/clean-sweep" --tray 2>/dev/null ||
    setsid --fork "$bin/clean-sweep" --tray </dev/null >/dev/null 2>&1

echo "Done. The broom is in the tray. A click on it opens the list, which AGENTS.md says how to fill."
case ":$PATH:" in *":$bin:"*) ;; *) echo "Open a new terminal to use the commands: $bin was not in its PATH yet." ;; esac
