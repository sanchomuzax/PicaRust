#!/usr/bin/env python3
"""A képszakaszmezők PicasaPy-kimenetéből készít Rust mérőtáblát.

Futtatás a munkafa gyökeréből:

    PYTHONDONTWRITEBYTECODE=1 PICASAPY_SRC=".../src" TMPDIR=.tmp \
      python3 crates/pr-ini/tests/generate_mezok_expectations.py \
      > crates/pr-ini/tests/data/mezok_expected.rs

A PICASAPY_SRC a PicasaPy src könyvtára legyen. A mérőfájlok a TMPDIR alatt
jönnek létre, amely a PicaRust munkafájának .tmp könyvtára.
"""

from __future__ import annotations

import os
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Minta:
    nev: str
    tartalom: bytes
    kerdez: tuple[str, ...]


def utf8(nev: str, tartalom: str, kerdez: tuple[str, ...] = ()) -> Minta:
    return Minta(nev, tartalom.encode("utf-8"), kerdez)


def mintak() -> tuple[Minta, ...]:
    boolean_lines = [
        ("yes.jpg", "star=yes\nhidden=yes"),
        ("key_case.jpg", "Star=yes\nHidden=yes"),
        ("capital_value.jpg", "star=Yes\nhidden=Yes"),
        ("upper_value.jpg", "STAR=YES\nHIDDEN=YES"),
        ("no.jpg", "star=no\nhidden=no"),
        ("empty.jpg", "star=\nhidden="),
        ("unknown.jpg", "star=maybe\nhidden=unknown"),
        ("caption.jpg", "caption=Felirat\nfilters=one=1;crop64=abc;"),
        ("empty_caption.jpg", "caption="),
        ("empty_filters.jpg", "filters="),
        ("missing_fields.jpg", ""),
    ]
    booleans = "\n".join(f"[{name}]\n{values}" for name, values in boolean_lines)
    booleans += "\n"

    rotations = [
        ("r0.jpg", "rotate(0)"),
        ("r1.jpg", "rotate(1)"),
        ("r2.jpg", "rotate(2)"),
        ("r3.jpg", "rotate(3)"),
        ("r_large.jpg", "rotate(123456789012345678901234567890123456789)"),
        ("r_negative.jpg", "rotate(-1)"),
        ("r_suffix.jpg", "rotate(1)tail"),
        ("r_decimal.jpg", "rotate(1.0)"),
        ("r_upper.jpg", "ROTATE(3)"),
        ("r_empty.jpg", "rotate()"),
        ("r_missing_close.jpg", "rotate(2"),
        ("r_space_before.jpg", "rotate( 1)"),
        ("r_space_after.jpg", "rotate(1 )"),
        ("r_arabic_indic.jpg", "rotate(١)"),
        ("r_fullwidth.jpg", "rotate(１)"),
    ]
    rotation_text = "\n".join(f"[{name}]\nrotate={value}" for name, value in rotations)
    rotation_text += "\n[r_missing.jpg]\n"

    flips = [
        ("f0.jpg", "flipped(0)"),
        ("f1.jpg", "flipped(1)"),
        ("f2.jpg", "flipped(2)"),
        ("f3.jpg", "flipped(3)"),
        ("f4.jpg", "flipped(4)"),
        ("f5.jpg", "flipped(5)"),
        ("f_negative.jpg", "flipped(-1)"),
        ("f_suffix.jpg", "flipped(1)x"),
        ("f_upper.jpg", "FLIPPED(3)"),
        ("f_empty.jpg", ""),
    ]
    flip_text = "\n".join(f"[{name}]\nflipped={value}" for name, value in flips)
    flip_text += "\n[f_missing.jpg]\n"

    album_text = (
        "[empty_refs.jpg]\nalbums=\n"
        "[one_ref.jpg]\nalbums=one\n"
        "[many_refs.jpg]\nalbums=one,two,three\n"
        "[duplicate_refs.jpg]\nalbums=one,two,one\n"
        "[space_refs.jpg]\nAlbums=, one,,two , ,\n"
        "[upper_refs.jpg]\nALBUMS=upper\n"
        "[.album:one]\ntoken=ignored\nname=Első\ndate=2026-01-02\n"
        "description=Leírás\nlocation=Budapest\nusemusic= Yeſ \nmusic=dal.mp3\n"
        "[.album:unnamed]\ndate=2026-02-03\n"
        "[.album:]\nname=Üres token\n"
        "[.Album:case]\nname=Nem album\n"
    )

    album_deleted = (
        "[.album:]\ntoken=\n"
        "[.album:x]\ntoken=x\n"
        "[.album:unused]\ntoken=unused\n"
        "[.album:referenced]\ntoken=referenced\n"
        "[.album:whitespace]\nname=   \n"
        "[.album:extra]\ndate=\n"
        "[photo.jpg]\nalbums=x,referenced\n"
    )

    repeated_album = (
        "[.album:dupe]\nname=első\nusemusic=1\nmusic=első.mp3\n"
        "[.album:dupe]\nname=második\nusemusic=0\nmusic=második.mp3\n"
    )

    music_variants = ["1", "0", "true", "on", "off", "no", " TRUE "]
    music_text = "".join(
        f"[.album:{index}]\nusemusic={value}\nmusic={index}.mp3\n"
        for index, value in enumerate(music_variants)
    )

    repeated_keys = (
        "[repeat_key.jpg]\nstar=yes\nstar=no\nStar=no\n"
        "[case_keys.jpg]\nStar=yes\nstar=no\nhidden=yes\nHidden=no\n"
    )

    case_sections = (
        "[a.jpg]\ncaption=pontos\nstar=yes\n"
        "[A.JPG]\ncaption=betuvalto\nstar=no\n"
    )

    whitespace_and_cr = (
        "  [ whitespace.jpg ]  \nstar=yes\n"
        "[lone_cr.jpg]\nstar=yes\rcaption=vege\r"
    )

    duplicate = (
        "[PHOTO.jpg]\nStar=yes\ncaption=nagybetus kulcs\n"
        "[repeat.jpg]\nstar=yes\ncaption=elso\n"
        "[repeat.jpg]\nStar=no\ncaption=masodik\n"
        "[picasa]\nstar=yes\n"
        "[Picasa]\nstar=yes\n"
        "[Contacts]\ncaption=x\n"
        "[Contacts2]\ncaption=x\n"
        "[encoding]\ncaption=x\n"
        "[photoid]\ncaption=x\n"
        "[.album:rejtett]\nname=x\n"
        "[.album]\nstar=yes\n"
    )

    latin1 = b"[latin.jpg]\ncaption=Ny\xe1ri felirat\nfilters=sz\xfcrke\n"
    return (
        Minta(
            "logikai_es_szoveg",
            booleans.encode("utf-8"),
            tuple(name for name, _ in boolean_lines) + ("nincs.jpg",),
        ),
        utf8(
            "torolt_albumok",
            album_deleted,
            ("photo.jpg",),
        ),
        utf8(
            "ismetlodo_album_zene",
            repeated_album,
        ),
        Minta(
            "forgatas",
            rotation_text.encode("utf-8"),
            tuple(name for name, _ in rotations) + ("r_missing.jpg",),
        ),
        Minta(
            "tukrozes",
            flip_text.encode("utf-8"),
            tuple(name for name, _ in flips) + ("f_missing.jpg",),
        ),
        utf8(
            "albumok",
            album_text,
            (
                "empty_refs.jpg",
                "one_ref.jpg",
                "many_refs.jpg",
                "duplicate_refs.jpg",
                "space_refs.jpg",
                "upper_refs.jpg",
            ),
        ),
        utf8(
            "szakaszkereses_es_ismetles",
            duplicate,
            ("photo.jpg", "PHOTO.jpg", "repeat.jpg", "picasa", "Picasa"),
        ),
        utf8(
            "usemusic_ertekek",
            music_text,
        ),
        utf8(
            "ismetlodo_kulcsok",
            repeated_keys,
            ("repeat_key.jpg", "case_keys.jpg"),
        ),
        utf8(
            "pontos_es_betuvalto_szakasz",
            case_sections,
            ("a.jpg", "A.JPG", "A.jpg"),
        ),
        Minta(
            "bom",
            bytes.fromhex("efbbbf") + "[bom.jpg]\nstar=yes\ncaption=előtag\n".encode("utf-8"),
            ("bom.jpg",),
        ),
        utf8(
            "szokoze_szakasz_es_maganyos_cr",
            whitespace_and_cr,
            (" whitespace.jpg ", "lone_cr.jpg"),
        ),
        Minta("latin1", latin1, ("latin.jpg",)),
    )


