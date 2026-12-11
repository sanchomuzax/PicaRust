"""A #439 regressziós mintáinak mérése a futtatott PicasaPy-val.

Futtatás (a PicasaPy forrása a `PICASAPY_SRC` környezeti változóból vagy a `PYTHONPATH`-ból jön):

    PICASAPY_SRC=<merce>/picasapy/src <venv>/bin/python \
        crates/pr-index/tests/pmp_439_picasapy_meres.py
"""

from __future__ import annotations

import os
import random
import struct
import sys
import tempfile
from datetime import datetime, timedelta, timezone
from pathlib import Path

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

if os.environ.get("PICASAPY_SRC"):
    sys.path.insert(0, os.environ["PICASAPY_SRC"])

from picasapy.ini.contact_names import central_contacts_path
from picasapy.ini.contacts_xml import (
    ContactXmlEntry,
    merge_contacts_xml,
    parse_contacts_xml,
    serialize_contacts_xml,
)
import picasapy.ini.contacts_xml as contacts_xml_module
from picasapy.pmpimport.rejtett_jelszo import read_hidden_password_hash


def _column(field_type: int, records: list[bytes]) -> bytes:
    header = struct.pack(
        "<IHHIHHI", 0x3FCCCCCD, field_type, 0x1332, 2, field_type, 0x1332, len(records)
    )
    return header + b"".join(record + (b"\0" if field_type in (0, 6) else b"") for record in records)


def _rust_str(value: str) -> str:
    return (
        '"'
        + value.replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("\n", "\\n")
        .replace("\r", "\\r")
        .replace("\t", "\\t")
        + '"'
    )


def _rust_opt_str(value: str | None) -> str:
    return f"Some({_rust_str(value)})" if value is not None else "None"


def _rust_bytes(data: bytes) -> str:
    return '"' + "".join(f"{byte:02x}" for byte in data) + '"'


def _rust_const_str(name: str, value: str) -> str:
    """`pub const` sor a rustfmt szerint: ha a szöveg a következő sorba elfér, oda törik."""
    literal = _rust_str(value)
    egysoros = f"pub const {name}: &str = {literal};"
    if len(egysoros) <= 100 or len(literal) + 5 > 100:
        return egysoros
    return f"pub const {name}: &str =\n    {literal};"


