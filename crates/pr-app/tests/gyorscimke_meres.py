#!/usr/bin/env python3
"""A gyorscímke-beállítás és a Címkék párbeszéd futtatott PicasaPy-mérése (#331).

A mérő a PicasaPy valódi `AppController`-ét (`keywords_controller.py`) és a két valódi
párbeszédet (`QuickTagsConfigDialog.qml`, `KeywordsDialog.qml`) futtatja képernyő nélkül,
valódi képfájlokkal és valódi kattintásokkal. A bemenetek a `gyorscimke_meres_esetek.py`-ban,
a futtatókörnyezet a `gyorscimke_meres_kornyezet.py`-ban, a Rust-tábla írója a
`gyorscimke_meres_tabla.py`-ban van.

Futtatás a PicasaPy saját Python-környezetével, a repó gyökeréből:

    python -B crates/pr-app/tests/gyorscimke_meres.py \\
        --picasapy <PicasaPy gyökér> > crates/pr-app/tests/data/gyorscimke_meres.rs

Bájtra összevetés a beágyazott táblával:

    python -B crates/pr-app/tests/gyorscimke_meres.py \\
        --picasapy <PicasaPy gyökér> --check crates/pr-app/tests/data/gyorscimke_meres.rs
"""

from __future__ import annotations

import argparse
import contextlib
import os
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path
from typing import Any

sys.dont_write_bytecode = True

import gyorscimke_meres_esetek as esetek  # noqa: E402
import gyorscimke_meres_kornyezet as kornyezet  # noqa: E402
from gyorscimke_meres_tabla import (  # noqa: E402
    allando,
    hivas,
    jelkod,
    opcio,
    szerkezet,
    tabla,
    tomb,
)

GYOKER = Path(__file__).resolve().parents[3]
#: A QML `trim()` által üresnek vett jelek, a párbeszédet futtató motorban kérdezve.
QML_TRIM_PROBA = """(function() {
    var ki = []
    for (var k = 0; k < 0x110000; ++k) {
        if (k >= 0xd800 && k <= 0xdfff) continue
        if (String.fromCodePoint(k).trim() === "") ki.push(k)
    }
    return ki.join(",")
})()"""


class Meres:
    """Egy mérési futás: a kért PicasaPy-fa és az ideiglenes mappa."""

    def __init__(self, picasapy: Path, ide: Path) -> None:
        self.picasapy = picasapy
        self.ide = ide

    @contextlib.contextmanager
    def vezerlo(self, konyvtar: Any, tarolt: dict[str, Any]) -> Iterator[Any]:
        with tempfile.TemporaryDirectory(dir=self.ide) as mappa:
            with kornyezet.vezerlo(Path(mappa), konyvtar, tarolt) as ctl:
                yield ctl

    @contextlib.contextmanager
    def ablak(self, ctl: Any) -> Iterator[Any]:
        ablak = kornyezet.Ablak(self.picasapy, ctl)
        try:
            yield ablak
        finally:
            ablak.bezar()


def _lista(ctl: Any, nev: str) -> list[str]:
    from picasapy.app.keywords_controller import _as_str_list

    return _as_str_list(ctl._get_settings().value(kornyezet.BEALLITAS_KULCSOK[nev]))


def _szoveg(ctl: Any, nev: str) -> str | None:
    beallitas = ctl._get_settings()
    kulcs = kornyezet.BEALLITAS_KULCSOK[nev]
    if not beallitas.contains(kulcs):
        return None
    ertek = beallitas.value(kulcs)
    return str(ertek).lower() if isinstance(ertek, bool) else str(ertek)


def _tarolt(ctl: Any) -> dict[str, Any]:
    """A beállítás nyers alakja, ahogy a PicasaPy a lemezről visszaolvasta."""
    return {
        "mezok": _lista(ctl, "mezok"),
        "foglalas": opcio(_szoveg(ctl, "foglalas")),
        "legutobbi": _lista(ctl, "legutobbi"),
    }


