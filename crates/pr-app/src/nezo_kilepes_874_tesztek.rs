//! A néző egykattintásos kilépése valódi egéreseményekkel (#874, PicasaPy `viewerPanArea` és
//! `VideoExitGestureArea`).

use std::fs;
use std::time::Duration;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};

use super::beallitasok_874_kornyezet::{Kornyezet, SZELESSEG};
use super::beallitasok_felulet_tesztek::{
    kattint, ures_rendszer_mappak, varj_ini_feltetelre, DialogGeometria,
};
use super::bekot_kezelo;
use crate::beallitas_tar;
use crate::felulet::Kezelo;
use crate::felulet_generalt::{
    BeallitasokAllapot, KetkepAllapot, MenuAllapot, SzovegAllapot, VagasAllapot,
};
use crate::menusor_felulet::bekot as menu_bekot;
use crate::ures_allapot::tesztek::{probaablak, ProbaOra};

const ALLOKEP: usize = 0;
const VIDEO: usize = 2;
/// A képterület közepe 1000x680-as ablakban (`nezo_szerkeszto.slint` elrendezése).
const KOZEP: (f32, f32) = (640.0, 317.0);
const MELLETTE: (f32, f32) = (680.0, 317.0);
/// A négyzetes kép (412..868) melletti sáv.
const SAV: (f32, f32) = (330.0, 317.0);

/// Egy álló- és egy videófájl, bekapcsolt egykattintásos kilépéssel.
fn kornyezet(nev: &str) -> Result<Kornyezet, String> {
    let mut p = Kornyezet::uj(nev)?;
    let album = p.keptar.join("Album");
    fs::create_dir_all(&album).map_err(|h| h.to_string())?;
    image::RgbImage::from_pixel(8, 8, image::Rgb([120, 140, 160]))
        .save_with_format(album.join("a.png"), image::ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    image::RgbImage::from_pixel(8, 8, image::Rgb([160, 140, 120]))
        .save_with_format(album.join("a2.png"), image::ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    fs::write(album.join("b.mp4"), b"mp4").map_err(|h| h.to_string())?;
    let mappak = pr_scan::fa_beolvas(&p.keptar);
    p.kezelo.teszt_betolt_figyelo_nelkul(&p.app, mappak)?;
    p.app.set_nezo_egy_kattintas_kilepes(true);
    Ok(p)
}

fn nezot_nyit(p: &mut Kornyezet, sorszam: usize) {
    assert!(p.kezelo.nyiss_nezot(&p.app, sorszam));
    p.rajzol();
}

fn mozdit(p: &Kornyezet, (x, y): (f32, f32)) {
    p.ablak.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

fn lenyom(p: &Kornyezet, (x, y): (f32, f32), button: PointerEventButton) {
    mozdit(p, (x, y));
    p.ablak.dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button,
    });
}

fn felenged(p: &Kornyezet, (x, y): (f32, f32), button: PointerEventButton) {
    p.ablak.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button,
    });
}

/// Az időzítőket a megadott idővel előrébb viszi, majd a felület eseményeit feldolgozza.
fn telik(p: &mut Kornyezet, ms: u64) {
    ProbaOra::megallit().leptet(Duration::from_millis(ms));
    p.kezelo.utem(&p.app);
}

#[test]
fn videon_bekapcsolva_mar_a_bal_gomb_lenyomasa_kilep_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-video")?;
    nezot_nyit(&mut p, VIDEO);
    assert!(p.app.get_nezo_aktualis_video());

    lenyom(&p, KOZEP, PointerEventButton::Left);
    p.kezelo.utem(&p.app);
    assert!(
        !p.app.get_nezo_nyitva(),
        "videón a lenyomás még nem zárta be a nézőt"
    );
    felenged(&p, KOZEP, PointerEventButton::Left);
    // a felengedés egy későbbi kilépést sem indít
    telik(&mut p, 600);

    // a jobb gomb a helyi menüé; utoljára, mert a megnyíló menü elfogná a következő kattintást
    nezot_nyit(&mut p, VIDEO);
    lenyom(&p, KOZEP, PointerEventButton::Right);
    felenged(&p, KOZEP, PointerEventButton::Right);
    telik(&mut p, 600);
    assert!(p.app.get_nezo_nyitva(), "a jobb gomb bezárta a videót");
    Ok(())
}