# Időbélyegek, amelyekre a `datetime.fromisoformat` egy-egy sajátossága vonatkozik.
IDO_KEZI = [
    "20250101T100000+0100", "20250101T100000+01:00", "20250101T10+0100", "20250101T10Z",
    "2025-01-01T10+01:00", "2025-01-01T10Z", "2025-01-01T10:00+01", "2025-01-01T100000+0100",
    "2025-01-01T10:00:00.1234567+01:00", "2025-01-01T10:00:00,123456789+01:00",
    "2025-01-01T10:00:00.+01:00", "2025-01-01T10:00:00z", "2025-01-01T10:00:00Z",
    "2025-01-01t10:00:00Z", "2025-01-01 10:00:00+01:00", "2025-01-01_10:00:00+01:00",
    "2025-01-01é10:00:00+01:00", "20250101+0100", "2025-01-01+01:00", "2025-01-01T",
    "2025-01-01T+01:00", "2025-W01-1T10:00:00+01:00", "2025W011T10:00:00+01:00",
    "2025-W01T10:00:00+01:00", "2025W01T10+01:00", "2025-W53-1T10Z", "2020-W53-1T10Z",
    "0001-W01-1T10Z", "9999-W52-6T10Z", "2025-001T10:00:00+01:00",
    "2025-01-01T10:00:00+0100:00", "2025-01-01T10:00:00+01:00:00",
    "2025-01-01T10:00:00+010000", "2025-01-01T10:00:00+01:00:00.123456",
    "2025-01-01T10:00:00+24:00", "2025-01-01T10:00:00+23:59", "2025-01-01T10:00:00-23:59:59.9",
    "2025-01-01T24:00:00+01:00", "2025-01-01T10:60:00+01:00", "2025-01-01T10:00:60+01:00",
    "2025-01-01T10:00:00-00:00", "2025-01-01T10:00:00Z ", "2025-01-01T10:00:00 Z",
    "2025-01-01T10:00:00ZZ", "2025-01-01T10x+01:00", "2025-01-01T10:00x+01:00",
    "2025-01-01T10:00:00x+01:00", "2025-01-01T10xx+01:00", "2025-01-01T10:+01:00",
    "2025-01-01T10:00:00:5+01:00", "2025-02-29T10:00:00Z", "2024-02-29T10:00:00Z",
    "0000-01-01T10:00:00Z", "0001-01-01T00:00:00+01:00", "9999-12-31T23:59:59-23:59",
    "2025-01-01T10:00:00+1:00", "2025-01-01T10:00:00+1", "2025-01-01T10:00:00+100",
    "2025-01-01T10:0:00Z", "2025-1-01T10:00:00Z", "2025-01-01TT10:00:00Z",
    "2025-01-01T10:00.5+01:00", "2025-01-01T10.5+01:00", "2025-01-01T10:00:00+01:00.5",
    "2025-01-01T10:00:00+0100.123456", "2025-01-01T10:00:00+00:60", "2025-01-01T1+01:00",
    "2025-01-01T10:00:00", "2025-01-01T10:00:00+", "20250101 100000Z", "2025-0101T10:00:00Z",
    "202501-01T10:00:00Z", "2025-01-01T10:00:00\u00a0Z", "\uff12025-01-01T10:00:00Z",
    "2025-01-01T1000+0100", "2025-01-01T100000123+0100", "2025-01-01T10:0000Z",
]
IDO_ALAPOK = [
    "2025-01-01T10:00:00+01:00", "20250101T100000+0100", "2025-01-01T10Z",
    "2025-W01-1T10:00:00.5+01:00", "2025W011T1000-0530", "2025-01-01 10:00+01",
    "2024-02-29T23:59:59.999999+23:59",
]


def _ido_ervenyes(szoveg: str) -> bool:
    """A PicasaPy szabálya (`contacts_xml.py`): ISO-8601 és van időzónája."""
    try:
        return datetime.fromisoformat(szoveg).tzinfo is not None
    except ValueError:
        return False


def _ido_mintak(darab: int = 200) -> tuple[list[str], list[str]]:
    """A kézi lista és rögzített magú, egy-két karakteres rontások, a PicasaPy ítéletével."""
    veletlen = random.Random(439)
    jelek = "0123456789-+:.,TWZzx _"
    elfogadott = [s for s in IDO_KEZI if _ido_ervenyes(s)]
    elutasitott = [s for s in IDO_KEZI if not _ido_ervenyes(s)]
    latott = set(IDO_KEZI)
    uj_igaz: list[str] = []
    uj_hamis: list[str] = []
    for _ in range(40000):
        betuk = list(veletlen.choice(IDO_ALAPOK))
        for _ in range(veletlen.choice((1, 1, 2))):
            hely = veletlen.randrange(len(betuk) + 1)
            muvelet = veletlen.choice(("beszur", "torol", "csere"))
            if muvelet == "beszur" or hely == len(betuk):
                betuk.insert(hely, veletlen.choice(jelek))
            elif muvelet == "torol":
                del betuk[hely]
            else:
                betuk[hely] = veletlen.choice(jelek)
        szoveg = "".join(betuk)
        if szoveg in latott:
            continue
        latott.add(szoveg)
        (uj_igaz if _ido_ervenyes(szoveg) else uj_hamis).append(szoveg)
    return elfogadott + uj_igaz[:darab], elutasitott + uj_hamis[:darab]


def _nevjegy_xml(idok: list[tuple[str, str]]) -> str:
    sorok = "".join(
        f'<contact id="{azon}" name="Nev {azon}" modified_time="{ido}" local_contact="1"/>'
        for azon, ido in idok
    )
    return f"<contacts>{sorok}</contacts>"


