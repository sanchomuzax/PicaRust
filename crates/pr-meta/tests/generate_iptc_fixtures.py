"""Mérési fixture-ök készítése a futtatott PicasaPy read_file_metadata alapján.

Használat: PICASAPY_SRC=/út/a/PicasaPy/src python3 generate_iptc_fixtures.py
vagy PYTHONPATH=/út/a/PicasaPy/src python3 generate_iptc_fixtures.py.
"""

from __future__ import annotations

import os
import struct
import sys
import tempfile
from pathlib import Path

if picasapy_src := os.environ.get("PICASAPY_SRC"):
    sys.path.insert(0, picasapy_src)
from picasapy.metadata.reader import read_file_metadata


def _szegmens(jelolo: int, adat: bytes) -> bytes:
    return b"\xff" + bytes([jelolo]) + struct.pack(">H", len(adat) + 2) + adat


def _iptc_mezo(
    csoport: int,
    rekord: int,
    adat: bytes,
    *,
    kiterjesztett: bool = False,
    kiterjesztett_hossz_bajtok: int | None = None,
) -> bytes:
    fej = b"\x1c" + bytes([csoport, rekord])
    if kiterjesztett:
        hossz_bajtok_darab = kiterjesztett_hossz_bajtok or max(
            1, (len(adat).bit_length() + 7) // 8
        )
        hossz_bajtok = len(adat).to_bytes(hossz_bajtok_darab, "big")
        fej += bytes([0x80 + len(hossz_bajtok), 0]) + hossz_bajtok
    else:
        fej += struct.pack(">H", len(adat))
    return fej + adat


def _photoshop_eroforras(
    kod: int,
    adat: bytes,
    *,
    nev: bytes = b"",
    vart_hossz: int | None = None,
) -> bytes:
    meret = len(adat) if vart_hossz is None else vart_hossz
    eroforras = b"8BIM" + struct.pack(">H", kod) + bytes([len(nev)]) + nev
    if (1 + len(nev)) & 1:
        eroforras += b"\x00"
    eroforras += struct.pack(">I", meret) + adat
    if meret & 1:
        eroforras += b"\x00"
    return eroforras


def _photoshop(*eroforrasok: bytes) -> bytes:
    return _szegmens(0xED, b"Photoshop 3.0\x00" + b"".join(eroforrasok))


def _tiff_bejegyzesek(
    bejegyzesek: tuple[tuple[int, int, bytes, int | None], ...],
    *,
    byte_sorrend: str = "II",
    ifd0_offset: int = 8,
    magia: int = 42,
) -> bytes:
    little = byte_sorrend == "II"
    formatum = "<" if little else ">"
    fejlec = byte_sorrend.encode() + struct.pack(formatum + "H", magia) + struct.pack(formatum + "I", ifd0_offset)
    adatkezdet = ifd0_offset + 2 + len(bejegyzesek) * 12 + 4
    tabla = bytearray(struct.pack(formatum + "H", len(bejegyzesek)))
    kulon_adatok = bytearray()
    meretek = {1: 1, 2: 1, 3: 2, 4: 4, 5: 8, 7: 1}
    for cimke, tipus, ertek, darab in bejegyzesek:
        mennyiseg = len(ertek) if darab is None else darab
        tabla.extend(struct.pack(formatum + "HHI", cimke, tipus, mennyiseg))
        if mennyiseg * meretek.get(tipus, 1) <= 4:
            tabla.extend(ertek[:4].ljust(4, b"\x00"))
        else:
            tabla.extend(struct.pack(formatum + "I", adatkezdet + len(kulon_adatok)))
            kulon_adatok.extend(ertek)
    tabla.extend(b"\x00\x00\x00\x00")
    return fejlec + bytes(max(0, ifd0_offset - 8)) + bytes(tabla) + bytes(kulon_adatok)


def _tiff_cimke_eltoltassal(cimke: int, darab: int, offset: int) -> bytes:
    return (
        b"II*\x00\x08\x00\x00\x00"
        + struct.pack("<H", 1)
        + struct.pack("<HHI", cimke, 2, darab)
        + struct.pack("<I", offset)
        + b"\x00\x00\x00\x00"
    )


