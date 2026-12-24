"""A #740 hátralévő eseteinek PicasaPy-mérése (nagy ecset valódi fotón,
keskeny befoglaló, oldalközép, hármas és négyes sugár).

Futtatás a repó gyökeréből:
PYTHONPATH=<picasapy>/src <picasapy venv>/bin/python \
    crates/pr-app/referencia/picasapy-retouch/maradek_merese.py

Kimenet: `maradek_vart.txt` (soronként egy eset), a fotós foltok teljes
PicasaPy-kimenete PNG-ben, valamint a futásidők a szabványos kimeneten. A
fotó a `picasapy-nezo-627/minta.jpg` 400x300-as
kivágása (`foto_400x300.png`), a próba és ez a program ugyanazzal az
egész számos nagyítással 1600x1200-ra nagyítja."""

from __future__ import annotations

import time
from pathlib import Path

import cv2
import numpy as np
from picasapy.ini.retouch import RetouchPatch
from picasapy.render.retouch import apply_retouch_patches

MAPPA = Path(__file__).resolve().parent
NAGYITAS = 4


def minta_kep() -> np.ndarray:
    """A `retouch_meres_tesztek.rs` mintás 96x72-es képe."""
    y, x = np.mgrid[0:72, 0:96]
    tri = lambda i, p: np.abs((i % p) - p // 2)  # noqa: E731
    sakk = ((x // 2 + y // 2) % 2) * 12 - 6
    return np.stack(
        (
            70 + 2 * tri(x, 28) + tri(y, 20) + sakk,
            180 - 2 * tri(y, 24) - tri(x, 32) + sakk,
            60 + 2 * tri(x + y, 26) - sakk,
        ),
        axis=2,
    ).astype(np.uint8)


def foto_kivagas() -> np.ndarray:
    """A 400x300-as kivágás; ha még nincs, a mintafotóból készül."""
    utvonal = MAPPA / "foto_400x300.png"
    if not utvonal.exists():
        eredeti = cv2.imread(str(MAPPA.parent / "picasapy-nezo-627" / "minta.jpg"))
        cv2.imwrite(str(utvonal), eredeti[120:420, 300:700], [cv2.IMWRITE_PNG_COMPRESSION, 9])
    return cv2.cvtColor(cv2.imread(str(utvonal)), cv2.COLOR_BGR2RGB)


def nagyitas(kep: np.ndarray) -> np.ndarray:
    """Egész számos kétirányú (bilineáris) nagyítás, negyedes súlyokkal;
    ugyanezt számolja a Rust próba, ezért a bemenet bitre azonos."""
    mag, szel = kep.shape[:2]
    ki = np.zeros((mag * NAGYITAS, szel * NAGYITAS, 3), dtype=np.uint8)
    y = np.arange(mag * NAGYITAS)
    x = np.arange(szel * NAGYITAS)
    y0, x0 = y // NAGYITAS, x // NAGYITAS
    y1, x1 = np.minimum(y0 + 1, mag - 1), np.minimum(x0 + 1, szel - 1)
    fy = (y % NAGYITAS)[:, None, None]
    fx = (x % NAGYITAS)[None, :, None]
    p = kep.astype(np.int64)
    osszeg = (
        (NAGYITAS - fx) * (NAGYITAS - fy) * p[y0][:, x0]
        + fx * (NAGYITAS - fy) * p[y0][:, x1]
        + (NAGYITAS - fx) * fy * p[y1][:, x0]
        + fx * fy * p[y1][:, x1]
    )
    ki[:] = (osszeg + NAGYITAS * NAGYITAS // 2) // (NAGYITAS * NAGYITAS)
    return ki


def mezo(ertek: int, meret: int) -> int:
    return min(65535, round(ertek / meret * 65536))


def eset(kep, nev, fajta, cel, forras, sugar, lepes, hatar) -> str:
    mag, szel = kep.shape[:2]
    mezok = [
        mezo(cel[0], szel),
        mezo(cel[1], mag),
        mezo(forras[0], szel),
        mezo(forras[1], mag),
        mezo(sugar, min(mag, szel)),
    ]
    folt = RetouchPatch(
        target_x=mezok[0] / 65536,
        target_y=mezok[1] / 65536,
        source_x=mezok[2] / 65536,
        source_y=mezok[3] / 65536,
        radius=mezok[4] / 65536,
    )
    kezdet = time.perf_counter()
    eredmeny = apply_retouch_patches(kep, (folt,))
    ido = time.perf_counter() - kezdet
    x0, x1 = max(0, cel[0] - sugar), min(szel - 1, cel[0] + sugar)
    y0, y1 = max(0, cel[1] - sugar), min(mag - 1, cel[1] + sugar)
    mintak = eredmeny[y0 : y1 + 1 : lepes, x0 : x1 + 1 : lepes]
    valtozott = int(np.any(eredmeny != kep, axis=2).sum())
    print(f"{nev}: PicasaPy futásidő {ido:.2f} s, változott képpont {valtozott}")
    if fajta == "foto":
        reszek = np.array_split(mintak, 2, axis=0) if nev == "foto_r600" else (mintak,)
        for index, resz in enumerate(reszek):
            suffix = f"_{index}" if len(reszek) > 1 else ""
            utvonal = MAPPA / f"{nev}{suffix}_picasapy.png"
            if not cv2.imwrite(
                str(utvonal),
                cv2.cvtColor(resz, cv2.COLOR_RGB2BGR),
                [cv2.IMWRITE_PNG_COMPRESSION, 9],
            ):
                raise OSError(f"nem írható a PicasaPy-fotóreferencia: {utvonal}")
        hexa = "png2" if len(reszek) > 1 else "png"
    else:
        hexa = "".join(f"{v:02x}" for v in mintak.ravel())
    mezo_hexa = "".join(f"{v:04x}" for v in mezok)
    return f"{fajta} {nev} {mezo_hexa} {x0} {y0} {x1} {y1} {lepes} {hatar} {hexa}"


def main() -> None:
    minta = minta_kep()
    foto = nagyitas(foto_kivagas())
    sorok = [
        eset(minta, "jobb_kozep", "minta", (95, 36), (40, 40), 18, 1, 2),
        eset(minta, "felso_kozep", "minta", (48, 0), (30, 40), 18, 1, 2),
        eset(minta, "also_kozep", "minta", (48, 71), (60, 30), 18, 1, 2),
        eset(minta, "keskeny_r2_forras_x0", "minta", (48, 36), (0, 30), 2, 1, 0),
        eset(minta, "keskeny_r3_forras_x96", "minta", (48, 36), (96, 30), 3, 1, 0),
        eset(minta, "keskeny_r3_forras_x95", "minta", (48, 36), (95, 30), 3, 1, 0),
        eset(minta, "sugar_3", "minta", (48, 36), (25, 30), 3, 1, 0),
        eset(minta, "sugar_4", "minta", (48, 36), (25, 30), 4, 1, 0),
        eset(foto, "foto_r100", "foto", (800, 600), (420, 380), 100, 1, 2),
        eset(foto, "foto_r300", "foto", (800, 600), (1150, 700), 300, 1, 2),
        eset(foto, "foto_r600", "foto", (800, 600), (600, 500), 600, 1, 2),
        eset(foto, "foto_r300_jobb_szel", "foto", (1590, 600), (700, 500), 300, 1, 2),
        eset(foto, "foto_r100_forras_szel", "foto", (800, 600), (0, 600), 100, 1, 2),
        eset(foto, "foto_r300_forras_szel", "foto", (800, 600), (0, 600), 300, 1, 2),
    ]
    (MAPPA / "maradek_vart.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
