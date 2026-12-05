#!/usr/bin/env python3
"""A PicasaPy Címkék paneljének és vezérlőjének fej nélküli mérése (#311).

Futtatás a PicasaPy saját környezetével, a munkafa gyökeréből:

    ~/Documents/PicasaPy/.venv/bin/python -B \\
        crates/pr-app/tests/cimkepanel_meres.py [--picasapy <mappa>] [--check]

Kapcsoló nélkül újraírja a `src/cimkepanel_meres_tablazat.rs` mért tábláját (a két jelölősor
közét), a `--check` kapcsolóval csak összeveti a meglévővel (eltérésnél 1 a kilépési kód).

A mérés ideiglenes mappába írja a mintaképeket, az indexet és a beállításokat; a PicasaPy
munkafájába nem ír. Az `Add` / `Remove` és a gyorscímkék mérése a valódi `KeywordsMixin`
osztályon, a panel és a szöveg nélküli párbeszéd mérése a valódi `TagsPanel.qml` komponensen fut.
"""

from __future__ import annotations

import argparse
import difflib
import os
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

_CSOMAG = Path(__file__).resolve().parents[1]
_TESZT = _CSOMAG / "src/cimkepanel_meres_tablazat.rs"
_KEZDET = "// <picasapy-meres>\n"
_VEG = "// </picasapy-meres>\n"


def _kodol(szoveg: str) -> str:
    """Táblamező: a nem nyomtatható és a tábla határoló jelei `{uXXXX}` alakban."""
    return "".join(
        jel
        if jel == " " or (jel.isprintable() and jel not in '|{}"')
        else f"{{u{ord(jel):04x}}}"
        for jel in szoveg
    )


def _meres_segito(szoveg: str | None) -> str:
    return "<none>" if szoveg is None else _kodol(szoveg)


def _alap_fuggvenyek(kc) -> list[str]:
    """`_split_keywords`, `_clean_keyword` és `_ascii_fold_keyword` mért esetei."""
    sorok: list[str] = []

    szetvalasztas_esetek: tuple[tuple[str, str | None], ...] = (
        ("none", None),
        ("ures", ""),
        ("csak_szokoz_es_vesszo", "  ,  , \t "),
        ("egyszeru", "alpha, beta"),
        ("ekezetes_es_szokozok", "  Árvíz ,  tűrő  , , kék "),
        ("ismetlodo_kis_nagy", "Nature, nature, ALPHA, Árvíz, árvíz"),
        ("vezerlo_szokoz", "\x1c alma \x1f, \xa0körte "),
        ("belso_tobbszoros_szokoz", "a  b"),
        ("belso_nem_toro_szokoz", "a\xa0b"),
    )
    for nev, bemenet in szetvalasztas_esetek:
        kimenet = ",".join(_kodol(k) for k in kc._split_keywords(bemenet))
        sorok.append(f"split|{nev}|{_meres_segito(bemenet)}|{kimenet}")

    tisztitas_esetek: tuple[tuple[str, str], ...] = (
        ("ures", ""),
        ("csak_szokoz", "   \t  "),
        ("csak_vesszo", " , , "),
        ("vesszo_szokozze", "  első,   második  "),
        ("ekezetes_tobb_szokoz", "  Árvíz   tűrő\t\nTükör  "),
        ("vezerlo_szokoz", "\x1c  kék  \x1f"),
    )
    for nev, bemenet in tisztitas_esetek:
        kimenet = _kodol(kc._clean_keyword(bemenet))
        sorok.append(f"clean|{nev}|{_kodol(bemenet)}|{kimenet}")

    ascii_esetek: tuple[tuple[str, str], ...] = (
        ("ascii_vegyes", "Alpha BETA gamma"),
        ("ekezetes_nagybetu_marad", "Árvíz Éva Őr Űr ÄÖÜ ABC"),
        ("szam_es_jel", "2026-Tavasz_01!"),
    )
    for nev, bemenet in ascii_esetek:
        kimenet = _kodol(kc._ascii_fold_keyword(bemenet))
        sorok.append(f"ascii_fold|{nev}|{_kodol(bemenet)}|{kimenet}")

    return sorok


