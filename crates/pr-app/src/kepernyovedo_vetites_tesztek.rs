//! Az Előnézet (#996): a diavetítő képernyővédő módja a kijelölt forrásokból.

use super::*;
use crate::diavetites::{DiaElem, DiavetitesModell};
use crate::HibasavAllapot;

/// Az `egy` mappában két kép van, a `ketto` mappában egy.
fn harom_kep(kezdeti: &str) -> Result<Kornyezet, String> {
    Kornyezet::felepit(kezdeti, false, &|gyoker| {
        kepfajl(&gyoker.join("egy").join("b.jpg"), [0, 0, 250])
    })
}

fn kattints_elonezetre(k: &mut Kornyezet) -> Result<(), String> {
    k.nyit()?;
    assert!(k.allapot().get_elonezet_lehet(), "az Előnézet szürke");
    let pont = k.elrendezes().elonezet();
    bal(&mut k.proba, pont);
    Ok(())
}

fn inditsd(k: &mut Kornyezet) -> Result<(), String> {
    kattints_elonezetre(k)?;
    assert!(!k.allapot().get_nyitva(), "az ablak nyitva maradt");
    k.varj("nem indult el a vetítés", |p| {
        p.app.global::<DiavetitesAllapot>().get_nyitva()
    })
}

/// A vetítés elindul, de a felület még nem rajzolódik ki.
fn inditsd_rajzolas_nelkul(k: &mut Kornyezet) -> Result<(), String> {
    k.nyit()?;
    let pont = k.elrendezes().elonezet();
    k.proba.kattint(pont.0, pont.1, &[]);
    let hatarido = Instant::now() + Duration::from_secs(20);
    while !fut(k) {
        if Instant::now() > hatarido {
            return Err("nem indult el a vetítés".to_owned());
        }
        std::thread::sleep(Duration::from_millis(10));
        slint::platform::update_timers_and_animations();
        k.proba.kezelo.utem(&k.proba.app);
    }
    Ok(())
}

/// Az élesítő időzítő valódi idővel jár.
fn elesit(k: &mut Kornyezet) {
    let vege = Instant::now() + Duration::from_millis(600);
    while Instant::now() < vege {
        lep(&mut k.proba);
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn eger(k: &mut Kornyezet, x: f32, y: f32) {
    k.proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
    lep(&mut k.proba);
}

fn fut(k: &Kornyezet) -> bool {
    k.proba.app.global::<DiavetitesAllapot>().get_nyitva()
}

#[test]
fn az_elonezet_a_valasztott_hatassal_kepidovel_es_felirat_nelkul_indul() -> Result<(), String> {
    let mut k = harom_kep(
        "screensaver/effect=dissolvewhite\nscreensaver/seconds=7\n\
         screensaver/showCaptions=false\n",
    )?;
    inditsd(&mut k)?;
    let vetites = k.proba.app.global::<DiavetitesAllapot>();
    assert!(vetites.get_kepernyovedo() && vetites.get_lejatszik());
    assert!(!vetites.get_vezerlok_latszanak(), "vezérlősáv nem látszhat");
    assert_eq!(vetites.get_masodperc(), 7);
    assert_eq!(vetites.get_felirat_mod().as_str(), "none");
    assert_eq!(vetites.get_darab(), 3);
    vetites.invoke_lepes_idozito();
    assert!(vetites.get_atmenet_fut() && vetites.get_fatyol_feher());
    crate::diavetites_atmenet::ora::leptet(0.3);
    vetites.invoke_atmenet_utem();
    assert!(
        vetites.get_fatyol_opacitas() > 0.9,
        "a fehér fátyol félúton teljes"
    );
    crate::diavetites_atmenet::ora::leptet(0.6);
    vetites.invoke_atmenet_utem();
    assert!(!vetites.get_atmenet_fut() && vetites.get_fatyol_opacitas() == 0.0);
    Ok(())
}

#[test]
fn a_felirat_kapcsoloja_a_vetitesben_is_ervenyes() -> Result<(), String> {
    let mut k = harom_kep("")?;
    inditsd(&mut k)?;
    let vetites = k.proba.app.global::<DiavetitesAllapot>();
    assert_eq!(vetites.get_felirat_mod().as_str(), "caption");
    assert_eq!(vetites.get_masodperc(), 3);
    Ok(())
}

#[test]
fn a_vetites_elesites_utan_barmely_bemenetre_zar() -> Result<(), String> {
    let mut k = harom_kep("")?;
    inditsd_rajzolas_nelkul(&mut k)?;
    // az élesítő időzítő csak az első kirajzolástól jár, addig a bemenet nem zár
    let vetites = k.proba.app.global::<DiavetitesAllapot>();
    vetites.invoke_billentyu("x".into(), false, false, false);
    vetites.invoke_kepernyovedo_bemenet();
    assert!(fut(&k), "az élesítés előtti bemenet nem zárhat");
    elesit(&mut k);
    gepel(&mut k.proba, "x");
    assert!(!fut(&k), "a billentyű nem zárta be");
    assert!(!k.proba.app.global::<DiavetitesAllapot>().get_kepernyovedo());
    inditsd(&mut k)?;
    elesit(&mut k);
    eger(&mut k, 200.0, 200.0);
    eger(&mut k, 220.0, 210.0);
    assert!(!fut(&k), "az egérmozgás nem zárta be");
    inditsd(&mut k)?;
    elesit(&mut k);
    k.proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(300.0, 300.0),
            delta_x: 0.0,
            delta_y: -40.0,
        });
    lep(&mut k.proba);
    assert!(!fut(&k), "a görgetés nem zárta be");
    inditsd(&mut k)?;
    elesit(&mut k);
    // ugyanott, ahol a mutató áll: a kattintás zár, nem az elmozdulás
    k.proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(300.0, 300.0),
            button: slint::platform::PointerEventButton::Left,
        });
    lep(&mut k.proba);
    assert!(!fut(&k), "a kattintás nem zárta be");
    Ok(())
}

