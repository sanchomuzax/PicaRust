//! A geotagok törlésének és a hely módosításának megerősítési tesztjei (#334).

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;

#[path = "../tests/data/helyek_megerosites_mintak.rs"]
mod mintak;

use mintak::{
    MERT_ESETEK, MERT_EXIF_CSAK_GEOTAGGED_COUNT, MERT_EXIF_CSAK_PANEL_CLEAR_NYILT,
    MERT_MODOSITAS_KUSZOB, MERT_TORLES_KUSZOB,
};

fn muvelet_mintabol(nev: &str) -> Result<HelyMuvelet, String> {
    match nev {
        "menu_clear" => Ok(HelyMuvelet::MenuGeotagTorles),
        "panel_clear" => Ok(HelyMuvelet::PanelGeotagTorles),
        "set_geotag" => Ok(HelyMuvelet::PanelHelyBeallitas {
            szelesseg: 47.4979,
            hosszusag: 19.0402,
        }),
        "drop_geotag" => Ok(HelyMuvelet::TerkepreEjtes {
            szelesseg: 47.4979,
            hosszusag: 19.0402,
        }),
        mas => Err(format!("ismeretlen művelet: {mas}")),
    }
}

fn valasz_mintabol(nev: &str) -> Result<Valasz, String> {
    match nev {
        "accept" => Ok(Valasz::Elfogad),
        "deny" => Ok(Valasz::Elutasit),
        "cancel" => Ok(Valasz::Megse),
        mas => Err(format!("ismeretlen válasz: {mas}")),
    }
}

fn elnyomas_mintabol(muvelet: &str, elnyomva: bool) -> ElnyomottKerdesek {
    let mut allapot = ElnyomottKerdesek::default();
    if elnyomva {
        match muvelet {
            "menu_clear" => allapot.clear_geotag = true,
            "panel_clear" => allapot.panel_clear_geotag = true,
            "set_geotag" => allapot.set_geotag = true,
            _ => {}
        }
    }
    allapot
}

fn teendo_kod(teendo: &Teendo) -> String {
    match teendo {
        Teendo::Semmi => String::new(),
        Teendo::GeotagTorles { sorok, .. } => format!("clear({})", sorok.len()),
        Teendo::HelyBeallitas {
            sorok,
            szelesseg,
            hosszusag,
        } => format!("set({},{szelesseg:.4},{hosszusag:.4})", sorok.len()),
    }
}

#[test]
fn kuszobok_egyeznek_a_spec_es_a_picasapy_mert_ertekeivel() {
    assert_eq!(HELY_MODOSITAS_KUSZOB, MERT_MODOSITAS_KUSZOB);
    assert_eq!(HELY_TORLES_KUSZOB, MERT_TORLES_KUSZOB);
    assert_eq!(HELY_MODOSITAS_KUSZOB, 20);
    assert_eq!(HELY_TORLES_KUSZOB, 5);
}

