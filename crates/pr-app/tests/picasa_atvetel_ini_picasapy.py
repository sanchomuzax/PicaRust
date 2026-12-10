#!/usr/bin/env python3
"""A #408 .picasa.ini-atvetel PicasaPy-oldala: futtatja a valodi db3-importot a merominta ellen.

Felepiti a PicaRust-teszt db3-mintajat (ugyanazok a bajtok, rogzitett fotogyokerrel), lefuttatja a
PicasaPy `beolvas_db3` + `rekordokat_atvesz` lancat, es Rust merotablat ir. A kontaktazonosito
veletlen, ezert a kimenetben `<ID>` jeloli.

Hasznalat (a PicasaPy venv Pythonjaval)::

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=~/.local/share/picarust-merce/picasapy/src \
      ~/Documents/PicasaPy/.venv/bin/python crates/pr-app/tests/picasa_atvetel_ini_picasapy.py \
      > crates/pr-app/tests/data/picasa_atvetel_ini_mintak.rs
"""

from __future__ import annotations

import os
import re
import struct
import tempfile
import time
from pathlib import Path

os.environ["TZ"] = "UTC"
time.tzset()

from picasapy.pmpimport.db3_atvetel import rekordokat_atvesz  # noqa: E402
from picasapy.pmpimport.importer import beolvas_db3  # noqa: E402
from picasapy.pmpimport.remap import alapertelmezett_lekepezes  # noqa: E402
from picasapy.pmpimport.videodatum import atveendo_datum  # noqa: E402

MERO_GYOKER = "/mero/fotok"
CREATION = 132_537_600_000_000_000
MODIFIED = 132_537_700_000_000_000
U32_MAX = 0xFFFFFFFF


def oszlop(tipus: int, ertekek: list[bytes]) -> bytes:
    adat = struct.pack("<IHHIHHI", 0x3FCCCCCD, tipus, 0x1332, 2, tipus, 0x1332, len(ertekek))
    for ertek in ertekek:
        adat += ertek
        if tipus in (0x00, 0x06):
            adat += b"\0"
    return adat


def minta_fajlok(gyoker: str) -> dict[str, bytes]:
    windows_gyoker = "Z:\\" + gyoker.lstrip("/").replace("/", "\\")
    sorok = [
        (windows_gyoker, U32_MAX, 1, 1),
        ("a.jpg", 0, 2, 1),
        ("b.jpg", 0, 2, 1),
        ("D:\\masik\\c.jpg", U32_MAX, 2, 1),
        ("c.mp4", 0, 3, 1),
    ]
    thumb = struct.pack("<II", 0x40466666, len(sorok))
    for nev, szulo, fajta, ervenyes in sorok:
        thumb += nev.encode() + b"\0"
        thumb += struct.pack("<QQIIBBI", CREATION, MODIFIED, 0, fajta, 0, ervenyes, szulo)
    fajlok = {"thumbindex.db": thumb}
    for nev, ertekek, tipus in (
        ("caption", ["", "Tópart", "", "kívül", ""], 0x00),
        ("tags", ["", "tópart, nyaralás", "", "", ""], 0x06),
        ("geoview", ["", "x", "", "", ""], 0x00),
        ("deferredregion", ["", "rect64(1234567890abcdef),Kiss Anna;", "", "", ""], 0x00),
    ):
        fajlok[f"imagedata_{nev}.pmp"] = oszlop(tipus, [e.encode() for e in ertekek])
    for nev, ertekek in (
        ("lat", [0.0, 47.4979, 0.0, 0.0, 0.0]),
        ("long", [0.0, 19.0402, 0.0, 0.0, 0.0]),
    ):
        fajlok[f"imagedata_{nev}.pmp"] = oszlop(0x02, [struct.pack("<d", e) for e in ertekek])
    return fajlok


def futtat(bemeneti_ini: str | None, futasok: int) -> tuple[str, list, str]:
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as tmp:
        tmp = Path(tmp)
        fotok = tmp / "fotok"
        db3 = tmp / "Picasa2"
        fotok.mkdir()
        db3.mkdir()
        # a PicasaPy-leképezés Z:\ -> / : a mintát a valódi, ideiglenes mappa útjára írjuk
        for nev, bajtok in minta_fajlok(str(fotok)).items():
            (db3 / nev).write_bytes(bajtok)
        if bemeneti_ini is not None:
            (fotok / ".picasa.ini").write_bytes(bemeneti_ini.encode())
        remapper = alapertelmezett_lekepezes()
        jelentesek = []
        rekordok = ()
        for _ in range(futasok):
            beolvasas = beolvas_db3(db3, remapper)
            rekordok = beolvasas.rekordok
            jelentes = rekordokat_atvesz(rekordok, backup=False)
            jelentesek.append(
                (jelentes.mappak, jelentes.sorrend, jelentes.kulcsszo, jelentes.hely,
                 jelentes.arc, jelentes.kihagyott)
            )
        ini = (fotok / ".picasa.ini").read_bytes().decode()
        video = [atveendo_datum(r) for r in rekordok if atveendo_datum(r)]
        assert len(video) == 1, video
        szoveg = ini.replace(str(fotok), "<FOTOK>")
        return re.sub(r"(?m)^([0-9a-f]+)=Kiss Anna;;$", "<ID>=Kiss Anna;;", szoveg), jelentesek, video[0]


def hexa(szoveg: str) -> str:
    return szoveg.encode().hex()


def main() -> None:
    print("// Futtatott PicasaPy-kimenet; a mérőszkript újragenerálja.")
    print(f'const MERO_GYOKER: &str = "{MERO_GYOKER}";')
    print("const MINTA_FAJLOK: &[(&str, &str)] = &[")
    for nev, bajtok in minta_fajlok(MERO_GYOKER).items():
        print(f'    ("{nev}", "{bajtok.hex()}"),')
    print("];")
    esetek = (
        ("elso_es_masodik", None, 2),
        ("meglevo_kulcsszo_vedett", "[a.jpg]\nkeywords=regi\n", 1),
    )
    print("const ESETEK: &[Eset] = &[")
    for nev, ini_be, futasok in esetek:
        ini, jelentesek, video = futtat(ini_be, futasok)
        # A kontaktazonosító a faces= sorban is szerepel: a <ID> jelöli.
        azonosito = re.search(r"faces=rect64\([0-9a-f]+\),([0-9a-f]+)", ini)
        if azonosito:
            ini = ini.replace(azonosito.group(1), "<ID>")
        bemenet = "None" if ini_be is None else f'Some("{hexa(ini_be)}")'
        jel = ", ".join("[" + ", ".join(map(str, j)) + "]" for j in jelentesek)
        print(
            f'    Eset {{ nev: "{nev}", bemenet: {bemenet}, ini: "{hexa(ini)}", '
            f'jelentesek: &[{jel}] }}, // a videó dátuma UTC-n: {video}'
        )
    print("];")


main()
