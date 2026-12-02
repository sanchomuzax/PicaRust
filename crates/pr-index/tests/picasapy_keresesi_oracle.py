"""PicasaPy keresési elvárásainak újramérése.

Futtatás (-I opció nélkül): PYTHONPATH="$PICASAPY_SRC" python3 crates/pr-index/tests/picasapy_keresesi_oracle.py
A PICASAPY_SRC értéke a PicasaPy `src` könyvtára. Az indexet ez a parancs
ideiglenes könyvtárban építi fel a lent felsorolt fájlokból.
"""

from __future__ import annotations

import tempfile
from pathlib import Path

from picasapy.index import open_index, search_photos, sync_tree

FOLDERS = {
    "Trips North": [
        "River.Light_42-2.JPG",
        "river-lights_42.jpg",
        "Riverboat.jpg",
        "foo.bar_baz-qux 2026.jpg",
        "Árvíz Észak.jpeg",
        "árvíz noaccent.jpeg",
        "ÁÉŐŰ 2026.JPG",
        "aeou 2026.jpg",
        "Árvíz River.jpg",
        "arviz River.jpg",
        "Ångström.jpg",
        "angstrom.jpg",
        "Árvíz_%_TŰRŐ.jpg",
        "arviz-xx-turo.jpg",
        "Straße.jpg",
        "strasse.jpg",
        "café full.jpg",
        "cafe full.jpg",
        "UpperCASE007.jpg",
        "szín piros river.jpg",
        "szin piros river.jpg",
        "tag notes.jpg",
        "color red.jpg",
        'Quote" mark.jpg',
        "apostrophe's.jpg",
        "percent% star*.jpg",
        "paren (test).jpg",
        "colon:name.jpg",
        "onlyminus-photo.jpg",
        "Echo-file.jpg",
    ],
    "Trips North/Island nest": ["nested river view.jpg", "Echo-child.jpg"],
    "Trips South": ["river south.jpg", "light south.jpg"],
    "Trips": ["river trip.jpg"],
    "North-Tripod": ["tripod river.jpg"],
    "Echo Test": ["echo-file.jpg", "unrelated.jpg"],
    "Echo Test/inner echo": ["child unrelated.jpg"],
    "Árvíz Észak": ["folder-match.jpg", "árokban.jpg"],
    "Árvíz River": ["accent-folder-one.jpg", "accent-folder-two.jpg"],
    "arviz River": ["plain-folder-one.jpg", "plain-folder-two.jpg"],
    "Cafe Full": ["folder-cafe.jpg", "unrelated-folder.jpg"],
}

LONG_QUERY = " ".join(f"term{number}" for number in range(80))
MANY_EXCLUSIONS = "river " + " ".join(
    f"-absent{number}" for number in range(499)
) + " -light"
QUERIES = [
    ("empty", ""),
    ("spaces", "   "),
    ("delimiters", " ,./\\ "),
    ("minus_only", "-"),
    ("one_word", "river"),
    ("one_prefix", "riv"),
    ("inside_nonprefix", "ver"),
    ("two_words", "river light"),
    ("two_words_reversed", "light river"),
    ("filename_word_split", "foo baz"),
    ("filename_middle_hyphen", "foo-bar"),
    ("extension_word", "jpg"),
    ("case_fold", "UPPERCASE"),
    ("digit_prefix", "202"),
    ("accent_positive_lower", "árvíz"),
    ("accent_positive_upper", "ÁRVÍZ"),
    ("accent_no_mark", "arviz"),
    ("accent_letters", "áéőű"),
    ("accent_letters_no_mark", "aeou"),
    ("accent_swedish", "angstrom"),
    ("accent_punctuation", "ARVIZ_%_"),
    ("sharp_s_plain", "strasse"),
    ("sharp_s_accent", "straße"),
    ("accent_excluded", "river -árvíz"),
    ("unaccent_excluded", "river -arviz"),
    ("filename_accent_only", "café"),
    ("filename_unaccent_only", "cafe"),
    ("folder_accent", "Észak"),
    ("folder_no_accent", "Eszak"),
    ("folder_excluded_accent", "trips -észak"),
    ("folder_excluded_no_accent", "trips -eszak"),
    ("excluded_only", "-river"),
    ("positive_and_excluded", "river -lights"),
    ("multiple_exclusions", "river -light -lights"),
    ("multiple_exclusions_reverse", "river -lights -light"),
    ("folder_multiple_exclusions", "river -south -north"),
    ("duplicate_positive", "river river"),
    ("duplicate_negative", "river -light -light"),
    ("excluded_everywhere", "river -river"),
    ("hyphen_middle", "north-trip"),
    ("folder_complete_name", "echo test"),
    ("folder_and_file", "echo"),
    ("nested_folder", "inner echo"),
    ("filename_quote", 'quote" mark'),
    ("query_quote", 'river" light'),
    ("filename_apostrophe", "apostrophe's"),
    ("filename_percent", "percent% star*"),
    ("query_underscore", "river_light"),
    ("filename_parenthesis", "paren (test)"),
    ("query_colon", "colon:name"),
    ("query_colon_prefix", "colon:na"),
    ("query_slashes", "/river.light/"),
    ("tag_prefix", "tag:echo"),
    ("tag_negative", "tag:-river"),
    ("cimke_prefix", "címke:echo"),
    ("color_prefix", "color:red"),
    ("color_prefix_and_text", "color:red river"),
    ("color_negative", "-color:red"),
    ("color_hungarian_prefix", "szín:piros"),
    ("color_hungarian_prefix_and_text", "szín:piros river"),
    ("color_ascii_prefix", "szin:piros"),
    ("color_ascii_prefix_and_text", "szin:piros river"),
    ("many_exclusions", MANY_EXCLUSIONS),
    ("many_words", LONG_QUERY),
]


def main() -> None:
    ideiglenes_gyoker = Path(__file__).resolve().parents[3] / ".tmp"
    ideiglenes_gyoker.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(
        prefix="picasapy-search-oracle-", dir=ideiglenes_gyoker
    ) as temp:
        base = Path(temp)
        root = base / "photos"
        for folder, filenames in FOLDERS.items():
            path = root / folder
            path.mkdir(parents=True, exist_ok=True)
            for filename in filenames:
                (path / filename).write_bytes(b"")
        with open_index(base / "index.sqlite") as connection:
            sync_tree(connection, root)
            for name, query in QUERIES:
                paths = (
                    f"{Path(photo.folder_path).relative_to(root).as_posix()}/{photo.name}"
                    for photo in search_photos(connection, query)
                )
                print(f"{name}\t{';'.join(paths)}")


if __name__ == "__main__":
    main()
