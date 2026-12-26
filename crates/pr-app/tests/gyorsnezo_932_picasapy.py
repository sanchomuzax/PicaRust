"""A PicasaPy #932 gyorsnéző offscreen képe."""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument(
        "--tesztgyoker",
        type=Path,
        default=Path.home() / "Documents" / "PicasaPy",
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-gyorsnezo-932",
    )
    parser.add_argument("--pytest", default=shutil.which("pytest") or "pytest")
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    tesztgyoker = args.tesztgyoker.expanduser().resolve()
    munka = args.munka.resolve()
    kimenet = args.kimenet.resolve()
    futasi_kimenet = munka / "picasapy"
    futasi_kimenet.mkdir(parents=True, exist_ok=True)
    args.kimenet.mkdir(parents=True, exist_ok=True)

    kornyezet = os.environ.copy()
    kornyezet.update(
        {
            "QT_QPA_PLATFORM": "offscreen",
            "QT_QUICK_BACKEND": "software",
            "PICASAPY_ROOT": str(picasapy),
            "PICASAPY_KIADASKEP_MAPPA": str(futasi_kimenet),
            "PYTHONPATH": str(picasapy / "src")
            + os.pathsep
            + kornyezet.get("PYTHONPATH", ""),
        }
    )
    teszt = (
        tesztgyoker
        / "tests"
        / "app"
        / "qml_functional"
        / "test_quick_view_qml_5762.py::test_kiadaskep_a_gyorsnezetrol"
    )
    subprocess.run(
        [
            args.pytest,
            str(teszt),
            "-q",
            "-p",
            "no:cacheprovider",
            f"--basetemp={munka / 'pytest'}",
        ],
        check=True,
        cwd=tesztgyoker,
        env=kornyezet,
    )
    shutil.copy2(
        futasi_kimenet / "kiadaskep_5762.png",
        kimenet / "gyorsnezo.png",
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
