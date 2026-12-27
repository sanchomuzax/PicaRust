"""A #944 Csoportos szerkesztés ini-kimenete a futtatott PicasaPy-ból, és a néző előzménye.

A PicasaPy főablakán, a valódi vezérlővel (`applyEffectMany`, `rotateRightMany`,
`rotateLeftMany`, `setTextOverlayVisibleMany`) minden pontot minden kiinduló ini-állapotra
lefuttatunk (mindegyiket saját mappában, hogy a modell az ini-vel egyezzen), és a kapott
`.picasa.ini` bájtjait mentjük (a `backuphash` értéke `X`).

Kimenet: `ini.txt`, soronként `kiindulas|<állapot>|<bájtok>` és `eredmeny|<pont>|<állapot>|<bájtok>`;
a bájtokban `\\r` és `\\n` jelöli a sorvéget, a `-` a hiányzó fájlt.
`elozmeny.txt`: a nézőben forgatás után megmarad-e a szerkesztő Visszavonás és Újra lépése.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
        <PicasaPy>/.venv/bin/python -B crates/pr-app/tests/csoportos_ini_picasapy.py \
        --picasapy <PicasaPy> --munka .tmp/picasapy-csoportos-ini
"""

from __future__ import annotations

import argparse
import os
import re
from pathlib import Path

import athelyezes_kep_picasapy as ath

REPO = Path(__file__).resolve().parents[1]
KEP = "kep-0.jpg"
# a kiinduló állapot neve és a .picasa.ini tartalma (None: nincs ini)
KIINDULASOK = (
    ("teljes", "[kep-0.jpg]\r\nfilters=sepia=1;\r\ncrop=rect64(1)\r\n"),
    ("szakasz_nelkul", "[masik.jpg]\r\nstar=yes\r\n"),
    ("ini_nelkul", None),
    ("forgatott", "[kep-0.jpg]\r\nrotate=rotate(1)\r\nstar=yes\r\n"),
)
EFFEKTEK = (
    ("menuBatchAutoContrast", "autolight"),
    ("menuBatchAutoColor", "autocolor"),
    ("menuBatchEnhance", "enhance"),
    ("menuBatchSepia", "sepia"),
    ("menuBatchSharpen", "unsharp"),
    ("menuBatchWarmify", "warm"),
    ("menuBatchFilmGrain", "grain2"),
    ("menuBatchBlackWhite", "bw"),
)
FORGATASOK = (("menuBatchRotateRight", "rotateRightMany"), ("menuBatchRotateLeft", "rotateLeftMany"))
# a nulla blokkos szövegsor is szövegfedvény (parse_text)
SZOVEGES = ("szoveg_nulla", "[kep-0.jpg]\r\ntext=0;\r\n")
ELOZMENY_MAPPA = "zz-elozmeny"


def _sorosit(bajtok: bytes | None) -> str:
    if bajtok is None:
        return "-"
    szoveg = re.sub(r"backuphash=\d+", "backuphash=X", bajtok.decode("utf-8"))
    return szoveg.replace("\r", "\\r").replace("\n", "\\n")


def _esetek() -> list[tuple[str, str, str | None]]:
    """(pont, állapot, kiinduló ini): mindegyik külön mappa."""
    esetek = [
        (pont, allapot, kezdet)
        for pont, _ in EFFEKTEK + FORGATASOK
        for allapot, kezdet in KIINDULASOK
    ]
    return esetek + [("menuPictureHideText", *SZOVEGES)]


def _kodolt(kezdet: str | None) -> str:
    return _sorosit(None if kezdet is None else kezdet.encode("utf-8"))


def _keptar_keszit(gyoker: Path, _picasapy: Path) -> None:
    from PIL import Image

    mappak = [(f"{pont}--{allapot}", kezdet) for pont, allapot, kezdet in _esetek()]
    mappak.append((ELOZMENY_MAPPA, "[kep-0.jpg]\r\nfilters=sepia=1;\r\n"))
    for mappa, kezdet in mappak:
        (gyoker / mappa).mkdir(parents=True, exist_ok=True)
        Image.new("RGB", (640, 480), (70, 110, 160)).save(gyoker / mappa / KEP, quality=92)
        if kezdet is not None:
            (gyoker / mappa / ".picasa.ini").write_bytes(kezdet.encode("utf-8"))