def _szoveg_mintak() -> list[str]:
    from picasapy.app.keywords_controller import _clean_keyword

    tisztitas = [(minta, _clean_keyword(minta)) for minta in esetek.SZOVEG_MINTAK]
    kodok = [k for k in range(0x110000) if not 0xD800 <= k <= 0xDFFF]
    elvalasztok = [jelkod(k) for k in kodok if _clean_keyword(f"a{chr(k)}b") == "a b"]
    hajtas = [(jelkod(k), chr(k).casefold()) for k in kodok if chr(k).casefold() != chr(k).lower()]
    return [
        allando("TISZTITAS", "(&str, &str)", tisztitas, 4),
        allando("PYTHON_ELVALASZTOK", "char", elvalasztok, 10),
        allando("CASEFOLD_ELTERESEK", "(char, &str)", hajtas, 4),
    ]


def _betoltes(meres: Meres) -> str:
    sorok = []
    for eset in esetek.BETOLTES_ESETEK:
        with meres.vezerlo((("a.jpg", []),), eset.tarolt) as ctl:
            nyers = _tarolt(ctl)
            sorok.append(szerkezet("BetoltesMinta", {
                "nev": eset.nev,
                **nyers,
                "vart_mezok": tomb(ctl.quickTagConfigLabels),
                "vart_foglalt": ctl.quickTagsReserveRecent,
                "vart_legutobbi": ctl._quick_tag_recent(),
                "vart_gombok": tomb(ctl.quickTagButtons),
            }))
    return allando("BETOLTES", "BetoltesMinta", sorok)


def _elozmeny(meres: Meres) -> str:
    sorok = []
    for eset in esetek.ELOZMENY_ESETEK:
        tarolt = {"legutobbi": eset.legutobbi, "foglalas": eset.foglalas}
        with meres.vezerlo((("a.jpg", []),), tarolt) as ctl:
            nyers = _tarolt(ctl)
            if not ctl.addKeywordToRows([0], eset.cimke):
                raise RuntimeError(f"A hozzáadás sikertelen: {eset.nev}")
            utana = _lista(ctl, "legutobbi")
            sorok.append(szerkezet("ElozmenyMinta", {
                "nev": eset.nev,
                "legutobbi": nyers["legutobbi"],
                "foglalas": nyers["foglalas"],
                "cimke": eset.cimke,
                "vart_tarolt": utana,
                "vart_iras": utana != nyers["legutobbi"],
            }))
    return allando("ELOZMENY", "ElozmenyMinta", sorok)


def _jeloltek(meres: Meres) -> str:
    sorok = []
    for eset in esetek.JELOLT_ESETEK:
        with meres.vezerlo(eset.konyvtar, eset.tarolt) as ctl:
            nyers = _tarolt(ctl)
            sorok.append(szerkezet("JeloltMinta", {
                "nev": eset.nev,
                "konyvtar": kornyezet.konyvtar_cimkei(ctl),
                "legutobbi": nyers["legutobbi"],
                "foglalas": nyers["foglalas"],
                "vart": ctl._quick_tag_autofill_candidates(),
            }))
    return allando("JELOLTEK", "JeloltMinta", sorok)


def _beallito_allapot(ablak: Any) -> Any:
    mezok = [ablak.elem(f"quickTagField{i}") for i in range(10)]
    engedett = [bool(mezo.property("enabled")) for mezo in mezok]
    for mezo, be in zip(mezok, engedett):
        if mezo.property("placeholderText") != ("Tag" if be else "(automatic)"):
            raise RuntimeError(f"Váratlan helyőrző: {mezo.property('placeholderText')}")
    return szerkezet("BeallitoAllapot", {
        "mezok": tomb(str(mezo.property("text")) for mezo in mezok),
        "engedett": tomb(engedett),
        "pipa": bool(ablak.elem("quickTagsReserveRecentCheck").property("checked")),
        "kitoltes": bool(ablak.elem("quickTagsAutoFillButton").property("enabled")),
    })


def _beallito_lepes(ablak: Any, lepes: tuple[Any, ...]) -> Any:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    nev, *adat = lepes
    if nev == "pipa":
        ablak.kattint(ablak.elem("quickTagsReserveRecentCheck"))
        return hivas("BeallitoLepes::Pipa")
    if nev == "kitolt":
        ablak.kattint(ablak.elem("quickTagsAutoFillButton"))
        return hivas("BeallitoLepes::Kitolt")
    hely, szoveg = adat
    mezo = ablak.elem(f"quickTagField{hely}")
    if not mezo.property("enabled"):
        raise RuntimeError(f"A letiltott mezőbe nem lehet írni: {hely}")
    if nev == "beir":
        mezo.setProperty("text", szoveg)
        ablak.billentyu(mezo, Qt.Key.Key_Return)
        return hivas("BeallitoLepes::Beir", hely, szoveg)
    ablak.kattint(mezo)
    for betu in szoveg:
        QTest.keyClick(ablak.ablak, betu)
    kornyezet.feldolgoz()
    if mezo.property("text") != szoveg:
        raise RuntimeError(f"A gépelés nem ért célba: {mezo.property('text')!r}")
    return hivas("BeallitoLepes::Gepel", hely, szoveg)


