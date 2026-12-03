"""PNG-esetek a Pillow `getexif()` útjára a mérőszkripthez (PicaRust #244).

A `str` típusú `info["xmp"]` (`xmp` kulcsú szövegdarab) mellett a Pillow a tájolást bájtmintával
keresi, és `TypeError`-t dob, ha az EXIF-ben nincs tájolás, és az `XML:com.adobe.xmp` érték sem áll
rendelkezésre. Az esetek ennek a feltételnek a határait mérik, az első `IDAT` utáni darabokkal együtt
(azokat a `getexif()` hívta `load()` olvassa be).
"""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True

import struct

from xmp_meres_kepek import KepEset, _text, _xmp, _ztxt
from xmp_meres_kozos import (
    PNG_XMP_KULCS,
    alap_png,
    png_darab,
    png_elso_idat,
    png_idat_elott,
    png_iend_elott,
    png_itxt,
    png_itxt_adat,
)

_TAJOLAS = 0x0112


def _bejegyzes(cimke: int, tipus: int, darab: int, ertek: bytes = b"\x00\x06\x00\x00") -> bytes:
    return struct.pack(">HHI", cimke, tipus, darab) + ertek


def _tiff(*bejegyzesek: bytes, szamlalo: int | None = None, kovetkezo: bytes = b"\0\0\0\0",
          veg: bytes = b"") -> bytes:
    darab = len(bejegyzesek) if szamlalo is None else szamlalo
    return b"MM\x00*\x00\x00\x00\x08" + struct.pack(">H", darab) + b"".join(bejegyzesek) + kovetkezo + veg


def _kis_tiff(cimke: int) -> bytes:
    return b"II*\x00\x08\x00\x00\x00\x01\x00" + struct.pack("<HHIHH", cimke, 3, 1, 6, 0) + b"\0\0\0\0"


def _exif(adat: bytes) -> bytes:
    return png_darab(b"eXIf", adat)


def _adobe(ertek: bytes, **kapcsolok) -> bytes:
    return png_itxt(PNG_XMP_KULCS, ertek, **kapcsolok)


def _profil(szoveg: str) -> bytes:
    return _text(b"Raw profile type exif", szoveg.encode("latin-1"))


def _exif_valtozatok() -> dict[str, bytes]:
    """Az `eXIf` tartalmának alakjai: mikor számít jelen levőnek a tájolás."""
    jo = _tiff(_bejegyzes(_TAJOLAS, 3, 1))
    nelkul = _tiff()
    return {
        "tajolas": jo,
        "tajolas_nulla_ertek": _tiff(_bejegyzes(_TAJOLAS, 3, 1, b"\0\0\0\0")),
        "tajolas_nelkul": nelkul,
        "mas_cimke": _tiff(_bejegyzes(0x010F, 3, 1)),
        "ures": b"",
        "szemet": b"szemet!!!",
        "tipus_99": _tiff(_bejegyzes(_TAJOLAS, 99, 1)),
        "tipus_0": _tiff(_bejegyzes(_TAJOLAS, 0, 1)),
        "darab_0": _tiff(_bejegyzes(_TAJOLAS, 3, 0)),
        "tipus_szoveg": _tiff(_bejegyzes(_TAJOLAS, 2, 3)),
        "tipus_16": _tiff(_bejegyzes(_TAJOLAS, 16, 1, struct.pack(">I", 8))),
        "kulso_ertek": _tiff(_bejegyzes(_TAJOLAS, 3, 3, struct.pack(">I", 26)), veg=b"\0" * 6),
        "kulso_ertek_kint": _tiff(_bejegyzes(_TAJOLAS, 3, 3, struct.pack(">I", 200))),
        "hibas_bejegyzes_elotte": _tiff(_bejegyzes(0x010F, 3, 3, struct.pack(">I", 200)), _bejegyzes(_TAJOLAS, 3, 1)),
        "hibas_bejegyzes_utana": _tiff(_bejegyzes(_TAJOLAS, 3, 1), _bejegyzes(0x011A, 3, 3, struct.pack(">I", 200))),
        "masodik_bejegyzes": _tiff(_bejegyzes(0x010F, 3, 1), _bejegyzes(_TAJOLAS, 3, 1)),
        "szamlalo_tul_nagy": _tiff(_bejegyzes(_TAJOLAS, 3, 1), szamlalo=9, kovetkezo=b""),
        "csonka_bejegyzes": jo[:18],
        "nincs_kovetkezo_ifd": _tiff(_bejegyzes(_TAJOLAS, 3, 1), kovetkezo=b""),
        "ifd_eltolas_kint": b"MM\x00*\x00\x00\x10\x00",
        "kis_endian": _kis_tiff(_TAJOLAS),
        "kis_endian_tajolas_nelkul": _kis_tiff(0x010F),
        "exif_elotaggal": b"Exif\x00\x00" + jo,
        "ketszer_elotaggal": b"Exif\x00\x00Exif\x00\x00" + jo,
        "csak_elotag": b"Exif\x00\x00",
        "fejlec_5_bajt": b"MM\x00*\x00",
        "fejlec_4_bajt": b"MM\x00*",
        "fejlec_3_bajt": b"MM\x00",
        "fejlec_forditott_magikus": b"MM*\x00\x00\x00\x00\x08\x00\x00",
        "fejlec_bigtiff": b"MM\x00+\x00\x08\x00\x00" + b"\x00" * 16,
        "fejlec_bigtiff_kis_endian": b"II+\x00\x08\x00\x00\x00" + b"\x00" * 16,
        "fejlec_forditott_magikus_kis_endian": b"II\x00*\x08\x00\x00\x00" + b"\x00" * 16,
        "fejlec_rossz_magikus": b"MM\x00,\x00\x00\x00\x08\x00\x00",
    }


