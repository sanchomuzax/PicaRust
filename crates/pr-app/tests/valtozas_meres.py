#!/usr/bin/env python3
"""A PicasaPy rácsfrissítési kijelölésének fej nélküli mérése."""

from __future__ import annotations

import json
import os
import re
import shutil
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

from PySide6.QtCore import QCoreApplication
from PySide6.QtQml import QJSEngine

from valtozas_mintak import (
    _BEJARHATATLAN_MINTAK,
    _IDEGEN,
    _IDEGEN_ESZKOZ_MINTAK,
    _KULSO_KEP,
    _KULSO_LINK,
    _Minta,
    _fajlt_ir,
    _idegen_ures_mappa,
    _reszleges_measure,
)


def _function(source: str, name: str, path: Path) -> str:
    match = re.search(rf"\bfunction\s+{re.escape(name)}\s*\(", source)
    if match is None:
        raise RuntimeError(f"Hiányzik a(z) {name} függvény: {path.name}")
    start = match.start()
    brace = source.find("{", match.end())
    if brace < 0:
        raise RuntimeError(f"Nincs törzs a(z) {name} függvényhez: {path.name}")

    depth = 0
    state = "code"
    quote = ""
    index = brace
    while index < len(source):
        char = source[index]
        next_char = source[index + 1] if index + 1 < len(source) else ""
        if state == "line":
            if char == "\n":
                state = "code"
        elif state == "block":
            if char == "*" and next_char == "/":
                state = "code"
                index += 1
        elif state == "string":
            if char == "\\":
                index += 1
            elif char == quote:
                state = "code"
        elif char == "/" and next_char == "/":
            state = "line"
            index += 1
        elif char == "/" and next_char == "*":
            state = "block"
            index += 1
        elif char in "'\"`":
            state = "string"
            quote = char
        elif char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return source[start : index + 1]
        index += 1
    raise RuntimeError(f"Lezáratlan függvénytörzs: {name}")


def _evaluate(engine: QJSEngine, source: str, label: str) -> None:
    value = engine.evaluate(source, label)
    if value.isError():
        raise RuntimeError(f"QJSEngine hiba ({label}): {value.toString()}")


def _integer(engine: QJSEngine, source: str, label: str) -> int:
    value = engine.evaluate(source, label)
    if value.isError():
        raise RuntimeError(f"QJSEngine hiba ({label}): {value.toString()}")
    return value.toInt()


