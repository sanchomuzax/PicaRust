//! A Diavetítés (Ctrl+4, Nézet ▸ Diavetítés, Mappa ▸ Diavetítés megtekintése) és a
//! lebegő kezelősáv valódi egér- és billentyűeseményekkel futtatott tesztjei (#403).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use pr_index::AllapotAdat;
use pr_thumbs::belyegkep::Pixelek;
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, ModelRc, PhysicalSize, Rgb8Pixel, VecModel};

use super::probapad::{Proba, MAGAS, SZELES};
use crate::diavetites::ATMENETEK;
use crate::diavetites_felulet::{bekot, DiavetitesKezelo};
use crate::feladat::Sorban;
use crate::munkasok::Eredmeny;
use crate::racsmodell::Allapot;
use crate::tipusok::{Foto, Mappa};
use crate::{DiavetitesAllapot, MappaElem};

#[path = "diavetites_hibas_tesztek.rs"]
mod hibas_kep;
#[path = "diavetites_kijelzo_felulet_tesztek.rs"]
mod kijelzo;
#[path = "diavetites_rejtett_tesztek.rs"]
mod rejtett;

#[derive(Debug, Clone)]
struct VezerloHely {
    szoveg: String,
    x: f32,
    y: f32,
    szel: f32,
    mag: f32,
}

struct DiaPad {
    proba: Proba,
    allapot: Rc<RefCell<Allapot>>,
    kezelo: Rc<RefCell<DiavetitesKezelo>>,
    be: mpsc::Receiver<Eredmeny>,
    kattintott: Rc<RefCell<Vec<(i32, bool, bool)>>>,
    helyek: Rc<RefCell<HashMap<String, VezerloHely>>>,
}

