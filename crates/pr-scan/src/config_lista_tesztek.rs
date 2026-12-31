//! A tábla a PicasaPy tényleges kimenetéből készült.
//!
//! Újramérés a PicasaPy munkafájából, a `TMPDIR` értékét a PicaRust `.tmp`
//! könyvtárára állítva:
//!
//! ```sh
//! TMPDIR=/path/to/PicaRust/.tmp PYTHONPATH=src python3 - <<'PY'
//! import json, os, tempfile
//! from pathlib import Path
//! from picasapy.scanner.config_files import read_path_list, find_config_file
//! from picasapy.scanner.watched import read_watched_folders, write_watched_folders
//! from picasapy.scanner.exclude import read_exclude_folders, write_exclude_folders, is_excluded
//! from picasapy.scanner.scanlist import read_scan_list, write_scan_list
//!
//! path_inputs = [
//!     ("missing", None), ("empty", ""), ("bom", "efbbbf"),
//!     ("blank", "200920200d0a090a0d0a"),
//!     ("crlf", "433a5c55736572735c66656c6861737a6e616c6f5c50696374757265730d0a2f686f6d652f66656c6861737a6e616c6f2f4b6570656b0d0a"),
//!     ("trim", "0920433a5c55736572735c66656c6861737a6e616c6f5c506963747572657320090a092f686f6d652f66656c6861737a6e616c6f2f4b6570656b09"),
//!     ("mixed", "2f686f6d652f66656c6861737a6e616c6f2f4b6570656b0d0a2f6d6e742f66656c6861737a6e616c6f2f666f746f0a2f7661722f74656d702f616c62756d0d2f726f6c6c2f6b6570656b0a"),
//!     ("paths", "433a5c55736572735c66656c6861737a6e616c6f5c50696374757265730a5c5c6b69737a6f6c67616c6f5c6d65676f737a7461735c4b6570656b0a2f686f6d652f66656c6861737a6e616c6f2f4b6570656b2f0a2f686f6d652f66656c6861737a6e616c6f2f4bc3a970656b207072c3b362610a2e2f6b6570656b2f72656c6174c3ad760a2e2f6b6570656b2f72656c6174c3ad760a"),
//!     ("long", ("78" * 300) + "0a"),
//!     ("unicode_separators", "2f610b2f620c2f631c2f641d2f651e2f66c2852f67e280a82f68e280a92f690a"),
//!     ("unicode_whitespace", "c2a02f610a2f62e280830a2f63e380800a1f2f640a2f65c2a00a"),
//!     ("double_bom", "efbbbfefbbbf2f610a"),
//!     ("middle_bom", "2f61efbbbf2f620a"),
//!     ("bom_after_content", "2f610aefbbbf2f620a"),
//! ]
//! scan_inputs = [
//!     ("missing", None), ("empty", ""), ("bom", "efbbbf"),
//!     ("groups", "2f686f6d652f66656c6861737a6e616c6f2f656c736f0a2d2f686f6d652f66656c6861737a6e616c6f2f6b697a6172740a2b2f686f6d652f66656c6861737a6e616c6f2f6265766574740a2d0a2b0a2d20656c6f6c2073706163650a2b092f686f6d652f66656c6861737a6e616c6f2f7461620a2f686f6d652f66656c6861737a6e616c6f2f6b6574746f0a2d2f686f6d652f66656c6861737a6e616c6f2f6b6574746f0a2b2f686f6d652f66656c6861737a6e616c6f2f6b6574746f0a"),
//!     ("unterminated", "2f612f6265666f6761646f74740d0a2d2f612f6b697a6172740a2b2f612f6265666f6761646f7474"),
//!     ("prefix_edges", "2d2d610a2b2d620a2d200a2b200a2d092f610a"),
//!     ("unicode_separators", "2f610b2d2f620c2b2f631c2f641d2f651e2f66c2852d2f67e280a82b2f68e280a90a"),
//! ]
//! with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
//!     root = Path(tmp)
//!     result = {"paths": [], "scan": [], "invalid": [], "writes": [], "roundtrips": []}
//!     for name, encoded in path_inputs:
//!         path = root / (name + ".txt")
//!         if encoded is None: path.unlink(missing_ok=True)
//!         else: path.write_bytes(bytes.fromhex(encoded))
//!         result["paths"].append([name, encoded, list(read_path_list(path)), list(read_watched_folders(path)), list(read_exclude_folders(path))])
//!     for name, encoded in scan_inputs:
//!         path = root / ("scan-" + name + ".txt")
//!         if encoded is None: path.unlink(missing_ok=True)
//!         else: path.write_bytes(bytes.fromhex(encoded))
//!         result["scan"].append([name, encoded, list(map(list, read_scan_list(path)))])
//!     for encoded in ("ff", "2f61ff0a", "efbbbf2f61ff0a", "ef", "efbb", "efbb0a", "ef0a"):
//!         path = root / ("invalid-" + encoded + ".txt")
//!         path.write_bytes(bytes.fromhex(encoded))
//!         outcomes = []
//!         for function in (read_path_list, read_watched_folders, read_exclude_folders, read_scan_list):
//!             try:
//!                 function(path)
//!                 outcomes.append([function.__name__, "accepted"])
//!             except UnicodeDecodeError as error:
//!                 outcomes.append([function.__name__, "UnicodeDecodeError", error.start, error.end, error.reason])
//!         result["invalid"].append([encoded, outcomes])
//!     for name, scanned, excluded, included in [
//!         ("empty", (), (), ()),
//!         ("one", ("/home/felhasznalo/Képek",), ("/home/felhasznalo/Képek",), ()),
//!         ("multiple", (r"C:\Users\felhasznalo\Pictures", "/home/felhasznalo/Képek"), (r"\\kiszolgalo\megosztas\Képek",), ("./relatív/út",)),
//!         ("lossy", (" /a ", "line\nbreak", "-dash"), (" -excluded ",), ("+included\nnext",)),
//!     ]:
//!         w, e, s = root / ("w-"+name), root / ("e-"+name), root / ("s-"+name)
//!         write_watched_folders(w, scanned); write_exclude_folders(e, excluded); write_scan_list(s, scanned, excluded, included)
//!         result["writes"].append([name, w.read_bytes().hex(), e.read_bytes().hex(), s.read_bytes().hex(), list(read_watched_folders(w)), list(read_exclude_folders(e)), list(map(list, read_scan_list(s)))])
//!     for kind, encoded in [("path", "2f610a2f62"), ("scan", "2f610a2d2f620a2b2f63")]:
//!         source = root / ("roundtrip-" + kind + ".txt")
//!         source.write_bytes(bytes.fromhex(encoded))
//!         if kind == "path":
//!             before = read_path_list(source)
//!             target = root / "roundtrip-path-out.txt"
//!             write_watched_folders(target, before)
//!             after = read_watched_folders(target)
//!         else:
//!             before = read_scan_list(source)
//!             target = root / "roundtrip-scan-out.txt"
//!             write_scan_list(target, *before)
//!             after = read_scan_list(target)
//!         result["roundtrips"].append([kind, encoded, list(map(list, before)) if kind == "scan" else list(before), target.read_bytes().hex(), list(map(list, after)) if kind == "scan" else list(after)])
//!     names = root / "names"; names.mkdir()
//!     for name in ("watchedfolders.txt", "WatchedFolders.txt", "WATCHEDFOLDERS.TXT", "other.txt", "expected.txt", "képek.txt", "KÉPEK.TXT", "фото.txt", "ФОТО.TXT"): (names/name).touch()
//!     empty_names = root / "empty_names"; empty_names.mkdir()
//!     result["find"] = [find_config_file(names, target).name if find_config_file(names, target) else None for target in ("WatchedFolders.txt", "expected.txt", "absent.txt", "KÉPEK.TXT", "képek.txt", "фото.txt")]
//!     result["find"].append(find_config_file(empty_names, "WatchedFolders.txt"))
//!     result["exclude"] = [is_excluded(Path(folder), tuple(map(Path, roots))) for folder, roots in [
//!         ("/a/b", ("/a/b",)), ("/a/b/c", ("/a/b",)),
//!         ("/a", ("/a/b",)), ("/a/bc", ("/a/b",)),
//!         ("/a/B", ("/a/b",)), ("/a/b/", ("/a/b",)), ("/a/b", ()),
//!         ("/a/b/child", ("/z", "/a/b")), ("/x", ("/z", "/a/b")),
//!         ("/a", ("",)), ("/a/b/..", ("/a/b",)),
//!         ("relatív/../a", ("a",)),
//!     ]]
//!     result["resolve"] = [[folder, roots, is_excluded(Path(folder), tuple(map(Path, roots)))] for folder, roots in [("/a/b/..", ("/a/b",)), ("relatív/../a", ("a",))]]
//!     print(json.dumps(result, ensure_ascii=False, indent=2))
//! PY
//! ```