def _lathato_cimkek_esetek(vezerlo_osztaly, make_rec, db_path: Path, settings_path: Path) -> list[str]:
    """`keywordsOfRows` mért esetei."""
    sorok: list[str] = []

    def allapot(nev: str, kepek: list[str | None], kijelolt: list[int]) -> None:
        rekordok = [make_rec(i + 1, "/irhato", f"p{i}.png", kw) for i, kw in enumerate(kepek)]
        ctl = vezerlo_osztaly(db_path, settings_path, rekordok)
        eredmeny = ",".join(_kodol(k) for k in ctl.keywordsOfRows(kijelolt))
        sorok.append(f"visible|{nev}|{eredmeny}")

    allapot("ures_kijeloles", ["alpha"], [])
    allapot("cimke_nelkuli_kepek", [None, ""], [0, 1])
    allapot("egykepes_duplikacio_ascii", ["Nature, nature, Alpha"], [0])
    allapot("ekezetes_es_nagybetus_sorrend", ["Árvíz, árvíz, zebra, Alpha"], [0])
    allapot("ekezetes_vs_ekezet_nelkuli", ["árvíz, arviz, Árvíz, béta"], [0])
    allapot(
        "tobb_kep_eltero_cimkekkel",
        ["Nature, Alpha, Árvíz", "nature, Beta, alpha", "Nature, Gamma"],
        [0, 1, 2],
    )
    allapot(
        "reszleges_kijeloles_elso_irasmod_marad",
        ["alma, körte", "ALMA, banán", "KÖRTE"],
        [1, 2],
    )
    allapot("ervenytelen_sorindex_kimarad", ["elso", "masodik"], [-1, 1, 99])

    return sorok


def _irasvedettseg_esetek(
    vezerlo_osztaly, make_rec, db_path: Path, settings_path: Path, tmp_path: Path
) -> list[str]:
    """`selectionReadOnly` mért esetei valódi írható és csak olvasható mappákkal."""
    irhato_mappa = tmp_path / "ro_irhato"
    vedett_mappa = tmp_path / "ro_vedett"
    irhato_mappa.mkdir()
    vedett_mappa.mkdir()
    os.chmod(vedett_mappa, 0o555)
    try:
        rekordok = [
            make_rec(1, str(irhato_mappa), "a.png", "egy"),
            make_rec(2, str(vedett_mappa), "b.png", "ketto"),
            make_rec(3, str(vedett_mappa), "c.png", "harom"),
            make_rec(4, str(irhato_mappa), "d.png", "negy"),
        ]
        ctl = vezerlo_osztaly(db_path, settings_path, rekordok)
        esetek = (
            ("ures", []),
            ("csak_irhato", [0, 3]),
            ("egyetlen_irasvedett", [1]),
            ("vegyes_irhato_es_vedett", [0, 1]),
            ("ketto_ugyanabban_a_vedett_mappaban", [1, 2]),
        )
        return [
            f"readonly|{nev}|{'true' if ctl.selectionReadOnly(sorok_idx) else 'false'}"
            for nev, sorok_idx in esetek
        ]
    finally:
        os.chmod(vedett_mappa, 0o755)