impl DiaPad {
    fn uj(kep_db: usize) -> Result<Self, String> {
        let proba = Proba::uj()?;
        let munkak = Arc::new(Sorban::uj());
        let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::clone(&munkak))));
        let (ki, be) = mpsc::channel();

        if kep_db > 0 {
            let mappa_ut = PathBuf::from("keptar/nyar");
            let szinek: [[u8; 3]; 3] = [[70, 110, 160], [170, 60, 50], [60, 140, 90]];
            let fotok: Vec<Foto> = (0..kep_db)
                .map(|i| Foto {
                    ut: mappa_ut.join(format!("kep-{i}.png")),
                    meret: 100 + i as u64,
                    mtime_ns: (i as i128) * 1_000_000,
                })
                .collect();
            {
                let mut a = allapot.borrow_mut();
                a.hozzaad(
                    Mappa {
                        ut: mappa_ut.clone(),
                        nev: "nyar".to_string(),
                        fotok: fotok.clone(),
                    },
                    kep_db,
                );
                for (id, foto) in fotok.iter().enumerate() {
                    let szin = szinek[id % szinek.len()];
                    // Aszimmetrikus bal felső képpont a forgatás irányának ellenőrzéséhez.
                    let mut rgb = szin.repeat(8 * 4);
                    rgb[0] = 250;
                    rgb[1] = 250;
                    rgb[2] = 250;
                    a.kep_erkezett(
                        id,
                        foto,
                        Some(Pixelek {
                            szel: 8,
                            mag: 4,
                            rgb,
                        }),
                    );
                }
            }
            proba
                .app
                .set_mappak(ModelRc::new(VecModel::from(vec![MappaElem {
                    nev: "nyar".into(),
                    db: kep_db as i32,
                    fajta: "folder".into(),
                    ut: mappa_ut.to_string_lossy().into_owned().into(),
                    ..MappaElem::default()
                }])));
            proba.app.set_aktiv_mappa(0);
        } else {
            proba
                .app
                .set_mappak(ModelRc::new(VecModel::<MappaElem>::default()));
            proba.app.set_aktiv_mappa(-1);
        }

        let kattintott = Rc::new(RefCell::new(Vec::new()));
        let k = Rc::clone(&kattintott);
        proba.app.on_kep_kattintas(move |id, ctrl, shift| {
            k.borrow_mut().push((id, ctrl, shift));
        });

        let kezelo = bekot(&proba.app, &allapot, None, &ki);
        let helyek = Rc::new(RefCell::new(HashMap::new()));
        let h = Rc::clone(&helyek);
        proba.app.global::<DiavetitesAllapot>().on_megjelent(
            move |nev, szoveg, x, y, szel, mag| {
                h.borrow_mut().insert(
                    nev.into(),
                    VezerloHely {
                        szoveg: szoveg.into(),
                        x,
                        y,
                        szel,
                        mag,
                    },
                );
            },
        );
        proba.app.global::<DiavetitesAllapot>().set_jelentsen(true);

        Ok(Self {
            proba,
            allapot,
            kezelo,
            be,
            kattintott,
            helyek,
        })
    }

    fn dia(&self) -> DiavetitesAllapot<'_> {
        self.proba.app.global::<DiavetitesAllapot>()
    }

    fn var(&self) -> Vec<Rgb8Pixel> {
        std::thread::sleep(Duration::from_millis(25));
        let _ = self.proba.rajz();
        std::thread::sleep(Duration::from_millis(25));
        self.proba.rajz()
    }

    fn pumpal_kepeket(&self) {
        let _ = self.var();
        while let Ok(eredmeny) = self.be.try_recv() {
            match eredmeny {
                Eredmeny::DiavetitesKep { ut, kep } => {
                    self.kezelo
                        .borrow_mut()
                        .kep_erkezett(&self.proba.app, &ut, kep)
                }
                Eredmeny::SzovegBetoltes { foto, betoltes } => self
                    .kezelo
                    .borrow_mut()
                    .szoveg_erkezett(&self.proba.app, &foto, betoltes),
                _ => {}
            }
        }
    }

    fn vezerlo(&self, nev: &str) -> Result<VezerloHely, String> {
        if self.helyek.borrow().is_empty() {
            let _ = self.var();
        }
        self.helyek
            .borrow()
            .get(nev)
            .cloned()
            .ok_or_else(|| format!("a(z) {nev} vezérlő nem jelent meg"))
    }

    fn vezerlore_kattint(&self, nev: &str) -> Result<(), String> {
        let h = self.vezerlo(nev)?;
        self.proba.kattint(h.x + h.szel / 2.0, h.y + h.mag / 2.0);
        let _ = self.var();
        Ok(())
    }

    fn gyors_mozdit(&self, (x1, y1): (f32, f32), (x2, y2): (f32, f32)) {
        self.proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x1, y1),
            });
        self.proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x2, y2),
            });
        let _ = self.proba.rajz();
    }

    fn gyors_billentyu(&self, nev: &str) -> Result<(), String> {
        self.proba.billentyuzik(nev)
    }

    fn billentyu(&self, nev: &str) -> Result<(), String> {
        self.proba.billentyuzik(nev)?;
        let _ = self.var();
        Ok(())
    }

    fn menubol_indit(&self, menu_idx: usize, azonosito: &str) -> Result<(), String> {
        let sorok = self.proba.menut_nyit(menu_idx)?;
        let tetel = self.proba.keresd(&sorok, azonosito)?;
        self.proba.sorra_kattint(&tetel);
        self.pumpal_kepeket();
        Ok(())
    }
}

