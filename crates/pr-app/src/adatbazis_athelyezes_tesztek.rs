use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{AdatbazisAthelyezes, AthelyezesiHiba, CelEllenorzes};

struct MeresEset {
    nev: &'static str,
    ellenorzes: &'static str,
    hiba: &'static str,
    elojegyzett: bool,
    hiba_latszik: bool,
    kezdeti_gomb: bool,
    valasztas_utan: bool,
    gomb_utana: bool,
    visszavonas_latszik: bool,
    visszavonas_utan_torol: bool,
    visszavonas_utan_gomb: bool,
    bongeszes: bool,
    alapertelmezett_gomb: bool,
    bezaras: bool,
    alap_jelenlegi: bool,
}

// <picasapy-athelyezes-meres>
const MERES_ESETEK: &[MeresEset] = &[
    MeresEset {
        nev: "ures",
        ellenorzes: "nincs",
        hiba: "nincs",
        elojegyzett: false,
        hiba_latszik: false,
        kezdeti_gomb: false,
        valasztas_utan: false,
        gomb_utana: false,
        visszavonas_latszik: false,
        visszavonas_utan_torol: false,
        visszavonas_utan_gomb: false,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "alapertelmezett",
        ellenorzes: "forrason_belul",
        hiba: "forrason_belul",
        elojegyzett: false,
        hiba_latszik: true,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: true,
        visszavonas_latszik: false,
        visszavonas_utan_torol: false,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "uj_mappa",
        ellenorzes: "elfogadhato",
        hiba: "nincs",
        elojegyzett: true,
        hiba_latszik: false,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: false,
        visszavonas_latszik: true,
        visszavonas_utan_torol: true,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "ures_mappa",
        ellenorzes: "elfogadhato",
        hiba: "nincs",
        elojegyzett: true,
        hiba_latszik: false,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: false,
        visszavonas_latszik: true,
        visszavonas_utan_torol: true,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "fajl",
        ellenorzes: "nem_mappa",
        hiba: "nem_mappa",
        elojegyzett: false,
        hiba_latszik: true,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: true,
        visszavonas_latszik: false,
        visszavonas_utan_torol: false,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "nem_ures",
        ellenorzes: "nem_ures",
        hiba: "nem_ures",
        elojegyzett: false,
        hiba_latszik: true,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: true,
        visszavonas_latszik: false,
        visszavonas_utan_torol: false,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "forrason_belul",
        ellenorzes: "forrason_belul",
        hiba: "forrason_belul",
        elojegyzett: false,
        hiba_latszik: true,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: true,
        visszavonas_latszik: false,
        visszavonas_utan_torol: false,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "gyorsitotar_alatt",
        ellenorzes: "forrason_belul",
        hiba: "forrason_belul",
        elojegyzett: false,
        hiba_latszik: true,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: true,
        visszavonas_latszik: false,
        visszavonas_utan_torol: false,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "halozati",
        ellenorzes: "halozati",
        hiba: "halozati",
        elojegyzett: false,
        hiba_latszik: true,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: true,
        visszavonas_latszik: false,
        visszavonas_utan_torol: false,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "szokoz",
        ellenorzes: "elfogadhato",
        hiba: "nincs_hely",
        elojegyzett: false,
        hiba_latszik: true,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: true,
        visszavonas_latszik: false,
        visszavonas_utan_torol: false,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "file_url",
        ellenorzes: "elfogadhato",
        hiba: "nincs",
        elojegyzett: true,
        hiba_latszik: false,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: false,
        visszavonas_latszik: true,
        visszavonas_utan_torol: true,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "elojegyzes_csere",
        ellenorzes: "elfogadhato",
        hiba: "nincs",
        elojegyzett: true,
        hiba_latszik: false,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: false,
        visszavonas_latszik: true,
        visszavonas_utan_torol: true,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
    MeresEset {
        nev: "elojegyzes_hiba",
        ellenorzes: "forrason_belul",
        hiba: "forrason_belul",
        elojegyzett: true,
        hiba_latszik: true,
        kezdeti_gomb: false,
        valasztas_utan: true,
        gomb_utana: true,
        visszavonas_latszik: false,
        visszavonas_utan_torol: false,
        visszavonas_utan_gomb: true,
        bongeszes: true,
        alapertelmezett_gomb: true,
        bezaras: true,
        alap_jelenlegi: true,
    },
];
// </picasapy-athelyezes-meres>

fn ellenorzes(kod: &str) -> CelEllenorzes {
    assert!(
        matches!(
            kod,
            "elfogadhato"
                | "nincs"
                | "nincs_hely"
                | "forrason_belul"
                | "nem_mappa"
                | "nem_ures"
                | "halozati"
        ),
        "ismeretlen mért ellenőrzés: {kod}"
    );
    match kod {
        "elfogadhato" | "nincs" | "nincs_hely" => CelEllenorzes::Elfogadhato,
        "forrason_belul" => CelEllenorzes::ForrasonBelul,
        "nem_mappa" => CelEllenorzes::NemMappa,
        "nem_ures" => CelEllenorzes::NemUres,
        "halozati" => CelEllenorzes::Halozati,
        _ => CelEllenorzes::Elfogadhato,
    }
}

fn vart_hiba(kod: &str) -> Option<AthelyezesiHiba> {
    assert!(
        matches!(
            kod,
            "nincs" | "nincs_hely" | "forrason_belul" | "nem_mappa" | "nem_ures" | "halozati"
        ),
        "ismeretlen mért hiba: {kod}"
    );
    match kod {
        "nincs" => None,
        "nincs_hely" => Some(AthelyezesiHiba::NincsValasztottHely),
        "forrason_belul" => Some(AthelyezesiHiba::ForrasonBelul),
        "nem_mappa" => Some(AthelyezesiHiba::NemMappa),
        "nem_ures" => Some(AthelyezesiHiba::NemUres),
        "halozati" => Some(AthelyezesiHiba::Halozati),
        _ => None,
    }
}

fn celut(gyoker: &Path, nev: &str) -> Option<PathBuf> {
    assert!(
        matches!(
            nev,
            "ures"
                | "alapertelmezett"
                | "uj_mappa"
                | "ures_mappa"
                | "fajl"
                | "nem_ures"
                | "forrason_belul"
                | "gyorsitotar_alatt"
                | "halozati"
                | "file_url"
                | "szokoz"
                | "elojegyzes_csere"
                | "elojegyzes_hiba"
        ),
        "ismeretlen mért cél: {nev}"
    );
    match nev {
        "ures" => None,
        "alapertelmezett" => Some(gyoker.join("jelenlegi")),
        "uj_mappa" => Some(gyoker.join("uj-mappa")),
        "ures_mappa" => Some(gyoker.join("ures-mappa")),
        "fajl" => Some(gyoker.join("cel-fajl")),
        "nem_ures" => Some(gyoker.join("nem-ures")),
        "forrason_belul" => Some(gyoker.join("jelenlegi/beljebb")),
        "gyorsitotar_alatt" => Some(gyoker.join("cache/thumbs/beljebb")),
        "halozati" => Some(gyoker.join("halozati-cel")),
        "file_url" => Some(gyoker.join("url-mappa")),
        "szokoz" => Some(PathBuf::from("   ")),
        "elojegyzes_csere" => Some(gyoker.join("masodik-mappa")),
        "elojegyzes_hiba" => Some(gyoker.join("uj-mappa")),
        _ => None,
    }
}

#[test]
fn a_picasapy_futtatott_mereseivel_egyezik() {
    let gyoker = Path::new("/minta");
    let jelenlegi = gyoker.join("jelenlegi");
    let gyorsitotar = gyoker.join("cache/thumbs");

    for eset in MERES_ESETEK {
        let mut modell = AdatbazisAthelyezes::uj(jelenlegi.clone(), gyorsitotar.clone());
        assert_eq!(modell.alapertelmezett_hely(), jelenlegi);
        let kezdeti = modell.gombok();
        assert_eq!(
            kezdeti.bongeszes_engedelyezett, eset.bongeszes,
            "{}",
            eset.nev
        );
        assert_eq!(
            kezdeti.alapertelmezett_engedelyezett, eset.alapertelmezett_gomb,
            "{}",
            eset.nev
        );
        assert_eq!(kezdeti.bezaras_engedelyezett, eset.bezaras, "{}", eset.nev);
        assert!(
            !kezdeti.elojegyzes_visszavonasa_lathato,
            "{} kezdeti állapot",
            eset.nev
        );
        assert_eq!(
            kezdeti.athelyezes_engedelyezett, eset.kezdeti_gomb,
            "{}",
            eset.nev
        );

        if eset.nev == "alapertelmezett" {
            modell.alapertelmezett();
            assert!(eset.alap_jelenlegi, "{}", eset.nev);
            assert_eq!(modell.valasztott_hely(), Some(jelenlegi.as_path()));
        } else if eset.nev == "elojegyzes_csere" || eset.nev == "elojegyzes_hiba" {
            modell.helyet_valaszt(gyoker.join("uj-mappa"));
        } else if let Some(cel) = celut(gyoker, eset.nev) {
            modell.helyet_valaszt(cel);
        }

        assert_eq!(
            modell.gombok().athelyezes_engedelyezett,
            eset.valasztas_utan,
            "{}",
            eset.nev
        );
        let valasztas_utan = modell.gombok();
        assert_eq!(
            valasztas_utan.bongeszes_engedelyezett, eset.bongeszes,
            "{}",
            eset.nev
        );
        assert_eq!(
            valasztas_utan.alapertelmezett_engedelyezett, eset.alapertelmezett_gomb,
            "{}",
            eset.nev
        );
        assert_eq!(
            valasztas_utan.bezaras_engedelyezett, eset.bezaras,
            "{}",
            eset.nev
        );
        assert!(
            !valasztas_utan.elojegyzes_visszavonasa_lathato,
            "{} kiválasztás után",
            eset.nev
        );
        if eset.nev == "ures" {
            assert_eq!(vart_hiba(eset.hiba), None, "{}", eset.nev);
            assert!(modell.kovetkezo_inditasra().is_none());
            assert_eq!(modell.gombok().athelyezes_engedelyezett, eset.gomb_utana);
            continue;
        }

        let eredmeny = if eset.nev == "elojegyzes_csere" {
            assert_eq!(
                modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
                Ok(())
            );
            modell.helyet_valaszt(celut(gyoker, eset.nev).unwrap_or_default());
            modell.inditasra_elojegyez(ellenorzes(eset.ellenorzes))
        } else if eset.nev == "elojegyzes_hiba" {
            assert_eq!(
                modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
                Ok(())
            );
            modell.helyet_valaszt(jelenlegi.join("beljebb"));
            modell.inditasra_elojegyez(ellenorzes(eset.ellenorzes))
        } else {
            modell.inditasra_elojegyez(ellenorzes(eset.ellenorzes))
        };
        assert_eq!(eredmeny.err(), vart_hiba(eset.hiba), "{}", eset.nev);
        assert_eq!(modell.hiba(), vart_hiba(eset.hiba).as_ref(), "{}", eset.nev);
        let vart_cel = if eset.elojegyzett {
            celut(gyoker, eset.nev)
        } else {
            None
        };
        assert_eq!(
            modell.kovetkezo_inditasra().map(Path::to_path_buf),
            vart_cel,
            "{}",
            eset.nev
        );
        assert_eq!(modell.hiba().is_some(), eset.hiba_latszik, "{}", eset.nev);
        assert_eq!(
            modell.gombok().athelyezes_engedelyezett,
            eset.gomb_utana,
            "{}",
            eset.nev
        );
        assert_eq!(
            modell.gombok().elojegyzes_visszavonasa_lathato,
            eset.visszavonas_latszik,
            "{}",
            eset.nev
        );
        let muvelet_utan = modell.gombok();
        assert_eq!(
            muvelet_utan.bongeszes_engedelyezett, eset.bongeszes,
            "{}",
            eset.nev
        );
        assert_eq!(
            muvelet_utan.alapertelmezett_engedelyezett, eset.alapertelmezett_gomb,
            "{}",
            eset.nev
        );
        assert_eq!(
            muvelet_utan.bezaras_engedelyezett, eset.bezaras,
            "{}",
            eset.nev
        );
        if eset.visszavonas_latszik {
            modell.elojegyzes_visszavon();
            assert_eq!(
                modell.kovetkezo_inditasra().is_none(),
                eset.visszavonas_utan_torol,
                "{}",
                eset.nev
            );
            assert_eq!(
                modell.gombok().athelyezes_engedelyezett,
                eset.visszavonas_utan_gomb,
                "{}",
                eset.nev
            );
            assert!(
                !modell.gombok().elojegyzes_visszavonasa_lathato,
                "{} visszavonás után",
                eset.nev
            );
            assert_eq!(
                modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
                Ok(()),
                "{} újra előjegyezhető",
                eset.nev
            );
            assert_eq!(
                modell.kovetkezo_inditasra().map(Path::to_path_buf),
                vart_cel,
                "{} új előjegyzése",
                eset.nev
            );
        }
    }
}

#[test]
fn az_adatgyoker_es_cache_alatti_celt_maga_a_modell_utasi_el() -> Result<(), String> {
    static SORSZAM: AtomicU64 = AtomicU64::new(0);
    let ideiglenes = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(".tmp");
    fs::create_dir_all(&ideiglenes).map_err(|hiba| hiba.to_string())?;
    let gyoker = loop {
        let jelolt = ideiglenes.join(format!(
            "adatbazis-athelyezes-utak-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&jelolt) {
            Ok(()) => break jelolt,
            Err(hiba) if hiba.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(hiba) => return Err(hiba.to_string()),
        }
    };
    struct Takarito(PathBuf);
    impl Drop for Takarito {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _takarito = Takarito(gyoker.clone());

    let jelenlegi = gyoker.join("jelenlegi");
    let gyorsitotar = gyoker.join("cache/thumbs");
    fs::create_dir_all(&jelenlegi).map_err(|hiba| hiba.to_string())?;
    fs::create_dir_all(&gyorsitotar).map_err(|hiba| hiba.to_string())?;

    for cel in [
        jelenlegi.clone(),
        jelenlegi.join("beljebb"),
        jelenlegi.join("../jelenlegi/masik"),
        gyorsitotar.join("beljebb"),
    ] {
        let hibauzenet = format!("a cél útvonala: {cel:?}");
        let mut modell = AdatbazisAthelyezes::uj(jelenlegi.clone(), gyorsitotar.clone());
        modell.helyet_valaszt(cel);
        assert_eq!(
            modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
            Err(AthelyezesiHiba::ForrasonBelul),
            "a mért relocate_cel.py 56-62. sora szerint a cél és a feloldott forrás azonossága vagy alá rendeltsége tiltott; {hibauzenet}"
        );
        assert_eq!(modell.hiba(), Some(&AthelyezesiHiba::ForrasonBelul));
        assert!(modell.kovetkezo_inditasra().is_none());
    }

    let mut modell = AdatbazisAthelyezes::uj(jelenlegi.clone(), gyorsitotar);
    modell.helyet_valaszt(jelenlegi.join("beljebb"));
    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::NemMappa),
        Err(AthelyezesiHiba::ForrasonBelul),
        "a relocate_cel.py 56-64. sora a forráson belüli célt a fájltípus előtt utasítja el"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_symlink_es_parent_komponensek_a_feloldott_utvonalat_kovetik() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    static SORSZAM: AtomicU64 = AtomicU64::new(0);
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(".tmp")
        .join(format!(
            "adatbazis-athelyezes-symlink-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::Relaxed)
        ));
    let forras = gyoker.join("outside/current");
    struct Takarito(PathBuf);
    impl Drop for Takarito {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _takarito = Takarito(gyoker.clone());

    fs::create_dir_all(gyoker.join("outside/deep/inner")).map_err(|hiba| hiba.to_string())?;
    fs::create_dir_all(&forras).map_err(|hiba| hiba.to_string())?;
    symlink(gyoker.join("outside/deep/inner"), gyoker.join("alias"))
        .map_err(|hiba| hiba.to_string())?;

    let mut modell = AdatbazisAthelyezes::uj(forras, gyoker.join("cache/thumbs"));
    modell.helyet_valaszt(gyoker.join("alias/../../current/inside"));

    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Err(AthelyezesiHiba::ForrasonBelul),
        "a relocate_cel.py 56-62. sora a szimbolikus link feloldása utáni forráson belüli célt tiltja"
    );
    Ok(())
}

#[test]
fn az_ures_es_csak_szokozos_cel_nincs_valasztott_hely_hibat_ad() {
    let mut modell = AdatbazisAthelyezes::uj(
        PathBuf::from("/minta/jelenlegi"),
        PathBuf::from("/minta/cache/thumbs"),
    );

    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Err(AthelyezesiHiba::NincsValasztottHely),
        "a relocate_controller.py 83-88. sora az üres bemenetet elutasítja"
    );
    modell.helyet_valaszt(PathBuf::new());
    assert!(!modell.gombok().athelyezes_engedelyezett);
    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Err(AthelyezesiHiba::NincsValasztottHely)
    );

    modell.helyet_valaszt(PathBuf::from("   "));
    assert!(modell.gombok().athelyezes_engedelyezett);
    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Err(AthelyezesiHiba::NincsValasztottHely),
        "a mért formatting.to_local_path 97. sora a szóközöket levágja"
    );
    assert_eq!(modell.hiba(), Some(&AthelyezesiHiba::NincsValasztottHely));
    assert!(modell.kovetkezo_inditasra().is_none());
}