def _exif_esetek(alap: bytes, text: bytes, adobe: bytes) -> dict[str, bytes]:
    jo = _tiff(_bejegyzes(_TAJOLAS, 3, 1))
    esetek = {}
    for nev, adat in _exif_valtozatok().items():
        esetek[f"exif_{nev}"] = png_idat_elott(alap, _exif(adat) + text)
        esetek[f"exif_{nev}_adobe"] = png_idat_elott(alap, _exif(adat) + adobe)
    esetek["exif_tajolas_a_text_utan"] = png_idat_elott(alap, text + _exif(jo))
    esetek["text_exif_tajolas"] = png_idat_elott(alap, _text(b"exif", b"Exif\x00\x00" + jo) + text)
    esetek["text_exif_tajolas_nelkul"] = png_idat_elott(alap, _text(b"exif", b"Exif\x00\x00" + _tiff()) + text)
    esetek["ztxt_exif"] = png_idat_elott(alap, _ztxt(b"exif", b"Exif\x00\x00" + jo) + adobe)
    esetek["ztxt_exif_ures"] = png_idat_elott(alap, _ztxt(b"exif", b"") + text)
    esetek["itxt_exif"] = png_idat_elott(alap, png_itxt(b"exif", b"abc") + adobe)
    esetek["itxt_exif_ures"] = png_idat_elott(alap, png_itxt(b"exif", b"") + adobe)
    return esetek


def _profil_esetek(alap: bytes, text: bytes, adobe: bytes) -> dict[str, bytes]:
    """A `Raw profile type exif` szöveg a Python `bytes.fromhex` szabályaival."""
    hexa = _tiff(_bejegyzes(_TAJOLAS, 3, 1)).hex()
    fej = "\nexif\n      22\n"
    valtozatok = {
        "jo": fej + hexa,
        "tordelt": fej + "\n".join(hexa[i : i + 8] for i in range(0, len(hexa), 8)),
        "szokozos": fej + " \t".join(hexa[i : i + 2] for i in range(0, len(hexa), 2)),
        "felbajt_kozott_szokoz": fej + " ".join(hexa),
        "nagybetus": fej + hexa.upper(),
        "nem_hex": fej + "zz",
        "paratlan": fej + "abc",
        "nem_ascii": fej + hexa + "é",
        "tajolas_nelkul": fej + _tiff().hex(),
        "ures": "",
        "ket_sor": "a\nb",
    }
    esetek = {}
    for nev, szoveg in valtozatok.items():
        esetek[f"profil_{nev}"] = png_idat_elott(alap, _profil(szoveg) + text)
    for nev in ("nem_hex", "paratlan"):
        esetek[f"profil_{nev}_adobe"] = png_idat_elott(alap, _profil(valtozatok[nev]) + adobe)
    esetek["profil_az_exif_mellett_nem_szamit"] = png_idat_elott(alap, _exif(_tiff()) + _profil(fej + hexa) + text)
    return esetek


