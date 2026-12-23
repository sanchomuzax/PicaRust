"""PicasaPy referencia a menüsor saját tételéhez és buboréksúgójához."""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path


BEILLESZTES_HELYE = '''            sorra_kattint(
                eszkoz_menu,
                "it.subMenu && it.subMenu.objectName === 'menuToolsExperimental'",
            )
            sorra_kattint(
                kiserleti_menu,
                "it.subMenu && (it.subMenu.title === 'Keresés...'"
'''

MENUTETEL_FELVETELE = '''            sorra_kattint(
                eszkoz_menu,
                "it.subMenu && it.subMenu.objectName === 'menuToolsExperimental'",
            )
            sajat_tetel = next(
                (
                    elem
                    for elem in ablak.findChildren(QObject)
                    if elem.objectName() == "menuToolsDedupManager"
                ),
                None,
            )
            if sajat_tetel is None:
                raise RuntimeError("a menuToolsDedupManager nem talalhato")
            kifejezes = QQmlExpression(
                qmlContext(kiserleti_menu),
                kiserleti_menu,
                "(function(){for(var i=0;i<count;i++){var it=itemAt(i);"
                "if(it.objectName==='menuToolsDedupManager'){"
                "var p=it.mapToGlobal(Qt.point(it.width/2,0));"
                "return [p.x,p.y]}}return null})()",
            )
            pont = kifejezes.evaluate()
            if kifejezes.hasError() or pont is None:
                raise RuntimeError("a sajat menutetel helye nem merheto")
            pont = pont[0] if isinstance(pont, tuple) else pont
            pont = pont.toVariant() if hasattr(pont, "toVariant") else pont
            hely = QPoint(round(float(pont[0])), round(float(pont[1])))
            helyi = sajat_tetel.window().mapFromGlobal(hely)
            kiserleti_menu.setProperty("currentIndex", 2)
            QTest.mouseMove(sajat_tetel.window(), helyi)
            from PySide6.QtCore import QUrl
            from PySide6.QtQml import QQmlComponent, QQmlContext, qmlEngine

            context = QQmlContext(qmlContext(sajat_tetel))
            # A PicaRust a saját nevét írja ki, gondolatjel helyett kötőjellel. A dobozok
            # csak azonos szöveggel vethetők össze képpontra, ezért a replika is ezt kapja.
            szoveg = str(sajat_tetel.property("sajatSugo"))
            szoveg = szoveg.replace("PicasaPy", "PicaRust").replace(chr(0x2014), "-")
            context.setContextProperty("referenciaSugo", szoveg)
            context.setContextProperty("referenciaSugoX", helyi.x())
            context.setContextProperty("referenciaSugoY", helyi.y())
            buborek = QQmlComponent(qmlEngine(sajat_tetel))
            qml = (
                "import QtQuick\\n"
                "import QtQuick.Controls\\n"
                "ToolTip {\\n"
                "    objectName: 'menusorSajatReferenciaSugo'\\n"
                "    parent: Overlay.overlay\\n"
                "    text: referenciaSugo\\n"
                "    delay: 0\\n"
                "    timeout: 30000\\n"
                "    x: referenciaSugoX - implicitWidth / 2\\n"
                "    y: referenciaSugoY - implicitHeight - 4\\n"
                "    visible: true\\n"
                "}\\n"
            )
            buborek.setData(qml.encode("utf-8"), QUrl("inline:menusor-sajat-referencia.qml"))
            hatarido = time.monotonic() + 3.0
            while buborek.isLoading() and time.monotonic() < hatarido:
                qt_app.processEvents()
                time.sleep(0.01)
            if buborek.isLoading():
                raise RuntimeError("a PicasaPy súgóreplikája időtúllépéssel fordult")
            if buborek.isError():
                raise RuntimeError("a PicasaPy súgóreplikája nem fordult le: " + str(buborek.errors()))
            referencia_buborek = buborek.create(context)
            if referencia_buborek is None:
                raise RuntimeError("a PicasaPy súgóreplikája nem jött létre: " + str(buborek.errors()))
            referencia_buborek.setProperty("parent", ablak.contentItem())
            referencia_buborek.open()
            hatarido = time.monotonic() + 3.0
            while not referencia_buborek.property("visible") and time.monotonic() < hatarido:
                qt_app.processEvents()
                time.sleep(0.02)
            if not referencia_buborek.property("visible"):
                raise RuntimeError("a PicasaPy súgóreplika nem vált láthatóvá")
            print("PicasaPy súgóreplika látható:", referencia_buborek.property("visible"))
            _var_allando_kepre(qt_app, ablak).save(
                str(kimenet / "picasapy-eszkozok-kiserleti-sajat.png")
            )
            sorra_kattint(
                kiserleti_menu,
                "it.subMenu && (it.subMenu.title === 'Keresés...'"
'''


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()

    repo = Path(__file__).resolve().parents[3]
    forras = repo / "crates/pr-app/tests/racs_kep_picasapy.py"
    szoveg = forras.read_text(encoding="utf-8")
    if BEILLESZTES_HELYE not in szoveg:
        raise RuntimeError("a PicasaPy menümérő szerkezete megváltozott")

    ideiglenes = repo / ".tmp/racs_kep_picasapy_sajat.py"
    ideiglenes.parent.mkdir(parents=True, exist_ok=True)
    ideiglenes.write_text(szoveg.replace(BEILLESZTES_HELYE, MENUTETEL_FELVETELE, 1), encoding="utf-8")
    munka = args.munka.expanduser().resolve()
    staging = munka.with_name(munka.name + "-kepek")
    kimenet = args.kimenet.expanduser().resolve()
    kimenet.mkdir(parents=True, exist_ok=True)
    kornyezet = os.environ.copy()
    kornyezet["QT_QPA_PLATFORM"] = "offscreen"
    kornyezet["QT_QUICK_BACKEND"] = "software"

    try:
        subprocess.run(
            [
                sys.executable,
                "-B",
                str(ideiglenes),
                "--picasapy",
                str(args.picasapy.expanduser().resolve()),
                "--munka",
                str(munka),
                "--kimenet",
                str(staging),
                "--menusor-measure",
            ],
            check=True,
            env=kornyezet,
        )
        cel = staging / "picasapy-eszkozok-kiserleti-sajat.png"
        if not cel.is_file():
            raise RuntimeError("a PicasaPy sajat menutetele nem rajzolodott ki")
        shutil.copy2(cel, kimenet / cel.name)
    finally:
        if staging.is_dir():
            shutil.rmtree(staging)
        ideiglenes.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
