"""A mappapanel párbeszédeinek futtatott PicasaPy-mérése (#325).

A megadott PicasaPy-checkout saját QML-harnessét indítja el, megnyitja a
párbeszédeket, majd a futó QML-objektumok szövegét és gombjait olvassa ki.
A műveleti útvonalakat a forrásból is ellenőrzi. Az eredmény Rust-tábla;
`--check` esetén bájtra hasonlítja a beágyazott mintával.

Futtatás a PicaRust gyökeréből:

    python -B crates/pr-app/tests/mappapanel_megerosites_meres.py \
        --picasapy <PicasaPy gyökér>

Ellenőrzés:

    python -B crates/pr-app/tests/mappapanel_megerosites_meres.py \
        --picasapy <PicasaPy gyökér> \
        --check crates/pr-app/tests/data/mappapanel_megerosites_meres.rs
"""

from __future__ import annotations

import argparse
import importlib.util
import os
import shutil
import sys
import types
from pathlib import Path

sys.dont_write_bytecode = True

MINTA_ALBUM = "Nyaralás"
MINTA_SZEMELY = "Teszt Elek"
MINTA_UT = "/mintatar/Fenykeptar/Minta"

UTVONALAK = {
    "album_torles": (
        'controller.deleteAlbum(pendingToken)',
        "pendingToken = \"\"",
    ),
    "mappa_lomtárba": (
        "fileOpsController.deleteFolder(deleteFolderConfirm.pendingPath)",
        "deleteFolderConfirm.pendingPath = \"\"",
    ),
    "mappa_konyvtarbol": (
        "controller.removeFolder(folderContextMenu.folderPath)",
        "folderContextMenu.folderPath !== \"\"",
    ),
    "gyujtemeny_eltavolitasa": (
        "controller.deleteCollection(collectionContextMenu.collectionName)",
        "folderPane.refreshCustomCollections()",
    ),
    "gyujtemeny_bezarasa": (
        "controller.setCollectionClosed(closeCollectionConfirm.pendingName, true)",
        "closeCollectionConfirm.pendingName = \"\"",
    ),
    "szemelyalbum_eltavolitasa": (
        'action: "remove_album"',
        "peopleAlbumDeleteConfirmation.reject()",
    ),
    "mappa_athelyezese": (
        "fileOpsController.moveFolder(",
        "folderPane._movingFolder = \"\"",
    ),
}


def _call_js(obj, name: str, *args) -> None:
    from PySide6.QtCore import Q_ARG, QMetaObject, Qt

    typed = [Q_ARG("QVariant", value) for value in args]
    if not QMetaObject.invokeMethod(
        obj, name, Qt.ConnectionType.DirectConnection, *typed
    ):
        raise RuntimeError(f"a PicasaPy QML-hívás sikertelen: {name}")


def _wait(qt_app, condition, label: str) -> None:
    import time

    hatarido = time.monotonic() + 3.0
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        if condition():
            return
        time.sleep(0.01)
    raise RuntimeError(f"a QML-állapot nem érkezett meg: {label}")


def _child(root, name: str):
    from PySide6.QtCore import QObject

    item = root.findChild(QObject, name)
    if item is None:
        raise RuntimeError(f"a PicasaPy QML-elem nem található: {name}")
    return item


def _gombok(dialog, prefix: str) -> list[str]:
    labels = []
    for suffix in ("Yes", "No", "Cancel"):
        name = f"{prefix}{suffix}Button"
        item = dialog.findChild(__import__("PySide6.QtCore", fromlist=["QObject"]).QObject, name)
        if item is not None and item.property("visible"):
            labels.append(str(item.property("text")))
    return labels


def _fokusz(dialog, gombnevek: tuple[str, ...]) -> str | None:
    from PySide6.QtCore import QObject

    for nev in gombnevek:
        gomb = dialog.findChild(QObject, nev)
        if gomb is not None and bool(gomb.property("activeFocus")):
            return str(gomb.property("text"))
    return None


def _megerosito(dialog, prefix: str, message_name: str) -> dict:
    message = _child(dialog, message_name).property("text")
    remember = dialog.findChild(
        __import__("PySide6.QtCore", fromlist=["QObject"]).QObject,
        f"{prefix}RememberCheck",
    )
    checkbox = None
    if remember is not None and remember.property("visible"):
        checkbox = str(remember.property("text"))
    return {
        "title": str(dialog.property("title")),
        "message": str(message),
        "buttons": _gombok(dialog, prefix),
        "checkbox": checkbox,
        "checkbox_checked": bool(remember.property("checked")) if checkbox else False,
        "decision_key": str(dialog.property("decisionKey")) or None,
        "focus": _fokusz(
            dialog,
            tuple(f"{prefix}{suffix}Button" for suffix in ("Yes", "No", "Cancel")),
        ),
        "icon": str(dialog.property("iconType") or "none"),
    }


def _helyi_ut(ertek) -> str:
    from PySide6.QtCore import QUrl

    if hasattr(ertek, "toLocalFile"):
        return ertek.toLocalFile()
    szoveg = str(ertek)
    return QUrl(szoveg).toLocalFile() if szoveg.startswith("file:") else szoveg


