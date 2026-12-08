"""A PicasaPy Időrend gyűjteményépítésének mérése a #313 bemeneti tesztjeihez.

Összeveti a `TimelineController._collections_to_qml` futtatott eredményét az azonos
dátumú mappa, felhasználói album, arcalbum, virtuális album, valamint az üres és
`root` nevű sorok mintáján.

Futtatás:
    python3 -B idorend_bemenet_meres.py --picasapy-root <PicasaPy gyökér>
"""

from __future__ import annotations

import argparse
import hashlib
import os
import sys
from dataclasses import dataclass
from datetime import date, datetime
from pathlib import Path


@dataclass(frozen=True)
class FotoMinta:
    folder_path: str
    name: str
    datum: datetime | None


@dataclass(frozen=True)
class AlbumMinta:
    token: str
    name: str | None
    timeline_date: str | None
    photo_count: int


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="PicasaPy #313 Időrend-bemenet mérés")
    parser.add_argument(
        "--picasapy-root",
        default=os.environ.get("PICASAPY_ROOT"),
        help="A PicasaPy forrás gyökérmappája (alapérték: PICASAPY_ROOT)",
    )
    args = parser.parse_args()
    if not args.picasapy_root:
        parser.error("Add meg a --picasapy-root opciót vagy a PICASAPY_ROOT változót")
    return args


def main() -> None:
    args = parse_args()
    gyoker = Path(args.picasapy_root).expanduser().resolve()
    sys.path.insert(0, str(gyoker / "src"))

    from picasapy.app import timeline_controller
    from PySide6.QtCore import QLocale

    forras = Path(timeline_controller.__file__).resolve()
    if not forras.is_relative_to(gyoker):
        raise SystemExit(f"A PicasaPy nem a várt gyökérből töltődött be: {forras}")
    ujjlenyomat = hashlib.sha256(forras.read_bytes()).hexdigest()

    class MertVezerlo(timeline_controller.TimelineController):
        @staticmethod
        def _exif_date(record: FotoMinta) -> datetime | None:
            return record.datum

        @staticmethod
        def _date_label(value: date | datetime | None, locale: QLocale) -> str:
            return value.isoformat() if value is not None else ""

        @staticmethod
        def _photo_path(photo: FotoMinta) -> str:
            return f"{photo.folder_path}/{photo.name}"

        @staticmethod
        def _photo_to_qml(photo: FotoMinta) -> dict:
            return {"path": MertVezerlo._photo_path(photo)}

    korai = datetime(2023, 1, 10, 8, 0, 0)  # noqa: DTZ001
    kozos = datetime(2024, 5, 15, 10, 0, 0)  # noqa: DTZ001
    kozos_iso = kozos.isoformat()

    fotok = (
        FotoMinta("/keptar/Zeta", "z.jpg", kozos),
        FotoMinta("/keptar/Alpha", "a.jpg", kozos),
        FotoMinta("/keptar/Korai", "k.jpg", korai),
        FotoMinta("", "u.jpg", kozos),
        FotoMinta("/keptar/root", "r.jpg", kozos),
    )

    albumok = (
        (
            AlbumMinta("]facealbum:zoli", "Zoli", kozos_iso, 2),
            (FotoMinta("/keptar/Alpha", "z1.jpg", kozos), FotoMinta("/keptar/Alpha", "z2.jpg", kozos)),
        ),
        (
            AlbumMinta("]facealbum:anna", "Anna", kozos_iso, 3),
            (
                FotoMinta("/keptar/Alpha", "a1.jpg", kozos),
                FotoMinta("/keptar/Alpha", "a2.jpg", kozos),
                FotoMinta("/keptar/Alpha", "a3.jpg", kozos),
            ),
        ),
        (
            AlbumMinta("]album:u1", "Alpha Album", kozos_iso, 1),
            (FotoMinta("/keptar/Alpha", "u1.jpg", kozos),),
        ),
        (
            AlbumMinta("]updated", "Recently Updated", None, 1),
            (FotoMinta("/keptar/Alpha", "upd.jpg", kozos),),
        ),
        (
            AlbumMinta("]album:ures_nev", "", kozos_iso, 1),
            (FotoMinta("/keptar/Alpha", "un.jpg", kozos),),
        ),
        (
            AlbumMinta("]album:root_nev", "root", kozos_iso, 1),
            (FotoMinta("/keptar/Alpha", "rn.jpg", kozos),),
        ),
        (
            AlbumMinta("]album:ures_tag", "Empty Album", kozos_iso, 0),
            (),
        ),
    )

    vezerlo = MertVezerlo(db_path=None, provider=None)
    vezerlo._timeline_opened_at = kozos
    kartyak = vezerlo._collections_to_qml(fotok, QLocale(), albumok)

    sorok = [
        f"# PicasaPy timeline_controller.py SHA-256: {ujjlenyomat}",
        "hely\tcollectionId\tkind\tname\tdateLabel\tcount",
    ]
    for index, kartya in enumerate(kartyak):
        sorok.append(
            f"{index}\t{kartya['collectionId']}\t{kartya['kind']}\t"
            f"{kartya['name']}\t{kartya['dateLabel']}\t{kartya['count']}"
        )
    sys.stdout.write("\n".join(sorok) + "\n")


if __name__ == "__main__":
    main()
