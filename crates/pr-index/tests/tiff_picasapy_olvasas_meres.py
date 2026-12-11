#!/usr/bin/env python3
"""A PicasaPy tényleges TIFF-metaadat-olvasását méri (#430).

Minden mintára kiírja a bájtokat, a PicasaPy által olvasott mennyiséget (a
pufferelt olvasó alatti nyers olvasások összege) és a kiolvasott mezőket. A
Rust-próba (`kepek/tesztek/tiff.rs`) ugyanezeket a bájtokat olvassa, és a mért
értékeket várja: elvárt érték nem származik levezetésből.
"""

from __future__ import annotations

import argparse
import builtins
import io
import struct
import sys
import tempfile
import warnings
from pathlib import Path
from typing import NamedTuple

GYOKER = Path(__file__).resolve().parents[3]
PICASAPY = Path.home() / ".local/share/picarust-merce/picasapy"
KIMENET = Path(__file__).with_name("data") / "tiff_picasapy_olvasas_meres.tsv"
NAGY_FAJL = 32 * 1024 * 1024
KEPADAT_HELYE = 4096
NAGY_BLOKK = 1024 * 1024

SHORT, LONG, RATIONAL, ASCII, SBYTE, SSHORT, SLONG, IFD, LONG8 = 3, 4, 5, 2, 6, 8, 9, 13, 16
UNDEFINED = 7
EGESZ_FORMATUM = {3: "H", 4: "L", 6: "b", 8: "h", 9: "l", 13: "L", 16: "Q"}
DATUM = b"2026:12:10 12:34:56\0"
IPTC = b"\x1c\x02x\0\x04TIFF"


class Mezo(NamedTuple):
    cimke: int
    tipus: int
    darab: int
    # bájtok, vagy "exif"/"gps" (al-IFD-mutató), vagy ("tul"|"hely", eltolás)
    adat: object


def _egesz(little: bool, tipus: int, *ertekek: int) -> bytes:
    rend = "<" if little else ">"
    return struct.pack(rend + EGESZ_FORMATUM[tipus] * len(ertekek), *ertekek)


def kep_mezok(little: bool) -> list[Mezo]:
    """A Pillow megnyitásához kellő három mező: méret és csíkeltolás."""
    return [
        Mezo(256, LONG, 1, _egesz(little, LONG, 3)),
        Mezo(257, LONG, 1, _egesz(little, LONG, 2)),
        Mezo(273, LONG, 1, _egesz(little, LONG, 8)),
    ]


def exif_mezok() -> list[Mezo]:
    return [Mezo(36867, ASCII, len(DATUM), DATUM)]


def gps_mezok(little: bool) -> list[Mezo]:
    rend = "<" if little else ">"
    szelesseg = struct.pack(rend + "6L", 47, 1, 30, 1, 0, 1)
    hosszusag = struct.pack(rend + "6L", 19, 1, 0, 1, 0, 1)
    return [
        Mezo(1, ASCII, 2, b"N\0"),
        Mezo(2, RATIONAL, 3, szelesseg),
        Mezo(3, ASCII, 2, b"E\0"),
        Mezo(4, RATIONAL, 3, hosszusag),
    ]


def mutato(cimke: int, tipus: int, cel: str) -> Mezo:
    return Mezo(cimke, tipus, 1, cel)


def _ifd_hossz(darab: int, big: bool) -> int:
    return (8 + 20 * darab + 8) if big else (2 + 12 * darab + 4)