#[test]
fn ctrl_4_es_a_menupontok_elinditjak_es_visszaallitjak_a_teljes_kepernyot() -> Result<(), String> {
    let pad = DiaPad::uj(3)?;
    assert!(!pad.proba.app.window().is_fullscreen());
    assert!(!pad.dia().get_nyitva());

    // Ctrl+4 elindítja teljes képernyőn a lejátszást az első képről.
    pad.gyors_billentyu("Ctrl+4")?;
    assert!(pad.dia().get_nyitva());
    assert!(pad.proba.app.window().is_fullscreen());
    assert!(pad.dia().get_lejatszik());
    assert_eq!(pad.dia().get_masodperc(), 3);
    assert_eq!(pad.dia().get_aktualis_index(), 0);
    assert_eq!(pad.dia().get_darab(), 3);

    // Számbillentyű (9) növeli a diaidőt, hogy lassú tesztgépen se lépjen tovább magától kézi léptetés közben.
    pad.gyors_billentyu("9")?;
    assert_eq!(pad.dia().get_masodperc(), 9);

    // Jobbra/Le léptetés, majd Esc visszaállítja a nem teljes képernyős állapotot és a kijelölést.
    pad.gyors_billentyu("Right")?;
    assert_eq!(pad.dia().get_aktualis_index(), 1);
    pad.gyors_billentyu("Down")?;
    assert_eq!(pad.dia().get_aktualis_index(), 2);
    // A végén tovább lépve visszaugrik az első képre (`SlideshowView.qml:204`).
    pad.gyors_billentyu("Right")?;
    assert_eq!(pad.dia().get_aktualis_index(), 0);
    // Az elején balra/fel nem lép tovább negatív irányba.
    pad.gyors_billentyu("Left")?;
    assert_eq!(pad.dia().get_aktualis_index(), 0);
    pad.gyors_billentyu("Up")?;
    assert_eq!(pad.dia().get_aktualis_index(), 0);

    pad.gyors_billentyu("Right")?;
    pad.gyors_billentyu("Right")?;
    assert_eq!(pad.dia().get_aktualis_index(), 2);
    pad.gyors_billentyu("Esc")?;
    assert!(!pad.dia().get_nyitva());
    assert!(!pad.proba.app.window().is_fullscreen());
    assert_eq!(
        pad.kattintott.borrow().last().copied(),
        Some((2, false, false))
    );

    // Nézet ▸ Diavetítés menüpontból és már meglévő teljes képernyővel indítva a kilépés ablakos
    // állapotot ad (`MainSlideshow.qml` `exitSlideshow`: FullScreen előzmény esetén Windowed).
    pad.proba.app.window().set_fullscreen(true);
    pad.menubol_indit(2, "menuViewSlideshow")?;
    assert!(pad.dia().get_nyitva());
    pad.billentyu("Esc")?;
    assert!(!pad.dia().get_nyitva());
    assert!(!pad.proba.app.window().is_fullscreen());

    // Mappa ▸ Diavetítés megtekintése menüpontból is indul.
    pad.menubol_indit(3, "menuFolderSlideshow")?;
    assert!(pad.dia().get_nyitva());
    pad.billentyu("Esc")?;
    assert!(!pad.dia().get_nyitva());

    let _ = &pad.allapot;
    Ok(())
}

/// A vetítés alapból felirat módban fut, és a kép valódi feliratát mutatja (`SlideshowView.qml`
/// `captionAt`), a valódi diaépítésen át. A felirat az index feliratadata: beágyazott (IPTC),
/// annak híján a `.picasa.ini` felirata; felirat nélküli képnél üres.
#[test]
fn a_felirat_modban_a_kep_valodi_felirata_latszik() -> Result<(), String> {
    let pad = DiaPad::uj(4)?;
    let adat = |felirat: &str| AllapotAdat {
        felirat: Some(felirat.to_string()),
        ..AllapotAdat::default()
    };
    let mappa = PathBuf::from("keptar/nyar");
    let adatok: HashMap<OsString, AllapotAdat> = HashMap::from([
        (
            mappa.join("kep-1.png").into_os_string(),
            adat("Beágyazott felirat"),
        ),
        (
            mappa.join("kep-2.png").into_os_string(),
            adat("Ini felirat"),
        ),
    ]);
    pad.allapot.borrow_mut().felirat_adatok_beallit(adatok);
    pad.gyors_billentyu("Ctrl+4")?;
    assert_eq!(pad.dia().get_felirat_mod(), "caption");
    assert_eq!(pad.dia().get_felirat(), "");
    pad.gyors_billentyu("Right")?;
    assert_eq!(pad.dia().get_felirat(), "Beágyazott felirat");
    pad.gyors_billentyu("Right")?;
    assert_eq!(pad.dia().get_felirat(), "Ini felirat");
    pad.gyors_billentyu("Right")?;
    assert_eq!(pad.dia().get_felirat(), "");
    Ok(())
}

#[test]
fn ures_keptarban_nem_indul_diavetites() -> Result<(), String> {
    let pad = DiaPad::uj(0)?;
    pad.billentyu("Ctrl+4")?;
    assert!(!pad.dia().get_nyitva());
    assert!(!pad.proba.app.window().is_fullscreen());
    pad.dia().invoke_indits();
    assert!(!pad.dia().get_nyitva());
    Ok(())
}

