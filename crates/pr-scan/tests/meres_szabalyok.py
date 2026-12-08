"""A bejárási szabályok elvárt eredményét futtatott PicasaPy-kimenetből méri (#238).

Négy pont: a rejtett almappák kihagyása, a szimbolikus linkek követése (köröket is),
a NameFilters alapértékei és szabálya, valamint az ini-only mappa (`include_ini_only`).
A futtatáshoz a PicasaPy forrása és függőségei, például a `watchdog`, szükségesek.
A kimenet egy Rust-forrás: a fa leírása és a forgatókönyvenkénti PicasaPy-eredmény.
"""

from __future__ import annotations

import logging
import os
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

# A fa leírása: (fajta, útvonal, link-cél). A cél "@x" esetén a gyökér alatti abszolút
# útvonal, "/x" esetén szó szerinti abszolút útvonal, egyébként a link mappájához képest.
FA = (
    ("fajl", "rejtett/lathato.jpg", ""),
    ("fajl", "rejtett/.rejtett_fajl.jpg", ""),
    ("fajl", "rejtett/.rejtett_mappa/kep.jpg", ""),
    ("fajl", "rejtett/.rejtett_mappa/lent/kep.jpg", ""),
    ("fajl", "rejtett/.rejtett_ini/.picasa.ini", ""),
    ("fajl", "rejtett/..kettospont/kep.jpg", ""),
    ("fajl", "rejtett/nem_rejtett.d/kep.jpg", ""),
    ("fajl", "rejtett/csak_rejtett_fajl/.titkos.jpg", ""),
    ("fajl", "rejtett/csak_pont_jpg/.jpg", ""),
    ("link", "rejtett/.rejtett_link", "nem_rejtett.d"),
    ("fajl", ".picasaoriginals/eredeti.jpg", ""),
    ("fajl", "linkek/valodi/kep.jpg", ""),
    ("fajl", "linkek/valodi/lent/kep2.jpg", ""),
    ("link", "linkek/a_link", "valodi"),
    ("link", "linkek/b_lanc", "a_link"),
    ("link", "linkek/z_link", "valodi"),
    ("link", "linkek/abszolut", "@kulso/abszolut_cel"),
    ("link", "linkek/kep_nevu_link.jpg", "../kulso/masik"),
    ("link", "linkek/.rejtett_link", "valodi"),
    ("link", "linkek/torott_mappa_link", "nincs_ilyen_mappa"),
    ("link", "linkek/torott.jpg", "nincs_ilyen.jpg"),
    ("link", "linkek/fajl_link.jpg", "valodi/kep.jpg"),
    ("fajl", "kulso/masik/m.jpg", ""),
    ("fajl", "kulso/abszolut_cel/x.jpg", ""),
    ("link", "fajl_linkek/csak_link/kep_link.jpg", "../../kulso/masik/m.jpg"),
    ("link", "fajl_linkek/csak_torott/torott.jpg", "nincs_ilyen.jpg"),
    ("link", "fajl_linkek/torott_es_ok/torott.jpg", "nincs_ilyen.jpg"),
    ("fajl", "fajl_linkek/torott_es_ok/ok.jpg", ""),
    ("fajl", "korok/a/kep.jpg", ""),
    ("link", "korok/a/vissza", ".."),
    ("link", "korok/a/onmaga", "."),
    ("fajl", "korok/b/c/kep.jpg", ""),
    ("link", "korok/b/c/fel", "../../b"),
    ("fajl", "korok/x/kep.jpg", ""),
    ("link", "korok/x/y", "../z"),
    ("fajl", "korok/z/kep.jpg", ""),
    ("link", "korok/z/w", "../x"),
    ("fajl", "ini/csak_ini/.picasa.ini", ""),
    ("fajl", "ini/csak_ini/also/kep.jpg", ""),
    ("fajl", "ini/regi_ini/Picasa.ini", ""),
    ("fajl", "ini/kisbetus/picasa.ini", ""),
    ("fajl", "ini/ini_es_kep/.picasa.ini", ""),
    ("fajl", "ini/ini_es_kep/kep.jpg", ""),
    ("fajl", "ini/ini_nevu_mappa/.picasa.ini/kep.jpg", ""),
    ("link", "ini/ini_link/.picasa.ini", "../csak_ini/.picasa.ini"),
    ("link", "ini/torott_ini/.picasa.ini", "nincs_ilyen.ini"),
    ("fajl", "ini/ini_es_torott_kep/.picasa.ini", ""),
    ("link", "ini/ini_es_torott_kep/torott.jpg", "nincs_ilyen.jpg"),
    ("fajl", "ini/ini_es_rejtett_fajl/.picasa.ini", ""),
    ("fajl", "ini/ini_es_rejtett_fajl/.rejtett.jpg", ""),
    ("fajl", "ini/rejtett_ini_mappa/.rejtett/.picasa.ini", ""),
    ("fajl", "ini/melyebb/szint/csak_ini/.picasa.ini", ""),
    ("fajl", "ini/ures_mappa/.keep", ""),
    ("fajl", "otthon/Kepek/kep.jpg", ""),
    ("fajl", "otthon/.cache/kep.jpg", ""),
    ("fajl", "otthon/.cache/belso/kep.jpg", ""),
    ("fajl", "otthon/.Cache/kep.jpg", ""),
    ("fajl", "otthon/.local/share/Trash/files/kep.jpg", ""),
    ("fajl", "otthon/.local/share/Kepek/kep.jpg", ""),
    ("fajl", "otthon/.cache2/kep.jpg", ""),
    ("link", "otthon/cache2", ".cache2"),
    ("fajl", "cache_link_gyoker/kepek/kep.jpg", ""),
    ("link", "cache_link_gyoker/cache_link", "@otthon/.cache"),
    ("link", "cache_link_gyoker/usr_link", "/usr"),
    ("fajl", "nevek/Originals/kep.png", ""),
    ("fajl", "nevek/png_only/kep.png", ""),
    ("fajl", "szuro_linkek/valodi/kep.jpg", ""),
    ("link", "szuro_linkek/Originals", "valodi"),
    ("fajl", "szuro_linkek/cel/Originals/kep.jpg", ""),
    ("link", "szuro_linkek/masik_nev", "cel/Originals"),
    ("fajl", "kikapcsolt/csak_film/film.mp4", ""),
    ("fajl", "kikapcsolt/csak_film/also/mely.mp4", ""),
    ("fajl", "kikapcsolt/csak_quicktime/film.mov", ""),
    ("fajl", "kikapcsolt/vegyes/kep.jpg", ""),
    ("fajl", "kikapcsolt/vegyes/film.mp4", ""),
)
# Kizárt névminták (mindegyikben van egy kep.jpg), köztük a Unicode-kisbetűsítés esetei.
KIZART_NEVEK = (
    "Temp", "TEMP", "temp", "Windows", "WINNT", "Program Files", "program files",
    "Originals", "ORIGINALS", "thumbs", "Thumbs", "RECYCLER", "recycler",
    "Program ﬁles", "windowſ",
)
# Nem kizárt névminták: a név része egyezik, de a teljes név nem.
BENNMARADO_NEVEK = (
    "Temp Munkak", "xtemp", "temp2", "Program Files (x86)", "windows10",
    "originals_2020", "my.thumbs", "$RECYCLE.BIN", "ok",
)

