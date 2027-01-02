use std::path::PathBuf;

use super::meres;
use super::*;

#[test]
fn a_meres_a_picasapy_futtatott_allapotait_orzi() {
    assert_eq!(
        PicasaAtvetel::parbeszed_nyithato(NyitasiMod::Indulasi, false, 1),
        meres::STARTUP_WITH_INSTALLATION_VISIBLE,
        "PicasaPy {}",
        meres::PICASAPY_COMMIT
    );
    assert_eq!(
        PicasaAtvetel::parbeszed_nyithato(NyitasiMod::Indulasi, false, 0),
        meres::STARTUP_WITHOUT_INSTALLATION_VISIBLE
    );
    let ervenytelen = PicasaAtvetel::javaslat("/nincs-ilyen-picasa-mappa");
    let gombok = PicasaAtvetel::gombok(std::slice::from_ref(&ervenytelen));
    assert_eq!(
        gombok.adopt_engedelyezett,
        meres::ADOPT_ENABLED_WITH_INVALID_FOLDER
    );
    let atvett = PicasaAtvetel::adopt(std::slice::from_ref(&ervenytelen));
    assert_eq!(
        atvett.muvelet
            == Muvelet::FigyeltMappakatAtvesz(vec!["/nincs-ilyen-picasa-mappa".to_string()]),
        meres::ADOPT_FORWARDS_INVALID_FOLDER
    );
    assert_eq!(
        PicasaAtvetel::gombok(&[]).adopt_engedelyezett,
        meres::NO_PROPOSALS_ADOPT_ENABLED
    );
    assert_eq!(
        matches!(
            PicasaAtvetel::statusz(false, true, None, 0),
            FelderitesiStatusz::KeziTallozastJavasol
        ),
        meres::NO_PROPOSALS_SHOWS_MANUAL_HINT
    );

    let csak_albums = [PicasaTelepites {
        cimke: "CsakAlbums".to_string(),
        picasa2_mappa: None,
        picasa2_albums_mappa: Some("/picasa/CsakAlbums".to_string()),
        watched_folders_fajl: None,
    }];
    assert_eq!(
        PicasaAtvetel::elso_picasa2_adatmappa(&csak_albums).is_none(),
        meres::ONLY_ALBUMS_DETECTED_EMPTY
    );

    let telepitesek = [
        csak_albums[0].clone(),
        PicasaTelepites {
            cimke: "Picasa2".to_string(),
            picasa2_mappa: Some("/picasa/Picasa2".to_string()),
            picasa2_albums_mappa: None,
            watched_folders_fajl: None,
        },
    ];
    let eszlelt = PicasaAtvetel::elso_picasa2_adatmappa(&telepitesek);
    assert_eq!(eszlelt.as_deref(), Some("/picasa/Picasa2"));
    assert_eq!(eszlelt.is_some(), meres::DETECTED_FOLDER_IS_FIRST_PICASA2);
    let elotoltott = PicasaAtvetel::adatmappa_mezo("", eszlelt.as_deref());
    assert_eq!(elotoltott, "/picasa/Picasa2");
    assert_eq!(
        !elotoltott.is_empty(),
        meres::DATA_DIALOG_PREFILLS_DETECTED_FOLDER
    );

    assert_eq!(
        PicasaAtvetel::import_engedelyezett(false),
        meres::IMPORT_ENABLED_WITH_EMPTY_SOURCE
    );
    let ures = PicasaAtvetel::import_inditasa(false, "");
    assert_eq!(muvelet_azonosito(&ures.muvelet), meres::EMPTY_SOURCE_ACTION);
    assert_eq!(
        PicasaAtvetel::import_engedelyezett(false),
        meres::IMPORT_ENABLED_WITH_INVALID_SOURCE
    );
    let hibas = PicasaAtvetel::import_inditasa(false, "/hibas/Picasa2");
    assert_eq!(
        muvelet_azonosito(&hibas.muvelet),
        meres::INVALID_SOURCE_ACTION
    );
    assert_eq!(
        !PicasaAtvetel::import_engedelyezett(true),
        meres::IMPORT_DISABLED_WHILE_RUNNING
    );
}
#[test]
fn a_meres_fedezi_az_indulasi_kaput_es_az_adatimport_parbeszedet() {
    assert_eq!(INDULASI_AJANLAT_KULCSA, meres::STARTUP_OFFER_KEY);
    assert_eq!(ADAT_TALLOZAS_CIM, meres::FOLDER_DIALOG_TITLE);
    for &(nyers, vart) in meres::STARTUP_OFFER_PARSE_CASES {
        let bemenet = if nyers == "None" { None } else { Some(nyers) };
        assert_eq!(
            PicasaAtvetel::indulasi_ajanlat_megvolt_ertek(bemenet),
            vart,
            "ertek: {nyers}"
        );
    }

    let elso = PicasaAtvetel::indulasi_kereses_inditasa(false);
    assert!(elso.keres_indul);
    assert_eq!(
        elso.tarolando_jelzo,
        Some(meres::STARTUP_KEY_SET_AFTER_FIRST)
    );
    assert_eq!(
        elso.tarolando_jelzo,
        Some(meres::STARTUP_DONE_EVEN_WITHOUT_MATCH)
    );
    let masodik = PicasaAtvetel::indulasi_kereses_inditasa(true);
    assert_eq!(masodik.keres_indul, meres::SECOND_STARTUP_RUNS);
    assert_eq!(masodik.tarolando_jelzo, None);

    assert_eq!(
        PicasaAtvetel::parbeszed_nyithato(NyitasiMod::Indulasi, false, 1),
        meres::STARTUP_WITH_INSTALLATION_VISIBLE
    );
    assert_eq!(
        PicasaAtvetel::parbeszed_nyithato(NyitasiMod::Indulasi, false, 0),
        meres::STARTUP_WITHOUT_INSTALLATION_VISIBLE
    );
    assert_eq!(
        PicasaAtvetel::keresesi_hiba_szovege(KeresesiMod::Indulasi, "OSError", "teszt hiba")
            .unwrap_or_default(),
        meres::STARTUP_ERROR_TEXT
    );
    assert_eq!(
        matches!(
            PicasaAtvetel::statusz_muvelettel(
                KeresesiMod::Indulasi,
                false,
                false,
                Some(("OSError", "teszt hiba")),
                0,
            ),
            FelderitesiStatusz::Hiba(_)
        ),
        meres::STARTUP_ERROR_VISIBLE
    );
    assert_eq!(
        PicasaAtvetel::keresesi_hiba_szovege(KeresesiMod::Interaktiv, "OSError", "teszt hiba")
            .as_deref(),
        Some(meres::INTERACTIVE_ERROR_TEXT)
    );
    assert_eq!(
        !matches!(
            PicasaAtvetel::statusz(false, true, Some(""), 0),
            FelderitesiStatusz::Hiba(_) | FelderitesiStatusz::Ures
        ),
        meres::EMPTY_ERROR_STATUS_NOT_EMPTY
    );

    let dedup = javaslatok_osszeallitasa(&[
        vec!["/fotok".to_string(), "/hianyzik".to_string()],
        vec!["/fotok".to_string()],
    ]);
    assert_eq!(dedup.len(), meres::DEDUP_COUNT);
    let mut masodik_ki = dedup.clone();
    masodik_ki[1].kijelolve = false;
    let reszleges = PicasaAtvetel::adopt(&masodik_ki);
    assert_eq!(
        reszleges.muvelet == Muvelet::FigyeltMappakatAtvesz(vec!["/fotok".to_string()]),
        meres::PARTIAL_ADOPT_ONLY_VALID
    );
    assert_eq!(reszleges.dialogus_lezarul, meres::PARTIAL_ADOPT_CLOSES);

    let ures_szures = PicasaAtvetel::adopt(&[
        PicasaAtvetel::javaslat(""),
        PicasaAtvetel::javaslat("/fotok"),
    ]);
    assert_eq!(
        ures_szures.muvelet == Muvelet::FigyeltMappakatAtvesz(vec!["/fotok".to_string()]),
        meres::ADOPT_SKIPS_EMPTY
    );
    let halaszt = PicasaAtvetel::halasztas();
    assert_eq!(halaszt.dialogus_lezarul, meres::NOT_NOW_CLOSES);
    assert_eq!(
        halaszt.muvelet == Muvelet::Nincs,
        meres::NOT_NOW_ADOPTED_NONE
    );
    // URL es Browse / Close / OK / statuszok
    assert_eq!(
        PicasaAtvetel::tallozott_url_helyi_utja("file:///picasa/Picasa2", false)
            == "/picasa/Picasa2",
        meres::URL_LOCAL_FROM_FILE_MATCHES
    );
    assert_eq!(
        PicasaAtvetel::tallozott_url_helyi_utja("file:///picasa/Picasa2%20Adat", false),
        meres::URL_LOCAL_PERCENT
    );
    assert_eq!(
        PicasaAtvetel::tallozott_url_helyi_utja("https://example.com/Picasa2", false),
        meres::URL_NON_FILE
    );

    let mut adat = AdatImportAllapot::uj();
    adat.megnyitas(Some("/picasa/Picasa2"));
    assert_eq!(
        adat.statusz().cimsor_szovege(),
        "Válasszon ki kézzel egy Picasa2-mappát, vagy hagyja üresen a mezőt az automatikusan felismert telepítések használatához."
    );
    assert_ne!(adat.statusz().cimsor_szovege(), meres::IDLE_HEADLINE);
    assert_eq!(
        adat.gombok().tallozas_engedelyezett,
        meres::BROWSE_IDLE_ENABLED
    );
    assert_eq!(
        adat.gombok().bezaras_engedelyezett,
        meres::CLOSE_IDLE_ENABLED
    );
    assert_eq!(adat.gombok().bezaras_felirat, meres::CLOSE_IDLE_TEXT);

    let tallozas_valasz = adat.tallozott_mappa_beallitva("file:///picasa/KezzelValasztott", false);
    assert_eq!(
        adat.forras_mezo == "/picasa/KezzelValasztott",
        meres::BROWSE_UPDATED_FIELD
    );
    assert_eq!(
        !tallozas_valasz.dialogus_lezarul,
        meres::BROWSE_KEEPS_DIALOG_OPEN
    );

    adat.futas_beallit(true);
    assert_eq!(
        adat.statusz().cimsor_szovege(),
        "Nevek, kulcsszavak és helyek átvétele a Picasából…"
    );
    assert_ne!(adat.statusz().cimsor_szovege(), meres::RUNNING_HEADLINE);
    assert_eq!(
        adat.gombok().tallozas_engedelyezett,
        meres::BROWSE_RUNNING_ENABLED
    );
    assert_eq!(
        adat.gombok().bezaras_engedelyezett,
        meres::CLOSE_RUNNING_ENABLED
    );
    assert_eq!(adat.gombok().bezaras_felirat, meres::CLOSE_RUNNING_TEXT);
    adat.futas_beallit(false);

    adat.sikeres_befejezes(AdatImportEredmeny {
        mappak: 2,
        kulcsszo: 3,
        hely: 1,
        arc: 4,
        kihagyott: 5,
        videodatum: 0,
        videodatum_hiba: 0,
    });
    assert_eq!(adat.statusz().cimsor_szovege(), "Kész.");
    assert_ne!(adat.statusz().cimsor_szovege(), meres::FINISHED_HEADLINE);
    assert_eq!(adat.eredmeny_latszik(), meres::FINISHED_RESULT_VISIBLE);
    assert_eq!(
        adat.eredmeny_szoveg(),
        "2 mappa frissült: 3 kulcsszó, 1 hely, 4 név."
    );
    assert_ne!(adat.eredmeny_szoveg(), meres::FINISHED_RESULT_TEXT);

    adat.nincs_telepites();
    assert_eq!(adat.nincs_talalat, meres::NOTHING_FOUND_FLAG);
    assert_eq!(
        adat.statusz().cimsor_szovege(),
        "Nem találtunk Picasa-adatokat ezen a gépen."
    );
    assert_ne!(
        adat.statusz().cimsor_szovege(),
        meres::NOTHING_FOUND_HEADLINE
    );

    adat.hibaval_leallt(HIBA_KOD_KEZI_FORRAS_KELL);
    assert_eq!(
        adat.utolso_hiba,
        "Először válassza ki a Picasa2-adatmappát."
    );
    assert_ne!(adat.utolso_hiba, meres::ERR_MANUAL_SOURCE);
    assert_eq!(
        adat.statusz().cimsor_szovege(),
        "Az átvétel nem fejeződött be: Először válassza ki a Picasa2-adatmappát."
    );
    assert_ne!(
        adat.statusz().cimsor_szovege(),
        meres::ERR_MANUAL_SOURCE_HEADLINE
    );

    adat.hibaval_leallt(HIBA_KOD_KEZI_LEKEPEZES_KELL);
    assert_eq!(
        adat.utolso_hiba,
        "Adja meg a meghajtó-leképezés mindkét útvonalát."
    );
    assert_ne!(adat.utolso_hiba, meres::ERR_MANUAL_MAPPING);
    assert_eq!(
        adat.statusz().cimsor_szovege(),
        "Az átvétel nem fejeződött be: Adja meg a meghajtó-leképezés mindkét útvonalát."
    );
    assert_ne!(
        adat.statusz().cimsor_szovege(),
        meres::ERR_MANUAL_MAPPING_HEADLINE
    );

    adat.hibaval_leallt("db3 hiba");
    assert_eq!(adat.utolso_hiba, meres::ERR_RUNTIME_TEXT);
    assert_eq!(
        adat.statusz().cimsor_szovege(),
        "Az átvétel nem fejeződött be: db3 hiba"
    );
    assert_ne!(adat.statusz().cimsor_szovege(), meres::ERR_RUNTIME_HEADLINE);

    let bezaras = AdatImportAllapot::uj().bezaras_valasz();
    assert_eq!(bezaras.dialogus_lezarul, meres::CLOSE_OK_CLOSES);
}