def _tiff_magiaval(tiff: bytes, magia: bytes) -> bytes:
    return tiff[:2] + magia + tiff[4:]


def _jpeg(
    *,
    iptc: bytes = b"",
    exif: bytes | None = None,
    exif_elo: bytes = b"Exif\x00\x00",
    exif_appok: bytes = b"",
    soif_bajtok: bytes = b"",
    soif_jelolo: int = 0xC0,
    soif_adat: bytes | None = None,
    szelesseg: int = 3,
    magassag: int = 2,
    sos_sof_elott: bool = False,
) -> bytes:
    app1 = b"" if exif is None else _szegmens(0xE1, exif_elo + exif)
    if iptc and not iptc.startswith(b"\xff\xed"):
        iptc = _photoshop(iptc)
    fejlec = b"\xff\xd8" + soif_bajtok + app1 + exif_appok + iptc
    if soif_adat is None:
        soif_adat = bytes([8]) + struct.pack(">HH", magassag, szelesseg) + b"\x01\x01\x11\x00"
    so_frame = _szegmens(soif_jelolo, soif_adat)
    scan = _szegmens(0xDA, b"\x01\x01\x00\x00\x3f\x00")
    if sos_sof_elott:
        return fejlec + scan + so_frame + b"\xff\xd9"
    return fejlec + so_frame + scan + b"\xff\xd9"


def _jpeg_szegmensek(*reszek: bytes) -> bytes:
    return b"\xff\xd8" + b"".join(reszek) + b"\xff\xd9"


def _hex_minta(hex_bajtok: str) -> bytes:
    return bytes.fromhex(hex_bajtok)


def _rust_szoveg(szoveg: str) -> str:
    escape = {"\\": "\\\\", '"': '\\"', "\n": "\\n", "\r": "\\r", "\t": "\\t"}
    return '"' + "".join(
        escape.get(
            jel,
            f"\\u{{{ord(jel):x}}}"
            if ord(jel) < 0x20 or ord(jel) in (0xAD, 0x2013)
            else jel,
        )
        for jel in szoveg
    ) + '"'


def _rust_opcio(ertek: str | None) -> str:
    return "None" if ertek is None else f"Some({_rust_szoveg(ertek)})"


