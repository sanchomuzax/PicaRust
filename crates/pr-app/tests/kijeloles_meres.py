#!/usr/bin/env python3
"""A PicasaPy kijelölési függvényeinek fej nélküli, rögzített mérése."""

from __future__ import annotations

import json
import os
import re
import sys
from pathlib import Path

sys.dont_write_bytecode = True

from PySide6.QtCore import QCoreApplication, Qt
from PySide6.QtQml import QJSEngine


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


def _source_functions(root: Path) -> list[str]:
    qml = root / "src/picasapy/app/qml/PicasaPy"
    requested = {
        "MainLibrarySelectionState.qml": [
            "handleThumbClick",
            "clearSelection",
            "_currentGroup",
            "_groupRows",
            "selectAll",
            "_folderOfRow",
            "_selectionInFolder",
            "onStatusChanged",
        ],
        "LightboxFeedSelection.qml": [
            "lassoIndexes",
            "beginLasso",
            "_lassoResult",
            "updateLasso",
            "applyLasso",
            "applyThumbClick",
        ],
        "LightboxFeed.qml": [
            "_activeGroupRange",
            "_groupRangeOfRow",
            "_csoportraVagva",
            "jumpToGroupEdge",
            "extendToGroupEdge",
            "moveSelection",
            "extendSelection",
            "_arrowKey",
        ],
        "groups.js": ["rangeOf", "rangeOfPath"],
    }
    result = []
    for filename, names in requested.items():
        path = qml / filename
        source = path.read_text(encoding="utf-8")
        for name in names:
            result.append(_function(source, name, path))
    return result


def _evaluate(engine: QJSEngine, source: str, label: str) -> None:
    value = engine.evaluate(source, label)
    if value.isError():
        raise RuntimeError(f"QJSEngine hiba ({label}): {value.toString()}")


