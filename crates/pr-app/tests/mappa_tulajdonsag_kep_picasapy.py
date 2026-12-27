#!/usr/bin/env python3
"""A #968 PicasaPy-offscreen referenciái: a Mappa tulajdonságai ablak belépési pontjai,
geometriája, képei és az ini-be kerülő tartalom, valódi egér- és billentyűeseményekkel.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        ~/Documents/PicasaPy/.venv/bin/python -B \\
        crates/pr-app/tests/mappa_tulajdonsag_kep_picasapy.py \\
        --picasapy ~/.local/share/picarust-merce/picasapy \\
        --munka .tmp/picasapy-mappa-tulajdonsag \\
        --kimenet crates/pr-app/referencia/picasapy-mappa-tulajdonsag
"""

from __future__ import annotations

import argparse
import os
import shutil
import stat
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True

sys.path.insert(0, str(Path(__file__).resolve().parent))

from idobelyeg_kep_picasapy import _pump, alkalmazas_indit, kornyezet  # noqa: E402

TELJES_INI = (
    "[Picasa]\n"
    "name=2024-nyar\n"
    "date=45485.000000\n"
    "usemusic=1\n"
    "music=/zene/dal.mp3\n"
    "location=Balaton\n"
    "description=Nyári képek\n"
)


def bejar(elem):
    """A vizuális fa bejárása (a ListView sorai nem QObject-gyerekek)."""
    yield elem
    for gyerek in elem.childItems():
        yield from bejar(gyerek)


def keres(ablak, nev: str):
    for elem in bejar(ablak.contentItem()):
        if elem.objectName() == nev and elem.isVisible():
            return elem
    return None


def sarok(elem, x: float = 0.0, y: float = 0.0):
    from PySide6.QtCore import QPointF

    return elem.mapToScene(QPointF(x, y))


def kozep(elem):
    from PySide6.QtCore import QPoint

    pont = sarok(elem, elem.property("width") / 2, elem.property("height") / 2)
    return QPoint(int(pont.x()), int(pont.y()))


def kattint(ablak, app, elem, gomb=None, duplan=False) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    gomb = gomb or Qt.MouseButton.LeftButton
    nulla = Qt.KeyboardModifier.NoModifier
    pont = kozep(elem)
    QTest.mouseMove(ablak, pont)
    _pump(app, 3)
    QTest.mouseClick(ablak, gomb, nulla, pont)
    if duplan:
        QTest.mouseDClick(ablak, gomb, nulla, pont)
        QTest.mouseRelease(ablak, gomb, nulla, pont)
    _pump(app, 30)


def billentyu(ablak, app, kod, szoveg="") -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    QTest.keyClick(ablak, kod, Qt.KeyboardModifier.NoModifier)
    _pump(app, 30)


def ablak_nyitva(ablak, state) -> bool:
    from PySide6.QtCore import QObject

    dlg = ablak.findChild(QObject, "folderPropertiesDialog")
    return bool(dlg is not None and dlg.property("visible"))


def mezo(ablak, nev: str):
    from PySide6.QtCore import QObject

    return ablak.findChild(QObject, nev)


def lezar_mindent(ablak, app) -> None:
    from PySide6.QtCore import QMetaObject

    for nev, hivas in (("folderPropertiesRenameErrorDialog", "close"), ("folderPropertiesDialog", "reject")):
        elem = mezo(ablak, nev)
        if elem is not None and elem.property("visible"):
            QMetaObject.invokeMethod(elem, hivas)
            _pump(app, 20)


def sor(ablak, mappa: Path):
    for elem in bejar(ablak.contentItem()):
        if elem.objectName() == f"folderDropArea_{mappa}" and elem.isVisible():
            return elem
    raise RuntimeError(f"nincs mappasor: {mappa}")


def ini(mappa: Path) -> str:
    ut = mappa / ".picasa.ini"
    return ut.read_text(encoding="utf-8").replace("\r\n", "\n") if ut.exists() else "<nincs>"


