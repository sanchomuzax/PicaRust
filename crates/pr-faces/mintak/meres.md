# A minta képek mérése

A próba keret és szem kör számai ebből a futásból valók. A parancs a
PicasaPy mappájából fut, elsőnek a minta képek mappáját kapja meg
ebben a repóban, így bármelyik munkafa képeivel fut. A hosszabb
oldal 960 képpontra kicsinyül,
terület szerint átlagolva. A sugár a két szem távolság 0,2 része. A
menetek száma is ki van írva.

```python
import math, os, sys
sys.path.insert(0, "src")
import cv2, numpy as np
from picasapy.cvimage import scale_down
from picasapy.faces.detector import FaceDetector

d = FaceDetector()
print("elerheto:", d.available, "cv2:", cv2.__version__, "numpy:", np.__version__)
mappa = sys.argv[1]
for nev in ["minta-1", "minta-2", "minta-3", "minta-4"]:
    kep = cv2.imread(os.path.join(mappa, f"{nev}.jpg"))
    kicsi = scale_down(kep, 960)
    e = d._detect_once(kicsi)
    m = d._detect_with_padding(kicsi)
    arcok = d.detect(kicsi)
    print(nev, kep.shape[1], "x", kep.shape[0], "->",
          kicsi.shape[1], "x", kicsi.shape[0],
          "elso:", len(e), "masodik:", len(m), "arcok:", len(arcok))
    for a in arcok:
        j, b = a.landmarks.right_eye, a.landmarks.left_eye
        print(f"  keret {a.left:.2f} {a.top:.2f} {a.right:.2f} {a.bottom:.2f}"
              f" pont {a.score:.3f} jobb {j[0]:.2f} {j[1]:.2f}"
              f" bal {b[0]:.2f} {b[1]:.2f} sugar {math.dist(j, b) * 0.2:.2f}")
kep = cv2.imread(os.path.join(mappa, "minta-1.jpg"))
nagy = np.repeat(np.repeat(kep, 8, axis=0), 8, axis=1)
kicsi = scale_down(nagy, 960)
e = d._detect_once(kicsi)
m = d._detect_with_padding(kicsi)
arcok = d.detect(kicsi)
arany = nagy.shape[0] / kicsi.shape[0]
print("nagy", nagy.shape[1], "x", nagy.shape[0], "->",
      kicsi.shape[1], "x", kicsi.shape[0],
      "elso:", len(e), "masodik:", len(m), "arcok:", len(arcok),
      "arany", round(arany, 4))
for a in arcok:
    j, b = a.landmarks.right_eye, a.landmarks.left_eye
    print(f"  keret {a.left:.2f} {a.top:.2f} {a.right:.2f} {a.bottom:.2f}"
          f" pont {a.score:.3f} jobb {j[0]:.2f} {j[1]:.2f}"
          f" bal {b[0]:.2f} {b[1]:.2f} sugar {math.dist(j, b) * 0.2:.2f}")
    print(f"  eredeti meretben: keret {a.left * arany:.2f} {a.top * arany:.2f}"
          f" {a.right * arany:.2f} {a.bottom * arany:.2f}"
          f" jobb {j[0] * arany:.2f} {j[1] * arany:.2f}"
          f" bal {b[0] * arany:.2f} {b[1] * arany:.2f}"
          f" sugar {math.dist(j, b) * 0.2 * arany:.2f}")
```

Kimenet, 2026-12-23 napi futás:

```text
elerheto: True cv2: 5.1.0
minta-1 174 x 234 -> 174 x 234 elso: 1 masodik: 1 arcok: 1
  keret 11.11 14.26 156.89 217.90 pont 0.948 jobb 51.16 99.43 bal 117.57 100.82 sugar 13.29
minta-2 280 x 280 -> 280 x 280 elso: 0 masodik: 1 arcok: 1
  keret 50.70 27.81 239.45 263.01 pont 0.907 jobb 128.26 122.51 bal 206.61 124.18 sugar 15.67
minta-3 280 x 280 -> 280 x 280 elso: 0 masodik: 0 arcok: 1
  keret 60.79 48.40 214.55 258.13 pont 0.893 jobb 80.82 122.81 bal 139.84 113.21 sugar 11.96
minta-4 320 x 240 -> 320 x 240 elso: 0 masodik: 0 arcok: 0
nagy 1392 x 1872 -> 714 x 960 elso: 0 masodik: 1 arcok: 1 arany 1.95
  keret 50.04 96.34 631.14 851.78 pont 0.953 jobb 213.25 392.22 bal 480.38 405.79 sugar 53.49
  eredeti meretben: keret 97.57 187.86 1230.73 1660.98 jobb 415.84 764.83 bal 936.75 791.30 sugar 104.32
```

A nagy minta az 1. képből van, minden képpont nyolcszor ismételve.
A modell adatai a FORRASOK.md fájlban vannak.
