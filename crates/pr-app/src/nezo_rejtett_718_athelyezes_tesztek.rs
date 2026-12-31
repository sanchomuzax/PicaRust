//! A néző Fájl menüjéből indított áthelyezés a filmszalag középső képére hat (#718).

use super::*;
use slint::platform::Key;
use slint::SharedString;

use crate::{AthelyezesAllapot, AthelyezesLap, UjMappaAllapot};

fn gepel(pad: &mut FelsosavProba, szoveg: &str) {
    let ablak = pad.proba.app.window();
    for karakter in szoveg.chars() {
        let text = SharedString::from(karakter.to_string());
        ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
        pad.proba.kezelo.utem(&pad.proba.app);
    }
}

fn felulethuseg(
    pad: &mut FelsosavProba,
    sor: (i32, String, f32, f32, f32, f32),
) -> Result<(), String> {
    let (x, y, szel, magas) = (
        sor.2.round() as u32,
        sor.3.round() as u32,
        sor.4.round() as u32,
        sor.5.round() as u32,
    );
    let referencia = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-lemezen-megkeres/picasapy-fajl-fomenu-kijelolt.png",
    )?;
    let picasapy = image::open(referencia)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let rust = pad.proba.rajzol();
    // A két menü ugyanott kezdődik; a sorok a Fájl menüben is a mért magasságban ülnek (#1000),
    // ezért a PicasaPy képéből ugyanazt a sávot kell kivágni.
    let picasapy_sor = image::imageops::crop_imm(&picasapy, x, y, szel, magas).to_image();
    let rust_sor = image::imageops::crop_imm(&rust, x, y, szel, magas).to_image();
    let elteres = crate::kepernyokep::kepek_osszevetese(&rust_sor, &picasapy_sor, 64)?;
    println!(
        "FELULETHUSEG: nezo-uj-mappaba terulet={x},{y},{szel}x{magas} kuszob=64 eltero={}/{}",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    assert!(
        elteres.eltero_pixel * 100 <= elteres.osszes_pixel * 5,
        "az Áthelyezés új mappába menüsor eltérése meghaladja az 5%-ot: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}

fn fajl_menupont_kattintas(pad: &mut FelsosavProba, menu: &Menu) -> Result<(), String> {
    let _ = pad.proba.rajzol();
    pad.proba.varj("a Fájl menücím kirajzolódik", |_| {
        menu.keres(true, "Fájl").is_some()
    })?;
    let cim = menu.keres(true, "Fájl").ok_or("nincs Fájl menücím")?;
    pad.proba.kattint(cim.2 + cim.4 / 2.0, cim.3 + cim.5 / 2.0);
    pad.proba.varj("az áthelyezés menüpont kirajzolódik", |_| {
        menu.keres(false, "Áthelyezés új mappába…").is_some()
    })?;
    let pont = menu
        .keres(false, "Áthelyezés új mappába…")
        .ok_or("nincs Áthelyezés új mappába menüpont")?;
    felulethuseg(pad, pont.clone())?;
    pad.proba.kattint(pont.2 + 12.0, pont.3 + pont.5 / 2.0);
    let _ = pad.proba.rajzol();
    pad.proba.kezelo.utem(&pad.proba.app);
    let _ = pad.proba.rajzol();
    Ok(())
}

fn athelyezes_a_nezett_celre(
    pad: &mut FelsosavProba,
    menu: &Menu,
    cel_id: usize,
    mappanev: &str,
) -> Result<(), String> {
    let forras = pad.fotok[cel_id].ut.clone();
    let uj = forras
        .parent()
        .ok_or("a képnek nincs szülőmappája")?
        .join(mappanev)
        .join(forras.file_name().ok_or("a képnek nincs neve")?);
    fajl_menupont_kattintas(pad, menu)?;
    assert_eq!(
        pad.proba.app.global::<AthelyezesAllapot>().get_lap(),
        AthelyezesLap::UjMappa,
        "a nézőből a Fájl menü nyissa meg az áthelyező ablakot"
    );
    gepel(pad, mappanev);
    assert_eq!(
        pad.proba.app.global::<UjMappaAllapot>().get_nev(),
        mappanev,
        "az új mappa neve a mezőbe került"
    );
    pad.proba.billentyu(Key::Return);
    pad.proba
        .varj(
            "a filmszalag középső képe az új mappába kerül",
            |_| uj.is_file() && !forras.exists(),
        )
        .map_err(|hiba| {
            let mappa = forras.parent().unwrap_or_else(|| std::path::Path::new("."));
            let tartalom = std::fs::read_dir(mappa)
                .ok()
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
                .map(|elem| elem.file_name().to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            format!(
                "{hiba}; forrás={}, cél={}, mappatartalom={tartalom:?}",
                forras.display(),
                uj.display()
            )
        })?;
    Ok(())
}

#[test]
fn a_nezobol_uj_mappaba_a_lathato_filmszalagkep_kerul() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut lathato = FelsosavProba::uj("718-athelyez-nezo-lathato")?;
        lathato.kovetkezo(1)?;
        assert_eq!(
            lathato.proba.kezelo.kijeloles.kijelolt(),
            &[0],
            "a rács kijelölése eltér a nézett képtől"
        );
        let menu = Menu::bekot(&lathato);
        athelyezes_a_nezett_celre(&mut lathato, &menu, 1, "nezo-lathato")?;
        assert!(
            lathato.fotok[0].ut.is_file(),
            "a rács kijelölt képe maradjon"
        );
        Ok(())
    })
}

#[test]
fn a_nezobol_uj_mappaba_a_rejtett_kep_filmszalagbeli_helyettesitoje_kerul() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut rejtett = FelsosavProba::uj("718-athelyez-nezo-rejtett")?;
        let menu = Menu::bekot(&rejtett);
        super::rejtve_es_latszik(&mut rejtett, &[2]);
        rejtett.kovetkezo(1)?;
        rejtett.kovetkezo(2)?;
        menu.rejtett_kepek(&mut rejtett)?;
        assert_eq!(
            rejtett.proba.kezelo.allapot.borrow().nezo_celkep_ut(),
            Some(rejtett.fotok[3].ut.clone()),
            "rejtett nézett kép mellett a filmszalag helyettesítője a cél"
        );
        athelyezes_a_nezett_celre(&mut rejtett, &menu, 3, "nezo-rejtett")?;
        assert!(
            rejtett.fotok[0].ut.is_file(),
            "a rács kijelölt képe maradjon"
        );
        assert!(rejtett.fotok[2].ut.is_file(), "a rejtett nagy kép maradjon");
        Ok(())
    })
}
