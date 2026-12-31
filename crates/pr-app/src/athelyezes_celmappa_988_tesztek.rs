//! A beillesztés célmappája keresésben és szűrőnézetben (#988): nem látszó mappába nem kerül
//! fájl, helyette a tájékoztató ablak nyílik (PicasaPy `operationInfoDialog`).

use super::*;
use crate::felulet_generalt::{EffektusVagolapAllapot, KeresoAllapot};

const MAPPA_KELL: &str =
    "Ennek a műveletnek az elvégzéséhez ki kell jelölnie egy mappát vagy egy albumot.";

/// Kereső is fut, és megvan az index, ahogy a futó programban.
fn kereso_indul(k: &mut Kepernyo) -> Eredmeny {
    let gyorstar = k.tar.gyoker.join("gyorstar");
    k.proba.kezelo.inditsd_a_keresot(&k.proba.app, &gyorstar);
    let lib = k.forras.parent().ok_or("nincs képtár")?.to_path_buf();
    let mappak = pr_scan::fa_beolvas_kizarasokkal(&lib, &[]);
    k.proba.kezelo.kereses.borrow_mut().mappak_valtoztak(mappak);
    k.utemek(3);
    Ok(())
}

/// Megvárja, hogy a rács a szűrt halmazt mutassa, és az pontosan ennyi képből álljon.
fn szurt_racs(k: &mut Kepernyo, db: usize) -> Eredmeny {
    k.var("a rács a találatokra szűkül", |k| {
        let allapot = k.proba.kezelo.allapot.borrow();
        allapot.szurt() && allapot.lathato_db() == db
    })?;
    k.utemek(2);
    k.rajzol();
    Ok(())
}

fn info_nyitva(k: &Kepernyo) -> bool {
    k.proba.app.global::<EffektusVagolapAllapot>().get_nyitva()
}

/// A tájékoztató ablak megnyílt a célmappa-üzenettel, és a lemezen semmi nem változott.
fn a_tajekoztato_ablak_szol_es_nem_kerul_fajl_a_mappaba(k: &mut Kepernyo) -> Eredmeny {
    k.var("a tájékoztató ablak megnyílik", info_nyitva)?;
    assert_eq!(tajekoztato_szovege(k), MAPPA_KELL);
    // a lemezművelet háttérszálon futna: adunk neki időt, hogy kiderüljön, elindult-e
    for _ in 0..25 {
        std::thread::sleep(Duration::from_millis(20));
        k.utemek(1);
    }
    assert_eq!(k.lap(), AthelyezesLap::Nincs, "nincs megerősítő ablak");
    assert!(!k.cel.join("b.jpg").exists(), "nem került fájl a mappába");
    assert_eq!(vagolap_nevek(k), ["b.jpg"], "a vágólap megmarad");
    assert_eq!(hibasav(k), "");
    Ok(())
}

fn bezarja_a_tajekoztatot(k: &mut Kepernyo) -> Eredmeny {
    let ablak = k.proba.app.window();
    let text = slint::SharedString::from(Key::Escape);
    ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
    ablak.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    k.utemek(2);
    assert!(!info_nyitva(k), "az Esc bezárja a tájékoztatót");
    Ok(())
}

#[test]
fn keresesben_a_kivalasztott_celmappaba_megerosites_nelkul_illeszt_be() -> Eredmeny {
    let mut k = kepernyo("988-celmappa-kereses")?;
    kereso_indul(&mut k)?;
    vagolapra(&mut k, "b.jpg", false)?;
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;
    // a „Tópart” felirat csak a forrásmappa „a 1.jpg” képén van: a célmappa nem látszik a
    // találatok között, de a PicasaPy-ban `currentFolder` megmarad, és kérdés nélkül beilleszt
    k.proba.kezelo.keress(&k.proba.app, "Tópart");
    szurt_racs(&mut k, 1)?;

    ctrl_billentyu(&mut k, "v");
    k.var(
        "a másolt kép kérdés nélkül a célmappába kerül",
        |_| cel.join("b.jpg").is_file(),
    )?;
    assert_eq!(
        k.lap(),
        AthelyezesLap::Nincs,
        "keresésben nincs megerősítő ablak"
    );
    assert!(!info_nyitva(&k));
    k.var("a vágólap kiürül", |k| vagolap_db(k) == 0)
}

#[test]
fn szurogombos_nezetben_a_kivalasztott_celmappaba_megerosites_nelkul_illeszt_be() -> Eredmeny {
    let mut k = kepernyo("988-celmappa-szuro")?;
    kereso_indul(&mut k)?;
    vagolapra(&mut k, "b.jpg", false)?;
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;
    // csillagos kép csak a forrásmappában van
    k.proba.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0);
    szurt_racs(&mut k, 2)?;

    menubol(&mut k, "menuEditPaste")?;
    k.var(
        "a másolt kép kérdés nélkül a célmappába kerül",
        |_| cel.join("b.jpg").is_file(),
    )?;
    assert_eq!(
        k.lap(),
        AthelyezesLap::Nincs,
        "szűrőben nincs megerősítő ablak"
    );
    assert!(!info_nyitva(&k));
    k.var("a vágólap kiürül", |k| vagolap_db(k) == 0)
}

