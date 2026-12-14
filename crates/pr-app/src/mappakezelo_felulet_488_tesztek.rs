//! A linkes kizárás indulási, betöltési és mentési regressziói (#488).

#[cfg(unix)]
#[path = "mappakezelo_felulet_488_meres.rs"]
mod meres;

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
        if !proba.oldalsavban_latszik(&proba.megse_mappa)
            || !proba.oldalsavban_latszik(&proba.gyoker)
        {
            return Err(
                "a kizáratlan testvérmappa vagy a képtárgyökér eltűnt az oldalsávból".to_owned(),
            );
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
        proba.indulo_beolvasas()?;
        let link = proba.ideiglenes.join("regi-kizaras-link");
        let scanlista = crate::beallitas_tar::scanlista_beolvas(&proba.adatmappa);
        if !scanlista
            .excluded
            .contains(&link.to_string_lossy().into_owned())
        {
            return Err("a próba indulás előtt nem írta meg a linkes kizárást".to_owned());
        }
        proba.varj("az induló mappák betöltésére", |proba| {
            proba.oldalsavban_latszik(&proba.megse_mappa)
                && proba.oldalsavban_latszik(&proba.gyoker)
        })?;
        if !proba.oldalsavban_latszik(&proba.megse_mappa) {
            return Err("a kizáratlan testvérmappa nem jelent meg induláskor".to_owned());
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
        if !proba.oldalsavban_latszik(&proba.megse_mappa)
            || !proba.oldalsavban_latszik(&proba.gyoker)
        {
            return Err(
                "a Mappakezelő megnyitása után eltűnt a testvérmappa vagy a képtárgyökér"
                    .to_owned(),
            );
        }
        proba.app.invoke_mappakezelo_mappa_valasztva(
            proba.kizarando.to_string_lossy().into_owned().into(),
        );
        if proba.app.get_mappakezelo_kijelolt_allapot().as_str() != "none" {
            return Err("a fában a linkesen kizárt mappa nem kizárt állapotú".to_owned());
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}

#[cfg(unix)]
#[test]
fn a_mentes_utan_beolvasott_kulso_mappa_kihagyja_a_linkes_kizarast() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    thread::spawn(|| {
        let mut proba = Proba::uj(680)?;
        let uj_kulso = proba.kulso.join("uj-kulso-mappa");
        let kizarando = uj_kulso.join("kizarando");
        let lathato = uj_kulso.join("lathato");
        fs::create_dir_all(&kizarando).map_err(|hiba| hiba.to_string())?;
        fs::create_dir_all(&lathato).map_err(|hiba| hiba.to_string())?;
        fs::write(kizarando.join("kizart.jpg"), b"kep").map_err(|hiba| hiba.to_string())?;
        fs::write(lathato.join("lathato.jpg"), b"kep").map_err(|hiba| hiba.to_string())?;
        let link = proba.ideiglenes.join("regi-kizaras-link");
        symlink(&kizarando, &link).map_err(|hiba| hiba.to_string())?;

        proba.menubol_megnyit(6, "menuToolsFolderManager")?;
        proba.varj("a Mappakezelő scanlist-betöltésére", |proba| {
            !proba.app.get_mappakezelo_betoltes()
        })?;
        proba
            .app
            .invoke_mappakezelo_mappa_valasztva(link.to_string_lossy().into_owned().into());
        proba.kattint_allapot("none");
        if proba.app.get_mappakezelo_kijelolt_allapot().as_str() != "none" {
            return Err("a linkes kizárás nem lett kijelölve".to_owned());
        }
        proba
            .app
            .invoke_mappakezelo_mappa_valasztva(uj_kulso.to_string_lossy().into_owned().into());
        proba.kattint_allapot("always");
        if proba.app.get_mappakezelo_kijelolt_allapot().as_str() != "always" {
            return Err("az új külső mappa figyelése nem lett kijelölve".to_owned());
        }
        proba.kattint(
            proba.app.get_mappakezelo_ok_x(),
            proba.app.get_mappakezelo_ok_y(),
        );
        proba.varj("a Mappakezelő mentésére", |proba| {
            !proba.app.get_mappakezelo_nyitva()
        })?;
        proba.varj("az új külső mappa beolvasására", |proba| {
            proba.oldalsavban_latszik(&lathato)
        })?;

        if !proba.oldalsavban_latszik(&lathato) {
            return Err("a kizáratlan külső testvérmappa nem olvasódott be".to_owned());
        }
        if !proba.oldalsavban_latszik(&proba.megse_mappa)
            || !proba.oldalsavban_latszik(&proba.gyoker)
        {
            return Err(
                "a külső mappa beolvasása után eltűnt a belső testvérmappa vagy a képtárgyökér"
                    .to_owned(),
            );
        }
        if proba.oldalsavban_latszik(&kizarando) {
            return Err("a linkes kizárású külső mappa is beolvasódott".to_owned());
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
        if !proba.oldalsavban_latszik(&proba.megse_mappa)
            || !proba.oldalsavban_latszik(&proba.gyoker)
        {
            return Err(
                "a mentési próba induló oldalsávjából hiányzik a pozitív kontroll".to_owned(),
            );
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
        if !proba.oldalsavban_latszik(&proba.megse_mappa)
            || !proba.oldalsavban_latszik(&proba.gyoker)
        {
            return Err(
                "a mentett linkes kizárás után eltűnt a testvérmappa vagy a képtárgyökér"
                    .to_owned(),
            );
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}
