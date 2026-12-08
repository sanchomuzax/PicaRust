"""PicasaPy által mért mappasorrend Rust próbákhoz."""

from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
import time
from pathlib import Path


MODOK = ("date", "changed", "size", "name", "ismeretlen")
MINTA = (
    ("10-album", "2024-01-01", (("kep.jpg", 10, 1_700_000_010_000_000_000, False),)),
    ("Beta", "2022-03-04", (("kep.jpg", 10, 1_700_000_020_000_000_000, False),)),
    ("beta", "2022-03-04", (("kep.jpg", 10, 1_700_000_020_000_000_000, False),)),
    ("Árvíz", "2020-05-06", (("kep.jpg", 6, 1_700_000_030_000_000_000, False),)),
    ("árvíz", "2020-05-06", (("kep.jpg", 6, 1_700_000_030_000_000_000, False),)),
    ("csoport/dupla", "2021-02-03", (("kep.jpg", 5, 1_700_000_040_000_000_000, False),)),
    ("csoport\\dupla", "2021-02-03", (("kep.jpg", 5, 1_700_000_040_000_000_000, False),)),
    ("ures/alpha", None, ()),
    ("ures\\beta", None, ()),
    ("datum-nelkul", None, (("kep.jpg", 8, 1_700_000_100_000_000_000, False),)),
    ("szamitott-datum", None, (("kep.jpg", 7, 1_704_067_200_000_000_000, False),)),
    ("modositott-kep", None, (("kep.jpg", 7, 1_704_067_200_000_000_000, False),)),
    ("kezi-kepdatum", None, (("kep.jpg", 6, 1_704_067_200_000_000_000, False),)),
    (
        "rejtett-kep",
        "2023-07-08",
        (
            ("lathato.jpg", 4, 1_700_000_050_000_000_000, False),
            ("rejtett.jpg", 9, 1_700_000_060_000_000_000, True),
        ),
    ),
    ("csak-rejtett", "2023-07-08", (("rejtett.jpg", 13, 1_700_000_070_000_000_000, True),)),
    ("rejtett-mappa", "2024-01-01", (("kep.jpg", 11, 1_700_000_080_000_000_000, False),)),
    ("Straße", "2021-02-03", (("kep.jpg", 5, 1_700_000_040_000_000_000, False),)),
    ("STRASSE", "2021-02-03", (("kep.jpg", 5, 1_700_000_040_000_000_000, False),)),
    ("9-kezd", "2020-05-06", (("kep.jpg", 6, 1_700_000_030_000_000_000, False),)),
)


def _letrehoz_mappat(gyoker: Path, relativ_ut: str, datum: str | None, kepek) -> Path:
    mappa = gyoker / relativ_ut
    mappa.mkdir(parents=True, exist_ok=True)
    ini = []
    if datum is not None:
        ini.extend(("[Picasa]", f"date={datum}", ""))
    else:
        ini.extend(("[Picasa]", "P2category=Folders on Disk", ""))
    for nev, meret, mtime_ns, rejtett in kepek:
        foto = mappa / nev
        foto.write_bytes(b"x" * meret)
        os.utime(foto, ns=(mtime_ns, mtime_ns))
        if rejtett:
            ini.extend((f"[{nev}]", "hidden=yes", ""))
    if datum is None or ini:
        (mappa / ".picasa.ini").write_text("\n".join(ini), encoding="utf-8")
    return mappa


def _felvett_sorok(kapcsolat, gyoker: Path, include_hidden: bool):
    from picasapy.app.folder_list_model import sorted_folder_rows

    forditott = sorted(
        sorted_folder_rows(
            kapcsolat, "date", False, include_hidden=include_hidden
        ),
        key=lambda sor: sor[1],
    )
    return forditott


def _relativ_ut(gyoker: Path, ut: str) -> str:
    return Path(ut).relative_to(gyoker).as_posix()


def _rust_string(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)


def _sor_adatok(gyoker: Path, sor) -> str:
    nev, ut, kep_db, datum, osszmeret, valtozas = sor[:6]
    datum_kifejezes = "None" if datum is None else f"Some({_rust_string(datum)}.into())"
    return "\n".join(
        (
            "        MappaRendezesiSor {",
            f"            nev: {_rust_string(nev)}.into(),",
            f"            ut: {_rust_string(_relativ_ut(gyoker, ut))}.into(),",
            f"            kep_db: {kep_db},",
            f"            datum: {datum_kifejezes},",
            f"            osszmeret: {osszmeret},",
            f"            utolso_valtozas: {valtozas},",
            "        },",
        )
    )


def _sorok_fuggveny(nev: str, gyoker: Path, sorok) -> str:
    elemek = "\n".join(_sor_adatok(gyoker, sor) for sor in sorok)
    return f"pub fn {nev}() -> Vec<MappaRendezesiSor> {{\n    vec![\n{elemek}\n    ]\n}}\n"


def _kimeneti_sor(
    gyoker: Path, kapcsolat, include_hidden: bool, mode: str, reverse: bool
) -> str:
    from picasapy.app.folder_list_model import sorted_folder_rows

    eredmeny = sorted_folder_rows(
        kapcsolat, mode, reverse, include_hidden=include_hidden
    )
    utak = "|".join(_relativ_ut(gyoker, sor[1]) for sor in eredmeny)
    return f"    ({_rust_string(mode)}, {str(reverse).lower()}, {_rust_string(utak)}),"