#[test]
fn az_adatimport_inditasa_a_futasi_allapotba_lep() {
    let mut adat = AdatImportAllapot::uj();
    adat.megnyitas(Some("/picasa/Picasa2"));

    let valasz = adat.import_inditas_elokeszites();

    assert_eq!(
        valasz.muvelet,
        Muvelet::KeziAdatAtvetel("/picasa/Picasa2".to_string())
    );
    assert!(adat.futasban);
    assert_eq!(adat.statusz(), AdatImportStatusz::Futasban);
    assert_eq!(adat.gombok().bezaras_felirat, "Close");
}

fn muvelet_azonosito(muvelet: &Muvelet) -> &'static str {
    match muvelet {
        Muvelet::AutomatikusAdatAtvetel => "auto",
        Muvelet::KeziAdatAtvetel(_) => "manual",
        Muvelet::Nincs
        | Muvelet::KeziMappavalasztas
        | Muvelet::FigyeltMappakatAtvesz(_)
        | Muvelet::FigyeltMappaHozzaadas(_) => "egyeb",
    }
}

#[test]
fn indulaskor_csak_elso_keresessel_es_talalt_telepitesnel_jelenik_meg() {
    assert!(!PicasaAtvetel::parbeszed_nyithato(
        NyitasiMod::Indulasi,
        true,
        1
    ));
    assert!(PicasaAtvetel::parbeszed_nyithato(
        NyitasiMod::Indulasi,
        false,
        1
    ));
    assert!(!PicasaAtvetel::parbeszed_nyithato(
        NyitasiMod::Indulasi,
        false,
        0
    ));
    assert!(PicasaAtvetel::parbeszed_nyithato(
        NyitasiMod::KeziVagyMigracios,
        true,
        0
    ));
}