# (név, gyökér a fán belül, szűrő, ini-only kapcsoló)
FORGATOKONYVEK = (
    ("rejtett_alap", "rejtett", "alap", False),
    ("rejtett_gyoker", "rejtett/.rejtett_mappa", "alap", False),
    ("link_mappa", "linkek", "alap", False),
    ("link_fajl", "fajl_linkek", "alap", False),
    ("link_kor", "korok", "alap", False),
    ("nev_alap", "nevek", "alap", False),
    ("nev_png_kikapcsolt", "nevek", "alap", False),
    ("nev_kivetel", "nevek", "kivetel", False),
    ("nev_ures", "nevek", "ures", False),
    ("nev_gyoker", "nevek/Temp", "alap", False),
    ("nev_otthon", "otthon", "alap", False),
    ("nev_cache", "otthon/.cache", "alap", False),
    ("nev_cache_testver", "otthon", "alap", False),
    ("nev_cache_belso", "otthon/.cache/belso", "alap", False),
    ("nev_cache_nagybetu", "otthon/.Cache", "alap", False),
    ("nev_trash", "otthon/.local/share/Trash/files", "alap", False),
    ("nev_share", "otthon/.local/share/Kepek", "alap", False),
    ("nev_link_elotag", "cache_link_gyoker", "alap", False),
    ("nev_link", "szuro_linkek", "alap", False),
    ("ini_alap", "ini", "alap", False),
    ("ini_kapcsolo", "ini", "alap", True),
    ("minden_alap", ".", "alap", False),
    ("minden_ini", ".", "alap", True),
    ("minden_ini_kikapcsolt", ".", "alap", True),
)

KIKAPCSOLT_CSOPORTOK = {
    "nev_png_kikapcsolt": ("png",),
    "minden_ini_kikapcsolt": ("movies", "quicktime"),
}

