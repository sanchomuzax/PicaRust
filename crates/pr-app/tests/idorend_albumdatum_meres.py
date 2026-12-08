"""A PicasaPy rögzített Időrend-albumdátumát és a kártyák névsorrendjét méri ki (#404).

Ugyanazon a mintaképtáron három lépés fut, mindegyik a valódi PicasaPy indexépítésével
(`sync_tree`) és kártyaépítésével (`TimelineController._do_reload`). A lépések csak a
`.picasa.ini` fájlokban térnek el. A kimenetben a `rogzitett` sorok az `album_timeline_dates`
tábla tartalma, a `kartya` sorok a kártyák a PicasaPy sorrendjében.

Az Időrend megnyitásának ideje rögzített, a fájlidők déli UTC időpontok.

Futtatás:
    TZ=UTC PICASAPY_ROOT=<PicasaPy mérőpillanatkép> PYTHONDONTWRITEBYTECODE=1 \
        TMPDIR=<munkafa>/.tmp python idorend_albumdatum_meres.py > idorend_albumdatum_meres.tsv
"""

from __future__ import annotations

import hashlib
import io
import os
import sys
import tempfile
from datetime import date, datetime, timezone
from pathlib import Path

GYOKER = Path(os.environ["PICASAPY_ROOT"]).expanduser().resolve()
sys.path.insert(0, str(GYOKER / "src"))

from PIL import Image  # noqa: E402
from PySide6.QtCore import QCoreApplication  # noqa: E402

from picasapy.app import timeline_controller  # noqa: E402
from picasapy.index import open_index, sync_tree  # noqa: E402
from picasapy.index import sync_photos  # noqa: E402

NYITAS = datetime(2026, 12, 8, 12, 0)
EXIF_KEP = "b_regi/exif.jpg"
EXIF_IDO = "2016:05:04 08:09:10"

#: (útvonal, fájlidő UTC)
KEPEK = (
    ("a_uj/uj.jpg", (2024, 6, 15)),
    ("b_regi/regi.jpg", (2018, 3, 10)),
    (EXIF_KEP, (2025, 8, 20)),
    ("c_rejtett/titok.jpg", (2012, 1, 2)),
)

#: azonos dátumú albumok: (token, név); a tokenek sorrendje a nevek kisbetűs sorrendje ellen szól
NEVPAROK = (
    ("t1", "Straße"),
    ("t2", "STRASSE"),
    ("t3", "Maße"),
    ("t4", "MASSZ"),
    ("t5", "ﬁlm"),
    ("t6", "FILZ"),
    ("t7", "ΟΔΟΣ"),
    ("t8", "οδοσ"),
)


def definicio(token: str, nev: str) -> str:
    return f"[.album:{token}]\nname={nev}\ntoken={token}\n"


def inik(lepes: int) -> dict[str, str]:
    """mappa -> `.picasa.ini` az adott lépésben."""
    paros = ",".join(token for token, _ in NEVPAROK)
    albumok = [("bovul", "Bővülő"), ("kesobb", "Később"), ("exif", "Felvétel"),
               ("rejtett", "Rejtettel")]
    if lepes != 2:
        albumok.append(("torolt", "Törölt"))
    uj_tagja = {
        1: ["bovul", "exif", "rejtett", "torolt"],
        2: ["bovul", "exif", "rejtett", "torolt", "kesobb"],
        3: ["exif", "rejtett", "kesobb"],
    }[lepes]
    regi_tagja = {1: [], 2: ["bovul", "kesobb"], 3: ["bovul", "kesobb", "torolt"]}[lepes]
    exif_tagja = {1: ["exif"], 2: ["exif", "bovul"], 3: ["exif", "bovul", "kesobb"]}[lepes]
    b_regi = f"[exif.jpg]\nalbums={','.join(exif_tagja)}\n"
    if regi_tagja:
        b_regi += f"[regi.jpg]\nalbums={','.join(regi_tagja)}\n"
    return {
        "a_uj": "".join(definicio(*album) for album in [*albumok, *NEVPAROK])
        + f"[uj.jpg]\nalbums={','.join(uj_tagja)},{paros}\n",
        "b_regi": b_regi,
        "c_rejtett": "[Picasa]\nP2category=Hidden Folders\n[titok.jpg]\nalbums=rejtett\n",
    }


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