use std::path::{Path, PathBuf};

use crate::config_files::{find_config_file, read_path_list, InvalidUtf8Error};
use crate::exclude::{is_excluded, read_exclude_folders, write_exclude_folders};
use crate::scanlist::{read_scan_list, write_scan_list, ScanList};
use crate::watched::{read_watched_folders, write_watched_folders};

fn hex_bytes(input: &str) -> Vec<u8> {
    let mut result = Vec::with_capacity(input.len() / 2);
    let (pairs, _) = input.as_bytes().as_chunks::<2>();
    for pair in pairs {
        let digit = |byte: u8| match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        };
        if let (Some(high), Some(low)) = (digit(pair[0]), digit(pair[1])) {
            result.push(high * 16 + low);
        }
    }
    result
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn path_list_beolvasas_a_picasa_kimenetevel_egyezik() {
    struct Eset {
        nev: &'static str,
        hex: Option<&'static str>,
        vart: &'static [&'static str],
    }

    let esetek = [
        Eset { nev: "hiányzó", hex: None, vart: &[] },
        Eset { nev: "üres", hex: Some(""), vart: &[] },
        Eset { nev: "csak BOM", hex: Some("efbbbf"), vart: &[] },
        Eset { nev: "üres sorok", hex: Some("200920200d0a090a0d0a"), vart: &[] },
        Eset {
            nev: "CRLF",
            hex: Some("433a5c55736572735c66656c6861737a6e616c6f5c50696374757265730d0a2f686f6d652f66656c6861737a6e616c6f2f4b6570656b0d0a"),
            vart: &[r"C:\Users\felhasznalo\Pictures", "/home/felhasznalo/Kepek"],
        },
        Eset {
            nev: "LF, szóköz és tabulátor, lezáratlan sor",
            hex: Some("0920433a5c55736572735c66656c6861737a6e616c6f5c506963747572657320090a092f686f6d652f66656c6861737a6e616c6f2f4b6570656b09"),
            vart: &[r"C:\Users\felhasznalo\Pictures", "/home/felhasznalo/Kepek"],
        },
        Eset {
            nev: "vegyes sortörések",
            hex: Some("2f686f6d652f66656c6861737a6e616c6f2f4b6570656b0d0a2f6d6e742f66656c6861737a6e616c6f2f666f746f0a2f7661722f74656d702f616c62756d0d2f726f6c6c2f6b6570656b0a"),
            vart: &["/home/felhasznalo/Kepek", "/mnt/felhasznalo/foto", "/var/temp/album", "/roll/kepek"],
        },
        Eset {
            nev: "útvonalformátumok, ismétlés",
            hex: Some("433a5c55736572735c66656c6861737a6e616c6f5c50696374757265730a5c5c6b69737a6f6c67616c6f5c6d65676f737a7461735c4b6570656b0a2f686f6d652f66656c6861737a6e616c6f2f4b6570656b2f0a2f686f6d652f66656c6861737a6e616c6f2f4bc3a970656b207072c3b362610a2e2f6b6570656b2f72656c6174c3ad760a2e2f6b6570656b2f72656c6174c3ad760a"),
            vart: &[r"C:\Users\felhasznalo\Pictures", r"\\kiszolgalo\megosztas\Kepek", "/home/felhasznalo/Kepek/", "/home/felhasznalo/Képek próba", "./kepek/relatív", "./kepek/relatív"],
        },
    ];

    for eset in esetek {
        let input = eset.hex.map(hex_bytes).unwrap_or_default();
        let vart = strings(eset.vart);
        assert_eq!(read_path_list(&input), Ok(vart.clone()), "{}", eset.nev);
        assert_eq!(
            read_watched_folders(&input),
            Ok(vart.clone()),
            "{}",
            eset.nev
        );
        assert_eq!(read_exclude_folders(&input), Ok(vart), "{}", eset.nev);
    }
}