#[test]
fn az_atvetel_nem_hozza_letre_a_nem_letezo_javasolt_mappat() {
    let utvonal = format!(".tmp/picasa-atvetel-nincs-ilyen-{}", std::process::id());
    let mappa = PathBuf::from(&utvonal);
    assert_eq!(
        mappa.exists(),
        meres::INVALID_FOLDER_EXISTS,
        "a mért próbaútvonal állapota eltér"
    );

    let valasz = PicasaAtvetel::adopt(&[PicasaAtvetel::javaslat(&utvonal)]);

    assert_eq!(
        valasz.muvelet,
        Muvelet::FigyeltMappakatAtvesz(vec![utvonal])
    );
    assert_eq!(
        mappa.exists(),
        meres::INVALID_FOLDER_EXISTS,
        "az ajánlat elfogadása ne hozzon létre mappát"
    );
}

#[test]
fn a_keresesi_statusz_sorrendje_a_parbeszedet_tukrozi() {
    assert_eq!(
        PicasaAtvetel::statusz(true, false, None, 2),
        FelderitesiStatusz::Kereses
    );
    assert_eq!(
        PicasaAtvetel::statusz(false, false, None, 0),
        FelderitesiStatusz::Ures
    );
    assert_eq!(
        PicasaAtvetel::statusz(true, true, None, 0),
        FelderitesiStatusz::Kereses
    );
    assert_eq!(
        PicasaAtvetel::statusz(false, true, None, 1),
        FelderitesiStatusz::JavasoltMappak
    );
    assert_eq!(
        PicasaAtvetel::statusz(false, true, None, 0),
        FelderitesiStatusz::KeziTallozastJavasol
    );
    assert_eq!(
        PicasaAtvetel::statusz(true, true, Some("OSError: hiba"), 0),
        FelderitesiStatusz::Hiba("OSError: hiba".to_string())
    );
    assert_eq!(
        PicasaAtvetel::statusz(false, true, Some("OSError: hiba"), 2),
        FelderitesiStatusz::Hiba("OSError: hiba".to_string())
    );
    assert_eq!(
        PicasaAtvetel::statusz_muvelettel(
            KeresesiMod::Indulasi,
            false,
            true,
            Some(("OSError", "hiba")),
            1,
        ),
        FelderitesiStatusz::JavasoltMappak
    );
    assert_eq!(
        PicasaAtvetel::statusz_muvelettel(
            KeresesiMod::Interaktiv,
            false,
            true,
            Some(("OSError", "hiba")),
            1,
        ),
        FelderitesiStatusz::Hiba("The search failed: OSError: hiba".to_string())
    );
}