#[test]
fn az_egy_kattintas_a_beallitott_dupla_kattintasi_idot_varja_ki_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-ido")?;
    p.app.set_nezo_dupla_kattintas_ido(900);
    nezot_nyit(&mut p, ALLOKEP);
    {
        let ora = ProbaOra::megallit();
        kattint(&p.ablak, KOZEP);
        ora.leptet(Duration::from_millis(600));
    }
    p.kezelo.utem(&p.app);
    assert!(
        p.app.get_nezo_nyitva(),
        "a 900 ms-os dupla kattintási idő előtt bezárta a nézőt"
    );
    telik(&mut p, 400);
    assert!(!p.app.get_nezo_nyitva(), "az idő lejárta után sem zárt be");
    Ok(())
}

#[test]
fn a_dupla_kattintas_a_masodik_felengedeskor_zar_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-dupla")?;
    nezot_nyit(&mut p, ALLOKEP);
    kattint(&p.ablak, KOZEP);
    lenyom(&p, KOZEP, PointerEventButton::Left);
    p.kezelo.utem(&p.app);
    assert!(p.app.get_nezo_nyitva(), "a második lenyomás már bezárt");
    felenged(&p, KOZEP, PointerEventButton::Left);
    p.kezelo.utem(&p.app);
    assert!(!p.app.get_nezo_nyitva());
    Ok(())
}

#[test]
fn a_megszakadt_masodik_lenyomas_jelzoje_nem_ragad_be_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-beragad")?;
    nezot_nyit(&mut p, ALLOKEP);
    kattint(&p.ablak, KOZEP);
    lenyom(&p, KOZEP, PointerEventButton::Left);
    // az egér elhagyja az ablakot: a lenyomás felengedés nélkül szakad meg
    p.ablak.dispatch_event(WindowEvent::PointerExited);
    telik(&mut p, 900);
    assert!(p.app.get_nezo_nyitva());

    kattint(&p.ablak, KOZEP);
    p.kezelo.utem(&p.app);
    assert!(
        p.app.get_nezo_nyitva(),
        "a beragadt jelző a következő egyes kattintást azonnali kilépésnek vette"
    );
    telik(&mut p, 600);
    assert!(
        !p.app.get_nezo_nyitva(),
        "a következő egyes kattintás a várakozás után sem zárt be"
    );
    Ok(())
}

#[test]
fn huzas_utan_a_nezo_nyitva_marad_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-huzas")?;
    nezot_nyit(&mut p, ALLOKEP);
    for vegpont in [MELLETTE, KOZEP] {
        lenyom(&p, KOZEP, PointerEventButton::Left);
        mozdit(&p, MELLETTE);
        mozdit(&p, vegpont);
        felenged(&p, vegpont, PointerEventButton::Left);
        telik(&mut p, 900);
        assert!(
            p.app.get_nezo_nyitva(),
            "a {vegpont:?} pontig tartó húzás bezárta a nézőt"
        );
    }
    Ok(())
}

#[test]
fn a_szerkesztoeszkozok_alatt_a_kepre_kattintas_nem_lep_ki_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-eszkozok")?;
    for (eszkoz, muvelet) in [
        ("crop", "crop-enter"),
        ("tilt", "tilt-enter"),
        ("retouch", "retouch"),
        ("text", "text"),
        ("redeye", "redeye-enter"),
    ] {
        nezot_nyit(&mut p, ALLOKEP);
        // a kép betöltése a szerkesztő állapotát is felülírja: előbb megvárjuk
        p.porget(Duration::from_millis(500));
        p.app.invoke_szerkeszto_esemeny(muvelet.into(), 0.0);
        p.porget(Duration::from_millis(500));
        p.rajzol();
        kattint(&p.ablak, KOZEP);
        telik(&mut p, 900);
        assert!(p.app.get_nezo_nyitva(), "{eszkoz}: az egy kattintás zárt");
        assert_eq!(
            p.app.get_szerkeszto_allapot().aktiv_eszkoz,
            eszkoz,
            "az eszköz a próba közben bezárult"
        );
        // a PicasaPy-ban is csak a Vágás és a Kiegyenesítés alatt marad nyitva dupla kattintásra
        if matches!(eszkoz, "crop" | "tilt") {
            kattint(&p.ablak, KOZEP);
            kattint(&p.ablak, KOZEP);
            telik(&mut p, 900);
            assert!(p.app.get_nezo_nyitva(), "{eszkoz}: a dupla kattintás zárt");
        }
    }
    Ok(())
}

