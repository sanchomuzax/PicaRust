"""A mentett felirat és az export PicasaPy-kimenete a PicaRust összevetéséhez (#814).

A PicasaPy `export_photos` útja nem olvassa a `text=` sort: a feliratos és a felirat nélküli,
egyébként azonos kép exportja képpontra egyezik, és a feliratos, egyébként szerkesztetlen JPEG
bájthű másolatként megy ki. A szkript mindkettőt ellenőrzi, és hibával áll meg, ha a PicasaPy
egyszer mégis ráírná a feliratot (ekkor a PicaRust exportját és a próbát is felül kell vizsgálni).

Futtatás (a PicasaPy forrásával):
  "$HOME/Documents/PicasaPy/.venv/bin/python" -B crates/pr-app/tests/export_felirat_picasapy.py \
      --picasapy "$HOME/.local/share/picarust-merce/picasapy" \
      --kimenet crates/pr-app/referencia/picasapy-export-felirat
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageChops

#: (név, méretkorlát, forgatás negyedfordulatban, ini-sorok a felirat előtt, `textactive`)
ESETEK = (
    ("sima.jpg", None, 0, (), 1),
    ("kikapcsolt.jpg", None, 0, (), 0),
    ("forgatott.jpg", None, 1, ("rotate=rotate(1)",), 1),
    (
        "vagott.jpg",
        None,
        0,
        ("filters=crop64=1,19991999e666e666;", "crop=rect64(19991999e666e666)"),
        1,
    ),
    ("atmeretezett.jpg", 320, 0, (), 1),
)
#: a bájthű másolatként kimenő esetek: ezeknek nem kell kimeneti mérce
MASOLATOK = ("sima.jpg", "kikapcsolt.jpg")


def alapertelmezett_picasapy() -> Path:
    kornyezeti = os.environ.get("PICASAPY_ROOT")
    if kornyezeti:
        return Path(kornyezeti)
    return Path.home() / ".local/share/picarust-merce/picasapy"


def forraskep(cel: Path) -> None:
    """Mintás, 640x480-as kép: a felirat rajta bármely színben látható eltérést adna."""
    kep = Image.new("RGB", (640, 480))
    for y in range(0, 480, 20):
        for x in range(0, 640, 20):
            szin = ((x // 20 * 7) % 200, (y // 20 * 11) % 200, 90)
            kep.paste(szin, (x, y, x + 20, y + 20))
    kep.save(cel, "JPEG", quality=92)


def feliratsor(tartalom: str) -> str:
    """Egy blokk a `text=` sor mért alakjában: bal felső sarok (0.1, 0.2), 48 pontos betű."""
    betu = "Liberation Sans"
    geometria = f"{0.1:.6f},{0.2:.6f},{48.0 / 360.0:.6f},0.000000"
    stilus = "v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,0,49152"
    hossz = len(tartalom.encode("utf-8"))
    blokkhossz = (
        len(str(hossz)) + 1 + hossz + 1 + len(betu) + 1
        + len(geometria) + 1 + len(stilus) + 1
    )
    return f"text=1;{blokkhossz};{hossz};{tartalom};{betu};{geometria};{stilus};;"


def ini_szoveg(feliratos: bool) -> str:
    sorok = []
    for nev, _meret, _forgatas, elotte, aktiv in ESETEK:
        sorok.append(f"[{nev}]")
        sorok.extend(elotte)
        if feliratos:
            sorok.append(feliratsor("Felirat"))
            sorok.append(f"textactive={aktiv}")
    return "\n".join(sorok) + "\n"


def exportal(forrasmappa: Path, cel: Path) -> dict[str, Path]:
    from picasapy.export import ExportItem, ExportSettings, export_photos

    kimenetek = {}
    for nev, meret, forgatas, elotte, _aktiv in ESETEK:
        szurok = next(
            (s.removeprefix("filters=") for s in elotte if s.startswith("filters=")), None
        )
        elem = ExportItem(
            source=forrasmappa / nev, rotate_steps=forgatas, filters=szurok
        )
        beallitas = ExportSettings(max_dimension=meret, quality_automatic=True)
        jelentes = export_photos((elem,), cel / Path(nev).stem, beallitas)
        if jelentes.failed:
            raise RuntimeError(f"az export hibás: {nev}: {jelentes.reasons}")
        kimenetek[nev] = jelentes.exported[0]
    return kimenetek


def ellenoriz_egyezes(feliratos: dict[str, Path], csupasz: dict[str, Path]) -> None:
    for nev, ut in feliratos.items():
        egyik = Image.open(ut).convert("RGB")
        masik = Image.open(csupasz[nev]).convert("RGB")
        kulonbseg = (
            None
            if egyik.size != masik.size
            else ImageChops.difference(egyik, masik).getbbox()
        )
        if egyik.size != masik.size or kulonbseg is not None:
            raise RuntimeError(f"a PicasaPy exportja ráírta a feliratot: {nev} {kulonbseg}")
        print(f"{nev}: {egyik.size[0]}x{egyik.size[1]}, a felirat nincs a képen")


def meres(picasapy: Path, kimenet: Path) -> None:
    sys.path.insert(0, str(picasapy / "src"))
    with tempfile.TemporaryDirectory(prefix="pr-export-felirat-") as tmp:
        munka = Path(tmp)
        forras = munka / "forras.jpg"
        forraskep(forras)
        mappak = {}
        for jelleg, feliratos in (("feliratos", True), ("csupasz", False)):
            mappa = munka / jelleg
            mappa.mkdir()
            for eset in ESETEK:
                shutil.copy2(forras, mappa / eset[0])
            (mappa / ".picasa.ini").write_text(ini_szoveg(feliratos), encoding="utf-8")
            mappak[jelleg] = exportal(mappa, munka / f"cel-{jelleg}")
        ellenoriz_egyezes(mappak["feliratos"], mappak["csupasz"])
        for nev in MASOLATOK:
            if mappak["feliratos"][nev].read_bytes() != forras.read_bytes():
                raise RuntimeError(f"a PicasaPy exportja nem bájthű másolat: {nev}")

        kimenet.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(forras, kimenet / "forras.jpg")
        (kimenet / "ini.txt").write_text(ini_szoveg(True), encoding="utf-8")
        for nev, ut in mappak["feliratos"].items():
            if nev not in MASOLATOK:
                shutil.copyfile(ut, kimenet / nev)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=alapertelmezett_picasapy())
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
