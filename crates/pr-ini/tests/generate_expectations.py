#!/usr/bin/env python3
"""A PicasaPy-mérésekből előállítja a Rust-teszt elvárástábláját.

Futtatás a munkafa gyökeréből, miután beállítottad a PICASAPY_SRC változót:

    PICASAPY_SRC="$PICASAPY_SRC" TMPDIR=.tmp python3 crates/pr-ini/tests/generate_expectations.py | cmp - crates/pr-ini/tests/data/expected.rs
    PICASAPY_SRC="$PICASAPY_SRC" TMPDIR=.tmp python3 crates/pr-ini/tests/generate_expectations.py > crates/pr-ini/tests/data/expected.rs
    PICASAPY_SRC="$PICASAPY_SRC" python3 crates/pr-ini/tests/generate_expectations.py --casefold-table > crates/pr-ini/src/casefold_table.rs

A PICASAPY_SRC a PicasaPy src könyvtárára mutat. A TMPDIR a munkafa .tmp
mappája legyen, mert a mérés rövid életű fájlokat hoz létre.
"""

from __future__ import annotations

import os
import sys
import tempfile
import unicodedata
import argparse
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Minta:
    nev: str
    forras: str
    bajtok: bytes
    lekerdezesek: tuple[tuple[str, str], ...] = ()


def utf8(nev: str, forras: str, szoveg: str, lekerdezesek=()) -> Minta:
    return Minta(nev, forras, szoveg.encode("utf-8"), tuple(lekerdezesek))


