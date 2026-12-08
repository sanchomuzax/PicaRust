"""A PicasaPy Időrend kártyáit méri ki egy mintaképtáron (#380).

A mérő a valódi PicasaPy indexépítést (`sync_tree`) és a valódi
`TimelineController._do_reload` kártyaépítést futtatja; a sávpontokat a
`timeline_dot_positions`, a húzás célkártyáját a `slider_index` adja. A kimenetet az
`idorend_kartyak_meres.tsv` rögzíti, a Rust-teszt ugyanezt a képtárat építi fel és veti össze.

Az Időrend megnyitásának ideje rögzített, a fájlidők déli UTC időpontok, így a napok és a
hónapok az időzónától függetlenek.

Futtatás:
    TZ=UTC PICASAPY_ROOT=<PicasaPy mérőpillanatkép> PYTHONDONTWRITEBYTECODE=1 \
        TMPDIR=<munkafa>/.tmp python idorend_kartyak_meres.py > idorend_kartyak_meres.tsv
"""

from __future__ import annotations

import hashlib
import io
import os
import sys
import tempfile
from datetime import date, datetime, timezone
from pathlib import Path
from xml.etree import ElementTree

GYOKER = Path(os.environ["PICASAPY_ROOT"]).expanduser().resolve()
sys.path.insert(0, str(GYOKER / "src"))

from PIL import Image  # noqa: E402
from PySide6.QtCore import QCoreApplication, QLocale, QTranslator  # noqa: E402

from picasapy.app import timeline_controller  # noqa: E402
from picasapy.index import open_index, sync_tree  # noqa: E402
from picasapy.timeline_motion import slider_index, timeline_dot_positions  # noqa: E402

NYITAS = datetime(2026, 12, 8, 12, 0)

#: (útvonal, fájlidő UTC)
KEPEK = (
    ("a_nyaralas/n1.jpg", (2025, 6, 14)),
    ("a_nyaralas/n2.jpg", (2025, 7, 1)),
    ("b_kert/k1.jpg", (2024, 3, 2)),
    ("b_kert/k2.jpg", (2019, 1, 10)),
    ("b_kert/k3.jpg", (2026, 2, 10)),
    ("c_tel/exif.jpg", (2026, 5, 5)),
    ("d_azonos/d1.jpg", (2024, 3, 2)),
    ("e_friss/f1.jpg", (2099, 1, 15)),
)

#: mappa -> `.picasa.ini`
INIK = {
    "a_nyaralas": (
        "[Picasa]\ndate=36892.500000\n"
        "[.album:nyar]\nname=Nyári album\ntoken=nyar\n"
        "[.album:ures]\nname=Üres album\ntoken=ures\n"
        "[n1.jpg]\nalbums=nyar\nstar=yes\n"
    ),
    "b_kert": "[k2.jpg]\nhidden=yes\nalbums=nyar\n",
    "d_azonos": "[.album:egyez]\nname=Aaa album\ntoken=egyez\n[d1.jpg]\nalbums=egyez\n",
}

EXIF_KEP = "c_tel/exif.jpg"
EXIF_IDO = "2025:01:20 10:30:00"
HUZASOK = (0.0, 0.2, 0.45, 0.6, 0.8, 1.0)


def jpeg(exif_ido: str | None) -> bytes:
    puffer = io.BytesIO()
    kep = Image.new("RGB", (8, 8), (90, 120, 150))
    if exif_ido is None:
        kep.save(puffer, "JPEG")
    else:
        exif = Image.Exif()
        exif.get_ifd(0x8769)[0x9003] = exif_ido
        kep.save(puffer, "JPEG", exif=exif)
    return puffer.getvalue()


def keptarat_epit(gyoker: Path) -> bytes:
    exif_bajtok = jpeg(EXIF_IDO)
    for ut, (ev, honap, nap) in KEPEK:
        fajl = gyoker / ut
        fajl.parent.mkdir(parents=True, exist_ok=True)
        fajl.write_bytes(exif_bajtok if ut == EXIF_KEP else jpeg(None))
        ido = int(datetime(ev, honap, nap, 12, tzinfo=timezone.utc).timestamp())
        os.utime(fajl, (ido, ido))
    for mappa, tartalom in INIK.items():
        (gyoker / mappa / ".picasa.ini").write_text(tartalom, encoding="utf-8")
    return exif_bajtok