#[test]
fn mert_picasapy_mintak_egyeznek() -> Result<(), String> {
    for eset in MERT_ESETEK {
        let muvelet = muvelet_mintabol(eset.muvelet)?;
        let kijelolt: Vec<KepHely> = eset
            .kijelolt_geok
            .iter()
            .enumerate()
            .map(|(sor, &van_geotag)| KepHely::uj(sor, van_geotag))
            .collect();
        let elnyomottak = elnyomas_mintabol(eset.muvelet, eset.elnyomva);

        let dontes = indit(muvelet, &kijelolt, &elnyomottak);
        if !eset.nyilt {
            match dontes {
                InditasDontes::Semmi => {
                    if !eset.azonnali.is_empty() {
                        return Err(format!(
                            "{}: azonnali műveletet vártam, Semmi lett",
                            eset.nev
                        ));
                    }
                }
                InditasDontes::Azonnal(teendo) => {
                    assert_eq!(
                        teendo_kod(&teendo),
                        eset.azonnali,
                        "{}: azonnali művelet eltér",
                        eset.nev
                    );
                }
                InditasDontes::MegerositesSzukseges(_) => {
                    return Err(format!("{}: nem vártam párbeszédet, mégis kért", eset.nev));
                }
            }
            continue;
        }

        let InditasDontes::MegerositesSzukseges(parbeszed) = dontes else {
            return Err(format!("{}: párbeszédet vártam", eset.nev));
        };

        assert_eq!(
            parbeszed.cim().nyelven(Nyelv::Angol),
            eset.cim_angol,
            "{}: angol cím",
            eset.nev
        );
        assert_eq!(
            parbeszed.cim().nyelven(Nyelv::Magyar),
            eset.cim_magyar,
            "{}: magyar cím",
            eset.nev
        );
        assert_eq!(
            parbeszed.uzenet(Nyelv::Angol),
            eset.uzenet_angol,
            "{}: angol üzenet",
            eset.nev
        );
        assert_eq!(
            parbeszed.uzenet(Nyelv::Magyar),
            eset.uzenet_magyar,
            "{}: magyar üzenet",
            eset.nev
        );

        let gombok = parbeszed.gombok();
        let gombok_angol: Vec<&str> = gombok
            .iter()
            .map(|g| g.felirat.nyelven(Nyelv::Angol))
            .collect();
        let gombok_magyar: Vec<&str> = gombok
            .iter()
            .map(|g| g.felirat.nyelven(Nyelv::Magyar))
            .collect();
        assert_eq!(
            gombok_angol, eset.gombok_angol,
            "{}: angol gombok",
            eset.nev
        );
        assert_eq!(
            gombok_magyar, eset.gombok_magyar,
            "{}: magyar gombok",
            eset.nev
        );

        assert_eq!(
            parbeszed.van_ne_kerdezze(),
            eset.van_pipa,
            "{}: van_ne_kerdezze",
            eset.nev
        );
        if eset.van_pipa {
            let pipa_szoveg = parbeszed
                .ne_kerdezze_felirat()
                .ok_or_else(|| format!("{}: hiányzó ne kérdezze felirat", eset.nev))?;
            assert_eq!(pipa_szoveg.nyelven(Nyelv::Angol), eset.pipa_angol);
            assert_eq!(pipa_szoveg.nyelven(Nyelv::Magyar), eset.pipa_magyar);
            let kulcs = parbeszed
                .dontes_kulcs()
                .ok_or_else(|| format!("{}: hiányzó döntéskulcs", eset.nev))?;
            assert_eq!(kulcs.kulcs(), eset.dontes_kulcs);
        } else {
            assert_eq!(parbeszed.ne_kerdezze_felirat(), None);
            assert_eq!(parbeszed.dontes_kulcs(), None);
        }

        let valasz = valasz_mintabol(eset.valasz)?;
        let eredmeny = parbeszed.valaszol(valasz, eset.pipa);
        assert_eq!(
            teendo_kod(&eredmeny.teendo),
            eset.valasztas_utani,
            "{}: választás utáni művelet",
            eset.nev
        );
        assert_eq!(
            eredmeny.elnyomas_mentese.is_some(),
            eset.elnyomas_utana,
            "{}: elnyomás mentése",
            eset.nev
        );
        if let Some(mentett) = eredmeny.elnyomas_mentese {
            assert_eq!(mentett.kulcs(), eset.dontes_kulcs);
        }
    }
    Ok(())
}

#[test]
fn torles_forrasa_kulonvalik_a_menuben_es_a_panelben() -> Result<(), String> {
    let kijelolt = [KepHely::uj(3, true), KepHely::uj(7, false)];
    let elnyomottak = ElnyomottKerdesek::default();

    let InditasDontes::MegerositesSzukseges(menu_dlg) =
        indit(HelyMuvelet::MenuGeotagTorles, &kijelolt, &elnyomottak)
    else {
        return Err("a menü törlésnek kérdeznie kell".to_owned());
    };
    let menu_res = menu_dlg.valaszol(Valasz::Elfogad, false);
    assert_eq!(
        menu_res.teendo,
        Teendo::GeotagTorles {
            sorok: vec![3, 7],
            forras: TorlesForras::Menu,
        }
    );

    let panel_res = indit(HelyMuvelet::PanelGeotagTorles, &kijelolt, &elnyomottak);
    assert_eq!(
        panel_res,
        InditasDontes::Azonnal(Teendo::GeotagTorles {
            sorok: vec![3, 7],
            forras: TorlesForras::Panel,
        })
    );
    Ok(())
}

#[test]
fn a_mert_exif_nelkuli_szabaly_szerint_az_ures_geotag_nem_szamit() {
    // A PicasaPy `geotaggedCount` csak az ini `geotag` mezőt számolja (a mért EXIF-only = 0).
    assert_eq!(MERT_EXIF_CSAK_GEOTAGGED_COUNT, 0);
    const {
        assert!(!MERT_EXIF_CSAK_PANEL_CLEAR_NYILT);
    }

    // Ha 5 EXIF-es (geotag_ini nélküli) + 1 ini-geotagos van, a panel törlés küszöb alatt marad.
    let mut vegyes: Vec<KepHely> = (0..5).map(|sor| KepHely::uj(sor, false)).collect();
    vegyes.push(KepHely::uj(5, true));
    let dontes = indit(
        HelyMuvelet::PanelGeotagTorles,
        &vegyes,
        &ElnyomottKerdesek::default(),
    );
    assert_eq!(
        dontes,
        InditasDontes::Azonnal(Teendo::GeotagTorles {
            sorok: vec![0, 1, 2, 3, 4, 5],
            forras: TorlesForras::Panel,
        })
    );
}

