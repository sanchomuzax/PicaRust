#!/usr/bin/env python3
"""A #332 lemezolvasójának PicasaPy-n futtatott mérése.

Három tábla készül, mind futtatásból:

- ``INI_ESETEK``: mit lát a PicasaPy ``open_with._ini`` olvasója egy társítási fájlból;
- ``TIPUSTABLA_ESETEK``: mit vesz fel a Python ``mimetypes`` egy ``mime.types`` fájlból;
- ``FA_FAJLOK`` és ``FA_EREDMENYEK``: egy teljes XDG-fán mit ad az ``apps_for_file``.

Futtatás a PicasaPy saját Python-környezetével, a repó gyökeréből::

    PICASAPY_ROOT=/ut/a/PicasaPy ~/Documents/PicasaPy/.venv/bin/python -B \\
        crates/pr-app/tests/megnyitas_ezzel_lemez_meres.py [--check]

Kapcsoló nélkül a ``tests/data/megnyitas_ezzel_lemez_meres.rs`` fájlt írja, ``--check``-kel csak
összeveti (eltérésnél 1 a kilépési kód). Programot nem indít, a PicasaPy fájljaihoz nem nyúl.
"""

from __future__ import annotations

import argparse
import difflib
import io
import mimetypes
import os
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

_GYOKER = Path(__file__).resolve().parents[3]
_IDEIGLENES = _GYOKER / ".tmp"
_TABLA = _GYOKER / "crates/pr-app/tests/data/megnyitas_ezzel_lemez_meres.rs"

INI_ESETEK: tuple[tuple[str, bytes], ...] = (
    ("alap", b"[Default Applications]\nimage/jpeg=a.desktop;b.desktop;\n"),
    ("kettospont_es_terkozok", b"[S]\n  Kulcs : v  \nk2   =   v2   \n"),
    ("megjegyzesek", b"# c\n; c2\n[S]\nk=v # nem megjegyzes\n  # behuzott\nk2=v2 ; ez is ertek\n"),
    ("szakasz_elotti_sor", b"k=v\n[S]\nk=v\n"),
    ("elvalaszto_nelkuli_sor", b"[S]\nk=v\nszoveg\n"),
    ("ures_kulcs", b"[S]\n=v\n"),
    ("ismetelt_szakasz_es_kulcs", b"[S]\nk=1\n[T]\nx=1\n[S]\nk=2\ny=3\n"),
    ("folytatosor", b"[S]\nk=a\n b\n\n c\nk2=d\n"),
    ("zaro_ures_sorok", b"[S]\nk=a\n\n\n"),
    ("megjegyzes_a_folytatasban", b"[S]\nk=a\n # c\n b\n"),
    ("behuzott_fejlec_folytatas", b"[S]\nk=v\n  [T]\nx=y\n"),
    ("behuzott_elso_kulcs", b"[S]\n    k=v\n    l=w\n"),
    ("alap_szakasz", b"[DEFAULT]\nx=1\ny=0\n[S]\ny=2\n"),
    ("fejlec_utani_szoveg", b"[S] ez meg\nk=v\n"),
    ("szogletes_a_nevben", b"[a]b]\nk=v\n"),
    ("ures_fejlec", b"[S]\n[]\n"),
    ("ures_ertek_es_egyenlosegjel", b"[S]\nk=\nl=a=b\nm:n=o\n"),
    ("kis_es_nagybetu", b"[s]\nKulcs=1\nkulcs=2\n[S]\nKulcs=3\n"),
    ("sorvegek", b"[S]\r\nk=v\r\nl=w\rm=x\n"),
    ("bom", b"\xef\xbb\xbf[S]\nk=v\n"),
    ("nem_utf8", b"[S]\nk=\xff\n"),
    ("ures_fajl", b""),
    ("csak_ekezetes", "[Szakasz név]\nkulcs ő=érték ű\n".encode()),
)

TIPUSTABLA_ESETEK: tuple[tuple[str, str], ...] = (
    ("alap", "image/x-egy egy ketto\n"),
    ("megjegyzes", "# image/x-nem nem\nimage/x-egy egy # nem kell ide\nimage/x-k fo#o #bar baz\n"),
    ("tipus_kiterjesztes_nelkul", "image/x-ures\n\n   \n"),
    ("tabulator_es_ismetles", "\timage/x-a\ttab\r\nimage/x-b tab\n"),
)

