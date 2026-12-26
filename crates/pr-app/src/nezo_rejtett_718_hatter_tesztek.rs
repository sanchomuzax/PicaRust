//! A #718 háttérváltozási próbái: a könyvtár változása közben mit mutat a néző.
//!
//! A futó PicasaPy-ban mérve (elrejtett nézett kép, háttérből érkező változás): a nagy kép akkor
//! vált a filmszalag közepén álló képre, ha annak a sorszáma eltolódik (előtte érkezik vagy tűnik
//! el kép); a mögötte történő változás nem cseréli le.

use std::path::Path;
use std::time::Duration;

use super::*;

pub(super) fn nezett_ut(proba: &Proba) -> Option<PathBuf> {
    let allapot = proba.kezelo.allapot.borrow();
    allapot
        .nezett
        .and_then(|id| allapot.fotok.get(id).map(|foto| foto.ut.clone()))
}

/// Új kép érkezik a háttérből a mappa elejére vagy végére.
pub(super) fn uj_kep_erkezik(
    pad: &mut FelsosavProba,
    nev: &str,
    elore: bool,
) -> Result<(), String> {
    let album = pad.fotok[0]
        .ut
        .parent()
        .ok_or("a próbaképnek nincs mappája")?;
    let ut = album.join(nev);
    foto_iras(
        &ut,
        &RgbImage::from_pixel(12, 8, Rgb([120, 80, 160])),
        ImageFormat::Jpeg,
    )?;
    let foto = Foto {
        meret: std::fs::metadata(&ut)
            .map_err(|hiba| hiba.to_string())?
            .len(),
        ut: ut.clone(),
        mtime_ns: 0,
    };
    let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
    let hely = if elore { 0 } else { mappak[0].fotok.len() };
    mappak[0].fotok.insert(hely, foto);
    pad.proba.kezelo.valtozasok_erkeztek(
        &pad.proba.app,
        pr_scan::Valtozasok {
            uj_kepek: vec![ut],
            ..Default::default()
        },
        mappak,
    );
    Ok(())
}

/// A kép a háttérben törlődik.
pub(super) fn kep_torlodik(pad: &mut FelsosavProba, ut: &Path) -> Result<(), String> {
    std::fs::remove_file(ut).map_err(|hiba| hiba.to_string())?;
    let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[0].fotok.retain(|foto| foto.ut != ut);
    pad.proba.kezelo.valtozasok_erkeztek(
        &pad.proba.app,
        pr_scan::Valtozasok {
            megszunt_kepek: vec![ut.to_path_buf()],
            ..Default::default()
        },
        mappak,
    );
    Ok(())
}

/// A 2-es kép a nézett, majd a Rejtett képek kikapcsolása után a sáv közepén a 3-as áll.
pub(super) fn rejtett_nezett_kep(pad: &mut FelsosavProba) -> Result<RgbImage, String> {
    rejtve_es_latszik(pad, &[2]);
    let menu = Menu::bekot(pad);
    pad.kovetkezo(1)?;
    pad.kovetkezo(2)?;
    menu.rejtett_kepek(pad)?;
    pad.proba.varj("a sáv közepére a 3. kép lép", |proba| {
        proba
            .app
            .get_nezo_filmszalag()
            .row_data(3)
            .is_some_and(|c| c.id == 3)
    })?;
    varj_szerkesztot(pad)?;
    Ok(nagy_kep_resz(pad))
}

/// Megvárja, hogy a nagy kép a megadott fotó legyen, betöltött képpel.
pub(super) fn varj_nagy_kepre(pad: &mut FelsosavProba, ut: &Path) -> Result<(), String> {
    let cim = ut.display().to_string();
    pad.proba
        .varj("a nagy kép a sáv közepén állóra vált", |proba| {
            proba.app.get_nezo_cim() == cim.as_str() && proba.app.get_nezo_kep().size().width > 0
        })
}

#[test]
fn hatterben_elotte_erkezo_kepnel_a_rejtett_nezett_kep_helyere_lep() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-hatter-erkezo")?;
        let nagy = rejtett_nezett_kep(&mut pad)?;
        let rejtett = pad.fotok[2].ut.clone();
        let kozepso = pad.fotok[3].ut.clone();

        // a sáv közepén álló kép mögé érkező kép nem váltja le a nagy képet
        uj_kep_erkezik(&mut pad, "kep-9.jpg", false)?;
        pad.idofuttatas(Duration::from_millis(200));
        assert_eq!(nezett_ut(&pad.proba), Some(rejtett));
        assert_eq!(nagy_kep_resz(&mut pad), nagy);

        // elé érkezve a sorszám eltolódik: a nagy kép a sáv közepén állóra vált
        uj_kep_erkezik(&mut pad, "kep-00.jpg", true)?;
        assert_eq!(nezett_ut(&pad.proba), Some(kozepso.clone()));
        varj_nagy_kepre(&mut pad, &kozepso)?;
        assert_ne!(nagy_kep_resz(&mut pad), nagy);
        Ok(())
    })
}