def _hozzaadas_es_eltavolitas_esetek(
    vezerlo_osztaly, make_rec, open_index, sync_tree, tmp_path: Path
) -> list[str]:
    """`addKeywordToRows` és `removeKeywordFromRows` képenkénti lemezre írt eredményei."""
    from PIL import Image

    sorok: list[str] = []

    def futtat(nev: str, kepek_ini: list[tuple[str, str | None]], muvelet: str, arg: str) -> None:
        mappa = tmp_path / f"ops_{nev}"
        mappa.mkdir()
        db = tmp_path / f"ops_{nev}.db"
        ini_sorok: list[str] = []
        for fnev, kw in kepek_ini:
            Image.new("RGB", (320, 240), (40, 80, 120)).save(mappa / fnev, "PNG")
            if kw is not None:
                ini_sorok.append(f"[{fnev}]")
                ini_sorok.append(f"keywords={kw}")
        if ini_sorok:
            (mappa / ".picasa.ini").write_text("\n".join(ini_sorok) + "\n", encoding="utf-8")
        with open_index(db) as conn:
            sync_tree(conn, mappa)
        from picasapy.index import all_photos

        with open_index(db) as conn:
            rekordok = sorted(all_photos(conn), key=lambda r: r.name)
        ctl = vezerlo_osztaly(db, tmp_path / f"ops_{nev}.ini", rekordok)
        minden_sor = list(range(len(rekordok)))
        if muvelet == "add":
            ctl.addKeywordToRows(minden_sor, arg)
        elif muvelet == "remove":
            ctl.removeKeywordFromRows(minden_sor, arg)
        else:
            raise RuntimeError(f"Ismeretlen művelet: {muvelet}")
        with open_index(db) as conn:
            friss = sorted(all_photos(conn), key=lambda r: r.name)
        eredmeny = ";".join(f"{r.name}={_meres_segito(r.keywords)}" for r in friss)
        sorok.append(f"plan|{nev}|{eredmeny}")

    futtat(
        "add_tisztitas_es_tobb_kep",
        [("a.png", "alpha"), ("b.png", None)],
        "add",
        "  új   címke ,  ",
    )
    futtat(
        "add_ismetlodes_ascii_kis_nagy",
        [("a.png", "alpha, beta"), ("b.png", "beta")],
        "add",
        "ALPHA",
    )
    futtat(
        "add_ismetlodes_ekezetes_nagybetu",
        [("a.png", "árvíz"), ("b.png", "arviz")],
        "add",
        "ÁRVÍZ",
    )
    futtat(
        "add_ures_nem_modosit",
        [("a.png", "alpha")],
        "add",
        "  ,  ",
    )
    for nev, kulcsszavak, muvelet, arg in (
        ("add_mentett_belso_szokozok_megmaradnak", "a  b, c\xa0d, keep", "add", "új"),
        ("remove_mentett_belso_szokozok_megmaradnak", "a  b, c\xa0d, törlendő", "remove", "törlendő"),
    ):
        futtat(nev, [("a.png", kulcsszavak)], muvelet, arg)
    futtat(
        "remove_vegyes_es_ekezetes_kis_nagy",
        [("a.png", "árvíz, Árvíz, kék"), ("b.png", "arviz, kék"), ("c.png", None)],
        "remove",
        "ÁRVÍZ",
    )
    futtat(
        "remove_utolso_cimke_torli_a_kulcsot",
        [("a.png", "kék")],
        "remove",
        "Kék",
    )
    futtat(
        "add_casefold_eszett",
        [("a.png", "Straße, kék"), ("b.png", "STRAẞE, kék")],
        "add",
        "straße",
    )
    futtat(
        "add_casefold_dz",
        [("a.png", "ǅakovo"), ("b.png", "ǄAKOVO")],
        "add",
        "ǆakovo",
    )
    futtat(
        "remove_casefold_szigma",
        [("a.png", "σοφίας, kék"), ("b.png", "Σοφίασ, kék")],
        "remove",
        "ΣΟΦΊΑς",
    )
    futtat(
        "remove_casefold_i_pont",
        [("a.png", "İstanbul, kék"), ("b.png", "i\u0307stanbul, kék")],
        "remove",
        "İSTANBUL",
    )

    # JPEG vs PNG tárolási ág: JPEG-nél IPTC írás sikerénél nincs `.picasa.ini` `keywords=` sor.
    from picasapy.ini import parse_document

    j_mappa = tmp_path / "ops_jpeg_vs_png"
    j_mappa.mkdir()
    j_db = tmp_path / "ops_jpeg_vs_png.db"
    Image.new("RGB", (320, 240), (40, 80, 120)).save(j_mappa / "a.jpg", "JPEG")
    Image.new("RGB", (320, 240), (40, 80, 120)).save(j_mappa / "b.png", "PNG")
    with open_index(j_db) as conn:
        sync_tree(conn, j_mappa)
    from picasapy.index import all_photos

    with open_index(j_db) as conn:
        j_rekordok = sorted(all_photos(conn), key=lambda r: r.name)
    j_ctl = vezerlo_osztaly(j_db, tmp_path / "ops_jpeg_vs_png.ini", j_rekordok)
    j_ctl.addKeywordToRows([0, 1], "Árvíz")
    with open_index(j_db) as conn:
        j_friss = sorted(all_photos(conn), key=lambda r: r.name)
    j_index = ";".join(f"{r.name}={_meres_segito(r.keywords)}" for r in j_friss)
    ini_szoveg = (j_mappa / ".picasa.ini").read_text(encoding="utf-8") if (j_mappa / ".picasa.ini").exists() else ""
    ini_doc = parse_document(ini_szoveg)
    jpg_sec = ini_doc.section("a.jpg")
    png_sec = ini_doc.section("b.png")
    sorok.append(
        "plan_storage|jpeg_iptc_nem_ir_init|"
        f"index={j_index}|"
        f"ini_jpg={_meres_segito(jpg_sec.get('keywords') if jpg_sec else None)}|"
        f"ini_png={_meres_segito(png_sec.get('keywords') if png_sec else None)}"
    )

    return sorok