def _picasapy_harness(root: Path):
    sys.path.insert(0, str(root / "src"))
    sys.path.insert(0, str(root))
    sys.path.insert(0, str(root / "tests"))
    try:
        __import__("pytest")
    except ModuleNotFoundError:
        def fixture(*args, **_kwargs):
            if args and callable(args[0]):
                return args[0]
            return lambda function: function

        def fail(message):
            raise AssertionError(message)

        pytest = types.ModuleType("pytest")
        pytest.fixture = fixture
        pytest.fail = fail
        sys.modules["pytest"] = pytest
    spec = importlib.util.spec_from_file_location(
        "picasapy_qml_harness", root / "tests/app/qml_functional/conftest.py"
    )
    if spec is None or spec.loader is None:
        raise RuntimeError("a PicasaPy QML-harness nem tölthető be")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module._build_qml_app


def _meres(picasapy: Path, temp_root: Path) -> list[dict]:
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    from PySide6.QtGui import QGuiApplication

    qt_app = QGuiApplication.instance() or QGuiApplication([])
    builder = _picasapy_harness(picasapy)
    generator = builder(qt_app, temp_root)
    window, controller, engine = next(generator)
    from PySide6.QtCore import QObject

    pane = next(
        (
            item
            for item in window.findChildren(QObject)
            if "MainFolderPane" in item.metaObject().className()
        ),
        None,
    )
    if pane is None:
        raise RuntimeError("a FolderPane nem érhető el a PicasaPy főablakából")

    eredmenyek = []
    try:
        _call_js(pane, "_askDeleteAlbum", "0123456789abcdef", MINTA_ALBUM)
        dialog = _child(window, "deleteAlbumDialog")
        _wait(qt_app, lambda: dialog.property("visible"), "Delete Album")
        eredmenyek.append({
            "id": "album_torles",
            **_megerosito(dialog, "deleteAlbum", "deleteAlbumMessageLabel"),
        })
        dialog.close()

        _call_js(pane, "torlesLomtarba", MINTA_UT)
        dialog = _child(window, "deleteFolderConfirmDialog")
        _wait(qt_app, lambda: dialog.property("visible"), "Delete Folder")
        eredmenyek.append({
            "id": "mappa_lomtárba",
            **_megerosito(dialog, "deleteFolderConfirm", "deleteFolderConfirmMessageLabel"),
        })
        dialog.close()

        _call_js(pane, "eltavolitasAPicasabol", MINTA_UT)
        dialog = _child(window, "removeFolderConfirmDialog")
        _wait(qt_app, lambda: dialog.property("visible"), "Confirm")
        eredmenyek.append({
            "id": "mappa_konyvtarbol",
            **_megerosito(dialog, "removeFolderConfirm", "removeFolderConfirmMessageLabel"),
        })
        dialog.close()

        controller.createCollection("Minta gyűjtemény")
        controller.moveFolderToCollection(
            str(controller.currentFolder), "Minta gyűjtemény"
        )
        qt_app.processEvents()
        menu = _child(window, "collectionContextMenu")
        menu.setProperty("collectionName", "Minta gyűjtemény")
        menu.removeRequested.emit()
        dialog = _child(window, "removeCollectionConfirmDialog")
        _wait(qt_app, lambda: dialog.property("visible"), "gyűjtemény eltávolítása")
        eredmenyek.append({
            "id": "gyujtemeny_eltavolitasa",
            **_megerosito(dialog, "removeCollectionConfirm", "removeCollectionConfirmMessageLabel"),
        })
        dialog.close()

        if not controller.closingHidesEverything("Minta gyűjtemény"):
            raise RuntimeError("a futó PicasaPy-minta nem fedi le az utolsó gyűjteményt")
        _call_js(pane, "requestCollectionCloseToggle", "Minta gyűjtemény", False)
        dialog = _child(window, "closeCollectionConfirmDialog")
        _wait(qt_app, lambda: dialog.property("visible"), "Close Last Collection?")
        eredmenyek.append({
            "id": "gyujtemeny_bezarasa",
            **_megerosito(dialog, "closeCollectionConfirm", "closeCollectionConfirmMessageLabel"),
        })
        dialog.close()

        people = _child(window, "peopleAlbumDeleteConfirmation")
        people.setProperty("personName", MINTA_SZEMELY)
        people.setProperty("personId", "0123456789abcdef")
        people.open()
        _wait(qt_app, lambda: people.property("visible"), "Remove People")
        eredmenyek.append({
            "id": "szemelyalbum_eltavolitasa",
            "title": str(people.property("title")),
            "message": str(_child(people, "peopleAlbumDeleteMessage").property("text")),
            "buttons": [
                str(_child(people, "peopleAlbumDeleteConfirmButton").property("text")),
                str(_child(people, "peopleAlbumDeleteCancelButton").property("text")),
            ],
            "checkbox": str(_child(people, "peopleAlbumDeleteOnlineFacesCheckBox").property("text")),
            "checkbox_checked": bool(
                _child(people, "peopleAlbumDeleteOnlineFacesCheckBox").property("checked")
            ),
            "decision_key": None,
            "focus": _fokusz(
                people,
                (
                    "peopleAlbumDeleteConfirmButton",
                    "peopleAlbumDeleteCancelButton",
                ),
            ),
            "icon": "none",
        })
        people.close()

        _call_js(pane, "mozgatasMappara", str(controller.currentFolder))
        picker = _child(window, "moveFolderDialog")
        _wait(qt_app, lambda: picker.property("visible"), "Browse for Folder")
        kezdo = _helyi_ut(picker.property("currentFolder"))
        forras = _helyi_ut(controller.currentFolder)
        kezdomappa = (
            "forras"
            if os.path.normcase(os.path.normpath(kezdo))
            == os.path.normcase(os.path.normpath(forras))
            else "mas"
        )
        eredmenyek.append({
            "id": "mappa_athelyezese",
            "title": str(picker.property("title")),
            "message": "",
            "buttons": [
                str(picker.property("acceptLabel")),
                str(picker.property("rejectLabel")),
            ],
            "checkbox": None,
            "checkbox_checked": False,
            "decision_key": None,
            "focus": None,
            "icon": "none",
            "kezdomappa": kezdomappa,
        })
        picker.close()
    finally:
        try:
            next(generator)
        except StopIteration:
            pass
    return eredmenyek