#[test]
fn ures_javaslatnal_csak_az_adopt_gomb_letiltott() {
    let gombok = PicasaAtvetel::gombok(&[]);
    assert!(gombok.kezi_tallozas_engedelyezett);
    assert!(gombok.halasztas_engedelyezett);
    assert!(!gombok.adopt_engedelyezett);
}

#[test]
fn nem_letezo_javaslatnal_is_engedelyezett_es_tovabbadja_az_adoptot() {
    let utvonal = "/fiktiv/nincs-ilyen-picasa-mappa";
    let jelolt = PicasaAtvetel::javaslat(utvonal);
    assert!(jelolt.kijelolve);
    assert!(PicasaAtvetel::gombok(std::slice::from_ref(&jelolt)).adopt_engedelyezett);
    let eredmeny = PicasaAtvetel::adopt(&[jelolt]);
    assert_eq!(
        eredmeny,
        Valasz {
            muvelet: Muvelet::FigyeltMappakatAtvesz(vec![utvonal.to_string()]),
            dialogus_lezarul: true,
        }
    );
}

#[test]
fn ures_kijelolesnel_az_adopt_gomb_zar_de_nem_vesz_at_semmit() {
    let mappak = [
        PicasaAtvetel::javaslat("/mintak/fotok"),
        PicasaAtvetel::javaslat("/mintak/videok"),
    ];
    assert!(PicasaAtvetel::gombok(&mappak).adopt_engedelyezett);
    let eredmeny = PicasaAtvetel::adopt(&mappak.map(|mut mappa| {
        mappa.kijelolve = false;
        mappa
    }));
    assert_eq!(eredmeny.muvelet, Muvelet::Nincs);
    assert!(eredmeny.dialogus_lezarul);
    assert_eq!(
        PicasaAtvetel::adopt(&[]),
        Valasz {
            muvelet: Muvelet::Nincs,
            dialogus_lezarul: true,
        }
    );
}