#[test]
fn path_list_kezeli_a_haromszaz_bajtos_utat() {
    let input = hex_bytes(&format!("{}0a", "78".repeat(300)));
    assert_eq!(read_path_list(&input), Ok(vec!["x".repeat(300)]));
}

#[test]
fn path_list_felbontja_a_crlf_lf_es_cr_sortoreseket() {
    let input = hex_bytes("2f686f6d652f66656c6861737a6e616c6f2f4b6570656b0d0a2f6d6e742f66656c6861737a6e616c6f2f666f746f0a2f7661722f74656d702f616c62756d0d2f726f6c6c2f6b6570656b0a");
    assert_eq!(
        read_path_list(&input),
        Ok(strings(&[
            "/home/felhasznalo/Kepek",
            "/mnt/felhasznalo/foto",
            "/var/temp/album",
            "/roll/kepek",
        ]))
    );
}

#[test]
fn path_list_a_unicode_sorhatarokat_es_bom_helyzeteket_a_picasa_szerint_kezeli() {
    let esetek = [
        (
            "unicode sorelválasztók",
            "2f610b2f620c2f631c2f641d2f651e2f66c2852f67e280a82f68e280a92f690a",
            strings(&["/a", "/b", "/c", "/d", "/e", "/f", "/g", "/h", "/i"]),
        ),
        (
            "unicode szóközök",
            "c2a02f610a2f62e280830a2f63e380800a1f2f640a2f65c2a00a",
            strings(&["/a", "/b", "/c", "/d", "/e"]),
        ),
        ("dupla BOM", "efbbbfefbbbf2f610a", strings(&["\u{feff}/a"])),
        (
            "sor közepi BOM",
            "2f61efbbbf2f620a",
            strings(&["/a\u{feff}/b"]),
        ),
        (
            "BOM tartalom előtt",
            "2f610aefbbbf2f620a",
            strings(&["/a", "\u{feff}/b"]),
        ),
    ];

    for (nev, input, vart) in esetek {
        assert_eq!(read_path_list(&hex_bytes(input)), Ok(vart), "{nev}");
    }
}