def _viewer_measure(root: Path) -> list[str]:
    sys.path.insert(0, str(root / "src"))
    from picasapy.app.photo_grid_model import PhotoGridModel
    from picasapy.index.queries import PhotoRecord

    def photo(photo_id: int, name: str) -> PhotoRecord:
        return PhotoRecord(
            id=photo_id,
            folder_path="/picasapy-meres/album",
            name=name,
            kind="image",
            size=1,
            mtime_ns=1,
            star=False,
            caption=None,
            keywords=None,
            rotate_steps=0,
            filters=None,
            taken_at=None,
            orientation=1,
            width=100,
            height=100,
        )

    model = PhotoGridModel()
    a, b, c, d = photo(1, "a.jpg"), photo(2, "b.jpg"), photo(3, "c.jpg"), photo(4, "d.jpg")
    model.set_photos((a, b, c))

    geometry_path = root / "src/picasapy/app/qml/PicasaPy/PhotoViewerGeometryActions.qml"
    navigation_path = root / "src/picasapy/app/qml/PicasaPy/PhotoViewerNavigation.qml"
    engine = QJSEngine()
    engine.globalObject().setProperty("photosModel", engine.newQObject(model))
    for path, names in (
        (geometry_path, ("_videoE", "_hasVisiblePreview", "_par", "_photoPar")),
        (navigation_path, ("urlAt",)),
    ):
        source = path.read_text(encoding="utf-8")
        for name in names:
            _evaluate(engine, _function(source, name, path), name)
    _evaluate(
        engine,
        "var viewer = {photosModel: photosModel, currentIndex: 1, layoutMode: '1up', "
        "aktivOldal: 'bal', editCtl: {previewSource: ''}, "
        "masodikEditCtl: {previewSource: ''}, "
        "forrasMeret: function() { return {}; }}; "
        "viewer._videoE = _videoE; viewer._par = _par; viewer._photoPar = _photoPar; "
        "viewer.urlAt = urlAt;",
        "nézőmodell",
    )
    _evaluate(engine, "viewer._photoPar(viewer.currentIndex).url", "kezdeti nézőkép")

    workspace_path = root / "src/picasapy/app/qml/PicasaPy/MainWindowWorkspace.qml"
    workspace_source = workspace_path.read_text(encoding="utf-8")
    for name in ("capture", "restore"):
        _evaluate(engine, _function(workspace_source, name, workspace_path), name)
    _evaluate(
        engine,
        "var workspace = {hostWindow: {viewerOpen: true}, "
        "hostController: {photos: photosModel}}; "
        "var photoViewerLoader = {item: viewer}; "
        "var viewerPhotoAnchor = {pendingPhotoId: '', capture: capture, restore: restore};",
        "nézőkép-horgony",
    )

    def photos_change(fotok: tuple[PhotoRecord, ...]) -> None:
        _evaluate(engine, "viewerPhotoAnchor.capture()", "nézőkép-horgony mentése")
        model.set_photos(fotok)
        QCoreApplication.processEvents()
        _evaluate(engine, "viewerPhotoAnchor.restore()", "nézőkép-horgony visszaállítása")

    photos_change((a, c))
    kozepso = engine.evaluate("viewer._photoPar(viewer.currentIndex).url")
    if kozepso.isError():
        raise RuntimeError(f"QJSEngine hiba (törölt középső kép): {kozepso.toString()}")
    kozepso_sor = _integer(engine, "viewer.currentIndex", "törölt középső kép sorszáma")

    model.set_photos((a, b, c))
    engine.evaluate("viewer.currentIndex = 2")
    photos_change((a, b))
    QCoreApplication.processEvents()
    utolso = engine.evaluate("viewer._photoPar(viewer.currentIndex).url")
    if utolso.isError():
        raise RuntimeError(f"QJSEngine hiba (törölt utolsó kép): {utolso.toString()}")
    utolso_sor = _integer(engine, "viewer.currentIndex", "törölt utolsó kép sorszáma")

    photos_change((a, b, d))
    utolso_ujra_novekedett = engine.evaluate("viewer._photoPar(viewer.currentIndex).url")
    if utolso_ujra_novekedett.isError():
        raise RuntimeError(
            f"QJSEngine hiba (megnőtt lista kiesett indexnél): {utolso_ujra_novekedett.toString()}"
        )
    utolso_ujra_novekedett_sor = _integer(
        engine, "viewer.currentIndex", "megnőtt lista nézősora"
    )

    model.set_photos((a, b, c))
    engine.evaluate("viewer.currentIndex = 1")
    photos_change((b, c))
    elotte_torolt = engine.evaluate("viewer._photoPar(viewer.currentIndex).url")
    if elotte_torolt.isError():
        raise RuntimeError(f"QJSEngine hiba (nézett előtti kép törlése): {elotte_torolt.toString()}")
    elotte_torolt_sor = _integer(engine, "viewer.currentIndex", "nézett előtti kép törlése utáni sor")
    return [
        f"nezo_kozepso_kep_torlese|{kozepso_sor}|{kozepso.toString()}",
        f"nezo_utolso_kep_torlese|{utolso_sor}|{utolso.toString()}",
        f"nezo_utolso_kep_torlese_utan_uj_kep|{utolso_ujra_novekedett_sor}|{utolso_ujra_novekedett.toString()}",
        f"nezo_elotte_kep_torlese|{elotte_torolt_sor}|{elotte_torolt.toString()}",
    ]


