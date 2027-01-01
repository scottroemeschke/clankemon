#!/usr/bin/env bash
# The film of the orb that brings the dog on the website, from the same code as in the program. It needs ffmpeg.
#   site/build/orb.sh
# Browsers don't agree on a format for films that you can see through. So the upper half has the colors, the lower half
# has how solid they are, and site/index.html puts them together. When something changes here, write the new name into
# site/index.html, and compare FILM and the numbers of `#watch .comes` there.
set -euo pipefail
cd "$(dirname "$0")/../.."
frames=$(mktemp -d)
trap 'rm -rf "$frames"' EXIT
cargo run --quiet --release -p clankemon-art --example summon -- ace grown classic "$frames" 30 300
site=$PWD/site
cd "$frames"
# The last picture stays a moment longer, so that the film never ends before the drawing takes over.
ffmpeg -nostdin -v error -framerate 30 -i %03d.png -filter_complex "
  tpad=stop=6:stop_mode=clone,format=rgba,pad=ceil(iw/2)*2:ceil(ih/2)*2:color=black@0,split[a][b];
  [b]alphaextract,format=gray,format=gbrp[solid];
  [a]premultiply=inplace=1,format=gbrp[colors];
  [colors][solid]vstack,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" \
  -colorspace bt709 -color_primaries bt709 -color_trc bt709 -c:v libx264 -preset veryslow -crf 22 \
  -fflags +bitexact -flags:v +bitexact -movflags +faststart film.mp4
name=summon.$(sha256sum film.mp4 | cut -c1-10).mp4
rm -f "$site"/video/summon.*.mp4
cp film.mp4 "$site/video/$name"
echo "site/video/$name"