/// A mért PicasaPy-eredmény: `referencia/picasapy-eszkoz-mellekattintas-874/meres.txt`.
#[test]
fn a_kep_melletti_sav_a_szoveg_eszkozbol_kilep_a_vagasbol_nem_874() -> Result<(), String> {
    let meres_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-eszkoz-mellekattintas-874/meres.txt",
    )?;
    let meres = fs::read_to_string(&meres_ut).map_err(|h| h.to_string())?;
    let mut p = kornyezet("kilepes-sav")?;
    let mut kapott = Vec::new();
    for (bekapcsolva, nev, eszkoz, muvelet) in [
        (true, "szoveg", "text", "text"),
        (true, "vagas", "crop", "crop-enter"),
        (false, "szoveg", "text", "text"),
        (false, "vagas", "crop", "crop-enter"),
    ] {
        p.app.set_nezo_egy_kattintas_kilepes(bekapcsolva);
        nezot_nyit(&mut p, ALLOKEP);
        p.porget(Duration::from_millis(500));
        p.app.invoke_szerkeszto_esemeny(muvelet.into(), 0.0);
        p.porget(Duration::from_millis(500));
        p.rajzol();
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, eszkoz);
        {
            let ora = ProbaOra::megallit();
            kattint(&p.ablak, SAV);
            ora.leptet(Duration::from_millis(200));
        }
        p.kezelo.utem(&p.app);
        assert!(
            p.app.get_nezo_nyitva(),
            "{eszkoz}: a dupla kattintási idő előtt zárt"
        );
        let sor_elotte = |p: &Kornyezet, allapot: &str| {
            let aktiv = p.app.get_szerkeszto_allapot().aktiv_eszkoz;
            format!(
                "eset={nev}-egykattintas-{}-{allapot} nezo_nyitva={} szoveg={} vagas={}",
                usize::from(bekapcsolva),
                usize::from(p.app.get_nezo_nyitva()),
                usize::from(aktiv == "text"),
                usize::from(aktiv == "crop"),
            )
        };
        kapott.push(sor_elotte(&p, "elotte"));
        telik(&mut p, 900);
        kapott.push(sor_elotte(&p, "utana"));
    }
    assert_eq!(kapott.join("\n") + "\n", meres);
    Ok(())
}

#[test]
fn a_video_dupla_kattintasa_a_rendszer_idejet_koveti_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-video-dupla")?;
    p.app.set_nezo_egy_kattintas_kilepes(false);
    // a rendszer ideje, a két lenyomás közti szünet, és hogy ez dupla kattintás-e
    for (rendszer_ms, szunet_ms, dupla) in [(900, 700, true), (900, 1000, false), (200, 300, false)]
    {
        p.app.set_nezo_dupla_kattintas_ido(rendszer_ms);
        nezot_nyit(&mut p, VIDEO);
        {
            let ora = ProbaOra::megallit();
            kattint(&p.ablak, KOZEP);
            ora.leptet(Duration::from_millis(szunet_ms));
            lenyom(&p, KOZEP, PointerEventButton::Left);
        }
        p.kezelo.utem(&p.app);
        assert_eq!(
            p.app.get_nezo_nyitva(),
            !dupla,
            "{rendszer_ms} ms-os rendszeridő, {szunet_ms} ms szünet"
        );
        felenged(&p, KOZEP, PointerEventButton::Left);
        telik(&mut p, 1500);
    }
    Ok(())
}

