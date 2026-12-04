"""A PicasaPy fájlműveleti párbeszédeinek és köteg-ütközéseinek futtatott mérése (#302).

Futtatás a repó gyökeréből:

    python3 -B crates/pr-app/tests/fajlmuveletek_meres.py \\
        --picasapy <PicasaPy gyökér> > crates/pr-app/tests/data/fajlmuveletek_mintak.rs

Összevetés a beágyazott táblával:

    python3 -B crates/pr-app/tests/fajlmuveletek_meres.py \\
        --picasapy <PicasaPy gyökér> \\
        --check crates/pr-app/tests/data/fajlmuveletek_mintak.rs
"""

from __future__ import annotations

import argparse
import ntpath
import os
import posixpath
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

import fajlmuveletek_url_meres as url_meres
from fajlmuveletek_esetek import KOTEG_ESETEK, UTKULCS_ESETEK, KotegEset


def _szoveg(ertek: str) -> str:
    kimenet = ['"']
    for karakter in ertek:
        if karakter == "\\":
            kimenet.append("\\\\")
        elif karakter == '"':
            kimenet.append('\\"')
        elif karakter == "\n":
            kimenet.append("\\n")
        elif karakter == "\r":
            kimenet.append("\\r")
        elif karakter == "\t":
            kimenet.append("\\t")
        elif ord(karakter) < 32 or ord(karakter) == 127:
            kimenet.append(f"\\u{{{ord(karakter):x}}}")
        else:
            kimenet.append(karakter)
    kimenet.append('"')
    return "".join(kimenet)


def _lista(elemek: tuple[str, ...] | list[str]) -> str:
    return "&[" + ", ".join(_szoveg(elem) for elem in elemek) + "]"


def _konstans(nev: str, ertek: str) -> str:
    lit = _szoveg(ertek)
    sor = f"pub const {nev}: &str = {lit};"
    if len(sor) > 100 and len(lit) + 5 <= 100:
        return f"pub const {nev}: &str =\n    {lit};"
    return sor


def _kiserok_keprol(src: Path) -> tuple[tuple[str, bool, str | None], ...]:
    from picasapy.fileops.originals_names import (
        _originals_dir_names,
        _snapshot_dir_name,
        companions_of,
        snapshot_numbers,
    )

    megtalalt = set(companions_of(src))
    kiserok: list[tuple[str, bool, str | None]] = []
    for mappa_nev in _originals_dir_names():
        mappa_enum = "Originals" if mappa_nev == "Originals" else "PicasaOriginals"
        orig_dir = src.parent / mappa_nev
        backup = orig_dir / src.name
        if backup in megtalalt:
            kiserok.append((mappa_enum, False, None))
        for _szam, sorszam, snap_path in sorted(snapshot_numbers(orig_dir, src)):
            if snap_path in megtalalt:
                uj_helyen = snap_path.parent.name == _snapshot_dir_name()
                kiserok.append((mappa_enum, uj_helyen, sorszam))
    return tuple(kiserok)


def _mer_koteg(temp: Path, eset: KotegEset) -> dict[str, object]:
    from picasapy.fileops.batch import conflicting_names, copy_photos, move_photos

    munka = temp / eset.nev
    munka.mkdir(parents=True, exist_ok=True)
    cel = munka / "dst"
    cel.mkdir()

    for nev in eset.cel_meglevo:
        cel_fajl = cel / nev
        cel_fajl.parent.mkdir(parents=True, exist_ok=True)
        cel_fajl.write_bytes(b"meglevo")

    for rel in eset.cel_eredetik:
        cel_eredeti = cel / rel
        cel_eredeti.parent.mkdir(parents=True, exist_ok=True)
        cel_eredeti.write_bytes(b"arva")

    for extra in eset.forras_extra:
        p = munka / extra
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(b"extra")

    forras_utak: list[Path] = []
    for rel in eset.forrasok:
        p = munka / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(b"forras")
        forras_utak.append(p)

    forras_kiserok = tuple(_kiserok_keprol(src) for src in forras_utak)
    utkozok = tuple(p.name for p in conflicting_names(forras_utak, cel))
    eredmeny = (
        copy_photos(forras_utak, cel, eset.hazirend)
        if eset.muvelet == "copy"
        else move_photos(forras_utak, cel, eset.hazirend)
    )

    done_map: dict[int, Path] = {}
    kihagyott_halmaz = set()
    done_sor = list(eredmeny.done)
    skipped_sor = list(eredmeny.skipped)
    for idx, src in enumerate(forras_utak):
        if done_sor and done_sor[0][0] == src:
            _, dst_path = done_sor.pop(0)
            done_map[idx] = dst_path
        elif skipped_sor and skipped_sor[0] == src:
            skipped_sor.pop(0)
            kihagyott_halmaz.add(idx)

    lepesek: list[tuple[str, str | None]] = []
    for idx in range(len(forras_utak)):
        if idx in done_map:
            teendo = "masol" if eset.muvelet == "copy" else "athelyez"
            lepesek.append((teendo, done_map[idx].name))
        elif idx in kihagyott_halmaz:
            lepesek.append(("kihagy", None))
        else:
            raise RuntimeError(f"Váratlan hiba az esetnél ({eset.nev}): {eredmeny.failed}")

    return {
        "forras_kiserok": forras_kiserok,
        "utkozok": utkozok,
        "lepesek": tuple(lepesek),
        "kesz_db": len(eredmeny.done),
        "kihagyott_db": len(eredmeny.skipped),
        "hibas_db": len(eredmeny.failed),
    }


