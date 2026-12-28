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
fn keresesben_a_nem_latszo_mappaba_nem_illeszt_be() -> Eredmeny {
    let mut k = kepernyo("988-celmappa-kereses")?;
    kereso_indul(&mut k)?;
    vagolapra(&mut k, "b.jpg", false)?;
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;
    // a „Tópart” felirat csak a forrásmappa „a 1.jpg” képén van: a célmappa nem látszik
    k.proba.kezelo.keress(&k.proba.app, "Tópart");
    szurt_racs(&mut k, 1)?;

    ctrl_billentyu(&mut k, "v");
    a_tajekoztato_ablak_szol_es_nem_kerul_fajl_a_mappaba(&mut k)?;

    bezarja_a_tajekoztatot(&mut k)?;
    menubol(&mut k, "menuEditPaste")?;
    a_tajekoztato_ablak_szol_es_nem_kerul_fajl_a_mappaba(&mut k)
}

#[test]
fn szurogombos_nezetben_a_nem_latszo_mappaba_nem_illeszt_be() -> Eredmeny {
    let mut k = kepernyo("988-celmappa-szuro")?;
    kereso_indul(&mut k)?;
    vagolapra(&mut k, "b.jpg", false)?;
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;
    // csillagos kép csak a forrásmappában van
    k.proba.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0);
    szurt_racs(&mut k, 2)?;

    ctrl_billentyu(&mut k, "v");
    a_tajekoztato_ablak_szol_es_nem_kerul_fajl_a_mappaba(&mut k)
}

#[test]
fn szurt_nezetben_a_latszo_celmappaba_tovabbra_is_beilleszt() -> Eredmeny {
    let mut k = kepernyo("988-celmappa-latszik")?;
    ir(&k.cel.join(".picasa.ini"), b"[d.jpg]\r\nstar=yes\r\n")?;
    kereso_indul(&mut k)?;
    vagolapra(&mut k, "b.jpg", false)?;
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;
    k.proba.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0);
    szurt_racs(&mut k, 3)?;

    ctrl_billentyu(&mut k, "v");

    k.var("a beillesztés megerősítése megjelenik", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    assert!(!info_nyitva(&k));
    k.valaszol(MEGSE_GOMB);
    Ok(())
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

/// A teljes ablakra mért 5% a hiányzó szöveget sem venné észre (az 3%), ezért az üzenet
/// területe külön is mérve: rossz hellyel vagy szöveg nélkül 13% fölött van, a Slint és a Qt
/// eltérő betűköze magában 8% alatt.
#[cfg(unix)]
fn a_szovegterulet_is_egyezik(kep: &image::RgbImage) -> Eredmeny {
    let ut = crate::kepernyokep::picasapy_referencia_fajl("picasapy-athelyezes/celmappa-info.png")?;
    let minta = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let uzenet =
        |kep: &image::RgbImage| image::imageops::crop_imm(kep, 350, 319, 316, 34).to_image();
    let elteres = crate::kepernyokep::kepek_osszevetese(&uzenet(kep), &uzenet(&minta), 64)?;
    assert!(
        elteres.eltero_pixel * 12 <= elteres.osszes_pixel,
        "az üzenet területe: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}