fn ellenorizd_a_vezeloket_es_kattints(magassag: u32) -> Result<(), String> {
    let pad = DiaPad::uj(3)?;
    pad.proba
        .ablak
        .set_size(PhysicalSize::new(SZELES as u32, magassag));
    pad.billentyu("Ctrl+4")?;
    assert!(pad.dia().get_lejatszik());
    // Lassú tesztgépen se lépjen tovább a 3 mp-es időzítő a szüneteltetés előtt.
    pad.gyors_billentyu("9")?;

    // 50 px feletti egérmozgás előhozza a kezelősávot.
    pad.gyors_mozdit((100.0, 100.0), (220.0, 100.0));
    assert!(pad.dia().get_vezerlok_latszanak());

    // Szóköz szünetelteti és azonnal láthatóvá teszi a kezelősávot.
    pad.gyors_billentyu("Space")?;
    let _ = pad.var();
    assert!(!pad.dia().get_lejatszik());
    assert!(pad.dia().get_vezerlok_latszanak());
    assert!(pad.dia().get_space_szunet());
    pad.gyors_billentyu("3")?;

    let gombok = [
        "slideshowControls",
        "slideshowExitButton",
        "slideshowRotateLeftButton",
        "slideshowRotateRightButton",
        "slideshowPrevButton",
        "slideshowPlayButton",
        "slideshowNextButton",
        "slideshowStarButton",
        "slideshowTransitionBox",
        "slideshowCaptionModeButton",
        "slideshowTimeMinus",
        "slideshowTimePlus",
    ];
    let mut elozo_x = -1.0_f32;
    let sav = pad.vezerlo("slideshowControls")?;
    assert!((sav.y + sav.mag - (magassag as f32 - 24.0)).abs() <= 3.0);
    assert!((sav.mag - 40.0).abs() <= 1.0);
    for nev in &gombok[1..] {
        let h = pad.vezerlo(nev)?;
        assert!(h.x > elozo_x, "{nev} sorrendje hibás: {} <= {elozo_x}", h.x);
        assert!(
            h.y >= sav.y && h.y + h.mag <= sav.y + sav.mag,
            "{nev} kilóg a sávból"
        );
        elozo_x = h.x;
    }
    assert_eq!(pad.vezerlo("slideshowExitButton")?.szoveg, "Kilépés");
    assert_eq!(pad.vezerlo("slideshowTransitionBox")?.szoveg, "Szétoszlás");

    // Gombnyomások ellenőrzése valódi egérkattintással.
    pad.vezerlore_kattint("slideshowNextButton")?;
    assert_eq!(pad.dia().get_aktualis_index(), 1);
    pad.vezerlore_kattint("slideshowPrevButton")?;
    assert_eq!(pad.dia().get_aktualis_index(), 0);

    pad.vezerlore_kattint("slideshowTimePlus")?;
    assert_eq!(pad.dia().get_masodperc(), 4);
    pad.vezerlore_kattint("slideshowTimeMinus")?;
    assert_eq!(pad.dia().get_masodperc(), 3);

    assert!(!pad.dia().get_csillagos());
    pad.vezerlore_kattint("slideshowStarButton")?;
    assert!(pad.dia().get_csillagos());
    assert!(pad
        .allapot
        .borrow()
        .csillag_e(&PathBuf::from("keptar/nyar/kep-0.png")));
    pad.vezerlore_kattint("slideshowStarButton")?;
    assert!(!pad.dia().get_csillagos());

    assert_eq!(pad.dia().get_felirat_mod(), "caption");
    pad.vezerlore_kattint("slideshowCaptionModeButton")?;
    assert_eq!(pad.dia().get_felirat_mod(), "filename");
    assert_eq!(pad.dia().get_felirat(), "kep-0.png");
    pad.vezerlore_kattint("slideshowCaptionModeButton")?;
    assert_eq!(pad.dia().get_felirat_mod(), "none");
    assert_eq!(pad.dia().get_felirat(), "");

    let elotte_meret = pad.dia().get_kep().size();
    pad.vezerlore_kattint("slideshowRotateRightButton")?;
    let utana_meret = pad.dia().get_kep().size();
    assert_eq!(
        (utana_meret.width, utana_meret.height),
        (elotte_meret.height, elotte_meret.width)
    );
    pad.vezerlore_kattint("slideshowRotateLeftButton")?;
    assert_eq!(pad.dia().get_kep().size(), elotte_meret);

    // Átmenet legördülő lista megnyitása és az utolsó elem ("Négyszög") kiválasztása.
    let combo = pad.vezerlo("slideshowTransitionBox")?;
    let len = ATMENETEK.len() as f32;
    pad.vezerlore_kattint("slideshowTransitionBox")?;
    let lista_mag = len * 20.0 + 4.0;
    let lista_teto = sav.y + 6.0 - lista_mag - 2.0;
    let utolso_koz_y = lista_teto + 2.0 + (len - 0.5) * 20.0;
    pad.proba.kattint(combo.x + combo.szel / 2.0, utolso_koz_y);
    let _ = pad.var();
    assert_eq!(pad.dia().get_atmenet_index(), (ATMENETEK.len() - 1) as i32);

    // Kilépés gomb bezárja a vetítést.
    pad.vezerlore_kattint("slideshowExitButton")?;
    assert!(!pad.dia().get_nyitva());

    Ok(())
}

