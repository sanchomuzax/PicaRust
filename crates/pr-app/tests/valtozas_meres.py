#!/usr/bin/env python3
"""A PicasaPy rácsfrissítési kijelölésének fej nélküli mérése."""

from __future__ import annotations

import json
import os
import re
import sys
from pathlib import Path

sys.dont_write_bytecode = True

from PySide6.QtCore import QCoreApplication, QUrl
from PySide6.QtQml import QQmlComponent, QQmlEngine, QJSEngine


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
    a, b, c = photo(1, "a.jpg"), photo(2, "b.jpg"), photo(3, "c.jpg")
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
    state_path = root / "src/picasapy/app/qml/PicasaPy/PhotoViewerState.qml"
    qml_engine = QQmlEngine()
    component = QQmlComponent(qml_engine, QUrl.fromLocalFile(str(state_path)))
    state = component.create()
    if state is None:
        raise RuntimeError("Nem tölthető be a PicasaPy PhotoViewerState")
    state.setProperty("photosModel", model)
    state.setProperty("currentIndex", 1)
    QCoreApplication.processEvents()
    model.set_photos((a, c))
    QCoreApplication.processEvents()
    kozepso = engine.evaluate("viewer._photoPar(viewer.currentIndex).url")
    if kozepso.isError():
        raise RuntimeError(f"QJSEngine hiba (törölt középső kép): {kozepso.toString()}")
    kozepso_sor = state.property("currentIndex")

    model.set_photos((a, b, c))
    state.setProperty("currentIndex", 2)
    engine.evaluate("viewer.currentIndex = 2")
    model.set_photos((a, b))
    QCoreApplication.processEvents()
    utolso = engine.evaluate("viewer._photoPar(viewer.currentIndex).url")
    if utolso.isError():
        raise RuntimeError(f"QJSEngine hiba (törölt utolsó kép): {utolso.toString()}")
    utolso_sor = state.property("currentIndex")
    return [
        f"nezo_kozepso_kep_torlese|{kozepso_sor}|{kozepso.toString()}",
        f"nezo_utolso_kep_torlese|{utolso_sor}|{utolso.toString()}",
    ]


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
    del application
    return "".join("|".join(str(field) for field in row) + "\n" for row in measured) + "".join(
        line + "\n" for line in viewer
    )


def main() -> int:
    root_value = os.environ.get("PICASAPY_ROOT")
    if not root_value:
        print("Állítsd be a PICASAPY_ROOT változót a PicasaPy munkafára.", file=sys.stderr)
        return 2
    measured = _measured_table(Path(root_value))
    expected_file = Path(__file__).resolve().parents[1] / "src/valtozas_alkalmaz_tesztek.rs"
    source = expected_file.read_text(encoding="utf-8")
    expected_tables = []
    for name in ("PICASAPY_MERES", "PICASAPY_NEZO_MERES"):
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