def _gyorscimke_esetek(vezerlo_osztaly, db_path: Path, tmp_path: Path) -> list[str]:
    """A gyorscímkék (recent, config, reserveRecent, autofill) mért esetei."""
    sorok: list[str] = []
    settings_path = tmp_path / "quick_settings.ini"
    ctl = vezerlo_osztaly(db_path, settings_path, [])

    sorok.append(
        "quick|alap_allapot|"
        f"reserve={'true' if ctl.quickTagsReserveRecent else 'false'}|"
        f"buttons={','.join(_kodol(b) for b in ctl.quickTagButtons)}"
    )

    ctl.setQuickTagLabel(0, "  Kézi0 , ")
    ctl.setQuickTagLabel(2, "Utazás")
    ctl.setQuickTagLabel(9, "Tél")
    ctl.addKeywordToRows([], "Alpha")
    ctl.addKeywordToRows([], "Beta")
    sorok.append(
        "quick|ketto_recent_utan|"
        f"buttons={','.join(_kodol(b) for b in ctl.quickTagButtons)}|"
        f"config={','.join(_kodol(b) for b in ctl.quickTagConfigLabels)}"
    )

    # Pontos egyezés: az azonos `Alpha` nem rendez át.
    ctl.addKeywordToRows([], "Alpha")
    sorok.append(
        "quick|azonos_recent_nem_rendez_at|"
        f"buttons={','.join(_kodol(b) for b in ctl.quickTagButtons)}"
    )

    # Kis-nagybetűs eltérés (`alpha` != `Alpha`): előre kerül, a régi 0. az 1.-re csúszik.
    ctl.addKeywordToRows([], "alpha")
    sorok.append(
        "quick|kisbetus_recent_ujnak_szamit|"
        f"buttons={','.join(_kodol(b) for b in ctl.quickTagButtons)}"
    )

    # Reserve kikapcsolása: az összes kézi szlot látszik.
    ctl.setQuickTagsReserveRecent(False)
    sorok.append(
        "quick|reserve_kikapcsolva|"
        f"buttons={','.join(_kodol(b) for b in ctl.quickTagButtons)}"
    )

    # Reserve visszakapcsolása, majd üres szövegű add nem ír recentbe.
    ctl.setQuickTagsReserveRecent(True)
    ctl.addKeywordToRows([], "  , ")
    sorok.append(
        "quick|ures_add_nem_ir_recentbe|"
        f"buttons={','.join(_kodol(b) for b in ctl.quickTagButtons)}"
    )

    # Egyetlen recent mellett az 1. gomb a kézi 1. szlotra esik vissza.
    ctl2 = vezerlo_osztaly(db_path, tmp_path / "quick_fallback.ini", [])
    ctl2.setQuickTagLabel(1, "Tartalék1")
    ctl2.addKeywordToRows([], "CsakEgy")
    sorok.append(
        "quick|egyetlen_recent_visszaesik_a_kezi_szlotra|"
        f"buttons={','.join(_kodol(b) for b in ctl2.quickTagButtons)}"
    )

    # Autofill: 100 egyedi forrásból kizárja a recenteket, kihagyja a nem üres szlotot és a már betöltöttet.
    from PIL import Image
    from picasapy.index import all_photos, open_index, sync_tree

    af_mappa = tmp_path / "af_lib"
    af_mappa.mkdir()
    af_db = tmp_path / "af.db"
    af_ini: list[str] = []
    # Az első 2 kép adja a recentet és 101 összesített egyedi címkét, hogy a 100-as korlát mérhető legyen.
    for idx in range(1, 102):
        fnev = f"f{idx:03d}.png"
        Image.new("RGB", (320, 240), (10, 20, 30)).save(af_mappa / fnev, "PNG")
        cimke = "Alpha" if idx == 1 else f"t{idx:03d}"
        af_ini.extend([f"[{fnev}]", f"keywords={cimke}"])
    (af_mappa / ".picasa.ini").write_text("\n".join(af_ini) + "\n", encoding="utf-8")
    with open_index(af_db) as conn:
        sync_tree(conn, af_mappa)
    with open_index(af_db) as conn:
        af_rekordok = all_photos(conn)

    af_ctl = vezerlo_osztaly(af_db, tmp_path / "af_settings.ini", af_rekordok)
    af_ctl.addKeywordToRows([], "Alpha")
    af_ctl.setQuickTagLabel(3, "  Kézi3 ")
    af_ctl.beginQuickTagAutofill()
    elso_af = af_ctl.autofillQuickTagLabels(af_ctl.quickTagConfigLabels)
    # A 2. szlotot kiürítve az újabb autofill a már betöltöttet kihagyva a következő jelöltet teszi be.
    kiuritett = list(elso_af)
    kiuritett[2] = ""
    masodik_af = af_ctl.autofillQuickTagLabels(kiuritett)
    sorok.append(
        "quick|autofill_sorrend_es_mar_betoltott|"
        f"elso={','.join(_kodol(b) for b in elso_af)}|"
        f"masodik={','.join(_kodol(b) for b in masodik_af)}"
    )
    # 101-es címke már a 100-as forráskorláton kívül esik (`t101` nincs a jelöltek között).
    af_ctl_ures = vezerlo_osztaly(db_path, tmp_path / "af_empty.ini", [])
    af_ctl_ures.beginQuickTagAutofill()
    sorok.append(
        "quick|autofill_ures_konyvtar|"
        f"elerheto={'true' if af_ctl_ures.quickTagAutofillAvailable else 'false'}"
    )

    # Szóközös és üres tokenes jelöltforrás mérése a spec-eltérés rögzítéséhez (`0x00437380` vs `_split_keywords`).
    af_szokoz_mappa = tmp_path / "af_szokoz_lib"
    af_szokoz_mappa.mkdir()
    af_szokoz_db = tmp_path / "af_szokoz.db"
    Image.new("RGB", (320, 240), (10, 20, 30)).save(af_szokoz_mappa / "s1.png", "PNG")
    (af_szokoz_mappa / ".picasa.ini").write_text(
        "[s1.png]\nkeywords=  Alpha , Beta  , ,   \n", encoding="utf-8"
    )
    with open_index(af_szokoz_db) as conn:
        sync_tree(conn, af_szokoz_mappa)
    with open_index(af_szokoz_db) as conn:
        af_szokoz_rekordok = all_photos(conn)
    af_szokoz_ctl = vezerlo_osztaly(af_szokoz_db, tmp_path / "af_szokoz.ini", af_szokoz_rekordok)
    af_szokoz_ctl.beginQuickTagAutofill()
    af_szokoz_jeloltek = af_szokoz_ctl._quick_tag_autofill_candidates()
    sorok.append(
        "spec_diff|autofill_szokoz_picasapy|"
        f"candidates={','.join(_kodol(c) for c in af_szokoz_jeloltek)}"
    )
    af_szokoz_ctl._quick_tag_autofill_candidates_cache = [" "]
    af_szokoz_ctl._quick_tag_autofill_loaded = []
    af_szokoz_kitoltott = af_szokoz_ctl.autofillQuickTagLabels([""] * 10)
    af_szokoz_gombok = af_szokoz_ctl.quickTagButtons
    sorok.append(
        "spec_diff|autofill_szokoz_jelolt_picasapy|"
        f"slot2={''.join(f'{ord(jel):04x}' for jel in af_szokoz_kitoltott[2])}|"
        f"button2={''.join(f'{ord(jel):04x}' for jel in af_szokoz_gombok[2])}"
    )

    return sorok