#[test]
fn a_kezeles_minden_gombja_es_a_szokoz_valodi_esemenyekkel_mukodik() -> Result<(), String> {
    for magassag in [MAGAS as u32 - 5, MAGAS as u32, MAGAS as u32 + 5] {
        std::thread::spawn(move || ellenorizd_a_vezeloket_es_kattints(magassag))
            .join()
            .map_err(|_| format!("tesztszál pánikolt {magassag} magasságnál"))??;
    }
    Ok(())
}

#[test]
fn szuneten_az_elso_szokoz_folytatja_es_azonnal_tovabblep() -> Result<(), String> {
    let pad = DiaPad::uj(3)?;
    pad.billentyu("Ctrl+4")?;
    pad.gyors_billentyu("9")?;
    pad.billentyu("Space")?;
    assert!(!pad.dia().get_lejatszik());
    assert_eq!(pad.dia().get_aktualis_index(), 0);
    pad.billentyu("Space")?;
    assert!(pad.dia().get_lejatszik());
    assert_eq!(pad.dia().get_aktualis_index(), 1);
    Ok(())
}

#[test]
fn a_wiperight_kifele_balra_viszi_a_kimeneti_kepet() -> Result<(), String> {
    let pad = DiaPad::uj(3)?;
    pad.billentyu("Ctrl+4")?;
    pad.gyors_billentyu("9")?;
    // A kezelősáv csak akkor kattintható, ha látszik (Space szünetelteti és megjeleníti).
    pad.billentyu("Space")?;
    pad.dia().invoke_atmenet_valasztva(3);
    pad.vezerlore_kattint("slideshowNextButton")?;

    crate::diavetites_atmenet::ora::leptet(0.25);
    let _ = pad.proba.rajz();
    let eltol = pad.dia().get_elozo_eltolas_x();
    assert!(
        (-0.55..=-0.45).contains(&eltol),
        "a kimenő kép nem mozdult balra a Törlés átmenet közben: {eltol}"
    );

    crate::diavetites_atmenet::ora::leptet(0.25);
    let _ = pad.proba.rajz();
    assert!(!pad.dia().get_atmenet_fut());
    assert_eq!(pad.dia().get_elozo_eltolas_x(), 0.0);
    Ok(())
}

#[test]
fn a_kenburns_atmenet_kezdokepen_megtartja_a_kimeno_diak() -> Result<(), String> {
    let pad = DiaPad::uj(3)?;
    pad.billentyu("Ctrl+4")?;
    pad.gyors_billentyu("9")?;
    pad.billentyu("Space")?;
    pad.dia().invoke_atmenet_valasztva(1);
    pad.vezerlore_kattint("slideshowNextButton")?;

    assert!(
        (pad.dia().get_elozo_opacitas() - 1.0).abs() < 0.01,
        "a PicasaPy az átmenet elején még teljesen mutatja a kimenő képet: {}",
        pad.dia().get_elozo_opacitas()
    );

    crate::diavetites_atmenet::ora::leptet(0.25);
    let _ = pad.proba.rajz();
    let kozep = pad.dia().get_elozo_opacitas();
    assert!(kozep > 0.4 && kozep < 0.6, "félidőben: {kozep}");

    crate::diavetites_atmenet::ora::leptet(0.25);
    let _ = pad.proba.rajz();
    assert_eq!(pad.dia().get_elozo_opacitas(), 0.0);
    Ok(())
}

