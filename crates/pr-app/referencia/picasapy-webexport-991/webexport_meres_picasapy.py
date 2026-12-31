import os
import signal

signal.alarm(300)

import shutil
import sys
import time
from pathlib import Path

os.environ.update(
    {
        "QT_QPA_PLATFORM": "offscreen",
        "QT_QUICK_BACKEND": "software",
        "QML_DISABLE_DISK_CACHE": "1",
        "QT_QPA_PLATFORMTHEME": "",
    }
)

REPO = Path.cwd()
PICASAPY = Path(os.environ.get("PICASAPY_ROOT") or Path.home() / ".local/share/picarust-merce/picasapy")
sys.path.insert(0, str(REPO / "crates/pr-app/tests"))
sys.path.insert(0, str(PICASAPY / "src"))

import athelyezes_kep_picasapy as ath  # noqa: E402

# semleges hely: a célmappa útja a képen is látszik
MUNKA = Path("/tmp/picasapy-webexport")
KIMENET = REPO / ".tmp/webexport_meres_ki"
shutil.rmtree(MUNKA, ignore_errors=True)
shutil.rmtree(KIMENET, ignore_errors=True)
MUNKA.mkdir(parents=True, exist_ok=True)
KIMENET.mkdir(parents=True, exist_ok=True)

qt_app, state, ablak, keptar = ath._indit(PICASAPY, MUNKA)

from PySide6.QtCore import QObject, QPointF, Qt  # noqa: E402
from PySide6.QtQml import QQmlExpression, qmlContext  # noqa: E402


def var(db=20):
    ath._var(qt_app, db)


def keres(gyoker, nev):
    t = gyoker.findChild(QObject, nev)
    if t is None:
        raise RuntimeError(f"nincs elem: {nev}")
    return t


def leiras(elem, sorok, melyseg=0):
    if not elem.isVisible():
        return
    nev = elem.objectName()
    szoveg = elem.property("text")
    if nev or szoveg:
        hely = elem.mapToScene(QPointF(0, 0))
        betu = elem.property("font")
        szin = elem.property("color")
        sorok.append(
            f"{'  ' * melyseg}{elem.metaObject().className()[:20]} {nev} "
            f"({hely.x():.1f},{hely.y():.1f} {elem.width():.1f}x{elem.height():.1f}) "
            f"text={szoveg!r} enabled={elem.isEnabled()} "
            f"font={betu.family() + ' ' + str(betu.pixelSize()) if betu else ''} "
            f"color={szin.name() if szin else ''}"
        )
    for g in elem.childItems():
        leiras(g, sorok, melyseg + 1)


def kifejezes(targy, szoveg):
    e = QQmlExpression(qmlContext(targy), targy, szoveg)
    v = e.evaluate()
    if e.hasError():
        raise RuntimeError(e.error().toString())
    return v[0] if isinstance(v, tuple) else v


# 1. Menu item states
log = []
for nev in (
    "menuFolderWebExport",
    "menuToolsPublishFtp",
):
    elem = keres(ablak, nev)
    log.append(f"default {nev}: enabled={elem.isEnabled()} text={elem.property('text')!r}")

# 2. Open WebExportDialog in HTML mode
kifejezes(ablak, "openWebExport()")
var(30)
dlg = kifejezes(ablak, "webExportDialog.item")
if dlg is None:
    raise RuntimeError("webExportDialog.item is None")
var(20)
kep_html = dlg.grabWindow()
kep_html.save(str(KIMENET / "webexport-html.png"))
geo = [f"## html_dialog {kep_html.width()}x{kep_html.height()} title={dlg.title()!r}"]
geo.append(
    f"albumTitle={dlg.property('albumTitle')!r} targetFolder={dlg.property('targetFolder')!r} "
    f"templateId={dlg.property('templateId')!r}"
)
leiras(dlg.contentItem(), geo)

# Switch to XML template to see height change
kifejezes(dlg, "templateIndex = templates.findIndex(function(t){ return t.id === 'xml' })")
var(15)
kep_xml = dlg.grabWindow()
kep_xml.save(str(KIMENET / "webexport-xml.png"))
geo.append(f"## xml_dialog {kep_xml.width()}x{kep_xml.height()}")

# Open sizeBox dropdown to inspect options/geometry
size_box = keres(dlg, "webExportSizeBox")
geo.append(f"sizeBox model={size_box.property('model')!r} currentIndex={size_box.property('currentIndex')!r}")
movie_box = keres(dlg, "webExportMovieBox")
geo.append(f"movieBox model={movie_box.property('model')!r} currentIndex={movie_box.property('currentIndex')!r}")

# Cancel dialog during export (askCancelExport)
kifejezes(dlg, "askCancelExport()")
var(20)
cancel_dlg = keres(dlg, "webExportCancelDialog")
kep_cancel = dlg.grabWindow()
kep_cancel.save(str(KIMENET / "webexport-cancel.png"))
geo.append(f"## cancel_dialog visible={cancel_dlg.property('visible')} w={cancel_dlg.property('width')} h={cancel_dlg.property('height')}")
leiras(dlg.contentItem(), geo)
kifejezes(cancel_dlg, "close()")
var(10)

# Switch to FTP mode with no accounts -> FtpAccountDialog opens
kifejezes(dlg, "openFtp()")
var(30)
ftp_acc_dlg = keres(dlg, "ftpAccountDialog")
kep_ftp_acc = dlg.grabWindow()
kep_ftp_acc.save(str(KIMENET / "ftp-account-dialog.png"))
geo.append(f"## ftp_account_dialog visible={ftp_acc_dlg.property('visible')} w={ftp_acc_dlg.property('width')} h={ftp_acc_dlg.property('height')}")
leiras(dlg.contentItem(), geo)

# Close FtpAccountDialog and capture WebExportDialog in FTP mode
kifejezes(ftp_acc_dlg, "close()")
var(20)
kep_ftp = dlg.grabWindow()
kep_ftp.save(str(KIMENET / "webexport-ftp.png"))
geo.append(f"## ftp_dialog {kep_ftp.width()}x{kep_ftp.height()} title={dlg.title()!r}")
leiras(dlg.contentItem(), geo)

(KIMENET / "geometria.txt").write_text("\n".join(log + geo) + "\n", encoding="utf-8")
print("DONE", flush=True)
os._exit(0)
