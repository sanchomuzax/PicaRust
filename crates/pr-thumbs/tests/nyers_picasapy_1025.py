#!/usr/bin/env python3
"""Nyers kép mérése a PicasaPy LibRaw útjához (#1025): négy szintetikus DNG, rawpy
auto_bright és BT.709 gamma, átlag 3 képpontos szegély nélkül, legfeljebb 4 szint
eltérés. Futtatás: nyers_picasapy_1025.py <mappa> [négy PNG]"""
import struct, sys
from pathlib import Path
MATRIX = (3.134, -1.617, -0.491, -0.979, 1.916, 0.033, 0.072, -0.229, 1.405)
UJ_MATRIX = (0.902, -0.289, -0.0715, -0.4535, 1.2436, 0.2348, -0.0934, 0.1919, 0.7086)
SZEL, MAG = 64, 48
def dng(ertekek, matrix=MATRIX, semleges=(1, 1, 1)):
    rovid = lambda *v: struct.pack("<%dH" % len(v), *v)
    hosszu = lambda *v: struct.pack("<%dI" % len(v), *v)
    tort = lambda v: b"".join(struct.pack("<ii", round(x * 10000), 10000) for x in v)
    bejegyzesek = [(256, 4, 1, hosszu(SZEL)), (257, 4, 1, hosszu(MAG)),
        (258, 3, 1, rovid(16)), (259, 3, 1, rovid(1)), (262, 3, 1, rovid(32803)),
        (277, 3, 1, rovid(1)), (278, 4, 1, hosszu(MAG)), (284, 3, 1, rovid(1)),
        (33421, 3, 2, rovid(2, 2)), (33422, 1, 4, bytes([0, 1, 1, 2])),
        (50706, 1, 4, bytes([1, 4, 0, 0])), (50708, 2, 14, b"PicaRust minta\0"),
        (50714, 4, 1, hosszu(0)), (50717, 4, 1, hosszu(65535)),
        (50721, 10, 9, tort(matrix)), (50778, 3, 1, rovid(21)),
        (50728, 5, 3, struct.pack("<6I", *[e for x in semleges for e in (round(x * 10), 10)]))]
    darab = len(bejegyzesek) + 1
    vege = 8 + 2 + darab * 12 + 4
    kulso = sum(len(b[3]) for b in bejegyzesek if len(b[3]) > 4)
    bejegyzesek.append((273, 4, 1, hosszu(vege + kulso)))
    ki = bytearray(b"II*\0" + struct.pack("<IH", 8, darab))
    eltolas, kulso_bajtok = vege, bytearray()
    for cimke, tipus, mennyiseg, ertek in sorted(bejegyzesek):
        if len(ertek) <= 4:
            hely = ertek.ljust(4, b"\0")
        else:
            hely, eltolas = struct.pack("<I", eltolas), eltolas + len(ertek)
            kulso_bajtok += ertek
        ki += struct.pack("<HHI", cimke, tipus, mennyiseg) + hely
    return bytes(ki) + struct.pack("<I", 0) + bytes(kulso_bajtok) + ertekek
def minta(negyedek):
    ertekek = [negyedek[(y >= MAG // 2) * 2 + (x >= SZEL // 2)][((0, 1), (1, 2))[y % 2][x % 2]]
               if negyedek else 12000 + x * 40000 // (SZEL - 1)
               for y in range(MAG) for x in range(SZEL)]
    return struct.pack("<%dH" % len(ertekek), *ertekek)
MINTAK = [
    ("szurke", None, MATRIX, (1, 1, 1)),
    ("szines", [(50000, 12000, 8000), (9000, 42000, 11000),
                (7000, 13000, 48000), (46000, 40000, 9000)], MATRIX, (1, 1, 1)),
    ("szinek", [(25000, 12000, 5600), (4500, 42000, 7700),
                (3500, 13000, 33600), (23000, 40000, 6300)], UJ_MATRIX, (0.5, 1, 0.7)),
    ("szurke_es_kiegett", [(10000, 20000, 14000), (20000, 40000, 28000),
                (65535, 65535, 65535), (2500, 5000, 3500)], UJ_MATRIX, (0.5, 1, 0.7)),
]
def atlag(kep): return [round(float(kep[3:-3, 3:-3, c].mean()), 2) for c in range(3)]
def main():
    import rawpy
    mappa = Path(sys.argv[1]); mappa.mkdir(parents=True, exist_ok=True)
    for sorszam, (nev, negyedek, matrix, semleges) in enumerate(MINTAK):
        ut = mappa / f"{nev}.dng"; ut.write_bytes(dng(minta(negyedek), matrix, semleges))
        with rawpy.imread(str(ut)) as nyers:
            kep = nyers.postprocess(use_camera_wb=True, no_auto_bright=False,
                output_bps=8, output_color=rawpy.ColorSpace.sRGB, gamma=(2.222, 4.5))
        varhato = atlag(kep); print(nev, "rawpy átlag:", varhato)
        if len(sys.argv) > 2 + sorszam:
            import numpy as np
            from PIL import Image
            sajat = atlag(np.asarray(Image.open(sys.argv[2 + sorszam]).convert("RGB")))
            elteres = [abs(a - b) for a, b in zip(varhato, sajat)]
            print(nev, "PicaRust átlag:", sajat, "eltérés:", elteres)
            if max(elteres) > 4:
                raise SystemExit(f"{nev}: az eltérés nagyobb 4 szintnél")
    return 0
if __name__ == "__main__":
    raise SystemExit(main())