_URES_GYOKER_MINTAK = (
    _Minta("gyoker_egyetlen_nem_kep_fajllal", fajlok=("jegyzet.txt",)),
    _Minta("gyoker_egyetlen_ures_mappaval", mappak=("ures",)),
    _Minta("gyoker_csak_picasa_ini", fajlok=(".picasa.ini",)),
    _Minta("gyoker_csak_regi_picasa_ini", fajlok=("Picasa.ini",)),
    _Minta("kiurult_almappa_csak_inivel", fajlok=("album/.picasa.ini",)),
    _Minta("rejtett_mappa_csak_inivel", fajlok=(".picasaoriginals/.picasa.ini",)),
)

#: A gyári névszűrővel kizárt almappa (#306).
_NEVSZURT_MINTAK = (
    _Minta("gyoker_csak_temp_mappaval", mappak=("temp",)),
    _Minta("gyoker_csak_originals_mappaval_keppel", fajlok=("Originals/regi.jpg",)),
    _Minta("gyoker_csak_thumbs_mappaval_keppel", fajlok=("Thumbs/kicsi.jpg",)),
    _Minta("ures_almappaban_nevszurt_mappa", mappak=("ures/temp",)),
    _Minta("rejtett_mappaban_nevszurt_mappa", mappak=(".rejtett/temp",)),
    _Minta("gyoker_temp_nevu_fajllal", fajlok=("temp",)),
    _Minta("gyoker_temp2_mappaval", mappak=("temp2",)),
    _Minta(
        "nevszurt_mappa_uj_kepe_nem_latszik",
        kepek=("testver/testver.jpg",),
        fajlok=("temp/uj.jpg",),
    ),
    _Minta("regi_nevszurt_mappa_kepe_nem_latszik", kepek=("Originals/eredeti.jpg",)),
)

#: A szimbolikus linkes almappa (#306). Csak unixon mérhetők: Windowson a link létrehozásához
#: külön jog kell.
_LINK_MINTAK = (
    _Minta("uj_linkelt_almappa_keppel", kepek=_KULSO_KEP, linkek=_KULSO_LINK),
    _Minta(
        "uj_linkelt_almappa_csak_inivel",
        fajlok=("../kulso/.picasa.ini",),
        linkek=_KULSO_LINK,
    ),
    _Minta("uj_linkelt_ures_almappa", mappak=("../kulso",), linkek=_KULSO_LINK),
    _Minta("regi_linkelt_almappa_keppel", kepek=_KULSO_KEP, kezdo_linkek=_KULSO_LINK),
    _Minta(
        "linkelt_almappa_kiurul_ini_marad",
        kepek=_KULSO_KEP,
        kezdo_linkek=_KULSO_LINK,
        torlendo=("../kulso",),
        fajlok=("../kulso/.picasa.ini",),
    ),
    _Minta(
        "linkelt_almappa_torott_linkke_valik",
        kepek=_KULSO_KEP,
        kezdo_linkek=_KULSO_LINK,
        torlendo=("../kulso",),
    ),
    _Minta(
        "torott_linkelt_almappa_testver_mellett",
        kepek=("testver/testver.jpg", *_KULSO_KEP),
        kezdo_linkek=_KULSO_LINK,
        torlendo=("../kulso",),
    ),
    _Minta(
        "linkelt_almappa_linkhurokka_valik",
        kepek=("testver/testver.jpg", *_KULSO_KEP),
        kezdo_linkek=_KULSO_LINK,
        torlendo=("link",),
        linkek=(("link", "link"),),
    ),
    _Minta("nevszurt_nevu_link_kepes_mappara", kepek=_KULSO_KEP, linkek=(("temp", "../kulso"),)),
    _Minta("nevszurt_nevu_torott_link", linkek=(("temp", "../nincs_ilyen"),)),
    _Minta("rejtett_link_kepes_mappara", kepek=_KULSO_KEP, linkek=((".rejtett", "../kulso"),)),
    _Minta(
        "link_nevszurt_nevu_celra",
        kepek=("../kulso/temp/kulso.jpg",),
        linkek=(("link", "../kulso/temp"),),
    ),
    _Minta("korbe_mutato_link", linkek=(("koros", "."),)),
    _Minta("rendszerutra_mutato_link", linkek=(("rendszer", "/usr/share"),)),
    _Minta(
        "kepfajlra_mutato_link",
        kepek=_KULSO_KEP,
        linkek=(("masolat.jpg", "../kulso/kulso.jpg"),),
    ),
)

