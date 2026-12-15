# PicasaPy-referenciák

| készlet | tartalom | előállítás |
|---|---|---|
| `allapotsor-roviditett` | A 14 px-es kék állapotsor 1920, 960 és 680 px-es ablaknál. | `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software PYTHONPATH=<PicasaPy>/src python3 crates/pr-app/tests/allapotsor_picasapy.py --picasapy <PicasaPy> --munka .tmp/allapotsor-picasapy --kimenet crates/pr-app/referencia/allapotsor-roviditett` |
| `picasapy-megnyitas-ezzel` | Linux, 1000x680, kép helyi menüje nyitott Társítás almenüvel; a gyökérmenü és az almenü külön kivágása | `QT_QPA_PLATFORM=offscreen PICASAPY_ROOT="$PICASAPY_ROOT" "$PICASAPY_ROOT/.venv/bin/python" crates/pr-app/tests/megnyitas_ezzel_kep_picasapy.py almenu .tmp/meres_munka crates/pr-app/referencia/picasapy-megnyitas-ezzel` |
| `megnyitas-ezzel-billentyu` | A Tab-bal fókuszba tett PicasaPy Mégse gomb, 57x29 px; a natív stílus nélküli gombon nincs látható fókuszkeret | `PICASAPY_ROOT=<PicasaPy> PYTEST_HELY=<pytest-csomag útvonala> QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software <PicasaPy>/.venv/bin/python crates/pr-app/tests/megnyitas_ezzel_billentyu_picasapy.py --munka .tmp/491-meres --kimenet crates/pr-app/referencia/megnyitas-ezzel-billentyu` |


A mérőteszt a repóban rögzített képeket kötelező referenciaként olvassa. Ha bármelyik hiányzik, a teszt hibával áll meg.