def meres(picasapy: Path, kimenet: Path, munka: Path) -> None:
    # a közös indító a saját próbaképtárunkat építse fel
    ath.racs.keptar_keszit = _keptar_keszit
    qt_app, state, ablak, keptar = ath._indit(picasapy, munka)
    vezerlo = state.controller

    def sor(mappa: str) -> int:
        cel = (keptar / mappa).resolve()
        vezerlo.selectFolder(str(keptar / mappa))
        ath._var(qt_app, 10)
        for i, foto in enumerate(vezerlo._photos.photos):
            if foto.name == KEP and Path(foto.folder_path).resolve() == cel:
                return i
        mappak = sorted({Path(f.folder_path).name for f in vezerlo._photos.photos})
        raise RuntimeError(f"a kép nincs a rácsban: {mappa}; a rács mappái: {mappak[:8]} {len(mappak)}")

    def olvas(mappa: str) -> str:
        ini = keptar / mappa / ".picasa.ini"
        return _sorosit(ini.read_bytes() if ini.exists() else None)

    sorok = [
        f"kiindulas|{nev}|{_kodolt(kezdet)}" for nev, kezdet in KIINDULASOK + (SZOVEGES,)
    ]
    forgatasok, effektek = dict(FORGATASOK), dict(EFFEKTEK)
    for pont, allapot, kezdet in _esetek():
        mappa = f"{pont}--{allapot}"
        if olvas(mappa) != _kodolt(kezdet):
            raise RuntimeError(f"a kiinduló ini az indulás után eltér: {mappa}")
        if pont == "menuPictureHideText":
            vezerlo.setTextOverlayVisibleMany([sor(mappa)], False)
        elif pont in forgatasok:
            getattr(vezerlo, forgatasok[pont])([sor(mappa)])
        else:
            vezerlo.applyEffectMany([sor(mappa)], effektek[pont])
        if not vezerlo.waitForBackgroundWorkers(20.0):
            raise RuntimeError("a kötegszál nem állt le")
        ath._var(qt_app, 10)
        sorok.append(f"eredmeny|{pont}|{allapot}|{olvas(mappa)}")
    kimenet.mkdir(parents=True, exist_ok=True)
    (kimenet / "ini.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    elozmeny(qt_app, state, ablak, sor(ELOZMENY_MAPPA), kimenet)
    ablak.setProperty("visible", False)
    ath._var(qt_app, 5)


def elozmeny(qt_app, state, ablak, index: int, kimenet: Path) -> None:
    """A néző szerkesztőjének előzménye forgatás előtt és után (a jegy nyitott kérdése)."""
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    ablak.setProperty("selectedIndexes", [index])
    ablak.setProperty("selectedIndex", index)

    def bejar(elem):
        yield elem
        for gyerek in elem.childItems():
            yield from bejar(gyerek)

    racs = next(e for e in bejar(ablak.contentItem()) if e.objectName() == "photoGrid")
    racs.forceActiveFocus()
    ath._var(qt_app, 5)
    QTest.keyClick(ablak, Qt.Key.Key_Return)
    ath._var(qt_app, 40)
    if ablak.property("viewerOpen") is not True:
        raise RuntimeError("a néző nem nyílt meg")
    szerkeszto = state.edit_controller

    def allas() -> str:
        return (
            f"canUndo={bool(szerkeszto.property('canUndo'))} "
            f"canRedo={bool(szerkeszto.property('canRedo'))}"
        )

    sorok = []
    for effekt in ("bw", "sepia"):
        szerkeszto.applyEffect(effekt)
        ath._var(qt_app, 30)
    szerkeszto.undo()
    ath._var(qt_app, 30)
    sorok.append(f"forgatas_elott {allas()}")
    state.controller.rotateRightMany([index])
    ath._var(qt_app, 60)
    sorok.append(f"forgatas_utan {allas()}")
    (kimenet / "elozmeny.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet", type=Path, default=REPO / "referencia" / "picasapy-csoportos"
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.kimenet.resolve(), args.munka.resolve())


if __name__ == "__main__":
    main()
