"""A PicasaPy Mappakezelő mentési mintáiból Rust-táblát állít elő."""

import argparse
import json
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

from picasapy.app.folder_manager_save import FolderManagerSaveDraft, save_folder_manager
from picasapy.app.library_controller_folders import _LibraryFoldersMixin
from picasapy.scanner.exclude import read_exclude_folders, write_exclude_folders
from picasapy.scanner.scanlist import read_scan_list, write_scan_list
from picasapy.scanner.watched import read_watched_folders, write_watched_folders


_MUNKAGYOKER = Path(__file__).resolve().parents[3]
_TESZTFAJL = Path(__file__).parent / "adatok" / "mappakezelo_mintak.rs"


class _Jel:
    def emit(self):
        pass


class _Vezerlo(_LibraryFoldersMixin):
    def __init__(self, watched_file):
        self._watched_file = watched_file
        self.statusChanged = _Jel()


class _MeresiHiba(OSError):
    pass


_MINTAK = (
    {
        "nev": "uj_figyelt",
        "fajlmod": "letezo",
        "kezdeti_figyelt": ("/photos/old",),
        "kesz_figyelt": ("/photos/old", "/photos/new"),
        "kezdeti_kizart": ("/photos/private",),
        "kesz_kizart": ("/photos/private",),
    },
    {
        "nev": "eltavolitott_figyelt",
        "fajlmod": "letezo",
        "kezdeti_figyelt": ("/photos/old", "/photos/stay"),
        "kesz_figyelt": ("/photos/stay",),
        "kezdeti_kizart": (),
        "kesz_kizart": (),
        "sirok": ("/photos/old",),
    },
    {
        "nev": "uj_kizaras",
        "fajlmod": "letezo",
        "kezdeti_figyelt": (),
        "kesz_figyelt": (),
        "kezdeti_kizart": ("/photos/public",),
        "kesz_kizart": ("/photos/public", "/photos/private"),
        "arcvaltozas": (("/photos/private", False),),
    },
    {
        "nev": "megszunt_kizaras",
        "fajlmod": "letezo",
        "kezdeti_figyelt": (),
        "kesz_figyelt": (),
        "kezdeti_kizart": ("/photos/private",),
        "kesz_kizart": (),
        "arcvaltozas": (("/photos/private", True),),
    },
    {
        "nev": "eredetileg_kizart_visszakapcsolva",
        "fajlmod": "letezo",
        "kezdeti_figyelt": (),
        "kesz_figyelt": (),
        "kezdeti_kizart": ("/photos/private",),
        "kesz_kizart": ("/photos/private",),
        "arcvaltozasok": (
            ("/photos/private", True),
            ("/photos/private", False),
        ),
    },
    {
        "nev": "figyelt_es_kizar",
        "fajlmod": "letezo",
        "kezdeti_figyelt": (),
        "kesz_figyelt": ("/photos/same",),
        "kezdeti_kizart": (),
        "kesz_kizart": ("/photos/same",),
        "arcvaltozas": (("/photos/same", False),),
    },
    {
        "nev": "egymasba_agyazott",
        "fajlmod": "letezo",
        "kezdeti_figyelt": ("/photos/root",),
        "kesz_figyelt": ("/photos/root", "/photos/root/child"),
        "kezdeti_kizart": (),
        "kesz_kizart": ("/photos/root/child",),
        "arcvaltozas": (("/photos/root/child", False),),
    },
    {
        "nev": "valtozatlan",
        "fajlmod": "letezo",
        "kezdeti_figyelt": ("/photos/keep",),
        "kesz_figyelt": ("/photos/keep",),
        "kezdeti_kizart": ("/photos/private",),
        "kesz_kizart": ("/photos/private",),
    },
    {
        "nev": "scanlista_frissul",
        "fajlmod": "letezo",
        "kezdeti_figyelt": ("/photos/root",),
        "kesz_figyelt": ("/photos/root",),
        "kezdeti_kizart": (),
        "kesz_kizart": (),
        "scan_indulo": (("/photos/once",), ("/photos/blocked",), ("/photos/root",)),
        "scan_muveletek": (("/photos/root/child", "none"),),
    },
    {
        "nev": "ures_kiindulo",
        "fajlmod": "ures",
        "kezdeti_figyelt": (),
        "kesz_figyelt": ("/photos/new",),
        "kezdeti_kizart": (),
        "kesz_kizart": (),
        "scan_indulo": ((), (), ()),
    },
    {
        "nev": "hianyzo_beallitas",
        "fajlmod": "hianyzik",
        "kezdeti_figyelt": (),
        "kesz_figyelt": ("/photos/new",),
        "kezdeti_kizart": (),
        "kesz_kizart": (),
    },
    {
        "nev": "utvonal_alakok_es_ismetles",
        "fajlmod": "letezo",
        "kezdeti_figyelt": (
            "C:\\Users\\felhasznalo\\Fényképek\\Camera\\",
            "/Photos/Case",
            "/photos/case",
            "/photos/repeat",
            "/photos/repeat",
        ),
        "kesz_figyelt": (
            "C:\\Users\\felhasznalo\\Fényképek\\Camera\\",
            "/Photos/Case",
            "/photos/case",
            "/photos/repeat",
            "/photos/repeat",
        ),
        "kezdeti_kizart": ("/photos/end/",),
        "kesz_kizart": ("/photos/end/",),
        "arcvaltozas": (("C:\\Users\\felhasznalo\\Fényképek\\Camera\\", False),),
    },
    {
        "nev": "arc_hozzaad_visszavon_ujra_hozzaad",
        "fajlmod": "letezo",
        "kezdeti_figyelt": (),
        "kesz_figyelt": (),
        "kezdeti_kizart": (),
        "kesz_kizart": ("/photos/new",),
        "arcvaltozasok": (
            ("/photos/new", False),
            ("/photos/new", True),
            ("/photos/new", False),
        ),
    },
    {
        "nev": "arc_finish_hiba",
        "fajlmod": "letezo",
        "kezdeti_figyelt": ("/photos/old",),
        "kesz_figyelt": ("/photos/new",),
        "kezdeti_kizart": ("/photos/private",),
        "kesz_kizart": ("/photos/private", "/photos/excluded"),
        "arcvaltozas": (("/photos/excluded", False),),
        "finish_hiba": "finish_hiba",
    },
    {
        "nev": "sirkov_hiba_finish_hiba",
        "fajlmod": "letezo",
        "kezdeti_figyelt": ("/photos/old",),
        "kesz_figyelt": ("/photos/new",),
        "kezdeti_kizart": ("/photos/private",),
        "kesz_kizart": (),
        "sirok": ("/photos/old",),
        "hibas_lepes": "tombstone",
        "finish_hiba": "finish_hiba",
    },
    {
        "nev": "figyelt_iras_hiba_arckizarassal",
        "fajlmod": "letezo",
        "kezdeti_figyelt": ("/photos/old",),
        "kesz_figyelt": ("/photos/new",),
        "kezdeti_kizart": ("/photos/private",),
        "kesz_kizart": ("/photos/private", "/photos/new"),
        "sirok": ("/photos/old",),
        "arcvaltozas": (("/photos/new", False),),
        "hibas_lepes": "watched",
    },
    {
        "nev": "sirkov_iras_hiba_arckizarassal",
        "fajlmod": "letezo",
        "kezdeti_figyelt": ("/photos/old",),
        "kesz_figyelt": ("/photos/new",),
        "kezdeti_kizart": ("/photos/private",),
        "kesz_kizart": ("/photos/private", "/photos/new"),
        "sirok": ("/photos/old",),
        "arcvaltozas": (("/photos/new", False),),
        "hibas_lepes": "tombstone",
    },
    {
        "nev": "arc_iras_hiba_finish_fut",
        "fajlmod": "letezo",
        "kezdeti_figyelt": ("/photos/old",),
        "kesz_figyelt": ("/photos/new",),
        "kezdeti_kizart": ("/photos/private",),
        "kesz_kizart": ("/photos/new",),
        "arcvaltozas": (("/photos/new", False),),
        "hibas_lepes": "faces",
        "mentesi_hiba": "mentesi_hiba",
    },
    {
        "nev": "serult_utf8_beallitas",
        "fajlmod": "serult_utf8",
        "kezdeti_figyelt": (),
        "kesz_figyelt": (),
        "kezdeti_kizart": (),
        "kesz_kizart": (),
        "figyelt_input_hex": "2fff70686f746f0a",
    },
    {
        "nev": "serult_utf8_kizart_mappak",
        "fajlmod": "serult_utf8_kizart",
        "kezdeti_figyelt": ("/photos/ok",),
        "kesz_figyelt": ("/photos/ok",),
        "kezdeti_kizart": (),
        "kesz_kizart": (),
        "kizart_input_hex": "2fff70686f746f0a",
    },
    {
        "nev": "serult_utf8_beolvasasi_lista",
        "fajlmod": "serult_utf8_scanlista",
        "kezdeti_figyelt": (),
        "kesz_figyelt": (),
        "kezdeti_kizart": (),
        "kesz_kizart": (),
        "scan_indulo": ((), (), ()),
        "scan_muveletek": (("/photos/ok", "none"),),
        "scan_input_hex": "2fff70686f746f0a",
    },
    {
        "nev": "scan_allapotok_duplikatumok_ures_ut",
        "fajlmod": "letezo",
        "kezdeti_figyelt": (),
        "kesz_figyelt": (),
        "kezdeti_kizart": (),
        "kesz_kizart": (),
        "scan_indulo": (
            ("/photos/move", "/photos/once", "/photos/move"),
            ("/photos/move", "/photos/blocked", "/photos/move"),
            ("/photos/move", "/photos/root", "/photos/move"),
        ),
        "scan_muveletek": (
            ("", "none"),
            ("/photos/move", "always"),
            ("/photos/move", "once"),
            ("/photos/move", "none"),
            ("/photos/move", "always"),
        ),
    },
)


