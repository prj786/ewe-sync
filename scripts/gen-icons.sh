#!/usr/bin/env bash
# Rasterise the app's SVG into the PNGs the package installs:
#   packaging/ewe-sync.svg → packaging/icons/hicolor/{32,64,128,256}x*/apps/
#                            io.github.prj786.ewe-sync.png
# Needs rsvg-convert (librsvg). Run after editing the SVG; the PNGs are
# committed so a checkout builds without librsvg.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v rsvg-convert >/dev/null || { echo "rsvg-convert (librsvg) is required" >&2; exit 1; }
for s in 32 64 128 256; do
    out="packaging/icons/hicolor/${s}x${s}/apps"
    mkdir -p "$out"
    rsvg-convert -w "$s" -h "$s" packaging/ewe-sync.svg -o "$out/io.github.prj786.ewe-sync.png"
done
ls -1 packaging/icons/hicolor/*/apps/
