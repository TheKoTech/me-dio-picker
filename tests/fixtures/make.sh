#!/usr/bin/env bash
# Regenerates the shared test media (docs: .agents/skills/testing/fixtures.md). Needs ImageMagick and ffmpeg.
# Tiny synthetic files; tests copy them into a temp library and only decode them.
set -euo pipefail
cd "$(dirname "$0")"
magick -size 40x20 xc:red wide.png                                  # still, 2:1
magick -size 20x20 xc:blue square.jpg                               # still, 1:1
magick -delay 20 -size 10x20 xc:lime xc:navy -loop 0 tall.gif       # 2 frames, 1:2
magick -delay 20 -size 30x10 xc:yellow xc:purple -loop 0 strip.webp # 2 frames, 3:1
ff() { ffmpeg -loglevel error -y "$@"; }
ff -f lavfi -i "color=red:s=40x20:d=0.5:r=10" -f lavfi -i "color=blue:s=40x20:d=0.5:r=10" \
   -filter_complex "[0][1]concat=n=2" -c:v libx264 -pix_fmt yuv420p wide.mp4  # 1 s, 2:1
ff -f lavfi -i "color=green:s=20x40:d=1:r=10" -c:v libvpx-vp9 tall.webm      # 1 s, 1:2
ff -f lavfi -i "color=gray:s=16x16:d=12:r=60" -c:v libvpx-vp9 long.webm      # 12 s at 60 fps