#: A próba XDG-fájának fájljai (a gyökérhez viszonyítva). A `/` végű bejegyzés mappa.
FA_FAJLOK: tuple[tuple[str, str], ...] = (
    ("ks/mimeapps.list", "[Default Applications]\nimage/jpeg=eog.desktop;\n"),
    ("kr1/mimeapps.list", "image/jpeg=rossz.desktop\n[Added Associations]\n"),
    ("kr2/mimeapps.list", "[Added Associations]\nimage/jpeg= kr2.desktop ;eog.desktop;\n"),
    ("as/applications/mimeapps.list", "[Default Applications]\nimage/x-proba=adat.desktop\n"
     "image/jpeg=adat.desktop\n"),
    ("ar1/applications/mimeinfo.cache", "[MIME Cache]\nimage/jpeg=cache1.desktop;eog.desktop;\n"),
    ("ar2/applications/mimeinfo.cache",
     "[MIME Cache]\nimage/jpeg=cache2.desktop;hianyzik.desktop;arnyek.desktop;"
     "mappa.desktop;al/mely.desktop;rejtett.desktop\n"),
    ("ar2/applications/eog.desktop",
     "[Desktop Entry]\nType=Application\nName=Nézegető\nExec=eog %U\n"),
    ("ar1/applications/kr2.desktop",
     "[Desktop Entry]\nType=Application\nName=Kr kettő\nName[hu]=Magyar név\nExec=kr2 %f\n"),
    ("as/applications/adat.desktop",
     "[Desktop Entry]\nType=Application\nName=Adat\nExec=adat\n"),
    ("ar1/applications/cache1.desktop",
     "[Desktop Entry]\nType=Application\nName=Egy\nExec=egy\n"),
    ("as/applications/cache2.desktop",
     "[Desktop Entry]\nType=Application\nName=Kettő\nExec=ketto\n"),
    ("ar2/applications/cache2.desktop",
     "[Desktop Entry]\nType=Application\nName=Nem ez\nExec=nem\n"),
    ("as/applications/arnyek.desktop", "nincs fejléc\n"),
    ("ar1/applications/arnyek.desktop",
     "[Desktop Entry]\nType=Application\nName=Elfedve\nExec=elfedve\n"),
    ("as/applications/mappa.desktop/", ""),
    ("ar1/applications/mappa.desktop",
     "[Desktop Entry]\nType=Application\nName=Mappa mögött\nExec=mogott\n"),
    ("ar1/applications/al/mely.desktop",
     "[Desktop Entry]\nType=Application\nName=Mélyen\nExec=mely\n"),
    ("ar1/applications/rejtett.desktop",
     "[Desktop Entry]\nType=Application\nName=Rejtett\nExec=r\nNoDisplay=true\n"),
    ("ar1/applications/rossz.desktop",
     "[Desktop Entry]\nType=Application\nName=Rossz\nExec=rossz\n"),
    ("mime.types", "image/x-proba prb\n"),
)

FA_KEPEK = ("kep.jpg", "KEP.JPG", "kep.prb", "kep.png", "kep.ismeretlen", "kep")
FA_NYELV = "hu_HU.UTF-8"


def kodol(szoveg: str) -> str:
    jelek = []
    for jel in szoveg:
        if jel in ('"', "\\"):
            jelek.append("\\" + jel)
        elif jel == "\n":
            jelek.append("\\n")
        elif jel == "\r":
            jelek.append("\\r")
        elif jel == "\t":
            jelek.append("\\t")
        elif not jel.isprintable():
            jelek.append(f"\\u{{{ord(jel):x}}}")
        else:
            jelek.append(jel)
    return '"' + "".join(jelek) + '"'


def bajtok(adat: bytes) -> str:
    return 'b"' + "".join(
        {10: "\\n", 13: "\\r", 9: "\\t", 34: '\\"', 92: "\\\\"}.get(b)
        or (chr(b) if 32 <= b < 127 else f"\\x{b:02x}")
        for b in adat
    ) + '"'


def par_lista(parok) -> str:
    return "&[" + ", ".join(f"({kodol(a)}, {kodol(b)})" for a, b in parok) + "]"


def ini_tabla(open_with, munka: Path) -> str:
    sorok = []
    for nev, tartalom in INI_ESETEK:
        fajl = munka / f"{nev}.ini"
        fajl.write_bytes(tartalom)
        olvaso = open_with._ini(fajl)
        if olvaso is None:
            eredmeny = "None"
        else:
            szakaszok = ", ".join(
                f"({kodol(szakasz)}, {par_lista(sorted(olvaso[szakasz].items()))})"
                for szakasz in sorted(olvaso.sections())
            )
            eredmeny = f"Some(&[{szakaszok}])"
        sorok.append(f"    ({kodol(nev)}, {bajtok(tartalom)}, {eredmeny}),")
    return (
        "/// (név, a fájl bájtjai, a PicasaPy olvasata: szakaszok és párok; `None`: kimarad)\n"
        "pub(super) const INI_ESETEK: &[IniEset] = &[\n" + "\n".join(sorok) + "\n];\n"
    )