def _fordit_qm(picasapy: Path, temp: Path) -> Path:
    ts = picasapy / "src/picasapy/app/i18n/picasapy_hu.ts"
    qm = temp / "picasapy_hu.qm"
    eredmeny = subprocess.run(
        ["pyside6-lrelease", "-silent", str(ts), "-qm", str(qm)],
        capture_output=True,
        text=True,
        check=False,
    )
    if eredmeny.returncode != 0 or not qm.exists():
        raise RuntimeError(f"pyside6-lrelease hiba: {eredmeny.stderr}")
    return qm


def _mer_qml_es_osszegzes(picasapy: Path, temp: Path) -> dict[str, object]:
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    from picasapy import paths as ppaths
    from picasapy.app.fileops_controller import FileOpsController, _first_failure_reason
    from picasapy.fileops.batch import BatchResult
    from PySide6.QtCore import (
        QCoreApplication,
        QMimeData,
        QObject,
        QTranslator,
        QUrl,
        Slot,
    )
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent

    qm_path = _fordit_qm(picasapy, temp)
    app = QGuiApplication.instance() or QGuiApplication([])

    def betolt_qml(magyar: bool):
        translator = None
        if magyar:
            translator = QTranslator()
            if not translator.load(str(qm_path)):
                raise RuntimeError("A magyar .qm nem tölthető be")
            QCoreApplication.installTranslator(translator)

        engine = QQmlApplicationEngine()
        qml_dir = picasapy / "src/picasapy/app/qml"
        engine.addImportPath(str(qml_dir))

        class MockFileOps(QObject):
            def __init__(self) -> None:
                super().__init__()
                self.conflicts = 0
                self.calls: list[tuple[str, list[str], str, str]] = []

            @Slot(list, str, result=int)
            def conflictCountFor(self, paths, dest) -> int:
                return self.conflicts

            @Slot(list, str, str)
            def copyPhotos(self, paths, dest, policy) -> None:
                self.calls.append(("copy", list(paths), dest, policy))

            @Slot(list, str, str)
            def movePhotos(self, paths, dest, policy) -> None:
                self.calls.append(("move", list(paths), dest, policy))

            @Slot(str, list, str, str)
            def runPasteBatch(self, op, paths, dest, policy) -> None:
                self.calls.append((f"paste:{op}", list(paths), dest, policy))

        class MockAppWin(QObject):
            @Slot()
            def clearSelection(self) -> None:
                pass

        fo = MockFileOps()
        win = MockAppWin()
        engine.rootContext().setContextProperty("fileOpsController", fo)
        comp = QQmlComponent(
            engine, QUrl.fromLocalFile(str(qml_dir / "PicasaPy/FileOpsDialogs.qml"))
        )
        if comp.isError():
            raise RuntimeError("QML hiba: " + "; ".join(e.toString() for e in comp.errors()))
        obj = comp.createWithInitialProperties({"appWindow": win})
        return app, translator, engine, comp, fo, win, obj

    def szovegek(magyar: bool) -> dict[str, object]:
        _app, translator, engine, comp, fo, win, obj = betolt_qml(magyar)
        try:
            paste_dlg = obj.findChild(QObject, "pasteConfirmDialog")
            move_dlg = obj.findChild(QObject, "moveConfirmDialog")
            dup_dlg = obj.findChild(QObject, "duplicateNamesDialog")
            err_dlg = obj.findChild(QObject, "fileOpsErrorDialog")
            sum_dlg = obj.findChild(QObject, "batchSummaryDialog")

            def szoveg_torzs(dialog: QObject) -> str:
                for child in dialog.findChildren(QObject):
                    if child.metaObject().className() == "QQuickText":
                        t = child.property("text")
                        if isinstance(t, str) and t and child.property("width") == 380:
                            return t
                return ""

            paste_dlg.openFor(["/src/a.jpg"], "/cel/mappa", "copy")
            paste_copy = (
                paste_dlg.property("title"),
                szoveg_torzs(paste_dlg),
                obj.findChild(QObject, "pasteConfirmAcceptButton").property("text"),
                obj.findChild(QObject, "pasteConfirmCancelButton").property("text"),
            )
            paste_dlg.openFor(["/src/a.jpg"], "/cel/mappa", "move")
            paste_move = (
                paste_dlg.property("title"),
                szoveg_torzs(paste_dlg),
                obj.findChild(QObject, "pasteConfirmAcceptButton").property("text"),
                obj.findChild(QObject, "pasteConfirmCancelButton").property("text"),
            )
            # A FileOpsDialogs.qml-ben a moveFolderDialog `selectedFolder.toString()`-et
            # ad át a moveConfirmDialog.openFor-nak, ami `file:///` URL.
            move_dlg.openFor(["/src/a.jpg"], QUrl.fromLocalFile("/cel/mappa").toString())
            move_confirm = (
                move_dlg.property("title"),
                szoveg_torzs(move_dlg),
            )
            dup_dlg.openFor("copy", ["/src/a.jpg"], "/cel/mappa")
            dup_copy = (
                dup_dlg.property("title"),
                szoveg_torzs(dup_dlg),
                obj.findChild(QObject, "duplicateRenameButton").property("text"),
                obj.findChild(QObject, "duplicateSkipButton").property("text"),
                obj.findChild(QObject, "duplicateCancelButton").property("text"),
            )
            dup_dlg.openFor("move", ["/src/a.jpg"], "/cel/mappa")
            dup_move_title = dup_dlg.property("title")

            osszegzes_esetek = []
            proba_hibak_1 = BatchResult(
                done=((Path("/a/ok.jpg"), Path("/b/ok.jpg")),),
                skipped=(Path("/a/skip1.jpg"), Path("/a/skip2.jpg")),
                failed=((Path("/a/rossz.jpg"), "Engedély megtagadva"),),
            )
            proba_hibak_10 = BatchResult(
                failed=tuple((Path(f"/a/f{i}.jpg"), f"oka {i}") for i in range(1, 11)),
            )
            proba_hibak_12 = BatchResult(
                failed=tuple((Path(f"/a/f{i}.jpg"), f"oka {i}") for i in range(1, 13)),
            )
            mintak = [
                ("mind_sikeres", "move", 2, 0, 0, BatchResult()),
                ("ures_mind_nulla", "copy", 0, 0, 0, BatchResult()),
                ("kihagyassal", "copy", 2, 1, 0, BatchResult()),
                ("egyszeri_hiba", "move", 1, 2, 1, proba_hibak_1),
                ("tiz_hiba", "copy", 0, 0, 10, proba_hibak_10),
                ("tizenket_hiba", "move", 0, 0, 12, proba_hibak_12),
            ]
            for nev, op, done_n, skip_n, fail_n, br in mintak:
                reason = _first_failure_reason(br)
                sum_dlg.setProperty("message", "")
                sum_dlg.setProperty("visible", False)
                sum_dlg.showFor(op, done_n, skip_n, fail_n, reason)
                megjelent = skip_n > 0 or fail_n > 0
                osszegzes_esetek.append(
                    (nev, op, done_n, skip_n, fail_n, reason, megjelent, sum_dlg.property("message"))
                )

            return {
                "paste_copy": paste_copy,
                "paste_move": paste_move,
                "move_confirm": move_confirm,
                "dup_copy": dup_copy,
                "dup_move_title": dup_move_title,
                "error_title": err_dlg.property("title"),
                "summary_title": sum_dlg.property("title"),
                "osszegzes_esetek": osszegzes_esetek,
                "mappa_valaszto": url_meres.mer_mappavalaszto(obj, szoveg_torzs),
            }
        finally:
            del obj
            del comp
            del engine
            del fo
            del win
            if translator is not None:
                QCoreApplication.removeTranslator(translator)

    angol = szovegek(False)
    magyar = szovegek(True)

    # Vágólap megerősítési útvonalak mérése a valódi FileOpsController-rel
    vagolap_gyoker = temp / "vagolap"
    m1 = vagolap_gyoker / "m1"
    m1_nagy = vagolap_gyoker / "M1"
    m2 = vagolap_gyoker / "m2"
    m1.mkdir(parents=True)
    m1_nagy.mkdir(parents=True)
    m2.mkdir(parents=True)
    f1 = m1 / "a.jpg"
    f1_nagy = m1_nagy / "c.jpg"
    f2 = m2 / "b.jpg"
    m_jeles = vagolap_gyoker / "m 3#%é"
    m_jeles.mkdir()
    f_jeles = m_jeles / "d.jpg"
    f_jeles.write_bytes(b"4")
    f1.write_bytes(b"1")
    f1_nagy.write_bytes(b"3")
    f2.write_bytes(b"2")
    alias_m1 = vagolap_gyoker / "alias_m1"
    alias_m1.symlink_to(m1)

    db_path = vagolap_gyoker / "index.db"
    conn = sqlite3.connect(db_path)
    conn.execute("CREATE TABLE folders (id INTEGER PRIMARY KEY, path TEXT)")
    conn.execute("INSERT INTO folders (id, path) VALUES (?, ?)", (42, str(m1.resolve())))
    conn.execute("INSERT INTO folders (id, path) VALUES (?, ?)", (99, str(m2.resolve())))
    conn.commit()
    conn.close()

    def mer_paste(
        utak: list[Path],
        muvelet: str,
        cel: str | Path,
        kozonseges: bool,
        *,
        db: Path | None = None,
    ) -> dict[str, object]:
        ctl = FileOpsController()
        if db is not None:
            ctl._library_db_path = db
        keresek: list[tuple[list[str], str, str]] = []
        ctl.clipboardPasteConfirmationRequested.connect(
            lambda p, d, op: keresek.append((list(p), d, op))
        )
        mime = QMimeData()
        urlek = [QUrl.fromLocalFile(str(p)) for p in utak]
        mime.setUrls(urlek)
        sorok = [muvelet, *(u.toString() for u in urlek)]
        mime.setData("x-special/gnome-copied-files", "\n".join(sorok).encode("utf-8"))
        ctl._vagolap_adat = mime
        szurt = ctl._paste_sources_outside([str(p) for p in utak], str(cel))
        ctl._copy_batch = lambda *a, **kw: None
        ctl._move_batch = lambda *a, **kw: None
        elindult = ctl.pasteFilesFromClipboard(str(cel), kozonseges, "")
        return {
            "elindult": bool(elindult),
            "kert_megerositest": bool(keresek),
            "szurt_nevek": tuple(Path(p).name for p in szurt),
            "kert_muvelet": keresek[0][2] if keresek else "",
        }

    paste_esetek = (
        ("paste_copy_eltero_mappa", mer_paste([f1], "copy", m2, True)),
        ("paste_cut_eltero_mappa", mer_paste([f1], "cut", m2, True)),
        ("paste_azonos_mappa", mer_paste([f1], "copy", m1, True)),
        ("paste_azonos_mappa_pont_perjel", mer_paste([f1], "copy", f"{m1}/./", True)),
        ("paste_azonos_mappa_szulolepes", mer_paste([f1], "copy", m2 / ".." / "m1", True)),
        ("paste_eltero_kis_nagybetu_posix", mer_paste([f1_nagy], "copy", m1, True)),
        ("paste_azonos_index_id", mer_paste([f1], "copy", alias_m1, True, db=db_path)),
        ("paste_vegyes_mappa", mer_paste([f1, f2], "copy", m2, True)),
        ("paste_nem_kozonseges_cel", mer_paste([f1], "copy", m2, False)),
        (
            "paste_azonos_mappa_url_celkent",
            mer_paste([f_jeles], "copy", QUrl.fromLocalFile(str(m_jeles)).toString(), True),
        ),
    )

    utkulcs_esetek = []
    eredeti_plat = ppaths._platform
    try:
        for nev, bal, jobb, windows in UTKULCS_ESETEK:
            if windows:
                ppaths._platform = lambda: "win32"
                if bal.startswith(("\\\\", "//")) and jobb.startswith(("\\\\", "//")):
                    bal_kulcs = ppaths.path_key(bal)
                    jobb_kulcs = ppaths.path_key(jobb)
                else:
                    bal_kulcs = ntpath.normcase(ntpath.normpath(bal))
                    jobb_kulcs = ntpath.normcase(ntpath.normpath(jobb))
            else:
                ppaths._platform = lambda: "linux"
                bal_kulcs = os.path.normcase(posixpath.normpath(bal))
                jobb_kulcs = os.path.normcase(posixpath.normpath(jobb))
            utkulcs_esetek.append((nev, bal, jobb, windows, bal_kulcs == jobb_kulcs))
    finally:
        ppaths._platform = eredeti_plat

    return {
        "angol": angol,
        "magyar": magyar,
        "paste_esetek": paste_esetek,
        "utkulcs_esetek": utkulcs_esetek,
    }


