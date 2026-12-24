#!/usr/bin/env python3
"""A vízjeles export PicasaPy-kimenete a PicaRust képponthű összevetéséhez (#785).

Futtatás (a PicasaPy forrásával):
  python3 crates/pr-app/tests/vizjel_picasapy.py \
      --picasapy "$HOME/.local/share/picarust-merce/picasapy" \
      --kimenet crates/pr-app/referencia/picasapy-vizjel
"""

from __future__ import annotations

import argparse
import os
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image


def alapertelmezett_picasapy() -> Path:
    kornyezeti = os.environ.get("PICASAPY_ROOT")
    if kornyezeti:
        return Path(kornyezeti)
    return Path.home() / ".local/share/picarust-merce/picasapy"


def szintetikus_kep(szel: int, mag: int) -> np.ndarray:
    x = np.arange(szel, dtype=np.int32)[None, :]
    y = np.arange(mag, dtype=np.int32)[:, None]
    r = (x * 60 // max(1, szel)).astype(np.uint8)
    g = (y * 80 // max(1, mag)).astype(np.uint8)
    b = (64 + (x + y) * 60 // max(1, szel + mag)).astype(np.uint8)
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
    from picasapy.export.export_models import ExportItem
    from picasapy.export.export_settings import ExportSettings
    from picasapy.export.exporter import export_photos

    kapcsolok.kimenet.mkdir(parents=True, exist_ok=True)
    forras_ut = kapcsolok.kimenet / "forras.png"
    alacsony_ut = kapcsolok.kimenet / "forras_alacsony.png"
    Image.fromarray(szintetikus_kep(1000, 750), "RGB").save(forras_ut)
    Image.fromarray(szintetikus_kep(200, 24), "RGB").save(alacsony_ut)

    with tempfile.TemporaryDirectory(prefix="vizjel-meres-") as ideiglenes:
        gyoker = Path(ideiglenes)
        cel_eredeti = gyoker / "eredeti"
        cel_atmeretezett = gyoker / "atmeretezett"
        cel_alacsony = gyoker / "alacsony"

        be_eredeti = ExportSettings(max_dimension=None, jpeg_quality=85, watermark_text="PicaPy 2026")
        be_atmeretezett = ExportSettings(max_dimension=400, jpeg_quality=85, watermark_text="PicaPy 2026")

        j1 = export_photos([ExportItem(source=forras_ut)], cel_eredeti, be_eredeti)
        j2 = export_photos([ExportItem(source=forras_ut)], cel_atmeretezett, be_atmeretezett)
        j3 = export_photos([ExportItem(source=alacsony_ut)], cel_alacsony, be_eredeti)

        for nev, jelentes in [("eredeti", j1), ("atmeretezett", j2), ("alacsony", j3)]:
            if jelentes.failed:
                raise RuntimeError(f"PicaPy export hiba ({nev}): {jelentes.reasons}")

        (kapcsolok.kimenet / "eredeti.jpg").write_bytes(j1.exported[0].read_bytes())
        (kapcsolok.kimenet / "atmeretezett.jpg").write_bytes(j2.exported[0].read_bytes())
        (kapcsolok.kimenet / "alacsony.jpg").write_bytes(j3.exported[0].read_bytes())

    print(f"Kész: {kapcsolok.kimenet}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
