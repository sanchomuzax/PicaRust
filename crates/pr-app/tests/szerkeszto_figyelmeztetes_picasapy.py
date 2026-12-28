"""A #931 szerkesztő-figyelmeztetések PicasaPy-oldali offscreen mérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül, megnyitja az első fotót a nézőben, és
megméri, mikor nyílnak a figyelmeztető ablakok, mit tesznek a billentyűk és a gombok, majd menti
a képüket és a geometriájukat:
- `picasapy-figyelmeztetes-irasvedett.png`: írásvédett mappában végzett szerkesztés;
- `picasapy-figyelmeztetes-mentes.png`: az ini írása lemezhibával bukik;
- `picasapy-figyelmeztetes-lanc.png`: a láncőr visszautasította az írást;
- `picasapy-figyelmeztetes-lanc-hosszu.png`: a láncőr teljes, sortöréses üzenete;
- `picasapy-figyelmeztetes-felulirva.png`: egy másik program elhagyta a mentett láncot
  (és: a figyelő hány mappa képeit veti össze a naplóval);
- az egyéni képarány törlésének kérdése: fókusz, Tab és Shift+Tab sorrend, és a képe
  (`picasapy-figyelmeztetes-torles.png`);
- `picasapy-figyelmeztetes-eltunt.png`: a kép mappája közben eltűnt;
- `picasapy-figyelmeztetes-irasi-hiba.png`: az ini írása egyéb rendszerhibával bukik (és a
  valódi hiba szövegének alakja);
- `geometria.txt`: az ablakok és elemeik jelenetbeli (x, y, szélesség, magasság) mérete;
- `viselkedes.txt`: a mért nyitási feltételek, a billentyűk és a gombok hatása.

Használat:

    python3 crates/pr-app/tests/szerkeszto_figyelmeztetes_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy \
        --munka .tmp/picasapy-figyelmeztetes \
        --kimenet crates/pr-app/referencia/picasapy-figyelmeztetes
"""

from __future__ import annotations

import argparse
import errno
import os
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import szerkeszto_kep_picasapy as szerk  # noqa: E402
import szerkeszto_vagas_kiegyenesites_picasapy as vagas  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

LEMEZHIBA = OSError(errno.ENOSPC, "No space left on device")
# a valódi írási hibák alakja (`[Errno N] ok: 'út'`), a kép miatt állandó úttal
IRASI_HIBA = IsADirectoryError(errno.EISDIR, "Is a directory", "/kepek/nyaralas/.picasa.ini")
# a PicaRust láncőrének üzenete (`pr_render::lanc_or`) a `kep.jpg` szakaszra, ismeretlen névre
HOSSZU_LANCHIBA = (
    "A szerkesztés nem menthető ([kep.jpg]): olyan lépés került a szerkesztési sorba, amelyet "
    "az eredeti Picasa nem tud feldolgozni. A Picasa az ilyen lépésnél megáll, ezért nála az "
    "utána következő szerkesztések sem futnának le - a kép egészen máshogy nézne ki, mint "
    "itt.\nEzért a mentést visszautasítottuk: a kép korábbi, működő szerkesztése érintetlen "
    "maradt.\n  • 1. lépés ('Nincsilyen=1'): ismeretlen szűrőnév - a(z) 'Nincsilyen' nevű "
    "szerkesztést az eredeti Picasa nem ismeri (nincs a kanonikus szűrőnév-táblában)\n"
    "(Technikai részlet: filters='Nincsilyen=1;')"
)


