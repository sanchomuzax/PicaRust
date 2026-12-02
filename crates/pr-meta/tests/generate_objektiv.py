#!/usr/bin/env python3
"""A pr-meta objektívnév-feloldójának mérőszkriptje (PicaRust #220).

A PicasaPy `metadata/objektiv.py` függvényeit LEFUTTATJA, és a kimenetükből állítja elő a
Rust-forrásokat: a beágyazott táblát (`tabla.rs`) és az elvárt értékeket (`elvart_*.rs`).
Elvárt érték kézzel nem kerül a fájlokba: minden érték futtatott PicasaPy-kimenet.

Futtatás a munkafa gyökeréből (a PICASAPY_SRC a PicasaPy `src` könyvtára, csak olvassuk):

    PICASAPY_SRC="$PICASAPY_SRC" python3 crates/pr-meta/tests/generate_objektiv.py <mód>
    PICASAPY_SRC="$PICASAPY_SRC" python3 crates/pr-meta/tests/generate_objektiv.py --ir
    PICASAPY_SRC="$PICASAPY_SRC" python3 crates/pr-meta/tests/generate_objektiv.py --ellenoriz
    PICASAPY_SRC="$PICASAPY_SRC" python3 crates/pr-meta/tests/generate_objektiv.py --statisztika

Módok: tabla, canon, nikon, canon_leiras, nikon_leiras, tartalek (a kimenet a szabványos
kimenetre megy). Az `--ir` mind a hat fájlt a helyére írja, az `--ellenoriz` bájtra összeveti
őket a lemezen levőkkel (eltérésnél nem nulla kilépési kóddal áll meg).

A szkript nem hagy ideiglenes fájlt és `__pycache__`-t (a bájtkód írása ki van kapcsolva), és a
PicasaPy forrásfáját nem módosítja. Egy generált fájl legfeljebb 800 sor lehet. A részek az
`objektiv_meres_*.py` modulokban vannak (közös, canon, nikon, tartalek).
"""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True  # a segédmodulok importja ELŐTT: nem keletkezik `__pycache__`

from pathlib import Path

import objektiv_meres_kozos as kozos
from objektiv_meres_canon import canon_forras, canon_leiras_forras, tabla_forras
from objektiv_meres_nikon import nikon_forras, nikon_leiras_forras
from objektiv_meres_tartalek import tartalek_forras

GYOKER = Path(__file__).resolve().parents[3]
CEL = GYOKER / "crates" / "pr-meta" / "src" / "objektiv"
ELOALLITOK = {
    "tabla": tabla_forras,
    "canon": canon_forras,
    "nikon": nikon_forras,
    "canon_leiras": canon_leiras_forras,
    "nikon_leiras": nikon_leiras_forras,
    "tartalek": tartalek_forras,
}


def fo(argv: list[str]) -> int:
    if len(argv) != 2 or (argv[1] not in ELOALLITOK and argv[1] not in ("--ir", "--ellenoriz", "--statisztika")):
        sys.stderr.write(__doc__ or "")
        return 2
    modul = kozos.betolt_modul()
    kapcsolo = argv[1]
    if kapcsolo in ELOALLITOK:
        sys.stdout.write(ELOALLITOK[kapcsolo](modul))
        return 0
    szovegek = {nev: elo(modul) for nev, elo in ELOALLITOK.items()}
    if kapcsolo == "--ir":
        for nev, szoveg in szovegek.items():
            (CEL / kozos.FAJLOK[nev]).write_text(szoveg, encoding="utf-8", newline="\n")
        return 0
    if kapcsolo == "--statisztika":
        for nev, szam in sorted(kozos.STAT.items()):
            sys.stdout.write(f"{nev}: {szam}\n")
        for nev, szoveg in szovegek.items():
            sys.stdout.write(f"{kozos.FAJLOK[nev]}: {szoveg.count(chr(10))} sor\n")
        return 0
    eltero = [
        kozos.FAJLOK[n]
        for n, szoveg in szovegek.items()
        if not (CEL / kozos.FAJLOK[n]).is_file() or (CEL / kozos.FAJLOK[n]).read_bytes() != szoveg.encode("utf-8")
    ]
    if eltero:
        sys.stderr.write("Nem egyezik a generátor kimenetével: " + ", ".join(eltero) + "\n")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(fo(sys.argv))