#[test]
fn path_list_levagja_a_sorok_kulso_szokozet_es_tabulatorat() {
    let input = hex_bytes("0920433a5c55736572735c66656c6861737a6e616c6f5c506963747572657320090a092f686f6d652f66656c6861737a6e616c6f2f4b6570656b09");
    assert_eq!(
        read_path_list(&input),
        Ok(strings(&[
            r"C:\Users\felhasznalo\Pictures",
            "/home/felhasznalo/Kepek"
        ]))
    );
}

#[test]
fn a_beolvasasi_lista_elovalaggal_csoportosit_es_megtartja_a_sorrendet() {
    let input = hex_bytes("2f686f6d652f66656c6861737a6e616c6f2f656c736f0a2d2f686f6d652f66656c6861737a6e616c6f2f6b697a6172740a2b2f686f6d652f66656c6861737a6e616c6f2f6265766574740a2d0a2b0a2d20656c6f6c2073706163650a2b092f686f6d652f66656c6861737a6e616c6f2f7461620a2f686f6d652f66656c6861737a6e616c6f2f6b6574746f0a2d2f686f6d652f66656c6861737a6e616c6f2f6b6574746f0a2b2f686f6d652f66656c6861737a6e616c6f2f6b6574746f0a");
    assert_eq!(
        read_scan_list(&input),
        Ok(ScanList {
            scanned: strings(&["/home/felhasznalo/elso", "/home/felhasznalo/ketto"]),
            excluded: strings(&[
                "/home/felhasznalo/kizart",
                "",
                " elol space",
                "/home/felhasznalo/ketto",
            ]),
            included: strings(&[
                "/home/felhasznalo/bevett",
                "",
                "\t/home/felhasznalo/tab",
                "/home/felhasznalo/ketto",
            ]),
        })
    );
}

#[test]
fn a_beolvasasi_lista_unicode_sorhatarokat_es_szokatlan_elovalagokat_kezel() {
    assert_eq!(
        read_scan_list(&hex_bytes(
            "2f610b2d2f620c2b2f631c2f641d2f651e2f66c2852d2f67e280a82b2f68e280a90a",
        )),
        Ok(ScanList {
            scanned: strings(&["/a", "/d", "/e", "/f"]),
            excluded: strings(&["/b", "/g"]),
            included: strings(&["/c", "/h"]),
        })
    );
    assert_eq!(
        read_scan_list(&hex_bytes("2d2d610a2b2d620a2d200a2b200a2d092f610a")),
        Ok(ScanList {
            scanned: Vec::new(),
            excluded: strings(&["-a", "", "\t/a"]),
            included: strings(&["-b", ""]),
        })
    );
}