class Meres:
    def __init__(self, qt_app, ablak, state, kimenet: Path) -> None:
        self.qt_app = qt_app
        self.ablak = ablak
        self.state = state
        self.kimenet = kimenet
        self.javitas_sorszam = 0
        self.geometria: list[str] = []
        self.viselkedes: list[str] = []

    def rogzit(self, sor: str) -> None:
        self.viselkedes.append(sor)
        print(sor)

    def var(self, masodperc: float = 0.6) -> None:
        hatarido = time.monotonic() + masodperc
        while time.monotonic() < hatarido:
            self.qt_app.processEvents()
            time.sleep(0.02)

    def keres(self, nev: str):
        from PySide6.QtCore import QObject

        return self.ablak.findChild(QObject, nev)

    def nyitva(self, nev: str) -> bool:
        elem = self.keres(nev)
        return bool(elem is not None and elem.property("opened"))

    def parbeszed_geometria(self, nev: str) -> None:
        popup = self.keres(nev)
        sor = (
            f"{nev} {round(popup.property('x'))} {round(popup.property('y'))} "
            f"{round(popup.property('width'))} {round(popup.property('height'))}"
        )
        self.geometria.append(sor)
        print(sor)

    def elem_geometria(self, nev: str) -> None:
        x, y, szel, mag = szerk._elem_geometria(self.ablak, nev)
        sor = f"{nev} {x} {y} {szel} {mag}"
        self.geometria.append(sor)
        print(sor)

    def mentes_kep(self, nev: str) -> None:
        kep = racs._var_allando_kepre(self.qt_app, self.ablak)
        kep.save(str(self.kimenet / f"picasapy-figyelmeztetes-{nev}.png"))

    def gomb(self, billentyu) -> None:
        from PySide6.QtTest import QTest

        QTest.keyClick(self.ablak, billentyu)
        self.var(0.3)

    def fokusz_nev(self) -> str:
        elem = self.ablak.activeFocusItem()
        if elem is None:
            return "-"
        while elem is not None and not elem.objectName():
            elem = elem.parentItem()
        return elem.objectName() if elem is not None else "-"

    def kattint(self, nev: str) -> None:
        vagas._kattint_elem(self.qt_app, self.ablak, nev)
        self.var()

    def kattint_pontra(self, x: int, y: int) -> None:
        from PySide6.QtCore import QPoint, Qt
        from PySide6.QtTest import QTest

        QTest.mouseClick(
            self.ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            QPoint(x, y),
        )
        self.var()


def _nezo_megnyitasa(m: Meres, sor: int):
    from PySide6.QtCore import QObject

    m.ablak.setProperty("selectedIndexes", [sor])
    m.ablak.setProperty("selectedIndex", sor)
    racs._var_allando_kepre(m.qt_app, m.ablak)
    m.ablak.openPhotoViewer(sor)
    hatarido = time.monotonic() + 10.0
    viewer = None
    while time.monotonic() < hatarido:
        m.qt_app.processEvents()
        viewer = m.ablak.findChild(QObject, "photoViewer")
        if viewer is not None and m.ablak.findChild(QObject, "viewerEditorPanel") is not None:
            break
        time.sleep(0.05)
    if viewer is None:
        raise RuntimeError("a néző nem töltődött be")
    hatarido = time.monotonic() + 10.0
    while time.monotonic() < hatarido:
        m.qt_app.processEvents()
        if int(viewer.property("currentIndex")) == sor and m.state.edit_controller._photo_id:
            break
        time.sleep(0.05)
    if not m.state.edit_controller._photo_id:
        viewer.beginEditCurrent()
        m.qt_app.processEvents()
    if not m.state.edit_controller._photo_id:
        raise RuntimeError(f"a szerkesztő munkamenete nem indult el a(z) {sor}. soron")
    racs._var_allando_kepre(m.qt_app, m.ablak)
    return viewer


def _egykattintasos_javitas(m: Meres) -> None:
    """A két egykattintásos javítás felváltva: a lánc utolsó eleme nem ismételhető."""
    m.javitas_sorszam += 1
    nev = "autocolor" if m.javitas_sorszam % 2 else "autolight"
    m.state.edit_controller.toggleTool(nev)
    m.var()


