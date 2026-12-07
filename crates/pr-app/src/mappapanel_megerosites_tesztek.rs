//! A mappapanel párbeszédmodelljének tesztjei (#325).

use super::*;
use std::fs;
use std::path::PathBuf;

struct MeresMinta {
    azonosito: &'static str,
    cim: &'static str,
    uzenet: &'static str,
    gombok: &'static [&'static str],
    jelolonegyzet: Option<&'static str>,
    jelolve_alapbol: bool,
    dontesi_kulcs: Option<&'static str>,
    fokusz_gomb: Option<&'static str>,
    ikon: &'static str,
    kezdomappa: Option<&'static str>,
}

include!("../tests/data/mappapanel_megerosites_meres.rs");

const MINTA_UT: &str = "/mintatar/Fenykeptar/Minta";
const MINTA_ALBUM_TOKEN: &str = "0123456789abcdef";
const MINTA_SZEMELY_ID: &str = "9876543210abcdef";

fn bemenet(azonosito: &str) -> Option<(Kijeloles, Muvelet)> {
    Some(match azonosito {
        "album_torles" => (
            Kijeloles::Album {
                token: MINTA_ALBUM_TOKEN.to_owned(),
                nev: "Nyaralás".to_owned(),
            },
            Muvelet::AlbumTorlese,
        ),
        "mappa_lomtárba" => (
            Kijeloles::Mappa(MINTA_UT.to_owned()),
            Muvelet::MappaLomtariTorles,
        ),
        "mappa_konyvtarbol" => (
            Kijeloles::Mappa(MINTA_UT.to_owned()),
            Muvelet::MappaEltavolitasa,
        ),
        "gyujtemeny_eltavolitasa" => (
            Kijeloles::Gyujtemeny("Minta gyűjtemény".to_owned()),
            Muvelet::GyujtemenyEltavolitasa,
        ),
        "gyujtemeny_bezarasa" => (
            Kijeloles::Gyujtemeny("Minta gyűjtemény".to_owned()),
            Muvelet::GyujtemenyBezarasa { utolso: true },
        ),
        "szemelyalbum_eltavolitasa" => (
            Kijeloles::SzemelyAlbum {
                nev: "Teszt Elek".to_owned(),
                szemely_id: MINTA_SZEMELY_ID.to_owned(),
            },
            Muvelet::SzemelyalbumEltavolitasa,
        ),
        "mappa_athelyezese" => (
            Kijeloles::Mappa(MINTA_UT.to_owned()),
            Muvelet::MappaAthelyezese,
        ),
        _ => return None,
    })
}

fn bemenet_hibaval(azonosito: &str) -> Result<(Kijeloles, Muvelet), String> {
    bemenet(azonosito).ok_or_else(|| format!("ismeretlen mérési minta: {azonosito}"))
}

fn gombok(parbeszed: &MegerositoParbeszed) -> Vec<&str> {
    parbeszed
        .gombok
        .iter()
        .map(|gomb| gomb.felirat.as_str())
        .collect()
}

fn vart_parancs(azonosito: &str) -> Option<Parancs> {
    Some(match azonosito {
        "album_torles" => Parancs::AlbumTorlese {
            token: MINTA_ALBUM_TOKEN.to_owned(),
        },
        "mappa_lomtárba" => Parancs::MappaLomtariTorles {
            ut: MINTA_UT.to_owned(),
        },
        "mappa_konyvtarbol" => Parancs::MappaEltavolitasa {
            ut: MINTA_UT.to_owned(),
        },
        "gyujtemeny_eltavolitasa" => Parancs::GyujtemenyEltavolitasa {
            nev: "Minta gyűjtemény".to_owned(),
        },
        "gyujtemeny_bezarasa" => Parancs::GyujtemenyAllapot {
            nev: "Minta gyűjtemény".to_owned(),
            bezart: true,
        },
        "szemelyalbum_eltavolitasa" => Parancs::SzemelyalbumEltavolitasa {
            nev: "Teszt Elek".to_owned(),
            szemely_id: MINTA_SZEMELY_ID.to_owned(),
        },
        "mappa_athelyezese" => Parancs::MappaAthelyezese {
            forras: MINTA_UT.to_owned(),
            cel: "/mintatar/Cel".to_owned(),
        },
        _ => return None,
    })
}