def epit(
    ifd0: list[Mezo],
    *,
    little: bool = True,
    big: bool = False,
    csonka: str | None = None,
    hatso: tuple[int, ...] = (),
) -> bytes:
    """Fejléc, Exif-IFD, GPS-IFD, IFD0, külső adatok.

    `csonka`: "tabla" egy csonka bejegyzést ígér az IFD0 végén, "kovetkezo" a
    következő-IFD mutatót hagyja el; ilyenkor az IFD0 a fájl végére kerül.
    `hatso`: ezeknek a címkéknek a külső adata a fájl legvégére kerül.
    """
    rend = "<" if little else ">"
    fej_hossz = 16 if big else 8
    inline = 8 if big else 4
    exif, gps = exif_mezok(), gps_mezok(little)
    exif_hely = fej_hossz
    gps_hely = exif_hely + _ifd_hossz(len(exif), big)
    ifd0_hely = gps_hely + _ifd_hossz(len(gps), big)
    celok = {"exif": exif_hely, "gps": gps_hely}

    adat_kezdet = ifd0_hely
    if csonka is None:
        adat_kezdet += _ifd_hossz(len(ifd0), big)
    kulso = bytearray()
    vegre: list[tuple[int, bytes]] = []

    def tabla(mezok: list[Mezo]) -> list[bytearray]:
        sorok = []
        for m in mezok:
            if isinstance(m.adat, str):
                adat = _egesz(little, m.tipus, celok[m.adat])
            else:
                adat = m.adat
            fej = struct.pack(rend + ("HHQ" if big else "HHL"), m.cimke, m.tipus, m.darab)
            if isinstance(adat, tuple):
                # ("tul"|"hely", eltolás): csak a mutató kerül a mintába.
                ertek = struct.pack(rend + ("Q" if big else "L"), adat[1])
            elif len(adat) <= inline:
                ertek = adat.ljust(inline, b"\0")
            elif m.cimke in hatso:
                ertek = b"\0" * inline
                vegre.append((m.cimke, adat))
            else:
                hely = adat_kezdet + len(kulso)
                kulso.extend(adat)
                ertek = struct.pack(rend + ("Q" if big else "L"), hely)
            sorok.append(bytearray(fej + ertek))
        return sorok

    def lezart(mezok: list[Mezo], sorok: list[bytearray]) -> bytes:
        szam = struct.pack(rend + ("Q" if big else "H"), len(mezok))
        return szam + b"".join(sorok) + struct.pack(rend + ("Q" if big else "L"), 0)

    exif_sorok = tabla(exif)
    gps_sorok = tabla(gps)
    ifd0_sorok = tabla(ifd0)
    kulso_veg = adat_kezdet + len(kulso)
    for cimke, adat in vegre:
        sor = next(s for s in ifd0_sorok if struct.unpack(rend + "H", s[:2])[0] == cimke)
        sor[-inline:] = struct.pack(rend + ("Q" if big else "L"), kulso_veg)
        kulso.extend(adat)
        kulso_veg += len(adat)

    magia = b"II" if little else b"MM"
    if big:
        fejlec = magia + struct.pack(rend + "HHHQ", 43, 8, 0, 0)
    else:
        fejlec = magia + struct.pack(rend + "HL", 42, 0)
    exif_blokk = lezart(exif, exif_sorok)
    gps_blokk = lezart(gps, gps_sorok)

    if csonka is None:
        ifd0_blokk = lezart(ifd0, ifd0_sorok)
        torzs = exif_blokk + gps_blokk + ifd0_blokk + bytes(kulso)
        ifd0_eltolas = ifd0_hely
    else:
        eloszor = exif_blokk + gps_blokk + bytes(kulso)
        ifd0_eltolas = fej_hossz + len(eloszor)
        darab = len(ifd0) + (1 if csonka == "tabla" else 0)
        reszleges = b"\x12\x01" if csonka == "tabla" else b""
        szam = struct.pack(rend + ("Q" if big else "H"), darab)
        torzs = eloszor + szam + b"".join(ifd0_sorok) + reszleges

    minta = bytearray(fejlec + torzs)
    if big:
        minta[8:16] = struct.pack(rend + "Q", ifd0_eltolas)
    else:
        minta[4:8] = struct.pack(rend + "L", ifd0_eltolas)
    return bytes(minta)


