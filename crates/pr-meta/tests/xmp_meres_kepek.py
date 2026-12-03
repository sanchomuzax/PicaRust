"""JPEG és PNG tároló-esetek a mérőszkripthez (PicaRust #244): honnan veszi a Pillow az XMP-t."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True

import struct
import zlib
from dataclasses import dataclass

from xmp_meres_csomagok import Ismetelt
from xmp_meres_kozos import (
    JPEG_APP1_MAX,
    JPEG_XMP_ELOTAG,
    PNG_XMP_KULCS,
    alap_jpeg,
    alap_png,
    jpeg_app1_xmp,
    jpeg_sos_elott,
    jpeg_soi_utan,
    jpeg_szegmens,
    png_darab,
    png_elso_idat,
    png_idat_elott,
    png_iend_elott,
    png_itxt,
    png_itxt_adat,
)
from xmp_meres_szerkezet import aux_objektiv_elem, csomag, mp_lista, mp_regio, mwg_lista, mwg_regio


@dataclass(frozen=True)
class KepEset:
    nev: str
    kiterjesztes: str
    kep: bytes | Ismetelt


def _xmp(nev: str = "Anna", objektiv: str = "EF 50mm") -> bytes:
    return csomag(mwg_lista(mwg_regio("attr", nev)) + aux_objektiv_elem(objektiv))


def _mp_xmp(nev: str = "Mira") -> bytes:
    return csomag(mp_lista(mp_regio("attr", nev)))


def jpeg_esetek() -> list[KepEset]:
    alap = alap_jpeg()
    xmp = _xmp()
    masik = _xmp("Bela", "EF 85mm")
    app1 = jpeg_app1_xmp(xmp)
    exif = jpeg_szegmens(0xE1, b"Exif\x00\x00MM\x00*\x00\x00\x00\x08\x00\x00\x00\x00\x00\x00")
    kiterjesztes_elotag = b"http://ns.adobe.com/xmp/extension/\x00"
    esetek = {
        "jpeg_alap": jpeg_soi_utan(alap, app1),
        "jpeg_alap_nelkul": alap,
        "jpeg_xmp_sos_elott": jpeg_sos_elott(alap, app1),
        "jpeg_xmp_az_adat_utan": alap[:-2] + app1 + alap[-2:],
        "jpeg_ket_xmp_utolso_nyer": jpeg_soi_utan(alap, app1 + jpeg_app1_xmp(masik)),
        "jpeg_ket_xmp_masodik_ures": jpeg_soi_utan(alap, app1 + jpeg_app1_xmp(b"")),
        "jpeg_ket_xmp_masodik_szokoz": jpeg_soi_utan(alap, app1 + jpeg_app1_xmp(b"  ")),
        "jpeg_xmp_kiterjesztes_a_fo_utan": jpeg_soi_utan(alap, app1 + jpeg_app1_xmp(masik, kiterjesztes_elotag)),
        "jpeg_csak_xmp_kiterjesztes": jpeg_soi_utan(alap, jpeg_app1_xmp(xmp, kiterjesztes_elotag)),
        "jpeg_elotag_nul_nelkul": jpeg_soi_utan(alap, jpeg_app1_xmp(xmp, JPEG_XMP_ELOTAG[:-1])),
        "jpeg_elotag_nagybetus": jpeg_soi_utan(alap, jpeg_app1_xmp(xmp, JPEG_XMP_ELOTAG.upper())),
        "jpeg_elotag_rovidebb": jpeg_soi_utan(alap, jpeg_app1_xmp(xmp, b"http://ns.adobe.com/xap/1.0\x00")),
        "jpeg_elotag_utan_nul_a_csomagban": jpeg_soi_utan(alap, jpeg_app1_xmp(b"\x00" + xmp)),
        "jpeg_app0_jelolo": jpeg_soi_utan(alap, jpeg_szegmens(0xE0, JPEG_XMP_ELOTAG + xmp)),
        "jpeg_app2_jelolo": jpeg_soi_utan(alap, jpeg_szegmens(0xE2, JPEG_XMP_ELOTAG + xmp)),
        "jpeg_app15_jelolo": jpeg_soi_utan(alap, jpeg_szegmens(0xEF, JPEG_XMP_ELOTAG + xmp)),
        "jpeg_megjegyzes_jelolo": jpeg_soi_utan(alap, jpeg_szegmens(0xFE, JPEG_XMP_ELOTAG + xmp)),
        "jpeg_exif_elott": jpeg_soi_utan(alap, exif + app1),
        "jpeg_exif_utan": jpeg_soi_utan(alap, app1 + exif),
        "jpeg_xmp_nulla_parna": jpeg_soi_utan(alap, jpeg_app1_xmp(xmp + b"\x00" * 40)),
        "jpeg_xmp_szokoz_parna": jpeg_soi_utan(alap, jpeg_app1_xmp(xmp + b" " * 400)),
        "jpeg_xmp_legnagyobb": jpeg_soi_utan(alap, jpeg_app1_xmp(xmp + b" " * (JPEG_APP1_MAX - len(xmp)))),
        "jpeg_xmp_ff_kitoltes": jpeg_soi_utan(alap, b"\xff\xff\xff" + app1),
        "jpeg_xmp_zaj_a_szegmensek_kozott": jpeg_soi_utan(alap, b"\x01\x02\x03" + app1 + b"\x04"),
        "jpeg_xmp_nulla_a_szegmensek_kozott": jpeg_soi_utan(alap, b"\x00\x00" + app1),
        "jpeg_ures_szegmens_az_xmp_elott": jpeg_soi_utan(alap, b"\xff\xe1\x00\x02" + app1),
        "jpeg_egy_hosszu_szegmens_az_xmp_elott": jpeg_soi_utan(alap, b"\xff\xe1\x00\x01" + app1),
        "jpeg_nulla_hosszu_szegmens": jpeg_soi_utan(alap, b"\xff\xe1\x00\x00" + app1),
        "jpeg_xmp_csonka_a_szegmensben": jpeg_soi_utan(alap, app1)[: len(app1) // 2 + 2],
        "jpeg_xmp_a_fajl_vegen_csonka": jpeg_soi_utan(alap, app1)[: len(app1) + 10],
        "jpeg_xmp_hossz_tul_nagy": jpeg_soi_utan(alap, b"\xff\xe1\xff\xff" + JPEG_XMP_ELOTAG + xmp),
        "jpeg_xmp_rovid_hossz": jpeg_soi_utan(alap, b"\xff\xe1\x00\x10" + JPEG_XMP_ELOTAG + xmp),
        "jpeg_xmp_mp_regio": jpeg_soi_utan(alap, jpeg_app1_xmp(_mp_xmp())),
        "jpeg_ketto_mwg_es_mp_kulon_szegmens": jpeg_soi_utan(alap, jpeg_app1_xmp(_mp_xmp()) + app1),
    }
    esetek.update(_hossz_nelkuli_esetek(alap, app1))
    return [KepEset(nev, "jpg", kep) for nev, kep in esetek.items()]


def _hossz_nelkuli_esetek(alap: bytes, app1: bytes) -> dict[str, bytes]:
    """A Pillow `MARKER` táblájának kezelő nélküli jelölői (0xC8, 0xF0-0xFD): a hosszmezőt nem
    olvassa, a következő 0xFF-ig pásztáz, így a „tartalomban” álló szegmensek is élnek. Ellenpróba
    a hosszal ugró jelölőkre, valamint a tartalomba lépve talált, a táblában nem szereplő jelölőkre.
    """

    def burok(jelolo: int, adat: bytes) -> bytes:
        return jpeg_soi_utan(alap, jpeg_szegmens(jelolo, adat))

    return {
        "jpeg_hossz_nelkuli_c8_a_tartalomban_app1": burok(0xC8, app1),
        "jpeg_hossz_nelkuli_f0_a_tartalomban_app1": burok(0xF0, app1),
        "jpeg_hossz_nelkuli_fd_a_tartalomban_app1": burok(0xFD, app1),
        "jpeg_hossz_nelkuli_f0_zaj_ff00_es_kitoltes_az_app1_elott": burok(0xF0, b"A\xff\x00\xff\xff" + app1),
        "jpeg_hosszal_ugro_fe_a_tartalomban_app1": burok(0xFE, app1),
        "jpeg_hosszal_ugro_e5_a_tartalomban_app1": burok(0xE5, app1),
        "jpeg_hosszal_ugro_ef_a_tartalomban_app1": burok(0xEF, app1),
        "jpeg_hosszal_ugro_cc_a_tartalomban_app1": burok(0xCC, app1),
        "jpeg_hossz_nelkuli_f0_a_tartalomban_ismeretlen_01": burok(0xF0, b"\xff\x01" + app1),
        "jpeg_hossz_nelkuli_f0_a_tartalomban_ismeretlen_02": burok(0xF0, b"\xff\x02\x00\x02" + app1),
        "jpeg_hossz_nelkuli_f0_a_tartalomban_ismeretlen_bf": burok(0xF0, b"\xff\xbf\x00\x02" + app1),
        "jpeg_xmp_utan_hossz_nelkuli_f0_ismeretlen_02": jpeg_soi_utan(
            alap, app1 + jpeg_szegmens(0xF0, b"\xff\x02\x00\x02")),
    }


def _tomor_nyers(adat: bytes, szint: int = 9) -> bytes:
    return zlib.compress(adat, szint)


def _itxt_xmp(xmp: bytes, **kapcsolok) -> bytes:
    return png_itxt(PNG_XMP_KULCS, xmp, **kapcsolok)


def _text(kulcs: bytes, ertek: bytes) -> bytes:
    return png_darab(b"tEXt", kulcs + b"\x00" + ertek)


def _ztxt(kulcs: bytes, ertek: bytes, modszer: int = 0, nyers: bytes | None = None) -> bytes:
    tartalom = zlib.compress(ertek, 9) if nyers is None else nyers
    return png_darab(b"zTXt", kulcs + b"\x00" + bytes((modszer,)) + tartalom)


def _nagy_ismetelt_png(csomag_ismetelt: Ismetelt) -> Ismetelt:
    """Nagy, tömörítetlen iTXt-XMP-t tartalmazó PNG tömören: `eleje + kozep * db + vege`."""
    png = alap_png()
    hely = png_elso_idat(png)
    teljes = csomag_ismetelt.bajtok()
    adat_eleje = PNG_XMP_KULCS + b"\x00\x00\x00\x00\x00\x00"
    adat = adat_eleje + teljes
    crc = struct.pack(">I", zlib.crc32(b"iTXt" + adat) & 0xFFFFFFFF)
    fej = png[:hely] + struct.pack(">I", len(adat)) + b"iTXt" + adat_eleje
    return Ismetelt(fej + csomag_ismetelt.eleje, csomag_ismetelt.kozep, csomag_ismetelt.db,
                    csomag_ismetelt.vege + crc + png[hely:])


def _tolto_ztxt(meret: int, kulcs: bytes = b"Comment") -> bytes:
    return _ztxt(kulcs, b"\x00" * meret)


def _memoria_esetek(alap: bytes, xmp: bytes) -> list[KepEset]:
    """A Pillow 64 MiB-os szövegmemória-korlátja: a darabok KARAKTERSZÁMA összegződik."""
    hely = png_elso_idat(alap)
    mib = 1024 * 1024
    eleje = alap[:hely] + _itxt_xmp(xmp)
    vege = alap[hely:]
    esetek = []
    for nev, utolso in (
        ("png_text_memoria_pont_64mib", mib - len(xmp)),
        ("png_text_memoria_64mib_plusz_1", mib - len(xmp) + 1),
    ):
        esetek.append(KepEset(nev, "png", Ismetelt(eleje, _tolto_ztxt(mib), 63, _tolto_ztxt(utolso) + vege)))
    ketbajtos = png_itxt(b"Comment", "é".encode() * (mib // 2), tomor=True)
    esetek.append(KepEset("png_text_memoria_karaktert_szamol", "png", Ismetelt(eleje, ketbajtos, 65, vege)))
    ures_kulcs = _tolto_ztxt(mib, b"")
    esetek.append(KepEset("png_text_memoria_ures_kulcs_nem_szamit", "png", Ismetelt(eleje, ures_kulcs, 70, vege)))
    return esetek


def png_esetek() -> list[KepEset]:
    alap = alap_png()
    xmp = _xmp()
    masik = _xmp("Bela", "EF 85mm")
    kulcs = PNG_XMP_KULCS
    ekezetes_latin1 = _xmp("Ádám", "Objektív").decode("utf-8").encode("latin-1")
    tomor = _tomor_nyers(xmp)
    kitoltes_szoveg = xmp + b" " * (1024 * 1024 - len(xmp))
    esetek: dict[str, bytes] = {
        "png_alap": png_idat_elott(alap, _itxt_xmp(xmp)),
        "png_nincs_xmp": alap,
        "png_xmp_az_idat_utan": png_iend_elott(alap, _itxt_xmp(xmp)),
        "png_ket_xmp_utolso_nyer": png_idat_elott(alap, _itxt_xmp(xmp) + _itxt_xmp(masik)),
        "png_ket_xmp_masodik_ures": png_idat_elott(alap, _itxt_xmp(xmp) + _itxt_xmp(b"")),
        "png_kulcs_kisbetus": png_idat_elott(alap, png_itxt(b"xml:com.adobe.xmp", xmp)),
        "png_kulcs_xmp_itxt": png_idat_elott(alap, png_itxt(b"xmp", xmp)),
        "png_kulcs_xmp_itxt_ervenytelen_utf8": png_idat_elott(alap, png_itxt(b"xmp", xmp.replace(b"EF", b"\xffF"))),
        "png_kulcs_xmp_text": png_idat_elott(alap, _text(b"xmp", xmp)),
        "png_kulcs_xmp_text_latin1": png_idat_elott(alap, _text(b"xmp", ekezetes_latin1)),
        "png_kulcs_xmp_text_utf8_bajtok": png_idat_elott(alap, _text(b"xmp", _xmp("Ádám", "Objektív"))),
        "png_kulcs_xmp_text_nul_nelkul": png_idat_elott(alap, png_darab(b"tEXt", b"xmp")),
        "png_kulcs_xmp_text_ures_ertek": png_idat_elott(alap, _text(b"xmp", b"")),
        "png_kulcs_xmp_ztxt": png_idat_elott(alap, _ztxt(b"xmp", xmp)),
        "png_kulcs_xmp_ztxt_latin1": png_idat_elott(alap, _ztxt(b"xmp", ekezetes_latin1)),
        "png_kulcs_xmp_ztxt_hibas_zlib": png_idat_elott(alap, _ztxt(b"xmp", xmp, nyers=b"nem zlib")),
        "png_kulcs_xmp_ztxt_ures": png_idat_elott(alap, png_darab(b"zTXt", b"xmp\x00\x00")),
        "png_kulcs_xmp_ztxt_nul_nelkul": png_idat_elott(alap, png_darab(b"zTXt", b"xmp")),
        "png_ztxt_ismeretlen_modszer_masik_kulcs": png_idat_elott(alap, _itxt_xmp(xmp) + _ztxt(b"Comment", b"x", modszer=1)),
        "png_ztxt_ismeretlen_modszer_xmp_kulcs": png_idat_elott(alap, _ztxt(b"xmp", xmp, modszer=1)),
        "png_ztxt_tul_nagy_masik_kulcs": png_idat_elott(alap, _itxt_xmp(xmp) + _ztxt(b"Comment", b"\x00" * (1024 * 1024 + 1))),
        "png_ztxt_pont_1mib_masik_kulcs": png_idat_elott(alap, _itxt_xmp(xmp) + _ztxt(b"Comment", b"\x00" * (1024 * 1024))),
        "png_ztxt_hibas_zlib_masik_kulcs": png_idat_elott(alap, _itxt_xmp(xmp) + _ztxt(b"Comment", b"x", nyers=b"nem zlib")),
        "png_text_ures_kulcs": png_idat_elott(alap, _itxt_xmp(xmp) + _text(b"", b"x")),
        "png_itxt_tomoritett": png_idat_elott(alap, _itxt_xmp(xmp, tomor=True)),
        "png_itxt_tomoritett_1": png_idat_elott(alap, _itxt_xmp(xmp, tomor=True, szint=1)),
        "png_itxt_tomoritett_0": png_idat_elott(alap, _itxt_xmp(xmp, tomor=True, szint=0)),
        "png_itxt_tomoritett_nagy_dinamikus": png_idat_elott(
            alap, _itxt_xmp(xmp.replace(b"Anna", b"Anna" * 2) + b"<!-- " + bytes(range(32, 127)) * 40 + b" -->", tomor=True)),
        "png_itxt_tomoritett_ures": png_idat_elott(alap, _itxt_xmp(b"", tomor=True)),
        "png_itxt_tomoritett_rossz_fejlec": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=b"\x00\x00" + tomor[2:])),
        "png_itxt_tomoritett_rossz_adler": png_idat_elott(alap, _itxt_xmp(
            xmp, jelzo=1, tartalom=tomor[:-4] + bytes((tomor[-4] ^ 0xFF,)) + tomor[-3:])),
        "png_itxt_tomoritett_adler_nelkul": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=tomor[:-4])),
        "png_itxt_tomoritett_fel_adler": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=tomor[:-2])),
        "png_itxt_tomoritett_csonka": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=tomor[: len(tomor) // 2])),
        "png_itxt_tomoritett_csak_fejlec": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=tomor[:2])),
        "png_itxt_tomoritett_egy_bajt": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=tomor[:1])),
        "png_itxt_tomoritett_szemet_a_vegen": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=tomor + b"szemet")),
        "png_itxt_tomoritett_ket_folyam": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=tomor + tomor)),
        "png_itxt_tomoritett_szotarral": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=b"\x78\xbb" + tomor[2:])),
        "png_itxt_tomoritett_modszer_1": png_idat_elott(alap, _itxt_xmp(xmp, tomor=True, modszer=1)),
        "png_itxt_jelzo_2": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=2, tartalom=tomor)),
        "png_itxt_jelzo_1_tomoritetlen_adat": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1)),
        "png_itxt_jelzo_0_tomoritett_adat": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=0, tartalom=tomor)),
        "png_itxt_tomoritett_tul_nagy": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=_tomor_nyers(
            xmp + b" " * (1024 * 1024 + 1)))),
        "png_itxt_tomoritett_pont_1mib": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=_tomor_nyers(
            kitoltes_szoveg))),
        "png_itxt_tomoritett_1mib_alatt_1": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=_tomor_nyers(
            kitoltes_szoveg[:-1]))),
        "png_itxt_tomoritett_1mib_folott_1": png_idat_elott(alap, _itxt_xmp(xmp, jelzo=1, tartalom=_tomor_nyers(
            kitoltes_szoveg + b" "))),
        "png_itxt_tomoritett_tul_nagy_tomoritetlen_masodik_jo": png_idat_elott(alap, _itxt_xmp(xmp) + _itxt_xmp(
            xmp, jelzo=1, tartalom=_tomor_nyers(b" " * (2 * 1024 * 1024)))),
        "png_itxt_nyelv_es_forditott": png_idat_elott(alap, png_itxt(kulcs, xmp, nyelv=b"hu", fordito="Kép".encode())),
        "png_itxt_nyelv_ervenytelen_utf8": png_idat_elott(alap, png_itxt(kulcs, xmp, nyelv=b"\xff")),
        "png_itxt_fordito_ervenytelen_utf8": png_idat_elott(alap, png_itxt(kulcs, xmp, fordito=b"\xff")),
        "png_itxt_ertek_ervenytelen_utf8": png_idat_elott(alap, _itxt_xmp(xmp.replace(b"EF", b"\xffF"))),
        "png_itxt_hianyzo_nul_a_kulcs_utan": png_idat_elott(alap, png_darab(b"iTXt", kulcs)),
        "png_itxt_rovid_fejlec": png_idat_elott(alap, png_darab(b"iTXt", kulcs + b"\x00\x00")),
        "png_itxt_hianyzo_masodik_nul": png_idat_elott(alap, png_darab(b"iTXt", kulcs + b"\x00\x00\x00hu")),
        "png_itxt_hianyzo_harmadik_nul": png_idat_elott(alap, png_darab(b"iTXt", kulcs + b"\x00\x00\x00hu\x00" + xmp)),
        "png_itxt_utolso_nyer_text": png_idat_elott(alap, _itxt_xmp(xmp) + _text(b"xmp", masik)),
        "png_text_utolso_nyer_itxt": png_idat_elott(alap, _text(b"xmp", masik) + _itxt_xmp(xmp)),
        "png_rossz_crc": png_idat_elott(alap, png_darab(b"iTXt", png_itxt_adat(kulcs, xmp), crc=0)),
        "png_rossz_crc_masik_darabon": png_idat_elott(alap, _itxt_xmp(xmp) + png_darab(b"tEXt", b"a\x00b", crc=1)),
        "png_ismeretlen_darabok_koztuk": png_idat_elott(
            alap, png_darab(b"prVt", b"x" * 10) + _itxt_xmp(xmp) + png_darab(b"teXt", b"x\x00y")),
        "png_exif_es_xmp": png_idat_elott(alap, png_darab(b"eXIf", b"MM\x00*\x00\x00\x00\x08\x00\x00\x00\x00\x00\x00")
                                          + _itxt_xmp(xmp)),
        "png_phys_utan": png_idat_elott(alap, png_darab(b"pHYs", struct.pack(">IIB", 2835, 2835, 1)) + _itxt_xmp(xmp)),
        "png_xmp_mp_regio": png_idat_elott(alap, _itxt_xmp(_mp_xmp())),
    }
    esetek_lista = [KepEset(nev, "png", kep) for nev, kep in esetek.items()]
    esetek_lista.append(KepEset("png_xmp_nagy_1_5m", "png", _nagy_ismetelt_png(Ismetelt(
        b'<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" '
        b'xmlns:aux="http://ns.adobe.com/exif/1.0/aux/"><rdf:Description aux:Lens="Nagy">',
        b"<!--" + b"x" * 996 + b"-->", 1500, b"</rdf:Description></rdf:RDF>"))))
    esetek_lista.extend(_memoria_esetek(alap, xmp))
    return esetek_lista