#[test]
fn keresoben_es_szuroben_a_kivagas_ctrl_v_a_celmappaba_kerul() -> Eredmeny {
    let mut k = kepernyo("988-kereses-kivagas-ctrl-v")?;
    kereso_indul(&mut k)?;
    vagolapra(&mut k, "b.jpg", true)?;
    let forras = k.forras.clone();
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;
    k.proba.kezelo.keress(&k.proba.app, "Tópart");
    szurt_racs(&mut k, 1)?;

    ctrl_billentyu(&mut k, "v");
    k.var("a kereséses kivágás átkerül", |_| {
        cel.join("b.jpg").is_file() && !forras.join("b.jpg").exists()
    })?;
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    assert!(!info_nyitva(&k));
    k.var("a kereséses kivágás kiüríti a vágólapot", |k| {
        vagolap_db(k) == 0
    })?;

    k.proba.kezelo.keress(&k.proba.app, "");
    vagolapra(&mut k, "c.jpg", true)?;
    let forras = k.forras.clone();
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;
    k.proba.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0);
    szurt_racs(&mut k, 2)?;

    ctrl_billentyu(&mut k, "v");
    k.var("a szűrős kivágás átkerül", |_| {
        cel.join("c.jpg").is_file() && !forras.join("c.jpg").exists()
    })?;
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    assert!(!info_nyitva(&k));
    k.var("a szűrős kivágás kiüríti a vágólapot", |k| {
        vagolap_db(k) == 0
    })
}

#[test]
fn keresesben_mappa_nelkul_a_tajekoztato_ablak_nyilik() -> Eredmeny {
    let mut k = kepernyo("988-celmappa-nincs")?;
    kereso_indul(&mut k)?;
    vagolapra(&mut k, "b.jpg", false)?;
    k.proba.app.set_aktiv_mappa(-1);
    k.proba.kezelo.keress(&k.proba.app, "Tópart");
    szurt_racs(&mut k, 1)?;

    ctrl_billentyu(&mut k, "v");
    a_tajekoztato_ablak_szol_es_nem_kerul_fajl_a_mappaba(&mut k)?;
    bezarja_a_tajekoztatot(&mut k)?;
    menubol(&mut k, "menuEditPaste")?;
    a_tajekoztato_ablak_szol_es_nem_kerul_fajl_a_mappaba(&mut k)
}

/// A célmappa-üzenet ablaka a PicasaPy `operationInfoDialog` képével egyezik
/// (`celmappa_info_picasapy.py`).
#[test]
#[cfg(unix)]
fn a_celmappa_tajekoztato_ablaka_a_picasapy_kepe() -> Eredmeny {
    let mut k = kepernyo("988-celmappa-kep")?;
    vagolapra(&mut k, "b.jpg", false)?;
    k.proba.app.set_aktiv_mappa(-1);
    ctrl_billentyu(&mut k, "v");
    k.var("a tájékoztató ablak megnyílik", info_nyitva)?;
    k.utemek(3);
    let kep = pillanatkep(&k.proba)?;
    osszevet(
        "celmappa-info",
        &kep,
        (300, 284),
        "celmappa-info",
        (300, 284, 400, 112),
    )?;
    a_szovegterulet_is_egyezik(&kep)
}

/// A teljes ablakra mért 5% a hiányzó szöveget sem venné észre, ezért az üzenet területe
/// külön is mérve a betűszélek maszkolásával (legfeljebb 5% eltérés) és tömör tintapontokkal.
#[cfg(unix)]
fn a_szovegterulet_is_egyezik(kep: &image::RgbImage) -> Eredmeny {
    let ut = crate::kepernyokep::picasapy_referencia_fajl("picasapy-athelyezes/celmappa-info.png")?;
    let minta = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let mut sajat = image::imageops::crop_imm(kep, 350, 319, 316, 34).to_image();
    let ref_sav = image::imageops::crop_imm(&minta, 350, 319, 316, 34).to_image();
    let tinta = sajat
        .pixels()
        .filter(|p| {
            p.0.iter()
                .zip([0x1c, 0x1b, 0x19])
                .all(|(a, b)| a.abs_diff(b) <= 24)
        })
        .count();
    assert!(tinta >= 15, "hiányzik a szöveg a tájékoztató ablakból");
    let mut maszkolt = 0usize;
    for (x, y, p) in sajat.enumerate_pixels_mut() {
        let m = *ref_sav.get_pixel(x, y);
        let pont = slint::Rgb8Pixel::new(p.0[0], p.0[1], p.0[2]);
        let mpont = slint::Rgb8Pixel::new(m.0[0], m.0[1], m.0[2]);
        let betuszel = crate::menusor_felulet::tesztek::sajat::elsimitott_betuszel(
            pont,
            mpont,
            [0xea, 0xea, 0xea],
            [0x1c, 0x1b, 0x19],
        );
        if !p.0.iter().zip(m.0).all(|(a, b)| a.abs_diff(b) <= 64) && betuszel {
            *p = m;
            maszkolt += 1;
        }
    }
    let terulet = (sajat.width() as usize).saturating_mul(sajat.height() as usize);
    assert!(
        maszkolt * 100 <= terulet * 8,
        "a szövegsáv több mint 8%-át takarta el a betűszél-maszk: {maszkolt}/{terulet}"
    );
    let elteres = crate::kepernyokep::kepek_osszevetese(&sajat, &ref_sav, 64)?;
    let osszes = elteres.osszes_pixel - maszkolt;
    let sor = format!(
        "FELULETHUSEG: celmappa-info-szoveg terulet=350,319,316x34 kuszob=64 eltero={}/{osszes} maszkolt_pixel={maszkolt}\n",
        elteres.eltero_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    assert!(
        elteres.eltero_pixel * 20 <= osszes,
        "az üzenet területe 5% fölött: {sor}"
    );
    Ok(())
}