def _kisero_szoveg(kiserok: tuple[tuple[str, bool, str | None], ...]) -> str:
    elemek = []
    for mappa, uj_helyen, sorszam in kiserok:
        s_szoveg = f"Some({_szoveg(sorszam)})" if sorszam is not None else "None"
        elemek.append(
            f"(MeroEredetiMappa::{mappa}, {'true' if uj_helyen else 'false'}, {s_szoveg})"
        )
    return "&[" + ", ".join(elemek) + "]"


def tabla_forras(picasapy: Path, temp: Path) -> bytes:
    koteg_eredmenyek = [(eset, _mer_koteg(temp, eset)) for eset in KOTEG_ESETEK]
    qml_eredmeny = _mer_qml_es_osszegzes(picasapy, temp)
    en = qml_eredmeny["angol"]
    hu = qml_eredmeny["magyar"]

    sorok = [
        "// GENERÁLT FÁJL: a `tests/fajlmuveletek_meres.py` írja a PicasaPy futtatott",
        "// értékeiből, kézzel ne szerkeszd.",
        "",
        "#[derive(Debug, Clone, Copy, PartialEq, Eq)]",
        "pub enum MeroTeendo {",
        "    Masol,",
        "    Athelyez,",
        "    Kihagy,",
        "}",
        "",
        "#[derive(Debug, Clone, Copy, PartialEq, Eq)]",
        "pub enum MeroEredetiMappa {",
        "    Originals,",
        "    PicasaOriginals,",
        "}",
        "",
        "pub struct KotegMinta {",
        "    pub nev: &'static str,",
        "    pub muvelet: &'static str,",
        "    pub hazirend: &'static str,",
        "    pub forrasok: &'static [&'static str],",
        "    pub cel_meglevo: &'static [&'static str],",
        "    pub forras_extra: &'static [&'static str],",
        "    pub cel_eredetik: &'static [&'static str],",
        "    pub forras_kiserok: &'static [&'static [(MeroEredetiMappa, bool, Option<&'static str>)]],",
        "    pub utkozok: &'static [&'static str],",
        "    pub lepesek: &'static [(MeroTeendo, Option<&'static str>)],",
        "    pub kesz_db: usize,",
        "    pub kihagyott_db: usize,",
        "    pub hibas_db: usize,",
        "}",
        "",
        "pub struct PasteMegerositesMinta {",
        "    pub nev: &'static str,",
        "    pub elindult: bool,",
        "    pub kert_megerositest: bool,",
        "    pub szurt_nevek: &'static [&'static str],",
        "    pub kert_muvelet: &'static str,",
        "}",
        "",
        "pub struct UtkulcsMinta {",
        "    pub nev: &'static str,",
        "    pub bal: &'static str,",
        "    pub jobb: &'static str,",
        "    pub windows: bool,",
        "    pub azonos: bool,",
        "}",
        "",
        "pub struct OsszegzesMinta {",
        "    pub nev: &'static str,",
        "    pub muvelet: &'static str,",
        "    pub kesz_db: usize,",
        "    pub kihagyott_db: usize,",
        "    pub hibas_db: usize,",
        "    pub hibaok: &'static str,",
        "    pub megjelent: bool,",
        "    pub angol_uzenet: &'static str,",
        "    pub magyar_uzenet: &'static str,",
        "}",
        "",
        "#[rustfmt::skip]",
        "pub const KOTEG_MINTAK: &[KotegMinta] = &[",
    ]

    for eset, res in koteg_eredmenyek:
        lepes_szoveg = ", ".join(
            f"(MeroTeendo::{'Masol' if t == 'masol' else 'Athelyez' if t == 'athelyez' else 'Kihagy'}, "
            + (f"Some({_szoveg(n)})" if n is not None else "None")
            + ")"
            for t, n in res["lepesek"]
        )
        kiserok_szoveg = ", ".join(_kisero_szoveg(k) for k in res["forras_kiserok"])
        sorok.append(
            f"    KotegMinta {{ nev: {_szoveg(eset.nev)}, muvelet: {_szoveg(eset.muvelet)}, "
            f"hazirend: {_szoveg(eset.hazirend)}, "
            f"forrasok: {_lista(eset.forrasok)}, "
            f"cel_meglevo: {_lista(eset.cel_meglevo)}, "
            f"forras_extra: {_lista(eset.forras_extra)}, "
            f"cel_eredetik: {_lista(eset.cel_eredetik)}, "
            f"forras_kiserok: &[{kiserok_szoveg}], "
            f"utkozok: {_lista(res['utkozok'])}, "
            f"lepesek: &[{lepes_szoveg}], "
            f"kesz_db: {res['kesz_db']}, kihagyott_db: {res['kihagyott_db']}, hibas_db: {res['hibas_db']} }},"
        )
    sorok.append("];")
    sorok.append("")
    sorok.append("#[rustfmt::skip]")
    sorok.append("pub const PASTE_MINTAK: &[PasteMegerositesMinta] = &[")
    for nev, p_res in qml_eredmeny["paste_esetek"]:
        sorok.append(
            f"    PasteMegerositesMinta {{ nev: {_szoveg(nev)}, "
            f"elindult: {'true' if p_res['elindult'] else 'false'}, "
            f"kert_megerositest: {'true' if p_res['kert_megerositest'] else 'false'}, "
            f"szurt_nevek: {_lista(p_res['szurt_nevek'])}, "
            f"kert_muvelet: {_szoveg(p_res['kert_muvelet'])} }},"
        )
    sorok.append("];")
    sorok.append("")
    sorok.append("#[rustfmt::skip]")
    sorok.append("pub const UTKULCS_MINTAK: &[UtkulcsMinta] = &[")
    for nev, bal, jobb, windows, azonos in qml_eredmeny["utkulcs_esetek"]:
        sorok.append(
            f"    UtkulcsMinta {{ nev: {_szoveg(nev)}, bal: {_szoveg(bal)}, jobb: {_szoveg(jobb)}, "
            f"windows: {'true' if windows else 'false'}, azonos: {'true' if azonos else 'false'} }},"
        )
    sorok.append("];")
    sorok.append("")

    sorok.extend(
        [
            _konstans("PASTE_COPY_CIM_ANGOL", en["paste_copy"][0]),
            _konstans("PASTE_COPY_CIM_MAGYAR", hu["paste_copy"][0]),
            _konstans("PASTE_COPY_UZENET_ANGOL", en["paste_copy"][1]),
            _konstans("PASTE_COPY_UZENET_MAGYAR", hu["paste_copy"][1]),
            _konstans("PASTE_COPY_GOMB_ANGOL", en["paste_copy"][2]),
            _konstans("PASTE_COPY_GOMB_MAGYAR", hu["paste_copy"][2]),
            _konstans("PASTE_MOVE_CIM_ANGOL", en["paste_move"][0]),
            _konstans("PASTE_MOVE_CIM_MAGYAR", hu["paste_move"][0]),
            _konstans("PASTE_MOVE_UZENET_ANGOL", en["paste_move"][1]),
            _konstans("PASTE_MOVE_UZENET_MAGYAR", hu["paste_move"][1]),
            _konstans("PASTE_MOVE_GOMB_ANGOL", en["paste_move"][2]),
            _konstans("PASTE_MOVE_GOMB_MAGYAR", hu["paste_move"][2]),
            _konstans("MOVE_CONFIRM_CIM_ANGOL", en["move_confirm"][0]),
            _konstans("MOVE_CONFIRM_CIM_MAGYAR", hu["move_confirm"][0]),
            _konstans("MOVE_CONFIRM_UZENET_ANGOL", en["move_confirm"][1]),
            _konstans("MOVE_CONFIRM_UZENET_MAGYAR", hu["move_confirm"][1]),
            _konstans("DUP_COPY_CIM_ANGOL", en["dup_copy"][0]),
            _konstans("DUP_COPY_CIM_MAGYAR", hu["dup_copy"][0]),
            _konstans("DUP_MOVE_CIM_ANGOL", en["dup_move_title"]),
            _konstans("DUP_MOVE_CIM_MAGYAR", hu["dup_move_title"]),
            _konstans("DUP_UZENET_ANGOL", en["dup_copy"][1]),
            _konstans("DUP_UZENET_MAGYAR", hu["dup_copy"][1]),
            _konstans("DUP_RENAME_ANGOL", en["dup_copy"][2]),
            _konstans("DUP_RENAME_MAGYAR", hu["dup_copy"][2]),
            _konstans("DUP_SKIP_ANGOL", en["dup_copy"][3]),
            _konstans("DUP_SKIP_MAGYAR", hu["dup_copy"][3]),
            _konstans("CANCEL_ANGOL", en["dup_copy"][4]),
            _konstans("CANCEL_MAGYAR", hu["dup_copy"][4]),
            _konstans("HIBA_CIM_ANGOL", en["error_title"]),
            _konstans("HIBA_CIM_MAGYAR", hu["error_title"]),
            _konstans("OSSZEGZES_CIM_ANGOL", en["summary_title"]),
            _konstans("OSSZEGZES_CIM_MAGYAR", hu["summary_title"]),
            "",
            "#[rustfmt::skip]",
            "pub const OSSZEGZES_MINTAK: &[OsszegzesMinta] = &[",
        ]
    )

    for en_eset, hu_eset in zip(en["osszegzes_esetek"], hu["osszegzes_esetek"], strict=True):
        nev, op, done_n, skip_n, fail_n, reason, megjelent, en_msg = en_eset
        _, _, _, _, _, _, _, hu_msg = hu_eset
        sorok.append(
            f"    OsszegzesMinta {{ nev: {_szoveg(nev)}, muvelet: {_szoveg(op)}, "
            f"kesz_db: {done_n}, kihagyott_db: {skip_n}, hibas_db: {fail_n}, "
            f"hibaok: {_szoveg(reason)}, megjelent: {'true' if megjelent else 'false'}, "
            f"angol_uzenet: {_szoveg(en_msg)}, magyar_uzenet: {_szoveg(hu_msg)} }},"
        )
    sorok.append("];")
    sorok.append("")
    sorok.extend(url_meres.tabla_sorok(en["mappa_valaszto"], hu["mappa_valaszto"], _szoveg))
    return "\n".join(sorok).encode("utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=os.environ.get("PICASAPY_ROOT"))
    parser.add_argument("--check", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if not args.picasapy:
        parser.error("Add meg a --picasapy kapcsolót vagy a PICASAPY_ROOT változót.")
    picasapy = Path(args.picasapy).resolve()
    if not (picasapy / "src" / "picasapy").is_dir():
        parser.error("A --picasapy nem PicasaPy forrásgyökér.")
    sys.path.insert(0, str(picasapy / "src"))
    ideiglenes_alap = Path(__file__).resolve().parents[3] / ".tmp"
    ideiglenes_alap.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="fajlmuveletek-302-", dir=ideiglenes_alap) as temp:
        for valtozo in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
            os.environ[valtozo] = str(Path(temp) / valtozo.lower())
        eredmeny = tabla_forras(picasapy, Path(temp).resolve())
    if args.check is not None:
        if eredmeny != args.check.read_bytes():
            sys.stderr.write("A futtatott PicasaPy-kimenet eltér a beágyazott táblától.\n")
            return 1
        sys.stdout.write("A futtatott PicasaPy-kimenet bájtra egyezik a beágyazott táblával.\n")
        return 0
    if args.output is not None:
        args.output.write_bytes(eredmeny)
        return 0
    sys.stdout.buffer.write(eredmeny)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
