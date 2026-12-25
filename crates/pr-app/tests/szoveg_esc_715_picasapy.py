#!/usr/bin/env python3
"""A #715 mérése: mit zár be az Esc a Szöveg és a Retusálás eszköznél a futó PicasaPy-ban.

Offscreen, valódi billentyű- és egéreseményekkel (QTest); a közös segédek a
`vorosszem_esc_715_picasapy.py`-ból jönnek. Az esetek:

  megnyitva          Szöveg eszköz elhelyezett felirat nélkül (nincs fókuszált mező);
  gepelve            a képre kattintva elhelyezett, begépelt felirat, két Esc;
  felkover           a begépelt felirat után a Félkövér gomb, majd Esc;
  valaszto           a begépelt felirat után a kitöltőszín-választó, két Esc;
  mentett            elmentett felirat újranyitott Szöveg eszközzel;
  retus              Retusálás függő folt nélkül;
  lapozas            begépelt, nem alkalmazott felirat után lapozás a mentett feliratú képre;
  video              onnan tovább videóra lapozva, majd Esc.

A lapozás utáni ablak bal oszlopát a `lapozas.png`, a videósét a `video.png` őrzi; a mentett
felirat ini-sorát a `lapozas-ini.txt` (a PicaRust-próba ugyanezt tölti be).

Futtatás (a repó gyökeréből):

  QT_QPA_PLATFORM=offscreen <venv>/bin/python -B \\
      crates/pr-app/tests/szoveg_esc_715_picasapy.py \\
      --picasapy <PicasaPy-forrás> --munka .meres/szoveg715 \\
      --kimenet crates/pr-app/referencia/picasapy-szoveg-esc-715
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
from pathlib import Path

sys.dont_write_bytecode = True

import vorosszem_esc_715_picasapy as kozos  # noqa: E402

KEPRE_KATTINT = (560, 250)


def fokusz_neve(ablak) -> str:
    elem = ablak.activeFocusItem()
    return (elem.objectName() or type(elem).__name__) if elem else "-"


def allapot(ablak, eset: str, eszkoz: str = "textActive") -> str:
    panel = kozos.elem(ablak, "viewerEditorPanel")
    valaszto = kozos.elem(ablak, "textFillColorSwatchesPicker")
    nyitott = valaszto is not None and valaszto.property("visible") is True
    return (
        f"eset={eset} fokusz={fokusz_neve(ablak)} valaszto={int(nyitott)} "
        f"nezo_nyitva={int(ablak.property('viewerOpen') is True)} "
        f"eszkoz_aktiv={int(panel.property(eszkoz) is True)}"
    )


def esc(app, ablak) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    QTest.keyClick(ablak, Qt.Key.Key_Escape)
    kozos.porgess(app, 1.0)


def eszkoz_nyit(app, ablak, gomb: str, tulajdonsag: str) -> None:
    panel = kozos.elem(ablak, "viewerEditorPanel")
    kozos.varj(app, "a szerkesztőpanel kész", lambda: panel is not None and panel.isVisible())
    kozos.porgess(app, 0.5)
    for _ in range(3):
        kozos.kattint(ablak, app, gomb)
        kozos.porgess(app, 1.0)
        if panel.property(tulajdonsag) is True:
            return
    raise RuntimeError(f"nem nyílt meg az eszköz: {gomb}")


def kepre_kattint(app, ablak) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    pont = QPoint(*KEPRE_KATTINT)
    QTest.mouseMove(ablak, pont)
    kozos.porgess(app, 0.3)
    nincs = Qt.KeyboardModifier.NoModifier
    QTest.mousePress(ablak, Qt.MouseButton.LeftButton, nincs, pont)
    kozos.porgess(app, 0.1)
    QTest.mouseRelease(ablak, Qt.MouseButton.LeftButton, nincs, pont)
    kozos.porgess(app, 1.0)


def gepel(app, ablak, szoveg: str = "Abc") -> None:
    from PySide6.QtTest import QTest

    for karakter in szoveg:
        QTest.keyClick(ablak, karakter)
        kozos.porgess(app, 0.2)


def szoveg_eszkozzel(app, ablak, index: int) -> None:
    """Új nézőt nyit a megadott képen, és megnyitja a Szöveg eszközt."""
    kozos.bezar(app, ablak)
    kozos.porgess(app, 1.0)
    kozos.nezo_nyitas(app, ablak, index)
    kozos.porgess(app, 3.0)
    eszkoz_nyit(app, ablak, "editToolText", "textActive")
    kozos.porgess(app, 2.0)


def gepelt_felirattal(app, ablak, index: int) -> None:
    szoveg_eszkozzel(app, ablak, index)
    kepre_kattint(app, ablak)
    gepel(app, ablak)


def lapozas_meres(app, ablak, keptar: Path, sorok: list[str], kimenet: Path) -> None:
    """Az 1. képen gépelt, nem alkalmazott felirat után lapoz a 2. (mentett feliratú) képre."""
    from PySide6.QtCore import QMetaObject

    ini = keptar / ".picasa.ini"
    # A mentett felirat betűje mindkét programban meglévő legyen, hogy a betűlista
    # ugyanazt mutassa (a `arial` itt nincs telepítve, a PicasaPy helyettesítőt mutatna).
    ini.write_text(
        ini.read_text(encoding="utf-8").replace(";arial;", ";Open Sans;"), encoding="utf-8"
    )
    szoveg_eszkozzel(app, ablak, 1)
    kepre_kattint(app, ablak)
    gepel(app, ablak, "Xyz")
    ini_elotte = ini.read_bytes() if ini.exists() else b""
    QMetaObject.invokeMethod(kozos.elem(ablak, "photoViewer"), "next")
    kozos.porgess(app, 4.0)
    panel = kozos.elem(ablak, "viewerEditorPanel")
    nezo = kozos.elem(ablak, "photoViewer")
    sorok.append(
        allapot(ablak, "lapozas")
        + f" fotok_sorszam={nezo.property('currentIndex')}"
        + f" piszkozat={panel.property('textDraftContent')!r}"
        + f" ini_valtozott={int((ini.read_bytes() if ini.exists() else b'') != ini_elotte)}"
    )
    kozos.porgess(app, 1.0)
    ablak.grabWindow().copy(0, 0, 280, 680).save(str(kimenet / "lapozas.png"))
    mentett = [
        sor for sor in ini.read_text(encoding="utf-8", errors="replace").splitlines()
        if sor.startswith(("text=", "textactive="))
    ]
    (kimenet / "lapozas-ini.txt").write_text("\n".join(mentett) + "\n", encoding="utf-8")

    QMetaObject.invokeMethod(nezo, "next")
    kozos.porgess(app, 4.0)
    sorok.append(
        allapot(ablak, "video")
        + f" fotok_sorszam={nezo.property('currentIndex')}"
        + f" video={int(nezo.property('isCurrentVideo') is True)}"
        + f" panel_latszik={int(panel.isVisible())}"
    )
    ablak.grabWindow().copy(0, 0, 280, 680).save(str(kimenet / "video.png"))
    esc(app, ablak)
    sorok.append(allapot(ablak, "video_esc"))


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    app, ablak, _, keptar = kozos.program_indul(picasapy, munka)
    sorok: list[str] = []

    def rogzit(eset: str, eszkoz: str = "textActive") -> None:
        sorok.append(allapot(ablak, eset, eszkoz))

    szoveg_eszkozzel(app, ablak, 0)
    rogzit("megnyitva_elotte")
    esc(app, ablak)
    rogzit("megnyitva_esc")

    gepelt_felirattal(app, ablak, 0)
    rogzit("gepelve_elotte")
    esc(app, ablak)
    rogzit("gepelve_esc1")
    esc(app, ablak)
    rogzit("gepelve_esc2")

    gepelt_felirattal(app, ablak, 1)
    kozos.kattint(ablak, app, "textBoldButton")
    rogzit("felkover_elotte")
    esc(app, ablak)
    rogzit("felkover_esc")

    gepelt_felirattal(app, ablak, 1)
    kozos.kattint(ablak, app, "textFillColorSwatchesSpectrumButton")
    kozos.porgess(app, 1.0)
    rogzit("valaszto_elotte")
    esc(app, ablak)
    rogzit("valaszto_esc1")
    esc(app, ablak)
    rogzit("valaszto_esc2")

    gepelt_felirattal(app, ablak, 2)
    kozos.kattint(ablak, app, "textApplyButton")
    kozos.porgess(app, 3.0)
    szoveg_eszkozzel(app, ablak, 2)
    ini = keptar / ".picasa.ini"
    mentve = ini.exists() and "text=" in ini.read_text(encoding="utf-8", errors="replace")
    sorok.append(f"eset=mentett_ini text_sor={int(mentve)}")
    rogzit("mentett_elotte")
    esc(app, ablak)
    rogzit("mentett_esc")

    lapozas_meres(app, ablak, keptar, sorok, kimenet)

    kozos.bezar(app, ablak)
    kozos.porgess(app, 1.0)
    kozos.nezo_nyitas(app, ablak, 0)
    kozos.porgess(app, 3.0)
    eszkoz_nyit(app, ablak, "editToolRetouch", "retouchActive")
    rogzit("retus_elotte", "retouchActive")
    esc(app, ablak)
    rogzit("retus_esc", "retouchActive")

    szoveg = "\n".join(sorok) + "\n"
    (kimenet / "meres.txt").write_text(szoveg, encoding="utf-8")
    print(szoveg, end="")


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
