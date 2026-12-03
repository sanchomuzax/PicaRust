"""A #245 sérült JPEG-esetei, méréseiket a fő fixture-generátor írja ki."""

from __future__ import annotations

from collections.abc import Callable


def mintak_245(
    *,
    _iptc_mezo: Callable[..., bytes],
    _jpeg: Callable[..., bytes],
    _jpeg_szegmensek: Callable[..., bytes],
    _photoshop: Callable[..., bytes],
    _photoshop_eroforras: Callable[..., bytes],
    _szegmens: Callable[..., bytes],
    _tiff_bejegyzesek: Callable[..., bytes],
    _tiff_magiaval: Callable[..., bytes],
) -> tuple[tuple[str, bytes], ...]:
    import struct

    so_frame = _szegmens(0xC0, b"\x08\x00\x02\x00\x03\x01\x01\x11\x00")
    scan = _szegmens(0xDA, b"\x01\x01\x00\x00\x3f\x00")
    iptc_app13 = _photoshop(_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Cap")))
    jfif_dpi = _szegmens(0xE0, b"JFIF\x00\x01\x01\x01\x00H\x00H\x00\x00")
    exif_elotag = b"Exif\x00\x00"
    exif_forditott_magia = (
        (
            "245_exif_tiff_forditott_magia_ii",
            _tiff_magiaval(
                _tiff_bejegyzesek(((315, 2, b"Artist\x00", None),)), b"\x00*"
            ),
        ),
        (
            "245_exif_tiff_forditott_magia_mm",
            _tiff_magiaval(
                _tiff_bejegyzesek(
                    ((315, 2, b"Artist\x00", None),), byte_sorrend="MM"
                ),
                b"*\x00",
            ),
        ),
        (
            "245_exif_tiff_mm_hibas_magia_2b",
            _tiff_magiaval(
                _tiff_bejegyzesek(
                    ((315, 2, b"Artist\x00", None),), byte_sorrend="MM"
                ),
                b"\x00+",
            ),
        ),
    )
    return (
        (
            "245_jfif_dpi_hibas_exif",
            _jpeg_szegmensek(
                _szegmens(0xE0, b"JFIF\x00\x01\x01\x01\x00H\x00H\x00\x00"),
                _szegmens(0xE1, b"Exif\x00\x00II"),
                iptc_app13, so_frame, scan,
            ),
        ),
        (
            "245_jfif_unit0_hibas_exif",
            _jpeg_szegmensek(
                _szegmens(0xE0, b"JFIF\x00\x01\x01\x00\x00H\x00H\x00\x00"),
                _szegmens(0xE1, exif_elotag + b"XXXXXXXX"),
                iptc_app13, so_frame, scan,
            ),
        ),
        (
            "245_jfif_dpi_nem_tiff_8_bajtos_exif",
            _jpeg_szegmensek(
                jfif_dpi, _szegmens(0xE1, exif_elotag + b"XXXXXXXX"),
                iptc_app13, so_frame, scan,
            ),
        ),
        (
            "245_jfif_ures_exif_6_bajt",
            _jpeg_szegmensek(
                jfif_dpi, _szegmens(0xE1, exif_elotag), iptc_app13, so_frame, scan,
            ),
        ),
        (
            "245_jfif_ismetelt_exif_prefix_12_bajt",
            _jpeg_szegmensek(
                jfif_dpi, _szegmens(0xE1, exif_elotag + exif_elotag),
                iptc_app13, so_frame, scan,
            ),
        ),
        (
            "245_jfif_rovid_hibas_exif",
            _jpeg_szegmensek(
                _szegmens(0xE0, b"JFIF\x00\x01\x01\x01"),
                _szegmens(0xE1, exif_elotag + b"XXXXXXXX"),
                iptc_app13, so_frame, scan,
            ),
        ),
        *tuple((nev, _jpeg(exif=tiff)) for nev, tiff in exif_forditott_magia),
        (
            "245_exif_tiff_ii_hibas_magia_00_2b",
            _jpeg(
                exif=_tiff_magiaval(
                    _tiff_bejegyzesek(((315, 2, b"Artist\x00", None),)), b"\x00+"
                )
            ),
        ),
        (
            "245_jpeg_tobb_sof_elso_nagy_masodik_ervenyes",
            _jpeg_szegmensek(
                iptc_app13, _szegmens(0xC0, b"\x08\x1f\x40\x2e\xe0\x01\x01\x11\x00"), so_frame, scan
            ),
        ),
        ("245_jpeg_sof_egybajtos_hossz", _jpeg_szegmensek(iptc_app13, b"\xff\xc0\x00\x01", so_frame, scan)),
        ("245_jpeg_sos_egybajtos_hossz", _jpeg_szegmensek(iptc_app13, so_frame, b"\xff\xda\x00\x01")),
        ("245_jpeg_dqt_csonka_tabla", _jpeg_szegmensek(iptc_app13, b"\xff\xdb\x00\x03\x00", so_frame, scan)),
        (
            "245_iptc_810_tulhosszu_hossz",
            _jpeg(
                iptc=_photoshop_eroforras(
                    0x0404,
                    _iptc_mezo(2, 120, b"Before") + b"\x1c\x08\x0a\xff" + _iptc_mezo(2, 120, b"After"),
                )
            ),
        ),
        (
            "245_iptc_csonka_kiterjesztett_hossz",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Before") + b"\x1c\x02\x78\x81\x00")),
        ),
        (
            "245_photoshop_hibas_verzio_8bim",
            _jpeg_szegmensek(
                _szegmens(0xED, b"Photoshop 3.1\x00" + _photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Ignored"))),
                so_frame,
                scan,
            ),
        ),
        ("245_exif_hatos_bajtos_elotag", _jpeg(exif=_tiff_bejegyzesek(((315, 2, b"Artist\x00", None),)))),
        *tuple(
            (
                f"245_jpeg_nem_sof_{jelolo:02x}_jelolo",
                _jpeg_szegmensek(
                    iptc_app13,
                    _szegmens(jelolo, b"\x08\x00\x02\x00\x03\x01\x01\x11\x00"),
                    scan,
                ),
            )
            for jelolo in (0xC4, 0xCC)
        ),
        *tuple(
            (
                f"245_photoshop_03ed_{hossz}_bajtos",
                _jpeg(
                    iptc=_photoshop(
                        _photoshop_eroforras(0x03ED, b"A" * hossz),
                        _photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"After")),
                    )
                ),
            )
            for hossz in (13, 14)
        ),
        (
            "245_iptc_810_a_blokk_elejen",
            _jpeg(iptc=_photoshop_eroforras(0x0404, b"\x1c\x08\x0a\x00\x00" + _iptc_mezo(2, 120, b"After"))),
        ),
        (
            "245_iptc_9es_csoport_utana_felirat",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(9, 120, b"Group") + _iptc_mezo(2, 120, b"Caption"))),
        ),
        (
            "245_jpeg_sof_negy_reteg",
            _jpeg_szegmensek(
                iptc_app13,
                _szegmens(0xC0, b"\x08\x00\x02\x00\x03\x04\x01\x11\x00\x02\x11\x00\x03\x11\x00\x04\x11\x00"),
                scan,
            ),
        ),
        *tuple(
            (
                f"245_jpeg_sof_keppont_hatar_{magassag}",
                _jpeg(
                    iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Boundary")),
                    szelesseg=3277,
                    magassag=magassag,
                ),
            )
            for magassag in (27305, 27306)
        ),
        (
            "245_iptc_kiterjesztett_hossz_nemnulla_otodik_bajt",
            _jpeg(
                iptc=_photoshop_eroforras(
                    0x0404,
                    b"\x1c\x02\x78\x81\x7f\x03Cap" + _iptc_mezo(2, 25, b"After"),
                )
            ),
        ),
        (
            "245_jpeg_utolso_app13_0404",
            _jpeg(
                iptc=(
                    _photoshop(_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"First")))
                    + _photoshop(_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Last")))
                )
            ),
        ),
        (
            "245_jpeg_ff00_sof_elott",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Escaped")), soif_bajtok=b"\xff\x00"),
        ),
        (
            "245_jpeg_ff00_utan_szemet",
            _jpeg(iptc=_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Escaped")), soif_bajtok=b"\xff\x00Q"),
        ),
        ("245_jpeg_fajlvegi_ff", b"\xff\xd8" + iptc_app13 + b"\xff"),
        (
            "245_exif_ifd_bejegyzes_a_puffer_vegen",
            _jpeg(exif=b"II*\x00\x08\x00\x00\x00" + struct.pack("<H", 2) + struct.pack("<HHI", 315, 2, 4) + b"Test"),
        ),
        (
            "245_photoshop_30_8bim_iptc",
            _jpeg(iptc=_photoshop(_photoshop_eroforras(0x0404, _iptc_mezo(2, 120, b"Accepted")))),
        ),
        (
            "245_iptc_ures_kulcsszo",
            _jpeg(
                iptc=_photoshop_eroforras(
                    0x0404,
                    _iptc_mezo(2, 25, b"Before")
                    + _iptc_mezo(2, 25, b"")
                    + _iptc_mezo(2, 25, b"After"),
                )
            ),
        ),
        (
            "245_iptc_kulcsszo_csonka_ures",
            _jpeg(iptc=_photoshop_eroforras(0x0404, b"\x1c\x02\x19\x00\x01")),
        ),
        *_exif_fejlec_mintak(
            _jpeg_szegmensek=_jpeg_szegmensek,
            _szegmens=_szegmens,
            _tiff_bejegyzesek=_tiff_bejegyzesek,
            _tiff_magiaval=_tiff_magiaval,
            utotag=(iptc_app13, so_frame, scan),
        ),
        *_csonka_hossz_mintak(
            _iptc_mezo=_iptc_mezo,
            _jpeg=_jpeg,
            _photoshop_eroforras=_photoshop_eroforras,
        ),
        *_rovid_app_mintak(
            _jpeg_szegmensek=_jpeg_szegmensek,
            _szegmens=_szegmens,
            utotag=(iptc_app13, so_frame, scan),
        ),
        *_icc_mintak(
            _jpeg_szegmensek=_jpeg_szegmensek,
            _szegmens=_szegmens,
            iptc_app13=iptc_app13,
            so_frame=so_frame,
            scan=scan,
        ),
    )