def rust_szoveg(value: str) -> str:
    result = ['"']
    for character in value:
        if character == '"':
            result.append('\\"')
        elif character == "\\":
            result.append("\\\\")
        elif character == "\n":
            result.append("\\n")
        elif character == "\r":
            result.append("\\r")
        elif character == "\t":
            result.append("\\t")
        elif character.isprintable():
            result.append(character)
        else:
            result.append(f"\\u{{{ord(character):x}}}")
    result.append('"')
    return "".join(result)


def opcio(value: str | None) -> str:
    return "None" if value is None else f"Some({rust_szoveg(value)})"


def mezo(section, rotate_steps, flip_jelzo, parse_album_refs) -> str:
    if section is None:
        return (
            "Mezo { szakasz: None, csillag: false, rejtett: false, felirat: None, "
            "forgatas: 0, tukrozes: 0, effektek: None, albumok: &[] }"
        )
    albums = parse_album_refs(section.get("albums") or "")
    album_lista = "&[" + ", ".join(rust_szoveg(value) for value in albums) + "]"
    # A csillag és a rejtett kifejezése a sync_photos.py sorainak másolata:
    # a PicaRustban nincs hozzájuk önálló PicasaPy-függvény.
    return (
        "Mezo { szakasz: " + opcio(section.name)
        + f", csillag: {str(section.get('star') == 'yes').lower()}"
        + f", rejtett: {str(section.get('hidden') == 'yes').lower()}"
        + f", felirat: {opcio(section.get('caption'))}"
        + f", forgatas: {rotate_steps(section.get('rotate'))}"
        + f", tukrozes: {flip_jelzo(section.get('flipped'))}"
        + f", effektek: {opcio(section.get('filters'))}"
        + f", albumok: {album_lista} }}"
    )