def _kimenetek_fuggveny(nev: str, gyoker: Path, kapcsolat, include_hidden: bool) -> str:
    sorok = [
        _kimeneti_sor(gyoker, kapcsolat, include_hidden, mode, reverse)
        for mode in MODOK
        for reverse in (False, True)
    ]
    body = "\n".join(sorok)
    return (
        f"pub const {nev}: &[(&str, bool, &str)] = &[\n{body}\n];\n"
    )


def _meres(picasapy_src: Path) -> str:
    os.environ["TZ"] = "UTC"
    if hasattr(time, "tzset"):
        time.tzset()
    sys.path.insert(0, str(picasapy_src / "src"))
    from picasapy.index import open_index, set_folder_hidden, sync_tree, update_photo_fields
    repo = Path(__file__).resolve().parents[3]
    ideiglenes = repo / ".tmp"
    ideiglenes.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="picasapy-mappa-rendezes-", dir=ideiglenes) as temp:
        munkater = Path(temp)
        gyoker = munkater / "konyvtar"
        gyoker.mkdir()
        mappautak = {
            relativ: _letrehoz_mappat(gyoker, relativ, datum, kepek)
            for relativ, datum, kepek in MINTA
        }
        with open_index(munkater / "index.db") as kapcsolat:
            sync_tree(kapcsolat, gyoker, incremental=False)
            modositott = mappautak["modositott-kep"] / "kep.jpg"
            modositott.write_bytes(b"modositva")
            os.utime(
                modositott,
                ns=(1_706_745_600_000_000_000, 1_706_745_600_000_000_000),
            )
            kezi_id = kapcsolat.execute(
                "SELECT p.id FROM photos p JOIN folders f ON f.id = p.folder_id "
                "WHERE f.path = ? AND p.name = ?",
                (str(mappautak["kezi-kepdatum"]), "kep.jpg"),
            ).fetchone()[0]
            update_photo_fields(
                kapcsolat, kezi_id, taken_at_override="2025-02-03T04:05:06"
            )
            kezi_foto = mappautak["kezi-kepdatum"] / "kep.jpg"
            kezi_foto.write_bytes(b"modositott")
            os.utime(
                kezi_foto,
                ns=(1_709_251_200_000_000_000, 1_709_251_200_000_000_000),
            )
            sync_tree(kapcsolat, gyoker, incremental=False)
            set_folder_hidden(kapcsolat, mappautak["rejtett-mappa"], True)
            ures_mappak = (mappautak["ures/alpha"], mappautak["ures\\beta"])
            meglevok = {
                sor[0]
                for sor in kapcsolat.execute(
                    "SELECT path FROM folders WHERE path IN (?, ?)",
                    tuple(str(ut) for ut in ures_mappak),
                )
            }
            if meglevok != {str(ut) for ut in ures_mappak}:
                raise RuntimeError("a PicasaPy nem indexelte a két üres mintamappát")
            kapcsolat.execute(
                "UPDATE folders SET date=NULL WHERE path=?",
                (str(mappautak["datum-nelkul"]),),
            )
            kapcsolat.commit()
            lathato = _felvett_sorok(kapcsolat, gyoker, False)
            minden = _felvett_sorok(kapcsolat, gyoker, True)
            darabok = [
                _sorok_fuggveny("lathato_sorok", gyoker, lathato),
                _sorok_fuggveny("minden_sorok", gyoker, minden),
                _kimenetek_fuggveny("LATHATO_KIMENETEK", gyoker, kapcsolat, False),
                _kimenetek_fuggveny("MINDEN_KIMENETEK", gyoker, kapcsolat, True),
            ]

        egy_gyoker = munkater / "egyetlen"
        egy_gyoker.mkdir()
        _letrehoz_mappat(
            egy_gyoker, "egy", "2025-01-02", (("kep.jpg", 2, 1_700_000_090_000_000_000, False),)
        )
        with open_index(munkater / "single.db") as kapcsolat:
            sync_tree(kapcsolat, egy_gyoker, incremental=False)
            egy_sor = _felvett_sorok(kapcsolat, egy_gyoker, False)
            darabok.append(_sorok_fuggveny("egyetlen_sor", egy_gyoker, egy_sor))
            darabok.append(
                _kimenetek_fuggveny("EGYETLEN_KIMENETEK", egy_gyoker, kapcsolat, False)
            )

        ures_gyoker = munkater / "ures"
        ures_gyoker.mkdir()
        with open_index(munkater / "empty.db") as kapcsolat:
            sync_tree(kapcsolat, ures_gyoker, incremental=False)
            ures = _felvett_sorok(kapcsolat, ures_gyoker, False)
            darabok.append(_sorok_fuggveny("ures_sorok", ures_gyoker, ures))
            darabok.append(
                _kimenetek_fuggveny("URES_KIMENETEK", ures_gyoker, kapcsolat, False)
            )

        return (
            "use pr_index::mappa_rendezes::MappaRendezesiSor;\n\n"
            + "\n".join(darabok)
        )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy-src", type=Path, required=True)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    generated = _meres(args.picasapy_src.resolve())
    embedded = Path(__file__).parent / "orak" / "picasapy_mappa_rendezes_minta.rs"
    if args.check:
        if embedded.read_text(encoding="utf-8") != generated:
            print("A mért kimenet eltér a beágyazott Rust táblától", file=sys.stderr)
            return 1
        return 0
    sys.stdout.write(generated)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
