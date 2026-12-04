//! Az Időrend `+0x148` bemeneti sorrendjének és a `38.2.190 §2` előszűrésének tesztjei (#313).
//!
//! A mérce a `docs/specs/picasa-idorend-viselkedes.md` 22. sora, a
//! `docs/specs/picasa-idorend-bemutato-kutatas.md` `38.2.190` és `38.2.210 §4` szakasza,
//! valamint a `crates/pr-app/tests/idorend_bemenet_meres.py` által futtatott
//! PicasaPy `TimelineController._collections_to_qml` kimenete.

use std::path::PathBuf;

use crate::albumlista::{self, AlbumDefinicio, AlbumFotoAdat, AlbumMappaAdat, AlbumSor};
use crate::idorend::{IdorendForras, IdorendModell, KartyaTipus, Szupercsoportok};
use crate::idorend_bemenet::{
    albumlistabol, bemenet_osszeallit, kategoria_prioritas, mappafabol,
    rendezett_bemenet_modellekbol, IdorendAlbumBemenet, IdorendMappaBemenet,
};
use crate::idorend_tesztek::{azonositok, datum, pillanat, Eredmeny};
use crate::mappafa::{self, MappaBemenet, Sor as MappafaSor};
use crate::tipusok::{Foto, Mappa};

const MOST_NS: u128 = 100 * 86_400 * 1_000_000_000;

fn foto_adat(ut: &str, napja: u128, csillagos: bool, album_tokenek: &[&str]) -> AlbumFotoAdat {
    AlbumFotoAdat {
        ut: PathBuf::from(ut),
        modositva_ns: MOST_NS - napja * 86_400 * 1_000_000_000,
        felvetel_mp: None,
        kezi_datum_mp: None,
        csillagos,
        album_tokenek: album_tokenek.iter().map(|s| (*s).to_owned()).collect(),
        albumorder: None,
    }
}