def _rust_szoveg(value):
    return json.dumps(value, ensure_ascii=False)


def _rust_szelet(values):
    return "&[" + ", ".join(_rust_szoveg(value) for value in values) + "]"


def _rust_kifejezes_szelet(values):
    return "&[" + ", ".join(values) + "]"


def _rust_lepesek(values):
    lepesek = {
        "watchedfolders": "Figyelt",
        "tombstone": "Sirkovek",
        "frexclude": "Arckizaras",
        "finish": "Befejezes",
    }
    return "&[" + ", ".join(f"MentesiLepes::{lepesek[value]}" for value in values) + "]"


def _opcio(value):
    return "None" if value is None else f"Some({value})"


def _scan_input(scan):
    if scan is None:
        return "None"
    scanned, excluded, included = scan
    fields = ", ".join(
        (
            f"scanned: {_rust_szelet(scanned)}",
            f"excluded: {_rust_szelet(excluded)}",
            f"included: {_rust_szelet(included)}",
        )
    )
    return f"Some(ScanInput {{ {fields} }})"


def _scan_muveletek(muveletek):
    if muveletek is None:
        return "None"
    allapotok = {"always": "Mindig", "once": "Egyszer", "none": "Kizar"}
    sorok = ", ".join(
        f"({_rust_szoveg(ut)}, ScanAllapot::{allapotok[allapot]})"
        for ut, allapot in muveletek
    )
    return f"Some(&[{sorok}])"