def _qml_panel_esetek(picasapy: Path, vezerlo_osztaly, db_path: Path, tmp_path: Path) -> list[str]:
    """A valódi `TagsPanel.qml` viselkedése: szöveg nélküli címke, vesszős bevitel, elrendezés."""
    from picasapy.app.keywords_controller import _clean_keyword
    from PySide6.QtCore import QCoreApplication, QObject, QUrl
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlComponent, QQmlEngine

    app = QGuiApplication.instance() or QGuiApplication([])
    ctl = vezerlo_osztaly(db_path, tmp_path / "qml_settings.ini", [])
    ctl.setQuickTagLabel(2, "Kirándulás")
    engine = QQmlEngine()
    qml_root = picasapy / "src/picasapy/app/qml"
    engine.addImportPath(str(qml_root))
    engine.rootContext().setContextProperty("controller", ctl)

    qml_src = """
import QtQuick
import QtQuick.Controls
import PicasaPy
ApplicationWindow {
    visible: true
    width: 300
    height: 520
    property var requestedAdds: []
    property var requestedRemoves: []
    function toolTipText(obj) { return obj.ToolTip ? obj.ToolTip.text : "" }
    function requestRemoveForMeasurement(keyword) { tagsPanelUnderTest.removeRequested(keyword) }
    TagsPanel {
        id: tagsPanelUnderTest
        objectName: "tagsPanel"
        anchors.fill: parent
        onAddRequested: function(kw) {
            requestedAdds = requestedAdds.concat([kw])
        }
        onRemoveRequested: kw => requestedRemoves = requestedRemoves.concat([kw])
    }
}
"""
    comp = QQmlComponent(engine)
    comp.setData(qml_src.encode("utf-8"), QUrl.fromLocalFile(str(qml_root / "Main.qml")))
    if comp.isError():
        raise RuntimeError("\n".join(e.toString() for e in comp.errors()))
    win = comp.create()
    if win is None:
        raise RuntimeError("A TagsPanel QML mérőablak nem jött létre")
    QCoreApplication.processEvents()

    panel = win.findChild(QObject, "tagsPanel")
    tag_input = win.findChild(QObject, "tagInput")
    add_btn = win.findChild(QObject, "tagAddButton")
    no_text_dialog = win.findChild(QObject, "tagNoTextDialog")
    no_text_msg = win.findChild(QObject, "tagNoTextMessage")
    quick_cfg = win.findChild(QObject, "quickTagsConfigDialog")
    qbtn0 = win.findChild(QObject, "quickTagButton0")
    qbtn2 = win.findChild(QObject, "quickTagButton2")
    if any(x is None for x in (panel, tag_input, add_btn, no_text_dialog, no_text_msg, quick_cfg, qbtn0, qbtn2)):
        raise RuntimeError("Hiányzó elem a TagsPanel.qml fában")

    sorok: list[str] = []

    def qml_snap(nev: str) -> None:
        QCoreApplication.processEvents()
        raw_adds = win.property("requestedAdds")
        adds_list = raw_adds if isinstance(raw_adds, list) else raw_adds.toVariant()
        adds = ",".join(_kodol(_clean_keyword(str(s))) for s in (adds_list or []))
        sorok.append(
            f"qml|{nev}|"
            f"input_en={'true' if tag_input.property('enabled') else 'false'}|"
            f"plus_en={'true' if add_btn.property('enabled') else 'false'}|"
            f"notext={'true' if no_text_dialog.property('opened') else 'false'}|"
            f"qcfg={'true' if quick_cfg.property('opened') else 'false'}|"
            f"adds={adds}"
        )

    # 1. Nincs kijelölés: bevitel tiltva, submit nem nyit párbeszédet.
    panel.setProperty("hasSelection", False)
    panel.setProperty("readOnlySelection", False)
    tag_input.setProperty("text", "")
    panel.submit()
    qml_snap("nincs_kijeloles_ures_submit")

    # 2. Kijelölés + írásvédett: bevitel és + tiltva, submit nem nyit párbeszédet.
    panel.setProperty("hasSelection", True)
    panel.setProperty("readOnlySelection", True)
    tag_input.setProperty("text", "")
    panel.submit()
    qml_snap("irasvedett_ures_submit")
    panel.setProperty("tags", ["régi"])
    win.requestRemoveForMeasurement("régi")
    QCoreApplication.processEvents()
    removes = win.property("requestedRemoves")
    removes = removes if isinstance(removes, list) else removes.toVariant()
    sorok.append(f"qml_readonly_remove|cimke_eltavolitas|readOnly=true|requested={','.join(_kodol(str(s)) for s in (removes or []))}")

    # 3. Írható kijelölés + üres szöveg: + gomb tiltott, submit megnyitja a tagNoTextDialog-ot.
    panel.setProperty("readOnlySelection", False)
    tag_input.setProperty("text", "")
    panel.submit()
    qml_snap("ures_szoveg_submit")
    no_text_dialog.close()
    QCoreApplication.processEvents()

    # 4. Csak szóközös szöveg: + gomb tiltott, submit megnyitja a tagNoTextDialog-ot.
    tag_input.setProperty("text", "   \t  ")
    panel.submit()
    qml_snap("csak_szokoz_submit")
    no_text_dialog.close()
    QCoreApplication.processEvents()

    # 5. Vesszős szöveg beírása: + gomb engedélyezett, submit tokenenként jelez és törli a mezőt.
    win.setProperty("requestedAdds", [])
    tag_input.setProperty("text", "  tag1 , , Árvíz  tűrő , tag1  ")
    QCoreApplication.processEvents()
    plus_elotte = "true" if add_btn.property("enabled") else "false"
    panel.submit()
    QCoreApplication.processEvents()
    mezo_utana = _kodol(str(tag_input.property("text")))
    qml_snap("vesszos_submit")
    sorok.append(f"qml_extra|vesszos_plus_es_mezo|plus_elotte={plus_elotte}|mezo_utana={mezo_utana}")

    for nev, jel in (
        ("u001c", "\u001c"),
        ("u001d", "\u001d"),
        ("u001e", "\u001e"),
        ("u001f", "\u001f"),
        ("ufeff", "\ufeff"),
    ):
        win.setProperty("requestedAdds", [])
        tag_input.setProperty("text", jel)
        QCoreApplication.processEvents()
        plus_elotte = "true" if add_btn.property("enabled") else "false"
        panel.submit()
        QCoreApplication.processEvents()
        notext_nyitva = "true" if no_text_dialog.property("opened") else "false"
        if no_text_dialog.property("opened"):
            no_text_dialog.close()
            QCoreApplication.processEvents()
        sorok.append(f"qml_trim|{nev}|plus_elotte={plus_elotte}|notext={notext_nyitva}")

    # 6. Üres gyorscímke-gomb (slot 0) kattintása a konfigurációs ablakot nyitja, nem noText-et.
    win.setProperty("requestedAdds", [])
    qbtn0.clicked.emit()
    qml_snap("ures_gyorscimke_kattintas")
    quick_cfg.close()
    QCoreApplication.processEvents()

    # 7. Nem üres gyorscímke-gomb (slot 2) kattintása hozzáadást kér.
    win.setProperty("requestedAdds", [])
    qbtn2.clicked.emit()
    qml_snap("nem_ures_gyorscimke_kattintas")

    # 8. Gyorscímke-sorok 2-3-2-3 elrendezése és a szöveg nélküli dialógus szövege.
    row_counts = [
        len([c for c in win.findChild(QObject, f"quickTagsRow{i}").children() if c.objectName().startswith("quickTagButton")])
        for i in range(4)
    ]
    divider = win.findChild(QObject, "quickTagsDivider")
    from PySide6.QtCore import Q_ARG, Q_RETURN_ARG, QMetaObject, Qt

    q0_tip = QMetaObject.invokeMethod(
        win,
        "toolTipText",
        Qt.ConnectionType.DirectConnection,
        Q_RETURN_ARG("QVariant"),
        Q_ARG("QVariant", qbtn0),
    )
    sorok.append(
        "qml_layout|gyorscimke_sorok|"
        f"counts={','.join(str(c) for c in row_counts)}|"
        f"divider={'true' if divider is not None else 'false'}|"
        f"btn_h={int(qbtn0.property('height'))}|"
        f"q0_text={_kodol(str(qbtn0.property('text')))}|"
        f"q0_tip={_kodol(str(q0_tip))}|"
        f"notext_msg={_kodol(str(no_text_msg.property('text')))}"
    )

    # 9. Fejlécszövegek, beleértve az egyelemű + teljes album esetet (`TagsPanel.qml` sorrendje).
    heading = win.findChild(QObject, "tagsSelectionHeading")
    if heading is None:
        raise RuntimeError("Hiányzó tagsSelectionHeading elem")
    panel.setProperty("hasSelection", False)
    panel.setProperty("wholeAlbumSelected", False)
    panel.setProperty("selectedPhotoName", "")
    QCoreApplication.processEvents()
    h_ures = _kodol(str(heading.property("text")))
    panel.setProperty("hasSelection", True)
    panel.setProperty("wholeAlbumSelected", False)
    panel.setProperty("selectedPhotoName", "egy.jpg")
    QCoreApplication.processEvents()
    h_egy = _kodol(str(heading.property("text")))
    panel.setProperty("wholeAlbumSelected", True)
    QCoreApplication.processEvents()
    h_egy_teljes = _kodol(str(heading.property("text")))
    panel.setProperty("wholeAlbumSelected", False)
    panel.setProperty("selectedPhotoName", "")
    QCoreApplication.processEvents()
    h_tobb = _kodol(str(heading.property("text")))
    sorok.append(
        "qml_heading|egyelem_es_teljes_album|"
        f"ures={h_ures}|egy={h_egy}|egy_teljes={h_egy_teljes}|tobb={h_tobb}"
    )

    # 10. Begépelt és gyorscímkés hozzáadás `addKeywordToRows`-on át frissíti a Legutóbbiakat.
    recent_ctl = vezerlo_osztaly(db_path, tmp_path / "qml_recent_settings.ini", [])
    recent_ctl.setQuickTagLabel(2, "Kirándulás")
    engine.rootContext().setContextProperty("controller", recent_ctl)
    QCoreApplication.processEvents()
    panel.setProperty("hasSelection", True)
    panel.setProperty("readOnlySelection", False)
    win.setProperty("requestedAdds", [])
    tag_input.setProperty("text", "  Alpha , Beta  ")
    panel.submit()
    QCoreApplication.processEvents()
    gepelt_adds = win.property("requestedAdds")
    for kw in (gepelt_adds if isinstance(gepelt_adds, list) else gepelt_adds.toVariant()):
        recent_ctl.addKeywordToRows([], str(kw))
    recent_gepelt = ",".join(_kodol(b) for b in recent_ctl.quickTagButtons)
    win.setProperty("requestedAdds", [])
    qbtn2.clicked.emit()
    QCoreApplication.processEvents()
    gyors_adds = win.property("requestedAdds")
    for kw in (gyors_adds if isinstance(gyors_adds, list) else gyors_adds.toVariant()):
        recent_ctl.addKeywordToRows([], str(kw))
    recent_gyors = ",".join(_kodol(b) for b in recent_ctl.quickTagButtons)
    recent_ctl.setQuickTagsReserveRecent(False)
    recent_ctl.addKeywordToRows([], "Gamma")
    recent_ki = ",".join(_kodol(b) for b in recent_ctl.quickTagButtons)
    recent_ctl.setQuickTagsReserveRecent(True)
    recent_ujra = ",".join(_kodol(b) for b in recent_ctl.quickTagButtons)
    sorok.append(
        "qml_recent|gepelt_es_gyorscimke|"
        f"gepelt={recent_gepelt}|gyors={recent_gyors}|reserve_ki={recent_ki}|reserve_ujra={recent_ujra}"
    )

    del win
    del engine
    del app
    return sorok