def tipus_tabla() -> str:
    sorok = []
    for nev, tartalom in TIPUSTABLA_ESETEK:
        db = mimetypes.MimeTypes()
        db.types_map = ({}, {})
        db.types_map_inv = ({}, {})
        db.readfp(io.StringIO(tartalom, newline=None))
        parok = sorted((veg.removeprefix("."), tipus) for veg, tipus in db.types_map[True].items())
        sorok.append(f"    ({kodol(nev)}, {kodol(tartalom)}, {par_lista(parok)}),")
    return (
        "/// (név, a `mime.types` tartalma, a felvett (kiterjesztés, típus) párok)\n"
        "pub(super) const TIPUSTABLA_ESETEK: &[TipusEset] = &[\n" + "\n".join(sorok) + "\n];\n"
    )


def fa_epit(gyoker: Path) -> None:
    for ut, tartalom in FA_FAJLOK:
        cel = gyoker / ut
        if ut.endswith("/"):
            cel.mkdir(parents=True, exist_ok=True)
        else:
            cel.parent.mkdir(parents=True, exist_ok=True)
            cel.write_text(tartalom, encoding="utf-8")


def fa_tablak(open_with, gyoker: Path) -> str:
    fa_epit(gyoker)
    os.environ["XDG_CONFIG_HOME"] = str(gyoker / "ks")
    os.environ["XDG_CONFIG_DIRS"] = f"{gyoker / 'kr1'}::{gyoker / 'kr2'}"
    os.environ["XDG_DATA_HOME"] = str(gyoker / "as")
    os.environ["XDG_DATA_DIRS"] = f"{gyoker / 'ar1'}:{gyoker / 'ar2'}"
    os.environ["LANG"] = FA_NYELV
    mimetypes.init([str(gyoker / "mime.types")])
    sorok = []
    for kep in FA_KEPEK:
        programok = open_with.apps_for_file(gyoker / kep)
        elemek = ", ".join(
            f"({kodol(p.app_id)}, {kodol(p.name)}, {kodol(p.exec_line)})" for p in programok
        )
        sorok.append(f"    ({kodol(kep)}, &[{elemek}]),")
    fajlok = "\n".join(f"    ({kodol(ut)}, {kodol(tartalom)})," for ut, tartalom in FA_FAJLOK)
    return (
        "/// A próba XDG-fája; a `/` végű bejegyzés mappa.\n"
        f"pub(super) const FA_FAJLOK: &[(&str, &str)] = &[\n{fajlok}\n];\n\n"
        f"pub(super) const FA_NYELV: &str = {kodol(FA_NYELV)};\n\n"
        "/// (kép, a PicasaPy `apps_for_file` listája: azonosító, név, `Exec`)\n"
        "pub(super) const FA_EREDMENYEK: &[FaEset] = &[\n" + "\n".join(sorok) + "\n];\n"
    )


def rust_fajl(picasapy: Path, munka: Path) -> str:
    sys.path.insert(0, str(picasapy / "src"))
    from picasapy.fileops import open_with

    def tilos(*_args, **_kwargs):
        raise RuntimeError("a mérő nem indít programot")

    open_with._popen = tilos
    fejlec = (
        "// GENERÁLT FÁJL, kézzel ne szerkeszd: tests/megnyitas_ezzel_lemez_meres.py\n\n"
        "pub(super) type Parok = &'static [(&'static str, &'static str)];\n"
        "pub(super) type IniEset = (\n"
        "    &'static str,\n"
        "    &'static [u8],\n"
        "    Option<&'static [(&'static str, Parok)]>,\n"
        ");\n"
        "pub(super) type TipusEset = (&'static str, &'static str, Parok);\n"
        "pub(super) type FaEset = (\n"
        "    &'static str,\n"
        "    &'static [(&'static str, &'static str, &'static str)],\n"
        ");\n"
    )
    ini_resz = ini_tabla(open_with, munka)
    tipus_resz = tipus_tabla()
    fa_resz = fa_tablak(open_with, munka / "fa")
    return "\n".join([fejlec, ini_resz, tipus_resz, fa_resz])


def main() -> int:
    elemzo = argparse.ArgumentParser(description=__doc__)
    elemzo.add_argument("--check", action="store_true", help="csak összevetés")
    kapcsolok = elemzo.parse_args()
    picasapy = Path(os.environ["PICASAPY_ROOT"])
    _IDEIGLENES.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=_IDEIGLENES) as munka:
        uj = rust_fajl(picasapy, Path(munka))
    if not kapcsolok.check:
        _TABLA.write_text(uj, encoding="utf-8")
        print(f"kiírva: {_TABLA.relative_to(_GYOKER)}")
        return 0
    regi = _TABLA.read_text(encoding="utf-8")
    if regi == uj:
        print("egyezik")
        return 0
    sys.stdout.writelines(
        difflib.unified_diff(regi.splitlines(True), uj.splitlines(True), "meglévő", "mért")
    )
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
