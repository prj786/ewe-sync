#!/usr/bin/env bash
# Launch ewe Sync (the Tauri build or the libewe one) inside a headless cage
# compositor and screenshot it with grim — nothing appears on the real screen —
# and print the PSS of the app and its helpers. docs/SYNC-LIBEWE.md, "Shots".
#
#   scripts/shot.sh <binary> <theme-dir> <out.png> [app args…]
#
# ewe Sync's folder runner pushes and pulls by itself, so a shot is sealed off
# from the person's account, whatever the binary does:
#   - HOME and every XDG dir are a fresh folder (SHOT_HOME to reuse one):
#     no ewe.conf, no cloud.json, no keyring, no sync state of the person's
#   - XDG_RUNTIME_DIR is a fresh folder and the session bus a private one
#     (dbus-run-session): no keyring daemon, no shell IPC, no single instance
#     reaching the live desktop
#   - PATH starts with stubs that only log their arguments: qs (the bar's
#     IPC), notify-send, nextcloudcmd, rclone, secret-tool, xdg-open
#     ($SHOT_HOME/stub.log); EWE_REPO points at a tool folder with no tools
#     unless SHOT_TOOLS names one, so the ewe tools come from /usr/bin and read
#     the empty home (signed out)
# <theme-dir> holds quickshell/theme-tokens.json (ewe/bin/ewe-theme build
# --conf /nonexistent --scheme ewe-dark --json <dir>/quickshell/theme-tokens.json
# --css /dev/null); it is copied into the throwaway config.
# SHOT_WAIT (s, default 1.5) lets the window settle; SHOT_TRACE=1 keeps the
# app's EWE_SYNC_TRACE marks in <out>.log.
set -euo pipefail
bin=$(readlink -f "$1"); theme=$2; out=$3; shift 3
[ -x "$bin" ] || { echo "no binary $bin" >&2; exit 1; }
rt=$(mktemp -d "/run/user/$(id -u)/sync-shot.XXXXXX")
chmod 700 "$rt"
own_home=
if [ -z "${SHOT_HOME:-}" ]; then own_home=1; fi
home=${SHOT_HOME:-$(mktemp -d "${TMPDIR:-/tmp}/sync-shot-home.XXXXXX")}
mkdir -p "$home"
cleanup() {
  for m in "$rt/doc" "$rt/gvfs"; do fusermount3 -uz "$m" 2>/dev/null || true; done
  rm -rf "$rt" 2>/dev/null || true
  if [ -n "$own_home" ]; then rm -rf "$home" 2>/dev/null || true; fi
}
trap cleanup EXIT
mkdir -p "$home/.config/quickshell" "$home/.local/share" "$home/.local/state" "$home/.cache" "$home/stubs" "$home/no-tools/bin"
cp "$theme/quickshell/theme-tokens.json" "$home/.config/quickshell/theme-tokens.json"
for s in qs notify-send nextcloudcmd rclone secret-tool xdg-open ewe-browser ewe-safe ewe-safe-app; do
  printf '#!/bin/sh\necho "%s $*" >> "%s/stub.log"\nexit 0\n' "$s" "$home" > "$home/stubs/$s"
  chmod +x "$home/stubs/$s"
done

env -i HOME="$home" PATH="$home/stubs:/usr/bin" XDG_RUNTIME_DIR="$rt" \
  XDG_CONFIG_HOME="$home/.config" XDG_DATA_HOME="$home/.local/share" XDG_STATE_HOME="$home/.local/state" \
  XDG_CACHE_HOME="$home/.cache" EWE_REPO="${SHOT_TOOLS:-$home/no-tools}" \
  WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 LANG="${LANG:-C.UTF-8}" \
  ${ICED_BACKEND:+ICED_BACKEND="$ICED_BACKEND"} ${SHOT_TRACE:+EWE_SYNC_TRACE=1} \
  SHOT_WAIT="${SHOT_WAIT:-1.5}" OUT="$out" \
  dbus-run-session -- cage -- bash -c '
    "$0" "$@" > "$OUT.log" 2>&1 &
    app=$!
    sleep "$SHOT_WAIT"
    grim "$OUT" && echo "shot: $OUT"
    descendants() { for c in $(pgrep -P "$1"); do echo "$c"; descendants "$c"; done; }
    total_rss=0; total_pss=0
    for p in $app $(descendants $app); do
      [ -r /proc/$p/smaps_rollup ] || continue
      name=$(tr "\0" " " < /proc/$p/cmdline | cut -c1-60)
      rss=$(awk "/^Rss:/ {print \$2}" /proc/$p/smaps_rollup)
      pss=$(awk "/^Pss:/ {print \$2}" /proc/$p/smaps_rollup)
      total_rss=$((total_rss + rss)); total_pss=$((total_pss + pss))
      printf "  pid %-7s rss %-9s pss %-9s %s\n" "$p" "$rss" "$pss" "$name"
    done
    printf "  total        rss %-9s pss %-9s (kB)\n" "$total_rss" "$total_pss"
    kill $app 2>/dev/null; wait $app 2>/dev/null || true
  ' "$bin" "$@"
