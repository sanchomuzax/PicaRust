//! A linkes kizárás indulási, betöltési és mentési regressziói (#488).

use super::*;

#[cfg(unix)]
#[test]
fn a_mappakezelo_betoltese_ervenyesiti_a_futaskor_rogzitett_linkes_kizarast() -> Result<(), String>
{
    use std::os::unix::fs::symlink;

    thread::spawn(|| {
        let mut proba = Proba::uj(680)?;
        let link = proba.ideiglenes.join("regi-kizaras-link");
        symlink(&proba.kizarando, &link).map_err(|hiba| hiba.to_string())?;
        let kizaras = link.to_string_lossy().into_owned();
        fs::write(
            proba.adatmappa.join("scanlist.txt"),
            pr_scan::scanlist::write_scan_list(&[], std::slice::from_ref(&kizaras), &[]),
        )
        .map_err(|hiba| hiba.to_string())?;

        if !proba.oldalsavban_latszik(&proba.kizarando) {
            return Err("a próba induló oldalsávjából hiányzik a kizárandó mappa".to_owned());
        }
        proba.menubol_megnyit(6, "menuToolsFolderManager")?;
        proba.varj("a Mappakezelő scanlist-betöltésére", |proba| {
            !proba.app.get_mappakezelo_betoltes()
        })?;

        if proba.oldalsavban_latszik(&proba.kizarando) {
            return Err("a szimbolikus linkkel kizárt mappa visszakerült az oldalsávba".to_owned());
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}

#[cfg(unix)]
#[test]
fn az_indulas_elott_mentett_linkes_kizaras_indulaskor_es_mappakezelo_utan_is_rejtve_marad(
) -> Result<(), String> {
    thread::spawn(|| {
        let mut proba = Proba::uj_regi_szimlinkes_kizarassal()?;
        let link = proba.ideiglenes.join("regi-kizaras-link");
        let scanlista = crate::beallitas_tar::scanlista_beolvas(&proba.adatmappa);
        if !scanlista
            .excluded
            .contains(&link.to_string_lossy().into_owned())
        {
            return Err("a próba indulás előtt nem írta meg a linkes kizárást".to_owned());
        }
        if proba.oldalsavban_latszik(&proba.kizarando) {
            return Err("a linkes kizárású mappa indulás után látható az oldalsávban".to_owned());
        }

        proba.menubol_megnyit(6, "menuToolsFolderManager")?;
        proba.varj("a Mappakezelő scanlist-betöltésére", |proba| {
            !proba.app.get_mappakezelo_betoltes()
        })?;
        if proba.oldalsavban_latszik(&proba.kizarando) {
            return Err("a Mappakezelő megnyitása után látható lett a kizárt mappa".to_owned());
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}

#[cfg(unix)]
#[test]
fn a_mappakezeloben_mentett_linkes_kizaras_azonnal_elrejti_a_mappat() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    thread::spawn(|| {
        let mut proba = Proba::uj(680)?;
        let link = proba.ideiglenes.join("mentett-linkes-kizaras");
        symlink(&proba.kizarando, &link).map_err(|hiba| hiba.to_string())?;
        if !proba.oldalsavban_latszik(&proba.kizarando) {
            return Err("a mentési próba induló oldalsávjából hiányzik a mappa".to_owned());
        }

        proba.menubol_megnyit(6, "menuToolsFolderManager")?;
        proba.varj("a Mappakezelő scanlist-betöltésére", |proba| {
            !proba.app.get_mappakezelo_betoltes()
        })?;
        proba
            .app
            .invoke_mappakezelo_mappa_valasztva(link.to_string_lossy().into_owned().into());
        proba.kattint_allapot("none");
        if proba.app.get_mappakezelo_kijelolt_allapot().as_str() != "none" {
            return Err("a linkes útvonal kizárása nem lett kijelölve".to_owned());
        }
        proba.kattint(
            proba.app.get_mappakezelo_ok_x(),
            proba.app.get_mappakezelo_ok_y(),
        );
        proba.varj("a linkes kizárás mentésére", |proba| {
            !proba.app.get_mappakezelo_nyitva()
        })?;

        let scanlista = crate::beallitas_tar::scanlista_beolvas(&proba.adatmappa);
        if !scanlista
            .excluded
            .contains(&link.to_string_lossy().into_owned())
        {
            return Err("a Mappakezelő nem a linkes útvonalat mentette kizárásként".to_owned());
        }
        if proba.oldalsavban_latszik(&proba.kizarando) {
            return Err("a mentett linkes kizárás után a mappa az oldalsávban maradt".to_owned());
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}