#[test]
fn drop_geotag_soha_nem_nyomhato_el_es_rossz_gomb_sem_ir() -> Result<(), String> {
    let kijelolt = [KepHely::uj(4, false)];
    let mind_elnyomva = ElnyomottKerdesek {
        clear_geotag: true,
        panel_clear_geotag: true,
        set_geotag: true,
    };
    let InditasDontes::MegerositesSzukseges(dlg) = indit(
        HelyMuvelet::TerkepreEjtes {
            szelesseg: 46.25,
            hosszusag: 20.14,
        },
        &kijelolt,
        &mind_elnyomva,
    ) else {
        return Err("a térképre ejtésnek mindig kérdeznie kell".to_owned());
    };

    assert_eq!(dlg.fajta(), ParbeszedFajta::DropGeotagConfirm);
    let elutasit = dlg.valaszol(Valasz::Elutasit, true);
    assert_eq!(elutasit.teendo, Teendo::Semmi);
    assert_eq!(elutasit.elnyomas_mentese, None);

    let elfogad_pipaval = dlg.valaszol(Valasz::Elfogad, true);
    assert_eq!(
        elfogad_pipaval.teendo,
        Teendo::HelyBeallitas {
            sorok: vec![4],
            szelesseg: 46.25,
            hosszusag: 20.14,
        }
    );
    assert_eq!(elfogad_pipaval.elnyomas_mentese, None);
    Ok(())
}

#[test]
fn a_modell_lemezre_nem_ir() -> Result<(), String> {
    let egyedi = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|hiba| hiba.to_string())?
        .as_nanos();
    let gyoker: PathBuf = std::env::temp_dir().join(format!("pr_helyek_megerosites_{egyedi}"));
    fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let ini_ut = gyoker.join(".picasa.ini");
    let kep_ut = gyoker.join("minta.jpg");
    let ini_tartalom = b"[minta.jpg]\ngeotag=47.497900,19.040200\n";
    let kep_tartalom = b"JPEG_EREDETI";
    fs::write(&ini_ut, ini_tartalom).map_err(|hiba| hiba.to_string())?;
    fs::write(&kep_ut, kep_tartalom).map_err(|hiba| hiba.to_string())?;
    let ini_ido_elotte = fs::metadata(&ini_ut)
        .and_then(|m| m.modified())
        .map_err(|hiba| hiba.to_string())?;

    let egy = [KepHely::uj(0, true)];
    let sok_geotag: Vec<KepHely> = (0..22).map(|i| KepHely::uj(i, true)).collect();
    let mut elnyomottak = ElnyomottKerdesek::default();
    for muvelet in [
        HelyMuvelet::MenuGeotagTorles,
        HelyMuvelet::PanelGeotagTorles,
        HelyMuvelet::PanelHelyBeallitas {
            szelesseg: 48.0,
            hosszusag: 17.0,
        },
        HelyMuvelet::TerkepreEjtes {
            szelesseg: 48.0,
            hosszusag: 17.0,
        },
    ] {
        for valasztas in [&egy[..], &sok_geotag[..]] {
            if let InditasDontes::MegerositesSzukseges(dlg) =
                indit(muvelet, valasztas, &elnyomottak)
            {
                let res = dlg.valaszol(Valasz::Elfogad, true);
                if let Some(kulcs) = res.elnyomas_mentese {
                    elnyomottak.beallit(kulcs, true);
                }
                let _ = dlg.valaszol(Valasz::Elutasit, true);
                let _ = dlg.valaszol(Valasz::Megse, true);
            }
        }
    }

    let bejegyzesek: usize = fs::read_dir(&gyoker)
        .map_err(|hiba| hiba.to_string())?
        .count();
    let ini_utana = fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?;
    let kep_utana = fs::read(&kep_ut).map_err(|hiba| hiba.to_string())?;
    let ini_ido_utana = fs::metadata(&ini_ut)
        .and_then(|m| m.modified())
        .map_err(|hiba| hiba.to_string())?;
    let _ = fs::remove_dir_all(&gyoker);

    assert_eq!(bejegyzesek, 2);
    assert_eq!(ini_utana, ini_tartalom);
    assert_eq!(kep_utana, kep_tartalom);
    assert_eq!(ini_ido_utana, ini_ido_elotte);
    Ok(())
}

/// A modell forrásfájljai: a lemezmentességet a forrás igazolja, mert a modell útvonalat nem kap.
const MODELL_FORRASOK: [(&str, &str); 2] = [
    (
        "helyek_megerosites.rs",
        include_str!("helyek_megerosites.rs"),
    ),
    (
        "helyek_megerosites_szovegek.rs",
        include_str!("helyek_megerosites_szovegek.rs"),
    ),
];

/// Ezek bármelyike a forrásban lemez- vagy folyamatelérést jelentene.
const TILTOTT: [&str; 6] = [
    "std::fs",
    "std::io",
    "std::process",
    "std::env",
    "File::",
    "Command::",
];

#[test]
fn a_modell_forrasa_nem_er_el_fajlkezelest() {
    for (nev, forras) in MODELL_FORRASOK {
        for tiltott in TILTOTT {
            assert!(
                !forras.contains(tiltott),
                "{nev}: tiltott elérés: {tiltott}"
            );
        }
        assert!(
            !forras.contains("include_str!") && !forras.contains("include_bytes!"),
            "{nev}: a modell nem olvas fájlt fordításkor sem"
        );
    }
}