def _exif_fejlec_mintak(
    *,
    _jpeg_szegmensek: Callable[..., bytes],
    _szegmens: Callable[..., bytes],
    _tiff_bejegyzesek: Callable[..., bytes],
    _tiff_magiaval: Callable[..., bytes],
    utotag: tuple[bytes, ...],
) -> tuple[tuple[str, bytes], ...]:
    """BigTIFF-fejléc, JFIF mértékegységek és a 8 bájtos TIFF-fej határa.

    A `kivetel_` előtagú esetekben a PicasaPy olvasója kivétellel áll meg.
    """

    def jfif(egyseg: int) -> bytes:
        return _szegmens(0xE0, b"JFIF\x00\x01\x01" + bytes([egyseg]) + b"\x00H\x00H\x00\x00")

    def exif_jpeg(tiff: bytes, *elol: bytes) -> bytes:
        return _jpeg_szegmensek(*elol, _szegmens(0xE1, b"Exif\x00\x00" + tiff), *utotag)

    bigtiff = _tiff_magiaval(
        _tiff_bejegyzesek(((315, 2, b"Artist\x00", None), (33432, 2, b"Jog\x00", None))),
        b"+\x00",
    )
    ii_fej = b"II*\x00\x08\x00\x00\x00"
    mm_fej = b"MM\x00*\x00\x00\x00\x08"
    return (
        ("245_exif_bigtiff_ii_klasszikus_ifd", exif_jpeg(bigtiff)),
        ("kivetel_245_jfif_dpi_bigtiff_ii", exif_jpeg(bigtiff, jfif(1))),
        ("245_jfif_unit2_hibas_exif", exif_jpeg(b"XXXXXXXX", jfif(2))),
        ("245_jfif_unit3_hibas_exif", exif_jpeg(b"XXXXXXXX", jfif(3))),
        ("245_exif_ervenyes_magia_4_bajt", exif_jpeg(ii_fej[:4])),
        ("245_exif_ervenyes_magia_7_bajt", exif_jpeg(ii_fej[:7])),
        ("kivetel_245_jfif_dpi_ii_magia_4_bajt", exif_jpeg(ii_fej[:4], jfif(1))),
        ("kivetel_245_jfif_dpi_ii_magia_7_bajt", exif_jpeg(ii_fej[:7], jfif(1))),
        ("kivetel_245_jfif_dpi_mm_magia_4_bajt", exif_jpeg(mm_fej[:4], jfif(1))),
        ("245_jfif_dpi_ii_magia_8_bajt", exif_jpeg(ii_fej, jfif(1))),
    )