def _measured_table(root: Path) -> str:
    application = QCoreApplication.instance() or QCoreApplication([])
    engine = QJSEngine()
    selection = root / "src/picasapy/app/qml/selection.js"
    lasso = root / "src/picasapy/app/qml/PicasaPy/lasso.js"
    for path in (selection, lasso):
        source = re.sub(r"(?m)^\.pragma library\s*$", "", path.read_text(encoding="utf-8"))
        _evaluate(engine, source, path.name)

    qt_source = (
        "var Qt = {ControlModifier: "
        f"{int(Qt.KeyboardModifier.ControlModifier.value)}, ShiftModifier: "
        f"{int(Qt.KeyboardModifier.ShiftModifier.value)}}};"
    )
    _evaluate(engine, qt_source, "Qt-modifier")
    _evaluate(
        engine,
        "var Selection = {toggled:toggled, range:range, allRows:allRows, "
        "withAdded:withAdded}; var Lasso = {normalizedRect:normalizedRect, "
        "hitRows:hitRows, merged:merged};",
        "segédkönyvtárak",
    )

    runtime = r"""
var grid = {};
var appWindow = {};
var feed = grid;
var controller = {};
var hostWindow = {};
var hostController = {};
var columns = 1;
var results = [];
var root = {};
var Groups = {};
Object.defineProperty(this, "selectionAnchor", {
    get: function() { return grid.selectionAnchor; },
    set: function(value) { grid.selectionAnchor = value; }
});
Object.defineProperty(this, "lassoSnapshot", {
    get: function() { return grid.lassoSnapshot; },
    set: function(value) { grid.lassoSnapshot = value; }
});
Object.defineProperty(this, "lassoActive", {
    get: function() { return grid.lassoActive; },
    set: function(value) { grid.lassoActive = value; }
});
function configure(total, groups, currentFolder) {
    var photos = {
        groupRange: function(row) {
            for (var i = 0; i < groups.length; ++i) {
                var g = groups[i];
                if (row >= g.start && row < g.start + g.count)
                    return [g.start, g.start + g.count - 1];
            }
            return [];
        },
        rowCount: function() { return total; },
        navigate: function(row, direction, width) {
            var delta = direction === "left" ? -1 : direction === "right" ? 1
                : direction === "up" ? -width : direction === "down" ? width : 0;
            var next = row + delta;
            return next >= 0 && next < total ? next : -1;
        }
    };
    hostController = {
        photos: photos,
        feedGroups: groups,
        currentFolder: currentFolder
    };
    controller = hostController;
    appWindow = {selectedIndexes: [], selectedIndex: -1};
    hostWindow = appWindow;
    columns = 1;
    grid = {
        appWindow: appWindow,
        ctl: hostController,
        controller: hostController,
        columns: columns,
        selectionAnchor: -1,
        nominalCellWidth: 10,
        cellHeight: 10,
        lassoSnapshot: [],
        lassoActive: false
    };
    feed = grid;
    grid.applyThumbClick = applyThumbClick;
    grid.lassoIndexes = lassoIndexes;
    grid.beginLasso = beginLasso;
    grid._lassoResult = _lassoResult;
    grid.updateLasso = updateLasso;
    grid.applyLasso = applyLasso;
    grid._arrowKey = _arrowKey;
    grid.moveSelection = moveSelection;
    grid.extendSelection = extendSelection;
    grid.jumpToGroupEdge = jumpToGroupEdge;
    grid.extendToGroupEdge = extendToGroupEdge;
    grid._groupRangeOfRow = _groupRangeOfRow;
    grid._csoportraVagva = _csoportraVagva;
    appWindow.handleThumbClick = function(index, modifiers) {
        handleThumbClick(index, modifiers);
    };
    appWindow._currentGroup = function() { return _currentGroup(); };
    appWindow._groupRows = function() { return _groupRows(); };
    appWindow._folderOfRow = function(row) { return _folderOfRow(row); };
    root = {
        _lastFolder: currentFolder,
        _selectionInFolder: function(path) { return _selectionInFolder(path); },
        clearSelection: function() { clearSelection(); }
    };
}
function capture(name) {
    results.push([name, appWindow.selectedIndexes.join(","),
        appWindow.selectedIndex, grid.selectionAnchor]);
}
function rows(text) { return text === "" ? [] : text.split(",").map(Number); }
function scrollToRow(row) { return row; }
function cancelRevealAfterViewer() {}
"""
    _evaluate(engine, runtime, "mérési környezet")
    for function_source in _source_functions(root):
        _evaluate(engine, function_source, "PicasaPy-QML")
    _evaluate(engine, "Groups.rangeOfPath = rangeOfPath;", "mappacsoport-függvény")

    scenarios = r"""
configure(0, [], "");
capture("ures_nezet");

configure(1, [{start:0, count:1, path:"A"}], "A");
feed.applyThumbClick(0, 0);
capture("egy_elem_kattintas");

configure(6, [{start:0, count:6, path:"A"}], "A");
feed.applyThumbClick(3, 0);
feed.applyThumbClick(1, Qt.ControlModifier);
feed.applyThumbClick(2, Qt.ControlModifier);
capture("ctrl_sorrend_es_kikapcsolas");

configure(6, [{start:0, count:6, path:"A"}], "A");
appWindow.selectedIndexes = [2]; appWindow.selectedIndex = 2;
feed.applyThumbClick(0, Qt.ShiftModifier);
capture("shift_horgony_nelkul");

configure(6, [{start:0, count:6, path:"A"}], "A");
feed.applyThumbClick(2, 0);
feed.applyThumbClick(5, Qt.ShiftModifier);
capture("shift_horgonnyal");

configure(6, [{start:0, count:3, path:"A"}, {start:3, count:3, path:"B"}], "A");
feed.applyThumbClick(1, 0);
feed.applyThumbClick(4, Qt.ShiftModifier);
capture("shift_csoporthatar");

configure(6, [{start:0, count:3, path:"A"}, {start:3, count:3, path:"B"}], "B");
feed.applyThumbClick(4, 0);
feed.applyThumbClick(5, Qt.ControlModifier);
feed.applyThumbClick(1, Qt.ControlModifier | Qt.ShiftModifier);
capture("ctrl_shift_horgonyos");

function measureLasso(name, x1, y1, x2, y2, modifiers) {
    configure(15, [{start:10, count:5, path:"A"}], "A");
    appWindow.selectedIndexes = [11, 14];
    feed.beginLasso();
    feed.updateLasso(10, 5, 24, x1, y1, x2, y2, modifiers);
    feed.applyLasso(10, 5, 24, x1, y1, x2, y2, modifiers);
    capture(name);
}
measureLasso("lasszo_nincs_modosito", 1, 1, 23, 9, 0);
measureLasso("lasszo_shift", 1, 1, 23, 9, Qt.ShiftModifier);
measureLasso("lasszo_ctrl", 1, 1, 23, 9, Qt.ControlModifier);
measureLasso("lasszo_ctrl_shift", 1, 1, 23, 9,
    Qt.ControlModifier | Qt.ShiftModifier);
measureLasso("lasszo_csoport_vege", 0, 0, 23, 99, 0);
measureLasso("lasszo_effektiv_pitch", 11, 1, 13, 9, 0);
measureLasso("lasszo_forditott_huzas", 23, 9, 1, 1, 0);

configure(15, [{start:10, count:5, path:"A"}], "A");
appWindow.selectedIndexes = [13]; appWindow.selectedIndex = 13;
grid.selectionAnchor = 4;
feed.beginLasso();
feed.updateLasso(10, 5, 24, 1, 1, 23, 9, 0);
capture("lasszo_huzas");
feed.updateLasso(10, 5, 24, 0, 0, 0, 0, 0);
capture("lasszo_visszahuzas");
feed.applyLasso(10, 5, 24, 0, 0, 0, 0, 0);
capture("lasszo_felengedes");

configure(15, [{start:10, count:5, path:"A"}], "A");
appWindow.selectedIndexes = [11];
feed.beginLasso();
feed.updateLasso(10, 5, 24, 1, 1, 11, 9, Qt.ShiftModifier);
feed.applyLasso(10, 5, 24, 1, 1, 11, 9, Qt.ShiftModifier);
feed.updateLasso(10, 5, 24, 1, 11, 11, 19, Qt.ShiftModifier);
capture("lasszo_masodik_huzas");

configure(15, [{start:10, count:5, path:"A"}], "A");
appWindow.selectedIndexes = [11]; appWindow.selectedIndex = 11;
feed.updateLasso(10, 5, 24, 1, 11, 11, 19, Qt.ShiftModifier);
capture("lasszo_frissites_kezdes_nelkul");

configure(15, [{start:10, count:5, path:"A"}], "A");
appWindow.selectedIndexes = [11]; appWindow.selectedIndex = 11;
feed.applyLasso(10, 5, 24, 1, 11, 11, 19, 0);
capture("lasszo_felengedes_kezdes_nelkul");

configure(8, [{start:0, count:8, path:"A"}], "A");
feed.applyThumbClick(2, 0);
grid._arrowKey({modifiers:Qt.ShiftModifier}, "left"); capture("shift_nyil_bal");
grid._arrowKey({modifiers:Qt.ShiftModifier}, "left"); capture("shift_nyil_balabb");
grid._arrowKey({modifiers:Qt.ShiftModifier}, "right"); capture("shift_iranyvaltas");
grid._arrowKey({modifiers:Qt.ShiftModifier}, "right");
grid._arrowKey({modifiers:Qt.ShiftModifier}, "right"); capture("shift_nyil_mindket_irany");

configure(4, [{start:0, count:4, path:"A"}], "A");
appWindow.selectedIndexes = [2]; appWindow.selectedIndex = 2;
grid._arrowKey({modifiers:Qt.ShiftModifier}, "left");
capture("shift_nyil_horgony_nelkul");

configure(6, [{start:0, count:3, path:"A"}, {start:3, count:3, path:"B"}], "A");
feed.applyThumbClick(2, 0);
grid._arrowKey({modifiers:Qt.ShiftModifier}, "right");
capture("shift_nyil_csoporthatar");

configure(6, [{start:0, count:6, path:"A"}], "A");
appWindow.selectedIndexes = [2]; appWindow.selectedIndex = 2;
grid.selectionAnchor = 2;
feed.extendToGroupEdge(true); capture("shift_end_horgonyval");
configure(6, [{start:0, count:6, path:"A"}], "A");
appWindow.selectedIndexes = [2]; appWindow.selectedIndex = 2;
grid.selectionAnchor = 2;
feed.extendToGroupEdge(false); capture("shift_home_horgonyval");
configure(6, [{start:0, count:6, path:"A"}], "A");
feed.extendToGroupEdge(false); capture("shift_home_horgony_nelkul");
configure(6, [{start:0, count:6, path:"A"}], "A");
appWindow.selectedIndexes = [2]; appWindow.selectedIndex = 2;
grid.selectionAnchor = 2;
feed.jumpToGroupEdge(true); capture("end_ugras");
feed.jumpToGroupEdge(false); capture("home_ugras");

configure(8, [{start:0, count:3, path:"A"}, {start:3, count:5, path:"B"}], "B");
feed.applyThumbClick(4, 0);
appWindow._groupRows = function() { return _groupRows(); };
selectAll(); capture("mindet_jelenlegi_csoport");
configure(5, [], "");
selectAll(); capture("mindet_csoport_nelkul");
configure(5, [{start:0, count:0, path:"A"}], "A");
appWindow.selectedIndexes = [2]; appWindow.selectedIndex = 2;
selectAll(); capture("mindet_ures_csoport");

configure(6, [{start:0, count:3, path:"A"}, {start:3, count:3, path:"B"}], "A");
feed.applyThumbClick(2, 0);
hostController.currentFolder = "B";
onStatusChanged(); capture("mappavalt_torol");
feed.applyThumbClick(4, 0); capture("mappavalt_utan_kattintas");
"""
    _evaluate(engine, scenarios, "eseménysorozatok")
    value = engine.evaluate("JSON.stringify(results)")
    if value.isError():
        raise RuntimeError(value.toString())
    measured = json.loads(value.toString())
    del application
    lines = ["|".join(str(field) for field in row) for row in measured]
    return 'pub const PICASAPY_MERES: &str = r###"' + "\n".join(lines) + '\n"###;\n'


def main() -> int:
    root_value = os.environ.get("PICASAPY_ROOT")
    if not root_value:
        print("Állítsd be a PICASAPY_ROOT változót a PicasaPy munkafára.", file=sys.stderr)
        return 2
    root = Path(root_value)
    measured = _measured_table(root)
    expected_file = Path(__file__).resolve().parents[1] / "src/kijeloles_tesztek.rs"
    if expected_file.exists():
        source = expected_file.read_text(encoding="utf-8")
        match = re.search(
            r'pub const PICASAPY_MERES: &str = r###"(.*?)"###;', source, re.DOTALL
        )
        if match is None:
            print("A Rust tesztben nem található a mérési tábla.", file=sys.stderr)
            return 1
        embedded = 'pub const PICASAPY_MERES: &str = r###"' + match.group(1) + '"###;\n'
        if measured != embedded:
            print("A mért kimenet eltér a Rust tesztbe ágyazott táblától.", file=sys.stderr)
            return 1
    sys.stdout.write(measured)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