/// A `crates/pr-app/tests/idorend_bemenet_meres.py` futtatásából mért PicasaPy-kimenet
/// (`timeline_controller.py` SHA-256: `32a0aa4ddacd9d79ebf0e39dc91010df428705f8bfa0f5f183e215a2c1d6397f`):
/// `folder:/keptar/Korai` -> `folder:` (`""`) -> `album:]album:ures_nev` (`"]album:ures_nev"`) ->
/// `folder:/keptar/Alpha` -> `album:]album:u1` (`"Alpha Album"`) ->
/// `album:]facealbum:anna` (`"Anna"`) -> `album:]updated` (`"Recently Updated"`) ->
/// `album:]album:root_nev` (`"root"`) -> `folder:/keptar/root` (`"root"`) ->
/// `folder:/keptar/Zeta` -> `album:]facealbum:zoli` (`"Zoli"`).
///
/// Az eredeti Picasa (`38.2.190 §2` és `38.2.210 §4`) ezzel szemben kiszűri az üres és `"root"`
/// nevű sorokat, és azonos dátumnál megtartja a `+0x148` sorrendet.
#[test]
fn mert_minta_azonos_datumu_mappa_album_arcalbum_es_virtualis_plusz_ures_es_root() -> Eredmeny {
    let korai = pillanat(2023, 1, 10, (8, 0, 0, 0))?;
    let kozos = pillanat(2024, 5, 15, (10, 0, 0, 0))?;

    let mappak = vec![
        IdorendMappaBemenet::uj("folder:/keptar/Zeta", "Zeta", Some(kozos), 1, None),
        IdorendMappaBemenet::uj("folder:/keptar/Alpha", "Alpha", Some(kozos), 1, None),
        IdorendMappaBemenet::uj("folder:/keptar/Korai", "Korai", Some(korai), 1, None),
        IdorendMappaBemenet::uj("folder:", "", Some(kozos), 1, None),
        IdorendMappaBemenet::uj("folder:/keptar/root", "root", Some(kozos), 1, None),
    ];
    let albumok = vec![
        IdorendAlbumBemenet::arc_album(
            "album:]facealbum:zoli",
            Some("Zoli".to_owned()),
            Some(kozos),
            2,
            None,
        ),
        IdorendAlbumBemenet::arc_album(
            "album:]facealbum:anna",
            Some("Anna".to_owned()),
            Some(kozos),
            3,
            None,
        ),
        IdorendAlbumBemenet::felhasznaloi(
            "album:]album:u1",
            Some("Alpha Album".to_owned()),
            Some(kozos),
            1,
            None,
        ),
        IdorendAlbumBemenet::virtualis(
            "album:]updated",
            Some("Recently Updated".to_owned()),
            Some(kozos),
            1,
            None,
        ),
        IdorendAlbumBemenet::felhasznaloi(
            "album:]album:ures_nev",
            Some(String::new()),
            Some(kozos),
            1,
            None,
        ),
        IdorendAlbumBemenet::felhasznaloi(
            "album:]album:root_nev",
            Some("root".to_owned()),
            Some(kozos),
            1,
            None,
        ),
        IdorendAlbumBemenet::felhasznaloi(
            "album:]album:ures_tag",
            Some("Empty Album".to_owned()),
            Some(kozos),
            0,
            None,
        ),
    ];

    let bemenet = bemenet_osszeallit(mappak, albumok);
    assert_eq!(
        bemenet,
        vec![
            IdorendForras::virtualis_album("album:]updated", "Recently Updated", Some(kozos), 1),
            IdorendForras::album("album:]album:u1", "Alpha Album", Some(kozos), 1),
            IdorendForras::album("album:]album:ures_tag", "Empty Album", Some(kozos), 0),
            IdorendForras::album("album:]facealbum:anna", "Anna", Some(kozos), 3),
            IdorendForras::album("album:]facealbum:zoli", "Zoli", Some(kozos), 2),
            IdorendForras::mappa("folder:/keptar/Alpha", "Alpha", Some(kozos), 1),
            IdorendForras::mappa("folder:/keptar/Korai", "Korai", Some(korai), 1),
            IdorendForras::mappa("folder:/keptar/Zeta", "Zeta", Some(kozos), 1),
        ]
    );

    let modell = IdorendModell::uj(1, bemenet, &Szupercsoportok::repository_bol([]))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        azonositok(&modell),
        [
            "folder:/keptar/Korai",
            "album:]updated",
            "album:]album:u1",
            "album:]facealbum:anna",
            "album:]facealbum:zoli",
            "folder:/keptar/Alpha",
            "folder:/keptar/Zeta",
        ]
    );
    assert_eq!(modell.kartyak()[1].tipus(), KartyaTipus::VirtualisAlbum);
    assert_eq!(modell.kartyak()[2].tipus(), KartyaTipus::Album);
    assert_eq!(modell.kartyak()[3].tipus(), KartyaTipus::Album);
    assert_eq!(modell.kartyak()[5].tipus(), KartyaTipus::Mappa);
    Ok(())
}

#[test]
fn mappafa_es_albumlista_modellekbol_allitja_elo_a_bemenetet() -> Eredmeny {
    let kozos = datum(2024, 6, 1)?;
    let gyoker = mappafa::build_hierarchy(
        &[
            MappaBemenet {
                path: "/keptar/Zebra".to_owned(),
                count: 2,
            },
            MappaBemenet {
                path: "/keptar/root".to_owned(),
                count: 3,
            },
            MappaBemenet {
                path: "/keptar/Alma".to_owned(),
                count: 4,
            },
        ],
        false,
        &[],
    );
    let kibontott = mappafa::expandable_paths(&gyoker);
    let mappasorok = mappafa::flatten(&gyoker, kibontott);

    let album_lista = albumlista::osszeallit(
        &[AlbumMappaAdat {
            albumok: vec![
                AlbumDefinicio::uj("]album:zebra", Some("Zebra Album")),
                AlbumDefinicio::uj("]album:nevtelen", None),
                AlbumDefinicio::uj("]album:root", Some("root")),
                AlbumDefinicio::uj("]facealbum:bela", Some("Bela")),
                AlbumDefinicio::uj("]album:alma", Some("Alma Album")),
            ],
            fotok: vec![
                foto_adat(
                    "/keptar/Alma/1.jpg",
                    1,
                    true,
                    &["]album:zebra", "]album:alma", "]facealbum:bela"],
                ),
                foto_adat(
                    "/keptar/Zebra/2.jpg",
                    20,
                    false,
                    &["]album:nevtelen", "]album:root"],
                ),
            ],
        }],
        MOST_NS,
    );

    let mappabemenet = mappafabol(&mappasorok, |_sor: &MappafaSor| (Some(kozos), None));
    let albumbemenet = albumlistabol(&album_lista, |_sor: &AlbumSor| (Some(kozos), None));
    let kozvetlen = rendezett_bemenet_modellekbol(
        &mappasorok,
        |_sor: &MappafaSor| (Some(kozos), None),
        &album_lista,
        |_sor: &AlbumSor| (Some(kozos), None),
    );
    let bemenet = bemenet_osszeallit(mappabemenet, albumbemenet);
    assert_eq!(bemenet, kozvetlen);
    let modell = IdorendModell::uj(1, bemenet, &Szupercsoportok::repository_bol([]))
        .map_err(|e| e.to_string())?;

    assert_eq!(
        azonositok(&modell),
        [
            "album:]updated",
            "album:]star",
            "album:]album:alma",
            "album:]album:zebra",
            "album:]facealbum:bela",
            "folder:/keptar/Alma",
            "folder:/keptar/Zebra",
        ]
    );
    Ok(())
}