fn vart_fokusz(minta: &MeresMinta) -> Result<Option<GombValasz>, String> {
    Ok(match minta.fokusz_gomb {
        Some("Yes" | "Delete Album" | "Delete Folder" | "Remove Folder" | "Close Collection") => {
            Some(GombValasz::Igen)
        }
        Some("No") => Some(GombValasz::Nem),
        Some("Cancel") => Some(GombValasz::Megse),
        None => None,
        Some(_) => return Err(format!("ismeretlen mért fókuszgomb: {}", minta.azonosito)),
    })
}

fn vart_enter(azonosito: &str) -> Result<EnterKezeles, String> {
    Ok(match azonosito {
        "album_torles" | "mappa_lomtárba" => EnterKezeles::Gomb(GombValasz::Nem),
        "mappa_konyvtarbol" => EnterKezeles::Gomb(GombValasz::Igen),
        "szemelyalbum_eltavolitasa" => EnterKezeles::Elutasitas,
        _ => EnterKezeles::Alapertelmezett,
    })
}

fn vart_ikon(ikon: &str) -> Result<ParbeszedIkon, String> {
    Ok(match ikon {
        "none" => ParbeszedIkon::Nincs,
        "picasa" => ParbeszedIkon::Picasa,
        "info" => ParbeszedIkon::Info,
        _ => return Err(format!("ismeretlen mért párbeszédikon: {ikon}")),
    })
}