def _mer(picasapy: Path, ideiglenes: Path) -> str:
    sys.path.insert(0, str(picasapy / "src"))
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    os.environ.setdefault("QML_DISABLE_DISK_CACHE", "1")

    from PySide6.QtCore import QObject, QSettings
    from PySide6.QtGui import QGuiApplication

    import picasapy.app.keywords_controller as kc
    from picasapy.app.keywords_controller import KeywordsMixin
    from picasapy.index import open_index, sync_tree
    from picasapy.index.queries import PhotoRecord

    class MeresiVezerlo(KeywordsMixin, QObject):
        def __init__(self, db_path: Path, settings_path: Path, photos_list: list):
            super().__init__()
            self._db_path = db_path
            self._settings_path = settings_path
            self._photos = type("_Photos", (), {"photos": photos_list})()

        def _get_settings(self) -> QSettings:
            return QSettings(str(self._settings_path), QSettings.Format.IniFormat)

        def _sync_tree(self, conn, folder: str) -> None:
            sync_tree(conn, Path(folder))

        def _refresh_view(self) -> None:
            pass

        def jelentsdAzIrasiHibat(self, error) -> None:
            pass

    def make_rec(pid: int, folder: str, name: str, keywords: str | None) -> PhotoRecord:
        return PhotoRecord(
            id=pid,
            folder_path=folder,
            name=name,
            kind="image",
            size=100,
            mtime_ns=1,
            star=False,
            caption=None,
            keywords=keywords,
            rotate_steps=0,
            filters=None,
            taken_at=None,
            orientation=1,
            width=320,
            height=240,
        )

    app = QGuiApplication.instance() or QGuiApplication([])
    db_path = ideiglenes / "base.db"
    with open_index(db_path):
        pass
    settings_path = ideiglenes / "base.ini"

    sorok: list[str] = []
    sorok.extend(_alap_fuggvenyek(kc))
    sorok.extend(_lathato_cimkek_esetek(MeresiVezerlo, make_rec, db_path, settings_path))
    sorok.extend(_irasvedettseg_esetek(MeresiVezerlo, make_rec, db_path, settings_path, ideiglenes))
    sorok.extend(_hozzaadas_es_eltavolitas_esetek(MeresiVezerlo, make_rec, open_index, sync_tree, ideiglenes))
    sorok.extend(_gyorscimke_esetek(MeresiVezerlo, db_path, ideiglenes))
    sorok.extend(_qml_panel_esetek(picasapy, MeresiVezerlo, db_path, ideiglenes))
    del app

    return 'pub const PICASAPY_MERES: &str = r###"' + "\n".join(sorok) + '\n"###;\n'


