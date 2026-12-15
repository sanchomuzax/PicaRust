# PicasaPy képernyőkép-referenciák

| Készlet | Tartalom | Előállítás |
| --- | --- | --- |
| `picasapy-racs-unread/` | 1000x680-as PicasaPy-kép, a `megse-mappa` olvasatlan, a `masik-mappa` kijelölt állapotával. | `racs_kep_picasapy.py --olvasatlan-mappa` |

A referencia újragenerálásához a `PICASAPY_ROOT` változó mutasson a PicasaPy
forrásgyökerére. A parancs az ideiglenes képeket a `.tmp` alá írja; a
referenciakészletbe csak a mérésben használt teljes ablak kerül.

```sh
QT_QPA_PLATFORM=offscreen "$PICASAPY_ROOT/.venv/bin/python" \
  crates/pr-app/tests/racs_kep_picasapy.py \
  --picasapy "$PICASAPY_ROOT" \
  --munka .tmp/meres_munka_unread \
  --kimenet .tmp/picasapy-racs-unread \
  --olvasatlan-mappa
cp .tmp/picasapy-racs-unread/picasapy-none.png \
  crates/pr-app/referencia/picasapy-racs-unread/
```