def _hibakod(minta, lepes):
    if minta.get("hibas_lepes") == lepes:
        raise _MeresiHiba(minta.get("mentesi_hiba", "mentesi_hiba"))


def _eredmeny_alap(minta):
    return {
        "nev": minta["nev"],
        "fajlmod": minta["fajlmod"],
        "kezdeti_figyelt": minta["kezdeti_figyelt"],
        "kesz_figyelt": minta["kesz_figyelt"],
        "kezdeti_kizart": minta["kezdeti_kizart"],
        "kesz_kizart": minta["kesz_kizart"],
        "sirkovek": minta.get("sirok", ()),
        "arcvaltozasok": minta.get("arcvaltozasok", minta.get("arcvaltozas", ())),
        "faces_added": (),
        "faces_removed": (),
        "lepesek": (),
        "callback_sorrend": (),
        "sirkovek_callback": (),
        "figyelt_hex": None,
        "kizart_hex": None,
        "read_error_source": None,
        "hibas_lepes": minta.get("hibas_lepes"),
        "finish_hiba": minta.get("finish_hiba"),
        "hiba": None,
        "read_error_byte_index": None,
        "scan_indulo": minta.get("scan_indulo"),
        "scan_muveletek": minta.get("scan_muveletek"),
        "scan_lepesek_hex": (),
        "scan_elotte_hex": None,
        "scan_utana_hex": None,
    }