#[test]
fn halasztas_es_kezzel_tallozas_viselkedese() {
    assert_eq!(
        PicasaAtvetel::halasztas(),
        Valasz {
            muvelet: Muvelet::Nincs,
            dialogus_lezarul: true,
        }
    );
    assert_eq!(
        PicasaAtvetel::kezi_tallozas(),
        Valasz {
            muvelet: Muvelet::KeziMappavalasztas,
            dialogus_lezarul: false,
        }
    );
    assert_eq!(
        PicasaAtvetel::kezi_mappa_kivalasztva("file:///kepek"),
        Valasz {
            muvelet: Muvelet::FigyeltMappaHozzaadas("file:///kepek".to_string()),
            dialogus_lezarul: true,
        }
    );
}

#[test]
fn az_elso_picasa2_adatmappat_valasztja_nem_a_picasa2albums_mappat() {
    assert_eq!(PicasaAtvetel::elso_picasa2_adatmappa(&[]), None);
    let csak_none = [PicasaTelepites {
        cimke: "ures".to_string(),
        picasa2_mappa: None,
        picasa2_albums_mappa: Some("/picasa/Picasa2Albums".to_string()),
        watched_folders_fajl: None,
    }];
    assert_eq!(PicasaAtvetel::elso_picasa2_adatmappa(&csak_none), None);

    let telepitesek = [
        csak_none[0].clone(),
        PicasaTelepites {
            cimke: "elso".to_string(),
            picasa2_mappa: Some("/picasa/elso/Picasa2".to_string()),
            ..Default::default()
        },
        PicasaTelepites {
            cimke: "masodik".to_string(),
            picasa2_mappa: Some("/picasa/masodik/Picasa2".to_string()),
            ..Default::default()
        },
    ];
    assert_eq!(
        PicasaAtvetel::elso_picasa2_adatmappa(&telepitesek),
        Some("/picasa/elso/Picasa2".to_string())
    );
}