def _egyesites_minta(root: Path, nev: str, forras: bytes, kozponti: bytes | None):
    """Egy egyesítés a PicasaPy-val: (változás vagy None hiba esetén, a központi fájl utána)."""
    mappa = root / nev
    mappa.mkdir()
    forras_ut = mappa / "forras.xml"
    cel = mappa / "contacts.xml"
    forras_ut.write_bytes(forras)
    if kozponti is not None:
        cel.write_bytes(kozponti)
    try:
        valtozas = merge_contacts_xml(forras_ut, cel)
    except ValueError:
        valtozas = None
    utana = cel.read_text(encoding="utf-8") if cel.exists() else ""
    return valtozas, utana


def _jog_minta(root: Path, atom_forras: str, kezdo: str) -> int:
    """A meglévő központi fájl jogai az átírás után (`write_atomic`, `preserve_mode`)."""
    mappa = root / "jogok"
    mappa.mkdir()
    forras_ut = mappa / "forras.xml"
    cel = mappa / "contacts.xml"
    forras_ut.write_text(atom_forras, encoding="utf-8")
    cel.write_text(kezdo, encoding="utf-8")
    cel.chmod(0o604)
    merge_contacts_xml(forras_ut, cel)
    return cel.stat().st_mode & 0o777


def _egyesites_mintak(root: Path, atom_forras: str, kezdo: str, klasszikus: str):
    """BOM-os és nem szabványos időbélyegű fájlok egyesítése, rögzített órával."""
    nem_szabvanyos = [
        ("a1", "20250101T100000+0100"),
        ("a2", "20250101T10+0100"),
        ("a3", "2025-01-01T10:00:00.123456789+01:00"),
        ("a4", "2025-01-01T10:00:00z"),
        ("a5", "2025-01-01T10:00:00"),
        ("a6", "2025-01-01T10Z"),
    ]
    meglevo = nem_szabvanyos[:3] + [nem_szabvanyos[5]]
    bom = b"\xef\xbb\xbf"
    esetek = [
        ("bom_forras", bom + klasszikus.encode(), None),
        ("bom_deklaraciot_kovet", bom + (b"<?xml version='1.0' encoding='utf-8'?>\n") + klasszikus.encode(), None),
        ("bom_kozponti", atom_forras.encode(), bom + kezdo.encode()),
        ("dupla_bom", bom + bom + klasszikus.encode(), None),
        ("idok_a_forrasban", _nevjegy_xml(nem_szabvanyos).encode(), None),
        ("idok_a_kozpontiban", atom_forras.encode(), _nevjegy_xml(meglevo).encode()),
        ("kis_z_a_kozpontiban", atom_forras.encode(), _nevjegy_xml([nem_szabvanyos[3]]).encode()),
    ]
    return [
        (nev, forras, kozponti, *_egyesites_minta(root, nev, forras, kozponti))
        for nev, forras, kozponti in esetek
    ]


class _FagyasztottDatum(datetime):
    @classmethod
    def now(cls, tz=None):
        return cls(2025, 1, 2, 3, 4, 5, tzinfo=timezone(timedelta(hours=1)))

    def astimezone(self, tz=None):
        if tz is None:
            return self
        return super().astimezone(tz)


