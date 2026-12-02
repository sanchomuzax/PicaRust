"""A 214-es sorrendezés PicasaPy mérőmintája.

Futtatás a PicasaPy forrásával a PYTHONPATH-ban. A szabványos kimenet a
Rust-tesztbe másolandó UTF-8 táblázat. A dátum-visszaeséshez UTC-t rögzítünk.
"""

from __future__ import annotations

import os
import sys
import time
from dataclasses import dataclass
from pathlib import Path

os.environ["TZ"] = "UTC"
time.tzset()

from picasapy.app.photo_sort import (  # noqa: E402
    SORT_MODES as FOLDER_MODES,
    coerce_reverse_flag,
    coerce_sort_mode,
    szin_adat_hiany,
    sort_folder_blocks,
)
from picasapy.index.album_sort import (  # noqa: E402
    SORT_MODES as ALBUM_MODES,
    natural_name_key,
    new_places,
    sorted_album,
)
from picasapy.index.photo_date import ROMLOTT_KULCS  # noqa: E402


@dataclass(frozen=True)
class Record:
    folder_path: str
    name: str
    size: int
    mtime_ns: int
    taken_at: str | None
    first_seen_mtime_ns: int | None = None

    @property
    def sort_mtime_ns(self) -> int:
        return self.first_seen_mtime_ns or self.mtime_ns


def make_records() -> list[Record]:
    folder = "photos/Árvíz"
    return [
        Record(folder, "kep10.jpg", 40, 20, "2020-01-02T00:00:00"),
        Record(folder, "kep2.jpg", 40, 21, "2020-01-02T00:00:00"),
        Record(folder, "kep02.jpg", 30, 22, "2020-01-02T00:00:00"),
        Record(folder, "kep0002.jpg", 40, 23, "2020-01-02T00:00:00"),
        Record(folder, "num4294967296.jpg", 5, 1_577_836_800_000_000_000, None),
        Record(folder, "num4294967297.jpg", 5, 24, "2020-01-03T00:00:00"),
        Record(folder, "num1.jpg", 1, 1_577_836_800_000_000_000, None),
        Record(folder, "árvíz.jpg", 7, 25, "2020-01-02T00:00:00"),
        Record(folder, "Árvíz.jpg", 7, 26, "2020-01-02T00:00:00"),
        Record(folder, "a.jpg", 9, 27, "2020-01-02T00:00:00"),
        Record(folder, "A.jpg", 9, 28, "2020-01-02T00:00:00"),
        Record("photos/B", "same.jpg", 2, 31, "2020-01-01T00:00:00"),
        Record("photos/B", "a.jpg", 2, 32, "2020-01-01T00:00:00"),
        Record("photos/B", "kep10.jpg", 2, 33, "2020-01-01T00:00:00"),
        Record(folder, "second.jpg", 2, 34, "2020-01-01T00:00:00"),
        Record(folder, "first.jpg", 2, 35, "2020-01-01T00:00:00"),
    ]


def color_values(records: list[Record]) -> dict[tuple[str, int, int], int | None]:
    hues: dict[tuple[str, int, int], int | None] = {}
    for record in records:
        if record.folder_path.endswith("/B"):
            value = {"same.jpg": 0, "a.jpg": None, "kep10.jpg": 254}[record.name]
        else:
            value = {
                "kep10.jpg": 80,
                "kep2.jpg": 80,
                "kep0002.jpg": None,
                "num4294967296.jpg": 254,
                "num4294967297.jpg": 0,
                "num1.jpg": 0,
                "árvíz.jpg": 7,
                "Árvíz.jpg": 7,
                "a.jpg": 20,
                "A.jpg": 20,
                "second.jpg": 1,
                "first.jpg": 1,
            }.get(record.name)
        if record.name != "kep02.jpg":
            hues[(str(Path(record.folder_path) / record.name), record.mtime_ns, record.size)] = value
    return hues


def priorities(records: list[Record]) -> dict[tuple[str, str], float]:
    return {
        (record.folder_path, record.name): value
        for record in records
        for value in [
            {
                "kep10.jpg": 3,
                "kep2.jpg": 3,
                "kep0002.jpg": 1,
                "num4294967296.jpg": 2,
                "árvíz.jpg": 1.5,
                "Árvíz.jpg": 1.5,
                "a.jpg": 4,
                "A.jpg": 4,
                "same.jpg": 9,
                "kep10.jpg": 9 if record.folder_path.endswith("/B") else 3,
                "second.jpg": 1,
                "first.jpg": 1,
            }.get(record.name)
        ]
        if value is not None
    }


def casefold_rows() -> list[str]:
    folder = "photos/casefold"
    names = ("sz.jpg", "ẞ.jpg", "ß.jpg", "μ.jpg", "µ.jpg", "σ.jpg", "ς.jpg", "ſ.jpg", "s.jpg", "ﬁ.jpg", "fi.jpg")
    records = [Record(folder, name, 10, 1, "2020-01-01T00:00:00") for name in names]
    hues = {
        (str(Path(record.folder_path) / record.name), record.mtime_ns, record.size): 42
        for record in records
    }
    places = {(record.folder_path, record.name): 1.0 for record in records}
    return [
        f"casefold\t{mode}\t{render_paths(sort_folder_blocks(records, mode, hues=hues, prioritasok=places))}"
        for mode in ("date", "size", "color", "priority")
    ]


