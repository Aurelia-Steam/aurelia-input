#!/bin/sh
# Render tray pixmaps from Aurelia logo.
set -e
here=$(dirname "$0")/..
logo=${1:-$here/../Aurelia/assets/aurelia_logo_v6.svg}
for size in 22 32 48 64; do
  rsvg-convert -w $size -h $size "$logo" | magick png:- -depth 8 "rgba:$here/assets/tray/logo_$size.rgba"
done