#: Ezek a sorok csak unixon mérhetők: Windowson a mode-0 mappa olvasható marad, ezért ott a
#: mérő nem írja ki őket, és a Rust-teszt nem unixos táblája sem várja.
_OLVASHATATLAN_MINTAK = (
    _Minta("gyoker_olvashatatlan_almappaval", zart="olvashatatlan"),
    _Minta(
        "olvashatatlan_almappa_kepes_testverrel",
        kepek=("testver/testver.jpg", "zart/zart.jpg"),
        zart="zart",
    ),
    _Minta(
        "gyoker_ini_es_olvashatatlan_almappa",
        kepek=("zart/zart.jpg",),
        fajlok=(".picasa.ini",),
        zart="zart",
    ),
    _Minta(
        "nevszurt_es_olvashatatlan_almappa",
        kepek=("zart/zart.jpg",),
        mappak=("temp",),
        zart="zart",
    ),
    _Minta(
        "linkelt_olvashatatlan_celmappa",
        kepek=("testver/testver.jpg", *_KULSO_KEP),
        kezdo_linkek=_KULSO_LINK,
        zart="../kulso",
    ),
    _Minta(
        "linkelt_elerhetetlen_celut",
        kepek=("testver/testver.jpg", "../szulo/kulso/kulso.jpg"),
        kezdo_linkek=(("link", "../szulo/kulso"),),
        zart="../szulo",
    ),
)


def _unix_sorok_merhetok() -> bool:
    return os.name == "posix"


def _olvashatatlanna_tesz(mappa: Path) -> None:
    mappa.mkdir(exist_ok=True)
    mappa.chmod(0)
    if os.access(mappa, os.R_OK):
        raise RuntimeError(
            "A mode-0 mappa olvasható maradt (root?), az olvashatatlan mappás sor nem mérhető."
        )


def _bejarhatatlanna_tesz(mappa: Path) -> None:
    mappa.chmod(0o444)
    if not os.access(mappa, os.R_OK) or os.access(mappa, os.X_OK):
        raise RuntimeError(
            "A mode-0444 mappa bejárható maradt (root?), a be nem járható mappás sor nem mérhető."
        )


def _linkeket_keszit(lib_dir: Path, linkek: tuple[tuple[str, str], ...]) -> None:
    for link, cel in linkek:
        celut = _idegen_ures_mappa(lib_dir) if cel == _IDEGEN else lib_dir / cel
        (lib_dir / link).symlink_to(celut)


def _torol(ut: Path) -> None:
    if ut.is_symlink():
        ut.unlink()
    else:
        shutil.rmtree(ut)


def _ures_gyoker_sor(tmp_dir: Path, minta: _Minta) -> str:
    from picasapy.app.photo_grid_model import PhotoGridModel
    from picasapy.index import all_photos, open_index, sync_tree

    case_dir = tmp_dir / minta.nev
    lib_dir = case_dir / "keptar"
    for nev in ("album/kep.jpg", *minta.kepek):
        _fajlt_ir(lib_dir / nev, b"kep")
    _linkeket_keszit(lib_dir, minta.kezdo_linkek)
    zart = lib_dir / minta.zart if minta.zart else None
    bejarhatatlan = lib_dir / minta.bejarhatatlan if minta.bejarhatatlan else None
    with open_index(case_dir / "index.db") as conn:
        sync_tree(conn, lib_dir, incremental=False)
        model = PhotoGridModel()
        model.set_photos(tuple(all_photos(conn)))
        before_count = model.rowCount()
        for nev in ("album", *minta.torlendo):
            _torol(lib_dir / nev)
        for nev in minta.mappak:
            (lib_dir / nev).mkdir(parents=True)
        for nev in minta.fajlok:
            _fajlt_ir(lib_dir / nev, b"[Picasa]\n" if nev.endswith(".ini") else b"nem kep")
        _linkeket_keszit(lib_dir, minta.linkek)
        try:
            if zart is not None:
                _olvashatatlanna_tesz(zart)
            if bejarhatatlan is not None:
                _bejarhatatlanna_tesz(bejarhatatlan)
            sync_tree(conn, lib_dir, incremental=False)
            model.set_photos(tuple(all_photos(conn)))
            after_count = model.rowCount()
            after_names = [Path(model.filePathAt(i)).name for i in range(after_count)]
        finally:
            for tiltott in (zart, bejarhatatlan):
                if tiltott is not None and tiltott.exists():
                    tiltott.chmod(0o700)
    return f"{minta.nev}|{before_count}|{after_count}|{','.join(after_names)}"


