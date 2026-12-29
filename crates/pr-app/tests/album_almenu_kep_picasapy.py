"""A #990 képmenü „Hozzáadás az albumhoz” almenüjének PicasaPy-referenciája."""

from __future__ import annotations

import argparse
import os
from pathlib import Path

import athelyezes_kep_picasapy as ath
import megnyitas_ezzel_kep_picasapy as menu


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    qt_app, _state, ablak, _keptar = ath._indit(picasapy, munka)
    kimenet.mkdir(parents=True, exist_ok=True)
    gyoker = menu.helyi_menu(qt_app, ablak)
    if not gyoker.setProperty("albums", [{"token": "alb-990", "name": "Próba"}]):
        raise RuntimeError("a képmenü albumlistája nem állítható be")
    qt_app.processEvents()
    menu.mutass(
        qt_app,
        ablak,
        menu.tetel_feliratra(qt_app, ablak, "Hozzáadás az albumhoz"),
        kattint=True,
    )
    almenuk = menu.varj(
        qt_app,
        lambda: [
            elem
            for elem in menu.bejar(ablak)
            if elem.objectName() == "contextMenuAddToAlbum" and elem.property("opened")
        ],
        "a Hozzáadás az albumhoz almenü megnyílása",
    )
    if not almenuk:
        raise RuntimeError("a Hozzáadás az albumhoz almenü nem nyílt meg")
    almenuk = almenuk[0]
    album_tetel = menu.varj(
        qt_app,
        lambda: menu.keresd(ablak, "contextMenuAddToAlbumItem_alb-990"),
        "az albumtétel megjelenése",
    )
    if album_tetel.property("text") != "Próba":
        raise RuntimeError("az albumtétel felirata nem egyezik")

    sorok = []
    for nev, elem in (("menu", gyoker), ("almenu", almenuk)):
        hatter = elem.property("background")
        ablak_elem = hatter.window()
        kep = menu.var_allando_kepre(qt_app, ablak_elem)
        x, y, szelesseg, magassag = menu.teglalap(hatter)
        kivagat = kep.copy(x, y, szelesseg, magassag)
        cel = kimenet / f"{nev}.png"
        if not kivagat.save(str(cel)):
            raise RuntimeError(f"nem menthető a kép: {cel}")
        sarok = ablak_elem.position() - ablak.position()
        sorok.append(
            f"{nev} {x} {y} {szelesseg} {magassag} {sarok.x()} {sarok.y()}"
        )
    (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    print("\n".join(sorok))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-albumhozzaadas",
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    os._exit(0)


if __name__ == "__main__":
    main()