def ido(ev: int, honap: int, nap: int) -> int:
    return int(datetime(ev, honap, nap, 12, tzinfo=timezone.utc).timestamp())


def keptarat_epit(gyoker: Path) -> bytes:
    exif_bajtok = jpeg(EXIF_IDO)
    for ut, nap in KEPEK:
        fajl = gyoker / ut
        fajl.parent.mkdir(parents=True, exist_ok=True)
        fajl.write_bytes(exif_bajtok if ut == EXIF_KEP else jpeg(None))
        os.utime(fajl, (ido(*nap), ido(*nap)))
    return exif_bajtok


def inikat_ir(gyoker: Path, lepes: int) -> None:
    for mappa, tartalom in inik(lepes).items():
        fajl = gyoker / mappa / ".picasa.ini"
        fajl.write_text(tartalom, encoding="utf-8")
        os.utime(fajl, (ido(2026, 1, lepes), ido(2026, 1, lepes)))


class NemaSzolgaltato:
    def register_photos(self, records) -> None:
        return None


def azonosito(kartya: dict, gyoker: Path) -> str:
    if kartya["kind"] == "folder":
        return f"folder:{Path(kartya['folderPath']).relative_to(gyoker).as_posix()}"
    return kartya["collectionId"]


def lepes_sorai(gyoker: Path, adatbazis: Path, lepes: int) -> list[str]:
    inikat_ir(gyoker, lepes)
    with open_index(adatbazis) as conn:
        sync_tree(conn, gyoker)
        rogzitett = conn.execute(
            "SELECT token, date FROM album_timeline_dates ORDER BY token"
        ).fetchall()
    vezerlo = timeline_controller.TimelineController(adatbazis, NemaSzolgaltato())
    vezerlo._timeline_opened_at = NYITAS
    vezerlo._do_reload()
    kimenet = [f"ini\t{lepes}\t{mappa}\t{szoveg.encode().hex()}"
               for mappa, szoveg in inik(lepes).items()]
    kimenet.extend(f"rogzitett\t{lepes}\t{sor[0]}\t{sor[1]}" for sor in rogzitett)
    kimenet.extend(
        "\t".join(
            (
                "kartya",
                str(lepes),
                azonosito(kartya, gyoker),
                kartya["name"],
                date.fromordinal(kartya["dateValue"]).isoformat(),
            )
        )
        for kartya in vezerlo.collections
    )
    return kimenet


def main() -> None:
    forrasok = [Path(modul.__file__).resolve() for modul in (timeline_controller, sync_photos)]
    for forras in forrasok:
        if not forras.is_relative_to(GYOKER):
            raise SystemExit(f"a PicasaPy nem a PICASAPY_ROOT alól töltődött be: {forras}")
    app = QCoreApplication.instance() or QCoreApplication([])
    kimenet = [
        f"# PicasaPy {forras.name} SHA-256: {hashlib.sha256(forras.read_bytes()).hexdigest()}"
        for forras in forrasok
    ]
    with tempfile.TemporaryDirectory() as ideiglenes:
        gyoker = Path(ideiglenes).resolve() / "keptar"
        kimenet.append(f"exif\t{keptarat_epit(gyoker).hex()}")
        kimenet.extend(f"kep\t{ut}\t{ido(*nap)}" for ut, nap in KEPEK)
        for lepes in (1, 2, 3):
            kimenet.extend(lepes_sorai(gyoker, Path(ideiglenes) / "index.db", lepes))
    del app
    sys.stdout.write("\n".join(kimenet) + "\n")


if __name__ == "__main__":
    main()