def _mintak() -> tuple[tuple[str, bytes], ...]:
    from generate_iptc_245_fixtures import mintak_245

    marker = _iptc_mezo(1, 90, b"\x1b%G")
    caption = _iptc_mezo(2, 120, "Árvíztűrő tükörfúrógép".encode())
    exif_alap = _tiff_bejegyzesek(
        (
            (315, 2, b"\t Minta Szerzo \x00", None),
            (33432, 2, b" Minta jog 2026 \r\n\x00", None),
        )
    )
    exif_utf8 = "Szabó Péter".encode("utf-8") + b"\x00"
    exif_cp1250 = "őűŐŰ".encode("cp1250") + b"\x00"
    exif_app1_felirat = b"Exif\x00\x00Exif\x00\x00Abcd\x00"
    belso_nul = b"  Ab\x00Cd  \x00"
    exif_utf8_tag = (315, 2, exif_utf8, None)
    so_frame = _szegmens(0xC0, b"\x08\x00\x02\x00\x03\x01\x01\x11\x00")
    scan = _szegmens(0xDA, b"\x01\x01\x00\x00\x3f\x00")
    iptc_app13 = _photoshop(_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Cap")))
    return (
        ("iptc_utf8_jelolt_ekezetes", _jpeg(iptc=_photoshop_eroforras(0x0404, marker + caption))),
        ("iptc_jelolatlan_utf8_nem_latin", _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, "写真と雪".encode())))),
        ("iptc_cp1250", _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, "Árvíztűrő".encode("cp1250"))))),
        (
            "iptc_cp1250_ervenytelen_bajtok_latin1",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"\x81\x83\x88\x90\x98"))),
        ),
        (
            "iptc_kulcsszavak_sorrend_ismetles_ures",
            _jpeg(
                iptc=_photoshop_eroforras(
                    0x0404,
                    _iptc_mezo(2, 25, b"elso")
                    + _iptc_mezo(2, 25, b"")
                    + _iptc_mezo(2, 25, b"m\xe1sodik")
                    + _iptc_mezo(2, 25, b"elso")
                    + _iptc_mezo(2, 25, b"harmadik"),
                )
            ),
        ),
        (
            "iptc_normal_hossz_255_felett",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"A" * 300))),
        ),
        (
            "iptc_leallito_rekord_nem_felirat_utan",
            _jpeg(
                iptc=_photoshop_eroforras(
                    0x0404,
                    _iptc_mezo(2, 25, b"Elotte")
                    + b"\x1c\x08\x0a\x00\x00"
                    + _iptc_mezo(2, 120, b"Utolag"),
                )
            ),
        ),
        *tuple(
            (
                f"iptc_ot_nullas_leallitas_{nullak}_db",
                _jpeg(
                    iptc=_photoshop_eroforras(
                        0x0404,
                        _iptc_mezo(2, 120, b"Kept")
                        + b"\x00" * nullak
                        + (_iptc_mezo(2, 120, b"After") if nullak == 4 else b""),
                    )
                ),
            )
            for nullak in (4, 5, 6)
        ),
        *tuple(
            (
                f"iptc_hibas_csoport_{csoport}",
                _jpeg(
                    iptc=_photoshop_eroforras(
                        0x0404,
                        _iptc_mezo(2, 120, b"Kept") + _iptc_mezo(csoport, 120, b"Bad"),
                    )
                ),
            )
            for csoport in (0, 10)
        ),
        (
            "iptc_csoport_240_ervenyes",
            _jpeg(
                iptc=_photoshop_eroforras(
                    0x0404,
                    _iptc_mezo(2, 120, b"Kept") + _iptc_mezo(240, 120, b"Other"),
                )
            ),
        ),
        (
            "iptc_hibas_1c_jelolo",
            _jpeg(
                iptc=_photoshop_eroforras(
                    0x0404, _iptc_mezo(2, 120, b"Kept") + b"\x1b\x02\x78\x00\x01X"
                )
            ),
        ),
        *tuple(
            (
                f"iptc_kiterjesztett_hosszjelolo_{hosszjelolo}",
                _jpeg(
                    iptc=_photoshop_eroforras(
                        0x0404,
                        _iptc_mezo(
                            2,
                            120,
                            b"X",
                            kiterjesztett=True,
                            kiterjesztett_hossz_bajtok=hosszjelolo - 128,
                        ),
                    )
                ),
            )
            for hosszjelolo in (131, 132, 133)
        ),
        (
            "iptc_cp1250_nagybetus_o_es_u",
            _jpeg(
                iptc=_photoshop_eroforras(
                    0x0404, _iptc_mezo(2, 120, "ŐŰ".encode("cp1250"))
                )
            ),
        ),
        (
            "iptc_ismetelt_felirat_elso_ervenyes",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Elso") + _iptc_mezo(2, 120, b"Masodik"))),
        ),
        (
            "iptc_ures_felirat_utan_ismetelt",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"") + _iptc_mezo(2, 120, b"Masodik"))),
        ),
        (
            "iptc_8_10_leallito_rekord",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Elotte") + b"\x1c\x08\x0a\x00\x00" + _iptc_mezo(2, 120, b"Utolag"))),
        ),
        (
            "iptc_ot_nullas_leallitas",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Elotte") + b"\x00" * 5 + _iptc_mezo(2, 120, b"Utolag"))),
        ),
        (
            "iptc_kiterjesztett_hossz",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"A" * 130, kiterjesztett=True))),
        ),
        (
            "iptc_csonka_ertek",
            _jpeg(iptc=_photoshop_eroforras(0x0404, b"\x1c\x02\x78\x00\x0c" + b"rovid")),
        ),
        (
            "iptc_csonka_fejlec_korabbi_adattal",
            _jpeg(iptc=_photoshop_eroforras(0x0404, caption + b"\x1c\x02")),
        ),
        (
            "iptc_rovid_normal_hossz_korabbi_adattal",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Kept") + b"\x1c\x02\x78\x00")),
        ),
        (
            "iptc_rovid_kiterjesztett_hosszjelolo",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Kept") + b"\x1c\x02\x78\x80")),
        ),
        (
            "iptc_ismeretlen_csoport_felirat_utan",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Kept") + b"\x1c\xff\x78\x00\x01X")),
        ),
        (
            "iptc_tulhosszu_hosszjelolo_felirat_utan",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Kept") + b"\x1c\x02\x78\xff")),
        ),
        (
            "iptc_tobb_0404_eroforras_igazitassal",
            _jpeg(
                iptc=_photoshop(
                    _photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Elso")),
                    _photoshop_eroforras(0x0405, b"masik", nev=b"nev"),
                    _photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Masodik")),
                )
            ),
        ),
        (
            "photoshop_csonka_eroforras_korabbi_0404_utan",
            _jpeg(
                iptc=_photoshop(
                    _photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Kept")),
                    _photoshop_eroforras(0x0404, b"\x1c\x02", vart_hossz=100),
                )
            ),
        ),
        (
            "photoshop_csonka_nev_korabbi_0404_utan",
            _jpeg(iptc=_photoshop(_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Kept")) + b"8BIM\x04\x04\xff")),
        ),
        (
            "photoshop_masodik_app13_0404_nelkul",
            _jpeg(
                iptc=_photoshop(_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Kept")))
                + _photoshop(_photoshop_eroforras(0x0405, b"other"))
            ),
        ),
        ("iptc_hianyzo_blokk_exif_szoveggel", _jpeg(exif=exif_alap)),
        ("iptc_serult_fejlec", _jpeg(iptc=_photoshop_eroforras(0x0404, b"hibas IPTC"), exif=exif_alap)),
        ("iptc_csonka_photoshop_eroforras", _jpeg(iptc=_photoshop_eroforras(0x0404, b"\x1c\x02\x78", vart_hossz=100), exif=exif_alap)),
        ("iptc_exif_szerzo_szerzoi_jog", _jpeg(exif=exif_alap)),
        (
            "exif_szerzo_szerzoi_jog_csak_szokoz",
            _jpeg(
                exif=_tiff_bejegyzesek(
                    ((315, 2, b" \t\r\n\x00", None), (33432, 2, b"\x00   ", None))
                )
            ),
        ),
        (
            "exif_tobb_app1_offset_26",
            _jpeg(
                exif=_tiff_cimke_eltoltassal(315, 5, 26),
                exif_appok=_szegmens(0xE1, exif_app1_felirat),
            ),
        ),
        (
            "exif_tobb_app1_offset_32",
            _jpeg(
                exif=_tiff_cimke_eltoltassal(315, 5, 32),
                exif_appok=_szegmens(0xE1, exif_app1_felirat),
            ),
        ),
        (
            "exif_app1_elotag_nelkul_utana_ervenyes",
            _jpeg(
                exif_appok=(
                    _szegmens(0xE1, b"Nem Exif APP1 adat")
                    + _szegmens(0xE1, b"Exif\x00\x00" + _tiff_bejegyzesek((exif_utf8_tag,)))
                )
            ),
        ),
        (
            "exif_tiff_42_magia_nelkul",
            _jpeg(exif=_tiff_bejegyzesek((exif_utf8_tag,), magia=0)),
        ),
        (
            "exif_ifd0_nem_8_eltolas",
            _jpeg(
                exif=_tiff_bejegyzesek(
                    ((315, 2, b"Eltolt IFD", None),), ifd0_offset=10
                )
            ),
        ),
        *tuple(
            (
                f"exif_byte_cp1250_hatar_{bajt:02x}",
                _jpeg(
                    exif=_tiff_bejegyzesek(
                        ((315, 1 if index % 2 == 0 else 7, bytes([bajt, 0]), 2),)
                    )
                ),
            )
            for index, bajt in enumerate((0x80, 0x8D, 0x96, 0xA0, 0xAD, 0xB0, 0xFF))
        ),
        ("exif_utf8_ekezetes_latinkent", _jpeg(exif=_tiff_bejegyzesek((exif_utf8_tag,)))),
        ("exif_cp1250_oe_ue_nagybetu", _jpeg(exif=_tiff_bejegyzesek(((315, 2, exif_cp1250, None),)))),
        ("exif_nem_latin_utf8_latinkent", _jpeg(exif=_tiff_bejegyzesek(((315, 2, "雪".encode() + b"\x00", None),)))),
        ("exif_belso_nul_es_szokoz", _jpeg(exif=_tiff_bejegyzesek(((315, 2, belso_nul, None),)))),
        (
            "exif_byte_es_undefined_tipus",
            _jpeg(exif=_tiff_bejegyzesek(((315, 1, b"Artist", None), (33432, 7, b"Copy!", None)))),
        ),
        (
            "exif_ismetelt_nulla_darabszam",
            _jpeg(exif=_tiff_bejegyzesek(((315, 2, b"First", None), (315, 2, b"", 0)))),
        ),
        (
            "exif_ismetelt_ismeretlen_tipus",
            _jpeg(exif=_tiff_bejegyzesek(((315, 2, b"First", None), (315, 99, b"Junk", 1)))),
        ),
        (
            "exif_ismetelt_ervenyes_masodik",
            _jpeg(exif=_tiff_bejegyzesek(((315, 2, b"First", None), (315, 2, b"Second", None)))),
        ),
        (
            "exif_csonka_al_ifd",
            _jpeg(
                exif=_tiff_bejegyzesek(
                    ((315, 2, b"First", None), (34665, 4, struct.pack("<I", 0xFFFFFF), 1))
                )
            ),
        ),
        (
            "exif_nagy_endian",
            _jpeg(exif=_tiff_bejegyzesek(((315, 2, b"Big Endian", None),), byte_sorrend="MM")),
        ),
        ("exif_inline_negy_bajtnal_rovidabb", _jpeg(exif=_tiff_bejegyzesek(((315, 2, b"Li\x00", 3),)))),
        (
            "exif_ismetelt_prefix",
            _jpeg(exif=_tiff_bejegyzesek(((315, 2, b"First", None),)), exif_elo=b"Exif\x00\x00Exif\x00\x00"),
        ),
        (
            "jpeg_szemet_soi_utan",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Junk")), soif_bajtok=b"junk"),
        ),
        (
            "jpeg_sos_sof_elott",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Before")), sos_sof_elott=True),
        ),
        (
            "exif_byte_szerzoi_jog_utf8",
            _hex_minta(
                "ffd8ffe1002845786966000049492a0008000000010098820700060000001a00000000000000537a6162c3b3ffc0000b080002000301011100ffda0008010100003f00ffd9"
            ),
        ),
        (
            "exif_byte_szerzo_cp1250",
            _hex_minta(
                "ffd8ffe1002245786966000049492a000800000001003b01010002000000f5fb000000000000ffc0000b080002000301011100ffda0008010100003f00ffd9"
            ),
        ),
        (
            "exif_ifd_elso_olvashatatlan_bejegyzes",
            _hex_minta(
                "ffd8ffe1002e45786966000049492a000800000002000f01050005000000260000003b010200030000004162000000000000ffc0000b080002000301011100ffda0008010100003f00ffd9"
            ),
        ),
        (
            "exif_ifd_csonka_vege_elso_szerzovel",
            _hex_minta(
                "ffd8ffe1002245786966000049492a000800000005003b010200030000004162000000000000ffc0000b080002000301011100ffda0008010100003f00ffd9"
            ),
        ),
        (
            "exif_ifd_ismetelt_csonka_masodik",
            _hex_minta(
                "ffd8ffe1003445786966000049492a000800000002003b01020006000000260000003b010200090000002c00000000000000466972737400ffc0000b080002000301011100ffda0008010100003f00ffd9"
            ),
        ),
        (
            "exif_ifd_ismetelt_rovid_numerikus_masodik",
            _hex_minta(
                "ffd8ffe1003445786966000049492a000800000002003b01020006000000260000003b010300020000000100000000000000466972737400ffc0000b080002000301011100ffda0008010100003f00ffd9"
            ),
        ),
        (
            "photoshop_tulmeretezett_kesobbi_eroforras",
            _hex_minta(
                "ffd8ffed003f50686f746f73686f7020332e30003842494d04040000000000121c027800034361701c021900056b756c63733842494d040c0000000013887468756d62ffc0000b080002000301011100ffda0008010100003f00ffd9"
            ),
        ),
        (
            "photoshop_csonka_kovetkezo_eroforras_elveti_az_iptc_t",
            _hex_minta(
                "ffd8ffed002a50686f746f73686f7020332e30003842494d04040000000000081c027800034361703842494d0405ffc0000b080002000301011100ffda0008010100003f00ffd9"
            ),
        ),
        (
            "jpeg_szegmenskovi_szemet_es_exif",
            _hex_minta(
                "ffd8ffed002450686f746f73686f7020332e30003842494d04040000000000081c027800034361706a756e6bffe1002245786966000049492a000800000001003b010200030000004162000000000000ffc0000b080002000301011100ffda0008010100003f00ffd9"
            ),
        ),
        (
            "jpeg_hossz_nelkuli_fff0",
            _hex_minta(
                "ffd8ffed002450686f746f73686f7020332e30003842494d04040000000000081c02780003436170fff0ffc0000b080002000301011100ffda0008010100003f00ffd9"
            ),
        ),
        ("jpeg_eoi_utan_app13", b"\xff\xd8\xff\xd9" + iptc_app13 + so_frame + scan),
        ("jpeg_hossz_nelkuli_ffc8", b"\xff\xd8" + iptc_app13 + b"\xff\xc8" + so_frame + scan),
        ("jpeg_ismeretlen_ff01", b"\xff\xd8" + iptc_app13 + b"\xff\x01" + so_frame + scan),
        ("jpeg_ismeretlen_ff02", b"\xff\xd8" + iptc_app13 + b"\xff\x02" + so_frame + scan),
        ("jpeg_12_bites_sof", b"\xff\xd8" + iptc_app13 + _szegmens(0xC0, b"\x0c\x00\x02\x00\x03\x01\x01\x11\x00") + scan),
        (
            "jpeg_sof_ket_szinreteg",
            b"\xff\xd8" + iptc_app13 + _szegmens(0xC0, b"\x08\x00\x02\x00\x03\x02\x01\x11\x00\x02\x11\x00") + scan,
        ),
        ("jpeg_sof_nulla_magassag", b"\xff\xd8" + iptc_app13 + _szegmens(0xC0, b"\x08\x00\x00\x00\x03\x01\x01\x11\x00") + scan),
        ("jpeg_sof_nulla_szelesseg", b"\xff\xd8" + iptc_app13 + _szegmens(0xC0, b"\x08\x00\x02\x00\x00\x01\x01\x11\x00") + scan),
        ("jpeg_hossz_nullas_szegmens", b"\xff\xd8" + iptc_app13 + b"\xff\xe0\x00\x00" + so_frame + scan),
        ("jpeg_hossz_egyes_szegmens", b"\xff\xd8" + iptc_app13 + b"\xff\xe0\x00\x01" + so_frame + scan),
        (
            "photoshop_elotag_nelkul",
            _jpeg(iptc=_szegmens(0xED, b"nem Photoshop 3.0\x00" + _photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Ignored")))),
        ),
        (
            "photoshop_rovid_03ed_korabbit_megtart",
            _jpeg(iptc=_photoshop(_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Kept")) + _photoshop_eroforras(0x03ED, b"12"))),
        ),
        (
            "photoshop_rovid_03ed_0404_elott",
            _jpeg(
                iptc=_photoshop(
                    _photoshop_eroforras(0x03ED, b"12"),
                    _photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"After")),
                )
            ),
        ),
        (
            "jpeg_felbontas_12000x8000",
            _jpeg(
                iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Too large")),
                szelesseg=12000,
                magassag=8000,
            ),
        ),
        (
            "jpeg_felbontas_65535x65535",
            _jpeg(
                iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Too large")),
                szelesseg=65535,
                magassag=65535,
            ),
        ),
        *tuple(
            (
                f"jpeg_sof_{jelolo:02x}_tipus",
                _jpeg(
                    iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"SOF")),
                    soif_jelolo=jelolo,
                ),
            )
            for jelolo in (0xC1, 0xC2, 0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF)
        ),
        (
            "jpeg_sof_hossz_6_adatbajton",
            _jpeg(
                iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"SOF")),
                soif_adat=b"\x08\x00\x02\x00\x03\x03",
            ),
        ),
        (
            "jpeg_sof_hossz_7_adatbajton",
            _jpeg(
                iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"SOF")),
                soif_adat=b"\x08\x00\x02\x00\x03\x03\x01",
            ),
        ),
        (
            "jpeg_sof_hossz_8_adatbajton",
            _jpeg(
                iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"SOF")),
                soif_adat=b"\x08\x00\x02\x00\x03\x03\x01\x11",
            ),
        ),
        (
            "jpeg_sof_extra_komponens",
            _jpeg(
                iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"SOF")),
                soif_adat=b"\x08\x00\x02\x00\x03\x03\x01\x11\x00\x02\x11\x00",
            ),
        ),
        (
            "iptc_kiterjesztett_nulla_hossz_a_vegen",
            _hex_minta(
                "ffd8ffed002a50686f746f73686f7020332e30003842494d040400000000000e1c027800034361701c0219820000ffc0000b080002000301011100ffda0008010100003f00ffd9"
            ),
        ),
        *mintak_245(
            _iptc_mezo=_iptc_mezo,
            _jpeg=_jpeg,
            _jpeg_szegmensek=_jpeg_szegmensek,
            _photoshop=_photoshop,
            _photoshop_eroforras=_photoshop_eroforras,
            _szegmens=_szegmens,
            _tiff_bejegyzesek=_tiff_bejegyzesek,
            _tiff_magiaval=_tiff_magiaval,
        ),
    )