#[test]
fn bejaro_mappabol_is_elokeszit_es_szuri_a_root_es_ures_nevet() -> Eredmeny {
    let kozos = datum(2024, 1, 15)?;
    let bejaro_mappak = [
        Mappa {
            ut: PathBuf::from("/keptar/root"),
            nev: "root".to_owned(),
            fotok: vec![Foto {
                ut: PathBuf::from("/keptar/root/a.jpg"),
                meret: 10,
                mtime_ns: 1,
            }],
        },
        Mappa {
            ut: PathBuf::from("/keptar/Root"),
            nev: "Root".to_owned(),
            fotok: vec![Foto {
                ut: PathBuf::from("/keptar/Root/b.jpg"),
                meret: 10,
                mtime_ns: 1,
            }],
        },
        Mappa {
            ut: PathBuf::from("/keptar/ures"),
            nev: String::new(),
            fotok: vec![Foto {
                ut: PathBuf::from("/keptar/ures/c.jpg"),
                meret: 10,
                mtime_ns: 1,
            }],
        },
    ];
    let mappak = bejaro_mappak
        .iter()
        .map(|m| IdorendMappaBemenet::mappabol(m, Some(kozos), None))
        .collect();
    let bemenet = bemenet_osszeallit(mappak, Vec::new());
    let modell = IdorendModell::uj(1, bemenet, &Szupercsoportok::repository_bol([]))
        .map_err(|e| e.to_string())?;
    assert_eq!(azonositok(&modell), ["folder:/keptar/Root"]);
    Ok(())
}

#[test]
fn kategoria_prioritasok_es_kategorianev_sorrendje_megfelel_a_picasanak() -> Eredmeny {
    assert_eq!(kategoria_prioritas("Labels"), 100);
    assert_eq!(kategoria_prioritas("labels"), 100);
    assert_eq!(kategoria_prioritas("People"), 95);
    assert_eq!(kategoria_prioritas("Projects (internal)"), 90);
    assert_eq!(kategoria_prioritas("Folders on Disk"), 20);
    assert_eq!(kategoria_prioritas("Web Albums"), 9);
    assert_eq!(kategoria_prioritas("Web Drive"), 8);
    assert_eq!(kategoria_prioritas("Exported Pictures"), 7);
    assert_eq!(kategoria_prioritas("Other Stuff"), 6);
    assert_eq!(kategoria_prioritas("Hidden Folders"), 1);
    assert_eq!(kategoria_prioritas("Csilla"), 0);

    let d = Some(datum(2024, 5, 1)?);
    let mappak = vec![
        IdorendMappaBemenet::uj("egyeni-z", "m1", d, 1, Some("Zeta".to_owned())),
        IdorendMappaBemenet::uj("egyeni-b", "m2", d, 1, Some("Beta".to_owned())),
        IdorendMappaBemenet::uj("egyeni-a", "m3", d, 1, Some("alpha".to_owned())),
        IdorendMappaBemenet::uj("rejtett", "r", d, 1, Some("Hidden Folders".to_owned())),
        IdorendMappaBemenet::uj("egyeb", "o", d, 1, Some("Other Stuff".to_owned())),
        IdorendMappaBemenet::uj("export", "e", d, 1, Some("Exported Pictures".to_owned())),
        IdorendMappaBemenet::uj("webdrive", "wd", d, 1, Some("Web Drive".to_owned())),
        IdorendMappaBemenet::uj("webalbum", "wa", d, 1, Some("Web Albums".to_owned())),
        IdorendMappaBemenet::uj("mappa", "f", d, 1, Some("Folders on Disk".to_owned())),
        IdorendMappaBemenet::uj("projekt", "p", d, 1, Some("Projects (internal)".to_owned())),
        IdorendMappaBemenet::uj("felulirt", "x", d, 1, Some("Egyedi".to_owned())).prioritassal(98),
    ];
    let albumok = vec![
        IdorendAlbumBemenet::arc_album("arc", Some("Anna".to_owned()), d, 1, None),
        IdorendAlbumBemenet::felhasznaloi("album", Some("Alb".to_owned()), d, 1, None),
        IdorendAlbumBemenet::virtualis("virt", Some("Virt".to_owned()), d, 1, None),
    ];

    let bemenet = bemenet_osszeallit(mappak, albumok);
    let modell = IdorendModell::uj(1, bemenet, &Szupercsoportok::repository_bol([]))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        azonositok(&modell),
        [
            "virt", "album", "felulirt", "arc", "projekt", "mappa", "webalbum", "webdrive",
            "export", "egyeb", "rejtett", "egyeni-a", "egyeni-b", "egyeni-z",
        ]
    );
    Ok(())
}

