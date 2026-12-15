# PicaRust képernyőkép-referenciák

| Készlet | Mért állapot | Előállítás |
| --- | --- | --- |
| `picasapy-megnyitas-ezzel` | Linux, 1000x680, kép helyi menüje nyitott Társítás almenüvel; a gyökérmenü és az almenü külön kivágása | `QT_QPA_PLATFORM=offscreen PICASAPY_ROOT="$PICASAPY_ROOT" "$PICASAPY_ROOT/.venv/bin/python" crates/pr-app/tests/megnyitas_ezzel_kep_picasapy.py almenu .tmp/meres_munka crates/pr-app/referencia/picasapy-megnyitas-ezzel` |

A mérőteszt a repóban rögzített képeket kötelező referenciaként olvassa. Ha bármelyik hiányzik, a teszt hibával áll meg.