def _meres(minta, temp):
    watched_file = temp / "WatchedFolders.txt"
    excluded_file = temp / "FRExcludeFolders.txt"
    scan_file = temp / "scanlist.txt"
    if minta["fajlmod"] == "serult_utf8":
        watched_file.write_bytes(bytes.fromhex(minta["figyelt_input_hex"]))
    elif minta["fajlmod"] == "serult_utf8_kizart":
        write_watched_folders(watched_file, minta["kezdeti_figyelt"])
        excluded_file.write_bytes(bytes.fromhex(minta["kizart_input_hex"]))
    elif minta["fajlmod"] == "serult_utf8_scanlista":
        write_watched_folders(watched_file, minta["kezdeti_figyelt"])
        write_exclude_folders(excluded_file, minta["kezdeti_kizart"])
        scan_file.write_bytes(bytes.fromhex(minta["scan_input_hex"]))
    elif minta["fajlmod"] == "letezo":
        write_watched_folders(watched_file, minta["kezdeti_figyelt"])
        write_exclude_folders(excluded_file, minta["kezdeti_kizart"])
    elif minta["fajlmod"] == "ures":
        write_watched_folders(watched_file, ())
        write_exclude_folders(excluded_file, ())

    eredmeny = _eredmeny_alap(minta)
    try:
        kezdeti_figyelt = read_watched_folders(watched_file)
    except UnicodeDecodeError as error:
        eredmeny["figyelt_hex"] = watched_file.read_bytes().hex()
        eredmeny["read_error_source"] = "figyelt"
        eredmeny["read_error_byte_index"] = error.start
        return eredmeny

    try:
        kezdeti_kizart = read_exclude_folders(excluded_file)
    except UnicodeDecodeError as error:
        eredmeny["kizart_hex"] = excluded_file.read_bytes().hex()
        eredmeny["read_error_source"] = "kizart"
        eredmeny["read_error_byte_index"] = error.start
        return eredmeny

    eredmeny["kezdeti_figyelt"] = kezdeti_figyelt
    eredmeny["kezdeti_kizart"] = kezdeti_kizart
    if minta.get("scan_indulo") is not None:
        if "scan_input_hex" not in minta:
            write_scan_list(scan_file, *minta["scan_indulo"])
        eredmeny["scan_elotte_hex"] = scan_file.read_bytes().hex()
        controller = _Vezerlo(watched_file)
        scan_lepesek = []
        for path, state in minta.get("scan_muveletek", ()):
            try:
                controller.setFolderManagerState(path, state)
            except UnicodeDecodeError as error:
                eredmeny["scan_elotte_hex"] = scan_file.read_bytes().hex()
                eredmeny["read_error_source"] = "scanlista"
                eredmeny["read_error_byte_index"] = error.start
                return eredmeny
            if scan_file.exists():
                scan_lepesek.append(scan_file.read_bytes().hex())
            else:
                scan_lepesek.append(None)
        eredmeny["scan_lepesek_hex"] = tuple(scan_lepesek)
        eredmeny["scan_utana_hex"] = (
            scan_file.read_bytes().hex() if scan_file.exists() else None
        )

    draft = FolderManagerSaveDraft()
    for path in minta.get("sirok", ()):
        draft = draft.with_tombstone(path)
    arcvaltozasok = minta.get("arcvaltozasok", minta.get("arcvaltozas", ()))
    for path, enabled in arcvaltozasok:
        draft = draft.with_face_change(path, enabled)
    plan = draft.to_plan(
        watched=minta["kesz_figyelt"], faces_excluded=minta["kesz_kizart"]
    )
    eredmeny["faces_added"] = plan.faces_added
    eredmeny["faces_removed"] = plan.faces_removed
    callbackok = []
    sirkovek = []

    def write_watched(paths):
        callbackok.append("watched")
        _hibakod(minta, "watched")
        write_watched_folders(watched_file, paths)

    def write_tombstones(paths):
        callbackok.append("tombstone")
        _hibakod(minta, "tombstone")
        sirkovek.extend(paths)

    def write_faces(paths):
        callbackok.append("faces")
        _hibakod(minta, "faces")
        write_exclude_folders(excluded_file, paths)

    def finish():
        callbackok.append("finish")
        if minta.get("finish_hiba"):
            raise _MeresiHiba(minta["finish_hiba"])

    try:
        lepesek = save_folder_manager(
            plan,
            write_watched=write_watched,
            write_tombstones=write_tombstones,
            write_faces=write_faces,
            finish=finish,
        )
        eredmeny["lepesek"] = lepesek
    except _MeresiHiba as error:
        eredmeny["hiba"] = str(error)

    eredmeny["callback_sorrend"] = tuple(callbackok)
    eredmeny["sirkovek_callback"] = tuple(sirkovek)
    eredmeny["figyelt_hex"] = watched_file.read_bytes().hex() if watched_file.exists() else None
    eredmeny["kizart_hex"] = excluded_file.read_bytes().hex() if excluded_file.exists() else None
    return eredmeny


