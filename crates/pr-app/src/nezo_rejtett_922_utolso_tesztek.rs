//! A #922 zárópróbái: az utolsó látható kép törlése nyitott eszköznél, és a törölt kép
//! félbehagyott képaláírása. A futó PicasaPy-ban mérve (2026-12-29): a törölt utolsó kép és a
//! nyitott eszköz is marad. A középső kép törlésekor a PicasaPy a begépelt szöveget a helyére
//! lépő képre írja ki; ez idegen képet ír felül, ezért itt a szöveg elvész.

use std::path::Path;
use std::time::Duration;

use super::super::hatter::{kep_torlodik, nezett_ut};
use super::super::parancs_718::gepel;
use super::super::*;
use super::csempe_kattint;
use crate::KepalairasAllapot;

/// A kép lemezen lévő felirata: a képfájlból vagy a mappa ini-jéből.
fn lemezen(ut: &Path) -> String {
    let kepben = std::fs::read(ut)
        .ok()
        .and_then(|bajtok| pr_index::iptc::olvas(&bajtok).felirat)
        .unwrap_or_default();
    let ini = std::fs::read_to_string(ut.with_file_name(".picasa.ini")).unwrap_or_default();
    format!("{kepben}|{ini}")
}

#[test]
fn az_utolso_kep_torlese_utan_a_nyitott_eszkoz_nyitva_marad_922() -> Result<(), String> {
    for eszkoz in ["retouch", "tilt", "text"] {
        nagy_vermu_proba(move || {
            let mut pad = FelsosavProba::uj(&format!("922-utolso-{eszkoz}"))?;
            for lepes in 1..=4 {
                pad.kovetkezo(lepes)?;
            }
            varj_szerkesztot(&mut pad)?;
            csempe_kattint(&mut pad, eszkoz)?;
            let cim = pad.proba.app.get_nezo_cim();
            let torolt = pad.fotok[4].ut.clone();
            kep_torlodik(&mut pad, &torolt)?;
            pad.idofuttatas(Duration::from_millis(300));
            assert_eq!(nezett_ut(&pad.proba), None, "{eszkoz}");
            assert!(pad.proba.app.get_nezo_nyitva(), "{eszkoz}: a néző bezárult");
            assert_eq!(pad.proba.app.get_nezo_cim(), cim, "{eszkoz}");
            assert_eq!(
                pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz,
                eszkoz,
                "az eszköz bezárult"
            );
            // kép híján az Alkalmaz sem írhat a törölt kép nevére
            for muvelet in ["retouch-apply", "tilt-apply", "text-apply"] {
                pad.proba.app.invoke_szerkeszto_esemeny(muvelet.into(), 0.5);
            }
            pad.idofuttatas(Duration::from_millis(300));
            let ini = std::fs::read_to_string(torolt.with_file_name(".picasa.ini"));
            assert!(
                !ini.unwrap_or_default().contains("kep-4.jpg"),
                "{eszkoz}: a törölt kép nevére íródott"
            );
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn a_torolt_kep_felbehagyott_felirata_nem_kerul_a_kovetkezo_kepre_922() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("922-felbehagyott-felirat")?;
        pad.kovetkezo(1)?;
        varj_szerkesztot(&mut pad)?;
        pad.proba.kattint(960.0, 564.0);
        gepel(&pad, "piszkozat");
        let mezo = |pad: &FelsosavProba| pad.proba.app.global::<KepalairasAllapot>().get_szoveg();
        assert_eq!(mezo(&pad), "piszkozat");

        let (torolt, kovetkezo) = (pad.fotok[1].ut.clone(), pad.fotok[2].ut.clone());
        let elotte = lemezen(&kovetkezo);
        kep_torlodik(&mut pad, &torolt)?;
        assert_eq!(nezett_ut(&pad.proba), Some(kovetkezo.clone()));
        assert_eq!(mezo(&pad), "", "a mező a következő kép feliratát mutatja");

        // a mező elhagyása és a lapozás is mentést indítana
        pad.proba.kattint(600.0, 300.0);
        pad.kovetkezo(2)?;
        pad.idofuttatas(Duration::from_millis(500));
        assert_eq!(lemezen(&kovetkezo), elotte, "idegen képre íródott");
        assert!(!torolt.exists(), "a törölt kép nem jöhet vissza");
        Ok(())
    })
}