def _sync_grid_measure(root: Path) -> tuple[list[str], str]:
    src = str(root / "src")
    if src not in sys.path:
        sys.path.insert(0, src)
    from picasapy.app.photo_grid_model import PhotoGridModel
    from picasapy.index import all_photos, open_index, sync_tree

    mintak = _URES_GYOKER_MINTAK + _NEVSZURT_MINTAK
    if _unix_sorok_merhetok():
        mintak += _OLVASHATATLAN_MINTAK + _LINK_MINTAK
        mintak += _BEJARHATATLAN_MINTAK + _IDEGEN_ESZKOZ_MINTAK
    with tempfile.TemporaryDirectory(prefix="picasapy-valtozas-meres-") as tmp:
        tmp_dir = Path(tmp)
        empty_root_rows = [_ures_gyoker_sor(tmp_dir, minta) for minta in mintak]

        mod_dir = tmp_dir / "modosult"
        lib_dir = mod_dir / "keptar"
        album_dir = lib_dir / "album"
        album_dir.mkdir(parents=True)
        for name in ("a.jpg", "b.jpg", "c.jpg"):
            (album_dir / name).write_bytes(b"kezd")
        db_path = mod_dir / "index.db"
        with open_index(db_path) as conn:
            sync_tree(conn, lib_dir, incremental=False)
            model = PhotoGridModel()
            model.set_photos(tuple(all_photos(conn)))

            engine = QJSEngine()
            selection_path = root / "src/picasapy/app/qml/selection.js"
            qml_path = root / "src/picasapy/app/qml/PicasaPy/MainWindowPhotoSelection.qml"
            selection = re.sub(
                r"(?m)^\.pragma library\s*$", "", selection_path.read_text(encoding="utf-8")
            )
            _evaluate(engine, selection, selection_path.name)
            feed_selection_path = (
                root / "src/picasapy/app/qml/PicasaPy/LightboxFeedSelection.qml"
            )
            _evaluate(
                engine,
                _function(
                    feed_selection_path.read_text(encoding="utf-8"),
                    "applyThumbClick",
                    feed_selection_path,
                ),
                "applyThumbClick",
            )
            for name in ("captureSelection", "restoreSelection"):
                _evaluate(
                    engine,
                    _function(qml_path.read_text(encoding="utf-8"), name, qml_path),
                    name,
                )
            engine.globalObject().setProperty("photosModel", engine.newQObject(model))
            _evaluate(
                engine,
                "var Selection = {remapByIds: remapByIds, range: range};"
                "var Qt = {ShiftModifier: 1, ControlModifier: 2};"
                "var hostController = {photos: photosModel};"
                "var hostWindow = {selectedIndexes: [1], selectedIndex: 1};"
                "hostWindow.handleThumbClick = function(index, modifiers) {"
                "hostWindow.selectedIndexes = [Number(index)];"
                "hostWindow.selectedIndex = Number(index);};"
                "var feed = {selectionAnchor: -1, appWindow: hostWindow,"
                "_csoportraVagva: function(anchor, target) { return target; }};"
                "var photoSelectionState = {pendingSelectedIds: [], pendingAnchorId: ''};"
                "photoSelectionState.captureSelection = captureSelection;"
                "photoSelectionState.restoreSelection = restoreSelection;",
                "módosított kép kijelölés mentése",
            )
            _evaluate(
                engine,
                "applyThumbClick(1, 0); photoSelectionState.captureSelection();",
                "módosított kép kijelölése",
            )
            (album_dir / "b.jpg").write_bytes(b"modositott hosszabb tartalom")
            sync_tree(conn, lib_dir, incremental=False)
            model.set_photos(tuple(all_photos(conn)))
            _evaluate(engine, "photoSelectionState.restoreSelection();", "visszaállítás")
            sel = engine.evaluate(
                "hostWindow.selectedIndexes.join(',') + '|' + hostWindow.selectedIndex"
                " + '|' + feed.selectionAnchor"
            )
            if sel.isError():
                raise RuntimeError(f"QJSEngine hiba (módosult kép kijelölése): {sel.toString()}")
            mod_row = f"modosult_kep_kijelolese|{sel.toString()}"
    return empty_root_rows, mod_row