def album_mezo(album) -> str:
    return (
        "Album { token: " + rust_szoveg(album.token)
        + f", nev: {opcio(album.name)}"
        + f", datum: {opcio(album.date)}"
        + f", leiras: {opcio(album.description)}"
        + f", hely: {opcio(album.location)}"
        + f", zene: {str(album.use_music).lower()}"
        + f", zene_fajl: {rust_szoveg(album.music_file)} }}"
    )


def meresek() -> str:
    forras = os.environ.get("PICASAPY_SRC")
    temp = os.environ.get("TMPDIR")
    if not forras:
        raise SystemExit("A PICASAPY_SRC a PicasaPy src könyvtárára mutasson.")
    if not temp:
        raise SystemExit("A TMPDIR a munkafa .tmp könyvtára legyen.")

    sys.path.insert(0, forras)
    from picasapy.ini import albums_of, load_document, parse_album_refs
    from picasapy.index import sync
    from picasapy.index.sync_photos import _rotate_steps, flip_jelzo

    sorok = ["// Futtatott PicasaPy-kimenet; a mérőszkript újragenerálja.", "const MINTAK: &[Minta] = &[ "]
    with tempfile.TemporaryDirectory(dir=temp, prefix="pr-ini-mezok-") as folder:
        for sample in mintak():
            path = Path(folder) / sample.nev
            path.write_bytes(sample.tartalom)
            document = load_document(path)
            photo_sections = ", ".join(
                "Kep { keresett: " + rust_szoveg(section.name) + ", mezo: "
                + mezo(section, _rotate_steps, flip_jelzo, parse_album_refs) + " }"
                for section in document.file_sections()
            )
            photo_sections = "&[" + photo_sections + "]"
            photos = []
            for name in sample.kerdez:
                section = document.section(name)
                photos.append(
                    "Kep { keresett: " + rust_szoveg(name) + ", mezo: "
                    + mezo(section, _rotate_steps, flip_jelzo, parse_album_refs) + " }"
                )
            albums = ", ".join(album_mezo(album) for album in albums_of(document))
            sorok.append(
                "    Minta { nev: " + rust_szoveg(sample.nev)
                + ", hex: " + rust_szoveg(sample.tartalom.hex())
                + ", kep_szakaszok: " + photo_sections
                + ", kepek: &[" + ", ".join(photos) + "]"
                + ", albumok: &[" + albums + "] },"
            )
    sorok.extend(("];", ""))
    return "\n".join(sorok)


if __name__ == "__main__":
    print(meresek(), end="")