#[test]
fn a_modell_a_kovetkezo_inditas_celjat_tarolja_de_nem_ir_lemezre() -> Result<(), String> {
    static SORSZAM: AtomicU64 = AtomicU64::new(0);
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(".tmp")
        .join(format!(
            "adatbazis-athelyezes-teszt-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::Relaxed)
        ));
    fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    struct Takarito(PathBuf);
    impl Drop for Takarito {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _takarito = Takarito(gyoker.clone());
    let cel = gyoker.join("uj-hely");
    let mut modell = AdatbazisAthelyezes::uj(gyoker.join("jelenlegi"), gyoker.join("cache/thumbs"));
    modell.helyet_valaszt(cel.clone());
    assert!(modell.gombok().athelyezes_engedelyezett);

    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Ok(())
    );
    assert!(!modell.gombok().athelyezes_engedelyezett);
    assert_eq!(modell.kovetkezo_inditasra(), Some(cel.as_path()));
    assert!(!cel.exists(), "a modell nem hozza létre a célmappát");
    let bejegyzesek = fs::read_dir(&gyoker)
        .map_err(|hiba| hiba.to_string())?
        .count();
    assert_eq!(
        bejegyzesek, 0,
        "a modell nem ír beállításfájlt vagy más fájlt"
    );
    Ok(())
}