#[test]
fn a_beolvasasi_lista_bomot_es_lezaras_nelkuli_sort_kezel() {
    assert_eq!(
        read_scan_list(&hex_bytes("efbbbf")),
        Ok(ScanList::default())
    );
    assert_eq!(
        read_scan_list(&hex_bytes(
            "2f612f6265666f6761646f74740d0a2d2f612f6b697a6172740a2b2f612f6265666f6761646f7474",
        )),
        Ok(ScanList {
            scanned: strings(&["/a/befogadott"]),
            excluded: strings(&["/a/kizart"]),
            included: strings(&["/a/befogadott"]),
        })
    );
}

#[test]
fn a_beolvasasi_lista_hianyzo_es_uressel_fajlbol_is_beolvashato() {
    assert_eq!(read_scan_list(&[]), Ok(ScanList::default()));
    assert_eq!(read_scan_list(b""), Ok(ScanList::default()));
}

#[test]
fn a_beolvasok_hibat_adnak_a_hibas_utf8_bajthelyevel() {
    for (input, byte_index) in [("ff", 0), ("2f61ff0a", 2), ("efbbbf2f61ff0a", 2)] {
        let bytes = hex_bytes(input);
        let error = InvalidUtf8Error {
            byte_index,
            error_len: Some(1),
        };
        assert_eq!(read_path_list(&bytes), Err(error), "path: {input}");
        assert_eq!(read_watched_folders(&bytes), Err(error), "watched: {input}");
        assert_eq!(read_exclude_folders(&bytes), Err(error), "exclude: {input}");
        assert_eq!(read_scan_list(&bytes), Err(error), "scan: {input}");
    }
}

#[test]
fn a_csonka_bomot_a_picasa_kimenete_szerint_olvassa() {
    let ures_esetek = ["ef", "efbb", "efbbbf", ""];
    for input in ures_esetek {
        let bytes = hex_bytes(input);
        assert_eq!(read_path_list(&bytes), Ok(Vec::new()), "path: {input}");
        assert_eq!(
            read_watched_folders(&bytes),
            Ok(Vec::new()),
            "watched: {input}"
        );
        assert_eq!(
            read_exclude_folders(&bytes),
            Ok(Vec::new()),
            "exclude: {input}"
        );
        assert_eq!(
            read_scan_list(&bytes),
            Ok(ScanList::default()),
            "scan: {input}"
        );
    }
    let hibas_esetek = [("efbb0a", 2), ("ef0a", 1)];
    for (input, error_len) in hibas_esetek {
        let error = InvalidUtf8Error {
            byte_index: 0,
            error_len: Some(error_len),
        };
        let bytes = hex_bytes(input);
        assert_eq!(read_path_list(&bytes), Err(error), "path: {input}");
        assert_eq!(read_watched_folders(&bytes), Err(error), "watched: {input}");
        assert_eq!(read_exclude_folders(&bytes), Err(error), "exclude: {input}");
        assert_eq!(read_scan_list(&bytes), Err(error), "scan: {input}");
    }
    for input in ["efbbbf", ""] {
        let bytes = hex_bytes(input);
        assert_eq!(read_path_list(&bytes), Ok(Vec::new()), "path: {input}");
        assert_eq!(
            read_watched_folders(&bytes),
            Ok(Vec::new()),
            "watched: {input}"
        );
        assert_eq!(
            read_exclude_folders(&bytes),
            Ok(Vec::new()),
            "exclude: {input}"
        );
        assert_eq!(
            read_scan_list(&bytes),
            Ok(ScanList::default()),
            "scan: {input}"
        );
    }
}

#[test]
fn invalid_utf8_error_jelzi_a_csonka_es_tobb_bajtos_hibat() {
    assert_eq!(
        read_path_list(&hex_bytes("e282")),
        Err(InvalidUtf8Error {
            byte_index: 0,
            error_len: None,
        })
    );
    assert_eq!(
        read_path_list(&hex_bytes("e28228")),
        Err(InvalidUtf8Error {
            byte_index: 0,
            error_len: Some(2),
        })
    );
    let error = InvalidUtf8Error {
        byte_index: 2,
        error_len: Some(2),
    };
    assert_eq!(error.to_string(), "érvénytelen UTF-8 a(z) 2. bájtnál");
}

