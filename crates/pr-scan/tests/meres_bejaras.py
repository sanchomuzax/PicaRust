"""A mappabejárás elvárt eredményét futtatott PicasaPy-kimenetből méri."""

from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True


BEALLITASOK = (
    ("alap", ()),
    ("filmek", ("movies",)),
    ("videok", ("movies", "quicktime")),
    ("raw", ("raw",)),
    ("bmp", ("bmp",)),
)


def fa_epitese(gyoker: Path) -> None:
    fajlok = {
        "kep.jpg": b"x",
        "klip.mp4": b"x",
        "csak_video/klip.mp4": b"x",
        "csak_video/also/csak_mov.mov": b"x",
        "csak_raw/nyers.nef": b"x",
        "csak_bmp/kep.bmp": b"x",
        "vegyes/lathato.jpg": b"x",
        "vegyes/kikapcsolt.mp4": b"x",
        "vegyes/also/csak_video.mp4": b"x",
        "csak_nem_media/olvasd.txt": b"x",
        "csak_nem_media/melyebb/egyeb.bin": b"x",
    }
    for relativis_ut, tartalom in fajlok.items():
        ut = gyoker / relativis_ut
        ut.parent.mkdir(parents=True, exist_ok=True)
        ut.write_bytes(tartalom)
    for relativis_ut in (
        "ures",
        "csak_nem_media/melyebb/ures",
        "csak_video/also/ures",
    ):
        (gyoker / relativis_ut).mkdir(parents=True, exist_ok=True)


def kimenet(scanek: tuple[object, ...], gyoker: Path) -> str:
    sorok = []
    for scan in scanek:
        relativis_ut = scan.path.relative_to(gyoker).as_posix()
        fajlok = ",".join(fajl.name for fajl in scan.files)
        sorok.append(f"{relativis_ut}|{fajlok}")
    return "\n".join(sorted(sorok))


def meres(picasapy_src: Path) -> str:
    sys.path.insert(0, str(picasapy_src))
    from picasapy.scanner.filetypes import FILETYPE_GROUPS
    from picasapy.scanner.name_filters import NameFilters
    from picasapy.scanner.walker import scan_tree

    munkafa = Path(__file__).resolve().parents[3]
    ideiglenes_gyoker = munkafa / ".tmp"
    ideiglenes_gyoker.mkdir(parents=True, exist_ok=True)
    sorok = [
        "const PICASAPY_BEJARAS_CSOPORTOK: &[&str] = &["
        + ", ".join(json.dumps(csoport) for csoport in FILETYPE_GROUPS)
        + "];",
        "const PICASAPY_BEJARAS_MERES: &[(&str, &[&str], &str)] = &[",
    ]
    with tempfile.TemporaryDirectory(
        prefix="picarust-bejaras-", dir=ideiglenes_gyoker
    ) as ideiglenes:
        gyoker = Path(ideiglenes) / "gyoker"
        gyoker.mkdir()
        fa_epitese(gyoker)
        for nev, kikapcsolt in BEALLITASOK:
            engedelyezett = (
                None
                if not kikapcsolt
                else set(FILETYPE_GROUPS) - set(kikapcsolt)
            )
            scanek = scan_tree(
                gyoker,
                name_filters=NameFilters(),
                enabled_filetypes=engedelyezett,
            )
            adat = kimenet(scanek, gyoker)
            csoportok = ", ".join(json.dumps(csoport) for csoport in kikapcsolt)
            sorok.append(
                f"    ({json.dumps(nev)}, &[{csoportok}], {json.dumps(adat)}),"
            )
    sorok.append("];")
    return "\n".join(sorok) + "\n"


def main() -> int:
    if len(sys.argv) != 2:
        print("Használat: meres_bejaras.py <PicasaPy-src>", file=sys.stderr)
        return 2
    print(meres(Path(sys.argv[1]).resolve()), end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
