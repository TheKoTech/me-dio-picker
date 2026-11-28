#!/usr/bin/env bash
# Reproducible spike benchmark: cold cache, warm cache, then a 2000-tile warm run.
# Prints one line per second: fps, frame build time, worst frame gap, process CPU (% of one core),
# RSS and how many animations are loaded. Opens a window on the current Wayland session.
# Usage: spikes/egui-pixel/bench.sh DIR [DIR...]   (directories with GIFs; never viewed, only decoded)
# Quick and dirty on purpose: refactor into the real app's tooling when it becomes useful.
set -euo pipefail
cd "$(dirname "$0")"
[ $# -gt 0 ] || { echo "usage: $0 DIR [DIR...]" >&2; exit 2; }
dirs=(); for d in "$@"; do dirs+=(--dir "$d"); done
cargo build --release --quiet
bin=./target/release/egui-pixel-spike
cache="${XDG_CACHE_HOME:-$HOME/.cache}/mdp-spike"
run() { "$bin" "${dirs[@]}" "$@" 2>&1 | grep -v radv; }

echo "=== cold preview cache, 200 tiles"; rm -rf "$cache"; run --bench 20
echo "cache size: $(du -sh "$cache" | cut -f1)"
echo "=== warm preview cache, 200 tiles"; run --bench 20
echo "=== warm preview cache, 2000 tiles"; run --bench 40 --tiles 2000