#[test]
fn ures_mezot_kitolt_de_a_mar_irt_mezot_megtartja() {
    assert_eq!(
        PicasaAtvetel::adatmappa_mezo("  ", Some("/picasa/Picasa2")),
        "/picasa/Picasa2"
    );
    assert_eq!(
        PicasaAtvetel::adatmappa_mezo(" /sajat/Picasa2 ", Some("/picasa/Picasa2")),
        " /sajat/Picasa2 "
    );
    assert_eq!(PicasaAtvetel::adatmappa_mezo("", None), "");
}

#[test]
fn az_import_gomb_csak_futas_kozben_letiltott_es_a_mezo_szerint_valaszt() {
    assert!(PicasaAtvetel::import_engedelyezett(false));
    assert!(!PicasaAtvetel::import_engedelyezett(true));
    assert_eq!(
        PicasaAtvetel::import_inditasa(false, "  "),
        Valasz {
            muvelet: Muvelet::AutomatikusAdatAtvetel,
            dialogus_lezarul: false,
        }
    );
    assert_eq!(
        PicasaAtvetel::import_inditasa(false, "  /hibas/Picasa2  "),
        Valasz {
            muvelet: Muvelet::KeziAdatAtvetel("/hibas/Picasa2".to_string()),
            dialogus_lezarul: false,
        }
    );
    assert_eq!(
        PicasaAtvetel::import_inditasa(true, "/picasa/Picasa2"),
        Valasz {
            muvelet: Muvelet::Nincs,
            dialogus_lezarul: false,
        }
    );
}