def _frissit_vagy_ellenoriz(tabla: str, check: bool) -> int:
    if not _TESZT.exists():
        if check:
            print(f"Hiányzik a tesztfájl: {_TESZT}", file=sys.stderr)
            return 1
        print("Tesztfájl még nincs; tábla stdout-ra írva:", file=sys.stderr)
        sys.stdout.write(tabla)
        return 0
    forras = _TESZT.read_text(encoding="utf-8")
    try:
        kezdet = forras.index(_KEZDET) + len(_KEZDET)
        veg = forras.index(_VEG, kezdet)
    except ValueError:
        print("A Rust tesztfájlban hiányoznak a <picasapy-meres> jelölők.", file=sys.stderr)
        return 1
    jelenlegi = forras[kezdet:veg]
    if check:
        if jelenlegi != tabla:
            diff = "".join(
                difflib.unified_diff(
                    jelenlegi.splitlines(keepends=True),
                    tabla.splitlines(keepends=True),
                    fromfile="beagyazott",
                    tofile="picasapy",
                )
            )
            print(f"ELTÉR a mért PicasaPy-kimenettől:\n{diff}", file=sys.stderr)
            return 1
        print("A mért PicasaPy-tábla egyezik a Rust tesztbe ágyazottal.")
        return 0
    uj = forras[:kezdet] + tabla + forras[veg:]
    _TESZT.write_text(uj, encoding="utf-8")
    print(f"Frissítve: {_TESZT.name}")
    return 0


def main() -> int:
    ertelmezo = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ertelmezo.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT") or Path.home() / "Documents" / "PicasaPy"),
    )
    ertelmezo.add_argument("--check", action="store_true")
    kapcsolok = ertelmezo.parse_args()
    picasapy = kapcsolok.picasapy.resolve()
    if not (picasapy / "src/picasapy/app/keywords_controller.py").is_file():
        print(f"A PicasaPy forrása nem található itt: {picasapy}", file=sys.stderr)
        return 2
    with tempfile.TemporaryDirectory(prefix="pr311-meres-") as ideiglenes:
        gyoker = Path(ideiglenes).resolve()
        for valtozo, mappa in (
            ("HOME", "home"),
            ("XDG_CONFIG_HOME", "config"),
            ("XDG_CACHE_HOME", "cache"),
            ("XDG_DATA_HOME", "data"),
        ):
            (gyoker / mappa).mkdir()
            os.environ[valtozo] = str(gyoker / mappa)
        tabla = _mer(picasapy, gyoker)
    return _frissit_vagy_ellenoriz(tabla, kapcsolok.check)


if __name__ == "__main__":
    raise SystemExit(main())