def _beallito_eset(meres: Meres, eset: Any, feliratok: dict[str, str]) -> Any:
    with meres.vezerlo(eset.konyvtar, eset.tarolt) as ctl, meres.ablak(ctl) as ablak:
        nyers = _tarolt(ctl)
        konyvtar = kornyezet.konyvtar_cimkei(ctl)
        ablak.hiv("nyisdBeallitot()")
        parbeszed = ablak.elem("quickTagsConfigDialog")
        kornyezet.var(lambda: parbeszed.property("opened"), "a beállító megnyitása")
        feliratok.update(_beallito_feliratok(ablak, parbeszed))
        nyitas = _beallito_allapot(ablak)
        lepesek = []
        for lepes in eset.lepesek:
            kod = _beallito_lepes(ablak, lepes)
            if not parbeszed.property("opened"):
                raise RuntimeError(f"A párbeszéd bezárult: {eset.nev}: {lepes}")
            lepesek.append((kod, _beallito_allapot(ablak)))
        gomb = ablak.hiv("okGomb()" if eset.lezaras == "ok" else "megseGomb()")
        ablak.kattint(gomb)
        kornyezet.var(lambda: not parbeszed.property("visible"), "a beállító bezárása")
        return szerkezet("BeallitoMinta", {
            "nev": eset.nev,
            "konyvtar": konyvtar,
            **nyers,
            "nyitas": nyitas,
            "lepesek": lepesek,
            "megse": eset.lezaras == "megse",
            "veg_mezok": tomb(ctl.quickTagConfigLabels),
            "veg_foglalt": ctl.quickTagsReserveRecent,
            "veg_gombok": tomb(ctl.quickTagButtons),
        })


def _beallito_feliratok(ablak: Any, parbeszed: Any) -> dict[str, str]:
    return {
        "beallito_cim": str(parbeszed.property("title")),
        "beallito_utmutato": _szoveg_elem(ablak, "You can use Quick Tags"),
        "beallito_foglalas": str(ablak.elem("quickTagsReserveRecentCheck").property("text")),
        "beallito_kitoltes": str(ablak.elem("quickTagsAutoFillButton").property("text")),
    }


def _szoveg_elem(ablak: Any, kezdet: str) -> str:
    """A kirajzolt fában az adott kezdetű szöveg."""
    sor = [ablak.ablak.contentItem()]
    while sor:
        elem = sor.pop(0)
        szoveg = elem.property("text")
        if isinstance(szoveg, str) and szoveg.startswith(kezdet) and elem.isVisible():
            return szoveg
        sor.extend(elem.childItems())
    raise RuntimeError(f"Nincs ilyen felirat: {kezdet}")


def _beallito(meres: Meres, feliratok: dict[str, str]) -> str:
    sorok = [_beallito_eset(meres, eset, feliratok) for eset in esetek.PARBESZED_ESETEK]
    return allando("BEALLITO", "BeallitoMinta", sorok)


def _lista_allapot(ctl: Any, ablak: Any, parbeszed: Any, sorok: list[int]) -> Any:
    from picasapy.app.keywords_controller import _split_keywords

    cimkek = parbeszed.property("tags")
    cimkek = cimkek.toVariant() if hasattr(cimkek, "toVariant") else cimkek
    mezo = ablak.elem("keywordAddField")
    kijelolt = int(ablak.elem("keywordList").property("currentIndex"))
    ertesites = ablak.elem("keywordReadOnlyNotice")
    return szerkezet("ListaAllapot", {
        "cimkek": [str(cimke) for cimke in cimkek],
        "kijelolt": opcio(None if kijelolt < 0 else kijelolt),
        "mezo": str(mezo.property("text")),
        "mezo_engedett": bool(mezo.property("enabled")),
        "hozzaadas": bool(ablak.elem("keywordAddButton").property("enabled")),
        "eltavolitas": bool(ablak.elem("keywordRemoveButton").property("enabled")),
        "figyelmeztetes": bool(ertesites.property("visible")),
        "nyitva": bool(parbeszed.property("visible")),
        "kepek": [list(_split_keywords(ctl.photos.photos[s].keywords)) for s in sorok],
        "legutobbi": _lista(ctl, "legutobbi"),
    })