# Az almappák közvetlen listázásának ismétlődő célú linkjei.
ALMAPPAK_FA = (
    ("fajl", "felhasznalo/dupla/cel/kep.jpg", ""),
    ("link", "felhasznalo/dupla/a_link", "@felhasznalo/dupla/cel"),
    ("link", "felhasznalo/dupla/b_link", "@felhasznalo/dupla/cel"),
    ("fajl", "felhasznalo/link_es_valodi/z_valodi/kep.jpg", ""),
    (
        "link",
        "felhasznalo/link_es_valodi/a_link",
        "@felhasznalo/link_es_valodi/z_valodi",
    ),
)
ALMAPPAK_FORGATOKONYVEK = (
    ("almappak_dupla_link", "felhasznalo/dupla"),
    ("almappak_link_es_valodi", "felhasznalo/link_es_valodi"),
)
ALMAPPAK_UTVONALAK = ("/proc", "/sys", "/usr", "/usrbin", "/tmp")


def teljes_fa() -> tuple[tuple[str, str, str], ...]:
    nevek = tuple(("fajl", f"nevek/{nev}/kep.jpg", "") for nev in KIZART_NEVEK)
    nevek += tuple(("fajl", f"nevek/{nev}/kep.jpg", "") for nev in BENNMARADO_NEVEK)
    return nevek + (
        ("fajl", "nevek/.picasaoriginals/kep.jpg", ""),
        ("fajl", "nevek/Temp/lent/kep.jpg", ""),
        ("fajl", "nevek/ok/Temp/kep.jpg", ""),
        ("fajl", "nevek/Temp Munkak/Temp/kep.jpg", ""),
    ) + FA


def fa_epitese(gyoker: Path) -> None:
    for fajta, relativis_ut, cel in teljes_fa():
        ut = gyoker / relativis_ut
        ut.parent.mkdir(parents=True, exist_ok=True)
        if fajta == "fajl":
            ut.write_bytes(b"x")
        elif cel.startswith("@"):
            os.symlink(gyoker / cel[1:], ut)
        else:
            os.symlink(cel, ut)


def almappak_fa_epitese(gyoker: Path) -> None:
    for fajta, relativis_ut, cel in ALMAPPAK_FA:
        ut = gyoker / relativis_ut
        ut.parent.mkdir(parents=True, exist_ok=True)
        if fajta == "fajl":
            ut.write_bytes(b"x")
        elif cel.startswith("@"):
            os.symlink(gyoker / cel[1:], ut)
        else:
            os.symlink(cel, ut)


def rust_szoveg(szoveg: str) -> str:
    """Rust-karakterlánc: a nem ASCII jelek `\\u{..}` alakot kapnak."""
    jelek = []
    for jel in szoveg:
        if jel in '\\"':
            jelek.append("\\" + jel)
        elif jel == "\n":
            jelek.append("\\n")
        elif " " <= jel <= "~":
            jelek.append(jel)
        else:
            jelek.append(f"\\u{{{ord(jel):x}}}")
    return '"' + "".join(jelek) + '"'


def kimenet(scanek: tuple[object, ...], gyoker: Path) -> str:
    # A PicasaPy saját útvonal-rendezésében, nem utólag rendezve.
    return "\n".join(
        f"{scan.path.relative_to(gyoker).as_posix()}|{','.join(f.name for f in scan.files)}"
        for scan in scanek
    )


def szurok(gyoker: Path) -> dict[str, object]:
    from picasapy.scanner.name_filters import (
        DEFAULT_DIRECTORY_FILTERS,
        NameFilters,
        default_name_filters,
    )

    # A `~` feloldásához a fán belüli "otthon" a HOME: így a gyári előtagok mérhetők.
    os.environ["HOME"] = str(gyoker / "otthon")
    alap = default_name_filters()
    return {
        "alap": alap,
        "ures": NameFilters(),
        "kivetel": NameFilters(
            directory_filters=DEFAULT_DIRECTORY_FILTERS,
            directory_includes=("Originals",),
            path_prefix_filters=alap.path_prefix_filters,
        ),
    }


