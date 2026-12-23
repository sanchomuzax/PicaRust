"""A #403 diavetítés PicasaPy-oldali offscreen képkészítője.

Közös próbaképtárat készít, felépíti rajta a futó PicasaPy főablakát kijelző
nélkül (`1000x680`, magyar felülettel), majd elindítja a diavetítést és menti a
PicaRusttal összevethető képernyőképeket:
- `szunet`: első kép, szüneteltetve, látható kezelősávval;
- `felirat`: első kép fájlnév-felirattal (`filename` mód);
- `listavege`: utolsó kép szüneteltetve (nagyítócsúszka, tiltott Következő gomb).

`--hibas` (#441): a második kép nem dekódolható, a vetítés azon, szüneteltetve
indul, és csak a `hibas` kép készül (`picasapy-diavetites-hibas.png`); ezt a
külön `crates/pr-app/referencia/picasapy-diavetites-hibas` mappába kell kérni.

`--foto <fájl>` (#638): az első dia a megadott valódi fotó, a vetítés azon áll,
szüneteltetve, és csak a `foto` kép készül (`picasapy-diavetites-foto.png`, mellé
a `geometria.txt` a dia helyével); ezt a külön
`crates/pr-app/referencia/picasapy-diavetites-638` mappába kell kérni.

`--skalazott <fájl>` (#666): a megadott fotóval elkészíti a lista végi nagyítás
(`picasapy-diavetites-nagyitas.png`, `imageZoomValue=0.75`) és a kenburns
képkocka (`picasapy-diavetites-kenburns.png`, `scale=1.12`) PicasaPy-referenciáit
a `crates/pr-app/referencia/picasapy-diavetites-666` mappába.
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path

SZELES, MAGAS = 1000, 680
ALAP_IDO = 1_700_000_000
KEPEK = (
    ("nyar", "kep-0.png", (70, 110, 160)),
    ("nyar", "kep-1.png", (170, 60, 50)),
    ("nyar", "kep-2.png", (60, 140, 90)),
)


def _picasapy_src(picasapy: Path) -> Path:
    src = picasapy / "src"
    if (src / "picasapy").is_dir():
        return src
    if (picasapy / "picasapy").is_dir():
        return picasapy
    raise FileNotFoundError(f"Nem talalhato a picasapy csomag itt: {picasapy}")


def keptar_keszit(gyoker: Path, foto: Path | None = None, skalazott: Path | None = None) -> None:
    from PIL import Image

    for idx, (mappa, nev, szin) in enumerate(KEPEK):
        cel_mappa = gyoker / mappa
        cel_mappa.mkdir(parents=True, exist_ok=True)
        ut = cel_mappa / nev
        valodi = foto if idx == 0 else (skalazott if idx == 2 else None)
        if valodi is not None:
            # az első vagy az utolsó dia a valódi fotó (#638, #666)
            ut = ut.with_suffix(valodi.suffix)
            shutil.copyfile(valodi, ut)
        else:
            Image.new("RGB", (600, 400), szin).save(ut, "PNG")
        ido = ALAP_IDO + idx * 60
        os.utime(ut, (ido, ido))


def _var_feltetelre(alkalmazas, feltetel, hiba: str):
    hatarido = time.monotonic() + 20.0
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        ertek = feltetel()
        if ertek:
            return ertek
        time.sleep(0.02)
    raise RuntimeError(f"Idotullepes: {hiba}")


def _var_allando_kepre(alkalmazas, ablak):
    hatarido = time.monotonic() + 20.0
    elozo, egyezes = None, 0
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        time.sleep(0.05)
        kep = ablak.grabWindow()
        egyezes = egyezes + 1 if elozo is not None and kep == elozo else 0
        elozo = kep
        if egyezes >= 6:
            return kep
    return ablak.grabWindow()


def _hibas_kepet_keszit(qt_app, ablak, kimenet: Path) -> None:
    """A vetítés a nem dekódolható második dián (#441)."""
    from PySide6.QtCore import QObject
    from PySide6.QtGui import QWindow
    from PySide6.QtQml import QQmlExpression, qmlContext

    ablak.startSlideshow(1, True)
    ablak.setVisibility(QWindow.Visibility.Windowed)
    ablak.resize(SZELES, MAGAS)
    slideshow = _var_feltetelre(
        qt_app, lambda: ablak.findChild(QObject, "slideshowView"), "slideshowView"
    )
    dia = slideshow.findChild(QObject, "slideshowImage")
    # a `status` felsorolás típusát a PySide nem alakítja át, ezért QML-kifejezés
    hibas_e = QQmlExpression(qmlContext(dia), dia, "status === Image.Error")
    _var_feltetelre(qt_app, lambda: hibas_e.evaluate()[0], "slideshowImage Error")
    kep = _var_allando_kepre(qt_app, ablak)
    kep.save(str(kimenet / "picasapy-diavetites-hibas.png"))


def _foto_kepet_keszit(qt_app, ablak, slide_img, kimenet: Path) -> None:
    """A szüneteltetett vetítés a valódi fotóval, és a dia mért helye (#638)."""
    kep = _var_allando_kepre(qt_app, ablak)
    kep.save(str(kimenet / "picasapy-diavetites-foto.png"))
    meret = slide_img.property("sourceSize")
    (kimenet / "geometria.txt").write_text(
        f"slideshowImage {slide_img.x():.2f} {slide_img.y():.2f}"
        f" {slide_img.width():.2f} {slide_img.height():.2f}\n"
        f"festett {float(slide_img.property('paintedWidth')):.2f}"
        f" {float(slide_img.property('paintedHeight')):.2f}\n"
        f"forrasmeret {meret.width()} {meret.height()}\n",
        encoding="utf-8",
    )


def _skalazott_kepeket_keszit(qt_app, ablak, slideshow, slide_img, kimenet: Path) -> None:
    """Lista végi nagyítás és kenburns képkocka a valódi fotóval (#666)."""
    from PySide6.QtCore import QObject

    slideshow.setProperty("transitionKind", "cut")
    slideshow.manualAdvance()
    slideshow.manualAdvance()
    _var_feltetelre(
        qt_app,
        lambda: int(slideshow.property("currentIndex")) == 2 and bool(slideshow.property("listaVegen")),
        "listaVegen",
    )
    _var_feltetelre(
        qt_app,
        lambda: float(slide_img.property("paintedWidth") or 0) > 0,
        "slideshowImage ready (last)",
    )
    slideshow.setProperty("imageZoomValue", 0.75)
    kep_nagyitas = _var_allando_kepre(qt_app, ablak)
    kep_nagyitas.save(str(kimenet / "picasapy-diavetites-nagyitas.png"))
    zoom_ratio = float(slide_img.property("zoomActualRatio"))
    zoom_scale = float(slide_img.property("zoomScale"))

    slideshow.setProperty("imageZoomValue", 0.0)
    slideshow.setProperty("transitionKind", "kenburns")
    kb_anim = slide_img.findChild(QObject, "slideshowKenBurns")
    if kb_anim is not None:
        kb_anim.stop()
    slide_img.setProperty("panZoomRectangles", [])
    slide_img.setProperty("scale", 1.12)
    kep_kenburns = _var_allando_kepre(qt_app, ablak)
    kep_kenburns.save(str(kimenet / "picasapy-diavetites-kenburns.png"))
    kb_scale = float(slide_img.property("scale"))

    (kimenet / "geometria.txt").write_text(
        f"painted {float(slide_img.property('paintedWidth')):.2f}"
        f" {float(slide_img.property('paintedHeight')):.2f}\n"
        f"zoomActualRatio {zoom_ratio:.6f}\n"
        f"zoomScale_075 {zoom_scale:.6f}\n"
        f"kenburns_scale {kb_scale:.6f}\n",
        encoding="utf-8",
    )


def kepeket_keszit(
    picasapy: Path,
    munka: Path,
    kimenet: Path,
    hibas: bool = False,
    foto: Path | None = None,
    skalazott: Path | None = None,
) -> None:
    src = str(_picasapy_src(picasapy))
    if src not in sys.path:
        sys.path.insert(0, src)
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)

    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    os.environ["HOME"] = str(munka / "home")
    os.environ["XDG_DATA_HOME"] = str(munka / "xdg_data")
    os.environ["XDG_CACHE_HOME"] = str(munka / "xdg_cache")
    os.environ["XDG_CONFIG_HOME"] = str(munka / "xdg_config")
    for kulcs in ("HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME"):
        Path(os.environ[kulcs]).mkdir(parents=True, exist_ok=True)

    keptar = munka / "keptar"
    keptar_keszit(keptar, foto, skalazott)
    if hibas:
        serult = keptar / KEPEK[1][0] / KEPEK[1][1]
        serult.write_bytes(b"ez nem kep, csak szoveg")
        os.utime(serult, (ALAP_IDO + 60, ALAP_IDO + 60))
    (munka / "xdg_config" / "picasapy").mkdir(parents=True, exist_ok=True)
    (munka / "xdg_config" / "picasapy" / "WatchedFolders.txt").write_text(
        str(keptar) + "\n", encoding="utf-8"
    )

    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments
    from picasapy.index import open_index
    from picasapy.index.sync import sync_tree
    from PySide6.QtCore import QObject, QSettings, Qt
    from PySide6.QtGui import QGuiApplication, QWindow

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy", str(keptar)])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar forditas nem toltheto be")

    settings = QSettings("PicasaPy", "PicasaPy")
    settings.setValue("general/language", "hu")
    settings.setValue("general/language_asked", True)
    settings.setValue("slideshow/loop", False)
    settings.setValue("slideshow/captionMode", "caption")
    settings.setValue("slideshow/transition", "dissolve")
    settings.setValue("slideshow/seconds", 3)
    settings.sync()

    argv = ["picasapy", str(keptar)]
    elso = _startup_step_read_arguments(argv, None)
    timeline, argv = _indulasi_idovonal(elso.argv)
    launch_arguments = parse_launch_arguments(argv)
    state = app_mod._startup_step_prepare_state(
        elso, argv, timeline, launch_arguments, argv
    )
    state.app = qt_app
    state.early_error_log = munka / "early.log"
    app_mod._startup_step_prepare_storage(
        state, bootstrap_storage=lambda: app_mod._bootstrap_storage()
    )
    state.startup_status.finish()
    state.roots = (str(keptar),)
    app_mod._startup_step_prepare_index_and_main_controller(state)
    app_mod._startup_step_create_edit_and_file_controllers(state)
    app_mod._startup_step_create_library_controllers(state)
    app_mod._startup_step_create_qml_engine(state)
    app_mod._startup_step_register_qml_context(state)
    if app_mod._startup_step_load_qml(state) is not None:
        raise RuntimeError("a Main.qml betoltese sikertelen")

    ablak = state.engine.rootObjects()[0]
    ablak.resize(SZELES, MAGAS)
    ablak.show()

    with open_index(state.data_dir / "index.db") as conn:
        sync_tree(conn, keptar)

    sync_kesz = [False]
    state.controller.syncFinished.connect(lambda: sync_kesz.__setitem__(0, True))
    state.controller.start()
    _var_feltetelre(qt_app, lambda: sync_kesz[0], "syncFinished")
    if state.controller.photos.rowCount() == 0:
        state.controller._reload()
    _var_feltetelre(qt_app, lambda: state.controller.photos.rowCount() >= 3, "photos")

    try:
        state.controller.setSlideshowLoop(False)
        state.controller.setSlideshowCaptionMode("caption")
        state.controller.setSlideshowTransition("dissolve")
        state.controller.setSlideshowSeconds(3)

        if hibas:
            _hibas_kepet_keszit(qt_app, ablak, kimenet)
            return

        ablak.startSlideshow(0, False)
        ablak.setVisibility(QWindow.Visibility.Windowed)
        ablak.resize(SZELES, MAGAS)
        slideshow = _var_feltetelre(
            qt_app,
            lambda: ablak.findChild(QObject, "slideshowView"),
            "slideshowView",
        )
        _var_feltetelre(qt_app, lambda: bool(slideshow.property("visible")), "slideshow visible")
        if bool(slideshow.property("playing")):
            slideshow.togglePause()
        slide_img = _var_feltetelre(
            qt_app,
            lambda: slideshow.findChild(QObject, "slideshowImage"),
            "slideshowImage",
        )
        _var_feltetelre(
            qt_app,
            lambda: float(slide_img.property("paintedWidth") or 0) > 0,
            "slideshowImage ready",
        )
        if foto is not None:
            _foto_kepet_keszit(qt_app, ablak, slide_img, kimenet)
            return
        if skalazott is not None:
            _skalazott_kepeket_keszit(qt_app, ablak, slideshow, slide_img, kimenet)
            return

        # 1. Alap szuneteltetett allapot az elso kepen, lathato kezelesavval.
        kep_szunet = _var_allando_kepre(qt_app, ablak)
        kep_szunet.save(str(kimenet / "picasapy-diavetites-szunet.png"))

        # 2. Fajlnev feliratmoddal (`filename`).
        state.controller.setSlideshowCaptionMode("filename")
        kep_felirat = _var_allando_kepre(qt_app, ablak)
        kep_felirat.save(str(kimenet / "picasapy-diavetites-felirat.png"))

        # 3. Lista vegen (utolso kepen), nagyitocsuszka es tiltott Kovetkezo gomb.
        state.controller.setSlideshowCaptionMode("caption")
        slideshow.setProperty("transitionKind", "cut")
        slideshow.manualAdvance()
        slideshow.manualAdvance()
        _var_feltetelre(
            qt_app,
            lambda: int(slideshow.property("currentIndex")) == 2 and bool(slideshow.property("listaVegen")),
            "listaVegen",
        )
        kep_veg = _var_allando_kepre(qt_app, ablak)
        kep_veg.save(str(kimenet / "picasapy-diavetites-listavege.png"))
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", ".")),
        help="a PicasaPy forras vagy gyoker utvonala",
    )
    parser.add_argument("--munka", type=Path, required=True, help="ideiglenes munkamappa")
    parser.add_argument("--kimenet", type=Path, required=True, help="kimeneti kepmappa")
    # mindegyik mód csak a saját képeit készíti el, ezért együtt nem adhatók meg
    mod = parser.add_mutually_exclusive_group()
    mod.add_argument(
        "--hibas", action="store_true", help="a nem dekodolhato kep allapota (#441)"
    )
    mod.add_argument(
        "--foto", type=Path, help="valodi foto az elso dian, csak ez a kep keszul (#638)"
    )
    mod.add_argument(
        "--skalazott",
        type=Path,
        help="valodi foto nagyitott es kenburns referenciaihoz (#666)",
    )
    args = parser.parse_args()
    kepeket_keszit(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
        args.hibas,
        args.foto.resolve() if args.foto else None,
        args.skalazott.resolve() if args.skalazott else None,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
