"""Az export szerkesztési láncának PicasaPy-kimenete a PicaRust összevetéséhez (#788).

Futtatás (a PicasaPy forrásával):
  python3 crates/pr-app/tests/export_lanc_picasapy.py \
      --picasapy "$HOME/.local/share/picarust-merce/picasapy" \
      --kimenet crates/pr-app/referencia/picasapy-export-lanc
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import tempfile
from pathlib import Path

import cv2
import numpy as np
from PIL import Image


def alapertelmezett_picasapy() -> Path:
    kornyezeti = os.environ.get("PICASAPY_ROOT")
    if kornyezeti:
        return Path(kornyezeti)
    return Path.home() / ".local/share/picarust-merce/picasapy"


def negyedes_kep(szel: int, mag: int) -> np.ndarray:
    """Aszimmetrikus négynegyedes színátmenet: minden negyed egyedi színnel és irányú mintával."""
    x = np.arange(szel, dtype=np.int32)[None, :]
    y = np.arange(mag, dtype=np.int32)[:, None]
    kep = np.zeros((mag, szel, 3), dtype=np.uint8)
    fel_x = szel // 2
    fel_y = mag // 2
    # bal felső: piros + vízszintes lépcső
    kep[:fel_y, :fel_x, 0] = 200 + (x[:, :fel_x] * 55 // max(1, fel_x))
    kep[:fel_y, :fel_x, 1] = 20 + (y[:fel_y, :] * 40 // max(1, fel_y))
    kep[:fel_y, :fel_x, 2] = 20
    # jobb felső: zöld + függőleges lépcső
    kep[:fel_y, fel_x:, 0] = 20
    kep[:fel_y, fel_x:, 1] = 190 + (y[:fel_y, :] * 65 // max(1, fel_y))
    kep[:fel_y, fel_x:, 2] = 30 + ((x[:, fel_x:] - fel_x) * 40 // max(1, szel - fel_x))
    # bal alsó: kék + finom átmenet
    kep[fel_y:, :fel_x, 0] = 20 + (x[:, :fel_x] * 50 // max(1, fel_x))
    kep[fel_y:, :fel_x, 1] = 30
    kep[fel_y:, :fel_x, 2] = 200 + ((y[fel_y:, :] - fel_y) * 55 // max(1, mag - fel_y))
    # jobb alsó: sárga
    kep[fel_y:, fel_x:, 0] = 220
    kep[fel_y:, fel_x:, 1] = 200 + ((x[:, fel_x:] - fel_x) * 50 // max(1, szel - fel_x))
    kep[fel_y:, fel_x:, 2] = 20 + ((y[fel_y:, :] - fel_y) * 40 // max(1, mag - fel_y))
    return kep


def fuggoleges_kep(szel: int, mag: int) -> np.ndarray:
    """Felül és alul eltérő színű minta lágy átmenettel a függőleges tükrözés próbájához."""
    x = np.arange(szel, dtype=np.float64)[None, :]
    y = np.arange(mag, dtype=np.float64)[:, None]
    # 0 a felső zónában (y < mag/3), 1 az alsóban (y > 2*mag/3), közötte sima átmenet
    t = np.clip((y - mag / 3.0) / max(1.0, mag / 3.0), 0.0, 1.0)
    felso_r = np.broadcast_to(235.0, (mag, szel))
    felso_g = np.broadcast_to(170.0 + x * 50.0 / max(1, szel), (mag, szel))
    felso_b = np.broadcast_to(30.0, (mag, szel))
    also_r = np.broadcast_to(20.0, (mag, szel))
    also_g = np.broadcast_to(90.0 + y * 40.0 / max(1, mag), (mag, szel))
    also_b = np.broadcast_to(215.0, (mag, szel))
    kep = np.stack(
        [
            felso_r * (1.0 - t) + also_r * t,
            felso_g * (1.0 - t) + also_g * t,
            felso_b * (1.0 - t) + also_b * t,
        ],
        axis=2,
    )
    return np.clip(np.round(kep), 0, 255).astype(np.uint8)


def szemcse_kep(szel: int, mag: int) -> np.ndarray:
    """Középtónusú sima színátmenet, ahol a filmszemcse jól mérhető."""
    x = np.arange(szel, dtype=np.int32)[None, :]
    y = np.arange(mag, dtype=np.int32)[:, None]
    r = (96 + x * 64 // max(1, szel)).astype(np.uint8)
    g = (96 + y * 64 // max(1, mag)).astype(np.uint8)
    b = (112 + (x + y) * 32 // max(1, szel + mag)).astype(np.uint8)
    return np.stack(
        [np.broadcast_to(r, (mag, szel)), np.broadcast_to(g, (mag, szel)), np.broadcast_to(b, (mag, szel))],
        axis=2,
    ).copy()


def main() -> int:
    ertelmezo = argparse.ArgumentParser(description=__doc__)
    ertelmezo.add_argument("--picasapy", type=Path, default=alapertelmezett_picasapy())
    ertelmezo.add_argument("--kimenet", type=Path, required=True)
    kapcsolok = ertelmezo.parse_args()

    sys.path.insert(0, str(kapcsolok.picasapy / "src"))
    from picasapy.app.save_render import _render_for_save
    from picasapy.export.export_models import ExportItem
    from picasapy.export.export_settings import ExportSettings
    from picasapy.export.exporter import export_photos

    kapcsolok.kimenet.mkdir(parents=True, exist_ok=True)
    forras_negyedes = kapcsolok.kimenet / "forras_negyedes.png"
    forras_fuggoleges = kapcsolok.kimenet / "forras_fuggoleges.png"
    forras_atmeretezett = kapcsolok.kimenet / "forras_atmeretezett.png"
    forras_szemcse = kapcsolok.kimenet / "forras_szemcse.png"
    forras_erintetlen = kapcsolok.kimenet / "forras_erintetlen.jpg"

    Image.fromarray(negyedes_kep(64, 48), "RGB").save(forras_negyedes)
    Image.fromarray(fuggoleges_kep(64, 48), "RGB").save(forras_fuggoleges)
    Image.fromarray(negyedes_kep(240, 180), "RGB").save(forras_atmeretezett)
    Image.fromarray(szemcse_kep(96, 72), "RGB").save(forras_szemcse)
    Image.fromarray(negyedes_kep(120, 90), "RGB").save(
        forras_erintetlen, format="JPEG", quality=90, subsampling=2
    )

    ini_tartalom = (
        "[forras_negyedes.png]\n"
        "filters=crop64=1,00000000ffffffff;sepia=1;\n"
        "crop=rect64(000000008000ffff)\n"
        "rotate=rotate(1)\n"
        "flipped=flipped(1)\n"
        "[forras_fuggoleges.png]\n"
        "flipped=flipped(2)\n"
        "[forras_atmeretezett.png]\n"
        "filters=crop64=1,00000000ffffffff;sepia=1;\n"
        "crop=rect64(000000008000ffff)\n"
        "rotate=rotate(1)\n"
        "flipped=flipped(2)\n"
        "[szemcse_1.png]\n"
        "filters=grain=1;\n"
        "[szemcse_2.png]\n"
        "filters=grain=1;\n"
        "[forras_erintetlen.jpg]\n"
        "star=yes\n"
    )
    (kapcsolok.kimenet / "ini.txt").write_text(ini_tartalom, encoding="utf-8")

    with tempfile.TemporaryDirectory(prefix="export-lanc-meres-") as ideiglenes:
        gyoker = Path(ideiglenes)
        forras = gyoker / "forras"
        forras.mkdir()
        for nev in (
            "forras_negyedes.png",
            "forras_fuggoleges.png",
            "forras_atmeretezett.png",
            "forras_erintetlen.jpg",
        ):
            shutil.copy2(kapcsolok.kimenet / nev, forras / nev)
        shutil.copy2(forras_szemcse, forras / "szemcse_1.png")
        shutil.copy2(forras_szemcse, forras / "szemcse_2.png")
        (forras / ".picasa.ini").write_text(ini_tartalom, encoding="utf-8")

        be_alap = ExportSettings(max_dimension=None, jpeg_quality=85)
        be_auto = ExportSettings(max_dimension=None, jpeg_quality=85, quality_automatic=True)
        be_meret = ExportSettings(max_dimension=100, jpeg_quality=85)

        j_erintetlen = export_photos(
            [ExportItem(source=forras / "forras_erintetlen.jpg")],
            gyoker / "cel_erintetlen",
            be_auto,
        )
        j_szerkesztett = export_photos(
            [
                ExportItem(
                    source=forras / "forras_negyedes.png",
                    filters="crop64=1,00000000ffffffff;sepia=1;",
                    rotate_steps=1,
                    flip_flags=1,
                ),
                ExportItem(
                    source=forras / "forras_fuggoleges.png",
                    flip_flags=2,
                ),
            ],
            gyoker / "cel_szerkesztett",
            be_alap,
        )
        j_atmeretezett = export_photos(
            [
                ExportItem(
                    source=forras / "forras_atmeretezett.png",
                    filters="crop64=1,00000000ffffffff;sepia=1;",
                    rotate_steps=1,
                    flip_flags=2,
                )
            ],
            gyoker / "cel_atmeretezett",
            be_meret,
        )
        j_szemcse = export_photos(
            [
                ExportItem(source=forras / "szemcse_1.png", filters="grain=1;"),
                ExportItem(source=forras / "szemcse_2.png", filters="grain=1;"),
            ],
            gyoker / "cel_szemcse",
            be_alap,
        )
        j_szemcse_ketto = export_photos(
            [
                ExportItem(source=forras / "szemcse_1.png", filters="grain=1;grain2=1;"),
                ExportItem(source=forras / "szemcse_2.png", filters="grain=1;"),
            ],
            gyoker / "cel_szemcse_ketto",
            be_alap,
        )

        for nev, j in [
            ("erintetlen", j_erintetlen),
            ("szerkesztett", j_szerkesztett),
            ("atmeretezett", j_atmeretezett),
            ("szemcse", j_szemcse),
            ("szemcse_ketto", j_szemcse_ketto),
        ]:
            if j.failed:
                raise RuntimeError(f"PicaPy export hiba ({nev}): {j.reasons}")

        (kapcsolok.kimenet / "erintetlen.jpg").write_bytes(j_erintetlen.exported[0].read_bytes())
        (kapcsolok.kimenet / "szerkesztett.jpg").write_bytes(j_szerkesztett.exported[0].read_bytes())
        (kapcsolok.kimenet / "fuggoleges.jpg").write_bytes(j_szerkesztett.exported[1].read_bytes())
        (kapcsolok.kimenet / "atmeretezett.jpg").write_bytes(j_atmeretezett.exported[0].read_bytes())
        (kapcsolok.kimenet / "szemcse_1.jpg").write_bytes(j_szemcse.exported[0].read_bytes())
        (kapcsolok.kimenet / "szemcse_2.jpg").write_bytes(j_szemcse.exported[1].read_bytes())
        (kapcsolok.kimenet / "szemcse_3.jpg").write_bytes(j_szemcse_ketto.exported[1].read_bytes())

        masolat_bgr = _render_for_save(
            forras / "forras_negyedes.png",
            1,
            "crop64=1,00000000ffffffff;sepia=1;",
            flip_flags=1,
        )
        masolat_rgb = cv2.cvtColor(masolat_bgr, cv2.COLOR_BGR2RGB)
        Image.fromarray(masolat_rgb, "RGB").save(
            kapcsolok.kimenet / "masolat.jpg", format="JPEG", quality=95, subsampling=2
        )

    print(f"Kész: {kapcsolok.kimenet}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