def _billentyu_proba(m: Meres, parbeszed: str, nyit) -> None:
    from PySide6.QtCore import Qt

    for nev, billentyu in (("Enter", Qt.Key.Key_Return), ("Esc", Qt.Key.Key_Escape)):
        nyit()
        if not m.nyitva(parbeszed):
            raise RuntimeError(f"nem nyílt meg: {parbeszed}")
        m.rogzit(f"{parbeszed} nyitáskor fókusz={m.fokusz_nev()}")
        m.gomb(billentyu)
        m.rogzit(f"{parbeszed} {nev} után nyitva={m.nyitva(parbeszed)}")
        if m.nyitva(parbeszed):
            m.keres(parbeszed).close()
            m.var()
    nyit()
    sorrend = []
    for _ in range(5):
        m.gomb(Qt.Key.Key_Tab)
        sorrend.append(m.fokusz_nev())
    m.rogzit(f"{parbeszed} Tab sorrend={','.join(sorrend)}")
    m.kattint_pontra(20, 660)
    m.rogzit(f"{parbeszed} mellékattintás után nyitva={m.nyitva(parbeszed)}")
    if m.nyitva(parbeszed):
        m.keres(parbeszed).close()
        m.var()


def _meres_irasvedett(m: Meres) -> None:
    viewer = _nezo_megnyitasa(m, 0)
    ini = Path(m.state.edit_controller._ini_path)
    mappa = ini.parent
    elotte = ini.read_text(encoding="utf-8") if ini.exists() else "-"
    os.chmod(mappa, 0o555)
    try:
        def nyit() -> None:
            _egykattintasos_javitas(m)

        nyit()
        m.rogzit(f"irasvedett mappa, egykattintásos javítás: editReadOnlyDialog={m.nyitva('editReadOnlyDialog')}")
        utana = ini.read_text(encoding="utf-8") if ini.exists() else "-"
        m.rogzit(f"irasvedett mappa: ini változott={elotte != utana}")
        m.rogzit(f"irasvedett mappa: canUndo={m.state.edit_controller.canUndo}")
        m.mentes_kep("irasvedett")
        m.parbeszed_geometria("editReadOnlyDialog")
        for nev in (
            "editReadOnlyMessageLabel",
            "editReadOnlyRememberCheck",
            "editReadOnlyYesButton",
            "editReadOnlyNoButton",
            "editReadOnlyCancelButton",
        ):
            m.elem_geometria(nev)
        m.rogzit(f"irasvedett Igen gomb engedélyezett={m.keres('editReadOnlyYesButton').property('enabled')}")
        m.rogzit(f"irasvedett szöveg={m.keres('editReadOnlyMessageLabel').property('text')!r}")
        m.keres("editReadOnlyDialog").close()
        m.var()
        _billentyu_proba(m, "editReadOnlyDialog", nyit)
        for nev in ("editReadOnlyNoButton", "editReadOnlyCancelButton"):
            nyit()
            m.kattint(nev)
            m.rogzit(f"{nev} kattintás után nyitva={m.nyitva('editReadOnlyDialog')}")
    finally:
        os.chmod(mappa, 0o755)
    viewer.closed.emit()
    m.var()


