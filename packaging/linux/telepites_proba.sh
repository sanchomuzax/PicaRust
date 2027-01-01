#!/bin/sh
# A telepítés próbája: ideiglenes célba telepít, és minden fájlt a
# forrásával vet össze.
set -eu

gyoker=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cel=$(mktemp -d)
trap 'rm -rf "$cel"' EXIT

DESTDIR="$cel" PREFIX=/usr sh "$gyoker/packaging/linux/telepites.sh" >/dev/null

megosztott="$cel/usr/share"
cmp "$gyoker/packaging/linux/picarust.desktop" \
    "$megosztott/applications/picarust.desktop"
grep -qx 'Icon=picarust' "$megosztott/applications/picarust.desktop"
grep -qx 'Exec=picarust %F' "$megosztott/applications/picarust.desktop"
grep -q '^MimeType=.*image/jpeg;' "$megosztott/applications/picarust.desktop"
grep -qx 'StartupWMClass=picarust' "$megosztott/applications/picarust.desktop"

for meret in 16 24 32 48 256 512; do
    cmp "$gyoker/assets/logo/picarust-ikon-$meret.png" \
        "$megosztott/icons/hicolor/${meret}x${meret}/apps/picarust.png"
done
cmp "$gyoker/assets/logo/picarust-jel.svg" \
    "$megosztott/icons/hicolor/scalable/apps/picarust.svg"

echo "A telepítés próbája rendben van."
