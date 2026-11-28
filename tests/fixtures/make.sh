#!/usr/bin/env bash
# Regenerates the shared test media (docs: .agents/skills/testing/fixtures.md). Needs ImageMagick.
# Tiny synthetic files; tests copy them into a temp library and only decode them.
set -euo pipefail
cd "$(dirname "$0")"
magick -size 40x20 xc:red wide.png                                  # still, 2:1
magick -size 20x20 xc:blue square.jpg                               # still, 1:1
magick -delay 20 -size 10x20 xc:lime xc:navy -loop 0 tall.gif       # 2 frames, 1:2
magick -delay 20 -size 30x10 xc:yellow xc:purple -loop 0 strip.webp # 2 frames, 3:1