def _measured_table(root: Path) -> str:
    application = QCoreApplication.instance() or QCoreApplication([])
    engine = QJSEngine()
    selection_path = root / "src/picasapy/app/qml/selection.js"
    qml_path = root / "src/picasapy/app/qml/PicasaPy/MainWindowPhotoSelection.qml"
    feed_selection_path = root / "src/picasapy/app/qml/PicasaPy/LightboxFeedSelection.qml"
    selection = re.sub(
        r"(?m)^\.pragma library\s*$", "", selection_path.read_text(encoding="utf-8")
    )
    _evaluate(engine, selection, selection_path.name)
    for name in ("captureSelection", "restoreSelection"):
        _evaluate(engine, _function(qml_path.read_text(encoding="utf-8"), name, qml_path), name)
    _evaluate(
        engine,
        _function(feed_selection_path.read_text(encoding="utf-8"), "applyThumbClick", feed_selection_path),
        "applyThumbClick",
    )

    runtime = r"""
var Selection = {remapByIds: remapByIds, range: range};
var photoIds = [];
var hostController = {};
var hostWindow = {};
var photoSelectionState = {pendingSelectedIds: [], pendingAnchorId: ""};
var results = [];
var Qt = {ShiftModifier: 1, ControlModifier: 2};
var feed = {
    selectionAnchor: -1,
    appWindow: null,
    _csoportraVagva: function(anchor, target) { return target; }
};
function configure(ids, selected, cursor, anchor) {
    photoIds = ids.slice();
    hostController.photos = {
        idAt: function(row) {
            return row >= 0 && row < photoIds.length ? String(photoIds[row]) : "";
        },
        rowOfId: function(id) {
            return photoIds.indexOf(Number(id));
        }
    };
    hostWindow.selectedIndexes = selected.slice();
    hostWindow.selectedIndex = cursor;
    feed.selectionAnchor = anchor;
    feed.appWindow = hostWindow;
    hostWindow.handleThumbClick = function(index, modifiers) {
        hostWindow.selectedIndexes = [Number(index)];
        hostWindow.selectedIndex = Number(index);
    };
    photoSelectionState.pendingSelectedIds = [];
    photoSelectionState.pendingAnchorId = "";
}
function changePhotos(ids) {
    photoSelectionState.captureSelection();
    photoIds = ids.slice();
    photoSelectionState.restoreSelection();
}
function capture(name) {
    results.push([name, hostWindow.selectedIndexes.join(","),
        hostWindow.selectedIndex, feed.selectionAnchor]);
}
"""
    _evaluate(engine, runtime, "mérési környezet")
    _evaluate(engine, "photoSelectionState.captureSelection = captureSelection;", "QML capture")
    _evaluate(engine, "photoSelectionState.restoreSelection = restoreSelection;", "QML restore")

    scenarios = r"""
configure([101, 102, 103, 104], [1, 3], 1, 1);
changePhotos([101, 103, 104]);
capture("kijelolt_kep_torlese");

configure([101, 102, 103, 104], [0, 2], 1, 1);
changePhotos([101, 103, 104]);
capture("kurzor_alatti_kep_torlese");

configure([201, 202, 301, 302], [1, 2], 1, 1);
changePhotos([301, 302]);
capture("egesz_mappa_megszunese");

configure([101, 102, 103], [1], 1, 1);
changePhotos([101, 201, 103]);
capture("atnevezes_torles_es_uj");

configure([101, 102, 103, 104], [0, 2], 2, 2);
changePhotos([101, 102, 104]);
capture("horgonykep_torlese");

configure([101, 102, 103, 104], [2, 3], 3, 2);
changePhotos([101, 102, 104]);
capture("horgony_nem_kurzor_torlese");

configure([101, 102, 103], [1], 1, 1);
changePhotos([99, 101, 102, 103]);
capture("uj_kep_kijeloles_mellett");

configure([101, 102], [0, 1], 1, 1);
changePhotos([]);
capture("minden_kep_torlese");

configure([100, 101, 102, 103], [2, 0], 0, 0);
changePhotos([100, 102, 103]);
capture("rendezetlen_kijeloles_torles_utan");

configure([101, 102, 103, 104], [], -1, -1);
applyThumbClick(2, 0);
changePhotos([102, 103, 104]);
capture("horgonykezelo_fuggveny_es_modellcsere");
"""
    _evaluate(engine, scenarios, "eseménysorozatok")
    value = engine.evaluate("JSON.stringify(results)")
    if value.isError():
        raise RuntimeError(value.toString())
    measured = json.loads(value.toString())
    viewer = _viewer_measure(root)
    empty_root_rows, mod_row = _sync_grid_measure(root)
    reszleges_rows = _reszleges_measure(root)
    del application
    return (
        "".join("|".join(str(field) for field in row) + "\n" for row in measured)
        + "".join(line + "\n" for line in viewer)
        + mod_row
        + "\n"
        + "".join(line + "\n" for line in empty_root_rows)
        + "".join(line + "\n" for line in reszleges_rows)
    )