#[test]
fn minden_egybajtos_bemenet_panik_nelkul_olvashato() {
    for byte in 0..=u8::MAX {
        let input = [byte];
        let _ = read_path_list(&input);
        let _ = read_watched_folders(&input);
        let _ = read_exclude_folders(&input);
        let _ = read_scan_list(&input);
    }
}

#[test]
fn a_kiiras_bajtra_egyezik_es_visszaolvashato() {
    struct Eset {
        nev: &'static str,
        figyelt: &'static [&'static str],
        kizart: &'static [&'static str],
        felvett: &'static [&'static str],
        figyelt_hex: &'static str,
        kizart_hex: &'static str,
        scan_hex: &'static str,
    }
    let esetek = [
        Eset { nev: "üres", figyelt: &[], kizart: &[], felvett: &[], figyelt_hex: "", kizart_hex: "", scan_hex: "" },
        Eset {
            nev: "egy ékezetes út",
            figyelt: &["/home/felhasznalo/Képek"],
            kizart: &["/home/felhasznalo/Képek"],
            felvett: &[],
            figyelt_hex: "2f686f6d652f66656c6861737a6e616c6f2f4bc3a970656b0a",
            kizart_hex: "2f686f6d652f66656c6861737a6e616c6f2f4bc3a970656b0a",
            scan_hex: "2f686f6d652f66656c6861737a6e616c6f2f4bc3a970656b0a2d2f686f6d652f66656c6861737a6e616c6f2f4bc3a970656b0a",
        },
        Eset {
            nev: "több út",
            figyelt: &[r"C:\Users\felhasznalo\Pictures", "/home/felhasznalo/Képek"],
            kizart: &[r"\\kiszolgalo\megosztas\Képek"],
            felvett: &["./relatív/út"],
            figyelt_hex: "433a5c55736572735c66656c6861737a6e616c6f5c50696374757265730a2f686f6d652f66656c6861737a6e616c6f2f4bc3a970656b0a",
            kizart_hex: "5c5c6b69737a6f6c67616c6f5c6d65676f737a7461735c4bc3a970656b0a",
            scan_hex: "433a5c55736572735c66656c6861737a6e616c6f5c50696374757265730a2f686f6d652f66656c6861737a6e616c6f2f4bc3a970656b0a2d5c5c6b69737a6f6c67616c6f5c6d65676f737a7461735c4bc3a970656b0a2b2e2f72656c6174c3ad762fc3ba740a",
        },
        Eset {
            nev: "sortörés, szélső szóköz, mínusz és visszaolvasás",
            figyelt: &[" /a ", "line\nbreak", "-dash"],
            kizart: &[" -excluded "],
            felvett: &["+included\nnext"],
            figyelt_hex: "202f61200a6c696e650a627265616b0a2d646173680a",
            kizart_hex: "202d6578636c75646564200a",
            scan_hex: "202f61200a6c696e650a627265616b0a2d646173680a2d202d6578636c75646564200a2b2b696e636c756465640a6e6578740a",
        },
    ];

    for eset in esetek {
        let figyelt = strings(eset.figyelt);
        let kizart = strings(eset.kizart);
        let felvett = strings(eset.felvett);
        let figyelt_bytes = write_watched_folders(&figyelt);
        let kizart_bytes = write_exclude_folders(&kizart);
        let scan_bytes = write_scan_list(&figyelt, &kizart, &felvett);
        assert_eq!(
            figyelt_bytes,
            hex_bytes(eset.figyelt_hex),
            "figyelt: {}",
            eset.nev
        );
        assert_eq!(
            kizart_bytes,
            hex_bytes(eset.kizart_hex),
            "kizárt: {}",
            eset.nev
        );
        assert_eq!(
            scan_bytes,
            hex_bytes(eset.scan_hex),
            "scanlist: {}",
            eset.nev
        );
        if eset.nev == "sortörés, szélső szóköz, mínusz és visszaolvasás" {
            assert_eq!(
                read_watched_folders(&figyelt_bytes),
                Ok(strings(&["/a", "line", "break", "-dash"]))
            );
            assert_eq!(
                read_exclude_folders(&kizart_bytes),
                Ok(strings(&["-excluded"]))
            );
            assert_eq!(
                read_scan_list(&scan_bytes),
                Ok(ScanList {
                    scanned: strings(&["/a", "line", "break", "next"]),
                    excluded: strings(&["dash", " -excluded"]),
                    included: strings(&["+included"]),
                })
            );
        } else {
            assert_eq!(
                read_watched_folders(&figyelt_bytes),
                Ok(figyelt.clone()),
                "figyelt kör: {}",
                eset.nev
            );
            assert_eq!(
                read_exclude_folders(&kizart_bytes),
                Ok(kizart.clone()),
                "kizárt kör: {}",
                eset.nev
            );
            assert_eq!(
                read_scan_list(&scan_bytes),
                Ok(ScanList {
                    scanned: figyelt,
                    excluded: kizart,
                    included: felvett,
                }),
                "scanlist kör: {}",
                eset.nev
            );
        }
    }
}

