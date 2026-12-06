#!/usr/bin/env bash
# Start-up to painted and PSS of ewe Sync — the Tauri build and the libewe one
# measured the same way — inside a headless cage, sealed off like shot.sh (a
# throwaway home, a private runtime dir and session bus, stubs first on PATH).
#
#   scripts/perf.sh <binary> <theme-dir> [app args…]
#
# "painted" = the first screen grab (grim, PPM, as fast as it goes) that equals
# the last one: the window is up and drawn with what it shows at rest. The
# PSS is the app and every helper it started (WebKit's processes for the Tauri
# build), read PERF_SETTLE seconds (default 4) after the launch. PERF_RUNS
# (default 5) runs, each in a fresh home; the medians last. PERF_HIDDEN=1 adds
# nothing to the screen: only the PSS is read (`--hidden`, no window).
# PERF_TOUR=1 visits every pane before the PSS is read (Ctrl+1 … Ctrl+7 through
# wtype, a second each, then Overview again). The stubs: scripts/stubs.sh.
set -euo pipefail
bin=$(readlink -f "$1"); theme=$2; shift 2
runs=${PERF_RUNS:-5}
here=$(cd "$(dirname "$0")" && pwd)
. "$here/stubs.sh"
paint=(); pss=()
for i in $(seq "$runs"); do
  rt=$(mktemp -d "/run/user/$(id -u)/sync-perf.XXXXXX"); chmod 700 "$rt"
  home=$(mktemp -d "${TMPDIR:-/tmp}/sync-perf-home.XXXXXX")
  mkdir -p "$home/.config/quickshell" "$home/.local/share" "$home/.local/state" "$home/.cache"
  cp "$theme/quickshell/theme-tokens.json" "$home/.config/quickshell/"
  make_stubs "$home"
  line=$(env -i HOME="$home" PATH="$home/stubs:/usr/bin" XDG_RUNTIME_DIR="$rt" \
    XDG_CONFIG_HOME="$home/.config" XDG_DATA_HOME="$home/.local/share" XDG_STATE_HOME="$home/.local/state" \
    XDG_CACHE_HOME="$home/.cache" EWE_REPO="$home/no-tools" LANG=C.UTF-8 \
    WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
    ${ICED_BACKEND:+ICED_BACKEND="$ICED_BACKEND"} SETTLE="${PERF_SETTLE:-4}" HIDDEN="${PERF_HIDDEN:-}" \
    TOUR="${PERF_TOUR:-}" WTYPE="$(command -v wtype || true)" \
    dbus-run-session -- cage -- bash -c '
      shots=$XDG_RUNTIME_DIR/frames; mkdir -p "$shots"
      t0=$(date +%s%N)
      "$0" "$@" >/dev/null 2>&1 &
      app=$!
      n=0
      if [ -z "$HIDDEN" ]; then
        end=$(( t0 + 3000000000 ))
        while [ "$(date +%s%N)" -lt "$end" ]; do
          t=$(date +%s%N); grim -t ppm "$shots/$n.ppm" 2>/dev/null && echo $(( (t - t0) / 1000000 )) > "$shots/$n.t"; n=$((n+1))
        done
      fi
      if [ -n "$TOUR" ] && [ -n "$WTYPE" ]; then
        # every pane in rail order (Ctrl+1 … Ctrl+7, both builds), then Overview
        for k in 1 2 3 4 5 6 7 1; do "$WTYPE" -M ctrl "$k" -m ctrl; sleep 1; done
      fi
      sleep "$SETTLE"
      descendants() { for c in $(pgrep -P "$1"); do echo "$c"; descendants "$c"; done; }
      total=0
      for p in $app $(descendants $app); do
        [ -r /proc/$p/smaps_rollup ] || continue
        total=$((total + $(awk "/^Pss:/ {print \$2}" /proc/$p/smaps_rollup)))
      done
      painted=-1
      if [ -z "$HIDDEN" ]; then
        last=$((n-1))
        for k in $(seq 0 $last); do
          if cmp -s "$shots/$k.ppm" "$shots/$last.ppm"; then painted=$(cat "$shots/$k.t"); break; fi
        done
      fi
      echo "RESULT $painted $total"
      kill $app 2>/dev/null; wait $app 2>/dev/null || true
    ' "$bin" "$@" 2>/dev/null | grep '^RESULT' || true)
  rm -rf "$rt" "$home" 2>/dev/null || true
  read -r _ p m <<< "$line"
  echo "run $i: painted ${p} ms, pss $((m / 1024)) MB"
  paint+=("$p"); pss+=("$m")
done
median() { printf '%s\n' "$@" | sort -n | awk '{a[NR]=$1} END {print a[int((NR+1)/2)]}'; }
echo "median: painted $(median "${paint[@]}") ms, pss $(( $(median "${pss[@]}") / 1024 )) MB ($runs runs)"