def _adobe_esetek(alap: bytes, text: bytes, adobe: bytes, masik: bytes) -> dict[str, bytes]:
    """Az `XML:com.adobe.xmp` érték jelenléte az `xmp` kulcsú szöveg mellett."""
    return {
        "text_nem_xml": png_idat_elott(alap, _text(b"xmp", b"hello")),
        "adobe_itxt_a_text_elott": png_idat_elott(alap, _adobe(masik) + text),
        "adobe_itxt_a_text_utan": png_idat_elott(alap, text + _adobe(masik)),
        "adobe_text": png_idat_elott(alap, _text(PNG_XMP_KULCS, b"x") + text),
        "adobe_text_ures": png_idat_elott(alap, _text(PNG_XMP_KULCS, b"") + text),
        "adobe_ztxt": png_idat_elott(alap, _ztxt(PNG_XMP_KULCS, b"x") + text),
        "adobe_itxt_ures": png_idat_elott(alap, _adobe(b"") + text),
        "adobe_itxt_ervenytelen_utf8": png_idat_elott(alap, _adobe(b"\xff") + text),
        "adobe_text_utana_ures": png_idat_elott(alap, adobe + _text(PNG_XMP_KULCS, b"") + text),
    }


def _ket_idat(png: bytes) -> bytes:
    """A kép adata két `IDAT` darabra vágva."""
    hely = png_elso_idat(png)
    hossz = int.from_bytes(png[hely : hely + 4], "big")
    adat = png[hely + 8 : hely + 8 + hossz]
    darabok = png_darab(b"IDAT", adat[:8]) + png_darab(b"IDAT", adat[8:])
    return png[:hely] + darabok + png[hely + 12 + hossz :]


def _idat_utani_esetek(alap: bytes, text: bytes, adobe: bytes, masik: bytes) -> dict[str, bytes]:
    jo = _tiff(_bejegyzes(_TAJOLAS, 3, 1))
    latin1 = _adobe(('<?xml version="1.0" encoding="ISO-8859-1"?>' + _xmp("Ádám", "Objektív").decode("utf-8"))
                    .encode("latin-1"))
    utana = png_iend_elott
    elotte = png_idat_elott
    return {
        "adobe_az_idat_utan": utana(elotte(alap, text), _adobe(masik)),
        "adobe_ures_az_idat_utan": utana(elotte(alap, _adobe(masik) + text), _adobe(b"")),
        "text_az_idat_utan_adobe_elotte": utana(elotte(alap, adobe), _text(b"xmp", masik)),
        "text_csak_az_idat_utan": utana(alap, text),
        "adobe_latin1": elotte(alap, latin1),
        "adobe_latin1_text_az_idat_utan": utana(elotte(alap, latin1), text),
        "adobe_latin1_itxt_xmp_az_idat_utan": utana(elotte(alap, latin1), png_itxt(b"xmp", masik)),
        "adobe_latin1_ztxt_az_idat_utan": utana(elotte(alap, latin1), _ztxt(b"xmp", masik)),
        "exif_az_idat_utan": utana(elotte(alap, text), _exif(jo)),
        "exif_elotte_tajolas_utana": utana(elotte(alap, _exif(_tiff()) + text), _exif(jo)),
        "exif_elotte_adobe_utana": utana(elotte(alap, _exif(_tiff()) + text), _adobe(masik)),
        "ket_idat_utan_adobe": utana(elotte(_ket_idat(alap), text), _adobe(masik)),
    }


def _hibas_utani_esetek(alap: bytes, text: bytes, adobe: bytes, masik: bytes) -> dict[str, bytes]:
    """Az első `IDAT` utáni hibás darabok: a `load()` elbukik, vagy megáll."""
    ep = png_idat_elott(alap, adobe)
    iend_nelkul = ep[:-12]
    rossz_ztxt = _ztxt(b"c", b"x", modszer=1)
    return {
        "hibas_ztxt_az_idat_utan": png_iend_elott(ep, rossz_ztxt),
        "tul_nagy_ztxt_az_idat_utan": png_iend_elott(ep, _ztxt(b"c", b"\x00" * (1024 * 1024 + 1))),
        "exif_elotte_hibas_ztxt_az_idat_utan": png_iend_elott(
            png_idat_elott(alap, _exif(_tiff()) + adobe), rossz_ztxt),
        "szemet_exif_az_idat_utan": png_iend_elott(ep, _exif(b"szemet!!!")),
        "csonka_text_az_idat_utan": iend_nelkul + struct.pack(">I", 100) + b"tEXtab",
        "csonka_ismeretlen_az_idat_utan": iend_nelkul + struct.pack(">I", 100) + b"prVtab",
        "szemet_tipus_az_idat_utan": iend_nelkul + struct.pack(">I", 100) + b"!!!!ab",
        "csonka_fej_az_idat_utan": iend_nelkul + b"\x00\x00\x00",
        "crc_nelkul_az_idat_utan": iend_nelkul + struct.pack(">I", 3) + b"tEXta\x00b",
        "rossz_crc_az_idat_utan": png_iend_elott(
            png_idat_elott(alap, text), png_darab(b"iTXt", png_itxt_adat(PNG_XMP_KULCS, masik), crc=0)),
        "adobe_az_iend_utan": png_idat_elott(alap, text) + _adobe(masik),
        "iend_nelkul": iend_nelkul,
    }


