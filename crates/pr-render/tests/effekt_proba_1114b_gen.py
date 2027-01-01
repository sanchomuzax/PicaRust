"""A négy próba fájl maradék eseteinek várt értékei futtatott PicasaPy-ból (#1114).

A mellette lévő effekt_proba_1114b_elvaras.txt fájlba ír, a Rust-próba azt
olvassa. Parancs: PICASAPY_ROOT=<PicasaPy munkafa> PYTHONPATH="$PICASAPY_ROOT/src"
"$PICASAPY_ROOT/.venv/bin/python" crates/pr-render/tests/effekt_proba_1114b_gen.py
"""
from __future__ import annotations

from pathlib import Path

import numpy as np

from picasapy.ini.filters import parse_filters
from picasapy.render.chain import apply_filters
from picasapy.render.chain_geometry import keret_geometria, tartalom_elhelyezes
from picasapy.render.focal import zoom_blur
from picasapy.render.glimmer_ops import resize_image
from picasapy.render.nativ_noise import noise_layer

SOROK: list[str] = []


def fnv(kimenet: np.ndarray) -> str:
    ertek = 0xCBF29CE484222325
    for bajt in kimenet.astype(np.uint8).tobytes():
        ertek = ((ertek ^ bajt) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{ertek:016x}"


def mintakep(szelesseg: int, magassag: int) -> np.ndarray:
    y, x = np.indices((magassag, szelesseg), dtype=np.uint32)
    return np.stack(
        (
            (x * 41 + y * 23 + 19) % 256,
            (x * 13 + y * 67 + 83) % 256,
            (x * 97 + y * 31 + 7) % 256,
        ),
        axis=-1,
    ).astype(np.uint8)


def fokusz3884() -> None:
    # Sor vége: a négyes csoportokon túli oszlopok saját értékkel.
    esetek = [(w, 3, 0.5, 0.5, 50.0) for w in (1, 2, 3, 5, 6, 7, 9, 11)]
    # Kis kép szélső fókusszal, és 16.16 mintavétel szélesebb képen.
    esetek += [
        (1, 1, 0.0, 0.0, 100.0),
        (3, 2, 1.0, 1.0, 100.0),
        (2, 3, 0.0, 1.0, 100.0),
        (7, 5, 1.0, 0.0, 100.0),
        (7, 5, 0.5, 0.5, 0.0),
        (13, 9, 0.0, 0.0, 50.0),
        (13, 9, 1.0, 1.0, 50.0),
        (120, 3, 1.0, 0.5, 50.0),
        (120, 3, 0.0, 0.5, 50.0),
        (13, 120, 0.5, 1.0, 50.0),
    ]
    for szelesseg, magassag, x, y, impact in esetek:
        ki = zoom_blur(mintakep(szelesseg, magassag), x, y, impact)
        SOROK.append(f"mag3884b {szelesseg} {magassag} {x} {y} {impact} {fnv(ki)}")


def zaj3736() -> None:
    szurke = noise_layer(1, 6, 30, 0, 180, True)
    SOROK.append("zajszurke3736 " + " ".join(str(int(v)) for v in szurke[0, :, 0]))
    vagott = noise_layer(1, 6, 30, 250, 300, False)
    SOROK.append("zajvagott3736 " + " ".join(str(int(v)) for v in vagott.reshape(-1)))
    maszk = noise_layer(1, 6, 30, 0, 180, False, channel_options=5)
    SOROK.append("zajmaszk3736 " + " ".join(str(int(v)) for v in maszk.reshape(-1)))
    szelek = noise_layer(40, 50, 5, 235, 255, True)
    SOROK.append(
        f"zajszelek3736 {int(szelek.min())} {int(szelek.max())} {fnv(szelek)}"
    )
    for szurke_ag in (False, True):
        reteg = noise_layer(25, 28, 7, 10, 30, szurke_ag)
        SOROK.append(f"zaj700b {int(szurke_ag)} {fnv(reteg)}")
    for also, felso in ((200, 100), (-5, 100)):
        try:
            noise_layer(2, 2, 1, also, felso, True)
            SOROK.append(f"zajhibas3736 {also} {felso} rendben")
        except ValueError:
            SOROK.append(f"zajhibas3736 {also} {felso} hiba")


FORRAS_W, FORRAS_H, SAV, SAV_X, SAV_Y, SAV_DELTA = 80, 60, 3, 30, 22, 18
LANCOK = (
    "Border=1,20,5,0,000000,ffffff,0",
    "MuseumMatte=1,25,40,1a0e03,f0eae4",
    "DropShadow=1,4,90,10,000000,ffffff,30",
    "Polaroid=1,5,e2e2e2",
    "Cinemascope=1",
    "RoundedEdges=1",
)


def forras(sav: str | None) -> np.ndarray:
    fuggoleges = np.linspace(30, 220, FORRAS_H, dtype=np.float32)[:, None]
    vizszintes = np.linspace(-20, 20, FORRAS_W, dtype=np.float32)[None, :]
    szurke = np.clip(fuggoleges + vizszintes, 0, 255).astype(np.uint8)
    kep = np.dstack([szurke, szurke, szurke])
    if sav == "vizszintes":
        resz = kep[SAV_Y : SAV_Y + SAV, :]
        kep[SAV_Y : SAV_Y + SAV, :] = np.clip(resz.astype(np.int16) + SAV_DELTA, 0, 255)
    elif sav == "fuggoleges":
        resz = kep[:, SAV_X : SAV_X + SAV]
        kep[:, SAV_X : SAV_X + SAV] = np.clip(resz.astype(np.int16) + SAV_DELTA, 0, 255)
    return kep


def profil_kozep(profil: np.ndarray) -> float:
    suly = np.clip(profil - np.percentile(profil, 60), 0.0, None)
    return float((np.arange(suly.size) * suly).sum() / suly.sum())


def mert_kozepvonal(lanc: str, sav: str) -> float:
    ops = parse_filters(lanc)
    vel = apply_filters(forras(sav), ops).image.astype(np.float64)
    nelkul = apply_filters(forras(None), ops).image.astype(np.float64)
    elteres = np.abs(vel - nelkul).sum(axis=2)
    return profil_kozep(elteres.sum(axis=1) if sav == "vizszintes" else elteres.sum(axis=0))


def keret3166() -> None:
    for index, lanc in enumerate(LANCOK):
        ops = parse_filters(lanc)
        geo = keret_geometria(ops, FORRAS_W, FORRAS_H)
        hely = tartalom_elhelyezes(geo, FORRAS_W, FORRAS_H)
        matrix = " ".join(repr(v) for sor in geo.matrix for v in sor)
        SOROK.append(
            f"keretgeo3166 {index} {geo.szelesseg} {geo.magassag} {matrix} "
            f"{hely.kozep_x!r} {hely.kozep_y!r} {hely.szelesseg!r} "
            f"{hely.magassag!r} {hely.szog!r} "
            f"{mert_kozepvonal(lanc, 'fuggoleges')!r} "
            f"{mert_kozepvonal(lanc, 'vizszintes')!r}"
        )
    # Két keret egymás után, keret nélküli és üres lánc, vágás utáni méret.
    kulon = (
        "Border=1,20,5,0,000000,ffffff,0;Border=1,10,0,0,000000,ffffff,0",
        "sepia=1;",
        "",
        "crop64=1,3fff3fffbfffbfff;Border=1,20,5,0,000000,ffffff,0",
    )
    for index, lanc in enumerate(kulon):
        ops = parse_filters(lanc)
        geo = keret_geometria(ops, FORRAS_W, FORRAS_H)
        matrix = " ".join(repr(v) for sor in geo.matrix for v in sor)
        SOROK.append(f"keretkulon3166 {index} {geo.szelesseg} {geo.magassag} {matrix}")
    for szog in (0.0, 5.0, 10.0, -10.0):
        geo = keret_geometria(parse_filters(f"Polaroid=1,{szog},e2e2e2"), 400, 300)
        matrix = " ".join(repr(v) for sor in geo.matrix for v in sor)
        SOROK.append(f"polaroid3166 {szog} {geo.szelesseg} {geo.magassag} {matrix}")


def atmeret4188() -> None:
    # A próba fájl simított esete: 2x2 forrás 3x3 célra, Mitchell ág.
    forras_kep = np.repeat(
        np.array([[0, 60], [120, 255]], dtype=np.uint8)[..., None], 3, axis=2
    )
    ki = resize_image(forras_kep, 3, 3, smoothing=True)
    SOROK.append("simitott4188 " + " ".join(str(int(v)) for v in ki[:, :, 0].reshape(-1)))
    for sw, sh, w, h in (
        (5, 3, 3, 2),
        (4, 2, 7, 5),
        (8, 6, 4, 3),
        (5, 3, 8, 6),
        (8, 6, 8, 9),
        (3, 3, 5, 2),
        (16, 12, 7, 5),
        (7, 5, 16, 12),
    ):
        kep = np.arange(sh * sw * 3, dtype=np.uint8).reshape(sh, sw, 3)
        ki = resize_image(kep, w, h, smoothing=True)
        elso = " ".join(str(int(v)) for v in ki[0, 0])
        SOROK.append(f"simitottmeret4188 {sw} {sh} {w} {h} {fnv(ki)} {elso}")


if __name__ == "__main__":
    fokusz3884()
    zaj3736()
    keret3166()
    atmeret4188()
    cel = Path(__file__).with_name("effekt_proba_1114b_elvaras.txt")
    cel.write_text("\n".join(SOROK) + "\n", encoding="utf-8")
    print(f"{cel.name}: {len(SOROK)} sor")
