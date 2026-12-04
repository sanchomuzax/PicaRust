"""Az eredeti Picasa mért dátumsávja mellé teszi a PicasaPy Időrendjének pozícióit.

A "spec" oszlopok a `docs/specs/picasa-idorend-bemutato-kutatas.md` 38.2.210 §6 szakaszában
rögzített mért vektorok (a valódi `0x007fc4c0` futtatása), betű szerint átírva. A mérő a
képletet nem írja újra. A PicasaPy oszlop a `TimelineController._collections_to_qml`
futtatott `sliderPosition` értéke.

Futtatás:
    PICASAPY_ROOT=<PicasaPy mérőpillanatkép> PYTHONDONTWRITEBYTECODE=1 python idorend_meres.py
"""

from __future__ import annotations

import hashlib
import os
import sys
from dataclasses import dataclass
from datetime import date, datetime, timedelta
from pathlib import Path

GYOKER = Path(os.environ["PICASAPY_ROOT"]).expanduser().resolve()
sys.path.insert(0, str(GYOKER / "src"))

from PySide6.QtCore import QLocale  # noqa: E402

from picasapy.app import timeline_controller  # noqa: E402

OLE_NULLA = datetime(1899, 12, 30)
DATUM_NELKUL = 949998.0
NINCS_PONT = "nincs pont"


@dataclass(frozen=True)
class MertEset:
    """Egy mért forgatókönyv: a bemeneti OLE-dátumok és az eredeti A tömbje."""

    nev: str
    bemenet: tuple[float, ...]
    mert_a: tuple[float, ...]


MERT_ESETEK = (
    MertEset(
        "havonta",
        (45748.1, 45778.1, 45809.1, 45839.1),
        (0.0, 3.433987, 6.899723, 10.33371),
    ),
    MertEset(
        "datum_nelkulivel",
        (46296.5, 45748.2, 46296.9, 45748.7, 46309.3, DATUM_NELKUL),
        (0.0, 0.0, 6.308098, 6.308098, 6.308098, 20.022354),
    ),
    MertEset(
        "azonos_honap",
        (46309.3217, 46309.3385, 46309.443, 46296.2),
        (0.0, 0.0, 0.0, 0.0),
    ),
)


@dataclass(frozen=True)
class FotoMinta:
    folder_path: str
    name: str
    datum: datetime | None


class MertVezerlo(timeline_controller.TimelineController):
    """A valódi kártyaépítést használja, a fájl- és adatbázishatárt helyettesíti."""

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


def datum(ole: float) -> datetime | None:
    return None if ole == DATUM_NELKUL else OLE_NULLA + timedelta(days=ole)


def mappanev(sorszam: int) -> str:
    return f"{sorszam:02d}"


def picasapy_poziciok(eset: MertEset) -> list[tuple[str, float]]:
    """A PicasaPy kártyái a saját sorrendjében: (mappanév, sliderPosition)."""
    fotok = tuple(
        FotoMinta(f"/meres/{mappanev(sorszam)}", "kep.jpg", datum(ole))
        for sorszam, ole in enumerate(eset.bemenet)
    )
    vezerlo = MertVezerlo(db_path=None, provider=None)
    kartyak = vezerlo._collections_to_qml(fotok, QLocale())
    return [(kartya["name"], kartya["sliderPosition"]) for kartya in kartyak]


def spec_poziciok(mert_a: tuple[float, ...]) -> list[str]:
    """A mért A tömb hányadosai; nulla utolsó elemnél az eredeti nem rajzol pontot."""
    utolso = mert_a[-1]
    if utolso == 0.0:
        return [NINCS_PONT] * len(mert_a)
    return [f"{ertek / utolso:.6f}" for ertek in mert_a]


def eset_sorai(eset: MertEset) -> list[str]:
    rendezett = sorted(enumerate(eset.bemenet), key=lambda par: par[1])
    picasapy = picasapy_poziciok(eset)
    vart_sorrend = [mappanev(sorszam) for sorszam, _ in rendezett]
    kapott_sorrend = [nev for nev, _ in picasapy]
    if kapott_sorrend != vart_sorrend:
        raise SystemExit(f"{eset.nev}: eltérő sorrend: {kapott_sorrend} != {vart_sorrend}")
    return [
        f"{eset.nev}\t{hely}\t{ole}\t{mert_a:.6f}\t{spec}\t{pozicio:.6f}"
        for hely, ((_, ole), mert_a, spec, (_, pozicio)) in enumerate(
            zip(rendezett, eset.mert_a, spec_poziciok(eset.mert_a), picasapy, strict=True)
        )
    ]


def main() -> None:
    forras = Path(timeline_controller.__file__).resolve()
    if not forras.is_relative_to(GYOKER):
        raise SystemExit(f"a PicasaPy nem a PICASAPY_ROOT alól töltődött be: {forras}")
    ujjlenyomat = hashlib.sha256(forras.read_bytes()).hexdigest()
    sorok = [
        f"# PicasaPy timeline_controller.py SHA-256: {ujjlenyomat}",
        "eset\thely\tbemenet_oadate\tspec_A_mért\tspec_pozíció\tPicasaPy_sliderPosition",
        *(sor for eset in MERT_ESETEK for sor in eset_sorai(eset)),
    ]
    sys.stdout.write("\n".join(sorok) + "\n")


if __name__ == "__main__":
    main()
