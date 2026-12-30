#!/bin/sh
# A PicaRust asztali fájljának és ikonjainak telepítése Linuxon.
# A cél a DESTDIR és a PREFIX értékéből áll össze, alapból /usr/local.
# A futtatható fájlt nem másolja: az asztali fájl a picarust nevet indítja,
# ezért annak a keresési úton kell lennie.
set -eu

gyoker=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cel=${DESTDIR:-}${PREFIX:-/usr/local}
megosztott="$cel/share"

install -d "$megosztott/applications"
install -m 0644 "$gyoker/packaging/linux/picarust.desktop" \
    "$megosztott/applications/picarust.desktop"

# Minden méret a kész képét kapja, így a 16 képpontos, kézzel igazított
# kép is éles marad. Az 1024 képpontos kép nem szokásos méret.
for meret in 16 24 32 48 256 512; do
    install -d "$megosztott/icons/hicolor/${meret}x${meret}/apps"
    install -m 0644 "$gyoker/assets/logo/picarust-ikon-$meret.png" \
        "$megosztott/icons/hicolor/${meret}x${meret}/apps/picarust.png"
done

install -d "$megosztott/icons/hicolor/scalable/apps"
install -m 0644 "$gyoker/assets/logo/picarust-jel.svg" \
    "$megosztott/icons/hicolor/scalable/apps/picarust.svg"

# A cél ilyenkor még nem a futó rendszer, ott nincs mit frissíteni.
if [ -z "${DESTDIR:-}" ]; then
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q -t "$megosztott/icons/hicolor" || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q "$megosztott/applications" || true
    fi
fi

echo "Kész: $megosztott/applications/picarust.desktop"