#[test]
fn azonos_kategorian_belul_a_besorolas_virtualis_felhasznaloi_arcalbum_sorrendet_ad() -> Eredmeny {
    let d = Some(datum(2025, 4, 25)?);
    let albumok = vec![
        IdorendAlbumBemenet::arc_album(
            "arc",
            Some("AAA".to_owned()),
            d,
            1,
            Some("Kozos".to_owned()),
        ),
        IdorendAlbumBemenet::felhasznaloi(
            "alb",
            Some("MMM".to_owned()),
            d,
            1,
            Some("Kozos".to_owned()),
        ),
        IdorendAlbumBemenet::virtualis(
            "virt",
            Some("ZZZ".to_owned()),
            d,
            1,
            Some("Kozos".to_owned()),
        ),
    ];
    let bemenet = bemenet_osszeallit(Vec::new(), albumok);
    let modell = IdorendModell::uj(1, bemenet, &Szupercsoportok::repository_bol([]))
        .map_err(|e| e.to_string())?;
    assert_eq!(azonositok(&modell), ["virt", "alb", "arc"]);

    // Két arcalbum között az ASCII-kisbetűs névsorrend dönt.
    let arcok = vec![
        IdorendAlbumBemenet::arc_album("zoli", Some("Zoli".to_owned()), d, 1, None),
        IdorendAlbumBemenet::arc_album("anna", Some("anna".to_owned()), d, 1, None),
        IdorendAlbumBemenet::arc_album("bela", Some("Bela".to_owned()), d, 1, None),
    ];
    let arc_bemenet = bemenet_osszeallit(Vec::new(), arcok);
    let arc_modell = IdorendModell::uj(1, arc_bemenet, &Szupercsoportok::repository_bol([]))
        .map_err(|e| e.to_string())?;
    assert_eq!(azonositok(&arc_modell), ["anna", "bela", "zoli"]);
    Ok(())
}