#[test]
fn ervenytelen_helyen_nem_engedelyez_elojegyzest() {
    let mut modell = AdatbazisAthelyezes::uj(
        PathBuf::from("/minta/jelenlegi"),
        PathBuf::from("/minta/cache/thumbs"),
    );
    modell.helyet_valaszt(PathBuf::from("/minta/jelenlegi/beljebb"));

    assert!(modell.gombok().athelyezes_engedelyezett);
    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Err(AthelyezesiHiba::ForrasonBelul)
    );
    assert!(modell.kovetkezo_inditasra().is_none());
    assert!(modell.gombok().athelyezes_engedelyezett);
    assert_eq!(modell.hiba(), Some(&AthelyezesiHiba::ForrasonBelul));

    modell.helyet_valaszt(PathBuf::from("/minta/uj-hely"));
    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Ok(())
    );
    assert_eq!(modell.hiba(), None);
}

#[test]
fn az_elojegyzes_visszavonasa_ujra_engedelyezi_a_gombot() {
    let cel = PathBuf::from("/minta/uj-hely");
    let mut modell = AdatbazisAthelyezes::uj(
        PathBuf::from("/minta/jelenlegi"),
        PathBuf::from("/minta/cache/thumbs"),
    );
    modell.helyet_valaszt(cel.clone());
    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Ok(())
    );
    assert!(!modell.gombok().athelyezes_engedelyezett);

    modell.elojegyzes_visszavon();

    assert!(modell.kovetkezo_inditasra().is_none());
    assert!(modell.gombok().athelyezes_engedelyezett);
    assert!(!modell.gombok().elojegyzes_visszavonasa_lathato);
    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Ok(()),
        "a visszavonás után újra előjegyezhető"
    );
}