def _sor(nev: str, bajtok: bytes) -> str:
    picasapy_hiba = None
    try:
        eredmeny = read_file_metadata(Path(_aktualis_konyvtar) / f"{nev}.jpg")
    except Exception as hiba:
        eredmeny = None
        picasapy_hiba = f"{type(hiba).__module__}.{type(hiba).__name__}"
    return (
        "    IptcMeres { "
        f"nev: {_rust_szoveg(nev)}, "
        f"hex: {_rust_szoveg(bajtok.hex())}, "
        f"caption: {_rust_opcio(eredmeny.caption if eredmeny else None)}, "
        f"keywords: &[{', '.join(_rust_szoveg(kulcs) for kulcs in (eredmeny.keywords if eredmeny else ())) }], "
        f"artist: {_rust_opcio(eredmeny.artist if eredmeny else None)}, "
        f"copyright: {_rust_opcio(eredmeny.copyright if eredmeny else None)}, "
        f"picasapy_hiba: {_rust_opcio(picasapy_hiba)} "
        "},"
    )


_aktualis_konyvtar = ""


def main() -> None:
    sorok = [
        "//! A PicasaPy read_file_metadata futtatásával mért IPTC és EXIF szövegek.",
        "//! Az esetleges PicasaPy-kivételek neve szintén a futtatás kimenete.",
        "use super::IptcMeres;",
        "",
        "#[rustfmt::skip]",
        "pub(super) const IPTC_MERESEK: &[IptcMeres] = &[",
    ]
    with tempfile.TemporaryDirectory(prefix="picarust-iptc-", dir=os.environ.get("TMPDIR")) as ideiglenes:
        global _aktualis_konyvtar
        _aktualis_konyvtar = ideiglenes
        for nev, bajtok in _mintak():
            (Path(ideiglenes) / f"{nev}.jpg").write_bytes(bajtok)
        for nev, bajtok in _mintak():
            sorok.append(_sor(nev, bajtok))
    sorok.extend(("];", ""))
    sys.stdout.write("\n".join(sorok))


if __name__ == "__main__":
    main()