def main() -> None:
    tmp_root = Path(__file__).resolve().parents[3] / ".tmp"
    tmp_root.mkdir(exist_ok=True)

    # 1. Rejtett mappák jelszava (catdata_name.pmp + catdata_info.pmp)
    jelszo_mintak: list[tuple[str, bytes | None, bytes | None, str | None]] = []
    esetek: list[tuple[str, bytes | None, bytes | None]] = [
        (
            "kisbetu_szokoz",
            _column(0, [b"Other", b"  hidden folders  "]),
            _column(0, [b"ignored", b"0123456789ABCDEF0123456789abcdef"]),
        ),
        (
            "casefold_szokoz_md5",
            _column(0, ["Hidden Folder\u017f".encode("utf-8")]),
            _column(0, [b" \tAABBCCDDEEFF00112233445566778899\n"]),
        ),
        (
            "elso_talalat_dont_hibas_md5",
            _column(0, [b"Hidden Folders", b"Hidden Folders"]),
            _column(0, [b"not-md5", b"0123456789abcdef0123456789abcdef"]),
        ),
        (
            "nem_szoveg_nev_es_talalat",
            _column(0, [b"x", b"Hidden Folders"]),
            _column(0, [b"x", b"fedcba9876543210fedcba9876543210"]),
        ),
        (
            "nem_szoveg_oszlop",
            _column(1, [struct.pack("<I", 42)]),
            _column(0, [b"0123456789abcdef0123456789abcdef"]),
        ),
        (
            "rovid_info_oszlop",
            _column(0, [b"a", b"Hidden Folders"]),
            _column(0, [b"0123456789abcdef0123456789abcdef"]),
        ),
        (
            "hianyzo_info",
            _column(0, [b"Hidden Folders"]),
            None,
        ),
        (
            "serult_nev_pmp",
            b"BAD!",
            _column(0, [b"0123456789abcdef0123456789abcdef"]),
        ),
    ]
    for nev, name_bytes, info_bytes in esetek:
        with tempfile.TemporaryDirectory(prefix="pmp-439-pwd-", dir=tmp_root) as tmp:
            d = Path(tmp)
            if name_bytes is not None:
                (d / "catdata_name.pmp").write_bytes(name_bytes)
            if info_bytes is not None:
                (d / "catdata_info.pmp").write_bytes(info_bytes)
            vart = read_hidden_password_hash(d)
            jelszo_mintak.append((nev, name_bytes, info_bytes, vart))

    # 2. contacts.xml mérés
    with tempfile.TemporaryDirectory(prefix="pmp-439-xml-", dir=tmp_root) as tmp:
        root = Path(tmp)
        kozponti_rel = central_contacts_path(root / "index.sqlite").relative_to(root).as_posix()

        klasszikus_forras = (
            '<contacts>'
            '<contact id="00000000000000AB" name="Anna &amp; &quot;Bob&quot; &lt;C&gt;" '
            'modified_time="2025-01-01T10:00:00+01:00" local_contact="0"/>'
            '<contact id="bad_id" name="Kihagyando"/>'
            '</contacts>'
        )
        src_a = root / "src_a.xml"
        dst_a = root / "dst_a" / "contacts" / "contacts.xml"
        src_a.write_text(klasszikus_forras, encoding="utf-8")
        changed_a = merge_contacts_xml(src_a, dst_a)
        xml_a = dst_a.read_text(encoding="utf-8")

        atom_forras = (
            '<feed xmlns="http://www.w3.org/2005/Atom" '
            'xmlns:gphoto="http://schemas.google.com/photos/2007">'
            '<entry><gphoto:personid2>00000000000000ab</gphoto:personid2>'
            '<gphoto:fullname>Uj Nev</gphoto:fullname></entry>'
            '<entry><gphoto:personid2>00000000000000cd</gphoto:personid2>'
            '<gphoto:fullname>Kiss Eva</gphoto:fullname></entry>'
            '</feed>'
        )
        kezdo_b = serialize_contacts_xml(
            (
                ContactXmlEntry(
                    person_id="0000000000000001",
                    name="Marad",
                    modified_time="2024-05-06T07:08:09+02:00",
                    local_contact="1",
                ),
                ContactXmlEntry(
                    person_id="00000000000000AB",
                    name="Regi Nev",
                    modified_time="2024-01-01T00:00:00+00:00",
                    local_contact="1",
                ),
            )
        )
        src_b = root / "src_b.xml"
        dst_b = root / "dst_b" / "contacts.xml"
        dst_b.parent.mkdir(parents=True)
        src_b.write_text(atom_forras, encoding="utf-8")
        dst_b.write_text(kezdo_b, encoding="utf-8")
        contacts_xml_module.datetime = _FagyasztottDatum
        changed_b1 = merge_contacts_xml(src_b, dst_b)
        changed_b2 = merge_contacts_xml(src_b, dst_b)
        atom_ido = next(
            entry.modified_time
            for entry in parse_contacts_xml(dst_b.read_text(encoding="utf-8"))
            if entry.person_id == "00000000000000ab"
        )

        # 3. BOM és nem szabványos időbélyeg (a rögzített órával)
        egyesitesek = _egyesites_mintak(root, atom_forras, kezdo_b, klasszikus_forras)
        jog_utana = _jog_minta(root, atom_forras, kezdo_b)

    ido_igaz, ido_hamis = _ido_mintak()

    out_path = Path(__file__).resolve().parent / "data" / "pmp_439_picasapy_meres.rs"
    lines = [
        "// Generált fájl: a PicasaPy futtatott kimenete a #439 regressziós mintáiról.",
        "pub struct JelszoMinta {",
        "    pub nev: &'static str,",
        "    pub name_pmp_hex: Option<&'static str>,",
        "    pub info_pmp_hex: Option<&'static str>,",
        "    pub vart: Option<&'static str>,",
        "}",
        "",
        "pub const PICASAPY_JELSZO_MINTAK: &[JelszoMinta] = &[",
    ]
    for nev, name_b, info_b, vart in jelszo_mintak:
        name_s = f"Some({_rust_bytes(name_b)})" if name_b is not None else "None"
        info_s = f"Some({_rust_bytes(info_b)})" if info_b is not None else "None"
        lines.append(
            f"    JelszoMinta {{ nev: {_rust_str(nev)}, name_pmp_hex: {name_s}, info_pmp_hex: {info_s}, vart: {_rust_opt_str(vart)} }},"
        )
    lines.extend(
        [
            "];",
            _rust_const_str("PICASAPY_KOZPONTI_RELATIV_UT", kozponti_rel),
            _rust_const_str("PICASAPY_KLASSZIKUS_FORRAS", klasszikus_forras),
            f"pub const PICASAPY_KLASSZIKUS_VALTOZAS: usize = {changed_a};",
            _rust_const_str("PICASAPY_KLASSZIKUS_KIMENET", xml_a),
            _rust_const_str("PICASAPY_ATOM_KEZDO", kezdo_b),
            _rust_const_str("PICASAPY_ATOM_FORRAS", atom_forras),
            f"pub const PICASAPY_ATOM_ELSO_VALTOZAS: usize = {changed_b1};",
            f"pub const PICASAPY_ATOM_MASODIK_VALTOZAS: usize = {changed_b2};",
            _rust_const_str("PICASAPY_ATOM_MERES_IDO", atom_ido),
            "#[cfg(unix)]",
            f"pub const PICASAPY_JOG_UTANA: u32 = 0o{jog_utana:o};",
            "pub struct EgyesitesMinta {",
            "    pub nev: &'static str,",
            "    pub forras_hex: &'static str,",
            "    pub kozponti_hex: Option<&'static str>,",
            "    pub valtozas: Option<usize>,",
            "    pub utana: &'static str,",
            "}",
            "",
            "pub const PICASAPY_EGYESITES_MINTAK: &[EgyesitesMinta] = &[",
        ]
    )
    for nev, forras, kozponti, valtozas, utana in egyesitesek:
        kozponti_s = f"Some({_rust_bytes(kozponti)})" if kozponti is not None else "None"
        valtozas_s = f"Some({valtozas})" if valtozas is not None else "None"
        lines.extend(
            [
                "    EgyesitesMinta {",
                f"        nev: {_rust_str(nev)},",
                f"        forras_hex: {_rust_bytes(forras)},",
                f"        kozponti_hex: {kozponti_s},",
                f"        valtozas: {valtozas_s},",
                f"        utana: {_rust_str(utana)},",
                "    },",
            ]
        )
    lines.append("];")
    for nev, lista in (
        ("PICASAPY_IDO_ELFOGADOTT", ido_igaz),
        ("PICASAPY_IDO_ELUTASITOTT", ido_hamis),
    ):
        lines.append(f"pub const {nev}: &[&str] = &[")
        lines.extend(f"    {_rust_str(szoveg)}," for szoveg in lista)
        lines.append("];")
    lines.append("")
    out_path.write_text("\n".join(lines), encoding="utf-8")
    print(f"Wrote {out_path}")


if __name__ == "__main__":
    main()