def _meres_mentes_hiba(m: Meres) -> None:
    from picasapy.app import edit_controller
    from picasapy.ini import FilterWriteError

    _nezo_megnyitasa(m, 1)
    eredeti = edit_controller.update_document

    def lemezhiba(*_args, **_kwargs):
        raise LEMEZHIBA

    def lanchiba(*_args, **_kwargs):
        raise FilterWriteError("A lánc visszautasítva.")

    try:
        edit_controller.update_document = lemezhiba

        def nyit() -> None:
            _egykattintasos_javitas(m)

        nyit()
        m.rogzit(f"lemezhiba: editSaveErrorDialog={m.nyitva('editSaveErrorDialog')}")
        m.mentes_kep("mentes")
        m.parbeszed_geometria("editSaveErrorDialog")
        for nev in (
            "editSaveErrorMessageLabel",
            "editSaveErrorRememberCheck",
            "editSaveErrorYesButton",
            "editSaveErrorNoButton",
            "editSaveErrorCancelButton",
        ):
            m.elem_geometria(nev)
        m.rogzit(f"lemezhiba szöveg={m.keres('editSaveErrorMessageLabel').property('text')!r}")
        m.keres("editSaveErrorDialog").close()
        m.var()
        _billentyu_proba(m, "editSaveErrorDialog", nyit)

        edit_controller.update_document = lanchiba
        _egykattintasos_javitas(m)
        m.rogzit(f"láncőr: editSaveErrorDialog={m.nyitva('editSaveErrorDialog')}")
        m.mentes_kep("lanc")
        m.parbeszed_geometria("editSaveErrorDialog")
        m.elem_geometria("editSaveErrorMessageLabel")
        m.rogzit(f"láncőr szöveg={m.keres('editSaveErrorMessageLabel').property('text')!r}")
        m.keres("editSaveErrorDialog").close()
        m.var()

        m.state.edit_controller.editChainRejected.emit(HOSSZU_LANCHIBA)
        m.var()
        m.mentes_kep("lanc-hosszu")
        m.parbeszed_geometria("editSaveErrorDialog")
        m.elem_geometria("editSaveErrorMessageLabel")
        m.keres("editSaveErrorDialog").close()
        m.var()
    finally:
        edit_controller.update_document = eredeti
    viewer = m.keres("photoViewer")
    viewer.closed.emit()
    m.var()


def _meres_felulirva(m: Meres) -> None:
    from PySide6.QtCore import Qt

    _nezo_megnyitasa(m, 2)
    ini = Path(m.state.edit_controller._ini_path)
    _egykattintasos_javitas(m)
    m.var(1.0)
    mentett = ini.read_text(encoding="utf-8")
    m.rogzit(f"mentés után az ini-ben filters={'filters=' in mentett}")
    m.keres("photoViewer").closed.emit()
    m.var()

    def kulso_feluliras() -> None:
        sorok = [sor for sor in ini.read_text(encoding="utf-8").splitlines() if not sor.startswith("filters=")]
        ini.write_text("\r\n".join(sorok) + "\r\n", encoding="utf-8")

    nezetek: list[tuple[int, int]] = []
    eredeti_ellenorzes = m.state.controller._check_external_overwrites

    def szamol(records) -> None:
        from picasapy.index.queries import full_path

        nezetek.append((len(records), len({Path(full_path(r)).parent for r in records})))
        eredeti_ellenorzes(records)

    m.state.controller._check_external_overwrites = szamol
    kulso_feluliras()
    # a mappafigyelő a `.picasa.ini` változását is jelzi: kézi Frissítés nélkül várunk rá
    kezdet = time.monotonic()
    while not m.nyitva("editOverwriteDialog") and time.monotonic() < kezdet + 40.0:
        m.var(0.2)
    m.rogzit(
        f"a felülírás után, Frissítés nélkül (figyelő): editOverwriteDialog={m.nyitva('editOverwriteDialog')} "
        f"{time.monotonic() - kezdet:.0f} s múlva"
    )
    kepek, mappak = nezetek[-1] if nezetek else (0, 0)
    m.rogzit(f"a figyelő a nézet {kepek} képét, {mappak} mappáját vetette össze a naplóval")
    m.state.controller._check_external_overwrites = eredeti_ellenorzes
    if not m.nyitva("editOverwriteDialog"):
        m.state.controller.rescan() if hasattr(m.state.controller, "rescan") else m.state.controller._refresh_view()
        m.var(1.5)
        m.rogzit(f"frissítés után: editOverwriteDialog={m.nyitva('editOverwriteDialog')}")
    if not m.nyitva("editOverwriteDialog"):
        m.state.controller._refresh_view()
        m.var(1.5)
        m.rogzit(f"_refresh_view után: editOverwriteDialog={m.nyitva('editOverwriteDialog')}")
    m.mentes_kep("felulirva")
    m.parbeszed_geometria("editOverwriteDialog")
    for nev in ("editOverwriteMessage", "editOverwriteRestoreButton", "editOverwriteCloseButton"):
        m.elem_geometria(nev)

    parbeszed = m.keres("editOverwriteDialog")
    m.rogzit(f"editOverwriteDialog nyitáskor fókusz={m.fokusz_nev()}")
    m.gomb(Qt.Key.Key_Return)
    m.rogzit(f"editOverwriteDialog Enter után nyitva={m.nyitva('editOverwriteDialog')} ini={'filters=' in ini.read_text(encoding='utf-8')}")
    m.gomb(Qt.Key.Key_Escape)
    m.rogzit(f"editOverwriteDialog Esc után nyitva={m.nyitva('editOverwriteDialog')} ini={'filters=' in ini.read_text(encoding='utf-8')}")
    m.state.controller._refresh_view()
    m.var(1.5)
    m.rogzit(f"ugyanarra a veszteségre újabb frissítés: nyitva={m.nyitva('editOverwriteDialog')}")

    # a jelzés képenként egyszeri: a Visszaállítás-próbához új veszteség kell
    m.state.controller._reported_overwrites.clear()
    m.state.controller._refresh_view()
    m.var(1.5)
    sorrend = []
    for _ in range(4):
        m.gomb(Qt.Key.Key_Tab)
        sorrend.append(m.fokusz_nev())
    m.rogzit(f"editOverwriteDialog Tab sorrend={','.join(sorrend)}")
    m.kattint_pontra(20, 660)
    m.rogzit(f"editOverwriteDialog mellékattintás után nyitva={m.nyitva('editOverwriteDialog')}")
    if not m.nyitva("editOverwriteDialog"):
        m.state.controller._reported_overwrites.clear()
        m.state.controller._refresh_view()
        m.var(1.5)
    m.kattint("editOverwriteRestoreButton")
    m.rogzit(f"Visszaállítás után nyitva={m.nyitva('editOverwriteDialog')} ini filters={'filters=' in ini.read_text(encoding='utf-8')}")
    del parbeszed