def _kiir_sor(eredmeny):
    fields = (
        ("nev", _rust_szoveg(eredmeny["nev"])),
        ("fajlmod", _rust_szoveg(eredmeny["fajlmod"])),
        ("kezdeti_figyelt", _rust_szelet(eredmeny["kezdeti_figyelt"])),
        ("kesz_figyelt", _rust_szelet(eredmeny["kesz_figyelt"])),
        ("kezdeti_kizart", _rust_szelet(eredmeny["kezdeti_kizart"])),
        ("kesz_kizart", _rust_szelet(eredmeny["kesz_kizart"])),
        ("sirkovek", _rust_szelet(eredmeny["sirkovek"])),
        ("arcvaltozasok", _rust_kifejezes_szelet(
            f"({_rust_szoveg(path)}, {str(enabled).lower()})"
            for path, enabled in eredmeny["arcvaltozasok"]
        )),
        ("faces_added", _rust_szelet(eredmeny["faces_added"])),
        ("faces_removed", _rust_szelet(eredmeny["faces_removed"])),
        ("lepesek", _rust_lepesek(eredmeny["lepesek"])),
        ("callback_sorrend", _rust_szelet(eredmeny["callback_sorrend"])),
        ("sirkovek_callback", _rust_szelet(eredmeny["sirkovek_callback"])),
        ("hibas_lepes", _opcio(
            None if eredmeny["hibas_lepes"] is None else _rust_szoveg(eredmeny["hibas_lepes"])
        )),
        ("finish_hiba", _opcio(
            None if eredmeny["finish_hiba"] is None else _rust_szoveg(eredmeny["finish_hiba"])
        )),
        ("hiba", _opcio(
            None if eredmeny["hiba"] is None else _rust_szoveg(eredmeny["hiba"])
        )),
        ("read_error_byte_index", _opcio(
            None if eredmeny["read_error_byte_index"] is None else str(eredmeny["read_error_byte_index"])
        )),
        ("read_error_source", _opcio(
            None if eredmeny["read_error_source"] is None else _rust_szoveg(eredmeny["read_error_source"])
        )),
        ("figyelt_hex", _opcio(
            None if eredmeny["figyelt_hex"] is None else _rust_szoveg(eredmeny["figyelt_hex"])
        )),
        ("kizart_hex", _opcio(
            None if eredmeny["kizart_hex"] is None else _rust_szoveg(eredmeny["kizart_hex"])
        )),
        ("scan_indulo", _scan_input(eredmeny["scan_indulo"])),
        ("scan_muveletek", _scan_muveletek(eredmeny["scan_muveletek"])),
        ("scan_elotte_hex", _opcio(
            None if eredmeny["scan_elotte_hex"] is None else _rust_szoveg(eredmeny["scan_elotte_hex"])
        )),
        ("scan_lepesek_hex", _rust_kifejezes_szelet(
            "None" if value is None else f"Some({_rust_szoveg(value)})"
            for value in eredmeny["scan_lepesek_hex"]
        )),
        ("scan_utana_hex", _opcio(
            None if eredmeny["scan_utana_hex"] is None else _rust_szoveg(eredmeny["scan_utana_hex"])
        )),
    )
    print("    Minta {")
    for name, value in fields:
        print(f"        {name}: {value},")
    print("    },")


def _tabla():
    (_MUNKAGYOKER / ".tmp").mkdir(exist_ok=True)
    sorok = []
    for minta in _MINTAK:
        with tempfile.TemporaryDirectory(
            dir=_MUNKAGYOKER / ".tmp", prefix="picasapy-mappakezelo-"
        ) as directory:
            sorok.append(_meres(minta, Path(directory)))
    from io import StringIO

    output = StringIO()
    print("const MINTAK: &[Minta] = &[", file=output)
    for eredmeny in sorok:
        eredeti_stdout = sys.stdout
        try:
            sys.stdout = output
            _kiir_sor(eredmeny)
        finally:
            sys.stdout = eredeti_stdout
    print("];", file=output)
    return output.getvalue()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="összeveti a Rust-táblával")
    args = parser.parse_args()
    generated = _tabla()
    if args.check:
        source = _TESZTFAJL.read_text(encoding="utf-8")
        start = source.index("const MINTAK: &[Minta] = &[")
        end = source.index("];", start) + 2
        embedded = source[start:end] + "\n"
        if generated != embedded:
            sys.stderr.write("A PicasaPy mérőtáblája eltér a beágyazott Rust-táblától.\n")
            return 1
    sys.stdout.write(generated)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