def nagy_minta() -> bytes:
    """4 KiB-os fejlécű TIFF nagy, nem használt SubIFD- és oldaladattal.

    A mérés 32 MiB-ra egészíti ki nullákkal.
    """
    fejlec = bytearray(KEPADAT_HELYE)
    fejlec[:8] = b"II*\0" + struct.pack("<L", 8)

    def sor(cimke: int, tipus: int, darab: int, ertek: int) -> bytes:
        return struct.pack("<HHLL", cimke, tipus, darab, ertek)

    def tabla(hely: int, sorok: list[bytes], kovetkezo: int) -> None:
        adat = struct.pack("<H", len(sorok)) + b"".join(sorok)
        adat += struct.pack("<L", kovetkezo)
        fejlec[hely : hely + len(adat)] = adat

    tabla(
        8,
        [
            sor(256, LONG, 1, 4096),
            sor(257, LONG, 1, 2730),
            sor(258, SHORT, 3, 300),
            sor(259, SHORT, 1, 1),
            sor(262, SHORT, 1, 2),
            sor(273, LONG, 1, KEPADAT_HELYE),
            sor(277, SHORT, 1, 3),
            sor(278, LONG, 1, 2730),
            sor(279, LONG, 1, 4096 * 2730 * 3),
            sor(330, LONG, 1, 1024),
            sor(33723, UNDEFINED, len(IPTC), 900),
            sor(34665, LONG, 1, 256),
            sor(34853, LONG, 1, 512),
        ],
        2048,
    )
    fejlec[300:306] = struct.pack("<3H", 8, 8, 8)
    tabla(256, [sor(36867, ASCII, len(DATUM), 600)], 0)
    fejlec[600 : 600 + len(DATUM)] = DATUM
    tabla(
        512,
        [
            sor(1, ASCII, 2, 0x004E),
            sor(2, RATIONAL, 3, 650),
            sor(3, ASCII, 2, 0x0045),
            sor(4, RATIONAL, 3, 674),
        ],
        0,
    )
    fejlec[650:698] = struct.pack("<12L", 47, 1, 30, 1, 0, 1, 19, 1, 0, 1, 0, 1)
    fejlec[900 : 900 + len(IPTC)] = IPTC
    tabla(1024, [sor(0xC001, 1, 2 * NAGY_BLOKK, NAGY_BLOKK)], 0)
    tabla(2048, [sor(0xC002, 1, 2 * NAGY_BLOKK, 4 * NAGY_BLOKK)], 0)
    return bytes(fejlec)


def mintak() -> dict[str, tuple[bytes, int]]:
    """Név -> (bájtok, a fájl teljes mérete: a végén nullákkal kiegészítve)."""
    kicsik = _kis_mintak()
    eredmeny = {nev: (bajtok, len(bajtok)) for nev, bajtok in kicsik.items()}
    eredmeny["nagy_fajl"] = (nagy_minta(), NAGY_FAJL)
    # A fájlon túli mező után egy 1 MiB-os adatblokk: a Pillow nem jut el odáig.
    megall = kep_mezok(True) + [
        Mezo(282, RATIONAL, 1, ("tul", NAGY_FAJL)),
        Mezo(33723, UNDEFINED, NAGY_BLOKK, ("hely", 4096)),
    ]
    eredmeny["megallas_nagy_blokk_elott"] = (epit(megall), 4096 + NAGY_BLOKK)
    # A fájlon belül, de a 16 MiB-os megtartási korláton túl tárolt érték (a
    # fájl végére fűzött XMP) után álló GPS-mutatót a Pillow még olvassa.
    korlaton_tul = kep_mezok(True) + [
        mutato(34665, LONG, "exif"),
        Mezo(700, 1, 64, ("hely", 20 * NAGY_BLOKK)),
        mutato(34853, LONG, "gps"),
    ]
    eredmeny["korlaton_tuli_ertek"] = (epit(korlaton_tul), 21 * NAGY_BLOKK)
    return eredmeny


def _kis_mintak() -> dict[str, bytes]:
    eredmeny: dict[str, bytes] = {}
    for little, rend_nev in ((True, "le"), (False, "be")):
        teljes = kep_mezok(little) + [
            Mezo(274, SHORT, 1, _egesz(little, SHORT, 6)),
            Mezo(33723, UNDEFINED, len(IPTC), IPTC),
            mutato(34665, LONG, "exif"),
            mutato(34853, LONG, "gps"),
        ]
        eredmeny[f"teljes_{rend_nev}"] = epit(teljes, little=little)
        for tipus in (SHORT, LONG, SBYTE, SSHORT, SLONG, IFD, LONG8):
            mezok = kep_mezok(little) + [
                mutato(34665, tipus, "exif"),
                mutato(34853, tipus, "gps"),
            ]
            eredmeny[f"mutato_{tipus}_{rend_nev}"] = epit(mezok, little=little)

    alap = kep_mezok(True)
    mutatok = [mutato(34665, LONG, "exif"), mutato(34853, LONG, "gps")]
    eredmeny["bigtiff_teljes"] = epit(
        alap + [Mezo(33723, UNDEFINED, len(IPTC), IPTC)] + mutatok, big=True
    )
    eredmeny["csonka_tabla"] = epit(alap + mutatok, csonka="tabla")
    eredmeny["csonka_kovetkezo"] = epit(alap + mutatok, csonka="kovetkezo")
    eredmeny["csonka_tabla_gps_nelkul"] = epit(alap + mutatok[:1], csonka="tabla")
    # SubIFD-lista (három eltolás) a fájl legvégén, utána a többi mező.
    al_ifd = Mezo(330, LONG, 3, struct.pack("<3L", 8, 8, 8))
    eredmeny["al_ifd_lista_a_vegen"] = epit(
        alap + [al_ifd, Mezo(33723, UNDEFINED, len(IPTC), IPTC)] + mutatok,
        hatso=(330,),
    )
    tul = Mezo(282, RATIONAL, 1, ("tul", 1 << 20))
    eredmeny["kulso_adat_a_fajlon_tul"] = epit(
        alap + [tul, Mezo(33723, UNDEFINED, len(IPTC), IPTC)] + mutatok
    )
    eredmeny["ismeretlen_tipus"] = epit(alap + [Mezo(282, 99, 1, b"\0")] + mutatok)
    eredmeny["nincs_csik"] = epit(alap[:2] + mutatok)
    eredmeny["csonka_tabla_csik_nelkul"] = epit(alap[:2], csonka="tabla")
    return eredmeny