#[test]
fn kezi_import_bemenet_es_adat_parbeszed_gombok_es_url() {
    assert_eq!(
        PicasaAtvetel::kezi_import_ellenorzes("  ", "Z:\\", "/"),
        Err(HIBA_KOD_KEZI_FORRAS_KELL)
    );
    assert_eq!(
        PicasaAtvetel::kezi_import_ellenorzes("/picasa/Picasa2", "Z:\\", ""),
        Err(HIBA_KOD_KEZI_LEKEPEZES_KELL)
    );
    assert_eq!(
        PicasaAtvetel::kezi_import_ellenorzes("/picasa/Picasa2", "", "/mnt"),
        Err(HIBA_KOD_KEZI_LEKEPEZES_KELL)
    );
    assert_eq!(
        PicasaAtvetel::kezi_import_ellenorzes(" /picasa/Picasa2 ", " Z:\\ ", " / "),
        Ok(KeziImportBemenet {
            db3_mappa: "/picasa/Picasa2".to_string(),
            egyedi_lekepezes: Some(("Z:\\".to_string(), "/".to_string())),
        })
    );
    assert_eq!(
        PicasaAtvetel::kezi_import_ellenorzes("/picasa/Picasa2", "", ""),
        Ok(KeziImportBemenet {
            db3_mappa: "/picasa/Picasa2".to_string(),
            egyedi_lekepezes: None,
        })
    );

    assert_eq!(
        PicasaAtvetel::tallozott_url_helyi_utja("file:///C:/Picasa2", true),
        "C:/Picasa2"
    );
    assert_eq!(
        PicasaAtvetel::adat_tallozas(),
        Valasz {
            muvelet: Muvelet::KeziMappavalasztas,
            dialogus_lezarul: false,
        }
    );
    let (mezo, valasz) = PicasaAtvetel::adat_mappa_kivalasztva("file:///tmp/Picasa2", false);
    assert_eq!(mezo, "/tmp/Picasa2");
    assert_eq!(
        valasz,
        Valasz {
            muvelet: Muvelet::Nincs,
            dialogus_lezarul: false,
        }
    );
    assert_eq!(
        PicasaAtvetel::adat_bezaras(true),
        Valasz {
            muvelet: Muvelet::Nincs,
            dialogus_lezarul: false,
        }
    );
    assert_eq!(
        PicasaAtvetel::adat_bezaras(false),
        Valasz {
            muvelet: Muvelet::Nincs,
            dialogus_lezarul: true,
        }
    );
    let fut_gombok = PicasaAtvetel::adat_gombok(true);
    assert!(fut_gombok.tallozas_engedelyezett);
    assert!(!fut_gombok.import_engedelyezett);
    assert!(!fut_gombok.bezaras_engedelyezett);
    assert_eq!(fut_gombok.bezaras_felirat, "Close");
}

#[test]
fn ures_hibaszovegnel_a_statusz_tovabblep_a_keresesi_agra() {
    // PicasaImportDialog.qml:98 (discoveryError.length > 0)
    assert_eq!(
        PicasaAtvetel::statusz(false, true, Some(""), 0),
        FelderitesiStatusz::KeziTallozastJavasol
    );
    assert_eq!(
        PicasaAtvetel::statusz(true, false, Some(""), 0),
        FelderitesiStatusz::Kereses
    );
    assert_eq!(
        PicasaAtvetel::statusz(false, true, Some(""), 2),
        FelderitesiStatusz::JavasoltMappak
    );
    assert_eq!(
        PicasaAtvetel::statusz(false, false, Some(""), 0),
        FelderitesiStatusz::Ures
    );
    assert_eq!(
        PicasaAtvetel::statusz(false, true, Some("hiba"), 2),
        FelderitesiStatusz::Hiba("hiba".to_string())
    );
}