#[test]
fn az_album_forrasbol_a_tagjai_vetulnek() -> Result<(), String> {
    let mut k = harom_kep("screensaver/sources=album:a1\n")?;
    k.album_beallit();
    inditsd(&mut k)?;
    assert_eq!(k.proba.app.global::<DiavetitesAllapot>().get_darab(), 1);
    Ok(())
}

#[test]
fn elerheto_kep_nelkul_hibasav_jelenik_meg_es_nem_indul_vetites() -> Result<(), String> {
    let mut k = harom_kep(
        "screensaver/sources=photos:selected\nscreensaver/photoPaths=/nincs/ilyen.jpg\n",
    )?;
    kattints_elonezetre(&mut k)?;
    k.varj("nem jelent meg a hibaüzenet", |p| {
        !p.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    assert_eq!(
        k.proba.app.global::<HibasavAllapot>().get_szoveg().as_str(),
        NINCS_KEP
    );
    assert!(!fut(&k));
    Ok(())
}

#[test]
fn jelolt_forras_nelkul_az_elonezet_szurke() -> Result<(), String> {
    let mut k = harom_kep("screensaver/sources=\n")?;
    k.nyit()?;
    assert!(!k.allapot().get_elonezet_lehet());
    let pont = k.elrendezes().elonezet();
    bal(&mut k.proba, pont);
    assert!(k.allapot().get_nyitva() && !fut(&k));
    Ok(())
}

#[test]
fn a_gyujtes_az_almappakkal_egyutt_jon_a_rejtett_es_a_video_nelkul() -> Result<(), String> {
    let k = Kornyezet::felepit("", false, &|gyoker| {
        let egy = gyoker.join("egy");
        std::fs::create_dir_all(egy.join("alma")).map_err(|hiba| hiba.to_string())?;
        kepfajl(&egy.join("alma").join("c.jpg"), [1, 2, 3])?;
        kepfajl(&egy.join("b.jpg"), [4, 5, 6])?;
        std::fs::write(egy.join("v.mp4"), b"nem valodi video").map_err(|hiba| hiba.to_string())?;
        std::fs::write(egy.join(".picasa.ini"), "[b.jpg]\r\nhidden=yes\r\n")
            .map_err(|hiba| hiba.to_string())
    })?;
    let kepek = k.tar.ut().join("kepek");
    let (egy, ketto) = (kepek.join("egy"), kepek.join("ketto"));
    let mappabol = vetites::gyujt(
        &k.gyorstar,
        &VetitesKeres {
            mappak: vec![egy.clone()],
            utak: Vec::new(),
        },
    );
    assert_eq!(
        mappabol,
        vec![egy.join("a.jpg"), egy.join("alma").join("c.jpg")]
    );
    let egyenkent = vetites::gyujt(
        &k.gyorstar,
        &VetitesKeres {
            mappak: Vec::new(),
            utak: vec![
                ketto.join("a.jpg"),
                egy.join("b.jpg"),
                kepek.join("nincs.jpg"),
            ],
        },
    );
    assert_eq!(egyenkent, vec![ketto.join("a.jpg")]);
    Ok(())
}

#[test]
fn a_kepernyovedo_mod_utan_a_vetito_korabbi_beallitasai_visszaallnak() {
    let mut modell = DiavetitesModell::uj();
    modell.ido_beallit(5);
    let allas = |m: &DiavetitesModell| {
        (
            m.masodperc(),
            m.felirat_mod(),
            m.atmenet_kulcs(),
            m.loop_mod(),
        )
    };
    let elotte = allas(&modell);
    let diak = vec![DiaElem {
        grid_id: None,
        ut: PathBuf::from("a.jpg"),
        felirat: Default::default(),
        forgatas: 0,
    }];
    assert!(!modell.kepernyovedo_indit(Vec::new(), "cut", 3, true));
    assert!(!modell.kepernyovedo_fut());
    assert!(modell.kepernyovedo_indit(diak, "dissolveblack", 30, false));
    assert_eq!(allas(&modell), (30, "none", "dissolveblack", true));
    assert!(modell.lejatszik() && !modell.vezerlok_latszanak());
    assert!(!modell.kepernyovedo_elesitve());
    modell.kepernyovedo_elesit();
    assert!(modell.kepernyovedo_elesitve());
    modell.leallit();
    assert!(!modell.kepernyovedo_fut());
    assert_eq!(allas(&modell), elotte);
}