def _actl(kockak: int) -> bytes:
    return png_darab(b"acTL", struct.pack(">II", kockak, 0))


def _fctl(sorszam: int) -> bytes:
    return png_darab(b"fcTL", struct.pack(">IIIIIHHBB", sorszam, 1, 1, 0, 0, 1, 10, 0, 0))


def _animalt(alap: bytes, elotte: bytes, utana: bytes, *, kockak: bytes, elso_kocka: bool = True,
             kozte: bytes = b"") -> bytes:
    """APNG: a vezérlődarabok, majd a második képkocka és az utána álló darabok."""
    hely = png_elso_idat(alap)
    hossz = int.from_bytes(alap[hely : hely + 4], "big")
    fdat = png_darab(b"fdAT", struct.pack(">I", 2 if elso_kocka else 1) + alap[hely + 8 : hely + 8 + hossz])
    vezerlo = kockak + (_fctl(0) if elso_kocka else b"")
    masodik = _fctl(1 if elso_kocka else 0) + fdat
    return png_iend_elott(png_idat_elott(alap, vezerlo + elotte), kozte + masodik + utana)


def _animalt_esetek(alap: bytes, text: bytes, adobe: bytes) -> dict[str, bytes]:
    """Animált PNG-nél a `load()` a következő `fcTL` darabnál megáll."""
    ket = _actl(2)
    rossz_ztxt = _ztxt(b"c", b"x", modszer=1)
    return {
        "apng_text": _animalt(alap, text, b"", kockak=ket),
        "apng_adobe": _animalt(alap, adobe, b"", kockak=ket),
        "apng_adobe_a_kockak_utan": _animalt(alap, text, adobe, kockak=ket),
        "apng_adobe_az_elso_kocka_utan": _animalt(alap, text, b"", kockak=ket, kozte=adobe),
        "apng_hibas_ztxt_a_kockak_utan": _animalt(alap, adobe, rossz_ztxt, kockak=ket),
        "apng_egy_kocka_nem_animalt": _animalt(alap, text, adobe, kockak=_actl(1)),
        "apng_egy_kocka_kulon_alapkep": _animalt(alap, text, adobe, kockak=_actl(1), elso_kocka=False),
        "apng_nulla_kocka": _animalt(alap, text, adobe, kockak=_actl(0)),
        "apng_ket_actl": _animalt(alap, text, adobe, kockak=ket + ket),
        "apng_harom_actl": _animalt(alap, text, adobe, kockak=ket + ket + ket),
        "apng_tul_sok_kocka": _animalt(alap, text, adobe, kockak=_actl(0x80000001)),
        "apng_csonka_actl": png_idat_elott(alap, png_darab(b"acTL", b"\0\0") + adobe),
        "apng_csonka_actl_az_idat_utan": png_iend_elott(
            png_idat_elott(alap, adobe), png_darab(b"acTL", b"\0\0")),
        "apng_fctl_az_idat_utan_nem_animalt": png_iend_elott(png_idat_elott(alap, text), _fctl(0) + adobe),
    }


def esetek() -> list[KepEset]:
    alap = alap_png()
    xmp = _xmp()
    masik = _xmp("Bela", "EF 85mm")
    text = _text(b"xmp", xmp)
    adobe = _adobe(xmp)
    kepek: dict[str, bytes] = {}
    kepek.update(_exif_esetek(alap, text, adobe))
    kepek.update(_profil_esetek(alap, text, adobe))
    kepek.update(_adobe_esetek(alap, text, adobe, masik))
    kepek.update(_idat_utani_esetek(alap, text, adobe, masik))
    kepek.update(_hibas_utani_esetek(alap, text, adobe, masik))
    kepek.update(_animalt_esetek(alap, text, adobe))
    return [KepEset(f"png_getexif_{nev}", "png", kep) for nev, kep in kepek.items()]
