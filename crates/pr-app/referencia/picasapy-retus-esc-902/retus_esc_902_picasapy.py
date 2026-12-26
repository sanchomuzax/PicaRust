#!/usr/bin/env python3
"""A #902 mérése: mit tesz az Esc a Retusálásnál lerakott, nem alkalmazott folttal.

Offscreen, valódi billentyű- és egéreseményekkel (QTest) a futó PicasaPy-ban. A minta
szürke kép, a közepén fekete négyzettel; a cél a képterület közepe, a forrás tőle 100
képponttal jobbra. Az esetek:

  lerakott_elotte     két kattintás után, a folt a pufferben, Alkalmaz nélkül;
  lerakott_esc        egyetlen Esc utána: néző, eszköz, puffer, ini, képfájl, kérdés, rács;
  lerakott_ujranyitas ugyanaz a kép újranyitva, a Retusálás eszközzel: foltok és képpontok;
  fuggo_*             ellenpróba: csak a cél van kijelölve, két egymás utáni Esc.

`folt_az_elonezeten` a pozitív kontroll (a lerakott folt a célnál látszik), `kep_eredeti`
azt mondja meg, hogy az újranyitott kép képpontra a folt előttivel egyezik-e, a
`racs_valtozatlan` pedig azt, hogy a bezárás utáni ablak az eszköztár alatt képpontra a
folt nélküli bezárás utáni (a rácson a bélyegkép is ott van; az eszköztár kimarad, mert
a frissítésgomb a hálózati választól függően, bármikor jelenik meg rajta).
A lerakott folt képe az `elotte.png`, az Esc utáni ablak az `utana.png`.

Futtatás (a repó gyökeréből):

  QT_QPA_PLATFORM=offscreen <venv>/bin/python -B \\
      crates/pr-app/referencia/picasapy-retus-esc-902/retus_esc_902_picasapy.py \\
      --picasapy <PicasaPy-forrás> --munka .tmp/retus902 \\
      --kimenet crates/pr-app/referencia/picasapy-retus-esc-902
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
from pathlib import Path

sys.dont_write_bytecode = True
# A közös mérősegédek a védett tests mappában élnek; ez a szkript a referencia
# mellett áll, onnan csak olvassa őket.
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
import szoveg_esc_715_picasapy as szoveg  # noqa: E402
import vorosszem_esc_715_picasapy as kozos  # noqa: E402

# a panel fölötti pont: ide téve az egeret az ecsetkör nem kerül a képre
FELRE = (150, 600)
FORRAS_TAVOLSAG = 100
ESZKOZTAR_ALJA = 64


def keptar_keszit(keptar: Path) -> None:
    """Három azonos szerkezetű kép: szürke alap, a közepén fekete négyzet."""
    from PIL import Image, ImageDraw

    keptar.mkdir(parents=True)
    for index, nev in enumerate(kozos.FOTOK[:3]):
        kep = Image.new("RGB", (1440, 960), (170 + index * 10,) * 3)
        ImageDraw.Draw(kep).rectangle((706, 466, 733, 493), fill=(0, 0, 0))
        kep.save(keptar / nev, "JPEG", quality=95)
        ido = 1_700_000_000 + index * 3600
        os.utime(keptar / nev, (ido, ido))


def cel_pont(ablak) -> tuple[int, int]:
    """A retusálás kattintófelületének közepe, vagyis a kép közepe."""
    from PySide6.QtCore import QPointF

    felulet = kozos.elem(ablak, "retouchClickArea")
    pont = felulet.mapToScene(QPointF(felulet.width() / 2, felulet.height() / 2))
    return round(pont.x()), round(pont.y())


def mutato(app, ablak, pont: tuple[int, int], kattintas: bool) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    cel = QPoint(*pont)
    QTest.mouseMove(ablak, cel)
    kozos.porgess(app, 0.3)
    if kattintas:
        nincs = Qt.KeyboardModifier.NoModifier
        QTest.mousePress(ablak, Qt.MouseButton.LeftButton, nincs, cel)
        kozos.porgess(app, 0.1)
        QTest.mouseRelease(ablak, Qt.MouseButton.LeftButton, nincs, cel)
    kozos.porgess(app, 1.0)


def kivagat(app, ablak, cel: tuple[int, int]):
    mutato(app, ablak, FELRE, False)
    kozos.porgess(app, 1.0)
    return ablak.grabWindow().copy(cel[0] - 20, cel[1] - 20, 40, 40)


def tartalom_alul(ablak):
    """Az ablak az eszköztár alatt."""
    kep = ablak.grabWindow()
    return kep.copy(0, ESZKOZTAR_ALJA, kep.width(), kep.height() - ESZKOZTAR_ALJA)


def nyitott_kerdes(ablak) -> str:
    """A látható megerősítő párbeszédek neve, vesszővel; ha nincs, `-`."""
    nevek = []
    for nev in ("endEditModalityDialog", "aaUtkozesDialog"):
        elem = kozos.elem(ablak, nev)
        if elem is not None and elem.property("visible") is True:
            nevek.append(nev)
    return ",".join(nevek) or "-"


def allapot(ablak, vezerlo, keptar: Path, eset: str) -> str:
    panel = kozos.elem(ablak, "viewerEditorPanel")
    ini = keptar / ".picasa.ini"
    irt = ini.exists() and "retouch=" in ini.read_text(encoding="utf-8", errors="replace")
    return (
        f"eset={eset} nezo_nyitva={int(ablak.property('viewerOpen') is True)} "
        f"eszkoz_aktiv={int(panel.property('retouchActive') is True)} "
        f"fuggofolt={int(vezerlo.retouchPatchPending)} foltok={vezerlo.retouchPendingCount} "
        f"ini_retouch={int(irt)} parbeszed={nyitott_kerdes(ablak)}"
    )


def retusalas_nyit(app, ablak) -> None:
    kozos.nezo_nyitas(app, ablak, 0)
    kozos.porgess(app, 3.0)
    szoveg.eszkoz_nyit(app, ablak, "editToolRetouch", "retouchActive")
    kozos.porgess(app, 2.0)


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    kozos.keptar_keszit = keptar_keszit
    app, ablak, program, keptar = kozos.program_indul(picasapy, munka)
    vezerlo = program.edit_controller
    kep_fajl = keptar / kozos.FOTOK[0]
    kep_eredetileg = kep_fajl.read_bytes()
    sorok: list[str] = []

    def rogzit(eset: str, toldalek: str = "") -> None:
        sorok.append(allapot(ablak, vezerlo, keptar, eset) + toldalek)

    # a folt nélküli bezárás utáni ablak: ehhez mérjük a folttal bezártat
    retusalas_nyit(app, ablak)
    kozos.bezar(app, ablak)
    kozos.porgess(app, 3.0)
    mutato(app, ablak, FELRE, False)
    racs_elotte = tartalom_alul(ablak)

    retusalas_nyit(app, ablak)
    cel = cel_pont(ablak)
    forras = (cel[0] + FORRAS_TAVOLSAG, cel[1])
    folt_nelkul = kivagat(app, ablak, cel)
    mutato(app, ablak, cel, True)
    mutato(app, ablak, forras, True)
    folttal = kivagat(app, ablak, cel)
    rogzit("lerakott_elotte", f" folt_az_elonezeten={int(folttal != folt_nelkul)}")
    ablak.grabWindow().save(str(kimenet / "elotte.png"))

    szoveg.esc(app, ablak)
    kozos.porgess(app, 3.0)
    mutato(app, ablak, FELRE, False)
    racs_utana = tartalom_alul(ablak)
    rogzit(
        "lerakott_esc",
        f" kepfajl_valtozott={int(kep_fajl.read_bytes() != kep_eredetileg)}"
        f" racs_valtozatlan={int(racs_utana == racs_elotte)}",
    )
    ablak.grabWindow().save(str(kimenet / "utana.png"))

    retusalas_nyit(app, ablak)
    ujra = kivagat(app, ablak, cel)
    rogzit("lerakott_ujranyitas", f" kep_eredeti={int(ujra == folt_nelkul)}")

    mutato(app, ablak, cel, True)
    rogzit("fuggo_elotte")
    szoveg.esc(app, ablak)
    rogzit("fuggo_esc1")
    szoveg.esc(app, ablak)
    rogzit("fuggo_esc2")

    eredmeny = "\n".join(sorok) + "\n"
    (kimenet / "meres.txt").write_text(eredmeny, encoding="utf-8")
    print(eredmeny, end="")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()
    meres(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
    )
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    raise SystemExit(main())