def _lista_nyit(ablak: Any, sorok: list[int]) -> Any:
    ablak.hiv(f"nyisdCimkelistat([{', '.join(map(str, sorok))}])")
    parbeszed = ablak.elem("keywordsDialog")
    kornyezet.var(lambda: parbeszed.property("opened"), "a Címkék párbeszéd megnyitása")
    return parbeszed


def _lista_lepes(ablak: Any, parbeszed: Any, sorok: list[int], lepes: tuple[Any, ...]) -> Any:
    from PySide6.QtCore import Qt

    nev, *adat = lepes
    mezo = ablak.elem("keywordAddField")
    if nev == "beir":
        if mezo.property("enabled"):
            mezo.setProperty("text", adat[0])
            kornyezet.feldolgoz()
        return hivas("ListaLepes::Beir", adat[0])
    if nev == "enter":
        ablak.billentyu(mezo, Qt.Key.Key_Return)
        return hivas("ListaLepes::Enter")
    if nev == "kijelol":
        elem_neve = f"keywordListRow{adat[0]}"
        kornyezet.var(lambda: ablak.van_elem(elem_neve), elem_neve)
        ablak.kattint(ablak.elem(elem_neve))
        return hivas("ListaLepes::Kijelol", adat[0])
    if nev == "ujra":
        _lista_nyit(ablak, sorok)
        return hivas("ListaLepes::Ujra")
    gomb = {"add": "keywordAddButton", "remove": "keywordRemoveButton",
            "done": "keywordDoneButton"}[nev]
    ablak.kattint(ablak.elem(gomb))
    if nev == "done":
        kornyezet.var(lambda: not parbeszed.property("visible"), "a párbeszéd bezárása")
    return hivas(f"ListaLepes::{nev.capitalize()}")


@contextlib.contextmanager
def _irhatosag(irasvedett: bool) -> Iterator[None]:
    """Írásvédett esetben a PicasaPy írhatóság-próbáját cseréli ki, mint a tesztjei."""
    from picasapy.app import keywords_controller

    eredeti = keywords_controller._irhato_e
    if irasvedett:
        keywords_controller._irhato_e = lambda _mappa: False
    try:
        yield
    finally:
        keywords_controller._irhato_e = eredeti


def _lista_feliratok(ablak: Any, parbeszed: Any) -> dict[str, str]:
    return {
        "lista_cim": str(parbeszed.property("title")),
        "lista_fejlec": str(ablak.elem("keywordListHeading").property("text")),
        "lista_mezo": _szoveg_elem(ablak, "Add Tag"),
        "lista_add": str(ablak.elem("keywordAddButton").property("text")),
        "lista_remove": str(ablak.elem("keywordRemoveButton").property("text")),
        "lista_done": str(ablak.elem("keywordDoneButton").property("text")),
        "lista_irasvedett": str(ablak.elem("keywordReadOnlyNotice").property("text")),
    }


def _lista_eset(meres: Meres, eset: Any, feliratok: dict[str, str]) -> Any:
    with _irhatosag(eset.irasvedett), meres.vezerlo(eset.konyvtar, eset.tarolt) as ctl:
        with meres.ablak(ctl) as ablak:
            nevek = [foto.name for foto in ctl.photos.photos]
            sorok = [nevek.index(nev) for nev in eset.sorok]
            nyers = _tarolt(ctl)
            kepek = [kornyezet.nyers_cimkek(ctl.photos.photos[s].keywords) for s in sorok]
            parbeszed = _lista_nyit(ablak, sorok)
            feliratok.update(_lista_feliratok(ablak, parbeszed))
            nyitas = _lista_allapot(ctl, ablak, parbeszed, sorok)
            lepesek = []
            for lepes in eset.lepesek:
                kod = _lista_lepes(ablak, parbeszed, sorok, lepes)
                lepesek.append((kod, _lista_allapot(ctl, ablak, parbeszed, sorok)))
            return szerkezet("ListaMinta", {
                "nev": eset.nev,
                "kepek": kepek,
                "irasvedett": eset.irasvedett,
                "foglalas": nyers["foglalas"],
                "legutobbi": nyers["legutobbi"],
                "nyitas": nyitas,
                "lepesek": lepesek,
            })


