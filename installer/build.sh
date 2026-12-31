#!/bin/sh
# Crea AxiLiveWallpaper-<versión>-Setup.exe a partir de la carpeta dist. Uso: build.sh <versión> <dist> <salida>
set -eu
here=$(cd "$(dirname "$0")" && pwd); version=$1; src=$(cd "$2" && pwd); out=$3
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
cp -r "$src" "$tmp/app"; rm -rf "$tmp/app/tests"
{ (cd "$tmp/app" && find . -type f | sed 's|^\./||; s|/|\\|g; s|.*|Delete "$INSTDIR\\&"|')
  (cd "$tmp/app" && find . -mindepth 1 -depth -type d | sed 's|^\./||; s|/|\\|g; s|.*|RMDir "$INSTDIR\\&"|'); } > "$tmp/files.nsh"
size=$(du -sk "$tmp/app" | cut -f1)
makensis -V2 "-DVERSION=$version" "-DSOURCE=$tmp/app" "-DFILES=$tmp/files.nsh" "-DSIZE_KB=$size" "-DOUTPUT=$out/AxiLiveWallpaper-$version-Setup.exe" "$here/AxiLiveWallpaper.nsi"