#[test]
fn a_kepernyokep_mod_szuneteltetett_diavetitest_es_savot_rajzol() -> Result<(), String> {
    let alap = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("picarust-diavetites-{}", std::process::id()));
    let mappa = alap.join("keptar").join("nyar");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    for (sorszam, szin) in [
        (0, [70_u8, 110, 160]),
        (1, [170, 60, 50]),
        (2, [60, 140, 90]),
    ] {
        image::RgbImage::from_pixel(600, 400, image::Rgb(szin))
            .save(mappa.join(format!("kep-{sorszam}.png")))
            .map_err(|h| h.to_string())?;
    }
    let cel = crate::kepernyokep::KepernyokepCel {
        gyoker: alap.join("keptar"),
        gyorstar: alap.join("gyorstar"),
        kimenet: alap.join("diavetites.png"),
        szelesseg: SZELES as u32,
        magassag: MAGAS as u32,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: crate::belyegfelirat::ALAPMOD.to_string(),
    };
    let eredmeny = std::thread::spawn(move || {
        crate::kepernyokep::keszit_menuvel(&cel, Some("menuViewSlideshow"))
            .and_then(|()| image::open(&cel.kimenet).map_err(|h| h.to_string()))
    })
    .join()
    .map_err(|_| "a képernyőkép-készítő tesztszál pánikolt".to_string());
    std::fs::remove_dir_all(&alap).map_err(|h| h.to_string())?;

    let kep = eredmeny??.into_rgb8();
    // Fekete háttér a széleken, középen az első dia kékje, lent a #2b2b2bd9 kezelősáv.
    assert_eq!(*kep.get_pixel(5, 5), image::Rgb([0, 0, 0]));
    let image::Rgb([r, g, b]) = *kep.get_pixel(500, 300);
    assert!(
        b > 140 && r < 90 && g > 90 && g < 130,
        "középen: ({r},{g},{b})"
    );
    let sav_pixel = *kep.get_pixel(200, MAGAS as u32 - 30);
    assert_ne!(sav_pixel, image::Rgb([70, 110, 160]));
    assert!(sav_pixel[2] > sav_pixel[0]);
    Ok(())
}

