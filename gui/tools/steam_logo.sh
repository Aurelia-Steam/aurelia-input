#!/bin/sh
# Renders the Steam logo alpha mask.
# Source: Simple Icons steam.svg, CC0.
set -e
cd "$(dirname "$0")/.."
magick -background none -density 2400 assets/steam_logo.svg \
    -resize 256x256 -alpha extract -depth 8 gray:assets/steam_logo_256.a8
