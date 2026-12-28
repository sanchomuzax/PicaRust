"""A #547 négy effektfülének PicasaPy-oldali mérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (`1000x680`, magyar felülettel,
Open Sans betűvel), megnyitja az első fotót a szerkesztőben, és menti:

- `picasapy-effektful-<3..6>.png`: a négy effektfül képe (az alapfotón, 1000x680);
- `picasapy-effektful-6-alul.png`: a 6. fül az alsó görgetési végén, 1000x680-as ablakban;
- `picasapy-effektful-<3..6>-magas.png`: ugyanaz 1000x900-as ablakban, ahol a
  rács egésze látszik;
- `minta.jpg`: a közös mintafotó (a Rust-próba ugyanezt a fájlt olvassa);
- `picasapy-effektful-3-shift.png`: a 3. fül lenyomott Shifttel (feliratcsere);
- `picasapy-effektful-3-letiltva-magas.png`: a 3. fül letiltott panellel (1000x900);
- `picasapy-effektful-3-sugo.png`: a Szépia csempe buboréksúgója valódi hover-eseménnyel;
- `muveletnevek.tsv`: a Visszavonás felirat névtára (`edit_action_names.py`),
  belső kulcs és magyar név;
- `geometria.txt`: a csempék jelenetbeli helye és mérete;
- `katalogus.tsv`: a csempék ÉLŐ felületről kiolvasott listája: fül, sorszám,
  belső kulcs, magyar felirat, a felirat sorai, súgó, kattintásra keletkező
  lánc-bejegyzés, jelvény, engedélyezettség, valamint a Shift-változat kulcsa,
  felirata, sorai, súgója, bejegyzése és jelvénye.

A lánc-bejegyzés a valódi kattintási útból jön (`applyEffect`, illetve
`applyEffectWithParams` az alapértékekkel), utána visszavonással.

Használat:

    ~/Documents/PicasaPy/.venv/bin/python -B crates/pr-app/tests/effektfulek_kep_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy \
        --munka .tmp/picasapy-effektfulek \
        --kimenet crates/pr-app/referencia/picasapy-effektfulek

Csak a 6. fül alsó állapotának méréséhez add meg a `--csak-hatodik-alul` kapcsolót,
a 6. fül zöld pontjához (#1008) a `--csak-jelolt` kapcsolót.
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

# A második mérési ablakmagasság: itt a négysoros rács egésze látszik.
MAGAS_ABLAK = 900

# A közös mintaképtár rácsban első fotója; ennek a tartalma a változatos minta.
ELSO_KEP = "2024-nyar/kep-0.jpg"

# A fülsáv indexei (a QML `activeTab` értéke) és a csempék elemnevei sorrendben.
# A sorrendet a QML-fájlok adják; a 6. fülön a Glimmer csempék után az örökölt
# effektek jönnek, azok nevét a vezérlő `legacyEffects` listájából olvassuk.
FULEK: dict[int, list[tuple[str, str, str]]] = {
    2: [
        ("effectUnsharp", "unsharp2", "unsharp"),
        ("effectSepia", "sepia", ""),
        ("effectBw", "bw", ""),
        ("effectWarm", "warm", ""),
        ("effectGrain2", "picnikgrain", "grain"),
        ("effectTint", "picniktint", "tint"),
        ("effectSat", "sat", ""),
        ("effectRadblur", "radblur", ""),
        ("effectGlow2", "glow2", "glow"),
        ("effectAnsel", "ansel", ""),
        ("effectRadsat", "radsat", ""),
        ("effectDirTint", "dir_tint", "radtint"),
    ],
    3: [
        ("effectIr", "ir", ""),
        ("effectLomo", "lomo", ""),
        ("effectHolga", "holga", ""),
        ("effectHdr", "hdr", ""),
        ("effectCinemascope", "cinemascope", ""),
        ("effectOrton", "orton", ""),
        ("effectSixties", "sixties", ""),
        ("effectInvert", "invert", ""),
        ("effectHeatMap", "heatmap", "nightvision"),
        ("effectCrossProcess", "crossprocess", ""),
        ("effectQuantizePalette", "quantizepalette", ""),
        ("effectTwoTone", "twotone", ""),
    ],
    4: [
        ("effectBoost", "boost", ""),
        ("effectSoften", "soften", ""),
        ("effectVignette", "vignette", "matte"),
        ("effectPixelate", "pixelate", "picnikfocalpixelate"),
        ("effectFocalZoom", "focalzoom", ""),
        ("effectPencilSketch", "pencilsketch", ""),
        ("effectNeon", "neon", ""),
        ("effectComicize", "comicize", ""),
        ("effectBorder", "border", "roundededges"),
        ("effectDropShadow", "dropshadow", ""),
        ("effectMuseumMatte", "museummatte", ""),
        ("effectPolaroid", "polaroid", ""),
    ],
    5: [
        ("effectMatte", "matte", ""),
        ("effectNightVision", "nightvision", ""),
        ("effectLocalContrast", "localcontrast", ""),
        ("effectRoundedEdges", "roundededges", ""),
        ("effectPicnikGrain", "picnikgrain", "grain"),
    ],
}


def _varj(qt_app, feltetel, masodperc: float = 20.0) -> None:
    hatarido = time.monotonic() + masodperc
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        if feltetel():
            return
        time.sleep(0.05)
    raise RuntimeError("idotullepes a PicasaPy-felulet varakozasakor")


def _elem(ablak, nev: str):
    from PySide6.QtCore import QObject

    elem = ablak.findChild(QObject, nev)
    if elem is not None:
        return elem

    def keres(tetel):
        if tetel is None:
            return None
        if tetel.objectName() == nev:
            return tetel
        for gyerek in tetel.childItems():
            talalat = keres(gyerek)
            if talalat is not None:
                return talalat
        return None

    return keres(ablak.contentItem())


def _betoltott(ablak, nev: str) -> bool:
    """Igaz, ha a csempe bélyegképe megérkezett.

    A `status` enumot a PySide nem adja át, a kép viszont csak kész állapotban
    látható (`visible: status === Image.Ready`).
    """
    elem = _elem(ablak, f"{nev}Thumb")
    return elem is not None and bool(elem.property("visible"))


def _varj_csempekepekre(qt_app, ablak, nevek: list[str]) -> list[str]:
    """Megvárja a fül bélyegképeit; a határidőig sem érkezők nevét adja vissza.

    Az „állandó kép” várakozás ehhez kevés: a lassabb effektek képe később
    jön, és addig a csempén üres keret áll.
    """
    try:
        _varj(qt_app, lambda: all(_betoltott(ablak, n) for n in nevek), 60.0)
    except RuntimeError:
        pass
    return [n for n in nevek if not _betoltott(ablak, n)]


def _geometria(elem) -> tuple[int, int, int, int]:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    return (
        round(float(sarok.x())),
        round(float(sarok.y())),
        round(float(elem.property("width"))),
        round(float(elem.property("height"))),
    )


def _bejegyzes(qt_app, edit, kulcs: str) -> str:
    """A csempekattintás útja: a lánc végére kerülő bejegyzés, majd visszavonás."""
    elotte = edit.effectChain
    if edit.effectHasParams(kulcs):
        edit.applyEffectWithParams(kulcs, [])
    else:
        edit.applyEffect(kulcs)
    utana = edit.effectChain
    if not utana.startswith(elotte) or utana == elotte:
        raise RuntimeError(f"a(z) {kulcs} nem fuzott bejegyzest: {utana!r}")
    edit.undo()
    qt_app.processEvents()
    if edit.effectChain != elotte:
        raise RuntimeError(f"a visszavonas nem allitotta vissza a lancot: {kulcs}")
    return utana[len(elotte) :]


def _elrendezes(ablak, ful: int, magassag: int) -> list[str]:
    """A fülterület és a Visszavonás sor helye a megadott ablakmagasságnál."""
    sorok = []
    for nev in ("editorTabArea", "editorGlobalUndoRow"):
        x, y, szel, mag = _geometria(_elem(ablak, nev))
        sorok.append(f"{ful + 1}@{magassag} {nev} {x} {y} {szel} {mag}")
    return sorok


def _sorok(ablak, nev: str, felirat: str) -> str:
    """A csempefelirat PicasaPy szerinti tördelése, a sorok `|` jellel elválasztva.

    A felirat saját betűjével, a QML `Text` szélességével tördel: legfeljebb
    két sor, a másodikban a maradék rövidítve.
    """
    from PySide6.QtCore import Qt
    from PySide6.QtGui import QFontMetricsF, QTextLayout, QTextOption

    cimke = _elem(ablak, f"{nev}Label")
    betu = cimke.property("font")
    szelesseg = float(cimke.property("width"))
    elrendezes = QTextLayout(felirat, betu)
    tordeles = QTextOption()
    tordeles.setWrapMode(QTextOption.WrapMode.WordWrap)
    elrendezes.setTextOption(tordeles)
    elrendezes.beginLayout()
    kezdetek = []
    while True:
        sor = elrendezes.createLine()
        if not sor.isValid():
            break
        sor.setLineWidth(szelesseg)
        kezdetek.append((sor.textStart(), sor.textLength()))
    elrendezes.endLayout()
    sorok = [felirat[k : k + h].strip() for k, h in kezdetek]
    if len(sorok) > 2:
        maradek = felirat[kezdetek[1][0] :]
        sorok = [
            sorok[0],
            QFontMetricsF(betu).elidedText(
                maradek, Qt.TextElideMode.ElideRight, szelesseg
            ),
        ]
    return "|".join(sorok)


def _hover(qt_app, ablak, x: float, y: float) -> None:
    """Egérmutató a pont fölé: offscreen a `QTest.mouseMove` nem vált ki hovert."""
    from PySide6.QtCore import QCoreApplication, QEvent, QPointF
    from PySide6.QtGui import QHoverEvent

    pont = QPointF(x, y)
    QCoreApplication.sendEvent(
        ablak, QHoverEvent(QEvent.Type.HoverMove, pont, pont, QPointF(-1, -1))
    )
    qt_app.processEvents()


def _sugo_kep(qt_app, ablak, nev: str, cel: Path) -> None:
    """A csempe fölött álló egérrel készült kép, a súgó késleltetése után."""
    x, y, szel, mag = _geometria(_elem(ablak, nev))
    _hover(qt_app, ablak, x + szel / 2, y + mag / 2)
    vege = time.monotonic() + 1.2
    while time.monotonic() < vege:
        qt_app.processEvents()
        time.sleep(0.05)
    ablak.grabWindow().save(str(cel))
    _hover(qt_app, ablak, 600, 500)
    racs._var_allando_kepre(qt_app, ablak)


def _letiltott_kep(qt_app, ablak, panel, cel: Path) -> None:
    """A letiltott panel képe: a csempék halványak, a feliratuk szürke."""
    panel.setProperty("enabled", False)
    qt_app.processEvents()
    racs._var_allando_kepre(qt_app, ablak).save(str(cel))
    panel.setProperty("enabled", True)
    qt_app.processEvents()


def _hatodik_ful_alja(qt_app, ablak, panel, cel: Path) -> None:
    """A 6. effektfül aljára görgetett állapota a látható Autokontraszt csempével."""
    panel.setProperty("activeTab", 5)
    regi_min_szel = ablak.property("minimumWidth")
    regi_szel, regi_mag = ablak.width(), ablak.height()
    # A PicasaPy aktív 6. füllel 1013 px-re emeli a minimumot; a próba 1000 px.
    # Az egyéni képarány mérője is így kényszeríti a teljes ablakot a tesztméretre.
    ablak.setProperty("minimumWidth", racs.SZELES)
    ablak.resize(racs.SZELES, racs.MAGAS)
    racs._var_allando_kepre(qt_app, ablak)
    viewport = _elem(ablak, "effectsGrid4Viewport")
    if viewport is None:
        raise RuntimeError("a 6. fül görgetőnézete nem található")
    max_scroll = max(
        0.0,
        float(viewport.property("contentHeight")) - float(viewport.property("height")),
    )
    viewport.setProperty("contentY", max_scroll)
    _varj(qt_app, lambda: _betoltott(ablak, "legacyEffect_autocontrast"), 60.0)
    racs._var_allando_kepre(qt_app, ablak).save(str(cel))
    ablak.setProperty("minimumWidth", regi_min_szel)
    ablak.resize(regi_szel, regi_mag)
    qt_app.processEvents()


def _jelolt_ful(qt_app, ablak, edit, kimenet: Path) -> None:
    """A fülsáv jobb vége a 6. fül zöld pontjával és nélküle (#1008)."""
    ful = _elem(ablak, "editTabEffects4")
    x, y, szel, mag = _geometria(ful)
    resz = (x - 48, y - 4, szel + 56, mag + 8)
    racs._var_allando_kepre(qt_app, ablak).copy(*resz).save(
        str(kimenet / "picasapy-ful-jeloletlen.png")
    )
    edit.applyEffect("autobacklight")
    _varj(qt_app, lambda: bool(ful.property("marked")))
    racs._var_allando_kepre(qt_app, ablak).copy(*resz).save(
        str(kimenet / "picasapy-ful-jelolt.png")
    )
    (kimenet / "jelolt.txt").write_text(
        f"kivagas {' '.join(map(str, resz))}\nlanc {edit.effectChain}\n", encoding="utf-8"
    )


def nevtar_kiir(cel: Path) -> None:
    """A Visszavonás felirat teljes névtára a futó (magyar) felület fordítójával."""
    from picasapy.app.edit_action_names import ACTION_LABELS, action_label

    sorok = [f"{kulcs}\t{action_label(kulcs)}" for kulcs in sorted(ACTION_LABELS)]
    cel.write_text("\n".join(sorok) + "\n", encoding="utf-8")


def minta_keszit(cel: Path) -> None:
    """Determinisztikus, változatos mintafotó; a Rust-próba ugyanezt a fájlt olvassa.

    Ég-átmenet, nap, hegyek, lomb, piros ház, bőrszínű folt és éles csíkok: így
    minden effekt szemmel láthatóan és képpontban is mást ad.
    """
    from PIL import Image, ImageDraw

    szel, mag = 640, 480
    kep = Image.new("RGB", (szel, mag))
    rajz = ImageDraw.Draw(kep)
    for y in range(mag):
        t = y / (mag - 1)
        rajz.line(
            [(0, y), (szel, y)],
            fill=(int(60 + 170 * t), int(130 + 90 * t), int(220 - 30 * t)),
        )
    rajz.ellipse([470, 40, 560, 130], fill=(255, 224, 110))
    rajz.polygon([(0, 330), (170, 130), (340, 330)], fill=(88, 98, 122))
    rajz.polygon([(180, 330), (390, 170), (640, 330)], fill=(112, 120, 142))
    rajz.polygon([(122, 186), (170, 130), (220, 189), (170, 176)], fill=(236, 240, 246))
    rajz.rectangle([0, 320, 640, 480], fill=(74, 130, 62))
    for i in range(16):
        x = 8 + i * 41
        rajz.ellipse([x, 300 + (i % 3) * 9, x + 46, 346 + (i % 3) * 9], fill=(38, 96, 48))
    rajz.rectangle([250, 300, 390, 410], fill=(196, 68, 52))
    rajz.polygon([(236, 302), (320, 238), (404, 302)], fill=(112, 44, 34))
    rajz.rectangle([298, 350, 336, 410], fill=(92, 58, 36))
    rajz.rectangle([262, 326, 290, 354], fill=(168, 214, 236))
    rajz.rectangle([350, 326, 378, 354], fill=(168, 214, 236))
    rajz.ellipse([486, 318, 540, 380], fill=(226, 174, 140))
    rajz.rectangle([470, 380, 556, 456], fill=(46, 74, 150))
    for i in range(12):
        rajz.rectangle([28 + i * 14, 420, 34 + i * 14, 466], fill=(238, 238, 230))
    cel.parent.mkdir(parents=True, exist_ok=True)
    kep.save(cel, "JPEG", quality=95, subsampling=0)
    os.utime(cel, (racs.ALAP_IDO, racs.ALAP_IDO))


def kepeket_keszit(
    picasapy: Path,
    munka: Path,
    kimenet: Path,
    csak_hatos_alul: bool = False,
    csak_jelolt: bool = False,
) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    minta = kimenet / "minta.jpg"
    minta_keszit(minta)

    eredeti_keptar = racs.keptar_keszit

    def keptar_keszit(gyoker: Path, forras: Path, *args) -> list:
        eredmeny = eredeti_keptar(gyoker, forras, *args)
        cel = gyoker / ELSO_KEP
        cel.write_bytes(minta.read_bytes())
        os.utime(cel, (racs.ALAP_IDO, racs.ALAP_IDO))
        return eredmeny

    racs.keptar_keszit = keptar_keszit
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from PySide6.QtCore import QObject

    edit = state.edit_controller
    try:
        # A rács modellje a szinkron jelzése után még másodpercekig üres lehet.
        _varj(qt_app, lambda: state.controller.photos.rowCount() > 0, 90.0)
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        racs._var_allando_kepre(qt_app, ablak)
        ablak.openPhotoViewer(0)
        racs._var_allando_kepre(qt_app, ablak)
        viewer = ablak.findChild(QObject, "photoViewer")
        if not edit._photo_id:
            viewer.beginEditCurrent()
            qt_app.processEvents()
        if not edit._photo_id:
            modell = viewer.property("photosModel")
            edit.beginEdit(modell.idAt(0), modell.filePathAt(0))
        _varj(qt_app, lambda: bool(edit._photo_id))
        panel = ablak.findChild(QObject, "viewerEditorPanel")
        if csak_jelolt:
            _jelolt_ful(qt_app, ablak, edit, kimenet)
            return
        if csak_hatos_alul:
            _hatodik_ful_alja(
                qt_app, ablak, panel, kimenet / "picasapy-effektful-6-alul.png"
            )
            return

        sorok: list[str] = []
        geometria: list[str] = []
        oroklott = [
            e for e in edit.legacyEffects if e["key"] != "focalpixelate"
        ]
        for ful, csempek in FULEK.items():
            panel.setProperty("activeTab", ful)
            qt_app.processEvents()
            minden = list(csempek)
            if ful == 5:
                minden += [(f"legacyEffect_{e['key']}", e["key"], "") for e in oroklott]
            racs._var_allando_kepre(qt_app, ablak)
            panel.setProperty("shiftMasodlagos", False)
            hianyzik = _varj_csempekepekre(qt_app, ablak, [n for n, _, _ in minden])
            if hianyzik:
                print(f"bélyegkép nélkül maradt ({ful + 1}. fül): {hianyzik}")
            kep = racs._var_allando_kepre(qt_app, ablak)
            kep.save(str(kimenet / f"picasapy-effektful-{ful + 1}.png"))
            if ful == 5:
                _hatodik_ful_alja(
                    qt_app, ablak, panel, kimenet / "picasapy-effektful-6-alul.png"
                )
                viewport = _elem(ablak, "effectsGrid4Viewport")
                viewport.setProperty("contentY", 0)
                racs._var_allando_kepre(qt_app, ablak)
            geometria.extend(_elrendezes(ablak, ful, 680))
            ablak.resize(racs.SZELES, MAGAS_ABLAK)
            racs._var_allando_kepre(qt_app, ablak)
            geometria.extend(_elrendezes(ablak, ful, MAGAS_ABLAK))
            magas = racs._var_allando_kepre(qt_app, ablak)
            magas.save(str(kimenet / f"picasapy-effektful-{ful + 1}-magas.png"))
            if ful == 2:
                _letiltott_kep(
                    qt_app,
                    ablak,
                    panel,
                    kimenet / "picasapy-effektful-3-letiltva-magas.png",
                )
            ablak.resize(racs.SZELES, racs.MAGAS)
            racs._var_allando_kepre(qt_app, ablak)

            adatok = []
            for sorszam, (nev, kulcs, shift_kulcs) in enumerate(minden):
                elem = _elem(ablak, nev)
                if elem is None:
                    raise RuntimeError(f"nincs ilyen csempe: {nev}")
                x, y, szel, mag = _geometria(elem)
                geometria.append(f"{ful + 1} {nev} {x} {y} {szel} {mag}")
                adatok.append(
                    {
                        "sorszam": sorszam,
                        "nev": nev,
                        "kulcs": kulcs,
                        "shift_kulcs": shift_kulcs,
                        "felirat": str(elem.property("label")),
                        "sorok": _sorok(ablak, nev, str(elem.property("label"))),
                        "sugo": str(elem.property("tooltip") or ""),
                        "jelveny": bool(elem.property("badge")),
                        "engedelyezett": bool(elem.property("buttonEnabled")),
                    }
                )

            panel.setProperty("shiftMasodlagos", True)
            shift_kep = racs._var_allando_kepre(qt_app, ablak)
            if ful == 2:
                shift_kep.save(str(kimenet / "picasapy-effektful-3-shift.png"))
            for adat in adatok:
                elem = _elem(ablak, adat["nev"])
                van = bool(adat["shift_kulcs"])
                adat["shift_felirat"] = str(elem.property("label")) if van else ""
                adat["shift_sorok"] = (
                    _sorok(ablak, adat["nev"], adat["shift_felirat"]) if van else ""
                )
                adat["shift_sugo"] = str(elem.property("tooltip") or "") if van else ""
                adat["shift_jelveny"] = (
                    bool(elem.property("badge")) if adat["shift_kulcs"] else False
                )
            panel.setProperty("shiftMasodlagos", False)
            qt_app.processEvents()
            if ful == 2:
                racs._var_allando_kepre(qt_app, ablak)
                _sugo_kep(
                    qt_app,
                    ablak,
                    "effectSepia",
                    kimenet / "picasapy-effektful-3-sugo.png",
                )

            for adat in adatok:
                lanc = (
                    _bejegyzes(qt_app, edit, adat["kulcs"])
                    if adat["engedelyezett"]
                    else ""
                )
                shift_lanc = (
                    _bejegyzes(qt_app, edit, adat["shift_kulcs"])
                    if adat["shift_kulcs"]
                    else ""
                )
                sorok.append(
                    "\t".join(
                        [
                            str(ful + 1),
                            str(adat["sorszam"]),
                            adat["kulcs"],
                            adat["felirat"],
                            adat["sorok"],
                            adat["sugo"],
                            lanc,
                            str(int(adat["jelveny"])),
                            str(int(adat["engedelyezett"])),
                            adat["shift_kulcs"],
                            adat["shift_felirat"],
                            adat["shift_sorok"],
                            adat["shift_sugo"],
                            shift_lanc,
                            str(int(adat["shift_jelveny"])),
                        ]
                    )
                )

        nevtar_kiir(kimenet / "muveletnevek.tsv")
        (kimenet / "katalogus.tsv").write_text(
            "\n".join(sorok) + "\n", encoding="utf-8"
        )
        (kimenet / "geometria.txt").write_text(
            "\n".join(geometria) + "\n", encoding="utf-8"
        )
        print("\n".join(sorok))
        print("\n".join(geometria))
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
        default=Path(os.environ["PICASAPY_ROOT"])
        if os.environ.get("PICASAPY_ROOT")
        else Path.home() / ".local" / "share" / "picarust-merce" / "picasapy",
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--csak-hatodik-alul", action="store_true")
    parser.add_argument("--csak-jelolt", action="store_true")
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-effektfulek",
    )
    args = parser.parse_args()
    kepeket_keszit(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
        args.csak_hatodik_alul,
        args.csak_jelolt,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