def main() -> int:
    root_value = os.environ.get("PICASAPY_ROOT")
    if not root_value:
        print("Állítsd be a PICASAPY_ROOT változót a PicasaPy munkafára.", file=sys.stderr)
        return 2
    measured = _measured_table(Path(root_value))
    if "--measure" in sys.argv[1:]:
        sys.stdout.write(measured)
        return 0
    tests_dir = Path(__file__).resolve().parents[1] / "src"
    expected_specs = (
        (tests_dir / "valtozas_alkalmaz_tesztek.rs", "PICASAPY_MERES"),
        (tests_dir / "valtozas_alkalmaz_tesztek.rs", "PICASAPY_NEZO_MERES"),
        (tests_dir / "valtozas_alkalmaz_tesztek.rs", "PICASAPY_MODOSULT_MERES"),
        (tests_dir / "munkasok_ures_gyoker_tesztek.rs", "PICASAPY_URES_GYOKER_MERES"),
        (tests_dir / "munkasok_ures_gyoker_tesztek.rs", "PICASAPY_NEVSZURT_MERES"),
    )
    if _unix_sorok_merhetok():
        expected_specs += (
            (tests_dir / "munkasok_ures_gyoker_tesztek.rs", "PICASAPY_OLVASHATATLAN_MERES"),
            (tests_dir / "munkasok_ures_gyoker_tesztek.rs", "PICASAPY_LINK_MERES"),
            (tests_dir / "munkasok_ures_gyoker_tesztek.rs", "PICASAPY_BEJARHATATLAN_MERES"),
            (tests_dir / "munkasok_ures_gyoker_tesztek.rs", "PICASAPY_IDEGEN_ESZKOZ_MERES"),
        )
    expected_specs += ((tests_dir / "munkasok_ures_gyoker_tesztek.rs", "PICASAPY_RESZLEGES_MERES"),)
    expected_tables = []
    for path, name in expected_specs:
        source = path.read_text(encoding="utf-8")
        match = re.search(
            rf'pub const {name}: &str = r###"(.*?)"###;', source, re.DOTALL
        )
        if match is None:
            print(f"A Rust tesztben nem található a mérési tábla: {name}.", file=sys.stderr)
            return 1
        expected_tables.append(match.group(1))
    expected = "".join(expected_tables)
    if measured != expected:
        print("A PicasaPy-mérés eltér a Rust-teszt táblájától.", file=sys.stderr)
        return 1
    sys.stdout.write(measured)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