def dialog_keszit(ablak, app, state, mappa: Path) -> None:
    kattint(ablak, app, sor(ablak, mappa), duplan=True)
    if not ablak_nyitva(ablak, state):
        raise RuntimeError("a dupla kattintás nem nyitotta meg az ablakot")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()

    repo = Path(__file__).resolve().parents[3]
    picasapy = args.picasapy.resolve()
    munka = args.munka.resolve()
    kimenet = args.kimenet.resolve()
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)

    kornyezet(picasapy, munka)

    keptar = munka / "keptar"
    mappa = keptar / "2024-nyar"
    masik = keptar / "2025-tel"
    for m in (mappa, masik):
        m.mkdir(parents=True)
    minta1 = repo / "crates/pr-app/referencia/picasapy-nezo-627/minta.jpg"
    minta2 = repo / "crates/pr-app/referencia/picasapy-diavetites-638/minta.jpg"
    shutil.copy2(minta1, mappa / "a.jpg")
    shutil.copy2(minta2, mappa / "b.jpg")
    shutil.copy2(minta2, masik / "c.jpg")
    (mappa / ".picasa.ini").write_text(TELJES_INI, encoding="utf-8")

    from PySide6.QtCore import QObject, Qt

    app, ablak, state = alkalmazas_indit(munka, keptar, mappa)
    meres: list[str] = []
    geo: list[str] = []

    def felvesz(cimke: str, elem) -> None:
        if elem is None:
            geo.append(f"{cimke} HIANYZIK")
            return
        pt = sarok(elem)
        geo.append(
            f"{cimke} {pt.x():.1f} {pt.y():.1f} "
            f"{elem.property('width'):.1f} {elem.property('height'):.1f}"
        )

    def kep(nev: str) -> None:
        from PySide6.QtCore import QPoint
        from PySide6.QtTest import QTest

        QTest.mouseMove(ablak, QPoint(5, 675))
        _pump(app, 10)
        ablak.grabWindow().save(str(kimenet / nev))

    # 1) dupla kattintás a mappasoron
    eredeti = ini(mappa)
    dialog_keszit(ablak, app, state, mappa)
    fokusz = app.focusObject()
    meres.append(f"fokusz={fokusz.objectName() if fokusz else None}")
    meres.append(f"kijelolt_szoveg={mezo(ablak, 'folderPropertiesNameField').property('selectedText')}")
    kep("ablak.png")
    dlg = mezo(ablak, "folderPropertiesDialog")
    for cimke, tul in (("ablak", "background"), ("tartalom", "contentItem"), ("fejlec", "header"), ("lablec", "footer")):
        felvesz(cimke, dlg.property(tul))
    for nev in (
        "folderPropertiesNameLabel", "folderPropertiesNameField", "folderPropertiesDateLabel",
        "folderPropertiesDateField", "folderPropertiesDateCalendarButton",
        "folderPropertiesAutomaticDate", "folderPropertiesDateHint", "folderPropertiesMusicLabel",
        "folderPropertiesUseMusic", "folderPropertiesMusicPath", "folderPropertiesMusicBrowseButton",
        "folderPropertiesLocationLabel", "folderPropertiesLocation",
        "folderPropertiesDescriptionLabel", "folderPropertiesDescription",
        "folderPropertiesOkButton", "folderPropertiesCancelButton",
    ):
        felvesz(nev, mezo(ablak, nev))
    for nev in ("folderPropertiesNameField", "folderPropertiesDateField", "folderPropertiesMusicPath",
                "folderPropertiesLocation", "folderPropertiesDescription"):
        meres.append(f"mezo {nev}={mezo(ablak, nev).property('text')!r}")

    # 2) naptár
    kattint(ablak, app, mezo(ablak, "folderPropertiesDateCalendarButton"))
    naptar = mezo(ablak, "folderPropertiesCalendar")
    felvesz("naptar", naptar.property("background"))
    meres.append(f"naptar_nyitva={naptar.property('visible')}")
    billentyu(ablak, app, Qt.Key.Key_Escape)
    meres.append(f"naptar_esc_utan={naptar.property('visible')} ablak={ablak_nyitva(ablak, state)}")

    # 3) Escape: zár, nem ír
    billentyu(ablak, app, Qt.Key.Key_Escape)
    meres.append(f"esc_utan_nyitva={ablak_nyitva(ablak, state)} ini_valtozatlan={ini(mappa) == eredeti}")

    # 4) Mégse gomb minden mező módosítása után: nem ír
    dialog_keszit(ablak, app, state, mappa)
    mezo(ablak, "folderPropertiesLocation").setProperty("text", "x")
    mezo(ablak, "folderPropertiesDescription").setProperty("text", "y")
    mezo(ablak, "folderPropertiesDateField").setProperty("text", "")
    mezo(ablak, "folderPropertiesUseMusic").setProperty("checked", False)
    kattint(ablak, app, mezo(ablak, "folderPropertiesCancelButton"))
    meres.append(f"megse_utan_nyitva={ablak_nyitva(ablak, state)} ini_valtozatlan={ini(mappa) == eredeti}")

    # 5) hibás dátum: az OK tiltott, a súgósor látszik; Enter nem ment
    dialog_keszit(ablak, app, state, mappa)
    mezo(ablak, "folderPropertiesDateField").setProperty("text", "nem-datum")
    _pump(app, 10)
    meres.append(f"hibas_ok_engedett={mezo(ablak, 'folderPropertiesOkButton').property('enabled')}")
    felvesz("hint", mezo(ablak, "folderPropertiesDateHint"))
    felvesz("automatikus_hibasnal", mezo(ablak, "folderPropertiesAutomaticDate"))
    felvesz("megse_hibasnal", mezo(ablak, "folderPropertiesCancelButton"))
    felvesz("zene_hibasnal", mezo(ablak, "folderPropertiesUseMusic"))
    felvesz("leiras_hibasnal", mezo(ablak, "folderPropertiesDescription"))
    kep("ablak_hibas_datum.png")
    mezo(ablak, "folderPropertiesNameField").forceActiveFocus()
    billentyu(ablak, app, Qt.Key.Key_Return)
    meres.append(f"hibas_enter_nyitva={ablak_nyitva(ablak, state)} ini_valtozatlan={ini(mappa) == eredeti}")
    billentyu(ablak, app, Qt.Key.Key_Escape)

    # 6) zene kikapcsolva: a mező és a gomb letiltott
    dialog_keszit(ablak, app, state, mappa)
    kattint(ablak, app, mezo(ablak, "folderPropertiesUseMusic"))
    meres.append(
        "zene_ki_mezo_engedett="
        f"{mezo(ablak, 'folderPropertiesMusicPath').property('enabled')} "
        f"gomb={mezo(ablak, 'folderPropertiesMusicBrowseButton').property('enabled')}"
    )
    kep("ablak_zene_ki.png")
    billentyu(ablak, app, Qt.Key.Key_Escape)

    # 7) változatlan mentés Enterrel a névmezőben
    dialog_keszit(ablak, app, state, mappa)
    billentyu(ablak, app, Qt.Key.Key_Return)
    meres.append(f"enter_nyitva={ablak_nyitva(ablak, state)}")
    meres.append(f"ini_enter_utan={ini(mappa)!r}")

    # 8) üres mezők: minden kulcs törlődik
    dialog_keszit(ablak, app, state, mappa)
    for nev in ("folderPropertiesDateField", "folderPropertiesMusicPath", "folderPropertiesLocation",
                "folderPropertiesDescription"):
        mezo(ablak, nev).setProperty("text", "")
    mezo(ablak, "folderPropertiesUseMusic").setProperty("checked", False)
    kattint(ablak, app, mezo(ablak, "folderPropertiesOkButton"))
    meres.append(f"ures_nyitva={ablak_nyitva(ablak, state)} ini={ini(mappa)!r}")

    # 9) átnevezés foglalt névre: hibaablak, a párbeszéd nyitva marad
    (mappa / ".picasa.ini").write_text(TELJES_INI, encoding="utf-8")
    dialog_keszit(ablak, app, state, mappa)
    mezo(ablak, "folderPropertiesNameField").setProperty("text", "2025-tel")
    kattint(ablak, app, mezo(ablak, "folderPropertiesOkButton"))
    meres.append(f"foglalt_nyitva={ablak_nyitva(ablak, state)} mappa_megvan={mappa.is_dir()}")
    hiba = mezo(ablak, "folderPropertiesRenameErrorDialog")
    meres.append(f"hiba_cim={hiba.property('title')!r} szoveg={hiba.property('text')!r}")
    billentyu(ablak, app, Qt.Key.Key_Escape)
    meres.append(f"hiba_esc_utan_hiba={hiba.property('visible')} ablak={ablak_nyitva(ablak, state)}")
    lezar_mindent(ablak, app)

    # 10) helyi menü
    kattint(ablak, app, sor(ablak, mappa), gomb=Qt.MouseButton.RightButton)
    tetel = keres(ablak, "folderMenuEditDescription")
    meres.append(f"helyi_menu_tetel={tetel.property('text') if tetel is not None else None!r}")
    kattint(ablak, app, tetel)
    meres.append(f"helyi_menu_nyitotta={ablak_nyitva(ablak, state)}")
    billentyu(ablak, app, Qt.Key.Key_Escape)
    lezar_mindent(ablak, app)

    # 11) Mappa menü
    menu = ablak.findChild(QObject, "menuFolderEditDescription")
    meres.append(f"mappa_menu_tetel={menu.property('text')!r} engedett={menu.property('enabled')}")
    menu.triggered.emit()
    _pump(app, 30)
    meres.append(f"mappa_menu_nyitotta={ablak_nyitva(ablak, state)}")
    billentyu(ablak, app, Qt.Key.Key_Escape)

    # 12) írásvédett mappa
    (mappa / ".picasa.ini").write_text(TELJES_INI, encoding="utf-8")
    os.chmod(mappa / ".picasa.ini", 0o444)
    os.chmod(mappa, 0o555)
    try:
        dialog_keszit(ablak, app, state, mappa)
        mezo(ablak, "folderPropertiesDescription").setProperty("text", "módosított")
        kattint(ablak, app, mezo(ablak, "folderPropertiesOkButton"))
        _pump(app, 40)
        meres.append(f"irasvedett_nyitva={ablak_nyitva(ablak, state)} ini={ini(mappa)!r}")
        for elem in bejar(ablak.contentItem()):
            if elem.objectName() == "errorBanner":
                felvesz("hibasav", elem)
                meres.append(f"hibasav_lathato={elem.isVisible()}")
                for gyerek in bejar(elem):
                    szoveg = gyerek.property("text")
                    if isinstance(szoveg, str) and szoveg:
                        # a gépfüggő munkaútvonal ne kerüljön a repóba
                        tiszta = szoveg.replace(str(munka), "<munka>")
                        meres.append(f"hibasav_szoveg={tiszta!r}")
        lezar_mindent(ablak, app)
    finally:
        os.chmod(mappa, 0o755)
        os.chmod(mappa / ".picasa.ini", stat.S_IWUSR | stat.S_IRUSR | stat.S_IRGRP | stat.S_IROTH)

    # 13) átnevezés: a mappa új nevet kap, a kulcsok vele mennek
    (mappa / ".picasa.ini").write_text(TELJES_INI, encoding="utf-8")
    dialog_keszit(ablak, app, state, mappa)
    mezo(ablak, "folderPropertiesNameField").setProperty("text", "2024-osz")
    kattint(ablak, app, mezo(ablak, "folderPropertiesOkButton"))
    uj = keptar / "2024-osz"
    meres.append(f"atnevezes_nyitva={ablak_nyitva(ablak, state)} uj_van={uj.is_dir()}")
    meres.append(f"atnevezes_ini={ini(uj)!r}")
    _pump(app, 60)
    meres.append(f"aktualis_mappa_vege={Path(state.controller.currentFolder).name}")
    time.sleep(0.1)

    (kimenet / "geometria.txt").write_text("\n".join(geo) + "\n", encoding="utf-8")
    (kimenet / "meres.txt").write_text("\n".join(meres) + "\n", encoding="utf-8")
    print("\n".join(geo))
    print("\n".join(meres))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