def _forras_utvonalak_ellenorzese(picasapy: Path) -> None:
    menus = (picasapy / "src/picasapy/app/qml/PicasaPy/FolderPaneMenus.qml").read_text(encoding="utf-8")
    pane = (picasapy / "src/picasapy/app/qml/PicasaPy/FolderPane.qml").read_text(encoding="utf-8")
    allas = menus + "\n" + pane
    for muvelet, (elfogad, elutasit) in UTVONALAK.items():
        if elfogad not in allas:
            raise RuntimeError(f"a PicasaPy igen-útja megváltozott: {muvelet}")
        if muvelet in {"album_torles", "mappa_lomtárba", "gyujtemeny_bezarasa"} and elutasit not in allas:
            raise RuntimeError(f"a PicasaPy elutasítási útja megváltozott: {muvelet}")


def _rust_sor(szoveg: str) -> str:
    import json

    return json.dumps(szoveg, ensure_ascii=False)


def _rust_tabla(mintak: list[dict]) -> bytes:
    sorok = [
        "// A táblát a mappapanel_megerosites_meres.py futó PicasaPy-kimenete írta.",
        "// Kézzel nem szerkesztendő; a mérő `--check` kapcsolója bájtra hasonlít.",
        "const MERES_MINTAK: &[MeresMinta] = &[",
    ]
    for minta in mintak:
        gombok = ", ".join(_rust_sor(gomb) for gomb in minta["buttons"])
        checkbox = "None" if minta["checkbox"] is None else f"Some({_rust_sor(minta['checkbox'])})"
        decision_key = (
            "None"
            if minta["decision_key"] is None
            else f"Some({_rust_sor(minta['decision_key'])})"
        )
        fokusz = (
            "None"
            if minta["focus"] is None
            else f"Some({_rust_sor(minta['focus'])})"
        )
        kezdomappa = (
            "None"
            if minta.get("kezdomappa") is None
            else f"Some({_rust_sor(minta['kezdomappa'])})"
        )
        cim = _rust_sor(minta["title"])
        sorok.extend([
            "    MeresMinta {",
            f"        azonosito: {_rust_sor(minta['id'])},",
            f"        cim: {cim},",
            f"        uzenet: {_rust_sor(minta['message'])},",
            f"        gombok: &[{gombok}],",
            f"        jelolonegyzet: {checkbox},",
            f"        jelolve_alapbol: {str(minta['checkbox_checked']).lower()},",
            f"        dontesi_kulcs: {decision_key},",
            f"        fokusz_gomb: {fokusz},",
            f"        ikon: {_rust_sor(minta['icon'])},",
            f"        kezdomappa: {kezdomappa},",
            "    },",
        ])
    sorok.append("];")
    return ("\n".join(sorok) + "\n").encode("utf-8")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument("--check", type=Path)
    parser.add_argument("--temp-root", type=Path, default=Path.cwd() / ".tmp")
    args = parser.parse_args()
    root = args.picasapy.resolve()
    if not (root / "src/picasapy/app/qml/Main.qml").is_file():
        parser.error("a --picasapy nem PicasaPy-checkout")
    args.temp_root.mkdir(parents=True, exist_ok=True)
    temp_root = args.temp_root / "mappapanel-megerosites-meres"
    if temp_root.exists():
        shutil.rmtree(temp_root)
    temp_root.mkdir()
    try:
        _forras_utvonalak_ellenorzese(root)
        tartalom = _rust_tabla(_meres(root, temp_root))
    finally:
        shutil.rmtree(temp_root, ignore_errors=True)
    if args.check:
        aktualis = args.check.read_bytes()
        if tartalom != aktualis:
            sys.stderr.write("A PicasaPy futtatott mérése eltér a beágyazott táblától.\n")
            return 1
        return 0
    sys.stdout.buffer.write(tartalom)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