def mintak() -> list[Minta]:
    hossz = b"[a.jpg]\nkey=" + b"x" * 65_536 + b"\n"
    feher = "\t\x0b\x0c" + "".join(chr(codepoint) for codepoint in range(0x1C, 0x20))
    feher += "\u00a0\u0085\u3000"
    return [
        Minta("empty_file", "saját szélső eset", b""),
        Minta("bom_only", "saját szélső eset", b"\xef\xbb\xbf"),
        utf8("comments_only", "test_parser.py:verbatim_garbage", "; megjegyzes\r\n# masik\n"),
        utf8("preamble", "test_parser.py:preamble_before_first_section", "kósza sor\n\nname=ertek\r\n"),
        utf8("crlf", "test_parser.py:SAMPLE", "[a.jpg]\r\nk=v\r\n"),
        utf8("lf", "test_parser.py:lf_byte_exact", "[a.jpg]\nk=v\n"),
        Minta("cr_only", "saját szélső eset", b"[a.jpg]\rk=v\r"),
        utf8("mixed", "saját szélső eset", "[a.jpg]\r\nk=v\nx=y\r\n; vege\n"),
        utf8("unterminated", "test_parser.py:add_section_closes_unterminated_last_line", "[a.jpg]\nk=v"),
        utf8("blank_tail", "saját szélső eset", "[ures.jpg]\n\n\n"),
        utf8("header_whitespace", "saját szélső eset", "  [ nev ]  \n k=v\n"),
        utf8("missing_close", "saját szélső eset", "[hibas\nk=v\n[jo]\n"),
        utf8("empty_header", "saját szélső eset", "[]\n[ ]\n"),
        utf8("bracket_in_name", "saját szélső eset", "[kep]masik]\nk=v\n"),
        utf8(
            "duplicate_sections",
            "saját szélső eset",
            "[a.jpg]\nk=elso\n[a.jpg]\nk=masodik\n",
            (("a.jpg", "k"),),
        ),
        utf8(
            "section_case",
            "saját szélső eset",
            "[a.jpg]\nk=also\n[A.JPG]\nk=nagy\n",
            (("a.jPg", "k"), ("A.JPG", "k")),
        ),
        utf8("equals_value", "test_parser.py:value_split_at_first_equals", "[a.jpg]\nfilters=enhance=1;crop64=abc;\n"),
        utf8("empty_key_value", "saját szélső eset", "[a.jpg]\n=v\nk=\n"),
        utf8("spaces_key_value", "saját szélső eset", "[a.jpg]\n key = value \n"),
        utf8("no_equals", "test_parser.py:verbatim_garbage", "[a.jpg]\nkulcs ertek nelkul\n"),
        utf8(
            "duplicate_keys",
            "test_parser.py:duplicate_keys_preserved",
            "[a.jpg]\nk=elso\nK=masodik\n",
            (("a.jpg", "K"),),
        ),
        utf8("comment_prefix", "saját szélső eset", " ; komment\n# komment\n[a.jpg]\n\t;kulcs=ertek\n"),
        utf8("comment_equals", "saját szélső eset", "[a.jpg]\n;a=b\n#k=v\n"),
        utf8("non_ascii", "test_parser.py:SAMPLE semlegesítve", "[kep.jpg]\ncsillag=igen\nfelirat=Őszi túra\n"),
        utf8("non_ascii_key", "saját szélső eset", "[a.jpg]\nключ=érték\n"),
        utf8("non_bmp", "saját szélső eset", "[a.jpg]\ncaption=Nap 🌄\n😀=érték\n"),
        utf8(
            "long_filters",
            "saját szélső eset",
            "[a.jpg]\nfilters=" + "bw=1;" * 512 + "\n",
            (("a.jpg", "filters"),),
        ),
        Minta("very_long_line", "saját szélső eset", hossz),
        utf8("utf8", "test_parser.py:SAMPLE semlegesítve", "[a.jpg]\ncaption=Őszi túra\n"),
        Minta("utf8_bom", "test_io.py:test_bom_os_fajl_bomja_megmarad", b"\xef\xbb\xbf[a.jpg]\ncaption=Teszt\n"),
        Minta("invalid_utf8", "test_io.py:test_latin1_fallback_on_invalid_utf8", b"[a.jpg]\ncaption=hibas:\xff\x80\n"),
        Minta("bom_invalid_utf8", "saját szélső eset", b"\xef\xbb\xbf[a.jpg]\ncaption=hibas:\xff\x80\n"),
        Minta("nul", "saját szélső eset", b"[a.jpg]\x00\nk= v\x00x\n"),
        Minta("latin1", "test_ini_kulcsok_791:test_regi_latin1_fajl_ekezetei_nem_serulnek", b"[a.jpg]\r\ncaption=Ny\xe1ri u\x85dv\xf6zlet\r\n"),
        Minta("double_bom", "saját szélső eset", b"\xef\xbb\xbf\xef\xbb\xbf[a.jpg]\nk=v\n"),
        Minta("middle_bom", "saját szélső eset", b"[a.jpg]\n\xef\xbb\xbfk=v\n"),
        utf8("cr_crlf", "saját szélső eset", "[a.jpg]\r\r\nk=v\r\r\n"),
        utf8("lf_cr", "saját szélső eset", "[a.jpg]\n\rk=v\n\r"),
        utf8("a_header_cr", "saját szélső eset", "[a]\r"),
        utf8("nested_header", "saját szélső eset", "[[a]]\n"),
        utf8("header_suffix", "saját szélső eset", "[a] x\nk=v\n"),
        utf8(
            "header_whitespace_edges",
            "saját szélső eset",
            "".join(f"{character}[a]{character}\n" for character in feher),
        ),
        utf8(
            "casefold_special",
            "saját szélső eset",
            "[ϐ]\nẞ=sharp-s\n",
            (("β", "ss"),),
        ),
        utf8(
            "picasa_realistic",
            "docs/specs/picasa-ini-format.md semleges minta",
            "[Picasa]\r\nname=Minta Album\r\n\r\n[Contacts2]\r\n0123456789abcdef=Minta Nev;;\r\n\r\n"
            "[kep.jpg]\r\nstar=yes\r\ncaption=\r\nfilters=enhance=1;crop64=1,45930000ba03defe;\r\n"
            "rotate=rotate(1)\r\nfaces=rect64(3f84,0123),0123456789abcdef;\r\nbackuphash=12345\r\n",
        ),
    ]


def rust_szoveg(ertek: str) -> str:
    reszek = ['"']
    for karakter in ertek:
        if karakter == '"':
            reszek.append('\\"')
        elif karakter == "\\":
            reszek.append("\\\\")
        elif karakter == "\n":
            reszek.append("\\n")
        elif karakter == "\r":
            reszek.append("\\r")
        elif karakter == "\t":
            reszek.append("\\t")
        elif karakter.isprintable():
            reszek.append(karakter)
        else:
            reszek.append(f"\\u{{{ord(karakter):x}}}")
    reszek.append('"')
    return "".join(reszek)


def rust_betuk(ertek: str) -> str:
    if not ertek:
        return rust_szoveg("")
    if len(ertek) <= 2048:
        return rust_szoveg(ertek)
    return "concat!(\n" + "".join(
        f"    {rust_szoveg(ertek[start : start + 2048])},\n"
        for start in range(0, len(ertek), 2048)
    ) + "  )"