def _meres_torles_kerdes(m: Meres) -> None:
    from PySide6.QtCore import Q_ARG, QMetaObject, Qt

    viewer = _nezo_megnyitasa(m, 4)
    nev = "deleteCustomAspectConfirmDialog"

    def nyit() -> None:
        QMetaObject.invokeMethod(
            m.keres(nev),
            "ask",
            Qt.ConnectionType.DirectConnection,
            Q_ARG("QVariant", "deleteCustomAspectRatio"),
            Q_ARG("QVariant", "Törli ezt az egyéni méretarányt?"),
        )
        m.var()

    _billentyu_proba(m, nev, nyit)
    nyit()
    m.mentes_kep("torles")
    m.parbeszed_geometria(nev)
    sorrend = []
    for _ in range(4):
        m.gomb(Qt.Key.Key_Backtab)
        sorrend.append(m.fokusz_nev())
    m.rogzit(f"{nev} Shift+Tab sorrend={','.join(sorrend)}")
    m.keres(nev).close()
    m.var()
    viewer.closed.emit()
    m.var()


def _nyitott_hiba(m: Meres, eset: str, kep: str) -> None:
    """A megnyílt hibaablak neve, szövege, geometriája és képe."""
    nevek = ("editReadOnlyDialog", "editSaveErrorDialog")
    nyitott = [nev for nev in nevek if m.nyitva(nev)]
    m.rogzit(f"{eset}: nyitva={','.join(nyitott) or '-'}")
    if not nyitott:
        return
    elotag = nyitott[0].removesuffix("Dialog")
    m.rogzit(f"{eset} szöveg={m.keres(elotag + 'MessageLabel').property('text')!r}")
    m.mentes_kep(kep)
    m.parbeszed_geometria(nyitott[0])
    m.keres(nyitott[0]).close()
    m.var()