#[test]
fn a_lezaratlan_bemeneti_utolso_sor_kiirasa_soreveget_ad_es_visszaolvashato() {
    let path_bytes = read_path_list(&hex_bytes("2f610a2f62")).map(|paths| {
        let output = write_watched_folders(&paths);
        assert_eq!(output, hex_bytes("2f610a2f620a"));
        assert_eq!(read_watched_folders(&output), Ok(paths));
        output
    });
    assert_eq!(path_bytes, Ok(hex_bytes("2f610a2f620a")));

    let input = hex_bytes("2f610a2d2f620a2b2f63");
    let kiirt = read_scan_list(&input).map(|olvasott| {
        let vart = ScanList {
            scanned: strings(&["/a"]),
            excluded: strings(&["/b"]),
            included: strings(&["/c"]),
        };
        assert_eq!(olvasott, vart);
        let kiirt = write_scan_list(&olvasott.scanned, &olvasott.excluded, &olvasott.included);
        assert_eq!(read_scan_list(&kiirt), Ok(olvasott));
        kiirt
    });
    assert_eq!(kiirt, Ok(hex_bytes("2f610a2d2f620a2b2f630a")));
}

#[test]
fn a_kizaras_egyezik_a_mappaval_es_a_leszarmazottal() {
    let roots = ["/a/b".into()];
    assert!(is_excluded(Path::new("/a/b"), &roots));
    assert!(is_excluded(Path::new("/a/b/c"), &roots));
}

#[test]
fn a_kizaras_nem_egyezik_az_osevel_vagy_azonos_elotagu_testverrel() {
    let roots = ["/a/b".into()];
    assert!(!is_excluded(Path::new("/a"), &roots));
    assert!(!is_excluded(Path::new("/a/bc"), &roots));
}

#[test]
fn a_kizaras_esetfuggetlenul_nem_egyezik_es_kezel_uressort() {
    let roots = ["/a/b".into()];
    assert!(!is_excluded(Path::new("/a/B"), &roots));
    assert!(!is_excluded(Path::new("/a/b"), &[]));
}

#[test]
fn a_kizaras_elhagyja_a_zaro_elvalasztot() {
    let roots = ["/a/b".into()];
    assert!(is_excluded(Path::new("/a/b/"), &roots));
}

#[test]
fn a_kizaras_tobb_gyokerbol_barmelyik_talalatara_igaz() {
    let roots = ["/z".into(), "/a/b".into()];
    assert!(is_excluded(Path::new("/a/b/child"), &roots));
    assert!(!is_excluded(Path::new("/a/bc"), &roots));
}

#[test]
fn az_ures_kizarasi_gyoker_nem_zar_ki_semmit() {
    let roots = [PathBuf::from("")];
    assert!(!is_excluded(Path::new("/a"), &roots));
}

#[test]
fn a_kizaras_nem_oldja_fel_a_dotdot_es_relativ_utvonalat() {
    let gyoker = [PathBuf::from("/a/b")];
    assert!(is_excluded(Path::new("/a/b/.."), &gyoker));
    let gyoker = [PathBuf::from("a")];
    assert!(!is_excluded(Path::new("relatív/../a"), &gyoker));
}

#[test]
fn fajlnevkereses_pontosan_es_esetfuggetlenul_az_elso_rendezett_fajlt_adja() {
    let nevek = strings(&[
        "watchedfolders.txt",
        "WatchedFolders.txt",
        "WATCHEDFOLDERS.TXT",
        "other.txt",
        "expected.txt",
    ]);
    assert_eq!(
        find_config_file(&nevek, "expected.txt"),
        Some("expected.txt")
    );
    assert_eq!(
        find_config_file(&nevek, "wAtChEdFoLdErS.TxT"),
        Some("WATCHEDFOLDERS.TXT")
    );
    assert_eq!(find_config_file(&nevek, "absent.txt"), None);
    assert_eq!(find_config_file(&[], "WatchedFolders.txt"), None);
}

