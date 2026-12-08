//! A rács bélyegképfeliratának PicasaPy-mérésekhez kötött tesztjei.

use super::{BelyegfeliratAllapot, KepFeliratAdat, BEALLITAS_KULCS, MODOK};
use crate::menusor::{keres, Tetel};

include!("../tests/data/belyegfelirat_picasapy_meres.rs");

/// A menümodell felirat-tételeinek azonosítóelőtagja; a maradék kisbetűsen a beállításérték.
const MENU_TETEL_ELOTAG: &str = "menuViewThumbCaption";

/// A `menusor_tabla.rs` Indexkép felirata almenüjének tételei, menüsorrendben.
fn felirat_menutetelek() -> Result<&'static [Tetel], String> {
    keres("menuViewThumbnailCaption")
        .map(|almenu| almenu.gyerekek)
        .ok_or_else(|| "hiányzik az Indexkép felirata almenü".to_owned())
}

#[test]
fn a_szoveg_es_a_savmagassag_egyezik_a_futtatott_picasapy_meressel() {
    let elteresek: Vec<String> = PICASAPY_MERES
        .iter()
        .filter_map(|sor| {
            let cimkek: Vec<String> = sor.cimkek.iter().map(|&cimke| cimke.to_owned()).collect();
            let kep = KepFeliratAdat {
                fajlnev: sor.fajlnev,
                felirat: sor.felirat,
                cimkek: &cimkek,
                szelesseg: sor.szelesseg,
                magassag: sor.magassag,
                tajolas: sor.tajolas,
            };
            let eredmeny = BelyegfeliratAllapot::betolt(Some(sor.mod_ertek)).megjelenit(&kep);
            let egyezik =
                eredmeny.szoveg == sor.vart_szoveg && eredmeny.sav_magassag == sor.vart_sav;

            (!egyezik).then(|| {
                format!(
                    "{}: {:?}/{} (várt: {:?}/{})",
                    sor.eset, eredmeny.szoveg, eredmeny.sav_magassag, sor.vart_szoveg, sor.vart_sav
                )
            })
        })
        .collect();

    assert!(!PICASAPY_MERES.is_empty());
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
}

#[test]
fn a_tarolt_mod_alapertelmezese_es_beallitasa_egyezik_a_meressel() {
    assert_eq!(BEALLITAS_KULCS, "view/thumbCaption");

    for &(eset, tarolt, betoltott, beallitott) in PICASAPY_TAROLAS {
        let tarolt = (!tarolt.is_empty()).then_some(tarolt);
        let mut allapot = BelyegfeliratAllapot::betolt(tarolt);

        assert_eq!(allapot.mod_ertek(), betoltott, "{eset}: betöltés");
        let ervenyes = MODOK.contains(&beallitott);
        assert_eq!(allapot.valaszt(beallitott), ervenyes, "{eset}: beállítás");

        let vart_mod = if ervenyes { beallitott } else { betoltott };
        assert_eq!(allapot.mod_ertek(), vart_mod, "{eset}: tárolt érték");
    }
}

#[test]
fn az_aktiv_menupontra_kattintas_utan_is_annal_marad_a_pipa() {
    for &aktiv in MODOK {
        let mut allapot = BelyegfeliratAllapot::betolt(None);
        assert!(allapot.valaszt(aktiv));
        assert!(allapot.valaszt(aktiv));

        for &mod_ertek in MODOK {
            assert_eq!(allapot.menu_pipa(mod_ertek), aktiv == mod_ertek, "{aktiv}");
        }
    }
}

#[test]
fn a_modok_sorrendje_egyezik_a_menutabla_indexkep_felirat_teteleivel() -> Result<(), String> {
    let menu_modok = felirat_menutetelek()?
        .iter()
        .map(|tetel| {
            tetel
                .azonosito
                .strip_prefix(MENU_TETEL_ELOTAG)
                .map(str::to_ascii_lowercase)
                .ok_or_else(|| format!("váratlan menütétel: {}", tetel.azonosito))
        })
        .collect::<Result<Vec<String>, String>>()?;

    assert_eq!(MODOK, menu_modok);
    Ok(())
}

#[test]
fn a_modok_es_a_menutabla_egyezik_a_futtatott_picasapy_menuvel() -> Result<(), String> {
    let tabla_azonositok: Vec<&str> = felirat_menutetelek()?
        .iter()
        .map(|tetel| tetel.azonosito)
        .collect();
    let (mert_azonositok, mert_modok): (Vec<&str>, Vec<&str>) =
        PICASAPY_MENU.iter().copied().unzip();

    assert_eq!(tabla_azonositok, mert_azonositok);
    assert_eq!(MODOK, mert_modok);
    Ok(())
}

#[test]
fn hibas_tarolt_modnal_nincs_menu_pipa() {
    let allapot = BelyegfeliratAllapot::betolt(Some("hibas-tarolt-ertek"));

    for &mod_ertek in MODOK {
        assert!(!allapot.menu_pipa(mod_ertek), "{mod_ertek}");
    }
}

#[test]
fn a_menu_azonositok_a_picasapy_feliratmodjaira_kepezodnek_le() {
    let esetek = [
        ("menuViewThumbCaptionNone", "none"),
        ("menuViewThumbCaptionFilename", "filename"),
        ("menuViewThumbCaptionCaption", "caption"),
        ("menuViewThumbCaptionTags", "tags"),
        ("menuViewThumbCaptionResolution", "resolution"),
    ];
    for (azonosito, vart_mod) in esetek {
        assert_eq!(super::menu_mod(azonosito), Some(vart_mod), "{azonosito}");
    }
    assert_eq!(super::menu_mod("nem-felirat-menu"), None);
}