struct TesztMappa(PathBuf);

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_futott_picasapy_mintak_parbeszedadatai_egyeznek() -> Result<(), String> {
    for minta in MERES_MINTAK {
        let (kijeloles, muvelet) = bemenet_hibaval(minta.azonosito)?;
        let modell = modellez(kijeloles, muvelet, &[]).map_err(|hiba| hiba.to_string())?;
        match modell {
            Elokeszites::Megerosites(parbeszed) => {
                assert_eq!(parbeszed.cim, minta.cim, "{}", minta.azonosito);
                let vart_uzenet = if minta.azonosito == "mappa_konyvtarbol" {
                    minta.uzenet.replace(MINTA_UT, "Minta")
                } else {
                    minta.uzenet.to_owned()
                };
                assert_eq!(
                    parbeszed.uzenet, vart_uzenet,
                    "{}; a mappakijelölés szövegét a picasa-mappakezelo.md 15.2 szerint alakítjuk mappanévre",
                    minta.azonosito
                );
                assert_eq!(gombok(&parbeszed), minta.gombok, "{}", minta.azonosito);
                assert_eq!(
                    parbeszed
                        .jelolonegyzet
                        .as_ref()
                        .map(|jelolo| jelolo.felirat.as_str()),
                    minta.jelolonegyzet,
                    "{}",
                    minta.azonosito
                );
                assert_eq!(
                    parbeszed
                        .jelolonegyzet
                        .as_ref()
                        .is_some_and(|jelolo| jelolo.bejelolve),
                    minta.jelolve_alapbol,
                    "{}",
                    minta.azonosito
                );
                assert_eq!(
                    parbeszed.dontesi_kulcs.as_deref(),
                    minta.dontesi_kulcs,
                    "{}",
                    minta.azonosito
                );
                assert_eq!(parbeszed.fokusz_nyitas_utan, vart_fokusz(minta)?);
                assert_eq!(parbeszed.enter_kezelese, vart_enter(minta.azonosito)?);
                assert_eq!(parbeszed.ikon, vart_ikon(minta.ikon)?);
                let igen = parbeszed.valaszt(GombValasz::Igen, false);
                assert_eq!(
                    igen.muvelet,
                    vart_parancs(minta.azonosito),
                    "{}",
                    minta.azonosito
                );
                assert_eq!(igen.elhallgatas_kulcs, None, "{}", minta.azonosito);
                assert_eq!(
                    igen.jelolonegyzet_bejelolve,
                    minta.jelolonegyzet.map(|_| false),
                    "{}",
                    minta.azonosito
                );
                assert_eq!(igen.preferencia, None, "{}", minta.azonosito);
            }
            Elokeszites::MappaValaszto(valaszto) => {
                assert_eq!(minta.azonosito, "mappa_athelyezese");
                assert_eq!(valaszto.cim, minta.cim);
                assert_eq!(
                    [
                        valaszto.elfogadas_felirata.as_str(),
                        valaszto.megse_felirata.as_str()
                    ],
                    minta.gombok
                );
                assert_eq!(minta.jelolonegyzet, None);
                assert_eq!(minta.dontesi_kulcs, None);
                assert_eq!(minta.fokusz_gomb, None);
                assert_eq!(minta.ikon, "none");
                assert_eq!(minta.kezdomappa, Some("forras"));
                assert_eq!(valaszto.kezdomappa, MINTA_UT);
                assert_eq!(
                    valaszto.valaszt("/mintatar/Cel"),
                    Ok(ValaszKimenet {
                        muvelet: vart_parancs(minta.azonosito),
                        elhallgatas_kulcs: None,
                        jelolonegyzet_bejelolve: None,
                        preferencia: Some(PreferenciaModositas {
                            kulcs: "Preferences/MoveFolderLastPath".to_owned(),
                            ertek: "/mintatar/Cel".to_owned(),
                        }),
                    })
                );
                assert_eq!(
                    valaszto.lemond(),
                    ValaszKimenet {
                        muvelet: None,
                        elhallgatas_kulcs: None,
                        jelolonegyzet_bejelolve: None,
                        preferencia: None,
                    }
                );
            }
            Elokeszites::Azonnali(_) => {
                return Err(format!(
                    "a mért párbeszéd azonnali művelet lett: {}",
                    minta.azonosito
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn a_mappa_picasabol_eltavolitasa_megerositest_ker() -> Result<(), String> {
    let (kijeloles, muvelet) = bemenet_hibaval("mappa_konyvtarbol")?;
    let modell = modellez(kijeloles, muvelet, &[]).map_err(|hiba| hiba.to_string())?;
    let Elokeszites::Megerosites(parbeszed) = modell else {
        return Err("a mappa eltávolítása megerősítés nélkül futna".to_owned());
    };
    assert_eq!(parbeszed.cim, "Confirm");
    assert_eq!(
        parbeszed.valaszt(GombValasz::Igen, false).muvelet,
        Some(Parancs::MappaEltavolitasa {
            ut: MINTA_UT.to_owned(),
        })
    );
    Ok(())
}

#[test]
fn a_megse_nem_ad_vegrehajtando_muveletet() -> Result<(), String> {
    for minta in MERES_MINTAK {
        let Some((kijeloles, muvelet)) = bemenet(minta.azonosito) else {
            return Err(format!("ismeretlen mérési minta: {}", minta.azonosito));
        };
        let modell = modellez(kijeloles, muvelet, &[]).map_err(|hiba| hiba.to_string())?;
        if let Elokeszites::Megerosites(parbeszed) = modell {
            let kimenet = parbeszed.valaszt(GombValasz::Megse, true);
            assert_eq!(kimenet.muvelet, None, "{}", minta.azonosito);
            assert_eq!(kimenet.elhallgatas_kulcs, None, "{}", minta.azonosito);
            assert_eq!(kimenet.jelolonegyzet_bejelolve, None, "{}", minta.azonosito);
            assert_eq!(kimenet.preferencia, None, "{}", minta.azonosito);
            if minta.gombok.contains(&"No") {
                let kimenet = parbeszed.valaszt(GombValasz::Nem, true);
                assert_eq!(kimenet.muvelet, None, "{}", minta.azonosito);
                assert_eq!(kimenet.elhallgatas_kulcs, None, "{}", minta.azonosito);
                assert_eq!(kimenet.jelolonegyzet_bejelolve, None, "{}", minta.azonosito);
                assert_eq!(kimenet.preferencia, None, "{}", minta.azonosito);
            }
        }
    }
    Ok(())
}

#[test]
fn a_ne_kerdezze_ujra_jeloles_csak_igenre_ad_elhallgatasi_szandekot() -> Result<(), String> {
    let (kijeloles, muvelet) = bemenet_hibaval("gyujtemeny_eltavolitasa")?;
    let modell = modellez(kijeloles, muvelet, &[]).map_err(|hiba| hiba.to_string())?;
    let Elokeszites::Megerosites(parbeszed) = modell else {
        return Err("a gyűjtemény eltávolításához nem készült párbeszéd".to_owned());
    };
    let igen = parbeszed.valaszt(GombValasz::Igen, true);
    assert_eq!(
        igen.muvelet.as_ref().map(Parancs::azonosito),
        Some("gyujtemeny_eltavolitasa")
    );
    assert_eq!(igen.elhallgatas_kulcs.as_deref(), Some("removeCollection"));
    assert_eq!(igen.jelolonegyzet_bejelolve, Some(true));
    let nem = parbeszed.valaszt(GombValasz::Nem, true);
    assert_eq!(nem.muvelet, None);
    assert_eq!(nem.elhallgatas_kulcs, None);
    assert_eq!(nem.jelolonegyzet_bejelolve, None);
    Ok(())
}

#[test]
fn a_szemelyalbum_jelolonegyzete_igenkor_megmarad_beallitasi_kulcs_nelkul() -> Result<(), String> {
    let (kijeloles, muvelet) = bemenet_hibaval("szemelyalbum_eltavolitasa")?;
    let modell = modellez(kijeloles, muvelet, &[]).map_err(|hiba| hiba.to_string())?;
    let Elokeszites::Megerosites(parbeszed) = modell else {
        return Err("a személyalbum eltávolítása megerősítés nélkül futna".to_owned());
    };
    let kimenet = parbeszed.valaszt(GombValasz::Igen, true);
    assert_eq!(
        kimenet.muvelet,
        Some(Parancs::SzemelyalbumEltavolitasa {
            nev: "Teszt Elek".to_owned(),
            szemely_id: MINTA_SZEMELY_ID.to_owned(),
        })
    );
    assert_eq!(kimenet.jelolonegyzet_bejelolve, Some(true));
    assert_eq!(kimenet.elhallgatas_kulcs, None);
    Ok(())
}

#[test]
fn a_mappavalaszto_kezdohelye_a_mozgatasra_ervenyesitett_utolso_cel() -> Result<(), String> {
    let kornyezet = ModellKornyezet {
        utolso_athelyezesi_cel: Some("/mintatar/Utolso cél".to_owned()),
    };
    let modell = modellez_kornyezettel(
        Kijeloles::Mappa(MINTA_UT.to_owned()),
        Muvelet::MappaAthelyezese,
        &[],
        &kornyezet,
    )
    .map_err(|hiba| hiba.to_string())?;
    let Elokeszites::MappaValaszto(valaszto) = modell else {
        return Err("az áthelyezéshez nem készült mappaválasztó".to_owned());
    };
    assert_eq!(valaszto.kezdomappa, "/mintatar/Utolso cél");
    Ok(())
}

#[test]
fn a_mappavalaszto_ures_celre_hibat_ad() -> Result<(), String> {
    let modell = modellez(
        Kijeloles::Mappa(MINTA_UT.to_owned()),
        Muvelet::MappaAthelyezese,
        &[],
    )
    .map_err(|hiba| hiba.to_string())?;
    let Elokeszites::MappaValaszto(valaszto) = modell else {
        return Err("az áthelyezéshez nem készült mappaválasztó".to_owned());
    };
    assert_eq!(valaszto.valaszt(""), Err(Hiba::UresCel));
    Ok(())
}

#[test]
fn az_azonos_cel_parancsa_megjegyzi_a_celt_es_a_futtato_nem_mozgat() -> Result<(), String> {
    let modell = modellez(
        Kijeloles::Mappa(MINTA_UT.to_owned()),
        Muvelet::MappaAthelyezese,
        &[],
    )
    .map_err(|hiba| hiba.to_string())?;
    let Elokeszites::MappaValaszto(valaszto) = modell else {
        return Err("az áthelyezéshez nem készült mappaválasztó".to_owned());
    };
    let kimenet = valaszto
        .valaszt(MINTA_UT)
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        kimenet.muvelet,
        Some(Parancs::MappaAthelyezese {
            forras: MINTA_UT.to_owned(),
            cel: MINTA_UT.to_owned(),
        })
    );
    assert_eq!(
        kimenet.preferencia,
        Some(PreferenciaModositas {
            kulcs: "Preferences/MoveFolderLastPath".to_owned(),
            ertek: MINTA_UT.to_owned(),
        })
    );
    Ok(())
}

#[test]
fn a_gyujtemeny_megnyitasa_azonnali_nyitasi_parancsot_ad() -> Result<(), String> {
    assert_eq!(
        modellez(
            Kijeloles::Gyujtemeny("Minta gyűjtemény".to_owned()),
            Muvelet::GyujtemenyMegnyitasa,
            &[],
        ),
        Ok(Elokeszites::Azonnali(Parancs::GyujtemenyAllapot {
            nev: "Minta gyűjtemény".to_owned(),
            bezart: false,
        }))
    );
    Ok(())
}

#[test]
fn a_lathato_gombok_kozt_nem_levo_valasz_nem_ad_parancsot() -> Result<(), String> {
    for azonosito in ["mappa_konyvtarbol", "szemelyalbum_eltavolitasa"] {
        let (kijeloles, muvelet) = bemenet_hibaval(azonosito)?;
        let modell = modellez(kijeloles, muvelet, &[]).map_err(|hiba| hiba.to_string())?;
        let Elokeszites::Megerosites(parbeszed) = modell else {
            return Err(format!("nem készült megerősítés: {azonosito}"));
        };
        let kimenet = parbeszed.valaszt(GombValasz::Nem, true);
        assert_eq!(kimenet.muvelet, None, "{azonosito}");
        assert_eq!(kimenet.jelolonegyzet_bejelolve, None, "{azonosito}");
        assert_eq!(kimenet.elhallgatas_kulcs, None, "{azonosito}");
    }
    Ok(())
}

#[test]
fn az_ures_azonositok_szama_nem_korlatozza_a_meresre_ervenyes_ures_szemelyid() {
    assert_eq!(
        modellez(
            Kijeloles::SzemelyAlbum {
                nev: String::new(),
                szemely_id: MINTA_SZEMELY_ID.to_owned(),
            },
            Muvelet::SzemelyalbumEltavolitasa,
            &[],
        ),
        Err(Hiba::UresAzonosito)
    );
}

#[test]
fn az_ures_album_mappa_gyujtemeny_es_szemelynev_hibas() {
    for (kijeloles, muvelet) in [
        (
            Kijeloles::Album {
                token: String::new(),
                nev: "Nyaralás".to_owned(),
            },
            Muvelet::AlbumTorlese,
        ),
        (Kijeloles::Mappa(String::new()), Muvelet::MappaLomtariTorles),
        (Kijeloles::Mappa(String::new()), Muvelet::MappaEltavolitasa),
        (
            Kijeloles::Gyujtemeny(String::new()),
            Muvelet::GyujtemenyEltavolitasa,
        ),
        (
            Kijeloles::SzemelyAlbum {
                nev: String::new(),
                szemely_id: MINTA_SZEMELY_ID.to_owned(),
            },
            Muvelet::SzemelyalbumEltavolitasa,
        ),
    ] {
        assert_eq!(modellez(kijeloles, muvelet, &[]), Err(Hiba::UresAzonosito));
    }
}

#[test]
fn a_lomtari_megerosites_mappanevet_vesz_ki_mindket_utvonalelvalasztoval() -> Result<(), String> {
    for (ut, nev) in [
        ("/mintatar/Minta/", "Minta"),
        (r"C:\mintatar\Minta\", "Minta"),
    ] {
        let modell = modellez(
            Kijeloles::Mappa(ut.to_owned()),
            Muvelet::MappaLomtariTorles,
            &[],
        )
        .map_err(|hiba| hiba.to_string())?;
        let Elokeszites::Megerosites(parbeszed) = modell else {
            return Err("a lomtári törléshez nem készült megerősítés".to_owned());
        };
        assert_eq!(
            parbeszed.uzenet,
            format!("Are you sure you want to move the folder \"{nev}\" and its contents to the Recycle Bin?")
        );
    }
    Ok(())
}

#[test]
fn az_elhallgatott_megerositok_azonnali_parancsot_adnak() -> Result<(), String> {
    for (azonosito, kulcs, vart) in [
        ("mappa_konyvtarbol", "removeFolder", "mappa_konyvtarbol"),
        (
            "gyujtemeny_eltavolitasa",
            "removeCollection",
            "gyujtemeny_eltavolitasa",
        ),
        (
            "gyujtemeny_bezarasa",
            "view/dontAskOnLastCollectionClose",
            "gyujtemeny_bezarasa",
        ),
    ] {
        let (kijeloles, muvelet) = bemenet_hibaval(azonosito)?;
        let modell = modellez(kijeloles, muvelet, &[kulcs]).map_err(|hiba| hiba.to_string())?;
        let Elokeszites::Azonnali(parancs) = modell else {
            return Err(format!(
                "az elhallgatott kérdés nem lett azonnali: {azonosito}"
            ));
        };
        assert_eq!(parancs.azonosito(), vart);
    }
    Ok(())
}

#[test]
fn nem_utolso_gyujtemeny_bezarasa_nem_kerdez() -> Result<(), String> {
    let modell = modellez(
        Kijeloles::Gyujtemeny("Minta gyűjtemény".to_owned()),
        Muvelet::GyujtemenyBezarasa { utolso: false },
        &[],
    )
    .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        modell,
        Elokeszites::Azonnali(Parancs::GyujtemenyAllapot {
            nev: "Minta gyűjtemény".to_owned(),
            bezart: true,
        })
    );
    Ok(())
}

#[test]
fn a_kijeloles_es_a_muvelet_tipusai_egyezzenek() {
    assert_eq!(
        modellez(
            Kijeloles::Mappa(MINTA_UT.to_owned()),
            Muvelet::AlbumTorlese,
            &[],
        ),
        Err(Hiba::NemIlloKijeloles)
    );
}

#[test]
fn a_mappa_picasabol_eltavolitasa_a_spec_szerinti_mappanevet_keri() -> Result<(), String> {
    let modell = modellez(
        Kijeloles::Mappa(MINTA_UT.to_owned()),
        Muvelet::MappaEltavolitasa,
        &[],
    )
    .map_err(|hiba| hiba.to_string())?;
    let Elokeszites::Megerosites(parbeszed) = modell else {
        return Err("a mappa eltávolítása megerősítés nélkül futna".to_owned());
    };
    assert_eq!(
        parbeszed.uzenet, "Do you want to remove the folder \"Minta\" and its subfolders?",
        "a picasa-mappakezelo.md 15.2 szerint a szövegben a mappa neve áll"
    );
    Ok(())
}

#[test]
fn szemelyalbum_nev_alapjan_ures_azonositoval_is_megerositest_ker() -> Result<(), String> {
    let modell = modellez(
        Kijeloles::SzemelyAlbum {
            nev: "Teszt Elek".to_owned(),
            szemely_id: String::new(),
        },
        Muvelet::SzemelyalbumEltavolitasa,
        &[],
    )
    .map_err(|hiba| hiba.to_string())?;
    let Elokeszites::Megerosites(parbeszed) = modell else {
        return Err("a személyalbum törlése megerősítés nélkül futna".to_owned());
    };
    assert_eq!(
        parbeszed.valaszt(GombValasz::Igen, false).muvelet,
        Some(Parancs::SzemelyalbumEltavolitasa {
            nev: "Teszt Elek".to_owned(),
            szemely_id: String::new(),
        })
    );
    Ok(())
}

#[test]
fn a_szemelyazonosito_uresitesi_szabalyat_a_picasapy_stripje_szerint_alkalmazza(
) -> Result<(), String> {
    let modell = modellez(
        Kijeloles::SzemelyAlbum {
            nev: "Teszt Elek".to_owned(),
            szemely_id: "   ".to_owned(),
        },
        Muvelet::SzemelyalbumEltavolitasa,
        &[],
    )
    .map_err(|hiba| hiba.to_string())?;
    let Elokeszites::Megerosites(parbeszed) = modell else {
        return Err("a személyalbum törlése megerősítés nélkül futna".to_owned());
    };
    assert_eq!(
        parbeszed.valaszt(GombValasz::Igen, false).muvelet,
        Some(Parancs::SzemelyalbumEltavolitasa {
            nev: "Teszt Elek".to_owned(),
            szemely_id: String::new(),
        })
    );
    Ok(())
}

#[test]
fn az_album_tokennel_csak_szokozbol_allo_ertek_is_ures() {
    assert_eq!(
        modellez(
            Kijeloles::Album {
                token: "   ".to_owned(),
                nev: "Nyaralás".to_owned(),
            },
            Muvelet::AlbumTorlese,
            &[],
        ),
        Err(Hiba::UresAzonosito)
    );
}

#[test]
fn a_mappavalaszto_nem_vagja_le_a_cel_utvonalat() -> Result<(), String> {
    let modell = modellez(
        Kijeloles::Mappa(MINTA_UT.to_owned()),
        Muvelet::MappaAthelyezese,
        &[],
    )
    .map_err(|hiba| hiba.to_string())?;
    let Elokeszites::MappaValaszto(valaszto) = modell else {
        return Err("az áthelyezéshez nem készült mappaválasztó".to_owned());
    };
    assert_eq!(
        valaszto.valaszt("  "),
        Ok(ValaszKimenet {
            muvelet: Some(Parancs::MappaAthelyezese {
                forras: MINTA_UT.to_owned(),
                cel: "  ".to_owned(),
            }),
            elhallgatas_kulcs: None,
            jelolonegyzet_bejelolve: None,
            preferencia: Some(PreferenciaModositas {
                kulcs: "Preferences/MoveFolderLastPath".to_owned(),
                ertek: "  ".to_owned(),
            }),
        })
    );
    Ok(())
}

#[test]
fn a_modell_parancsot_ad_vissza_lemeziras_nelkul() -> Result<(), String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(".tmp")
        .join(format!("mappapanel-lemezmentes-{}", std::process::id()));
    fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let _teszt_mappa = TesztMappa(gyoker.clone());
    let jelzo = gyoker.join("maradjon.txt");
    fs::write(&jelzo, b"valtozatlan").map_err(|hiba| hiba.to_string())?;
    let bejegyzesek_elotte = fs::read_dir(&gyoker)
        .map_err(|hiba| hiba.to_string())?
        .count();
    let ut = jelzo.to_string_lossy().into_owned();
    let bemenetek = [
        (
            Kijeloles::Album {
                token: "album-token-minta".to_owned(),
                nev: "Nyaralás".to_owned(),
            },
            Muvelet::AlbumTorlese,
        ),
        (Kijeloles::Mappa(ut.clone()), Muvelet::MappaLomtariTorles),
        (Kijeloles::Mappa(ut.clone()), Muvelet::MappaEltavolitasa),
        (
            Kijeloles::Gyujtemeny("Minta gyűjtemény".to_owned()),
            Muvelet::GyujtemenyEltavolitasa,
        ),
        (
            Kijeloles::Gyujtemeny("Minta gyűjtemény".to_owned()),
            Muvelet::GyujtemenyBezarasa { utolso: true },
        ),
        (
            Kijeloles::Gyujtemeny("Minta gyűjtemény".to_owned()),
            Muvelet::GyujtemenyBezarasa { utolso: false },
        ),
        (
            Kijeloles::Gyujtemeny("Minta gyűjtemény".to_owned()),
            Muvelet::GyujtemenyMegnyitasa,
        ),
        (
            Kijeloles::SzemelyAlbum {
                nev: "Teszt Elek".to_owned(),
                szemely_id: MINTA_SZEMELY_ID.to_owned(),
            },
            Muvelet::SzemelyalbumEltavolitasa,
        ),
        (Kijeloles::Mappa(ut.clone()), Muvelet::MappaAthelyezese),
    ];
    for (kijeloles, muvelet) in bemenetek {
        let modell = modellez(kijeloles, muvelet, &[]).map_err(|hiba| hiba.to_string())?;
        let parancs = match modell {
            Elokeszites::Megerosites(parbeszed) => {
                let elutasito_gomb = if parbeszed
                    .gombok
                    .iter()
                    .any(|gomb| gomb.valasz == GombValasz::Megse)
                {
                    GombValasz::Megse
                } else {
                    GombValasz::Nem
                };
                let elutasitas = parbeszed.valaszt(elutasito_gomb, false);
                assert_eq!(elutasitas.muvelet, None, "{muvelet:?} elutasítás");
                assert_eq!(elutasitas.preferencia, None, "{muvelet:?} elutasítás");
                parbeszed.valaszt(GombValasz::Igen, false).muvelet
            }
            Elokeszites::MappaValaszto(valaszto) => {
                assert_eq!(valaszto.lemond(), ValaszKimenet::ures());
                valaszto
                    .valaszt(&ut)
                    .map_err(|hiba| hiba.to_string())?
                    .muvelet
            }
            Elokeszites::Azonnali(parancs) => Some(parancs),
        };
        assert!(parancs.is_some(), "{muvelet:?} nem adott szándékot");
        assert_eq!(
            fs::read(&jelzo).map_err(|hiba| hiba.to_string())?,
            b"valtozatlan"
        );
        assert_eq!(
            fs::read_dir(&gyoker)
                .map_err(|hiba| hiba.to_string())?
                .count(),
            bejegyzesek_elotte
        );
    }
    let elhallgatott = modellez(
        Kijeloles::Mappa(ut),
        Muvelet::MappaEltavolitasa,
        &["removeFolder"],
    )
    .map_err(|hiba| hiba.to_string())?;
    assert!(matches!(elhallgatott, Elokeszites::Azonnali(_)));
    assert_eq!(
        fs::read(&jelzo).map_err(|hiba| hiba.to_string())?,
        b"valtozatlan"
    );
    Ok(())
}