/// Az azonos helyen adott második kattintás azonnal zár, a távolabbi új várakozást indít.
#[test]
fn a_savon_a_tavoli_masodik_kattintas_ujrainditja_a_varakozast_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-sav-dupla")?;
    for (masodik, azonnal) in [(SAV, true), ((SAV.0, SAV.1 + 60.0), false)] {
        nezot_nyit(&mut p, ALLOKEP);
        p.porget(Duration::from_millis(500));
        p.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
        p.porget(Duration::from_millis(500));
        p.rajzol();
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "text");
        {
            let ora = ProbaOra::megallit();
            kattint(&p.ablak, SAV);
            ora.tovabb(Duration::from_millis(300));
            kattint(&p.ablak, masodik);
            // az első kattintástól 600, a másodiktól 300 ezredmásodperc
            ora.leptet(Duration::from_millis(300));
        }
        p.kezelo.utem(&p.app);
        assert_eq!(!p.app.get_nezo_nyitva(), azonnal, "{masodik:?}");
        telik(&mut p, 900);
        assert!(
            !p.app.get_nezo_nyitva(),
            "{masodik:?}: a várakozás után sem zárt"
        );
    }
    Ok(())
}

/// A négyzetes állókép bal széle, közepe és a mellette lévő sáv közepe a jelenlegi ablakméretből.
fn nezo_pontok(p: &Kornyezet) -> ((f32, f32), (f32, f32), f32) {
    let ter_szel = p.app.get_nezo_kepterulet_szel();
    let ter_mag = p.app.get_nezo_kepterulet_mag();
    let menu_mag = p.app.global::<MenuAllapot>().get_magassag();
    let bal_szel = 294.0 + (ter_szel - ter_mag) / 2.0;
    let kozep_y = menu_mag + 60.0 + ter_mag / 2.0;
    let sav_x = 294.0 + (bal_szel - 294.0) / 2.0;
    (
        (sav_x, kozep_y),
        (294.0 + ter_szel / 2.0, kozep_y),
        bal_szel,
    )
}

fn szoveg_eszkoz_nyit(p: &mut Kornyezet) {
    p.porget(Duration::from_millis(500));
    p.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
    p.porget(Duration::from_millis(500));
    p.rajzol();
    assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "text");
}

#[test]
fn kep_es_sav_kozos_elso_kattintas_es_regi_savpont_nem_zar_1098() -> Result<(), String> {
    let mut p = kornyezet("kozos-pont-1098")?;
    let (sav, kozep, bal_szel) = nezo_pontok(&p);
    let kep_szel = (bal_szel + 2.0, kozep.1);
    let sav_szel = (bal_szel - 2.0, kozep.1);

    // 1. Kép (Szöveg nélkül) -> közeli sáv (Szöveg nyitva): dupla kattintásként zár a felengedéskor
    nezot_nyit(&mut p, ALLOKEP);
    p.porget(Duration::from_millis(500));
    {
        let ora = ProbaOra::megallit();
        kattint(&p.ablak, kep_szel);
        ora.tovabb(Duration::from_millis(100));
        p.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
        p.kezelo.utem(&p.app);
        ora.tovabb(Duration::from_millis(100));
        lenyom(&p, sav_szel, PointerEventButton::Left);
        p.kezelo.utem(&p.app);
        assert!(p.app.get_nezo_nyitva(), "kép->sáv: lenyomáskor már zárt");
        felenged(&p, sav_szel, PointerEventButton::Left);
    }
    p.kezelo.utem(&p.app);
    assert!(
        !p.app.get_nezo_nyitva(),
        "kép->sáv közeli kattintás nem zárt"
    );

    // 2. Sáv (Szöveg nyitva) -> közeli kép (Szöveg bezárva): dupla kattintásként zár
    nezot_nyit(&mut p, ALLOKEP);
    szoveg_eszkoz_nyit(&mut p);
    {
        let ora = ProbaOra::megallit();
        kattint(&p.ablak, sav_szel);
        ora.tovabb(Duration::from_millis(100));
        p.app.invoke_szerkeszto_esemeny("text-cancel".into(), 0.0);
        p.kezelo.utem(&p.app);
        ora.tovabb(Duration::from_millis(100));
        lenyom(&p, kep_szel, PointerEventButton::Left);
        p.kezelo.utem(&p.app);
        assert!(p.app.get_nezo_nyitva(), "sáv->kép: lenyomáskor már zárt");
        felenged(&p, kep_szel, PointerEventButton::Left);
    }
    p.kezelo.utem(&p.app);
    assert!(
        !p.app.get_nezo_nyitva(),
        "sáv->kép közeli kattintás nem zárt"
    );

    // 3. Régi sávkattintás pontja távoli képkattintás után nem ad azonnali zárást
    nezot_nyit(&mut p, ALLOKEP);
    szoveg_eszkoz_nyit(&mut p);
    {
        let ora = ProbaOra::megallit();
        kattint(&p.ablak, sav);
        ora.tovabb(Duration::from_millis(150));
        p.app.invoke_szerkeszto_esemeny("text-cancel".into(), 0.0);
        p.kezelo.utem(&p.app);
        // távoli kattintás a képen: az új első-kattintás pont már a kép közepe
        kattint(&p.ablak, kozep);
        ora.tovabb(Duration::from_millis(150));
        p.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
        p.kezelo.utem(&p.app);
        kattint(&p.ablak, sav);
        ora.leptet(Duration::from_millis(200));
    }
    p.kezelo.utem(&p.app);
    assert!(
        p.app.get_nezo_nyitva(),
        "a régi sávkattintás pontja azonnali zárást adott"
    );
    telik(&mut p, 400);
    assert!(!p.app.get_nezo_nyitva(), "a későbbi időzítő sem zárt be");
    Ok(())
}

