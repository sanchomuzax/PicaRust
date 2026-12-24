"""A #615 eseteinek PicasaPy-mérése. Futtatás a PicasaPy gyökeréből:
PYTHONPATH=src .venv/bin/python <ez a fájl>. Mintás 96x72-es kép,
65536-odokra kerekített mezők; kimenet: befoglaló, a PicasaPy
értékei és az érintetlen kép eltérése. A PicaRust eltérését a
Rust próba méri, mért értékei a jelentés szövegében és a próba mellett."""

import numpy as np
from picasapy.ini.retouch import RetouchPatch
from picasapy.render.retouch import apply_retouch_patches

y, x = np.mgrid[0:72, 0:96]
tri = lambda i, p: np.abs((i % p) - p // 2)  # noqa: E731
sakk = ((x // 2 + y // 2) % 2) * 12 - 6
KEP = np.stack((70 + 2 * tri(x, 28) + tri(y, 20) + sakk,
                180 - 2 * tri(y, 24) - tri(x, 32) + sakk,
                60 + 2 * tri(x + y, 26) - sakk), axis=2).astype(np.uint8)
mezo = lambda v: round(v * 65536) / 65536  # noqa: E731
E_SETEK = [("kozep", (48, 36), (25, 30), 6), ("szel_cel", (0, 36), (47, 30), 6),
           ("szel_forras", (48, 36), (3, 30), 6), ("kis_ecset", (60, 20), (35, 45), 6),
           ("nagy_forras_szel", (48, 36), (4, 36), 10), ("sugar_3", (48, 36), (25, 30), 3),
           ("sugar_4", (48, 36), (25, 30), 4), ("sugar_5", (48, 36), (25, 30), 5),
           ("nagy_sugar_forras_szel", (48, 36), (4, 36), 18),
           ("nagy_sugar_cel_szel", (6, 36), (60, 30), 16),
           ("sarok_felul", (0, 0), (40, 40), 8), ("sarok_alul", (95, 71), (50, 30), 8)]

for nev, cel, forras, sugar in E_SETEK:
    folt = RetouchPatch(target_x=mezo(cel[0] / 96), target_y=mezo(cel[1] / 72),
                        source_x=mezo(forras[0] / 96), source_y=mezo(forras[1] / 72),
                        radius=mezo(sugar / 72))
    eredmeny = apply_retouch_patches(KEP, (folt,))
    valtozott = np.any(eredmeny != KEP, axis=2)
    ys, xs = np.nonzero(valtozott)
    x0, x1, y0, y1 = int(xs.min()), int(xs.max()), int(ys.min()), int(ys.max())
    doboz = eredmeny[y0:y1 + 1, x0:x1 + 1].astype(int)
    elteres = np.abs(doboz - KEP[y0:y1 + 1, x0:x1 + 1].astype(int))
    print(f"{nev}: doboz=[{x0}, {y0}, {x1}, {y1}] erintetlen: "
          f"legnagyobb={elteres.max()} atlag={elteres.mean():.2f} valtozott={int(valtozott.sum())}")
    print("  ertekek:", ", ".join(str(v) for v in doboz.ravel()))
