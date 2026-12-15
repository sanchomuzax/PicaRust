# PicasaPy-referenciák

A PicaRust felületi összevető tesztjeinek offscreen PicasaPy-referenciaképei (Open Sans betűvel, magyar felülettel).

| készlet | tartalom | előállítás |
|---|---|---|
| `allapotsor-roviditett` | A 14 px-es kék állapotsor 1920, 960 és 680 px-es ablaknál. | `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software PYTHONPATH=<PicasaPy>/src python3 crates/pr-app/tests/allapotsor_picasapy.py --picasapy <PicasaPy> --munka .tmp/allapotsor-picasapy --kimenet crates/pr-app/referencia/allapotsor-roviditett` |
| `picasapy-allapotsor` | `picasapy-kollazs-varakozas-sav.png` | `PICASAPY_ROOT=/ut/a/picasapy python3 crates/pr-app/tests/allapotsor_meres.py --kep-kimenet crates/pr-app/referencia/picasapy-allapotsor` |