#[test]
fn a_diavetites_kepernyokepe_a_picasapy_feluletevel_egyezik() -> Result<(), String> {
    use std::io::Write;

    let alap = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("picarust-dia-huseg-{}", std::process::id()));
    let mappa = alap.join("keptar").join("nyar");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    for (sorszam, szin) in [
        (0, [70_u8, 110, 160]),
        (1, [170, 60, 50]),
        (2, [60, 140, 90]),
    ] {
        image::RgbImage::from_pixel(600, 400, image::Rgb(szin))
            .save(mappa.join(format!("kep-{sorszam}.png")))
            .map_err(|h| h.to_string())?;
    }

    let py_mappa = crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-diavetites",
        "diavetites_kep_picasapy.py",
        None,
    )?;

    let esetek = [
        ("szunet", 0_usize, 0_usize),
        ("felirat", 1_usize, 0_usize),
        ("listavege", 0_usize, 2_usize),
    ];

    let mut eredmenyek = Vec::new();
    for (nev, felirat_lepes, dia_lepes) in esetek {
        let kimenet = alap.join(format!("pr-{nev}.png"));
        let cel = crate::kepernyokep::KepernyokepCel {
            gyoker: alap.join("keptar"),
            gyorstar: alap.join("gyorstar"),
            kimenet: kimenet.clone(),
            szelesseg: SZELES as u32,
            magassag: MAGAS as u32,
            aktiv_mappa: None,
            allapot: None,
            nezo_id: None,
            kereses: None,
            kijelolt: None,
            cella_meret: 144,
            felirat_mod: crate::belyegfelirat::ALAPMOD.to_string(),
        };
        std::thread::spawn(move || {
            crate::kepernyokep::keszit_diavetitessel(&cel, felirat_lepes, dia_lepes)
        })
        .join()
        .map_err(|_| format!("tesztszál pánikolt: {nev}"))??;
        eredmenyek.push((nev, kimenet));
    }

    let mut stdout = std::io::stdout();
    let mut hibak = Vec::new();
    for (nev, pr_ut) in &eredmenyek {
        let fajl = format!("picasapy-diavetites-{nev}.png");
        let py_ut = crate::kepernyokep::referencia_mappabol(
            &py_mappa,
            "picasapy-diavetites",
            &fajl,
            "diavetites_kep_picasapy.py",
        )?;
        let e = crate::kepernyokep::png_osszevetese(pr_ut, &py_ut, 64)?;
        writeln!(
            stdout,
            "FELULETHUSEG: diavetites-{nev} kuszob=64 eltero={}/{}",
            e.eltero_pixel, e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        let pr_sav = image::open(pr_ut).map_err(|h| h.to_string())?.into_rgb8();
        let py_sav = image::open(&py_ut).map_err(|h| h.to_string())?.into_rgb8();
        let pr_sav = image::imageops::crop_imm(&pr_sav, 0, 616, SZELES as u32, 40).to_image();
        let py_sav = image::imageops::crop_imm(&py_sav, 0, 616, SZELES as u32, 40).to_image();
        let sav_e = crate::kepernyokep::kepek_osszevetese(&pr_sav, &py_sav, 64)?;
        writeln!(
            stdout,
            "FELULETHUSEG: diavetites-{nev}-sav kuszob=64 eltero={}/{}",
            sav_e.eltero_pixel, sav_e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        if !e.egyezik(0.05) {
            hibak.push(format!(
                "diavetites-{nev} eltérés > 5% (64-es küszöb): {}/{} ({:.2}%)",
                e.eltero_pixel,
                e.osszes_pixel,
                e.eltero_arany() * 100.0
            ));
        }
        if !sav_e.egyezik(0.05) {
            hibak.push(format!(
                "diavetites-{nev}-sav eltérés > 5% (64-es küszöb): {}/{} ({:.2}%)",
                sav_e.eltero_pixel,
                sav_e.osszes_pixel,
                sav_e.eltero_arany() * 100.0
            ));
        }
    }
    if !hibak.is_empty() {
        let _ = std::fs::remove_dir_all(&alap);
        return Err(hibak.join("; "));
    }

    let _ = std::fs::remove_dir_all(&alap);
    Ok(())
}

/// A mentett felirat a dián is látszik (#724), valódi ini-fájlból, valódi billentyűvel.
#[test]
fn a_mentett_felirat_a_diavetitesten_is_latszik() -> Result<(), String> {
    use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
    let alap = std::env::temp_dir().join(format!("picarust-724-dia-{}", std::process::id()));
    let mappa = alap.join("nyar");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    // Bal fele piros, jobb fele kék: a vágás után csak a kék látszhat.
    let kepek = [
        image::RgbImage::from_fn(600, 400, |x, _| {
            image::Rgb(if x < 300 { [170, 60, 90] } else { [40, 80, 90] })
        }),
        image::RgbImage::from_pixel(600, 400, image::Rgb([60, 140, 90])),
        image::RgbImage::from_pixel(600, 400, image::Rgb([120, 120, 120])),
    ];
    for (id, kep) in kepek.iter().enumerate() {
        kep.save(mappa.join(format!("kep-{id}.png")))
            .map_err(|h| h.to_string())?;
    }
    let mut blokk = SzovegBlokk::uj("Nyári emlék".into(), 0.1, 0.1);
    blokk.meret = 96.0 / 360.0;
    let szoveg = sorosit(&[blokk]);
    // Elforgatott, piros körvonal felirat a harmadik diára.
    let forgatott = sorosit(&[SzovegBlokk {
        meret: 48.0 / 360.0,
        forgatas: std::f64::consts::FRAC_PI_2,
        korvonal_argb: 0xffff_0000,
        korvonal_vastagsag: 1.0,
        ..SzovegBlokk::uj("Nyári".into(), 0.45, 0.35)
    }]);
    let ini = format!("[kep-0.png]\ncrop=rect64(80000000ffffffff)\ntext={szoveg}\ntextactive=1\n[kep-1.png]\nrotate=rotate(1)\ntext={szoveg}\ntextactive=1\n[kep-2.png]\ntext={forgatott}\ntextactive=1\n");
    std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
    let pad = DiaPad::uj(3)?;
    for (id, foto) in pad.allapot.borrow_mut().fotok.iter_mut().enumerate() {
        foto.ut = mappa.join(format!("kep-{id}.png"));
    }
    let sulypont = |kep: &[Rgb8Pixel]| {
        let feher: Vec<(usize, usize)> = (0..250)
            .flat_map(|y| (200..800).map(move |x| (x, y)))
            .filter(|&(x, y)| kep[y * SZELES + x].r > 240 && kep[y * SZELES + x].g > 240)
            .collect();
        let atlag = |f: fn(&(usize, usize)) -> usize| {
            feher.iter().map(f).sum::<usize>() / feher.len().max(1)
        };
        (feher.len(), atlag(|p| p.0), atlag(|p| p.1))
    };
    let varj = |pad: &DiaPad, kesz: &dyn Fn(&[Rgb8Pixel]) -> bool| {
        let mut kep = pad.var();
        let mut kor = 0;
        while !kesz(&kep) && kor < 40 {
            kor += 1;
            pad.pumpal_kepeket();
            kep = pad.var();
        }
        kep
    };
    pad.gyors_billentyu("Ctrl+4")?;
    let kep = varj(&pad, &|k| sulypont(k).0 > 200);
    let (db, cx, cy) = sulypont(&kep);
    assert!(
        db > 200 && (280..460).contains(&cx) && (40..160).contains(&cy),
        "vágott dia: {db}, {cx},{cy}"
    );
    let bal = kep[340 * SZELES + 260];
    assert!(bal.b > 60 && bal.r < 90, "vágott dia bal széle: {bal:?}");
    pad.gyors_billentyu("Right")?;
    let kep = varj(&pad, &|k| sulypont(k).0 > 200);
    let (db, cx, cy) = sulypont(&kep);
    assert!(
        db > 200 && (300..480).contains(&cx) && (40..160).contains(&cy),
        "forgatott dia: {db}, {cx},{cy}"
    );
    let bal = kep[340 * SZELES + 260];
    assert!(
        bal.r < 40 && bal.g < 40 && bal.b < 40,
        "forgatott dia bal széle: {bal:?}"
    );
    // A blokk forgatása és körvonal vastagsága is eljut a diára.
    pad.gyors_billentyu("Right")?;
    let piros_e = |p: &Rgb8Pixel| p.r > 240 && p.g < 60 && p.b < 60;
    let kep = varj(&pad, &|k| k.iter().filter(|p| piros_e(p)).count() > 100);
    let pontok: Vec<(usize, usize, bool)> = (0..MAGAS)
        .flat_map(|y| (0..SZELES).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let p = kep[y * SZELES + x];
            (piros_e(&p) || (p.r > 240 && p.g > 240)).then_some((x, y, piros_e(&p)))
        })
        .collect();
    let piros = pontok.iter().filter(|p| p.2).count();
    assert!(piros > 100, "a körvonal piros képpontjai: {piros}");
    let hatar = |f: fn(&(usize, usize, bool)) -> usize, g: fn(usize, usize) -> usize| {
        pontok.iter().map(f).reduce(g).unwrap_or(0)
    };
    let (x0, x1) = (hatar(|p| p.0, usize::min), hatar(|p| p.0, usize::max));
    let (y0, y1) = (hatar(|p| p.1, usize::min), hatar(|p| p.1, usize::max));
    assert!(y1 - y0 > x1 - x0 + 80, "befoglaló: {}x{}", x1 - x0, y1 - y0);
    assert!(
        (300..700).contains(&((x0 + x1) / 2)) && (150..550).contains(&((y0 + y1) / 2)),
        "közép: {},{}",
        (x0 + x1) / 2,
        (y0 + y1) / 2
    );
    let _ = std::fs::remove_dir_all(&alap);
    Ok(())
}
