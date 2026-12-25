"""Az Átnevezés dátum utótagjának formái a PicasaPy-ból (#702).

A PicasaPy a Qt területi beállításaiból veszi a rövid dátum- és időformát. Ez a mérő minden
beállítást végigkérdez, és két fájlt ír:

- src/atnevezes_datumformak.tsv: a program táblázata (dátumminta, időminta, délelőtt, délután,
  nevek szóközzel; a nyelv neve magában az alapértelmezés, a C sor az ismeretlen beállításé);
- referencia/picasapy-datumformak/elvart.tsv: a PicasaPy `format_taken_at` valódi kimenete.

Futtatás: PICASAPY_ROOT=<PicasaPy> QT_QPA_PLATFORM=offscreen python <ez a fájl>
"""
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(os.environ["PICASAPY_ROOT"]) / "src"))

from PySide6.QtCore import QLocale  # noqa: E402

from picasapy.fileops import rename  # noqa: E402

IDOPONTOK = ("2004-08-01T09:05:03", "2004-11-23T14:30:45", "2004-08-01")
CSOMAG = Path(__file__).resolve().parents[1]


def tiszta(szoveg: str) -> str:
    """A fájlnévbe nem kerülő jelzők nélkül, sima szóközzel (`_safe_filename_text`)."""
    szoveg = szoveg.translate(rename._BIDI_MARKS)
    return szoveg.replace(" ", " ").replace(" ", " ")


def forma(beallitas: QLocale) -> tuple[str, str, str, str]:
    minta = tiszta(rename._time_pattern(beallitas))
    napszak = ("", "")
    if "Ap" in minta:
        napszak = (tiszta(beallitas.amText()), tiszta(beallitas.pmText()))
    return (tiszta(rename._date_pattern(beallitas)), minta, *napszak)


def fo() -> None:
    nevek = {
        beallitas.name()
        for beallitas in QLocale.matchingLocales(
            QLocale.Language.AnyLanguage, QLocale.Script.AnyScript, QLocale.Country.AnyCountry
        )
    }
    nyelvek = {nev.split("_")[0] for nev in nevek}
    formak = {nyelv: forma(QLocale(nyelv)) for nyelv in nyelvek}
    formak |= {
        nev: forma(QLocale(nev))
        for nev in nevek
        if forma(QLocale(nev)) != formak[nev.split("_")[0]]
    }
    csoportok: dict[tuple[str, str, str, str], list[str]] = {}
    for nev in sorted(formak):
        csoportok.setdefault(formak[nev], []).append(nev)
    sorok = ["\t".join((*minta, " ".join(tagok))) for minta, tagok in sorted(csoportok.items())]
    (CSOMAG / "src/atnevezes_datumformak.tsv").write_text("\n".join(sorok) + "\n", encoding="utf-8")

    elvart = [
        "\t".join((nev, *(rename.format_taken_at(ido, QLocale(nev)) for ido in IDOPONTOK)))
        for nev in sorted(nevek | nyelvek)
    ]
    cel = CSOMAG / "referencia/picasapy-datumformak"
    cel.mkdir(parents=True, exist_ok=True)
    (cel / "elvart.tsv").write_text("\n".join(elvart) + "\n", encoding="utf-8")
    print(f"{len(sorok)} forma, {len(elvart)} mért beállítás")


if __name__ == "__main__":
    fo()