#[test]
fn kozvetlen_ujrahivasnal_a_sikeres_uj_cel_felulirja_a_fuggo_elojegyzest() {
    let elso = PathBuf::from("/minta/elso-hely");
    let masodik = PathBuf::from("/minta/masodik-hely");
    let mut modell = AdatbazisAthelyezes::uj(
        PathBuf::from("/minta/jelenlegi"),
        PathBuf::from("/minta/cache/thumbs"),
    );
    modell.helyet_valaszt(elso.clone());
    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Ok(())
    );

    modell.helyet_valaszt(PathBuf::from("/minta/jelenlegi/beljebb"));
    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Err(AthelyezesiHiba::ForrasonBelul),
        "az új elutasított kérés a meglévő előjegyzést nem törli"
    );
    assert_eq!(modell.kovetkezo_inditasra(), Some(elso.as_path()));
    assert!(!modell.gombok().elojegyzes_visszavonasa_lathato);
    assert!(modell.gombok().athelyezes_engedelyezett);

    modell.helyet_valaszt(masodik.clone());
    assert_eq!(
        modell.inditasra_elojegyez(CelEllenorzes::Elfogadhato),
        Ok(()),
        "a RelocateController.startRelocate közvetlen hívása újraellenőrzi és felülírja a célt"
    );
    assert_eq!(modell.kovetkezo_inditasra(), Some(masodik.as_path()));
    assert_eq!(modell.hiba(), None);
    assert!(modell.gombok().elojegyzes_visszavonasa_lathato);
    assert!(!modell.gombok().athelyezes_engedelyezett);
}
