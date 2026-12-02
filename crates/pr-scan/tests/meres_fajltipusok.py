"""A PicasaPy fájltípus-döntéseiből Rust teszttáblát állít elő."""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path
from types import ModuleType


def betolt(ut: Path) -> ModuleType:
    spec = importlib.util.spec_from_file_location("picasapy_filetypes", ut)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"Nem tölthető be a mérce: {ut}")
    modul = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = modul
    spec.loader.exec_module(modul)
    return modul


def fajlnevek(modul: ModuleType) -> tuple[str, ...]:
    kiterjesztesek = sorted(
        modul.PHOTO_EXTENSIONS | modul.RAW_EXTENSIONS | modul.VIDEO_EXTENSIONS
    )
    nevek = set()
    for kiterjesztes in kiterjesztesek:
        nevek.add(f"minta{kiterjesztes}")
        nevek.add(f"minta{kiterjesztes.upper()}")
        nevek.add(
            f"minta{kiterjesztes[0]}{kiterjesztes[1].upper()}{kiterjesztes[2:].lower()}"
        )
        nevek.add(kiterjesztes)
    nevek.update(
        {
            "",
            ".",
            "..",
            "...",
            ".hidden",
            ".jpg",
            ".hidden.jpg",
            "..jpg",
            "minta",
            "minta.unknown",
            "kep.jpg.tmp",
            "kep.jpeg.png",
            "kep.png.",
        }
    )
    return tuple(sorted(nevek))


def fajta_kod(fajta: str | None) -> str:
    return {None: "-", "photo": "p", "raw": "r", "video": "v"}[fajta]


def tabla(modul: ModuleType) -> str:
    csoportok = tuple(modul.FILETYPE_GROUPS)
    teljes_maszk = (1 << len(csoportok)) - 1
    kombinaciok = tuple(
        (
            maszk,
            frozenset(
                csoport
                for bit, csoport in enumerate(csoportok)
                if maszk & (1 << bit)
            ),
        )
        for maszk in range(1 << len(csoportok))
    )
    letiltottak = [
        ",".join(modul.disabled_extensions(None if maszk == teljes_maszk else engedelyezett))
        for maszk, engedelyezett in kombinaciok
    ]
    sorok = [
        "const PICASAPY_MERES_CSOPORTOK: &[&str] = &["
        + ", ".join(f'"{csoport}"' for csoport in csoportok)
        + "];",
        "const PICASAPY_MERES_LETILTVA: &[&str] = &[",
    ]
    for kezdet in range(0, len(letiltottak), 128):
        sorok.append("    " + json.dumps("\n".join(letiltottak[kezdet : kezdet + 128])) + ",")
    sorok.extend(
        [
            "];",
        "const PICASAPY_MERES_SOROK: &[(&str, char, &str)] = &[",
        ]
    )
    for nev in fajlnevek(modul):
        alapfajta = fajta_kod(modul.media_kind_of(nev))
        eredmenyek = "".join(
            fajta_kod(
                modul.media_kind_if_enabled(
                    nev, None if maszk == teljes_maszk else engedelyezett
                )
            )
            for maszk, engedelyezett in kombinaciok
        )
        sorok.append(f'    ("{nev}", \'{alapfajta}\', "{eredmenyek}"),')
    sorok.append("];")
    return "\n".join(sorok) + "\n"


def main() -> int:
    if len(sys.argv) != 2:
        print("Használat: meres_fajltipusok.py <filetypes.py>", file=sys.stderr)
        return 2
    print(tabla(betolt(Path(sys.argv[1]))), end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
