# A minta képek mérése a PicasaPy kereső részével

A valódi modell próba rögzített keret és szem kör értékei ebből a
futásból valók. A parancs a PicasaPy mappájából fut, a minta képek
útja a PicaRust mappára mutat. A sugár a két szem távolság 0,2 része, ahogy a PicasaPy számolja.

```python
import math, sys
sys.path.insert(0, "src")
import cv2
from picasapy.faces.detector import FaceDetector

detektor = FaceDetector()
print("elerheto:", detektor.available)
for nev in ["minta-1", "minta-2", "minta-3", "minta-4"]:
    kep = cv2.imread(f"../PicaRust/crates/pr-faces/mintak/{nev}.jpg")
    arcok = detektor.detect(kep)
    print(nev, kep.shape[1], "x", kep.shape[0], "arcok:", len(arcok))
    for a in arcok:
        jobb, bal = a.landmarks.right_eye, a.landmarks.left_eye
        sugar = math.dist(jobb, bal) * 0.2
        print(f"  keret {a.left:.2f} {a.top:.2f} {a.right:.2f} {a.bottom:.2f}"
              f" pont {a.score:.3f} jobb szem {jobb[0]:.2f} {jobb[1]:.2f}"
              f" bal szem {bal[0]:.2f} {bal[1]:.2f} sugar {sugar:.2f}")
```

Kimenet, 2026-12-22 napi futás:

```text
elerheto: True
minta-1 174 x 234 arcok: 1
  keret 11.11 14.26 156.89 217.90 pont 0.948 jobb szem 51.16 99.43 bal szem 117.57 100.82 sugar 13.29
minta-2 280 x 280 arcok: 1
  keret 50.70 27.81 239.45 263.01 pont 0.907 jobb szem 128.26 122.51 bal szem 206.61 124.18 sugar 15.67
minta-3 280 x 280 arcok: 1
  keret 60.79 48.40 214.55 258.13 pont 0.893 jobb szem 80.82 122.81 bal szem 139.84 113.21 sugar 11.96
minta-4 320 x 240 arcok: 0
```

A modell fájl a minták mellett van, a próba bemenete. Forrása a
PicasaPy csomagolt modellje, az OpenCV Zoo YuNet modellje, MIT
licenc alatt. A bemenet mérete tetszőleges: a rögzített 640 képpont
helyett a magasság és a szélesség szabad méret, a súlyok változatlanok.