#[test]
fn fajlnevkereses_unicode_nevre_is_esetfuggetlen_a_picasa_szerint() {
    let nevek = strings(&["képek.txt", "KÉPEK.TXT"]);
    assert_eq!(find_config_file(&nevek, "képek.txt"), Some("KÉPEK.TXT"));
    let nevek = strings(&["фото.txt", "ФОТО.TXT"]);
    assert_eq!(find_config_file(&nevek, "фото.txt"), Some("ФОТО.TXT"));
}

/// A PicasaPy `test_watched.py` és `test_exclude.py` maradék esetei:
/// üres sorok útvonalak között, BOM útvonal előtt, üres lista írása
/// törli a régit, kisbetűs `FRExcludeFolders.txt` név is megtalálható.
#[test]
fn a_figyelt_es_kizart_lista_ures_sora_bomja_es_ures_irasa_a_picasapy_szerint() {
    let bemenet = b"\xef\xbb\xbf/kepek\n\n/b\n\n";
    assert_eq!(
        read_watched_folders(bemenet),
        Ok(strings(&["/kepek", "/b"]))
    );
    assert_eq!(
        read_exclude_folders(bemenet),
        Ok(strings(&["/kepek", "/b"]))
    );
    assert_eq!(write_watched_folders(&[]), Vec::<u8>::new());
    assert_eq!(write_exclude_folders(&[]), Vec::<u8>::new());
    assert_eq!(
        read_watched_folders(&write_watched_folders(&[])),
        Ok(Vec::new())
    );
    assert_eq!(
        read_exclude_folders(&write_exclude_folders(&[])),
        Ok(Vec::new())
    );
    let nevek = strings(&["frexcludefolders.txt", "watchedfolders.txt"]);
    assert_eq!(
        find_config_file(&nevek, "FRExcludeFolders.txt"),
        Some("frexcludefolders.txt")
    );
    assert_eq!(
        find_config_file(&nevek, "WatchedFolders.txt"),
        Some("watchedfolders.txt")
    );
}

/// A figyelt és kizárt lista valódi fájllal is a PicasaPy szerint működik:
/// korábbi tartalom után az üres lista írása kiüríti a fájlt, a hiányzó
/// szülőmappa létrejön, a CRLF sorvégű Windows-útvonal soronként
/// visszaolvasható.
#[test]
fn a_figyelt_es_kizart_lista_valodi_fajllal_is_uresre_irhato() -> Result<(), String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
    let gyoker = munkafa
        .join(".tmp")
        .join(format!("picarust-mappalista-fajl-{}", std::process::id()));
    if gyoker.exists() {
        std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    }
    let eredmeny = (|| -> Result<(), String> {
        for (nev, ures) in [
            ("WatchedFolders.txt", write_watched_folders(&[])),
            ("FRExcludeFolders.txt", write_exclude_folders(&[])),
        ] {
            let fajl = gyoker.join("a").join("b").join(nev);
            let szulo = fajl
                .parent()
                .ok_or_else(|| "nincs szülőmappa".to_string())?;
            std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
            assert!(szulo.is_dir(), "a hiányzó szülőmappa nem jött létre");
            std::fs::write(&fajl, b"x\r\n").map_err(|hiba| hiba.to_string())?;
            std::fs::write(&fajl, &ures).map_err(|hiba| hiba.to_string())?;
            let vissza = std::fs::read(&fajl).map_err(|hiba| hiba.to_string())?;
            assert!(vissza.is_empty(), "az üres lista nem ürítette ki a fájlt");
        }
        let fajl = gyoker.join("a").join("b").join("WatchedFolders.txt");
        std::fs::write(&fajl, b"C:\\Users\\felhasznalo\\Pictures\r\nD:\\Kepek\r\n")
            .map_err(|hiba| hiba.to_string())?;
        let vissza = std::fs::read(&fajl).map_err(|hiba| hiba.to_string())?;
        assert_eq!(
            read_watched_folders(&vissza),
            Ok(strings(&[r"C:\Users\felhasznalo\Pictures", r"D:\Kepek"]))
        );
        assert_eq!(
            read_exclude_folders(&vissza),
            Ok(strings(&[r"C:\Users\felhasznalo\Pictures", r"D:\Kepek"]))
        );
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&gyoker);
    eredmeny
}