def color_identity_rows() -> list[str]:
    rows = []
    for label, target_size, target_mtime, stale_size, stale_mtime in (
        ("mtime", 10, 20, 10, 10),
        ("size", 20, 10, 10, 10),
    ):
        folder = f"photos/stale-{label}"
        records = [
            Record(folder, "target.jpg", target_size, target_mtime, "2020-01-01T00:00:00"),
            Record(folder, "middle.jpg", 10, 30, "2020-01-01T00:00:00"),
        ]
        hues = {
            (str(Path(folder) / "target.jpg"), stale_mtime, stale_size): 0,
            (str(Path(folder) / "target.jpg"), target_mtime, target_size): 200,
            (str(Path(folder) / "middle.jpg"), 30, 10): 100,
        }
        ordered = sort_folder_blocks(records, "color", hues=hues)
        rows.append(f"color-identity-{label}\t{render_paths(ordered)}")
    return rows


def nan_probe_rows() -> list[str]:
    rows = []
    samples = (
        ("middle", ("b.jpg", "nan.jpg", "a.jpg")),
        ("first", ("nan.jpg", "b.jpg", "a.jpg")),
        ("last", ("a.jpg", "b.jpg", "nan.jpg")),
    )
    for label, names in samples:
        folder = "photos/nan"
        records = [Record(folder, name, 1, 1, "2020-01-01T00:00:00") for name in names]
        places = {
            (folder, name): float("nan") if name == "nan.jpg" else (1.0 if name == "a.jpg" else 2.0)
            for name in names
        }
        ordered = sort_folder_blocks(records, "priority", prioritasok=places)
        rows.append(f"nan-priority\t{label}\t{render_paths(ordered)}")
    folder = "photos/nan-large"
    names = [f"k{i:03}.jpg" for i in range(120)]
    names.insert(53, "nan.jpg")
    records = [Record(folder, name, 1, 1, "2020-01-01T00:00:00") for name in names]
    places = {
        (folder, name): float("nan") if name == "nan.jpg" else float(index + 1)
        for index, name in enumerate(names)
    }
    ordered = sort_folder_blocks(records, "priority", prioritasok=places)
    rows.append(f"nan-priority\tlarge-position\t{[record.name for record in ordered].index('nan.jpg')}")
    return rows


def render_paths(records: list[Record] | tuple[Record, ...]) -> str:
    return ";".join(f"{record.folder_path}/{record.name}" for record in records)


def main() -> None:
    records = make_records()
    hues = color_values(records)
    places = priorities(records)
    rows: list[str] = []

    for mode in FOLDER_MODES:
        for reverse in (False, True):
            result = sort_folder_blocks(records, mode, reverse, hues, places)
            rows.append(f"folder\t{mode}\t{int(reverse)}\t{render_paths(result)}")
    rows.append(f"color-missing\t{int(szin_adat_hiany(records, hues))}")
    complete_hues = dict(hues)
    missing_key = (str(Path(records[0].folder_path) / "kep02.jpg"), 22, 30)
    complete_hues[missing_key] = 55
    rows.append(f"color-missing-complete\t{int(szin_adat_hiany(records, complete_hues))}")
    for label, mode in (("unknown", "missing"), ("none", None), ("number", 17)):
        coerced = coerce_sort_mode(mode)
        result = sort_folder_blocks(records, mode, hues=hues, prioritasok=places)
        rows.append(f"folder-invalid\t{label}\t{coerced}\t{render_paths(result)}")

    reverse_values = (
        ("true", True), ("false", False), ("trimmed", " TRUE "),
        ("one-text", "1"), ("yes", "yes"), ("empty", ""),
        ("none", None), ("one-number", 1), ("zero-number", 0),
        ("two-number", 2.0), ("fraction-number", 1.5),
        ("negative-number", -1.0), ("nan-number", float("nan")),
        ("list", []),
    )
    for label, value in reverse_values:
        rows.append(f"reverse-flag\t{label}\t{int(coerce_reverse_flag(value))}")

    for mode in ALBUM_MODES:
        for descending in (False, True):
            ordered = sorted_album(records, mode, descending=descending)
            rows.append(f"album\t{mode}\t{int(descending)}\t{render_paths(ordered)}")
    try:
        sorted_album(records, "missing")
    except ValueError:
        rows.append("album-invalid\tmissing\tValueError")
    rows.append(f"album-invalid-empty\tmissing\t{render_paths(sorted_album([], 'missing'))}")

    for name in (
        "kep2.jpg", "kep10.jpg", "kep02.jpg", "kep0002.jpg",
        "num4294967296.jpg", "num4294967297.jpg", "num1.jpg",
        "Árvíz.jpg", "árvíz.jpg", "A.jpg", "a.jpg",
    ):
        key = ",".join(str(value) for value in natural_name_key(name))
        rows.append(f"natural-key\t{name}\t{key}")

    for label, sample in (("empty", []), ("one", records[:1])):
        for mode in FOLDER_MODES:
            result = sort_folder_blocks(sample, mode)
            rows.append(f"edge-folder\t{label}\t{mode}\t{render_paths(result)}")
        for mode in ALBUM_MODES:
            ordered = sorted_album(sample, mode)
            rows.append(f"edge-album\t{label}\t{mode}\t{render_paths(ordered)}")

    placed = new_places(sorted_album(records, "date"))
    for key, position in placed.items():
        rows.append(f"place\t{key[0]}\t{key[1]}\t{position:.1f}")

    rows.extend(casefold_rows())
    rows.extend(color_identity_rows())
    rows.append(f"sentinel\t{ROMLOTT_KULCS}")

    tabla = "\n".join(rows) + "\n"
    nan_tabla = "\n".join(nan_probe_rows()) + "\n"
    if "--nan-probe" in sys.argv[1:]:
        sys.stdout.write(nan_tabla)
        return
    if "--rust-const" in sys.argv[1:]:
        sys.stdout.write(f'const EXPECTED: &str = r###"{tabla}"###;\n')
    else:
        sys.stdout.write(tabla)


if __name__ == "__main__":
    main()