def rust_sor(sor) -> str:
    zaras = {"": "None", "\n": "Lf", "\r\n": "CrLf"}[sor.ending]
    return f"line({rust_szoveg(sor.text)}, LineEnding::{zaras})"


def rust_sorlista(sorok) -> str:
    return "&[" + ", ".join(rust_sor(sor) for sor in sorok) + "]"


def casefold_elteresek() -> list[tuple[int, str, str]]:
    elteresek = []
    for kodpont in range(0x110000):
        if 0xD800 <= kodpont <= 0xDFFF:
            continue
        karakter = chr(kodpont)
        kisbetus = karakter.lower()
        casefold = karakter.casefold()
        if kisbetus != casefold:
            if len(casefold) > 3:
                raise RuntimeError(f"A Rust puffer kicsi: U+{kodpont:04X}")
            elteresek.append((kodpont, kisbetus, casefold))
    return elteresek


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--casefold-table", action="store_true")
    arguments = parser.parse_args()
    forras = os.environ.get("PICASAPY_SRC")
    if not forras:
        raise SystemExit("A PICASAPY_SRC környezeti változó a PicasaPy src mappájára mutasson.")
    sys.path.insert(0, forras)
    from picasapy.ini import load_document, save_document

    if arguments.casefold_table:
        print(f"// Mért Python str.casefold(); Unicode {unicodedata.unidata_version}.")
        print("pub(crate) const CASEFOLD_DIFFERENCES: &[(char, &str, &str)] = &[")
        for kodpont, lowercase, folded in casefold_elteresek():
            print(
                f"    ('\\u{{{kodpont:x}}}', {rust_szoveg(lowercase)}, {rust_szoveg(folded)}),"
            )
        print("];")
        return

    ideiglenes = os.environ.get("TMPDIR")
    if not ideiglenes:
        raise SystemExit("A TMPDIR a munkafa .tmp mappájára mutasson.")

    print(f"// Mért PicasaPy kimenet; Python Unicode {unicodedata.unidata_version}.")
    print("const CASES: &[ExpectedCase] = &[")
    with tempfile.TemporaryDirectory(dir=ideiglenes, prefix="pr-ini-measure-") as folder:
        for sample in mintak():
            path = Path(folder) / sample.nev
            path.write_bytes(sample.bajtok)
            document = load_document(path)
            save_document(document, path)
            sections = []
            for section in document.sections:
                sections.append(
                    "ExpectedSection { name: "
                    + rust_szoveg(section.name)
                    + ", header: "
                    + rust_sor(section.header)
                    + ", lines: "
                    + rust_sorlista(section.lines)
                    + ", items: &[")
                for key, value in section.items():
                    sections[-1] += f"({rust_szoveg(key)}, {rust_szoveg(value)}),"
                sections[-1] += "] }"
            queries = []
            for section_name, key in sample.lekerdezesek:
                selected = document.section(section_name)
                value = selected.get(key) if selected is not None else None
                queries.append(
                    "ExpectedQuery { section: "
                    + rust_szoveg(section_name)
                    + ", key: "
                    + rust_szoveg(key)
                    + ", value: "
                    + (f"Some({rust_szoveg(value)})" if value is not None else "None")
                    + " }"
                )
            output_hex = path.read_bytes().hex()
            encoding = "Utf8" if document.encoding == "utf-8" else "Latin1"
            print(
                "  ExpectedCase { name: "
                + rust_szoveg(sample.nev)
                + ", source: "
                + rust_szoveg(sample.forras)
                + ", hex: "
                + rust_betuk(sample.bajtok.hex())
                + ", output_hex: "
                + rust_betuk(output_hex)
                + f", encoding: Encoding::{encoding}, bom: {str(document.bom).lower()}"
                + ", preamble: "
                + rust_sorlista(document.preamble)
                + ", sections: &["
                + ", ".join(sections)
                + "], queries: &["
                + ", ".join(queries)
                + "] },"
            )
    print("];\n")
    print("const EXPECTED_CASEFOLD_DIFFERENCES: &[(char, &str, &str)] = &[")
    for kodpont, lowercase, folded in casefold_elteresek():
        print(
            f"    ('\\u{{{kodpont:x}}}', {rust_szoveg(lowercase)}, {rust_szoveg(folded)}),"
        )
    print("];")


if __name__ == "__main__":
    main()
