# PicasaPy-referenciák

| készlet | tartalom | előállítás |
|---|---|---|
| `allapotsor-roviditett` | A 14 px-es kék állapotsor 1920, 960 és 680 px-es ablaknál. | `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software PYTHONPATH=<PicasaPy>/src python3 crates/pr-app/tests/allapotsor_picasapy.py --picasapy <PicasaPy> --munka .tmp/allapotsor-picasapy --kimenet crates/pr-app/referencia/allapotsor-roviditett` |
| `picasapy-racs-unread/` | 1000x680-as PicasaPy-kép, a `megse-mappa` olvasatlan, a `masik-mappa` kijelölt állapotával. | `racs_kep_picasapy.py --olvasatlan-mappa` |
