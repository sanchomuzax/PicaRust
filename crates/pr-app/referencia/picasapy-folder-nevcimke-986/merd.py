import os, signal

signal.alarm(300)

import argparse
import shutil
import sys
from pathlib import Path

ITT = Path(__file__).resolve().parent
sys.path.insert(0, str(ITT.parents[1] / "tests"))

import athelyezes_kep_picasapy as inditas


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    args = parser.parse_args()
    munka = args.munka.resolve()
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    app, _state, window, keptar = inditas._indit(args.picasapy.resolve(), munka)

    from PySide6.QtCore import QObject, QPointF
    from PySide6.QtQml import QQmlExpression, qmlContext

    folder = sorted(path for path in keptar.iterdir() if path.is_dir())[0]
    menu = window.findChildren(QObject, "folderContextMenu")[0]
    menu.setProperty("folderPath", str(folder))
    expression = QQmlExpression(qmlContext(menu), menu, "popup(20, 60)")
    expression.evaluate()
    if expression.hasError():
        raise RuntimeError(expression.error().toString())
    inditas._var(app, 50)

    item = window.findChildren(QObject, "folderMenuAddNameTags")[0]
    if not item.property("enabled"):
        raise RuntimeError("a Névcímkék hozzáadása tétel nem aktív")
    position = item.mapToScene(QPointF(0, 0))
    x, y = round(position.x()), round(position.y())
    width, height = round(item.width()), round(item.height())
    if width != 204 or height != 29:
        raise RuntimeError(f"váratlan menüsor-méret: {width}x{height}")
    window.grabWindow().copy(x, y - height * 3, width, height * 4).save(
        str(ITT / "mappa-nevcimke-menu.png")
    )
    print(f"folderMenuAddNameTags {x} {y} {width} {height} enabled=True", flush=True)
    os._exit(0)


if __name__ == "__main__":
    main()