class TsFordito(QTranslator):
    """A magyar `.ts` fordításai; a mérőpillanatképben nincs lefordított `.qm`."""

    def __init__(self, ts: Path) -> None:
        super().__init__()
        self._szovegek = {
            (kontextus.findtext("name"), uzenet.findtext("source")): uzenet.findtext(
                "translation"
            )
            for kontextus in ElementTree.parse(ts).getroot().iter("context")
            for uzenet in kontextus.iter("message")
        }

    def isEmpty(self) -> bool:
        return False

    def translate(self, kontextus, forras, megkulonboztetes=None, n=-1) -> str:
        return self._szovegek.get((kontextus, forras)) or forras


class NemaSzolgaltato:
    def register_photos(self, records) -> None:
        return None


def kartyak(gyoker: Path, adatbazis: Path) -> list[dict]:
    with open_index(adatbazis) as conn:
        sync_tree(conn, gyoker)
    vezerlo = timeline_controller.TimelineController(adatbazis, NemaSzolgaltato())
    vezerlo._timeline_opened_at = NYITAS
    vezerlo._do_reload()
    return vezerlo.collections


def azonosito(kartya: dict, gyoker: Path) -> str:
    if kartya["kind"] == "folder":
        return f"folder:{Path(kartya['folderPath']).relative_to(gyoker).as_posix()}"
    return kartya["collectionId"]


def sorok(gyujtemenyek: list[dict], gyoker: Path, exif_bajtok: bytes) -> list[str]:
    aranyok = [k["sliderPosition"] for k in gyujtemenyek]
    kimenet = [
        f"exif\t{exif_bajtok.hex()}",
        f"nyitas\t{NYITAS.isoformat()}",
        f"savvegek\t{gyujtemenyek[0]['firstDateLabel']}\t{gyujtemenyek[0]['lastDateLabel']}",
    ]
    for kartya in gyujtemenyek:
        kimenet.append(
            "\t".join(
                (
                    "kartya",
                    azonosito(kartya, gyoker),
                    kartya["name"],
                    date.fromordinal(kartya["dateValue"]).isoformat(),
                    kartya["dateLabel"],
                    str(kartya["count"]),
                    f"{kartya['sliderPosition']:.9f}",
                    Path(kartya["firstPhotoPath"]).relative_to(gyoker).as_posix(),
                )
            )
        )
    for pont in timeline_dot_positions(
        aranyok,
        x_start=0,
        track_span_minus_four=240,
        dot_width=7,
        y_top=28,
        track_spacing=0,
        dot_height=10,
    ):
        if pont["draw"]:
            kimenet.append(f"pont\t{pont['x']}\t{pont['y']}")
    kimenet.extend(f"huzas\t{arany}\t{slider_index(aranyok, arany)}" for arany in HUZASOK)
    return kimenet


def main() -> None:
    forras = Path(timeline_controller.__file__).resolve()
    if not forras.is_relative_to(GYOKER):
        raise SystemExit(f"a PicasaPy nem a PICASAPY_ROOT alól töltődött be: {forras}")
    app = QCoreApplication.instance() or QCoreApplication([])
    QLocale.setDefault(QLocale(QLocale.Language.Hungarian))
    forditas = TsFordito(GYOKER / "src/picasapy/app/i18n/picasapy_hu.ts")
    app.installTranslator(forditas)
    with tempfile.TemporaryDirectory() as ideiglenes:
        gyoker = Path(ideiglenes).resolve() / "keptar"
        exif_bajtok = keptarat_epit(gyoker)
        gyujtemenyek = kartyak(gyoker, Path(ideiglenes) / "index.db")
        ujjlenyomat = hashlib.sha256(forras.read_bytes()).hexdigest()
        fejlec = f"# PicasaPy timeline_controller.py SHA-256: {ujjlenyomat}"
        sys.stdout.write("\n".join([fejlec, *sorok(gyujtemenyek, gyoker, exif_bajtok)]) + "\n")


if __name__ == "__main__":
    main()