class SzamlaltFajl(io.RawIOBase):
    """A pufferelt olvasó által a nyers fájltól kért bájtokat számolja."""

    def __init__(self, fajl: io.FileIO, szamlalo: list[int]) -> None:
        super().__init__()
        self._fajl = fajl
        self._szamlalo = szamlalo

    def readinto(self, cel) -> int:
        meret = self._fajl.readinto(cel)
        self._szamlalo[0] += meret
        return meret

    def readable(self) -> bool:
        return True

    def seekable(self) -> bool:
        return True

    def seek(self, hely: int, whence: int = io.SEEK_SET) -> int:
        return self._fajl.seek(hely, whence)

    def tell(self) -> int:
        return self._fajl.tell()

    def fileno(self) -> int:
        return self._fajl.fileno()

    def close(self) -> None:
        self._fajl.close()
        super().close()


def _szamlalva(olvas, ut: Path):
    """Lefuttatja az `olvas(ut)` hívást, és számolja a `ut`-ból olvasott bájtokat."""
    szamlalo = [0]
    valodi_open = builtins.open

    def szamlalt_open(fajl, mod="r", *args, **kwargs):
        if isinstance(fajl, (str, Path)) and Path(fajl) == ut and "r" in mod:
            nyers = SzamlaltFajl(io.FileIO(fajl, "r"), szamlalo)
            return io.BufferedReader(nyers, io.DEFAULT_BUFFER_SIZE)
        return valodi_open(fajl, mod, *args, **kwargs)

    builtins.open = szamlalt_open
    try:
        adat = olvas(ut)
    finally:
        builtins.open = valodi_open
    return adat, szamlalo[0]


def _meres(picasapy: Path, mappa: Path) -> list[str]:
    sys.path.insert(0, str(picasapy / "src"))
    from picasapy.metadata.reader import read_file_metadata

    def szoveg(ertek: object) -> str:
        return "" if ertek is None else str(ertek)

    sorok = [
        "nev\thex\tfajl_meret\tolvasott\tszelesseg\tmagassag\ttajolas\t"
        "datum\tfelirat\tszel_fok\thossz_fok"
    ]
    for nev, (bajtok, fajl_meret) in mintak().items():
        ut = mappa / f"{nev}.tif"
        with ut.open("wb") as fajl:
            fajl.write(bajtok)
            fajl.truncate(fajl_meret)
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            adat, olvasott = _szamlalva(read_file_metadata, ut)
        if olvasott == 0:
            raise RuntimeError(f"{nev}: a számláló nem látott olvasást")
        mezok = (
            nev, bajtok.hex(), fajl_meret, olvasott, adat.width, adat.height,
            adat.orientation, adat.taken_at, adat.caption, adat.latitude,
            adat.longitude,
        )
        sorok.append("\t".join(szoveg(m) for m in mezok))
    return sorok


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=PICASAPY)
    parser.add_argument("--kimenet", type=Path, default=KIMENET)
    args = parser.parse_args()
    if not args.picasapy.is_dir():
        parser.error(f"nem található a mérési PicasaPy: {args.picasapy}")
    munkagyoker = GYOKER / ".tmp"
    munkagyoker.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="tiff-mintak-", dir=munkagyoker) as temp:
        sorok = _meres(args.picasapy, Path(temp))
    args.kimenet.parent.mkdir(parents=True, exist_ok=True)
    args.kimenet.write_text("\n".join(sorok) + "\n", encoding="utf-8")
    for sor in sorok:
        nev, _hex, *tobbi = sor.split("\t")
        print(nev, *tobbi, sep="\t")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