#[test]
fn az_adopt_kihagyja_az_ures_utvonalat_es_szuri_a_vegyes_kijelolest() {
    // discovery_controller.py:160-163 (if text:) es PicasaImportDialog.qml:174-181
    let csak_ures = [PicasaAtvetel::javaslat("")];
    assert_eq!(
        PicasaAtvetel::adopt(&csak_ures),
        Valasz {
            muvelet: Muvelet::Nincs,
            dialogus_lezarul: true,
        }
    );
    let mut masodik = PicasaAtvetel::javaslat("/mintak/kihagyott");
    masodik.kijelolve = false;
    let vegyes = [
        PicasaAtvetel::javaslat(""),
        PicasaAtvetel::javaslat("/mintak/elso"),
        masodik,
        PicasaAtvetel::javaslat("/mintak/harmadik"),
    ];
    assert_eq!(
        PicasaAtvetel::adopt(&vegyes),
        Valasz {
            muvelet: Muvelet::FigyeltMappakatAtvesz(vec![
                "/mintak/elso".to_string(),
                "/mintak/harmadik".to_string(),
            ]),
            dialogus_lezarul: true,
        }
    );
}

#[test]
fn windowson_az_alapertelmezett_atiro_valtozatlanul_atenged_6656() {
    let atiro = alapertelmezett_atiro(true);
    assert_eq!(
        atiro.remap(r"C:\Users\felhasznalo\Pictures\kep.jpg"),
        Some(r"C:\Users\felhasznalo\Pictures\kep.jpg".to_string())
    );
    assert_eq!(
        atiro.remap("D:/Fotok/2009"),
        Some(r"D:\Fotok\2009".to_string())
    );
}

#[test]
fn mas_rendszeren_az_alapertelmezett_atiro_csak_a_wine_meghajtot_forditja_6656() {
    let atiro = alapertelmezett_atiro(false);
    assert_eq!(atiro.remap(r"C:\Users\felhasznalo\Pictures\kep.jpg"), None);
    assert_eq!(
        atiro.remap(r"Z:\mnt\kepek\kep.jpg"),
        Some("/mnt/kepek/kep.jpg".to_string())
    );
}

/// 6656: a kézi import félig kitöltött leképezés mezői hibát adnak, az üresen hagyottak
/// egyedi leképezés nélkül mennek, és a platform alapértelmezett leképezése marad érvényben.
#[test]
fn a_kezi_import_felig_kitoltott_atiro_mezokkel_hibat_ad_6656() {
    for (meghajto, helyi) in [(r"D:\Fotok", ""), ("", "/mnt/fotok"), ("  ", "/mnt")] {
        assert_eq!(
            PicasaAtvetel::kezi_import_ellenorzes("/picasa/Picasa2", meghajto, helyi),
            Err(HIBA_KOD_KEZI_LEKEPEZES_KELL),
            "{meghajto:?} és {helyi:?}"
        );
    }
    assert_eq!(
        PicasaAtvetel::kezi_import_ellenorzes("/picasa/Picasa2", "", ""),
        Ok(KeziImportBemenet {
            db3_mappa: "/picasa/Picasa2".to_string(),
            egyedi_lekepezes: None,
        }),
        "üres mezőkkel nincs egyedi leképezés"
    );
    // egyedi leképezés híján a hívó az alapértelmezett leképezéssel dolgozik: Windowson az
    // útvonal változatlan, máshol a Wine meghajtója fordul gyökérre, a többi kiesik
    assert_eq!(
        alapertelmezett_atiro(true).remap(r"C:\Users\felhasznalo\Pictures\kep.jpg"),
        Some(r"C:\Users\felhasznalo\Pictures\kep.jpg".to_string())
    );
    assert_eq!(
        alapertelmezett_atiro(false).remap(r"C:\Users\felhasznalo\Pictures\kep.jpg"),
        None
    );
}