def _meres_eltunt_mappa(m: Meres) -> None:
    viewer = _nezo_megnyitasa(m, 0)
    mappa = Path(m.state.edit_controller._ini_path).parent
    elrejtve = mappa.with_name(mappa.name + "-elrejtve")
    mappa.rename(elrejtve)
    try:
        _egykattintasos_javitas(m)
        _nyitott_hiba(m, "eltűnt mappa", "eltunt")
        m.rogzit(f"eltűnt mappa: a mappát a program újra létrehozta={mappa.exists()}")
    finally:
        if not mappa.exists():
            elrejtve.rename(mappa)
    viewer.closed.emit()
    m.var()


def _meres_irasi_hiba(m: Meres) -> None:
    from picasapy.app import edit_controller

    viewer = _nezo_megnyitasa(m, 1)
    ini = Path(m.state.edit_controller._ini_path)
    eredeti = edit_controller.update_document

    def irasi_hiba(*_args, **_kwargs):
        raise IRASI_HIBA

    try:
        edit_controller.update_document = irasi_hiba
        _egykattintasos_javitas(m)
        _nyitott_hiba(m, "írási hiba", "irasi-hiba")
    finally:
        edit_controller.update_document = eredeti

    # a valódi hiba szövege: az ini helyén mappa áll
    mentett = ini.read_bytes() if ini.is_file() else None
    if mentett is not None:
        ini.unlink()
    ini.mkdir()
    try:
        _egykattintasos_javitas(m)
        nyitva = m.nyitva("editSaveErrorDialog")
        szoveg = m.keres("editSaveErrorMessageLabel").property("text") if nyitva else "-"
        szoveg = szoveg.replace(str(ini.parent), "<mappa>")
        m.rogzit(f"ini helyén mappa: editSaveErrorDialog={nyitva} szöveg={szoveg!r}")
        if nyitva:
            m.keres("editSaveErrorDialog").close()
            m.var()
    finally:
        ini.rmdir()
        if mentett is not None:
            ini.write_bytes(mentett)
    viewer.closed.emit()
    m.var()


def _meres_felbehagyott(m: Meres) -> None:
    from PySide6.QtCore import QMetaObject, QObject, Qt

    viewer = _nezo_megnyitasa(m, 3)
    m.kattint("editToolCrop")
    x, y, szel, mag = szerk._elem_geometria(m.ablak, "cropOverlay")
    vagas._huz(m.qt_app, m.ablak, x + szel // 4, y + mag // 4, x + szel // 2, y + mag // 2)
    m.var()
    m.rogzit(f"felbehagyott: a vágó eszköz módosult={viewer._cropModosult()}")
    m.gomb(Qt.Key.Key_Right)
    m.rogzit(
        f"egyképes nézet, lapozás Jobbra nyíllal: endEditModalityDialog={m.nyitva('endEditModalityDialog')} "
        f"currentIndex={viewer.property('currentIndex')}"
    )
    m.gomb(Qt.Key.Key_Left)
    m.rogzit(f"egyképes nézet, lapozás vissza: endEditModalityDialog={m.nyitva('endEditModalityDialog')}")
    vagas._huz(m.qt_app, m.ablak, x + szel // 4, y + mag // 4, x + szel // 2, y + mag // 2)
    m.var()
    viewer.modotValt("ab")
    m.var()
    m.rogzit(f"kétképes nézetre váltás módosult vágással: endEditModalityDialog={m.nyitva('endEditModalityDialog')}")
    viewer.closed.emit()
    m.var()


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    m = Meres(qt_app, ablak, state, kimenet)
    try:
        _meres_irasvedett(m)
        _meres_mentes_hiba(m)
        _meres_felulirva(m)
        _meres_torles_kerdes(m)
        _meres_felbehagyott(m)
        _meres_eltunt_mappa(m)
        _meres_irasi_hiba(m)
        (kimenet / "geometria.txt").write_text("\n".join(m.geometria) + "\n", encoding="utf-8")
        (kimenet / "viselkedes.txt").write_text("\n".join(m.viselkedes) + "\n", encoding="utf-8")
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
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-figyelmeztetes",
    )
    args = parser.parse_args()
    meres(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