#[test]
fn a_mert_virtualis_sorok_es_a_0x004a76a0_evszam_elotagos_nevek_sorrendje() -> Eredmeny {
    // 38.2.190 §4: négy azonos dátumú virtuális sor (2025-04-25 18:31:22).
    let belyeg = pillanat(2025, 4, 25, (18, 31, 22, 0))?;
    let virtualisok = bemenet_osszeallit(
        Vec::new(),
        vec![
            IdorendAlbumBemenet::virtualis(
                "]screensaver",
                Some("Kepernyovedo".to_owned()),
                Some(belyeg),
                1,
                None,
            ),
            IdorendAlbumBemenet::virtualis(
                "]updated",
                Some("Legutobb frissitve".to_owned()),
                Some(belyeg),
                1,
                None,
            ),
            IdorendAlbumBemenet::virtualis(
                "]history:upload",
                Some("Feltoltve".to_owned()),
                Some(belyeg),
                1,
                None,
            ),
            IdorendAlbumBemenet::virtualis(
                "]history:email",
                Some("Elkuldve e-mailben".to_owned()),
                Some(belyeg),
                1,
                None,
            ),
        ],
    );
    let vmodell = IdorendModell::uj(1, virtualisok, &Szupercsoportok::repository_bol([]))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        azonositok(&vmodell),
        [
            "]history:email",
            "]history:upload",
            "]screensaver",
            "]updated",
        ]
    );

    // 38.2.210 §4 5. pont (QEMU 0x004a76a0): 1800..=2100 évszámmal kezdődő azonos számcsoportok
    // megtartják az eredeti sorrendet; eltérő számcsoport vagy nem évszám-előtag ASCII-rendeződik.
    let d = Some(datum(2024, 1, 1)?);
    let azonos_csoport = bemenet_osszeallit(
        vec![
            IdorendMappaBemenet::uj("b", "2014 B", d, 1, None),
            IdorendMappaBemenet::uj("a", "2014 A", d, 1, None),
            IdorendMappaBemenet::uj("cs", "2014-01-25 Csilla", d, 1, None),
            IdorendMappaBemenet::uj("an", "2014-01-25 Anna", d, 1, None),
        ],
        Vec::new(),
    );
    let amodell = IdorendModell::uj(1, azonos_csoport, &Szupercsoportok::repository_bol([]))
        .map_err(|e| e.to_string())?;
    assert_eq!(azonositok(&amodell), ["b", "a", "cs", "an"]);

    let eltero = bemenet_osszeallit(
        vec![
            IdorendMappaBemenet::uj("26", "2014-01-26", d, 1, None),
            IdorendMappaBemenet::uj("25", "2014-01-25", d, 1, None),
            IdorendMappaBemenet::uj("x2", "x 2014-01-25 B", d, 1, None),
            IdorendMappaBemenet::uj("x1", "x 2014-01-25 A", d, 1, None),
            IdorendMappaBemenet::uj("a2", "Album 2", d, 1, None),
            IdorendMappaBemenet::uj("a10", "Album 10", d, 1, None),
        ],
        Vec::new(),
    );
    let emodell = IdorendModell::uj(1, eltero, &Szupercsoportok::repository_bol([]))
        .map_err(|e| e.to_string())?;
    assert_eq!(azonositok(&emodell), ["25", "26", "a10", "a2", "x1", "x2"]);

    let hatar = bemenet_osszeallit(
        vec![
            IdorendMappaBemenet::uj("1799b", "1799 B", d, 1, None),
            IdorendMappaBemenet::uj("1799a", "1799 A", d, 1, None),
            IdorendMappaBemenet::uj("1800b", "1800 B", d, 1, None),
            IdorendMappaBemenet::uj("1800a", "1800 A", d, 1, None),
            IdorendMappaBemenet::uj("2100b", "2100 B", d, 1, None),
            IdorendMappaBemenet::uj("2100a", "2100 A", d, 1, None),
            IdorendMappaBemenet::uj("2101b", "2101 B", d, 1, None),
            IdorendMappaBemenet::uj("2101a", "2101 A", d, 1, None),
        ],
        Vec::new(),
    );
    let hmodell = IdorendModell::uj(1, hatar, &Szupercsoportok::repository_bol([]))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        azonositok(&hmodell),
        ["1799a", "1799b", "1800b", "1800a", "2100b", "2100a", "2101a", "2101b"]
    );
    Ok(())
}

#[test]
fn lecsukott_szupercsoport_es_ures_sorok_szurese_teljes_lancban() -> Eredmeny {
    let d = Some(datum(2024, 3, 1)?);
    let mappak = vec![
        IdorendMappaBemenet::uj(
            "rejtett",
            "Export",
            d,
            2,
            Some("golden-kit~export".to_owned()),
        ),
        IdorendMappaBemenet::uj(
            "kibontott",
            "Kibontott",
            d,
            2,
            Some("golden-kit3~export".to_owned()),
        ),
        IdorendMappaBemenet {
            gyoker: true,
            ..IdorendMappaBemenet::uj("gyoker-jelolt", "My Computer", d, 2, None)
        },
        IdorendMappaBemenet::uj("sima", "Sajatgep", d, 2, None),
    ];
    let albumok = vec![IdorendAlbumBemenet::felhasznaloi(
        "ures",
        Some("Ures album".to_owned()),
        d,
        0,
        None,
    )];

    let bemenet = bemenet_osszeallit(mappak, albumok);
    let modell = IdorendModell::uj(
        1,
        bemenet,
        &Szupercsoportok::repository_bol([("super:golden-kit3", "1")]),
    )
    .map_err(|e| e.to_string())?;

    assert_eq!(azonositok(&modell), ["sima", "kibontott"]);
    Ok(())
}
