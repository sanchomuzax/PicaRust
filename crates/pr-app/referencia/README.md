# PicasaPy képernyőkép-referenciák

| Készlet | Fájlok | Előállítás |
| --- | --- | --- |
| `picasapy-racs` | `picasapy-allapotsor-racs`, `picasapy-allapotsor-nezo`, `picasapy-allapotsor-nezo-lapozott` (`.png` és `.txt`) | `QT_QPA_PLATFORM=offscreen "$HOME/Documents/PicasaPy/.venv/bin/python" -B crates/pr-app/tests/racs_kep_picasapy.py --picasapy .tmp/picasapy-copy --munka .tmp/meres_munka --kimenet .tmp/picasapy-racs` |

A mérőpéldány read-only, ezért előbb másold a PicasaPy forrását a munkafa ideiglenes
mappájába: `cp -a "$HOME/.local/share/picarust-merce/picasapy" .tmp/picasapy-copy`.
Az így kapott offscreen képek közül az állapotsor `.png` és `.txt` fájljai kerülnek
ebbe a készletbe. A `racs_kepernyokep_tesztek::az_allapotsor_kepe_racsban_es_nezoben_a_picasapyval_egyezik`
teszt mind a három állapot referenciájának hiányát hibának veszi, és a teljes 14 px-es
sávot, a betűpixelekkel együtt hasonlítja össze.