def _csonka_hossz_mintak(
    *,
    _iptc_mezo: Callable[..., bytes],
    _jpeg: Callable[..., bytes],
    _photoshop_eroforras: Callable[..., bytes],
) -> tuple[tuple[str, bytes], ...]:
    """A blokk végén félbeszakadt kiterjesztett IPTC-hossz."""
    esetek = (
        ("82_egy_szamjegy", b"\x82\x00\x05"),
        ("84_harom_szamjegy", b"\x84\x03Cap"),
        ("84_also_bajt_nemnulla", b"\x84\x03\x00\x00\x01"),
        ("82_nulla_ertek", b"\x82\x00\x00"),
        ("84_nulla_ertek", b"\x84\x00\x00\x00\x00"),
        ("82_szamjegy_nelkul", b"\x82\x00"),
    )
    return (
        *tuple(
            (
                f"245_iptc_csonka_hossz_{nev}",
                _jpeg(iptc=_photoshop_eroforras(0x0404, b"\x1c\x02\x78" + farok)),
            )
            for nev, farok in esetek
        ),
        (
            "245_iptc_csonka_hossz_korabbi_felirat_utan",
            _jpeg(
                iptc=_photoshop_eroforras(
                    0x0404, _iptc_mezo(2, 120, b"Before") + b"\x1c\x02\x78\x82\x00\x05"
                )
            ),
        ),
    )