def meres(picasapy_src: Path) -> str:
    sys.path.insert(0, str(picasapy_src))
    from picasapy.scanner.walker import _scan_tree_for_index, scan_tree

    logging.disable(logging.CRITICAL)
    munkafa = Path(__file__).resolve().parents[3]
    ideiglenes_gyoker = munkafa / ".tmp"
    ideiglenes_gyoker.mkdir(parents=True, exist_ok=True)
    sorok = ["const PICASAPY_SZABALYOK_FA: &[(&str, &str, &str)] = &["]
    sorok += [
        f"    ({rust_szoveg(f)}, {rust_szoveg(u)}, {rust_szoveg(c)})," for f, u, c in teljes_fa()
    ]
    sorok += [
        "];",
        "const PICASAPY_SZABALYOK_MERES: &[(&str, &str, &str, bool, &str)] = &[",
    ]
    with tempfile.TemporaryDirectory(
        prefix="picarust-szabalyok-", dir=ideiglenes_gyoker
    ) as ideiglenes:
        gyoker = Path(ideiglenes).resolve() / "gyoker"
        gyoker.mkdir()
        fa_epitese(gyoker)
        szuro_tabla = szurok(gyoker)
        for nev, relativis, szuro, ini in FORGATOKONYVEK:
            bejaras = _scan_tree_for_index if ini else scan_tree
            enabled_filetypes = None
            kikapcsolt = KIKAPCSOLT_CSOPORTOK.get(nev, ())
            if kikapcsolt:
                from picasapy.scanner.filetypes import DEFAULT_ENABLED_FILETYPES

                enabled_filetypes = DEFAULT_ENABLED_FILETYPES - set(kikapcsolt)
            adat = kimenet(
                bejaras(
                    gyoker / relativis,
                    name_filters=szuro_tabla[szuro],
                    enabled_filetypes=enabled_filetypes,
                ),
                gyoker,
            )
            sorok.append(
                f"    ({rust_szoveg(nev)}, {rust_szoveg(relativis)}, {rust_szoveg(szuro)}, "
                f"{'true' if ini else 'false'}, {rust_szoveg(adat)}),"
            )
    sorok.append("];")
    return "\n".join(sorok) + "\n"


def meres_almappak(picasapy_src: Path) -> str:
    sys.path.insert(0, str(picasapy_src))
    from picasapy.scanner.name_filters import NameFilters, default_name_filters
    from picasapy.scanner.walker import scan_tree

    logging.disable(logging.CRITICAL)
    munkafa = Path(__file__).resolve().parents[3]
    ideiglenes_gyoker = munkafa / ".tmp"
    ideiglenes_gyoker.mkdir(parents=True, exist_ok=True)
    sorok = ["const PICASAPY_ALMAPPAK_FA: &[(&str, &str, &str)] = &["]
    sorok += [
        f"    ({rust_szoveg(f)}, {rust_szoveg(u)}, {rust_szoveg(c)}),"
        for f, u, c in ALMAPPAK_FA
    ]
    sorok += [
        "];",
        "const PICASAPY_ALMAPPAK_MERES: &[(&str, &str, &str)] = &[",
    ]
    with tempfile.TemporaryDirectory(
        prefix="picarust-almappak-", dir=ideiglenes_gyoker
    ) as ideiglenes:
        gyoker = Path(ideiglenes).resolve() / "gyoker"
        gyoker.mkdir()
        almappak_fa_epitese(gyoker)
        otthon = gyoker / "otthon"
        otthon.mkdir()
        os.environ["HOME"] = str(otthon)
        szuro = default_name_filters()
        for nev, relativis in ALMAPPAK_FORGATOKONYVEK:
            adat = kimenet(scan_tree(gyoker / relativis, name_filters=szuro), gyoker)
            sorok.append(
                f"    ({rust_szoveg(nev)}, {rust_szoveg(relativis)}, {rust_szoveg(adat)}),"
            )
        utvonal_gyoker = gyoker / "felhasznalo"
        for nev in ("proc", "sys", "usr", "tmp"):
            (utvonal_gyoker / nev).mkdir(parents=True, exist_ok=True)
        celzott_szuro = NameFilters(
            path_prefix_filters=tuple(
                utvonal_gyoker / nev for nev in ("proc", "sys", "usr")
            )
        )
        sorok += [
            "];",
            "const PICASAPY_ALMAPPAK_UTVONAL_MERES: &[(&str, bool)] = &[",
        ]
        for utvonal in ALMAPPAK_UTVONALAK:
            kizart = szuro.is_path_excluded(utvonal)
            sorok.append(
                f"    ({rust_szoveg(utvonal)}, {'true' if kizart else 'false'}),"
            )
        for nev in ("proc", "sys", "usr", "tmp"):
            relativis = f"felhasznalo/{nev}"
            kizart = celzott_szuro.is_path_excluded(gyoker / relativis)
            sorok.append(
                f"    ({rust_szoveg(relativis)}, {'true' if kizart else 'false'}),"
            )
    sorok.append("];")
    return "\n".join(sorok) + "\n"


def main() -> int:
    if len(sys.argv) not in (2, 3) or (
        len(sys.argv) == 3 and sys.argv[2] != "--almappak-only"
    ):
        print(
            "Használat: meres_szabalyok.py <PicasaPy-src> [--almappak-only]",
            file=sys.stderr,
        )
        return 2
    picasapy_src = Path(sys.argv[1]).resolve()
    meres_kimenet = meres_almappak(picasapy_src) if len(sys.argv) == 3 else meres(picasapy_src)
    print(meres_kimenet, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