#[test]
fn hatterben_elotte_torolt_kepnel_a_rejtett_nezett_kep_helyere_lep() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-hatter-torolt")?;
        let nagy = rejtett_nezett_kep(&mut pad)?;
        let rejtett = pad.fotok[2].ut.clone();
        let kozepso = pad.fotok[3].ut.clone();
        let (elso, utolso) = (pad.fotok[0].ut.clone(), pad.fotok[4].ut.clone());

        kep_torlodik(&mut pad, &utolso)?;
        pad.idofuttatas(Duration::from_millis(200));
        assert_eq!(nezett_ut(&pad.proba), Some(rejtett));
        assert_eq!(nagy_kep_resz(&mut pad), nagy);

        kep_torlodik(&mut pad, &elso)?;
        assert_eq!(nezett_ut(&pad.proba), Some(kozepso.clone()));
        varj_nagy_kepre(&mut pad, &kozepso)?;
        assert_ne!(nagy_kep_resz(&mut pad), nagy);
        Ok(())
    })
}

#[test]
fn hatterben_elotte_elrejtett_kepnel_a_rejtett_nezett_kep_helyere_lep() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-hatter-rejtett-lista")?;
        let nagy = rejtett_nezett_kep(&mut pad)?;
        let kozepso = pad.fotok[3].ut.clone();
        let rejtettek: HashSet<PathBuf> = [0, 2]
            .into_iter()
            .map(|id| pad.fotok[id].ut.clone())
            .collect();

        // a háttérből érkező rejtett-lista a sáv elé eső képet is elveszi
        pad.proba
            .kezelo
            .racs_rejtett_adatai(&pad.proba.app, rejtettek.clone(), rejtettek);

        assert_eq!(nezett_ut(&pad.proba), Some(kozepso.clone()));
        varj_nagy_kepre(&mut pad, &kozepso)?;
        assert_ne!(nagy_kep_resz(&mut pad), nagy);
        Ok(())
    })
}

/// Látható kép nélkül a filmszalag üres, a PicasaPy pedig a törölt nagy képet tartja.
fn ures_a_filmszalag(pad: &mut FelsosavProba, cim: &str, nagy: &RgbImage) {
    assert!(
        pad.cella_idk().iter().all(|&id| id < 0),
        "a filmszalag kiürült",
    );
    assert_eq!(pad.proba.app.get_nezo_cim().as_str(), cim);
    assert_eq!(nagy_kep_resz(pad), *nagy);
}

#[test]
fn kulso_torles_utan_uj_latszo_kep_nem_nyilik_meg_magatol() -> Result<(), String> {
    for magassag in [675_u32, 680, 685] {
        nagy_vermu_proba(move || {
            let mut pad = FelsosavProba::uj("718-torles-uj-kep")?;
            pad.proba
                .ablak
                .set_size(slint::PhysicalSize::new(1000, magassag));
            let _ = pad.proba.rajzol();
            rejtve_es_latszik(&mut pad, &[0, 1, 2, 4]);
            pad.kovetkezo(1)?;
            pad.kovetkezo(2)?;
            pad.kovetkezo(3)?;
            let menu = Menu::bekot(&pad);
            menu.rejtett_kepek(&mut pad)?;

            let torolt = pad.fotok[3].ut.clone();
            let cim = pad.proba.app.get_nezo_cim().to_string();
            let nagy = nagy_kep_resz(&mut pad);
            kep_torlodik(&mut pad, &torolt)?;
            assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, None);
            ures_a_filmszalag(&mut pad, &cim, &nagy);

            uj_kep_erkezik(&mut pad, "kep-9.jpg", false)?;
            assert_eq!(
                pad.proba.kezelo.allapot.borrow().nezett,
                None,
                "a néző ne ugorjon magától az új kép végére",
            );
            ures_a_filmszalag(&mut pad, &cim, &nagy);
            Ok(())
        })?;
    }
    Ok(())
}