def _rovid_app_mintak(
    *,
    _jpeg_szegmensek: Callable[..., bytes],
    _szegmens: Callable[..., bytes],
    utotag: tuple[bytes, ...],
) -> tuple[tuple[str, bytes], ...]:
    """Rövid JFIF APP0 és Adobe APP14 a határ két oldalán, idegen jelölőben is."""
    jfif = b"JFIF\x00\x01\x01\x01"
    adobe = b"Adobe\x00\x64\x00"

    def elol(jelolo: int, adat: bytes) -> bytes:
        return _jpeg_szegmensek(_szegmens(jelolo, adat), *utotag)

    iptc_app13, so_frame, scan = utotag
    return (
        *tuple((f"245_jfif_app0_{n}_bajt", elol(0xE0, jfif[:n])) for n in (4, 5, 6, 7, 8)),
        *tuple((f"245_adobe_app14_{n}_bajt", elol(0xEE, adobe[:n])) for n in (5, 6, 7, 8)),
        (
            "245_jfif_app0_5_bajt_sof_utan",
            _jpeg_szegmensek(iptc_app13, so_frame, _szegmens(0xE0, jfif[:5]), scan),
        ),
        ("245_jfif_elotag_app1_ben", elol(0xE1, jfif[:5])),
        ("245_adobe_elotag_app13_ban", elol(0xED, adobe[:5])),
    )


def _icc_mintak(
    *,
    _jpeg_szegmensek: Callable[..., bytes],
    _szegmens: Callable[..., bytes],
    iptc_app13: bytes,
    so_frame: bytes,
    scan: bytes,
) -> tuple[tuple[str, bytes], ...]:
    """Rövid ICC APP2: a Pillow a SOF-nál a rendezés szerinti első darabot vizsgálja."""
    elotag = b"ICC_PROFILE\x00"

    def icc(farok: bytes, jelolo: int = 0xE2) -> bytes:
        return _szegmens(jelolo, elotag + farok)

    def sof_elott(*darabok: bytes) -> bytes:
        return _jpeg_szegmensek(*darabok, iptc_app13, so_frame, scan)

    hosszu_elso = icc(b"\x01\x02abcd")
    hosszu_masodik = icc(b"\x02\x02abcd")
    return (
        ("245_icc_nul_nelkul_11_bajt", sof_elott(_szegmens(0xE2, elotag[:11]))),
        ("245_icc_12_bajt_sof_elott", sof_elott(icc(b""))),
        ("245_icc_13_bajt_sof_elott", sof_elott(icc(b"\x01"))),
        ("245_icc_14_bajt_sof_elott", sof_elott(icc(b"\x01\x01"))),
        ("245_icc_13_bajt_sof_utan", _jpeg_szegmensek(iptc_app13, so_frame, icc(b"\x01"), scan)),
        ("245_icc_hosszu_rendezve_elol", sof_elott(icc(b"\x02"), hosszu_elso)),
        ("245_icc_rovid_13_rendezve_elol", sof_elott(hosszu_masodik, icc(b"\x01"))),
        ("245_icc_rovid_12_rendezve_elol", sof_elott(hosszu_elso, icc(b""))),
        (
            "245_icc_masodik_sof_elott_rovid",
            _jpeg_szegmensek(hosszu_elso, iptc_app13, so_frame, icc(b"\x02"), so_frame, scan),
        ),
        ("245_icc_elotag_app3_ban", sof_elott(icc(b"\x01", jelolo=0xE3))),
    )