def _cimkelista(meres: Meres, feliratok: dict[str, str]) -> str:
    sorok = [_lista_eset(meres, eset, feliratok) for eset in esetek.CIMKELISTA_ESETEK]
    return allando("CIMKELISTA", "ListaMinta", sorok)


def _gomb_mintak(meres: Meres) -> list[str]:
    """Az Add gomb engedélyezése a valódi párbeszédben, és a motor `trim()` jelei."""
    from PySide6.QtQml import QQmlEngine

    with meres.vezerlo((("a.jpg", []),), {}) as ctl, meres.ablak(ctl) as ablak:
        _lista_nyit(ablak, [0])
        mezo = ablak.elem("keywordAddField")
        sorok = []
        for minta in esetek.GOMB_MINTAK:
            mezo.setProperty("text", minta)
            kornyezet.feldolgoz()
            sorok.append((minta, bool(ablak.elem("keywordAddButton").property("enabled"))))
    motor = QQmlEngine()
    ertek = motor.evaluate(QML_TRIM_PROBA)
    if ertek.isError():
        raise RuntimeError(f"A trim-próba hibás: {ertek.toString()}")
    jelek = [jelkod(int(k)) for k in ertek.toString().split(",")]
    return [
        allando("GOMB_MINTAK", "(&str, bool)", sorok, 6),
        allando("QML_TRIM_JELEK", "char", jelek, 10),
    ]


def _migracio(meres: Meres) -> list[str]:
    sorok = []
    konyvtar: list[list[str]] = []
    for eset in esetek.MIGRACIO_ESETEK:
        with meres.vezerlo(esetek.MIGRACIO_KONYVTAR, eset.tarolt) as ctl:
            konyvtar = kornyezet.konyvtar_cimkei(ctl)
            nyers = _tarolt(ctl)
            regi = _szoveg(ctl, "regi")
            gombok = ctl.quickTagButtons
            sorok.append(szerkezet("MigracioMinta", {
                "nev": eset.nev,
                **nyers,
                "regi": opcio(regi),
                "vart_tarolt": _lista(ctl, "mezok"),
                "vart_regi_maradt": _szoveg(ctl, "regi") is not None,
                "vart_gombok": tomb(gombok),
            }))
    return [
        allando("MIGRACIO_KONYVTAR", "&[&str]", konyvtar),
        allando("MIGRACIO", "MigracioMinta", sorok),
    ]


def _meres(meres: Meres) -> str:
    feliratok: dict[str, str] = {}
    allandok = [
        *_szoveg_mintak(),
        *_gomb_mintak(meres),
        _betoltes(meres),
        _elozmeny(meres),
        _jeloltek(meres),
        _beallito(meres, feliratok),
        _cimkelista(meres, feliratok),
        *_migracio(meres),
    ]
    allandok.append(allando("FELIRATOK", "(&str, &str)", sorted(feliratok.items())))
    return tabla(allandok)


def _parancssor() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", Path.home() / "Documents/PicasaPy")),
        help="a PicasaPy munkafája",
    )
    parser.add_argument("--check", type=Path, help="összevetés a beágyazott Rust-táblával")
    return parser.parse_args()


def main() -> int:
    args = _parancssor()
    picasapy = args.picasapy.expanduser().resolve()
    gyujto = GYOKER / ".tmp"
    gyujto.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="gyorscimke-", dir=gyujto) as mappa:
        ide = Path(mappa).resolve()
        kornyezet.kornyezetet_keszit(ide)
        app = kornyezet.qt_alkalmazas(picasapy)
        kimenet = _meres(Meres(picasapy, ide))
        app.processEvents()
    if args.check:
        fajl = args.check if args.check.is_absolute() else GYOKER / args.check
        if fajl.read_text(encoding="utf-8") != kimenet:
            print(f"A beágyazott mérés eltér: {fajl}", file=sys.stderr)
            return 1
        print(f"A PicasaPy-mérés egyezik: {fajl}")
        return 0
    sys.stdout.write(kimenet)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