#[test]
fn a_dupla_kattintas_tavolsagi_hataranak_mindket_oldala_1098() -> Result<(), String> {
    let mut p = kornyezet("tavolsag-hatar-1098")?;
    assert_eq!(
        p.app.get_nezo_dupla_kattintas_tavolsag(),
        5.0,
        "a Qt alapértelmezett mouseDoubleClickDistance értéke 5 px"
    );
    let (sav, kozep, _) = nezo_pontok(&p);
    for tavolsag in [5.0_f32, 7.0] {
        p.app.set_nezo_dupla_kattintas_tavolsag(tavolsag);
        for (nyit_szoveg, alap) in [(true, sav), (false, kozep)] {
            for (eltolas, dupla) in [(tavolsag, true), (tavolsag + 1.0, false)] {
                nezot_nyit(&mut p, ALLOKEP);
                if nyit_szoveg {
                    szoveg_eszkoz_nyit(&mut p);
                } else {
                    p.porget(Duration::from_millis(500));
                }
                let masodik = (alap.0 + eltolas, alap.1);
                {
                    let ora = ProbaOra::megallit();
                    kattint(&p.ablak, alap);
                    ora.tovabb(Duration::from_millis(150));
                    lenyom(&p, masodik, PointerEventButton::Left);
                    p.kezelo.utem(&p.app);
                    assert!(p.app.get_nezo_nyitva(), "lenyomáskor nem zárhat");
                    felenged(&p, masodik, PointerEventButton::Left);
                    ora.leptet(Duration::from_millis(280));
                }
                p.kezelo.utem(&p.app);
                assert_eq!(
                    !p.app.get_nezo_nyitva(),
                    dupla,
                    "tavolsag={tavolsag}px, szoveg={nyit_szoveg}, eltolas={eltolas}px: határ rossz oldalon"
                );
                telik(&mut p, 400);
                assert!(
                    !p.app.get_nezo_nyitva(),
                    "a második kattintás ideje után sem zárt"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn a_beallitasablak_kapcsoloja_szovegnel_hat_es_ujrainditas_utan_is_megmarad_1098(
) -> Result<(), String> {
    let mut p = kornyezet("beallitas-kapcsolo-1098")?;
    p.app.set_nezo_egy_kattintas_kilepes(false);
    let gyorstar = p.gyorstar.clone();

    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    assert!(!p.app.global::<BeallitasokAllapot>().get_p_egy_kattintas());
    kattint(&p.ablak, geo.jelolo(54.0));
    kattint(&p.ablak, geo.ok());
    p.kezelo.utem(&p.app);
    varj_ini_feltetelre(&gyorstar, "view/singleClickExit mentése", |ut| {
        beallitas_tar::ertek(ut, beallitas_tar::KULCS_EGY_KATTINTAS_KILEPES).as_deref()
            == Some("true")
    })?;

    for magassag in [675_u32, 680, 685] {
        p.ablak.set_size(PhysicalSize::new(SZELESSEG, magassag));
        nezot_nyit(&mut p, ALLOKEP);
        szoveg_eszkoz_nyit(&mut p);
        let (sav, _, _) = nezo_pontok(&p);
        kattint(&p.ablak, sav);
        telik(&mut p, 600);
        assert!(
            !p.app.get_nezo_nyitva(),
            "magassag={magassag}: beállításablak után a sávkattintás nem zárt"
        );
    }

    let Kornyezet {
        munka,
        keptar,
        gyorstar,
        ablak,
        app,
        kezelo,
        orzo,
    } = p;
    drop((ablak, app, kezelo, orzo));
    std::thread::spawn(move || -> Result<(), String> {
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(SZELESSEG, 680));
        let kezelo = Kezelo::teszt_uj(
            &app,
            keptar.clone(),
            gyorstar.clone(),
            ures_rendszer_mappak(),
            Vec::new(),
        );
        menu_bekot(&app);
        let orzo = bekot_kezelo(&app, &kezelo);
        let mut p2 = Kornyezet {
            munka,
            keptar,
            gyorstar,
            ablak,
            app,
            kezelo,
            orzo,
        };
        let mappak = pr_scan::fa_beolvas(&p2.keptar);
        p2.kezelo.teszt_betolt_figyelo_nelkul(&p2.app, mappak)?;
        assert!(
            p2.app.get_nezo_egy_kattintas_kilepes(),
            "újraindítás után az egykattintásos kilépés nem maradt bekapcsolva"
        );
        nezot_nyit(&mut p2, ALLOKEP);
        szoveg_eszkoz_nyit(&mut p2);
        let (sav, _, _) = nezo_pontok(&p2);
        kattint(&p2.ablak, sav);
        telik(&mut p2, 600);
        assert!(
            !p2.app.get_nezo_nyitva(),
            "újraindítás után a sávkattintás nem lépett ki"
        );

        // Kikapcsolás a beállításablakon át
        p2.nyit();
        let geo2 = DialogGeometria::az_ablakban(&p2.ablak);
        kattint(&p2.ablak, geo2.jelolo(54.0));
        kattint(&p2.ablak, geo2.ok());
        p2.kezelo.utem(&p2.app);
        nezot_nyit(&mut p2, ALLOKEP);
        szoveg_eszkoz_nyit(&mut p2);
        let (sav, _, _) = nezo_pontok(&p2);
        kattint(&p2.ablak, sav);
        telik(&mut p2, 600);
        assert!(
            p2.app.get_nezo_nyitva(),
            "kikapcsolás után a sávkattintás bezárta a nézőt"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "újraindítási próbaszál pánikolt".to_owned())?
}

#[test]
fn kijelolt_felirat_mellett_a_savkattintas_kilep_1098() -> Result<(), String> {
    let mut p = kornyezet("kijelolt-felirat-1098")?;
    let (sav, kozep, _) = nezo_pontok(&p);
    nezot_nyit(&mut p, ALLOKEP);
    szoveg_eszkoz_nyit(&mut p);

    // Felirat elhelyezése és begépelése a képen
    kattint(&p.ablak, kozep);
    p.kezelo.utem(&p.app);
    p.rajzol();
    for kar in ["A", "b", "c"] {
        p.ablak
            .dispatch_event(WindowEvent::KeyPressed { text: kar.into() });
        p.ablak
            .dispatch_event(WindowEvent::KeyReleased { text: kar.into() });
    }
    p.kezelo.utem(&p.app);
    assert!(p.app.global::<SzovegAllapot>().get_van_hely());
    assert_eq!(p.app.global::<SzovegAllapot>().get_tartalom(), "Abc");

    // Alkalmazás után újra a Szöveg eszközben kijelöljük a mentett feliratot
    p.app.invoke_szerkeszto_esemeny("text-apply".into(), 0.0);
    p.porget(Duration::from_millis(400));
    p.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
    p.porget(Duration::from_millis(400));
    kattint(&p.ablak, kozep);
    p.kezelo.utem(&p.app);
    assert!(p.app.global::<SzovegAllapot>().get_kijelolt());

    {
        let ora = ProbaOra::megallit();
        kattint(&p.ablak, sav);
        ora.leptet(Duration::from_millis(200));
    }
    p.kezelo.utem(&p.app);
    assert!(p.app.get_nezo_nyitva(), "idő előtt nem zárhat");
    telik(&mut p, 400);
    assert!(
        !p.app.get_nezo_nyitva(),
        "kijelölt felirat mellett a sávkattintás nem zárta be a nézőt"
    );
    Ok(())
}

#[test]
fn vagas_kiegyenesites_es_ketkepes_nezet_kizarasa_1098() -> Result<(), String> {
    let mut p = kornyezet("kizarasok-1098")?;
    let (sav, kozep, _) = nezo_pontok(&p);

    // 1. Vágás: sávkattintás és dupla kattintás sem lép ki, és a vágás állapota változatlan
    nezot_nyit(&mut p, ALLOKEP);
    p.porget(Duration::from_millis(500));
    p.app.invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
    p.porget(Duration::from_millis(500));
    p.rajzol();
    lenyom(
        &p,
        (kozep.0 - 40.0, kozep.1 - 40.0),
        PointerEventButton::Left,
    );
    mozdit(&p, (kozep.0 + 40.0, kozep.1 + 40.0));
    felenged(
        &p,
        (kozep.0 + 40.0, kozep.1 + 40.0),
        PointerEventButton::Left,
    );
    p.kezelo.utem(&p.app);
    let vagas_allapot = |p: &Kornyezet| {
        let v = p.app.global::<VagasAllapot>();
        (
            v.get_sel_bal(),
            v.get_sel_felso(),
            v.get_sel_szel(),
            v.get_sel_mag(),
            v.get_sel_van(),
        )
    };
    let elotte = vagas_allapot(&p);
    assert!(elotte.4, "a vágókeret nem jött létre");
    kattint(&p.ablak, sav);
    telik(&mut p, 900);
    kattint(&p.ablak, sav);
    kattint(&p.ablak, sav);
    telik(&mut p, 900);
    assert!(p.app.get_nezo_nyitva(), "vágásnál a sávkattintás bezárt");
    assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "crop");
    let utana = vagas_allapot(&p);
    assert_eq!(
        elotte, utana,
        "vágásnál a sávkattintás megváltoztatta a vágást"
    );
    p.app.invoke_vissza();
    p.kezelo.utem(&p.app);

    // 2. Kiegyenesítés: sem egyes, sem dupla sávkattintás nem zár
    nezot_nyit(&mut p, ALLOKEP);
    p.porget(Duration::from_millis(500));
    p.app.invoke_szerkeszto_esemeny("tilt-enter".into(), 0.0);
    p.porget(Duration::from_millis(500));
    p.rajzol();
    kattint(&p.ablak, sav);
    telik(&mut p, 900);
    kattint(&p.ablak, sav);
    kattint(&p.ablak, sav);
    telik(&mut p, 900);
    assert!(
        p.app.get_nezo_nyitva(),
        "kiegyenesítésnél a sávkattintás bezárt"
    );
    assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "tilt");
    p.app.invoke_vissza();
    p.kezelo.utem(&p.app);

    // 3. Kétképes nézet (AB és AA) nyitott Szöveg eszközzel sem zár sávkattintásra
    let felso_sav = (
        294.0 + 100.0,
        p.app.global::<MenuAllapot>().get_magassag() + 60.0 + 15.0,
    );
    for mod_szam in [1, 2] {
        nezot_nyit(&mut p, ALLOKEP);
        p.porget(Duration::from_millis(500));
        p.app.global::<KetkepAllapot>().invoke_kerve(mod_szam);
        p.porget(Duration::from_millis(400));
        assert_eq!(p.app.global::<KetkepAllapot>().get_nezet(), mod_szam);
        p.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
        p.porget(Duration::from_millis(400));
        p.rajzol();
        kattint(&p.ablak, felso_sav);
        telik(&mut p, 900);
        kattint(&p.ablak, felso_sav);
        kattint(&p.ablak, felso_sav);
        telik(&mut p, 900);
        assert!(
            p.app.get_nezo_nyitva(),
            "kétképes nézet ({mod_szam}) alatt a sávkattintás bezárt"
        );
        p.app.global::<KetkepAllapot>().invoke_kerve(0);
        p.porget(Duration::from_millis(300));
        p.app.invoke_vissza();
        p.kezelo.utem(&p.app);
    }
    Ok(())
}
