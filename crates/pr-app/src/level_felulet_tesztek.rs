//! Az E-mail küldés (#983) felületi próbái valódi egér- és billentyűeseményekkel, valódi kis
//! képekkel és cserélhető indítóréteggel: levelezőprogram sehol nem indul. A 20/21 határ, a
//! tálca és a kijelölés viszonya, a néző, a Fájl menü, a Ctrl+E és a hibák.

use std::sync::{Arc, Mutex};

use slint::SharedString;

use super::*;
use crate::felulet_generalt::LevelAllapot;
use crate::level::tesztek::{probakep, ProbaIndito};
use crate::level::{Indito, XdgEredmeny, ELKESZITES};

#[path = "level_valaszto_tesztek.rs"]
mod valaszto;

const LEVEL_GOMB: (f32, f32) = (587.0, 653.0);
/// A 20 fölötti kérdés gombjai 1000x680-as ablakban (332x99-es lap a 334,291 ponttól).
const KERDES_OK: (f32, f32) = (576.0, 369.5);
const KERDES_MEGSE: (f32, f32) = (631.5, 369.5);

/// Valódi kis JPEG-ek a rács végén; a rácsbeli sorszámuk 6-tól indul.
fn kepes_mappa(proba: &mut Proba, nevek: &[String]) -> Result<Probamappa, String> {
    kepes_mappa_meretben(proba, nevek, (32, 24))
}

fn kepes_mappa_meretben(
    proba: &mut Proba,
    nevek: &[String],
    (szel, mag): (u32, u32),
) -> Result<Probamappa, String> {
    let tar = Probamappa::uj("983-felulet")?;
    let mappa = tar.ut().join("kepek");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let mut fotok = Vec::new();
    for nev in nevek {
        let ut = mappa.join(nev);
        probakep(&ut, szel, mag)?;
        fotok.push(Foto {
            ut,
            meret: 1,
            mtime_ns: 0,
        });
    }
    let uj = Mappa {
        ut: mappa,
        nev: "kepek".to_owned(),
        fotok,
    };
    let darab = nevek.len();
    proba.kezelo.allapot.borrow_mut().hozzaad(uj, darab);
    proba.kezelo.modell.ujraepit();
    Ok(tar)
}

fn harom_kep(proba: &mut Proba) -> Result<Probamappa, String> {
    kepes_mappa(proba, &["a.jpg", "b.jpg", "c.jpg"].map(str::to_owned))
}

/// A rögzítő indító a próbaszálra állítva.
fn allitsd_be(indito: ProbaIndito) -> Arc<ProbaIndito> {
    let hamis = Arc::new(indito);
    crate::level::indito_beallit(Arc::clone(&hamis) as Arc<dyn Indito>);
    hamis
}

/// Megjegyzett levelező: a küldés választó nélkül indul.
fn megjegyzett(proba: &Proba) {
    proba.app.global::<LevelAllapot>().set_alap_kliens(true);
}

fn rogzito(nev: &str) -> Result<Arc<ProbaIndito>, String> {
    Ok(allitsd_be(ProbaIndito::uj(nev, XdgEredmeny::Elindult)?))
}

fn jelzes(proba: &Proba) -> String {
    let sav = proba.app.global::<HibasavAllapot>();
    sav.get_ertesites_szoveg().to_string()
}

fn hiba(proba: &Proba) -> String {
    proba
        .app
        .global::<HibasavAllapot>()
        .get_szoveg()
        .to_string()
}

/// Megvárja, hogy a `darab`-adik levél elinduljon, és a felület visszakapja a jelzést.
fn elkuldve(
    proba: &mut Proba,
    hamis: &ProbaIndito,
    darab: usize,
) -> Result<Vec<Vec<String>>, String> {
    var(proba, "a levél elindulása", |proba| {
        hamis.mellekletek().len() >= darab && jelzes(proba) != ELKESZITES
    })?;
    let mellekletek = hamis.mellekletek();
    for ut in mellekletek.iter().flatten() {
        assert!(
            ut.starts_with(hamis.gyoker.ut()),
            "nem ideiglenes másolat megy: {ut:?}"
        );
    }
    Ok(mellekletek
        .iter()
        .map(|level| {
            level
                .iter()
                .filter_map(|ut| ut.file_stem())
                .map(|nev| nev.to_string_lossy().into_owned())
                .collect()
        })
        .collect())
}

/// Semmi nem indult: a küldés a kattintás ütemében jelez, tehát a jelzés hiánya bizonyít.
fn semmi_sem_indult(proba: &Proba, hamis: &ProbaIndito) {
    assert_ne!(jelzes(proba), ELKESZITES, "elindult egy küldés");
    assert!(hamis.mellekletek().is_empty());
}

fn ctrl_e(proba: &mut Proba) {
    let vezerlo: SharedString = Key::Control.into();
    let betu = SharedString::from("e");
    let ablak = proba.app.window();
    for text in [vezerlo.clone(), betu.clone()] {
        ablak.dispatch_event(WindowEvent::KeyPressed { text });
    }
    for text in [betu, vezerlo] {
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
    }
    lep(proba);
}

fn gomb_el(proba: &Proba) -> bool {
    let tar = proba.app.global::<KeptalcaAllapot>();
    tar.get_level_engedelyezett()
}

/// `a` megtartva, `b` kijelölve: a tálcán mindkettő, a rácsban csak `b`.
fn megtartott_a_kijelolt_b(proba: &mut Proba) -> Result<Probamappa, String> {
    let tar = harom_kep(proba)?;
    proba.kep_kattintas(6, &[])?;
    bal(proba, MEGTARTAS);
    proba.kep_kattintas(7, &[])?;
    assert_eq!(talca_utak().len(), 2);
    Ok(tar)
}

#[test]
fn az_email_gomb_a_talcat_es_a_kijelolest_kuldi() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    megjegyzett(&proba);
    let hamis = rogzito("983-talca")?;
    let _tar = megtartott_a_kijelolt_b(&mut proba)?;
    assert!(gomb_el(&proba));
    bal(&mut proba, LEVEL_GOMB);
    assert_eq!(elkuldve(&mut proba, &hamis, 1)?, [["a", "b"]]);
    Ok(())
}

#[test]
fn kijeloles_nelkul_teli_talcaval_sem_a_gomb_sem_a_ctrl_e_nem_kuld() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    megjegyzett(&proba);
    let hamis = rogzito("983-ures")?;
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    bal(&mut proba, MEGTARTAS);
    proba.kijeloles_nelkul();
    lep(&mut proba);
    assert_eq!(talca_utak().len(), 1, "a megtartott kép a tálcán marad");
    assert!(!gomb_el(&proba));
    bal(&mut proba, LEVEL_GOMB);
    ctrl_e(&mut proba);
    semmi_sem_indult(&proba, &hamis);
    Ok(())
}

/// A `darab`-adik levél mellékleteinek képpontmérete.
fn kuldott_meretek(
    proba: &mut Proba,
    hamis: &ProbaIndito,
    darab: usize,
) -> Result<Vec<(u32, u32)>, String> {
    elkuldve(proba, hamis, darab)?;
    let level = hamis.mellekletek().get(darab - 1).cloned();
    level
        .ok_or("nincs levél")?
        .iter()
        .map(|ut| image::image_dimensions(ut).map_err(|h| h.to_string()))
        .collect()
}

#[test]
fn az_egyedulallo_kep_kapcsoloja_a_kijelolt_sorok_szamat_koveti() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    megjegyzett(&proba);
    let beallitas = proba.app.global::<LevelAllapot>();
    beallitas.set_meret(160);
    beallitas.set_egy_kep_eredeti(true);
    let hamis = rogzito("983-sorok")?;
    let nevek = ["a.jpg", "b.jpg", "c.jpg"].map(str::to_owned);
    let _tar = kepes_mappa_meretben(&mut proba, &nevek, (800, 600))?;
    for id in [6, 7] {
        proba.kep_kattintas(id, &[])?;
        bal(&mut proba, MEGTARTAS);
    }
    proba.kep_kattintas(8, &[])?;
    assert_eq!(talca_utak().len(), 3);

    // egy kijelölt sor: mindhárom kép eredeti méretben megy (PicasaPy `len(rows) > 1`)
    bal(&mut proba, LEVEL_GOMB);
    assert_eq!(kuldott_meretek(&mut proba, &hamis, 1)?, [(800, 600); 3]);

    // két kijelölt sor: a beállított méret
    proba.kep_kattintas(6, &[Key::Control])?;
    std::thread::sleep(Duration::from_millis(100));
    lep(&mut proba);
    bal(&mut proba, LEVEL_GOMB);
    assert_eq!(kuldott_meretek(&mut proba, &hamis, 2)?, [(160, 120); 3]);
    Ok(())
}

#[test]
fn nezoben_a_latott_kep_megy_nem_az_elavult_racskijeloles() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    megjegyzett(&proba);
    let hamis = rogzito("983-nezo")?;
    let _tar = megtartott_a_kijelolt_b(&mut proba)?;
    proba.app.invoke_kep_megnyitva(7);
    lep(&mut proba);
    assert!(proba.app.get_nezo_nyitva());
    proba.billentyu(Key::RightArrow);
    lep(&mut proba);
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(8));
    ctrl_e(&mut proba);
    // a megtartott `a` és a látott `c` megy; a rácsban maradt `b` nem
    assert_eq!(elkuldve(&mut proba, &hamis, 1)?, [["a", "c"]]);
    Ok(())
}

#[test]
fn nyitott_szerkesztoeszkoz_mellett_is_kuld_a_ctrl_e() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    megjegyzett(&proba);
    let hamis = rogzito("983-eszkoz")?;
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(7, &[])?;
    proba.app.invoke_kep_megnyitva(7);
    lep(&mut proba);
    let mut allapot = proba.app.get_szerkeszto_allapot();
    allapot.aktiv_eszkoz = "crop".into();
    proba.app.set_szerkeszto_allapot(allapot);
    ctrl_e(&mut proba);
    assert_eq!(elkuldve(&mut proba, &hamis, 1)?, [["b"]]);
    assert_eq!(proba.app.get_szerkeszto_allapot().aktiv_eszkoz, "crop");
    Ok(())
}

#[test]
fn husz_folott_kerdez_megsenel_es_escre_semmi_nem_indul() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    megjegyzett(&proba);
    let hamis = rogzito("983-kerdes")?;
    let nevek: Vec<String> = (0..21).map(|i| format!("{i:02}.jpg")).collect();
    let _tar = kepes_mappa(&mut proba, &nevek)?;
    proba.kep_kattintas(6, &[])?;
    proba.kep_kattintas(26, &[Key::Shift])?;
    assert_eq!(talca_utak().len(), 21);
    let kerdes = |proba: &Proba| proba.app.global::<KeptalcaAllapot>().get_level_kerdes();

    bal(&mut proba, LEVEL_GOMB);
    assert_eq!(kerdes(&proba), 21);
    assert_eq!(
        proba
            .app
            .global::<KeptalcaAllapot>()
            .invoke_level_kerdes_szoveg(),
        "21 fájlt elküld e-mailben?"
    );
    semmi_sem_indult(&proba, &hamis);
    bal(&mut proba, KERDES_MEGSE);
    assert_eq!(kerdes(&proba), 0);
    semmi_sem_indult(&proba, &hamis);

    bal(&mut proba, LEVEL_GOMB);
    proba.billentyu(Key::Escape);
    lep(&mut proba);
    assert_eq!(kerdes(&proba), 0);
    semmi_sem_indult(&proba, &hamis);

    bal(&mut proba, LEVEL_GOMB);
    bal(&mut proba, KERDES_OK);
    assert_eq!(elkuldve(&mut proba, &hamis, 1)?[0].len(), 21);

    // pontosan 20 képnél nincs kérdés
    proba.kep_kattintas(25, &[Key::Shift])?;
    assert_eq!(talca_utak().len(), 20);
    bal(&mut proba, LEVEL_GOMB);
    assert_eq!(kerdes(&proba), 0);
    assert_eq!(elkuldve(&mut proba, &hamis, 2)?[1].len(), 20);
    Ok(())
}

#[test]
fn a_fajl_menu_es_a_ctrl_e_ugyanazt_kuldi_mint_a_gomb() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    megjegyzett(&proba);
    let hamis = rogzito("983-menu")?;
    let _tar = megtartott_a_kijelolt_b(&mut proba)?;
    proba.menupont_kattintas("menuFile", "menuFileEmail")?;
    lep(&mut proba);
    assert_eq!(elkuldve(&mut proba, &hamis, 1)?, [["a", "b"]]);
    ctrl_e(&mut proba);
    assert_eq!(elkuldve(&mut proba, &hamis, 2)?[1], ["a", "b"]);
    Ok(())
}

#[test]
fn a_nem_nulla_kod_es_a_hianyzo_xdg_email_a_hibasavban_latszik() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    megjegyzett(&proba);
    let nem_nulla = allitsd_be(ProbaIndito::uj("983-kod", XdgEredmeny::NemNulla)?);
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    bal(&mut proba, LEVEL_GOMB);
    var(&mut proba, "a hiba megjelenése", |proba| {
        hiba(proba) == "Nem található levelezőprogram."
    })?;
    assert_ne!(jelzes(&proba), ELKESZITES);
    assert!(nem_nulla
        .cimek
        .lock()
        .map_err(|h| h.to_string())?
        .is_empty());

    let hianyzik = allitsd_be(ProbaIndito::uj("983-xdg", XdgEredmeny::Hianyzik)?);
    bal(&mut proba, LEVEL_GOMB);
    var(&mut proba, "a figyelmeztetés megjelenése", |proba| {
        hiba(proba).starts_with("Nem található csatolmányt támogató levelezőprogram")
    })?;
    let cimek = hianyzik.cimek.lock().map_err(|h| h.to_string())?;
    assert_eq!(*cimek, [crate::level::mailto_cim(1)]);
    Ok(())
}

#[test]
fn inditas_kozben_a_jelzes_eltunik_es_masodik_level_nem_indul() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    megjegyzett(&proba);
    let (jel, kapu) = std::sync::mpsc::channel();
    let mut indito = ProbaIndito::uj("983-foglalt", XdgEredmeny::Elindult)?;
    indito.kapu = Mutex::new(Some(kapu));
    let hamis = allitsd_be(indito);
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    bal(&mut proba, LEVEL_GOMB);
    var(&mut proba, "a levelező hívása", |_| {
        hamis.mellekletek().len() == 1
    })?;
    // a jelzés az előkészítésé: a levelező futása alatt (Windowson a nyitott levélszerkesztő) már
    // nem látszik (a megjelenését a forgatás utáni küldés próbája nézi)
    var(&mut proba, "a jelzés eltűnése", |proba| {
        jelzes(proba) != ELKESZITES
    })?;
    assert_eq!(hiba(&proba), "", "a jelzés a levelező alatt is látszik");
    bal(&mut proba, LEVEL_GOMB);
    ctrl_e(&mut proba);
    jel.send(()).map_err(|h| h.to_string())?;
    // a tévesen elindított második küldés ennyi idő alatt biztosan a levelezőhöz érne
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(hamis.mellekletek().len(), 1);
    Ok(())
}

/// Színes bélyegképek minden rácsképre, hogy a kép ne üres csempéket mutasson.
fn belyegkepekkel(proba: &mut Proba) {
    const SZINEK: [[u8; 3]; 6] = [
        [0x47, 0x6d, 0xa2],
        [0xab, 0x3c, 0x32],
        [0x3e, 0x8b, 0x5a],
        [0xbf, 0x97, 0x28],
        [0x77, 0x5a, 0x96],
        [0x2f, 0x86, 0x8c],
    ];
    let mut allapot = proba.kezelo.allapot.borrow_mut();
    let fotok = allapot.fotok.clone();
    for (id, foto) in fotok.iter().enumerate() {
        let szin = SZINEK[id % SZINEK.len()];
        let rgb = szin.iter().copied().cycle().take(320 * 240 * 3).collect();
        let pixelek = pr_thumbs::belyegkep::Pixelek {
            szel: 320,
            mag: 240,
            rgb,
        };
        allapot.kep_erkezett(id, foto, Some(pixelek));
    }
}

/// Az ablak képpontjai a megadott szélességen, 680 px magasan.
fn ablakkep(proba: &Proba, szelesseg: u32) -> Result<image::RgbImage, String> {
    proba
        .ablak
        .set_size(slint::PhysicalSize::new(szelesseg, 680));
    slint::platform::update_timers_and_animations();
    proba.ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); (szelesseg * 680) as usize];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szelesseg as usize);
    });
    let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    image::RgbImage::from_raw(szelesseg, 680, nyers).ok_or_else(|| "hibás képméret".to_owned())
}

/// A terület eltérése a PicasaPy képétől `FELULETHUSEG:` sorral; igaz, ha legfeljebb 5%.
/// `maszk_szel`: a terület bal szélének ennyi oszlopa nem számít.
fn hasonlit(
    allapot: &str,
    referencia: &str,
    kep: &image::RgbImage,
    (x, y, szel, mag): (u32, u32, u32, u32),
    maszk_szel: u32,
) -> Result<bool, String> {
    let py = image::open(crate::kepernyokep::picasapy_referencia_fajl(referencia)?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let vag = |forras: &image::RgbImage| {
        image::imageops::crop_imm(forras, x + maszk_szel, y, szel - maszk_szel, mag).to_image()
    };
    let elteres = crate::kepernyokep::kepek_osszevetese(&vag(&py), &vag(kep), 64)?;
    let maszkolt = match maszk_szel {
        0 => String::new(),
        _ => format!(" maszkolt_pixel={}", maszk_szel * mag),
    };
    std::io::Write::write_all(
        &mut std::io::stdout(),
        format!(
            "FELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}{maszkolt}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        )
        .as_bytes(),
    )
    .map_err(|hiba| hiba.to_string())?;
    Ok(elteres.egyezik(0.05))
}

#[test]
fn az_email_gomb_es_a_kerdes_a_picasapy_kepet_koveti() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let _hamis = rogzito("983-kep")?;
    let nevek: Vec<String> = (0..25).map(|i| format!("{i:02}.jpg")).collect();
    let _tar = kepes_mappa(&mut proba, &nevek)?;
    belyegkepekkel(&mut proba);
    proba.kezelo.modell.ujraepit();
    proba.kep_kattintas(0, &[])?;
    lep(&mut proba);
    // a mutató a gombokról elkerül, hogy lebegés ne színezzen
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(5.0, 100.0),
        });
    let kijeloles = ablakkep(&proba, 1200)?;
    let referencia = "picasapy-email-983/picasapy-1200x680-kijeloles.png";
    let gomb = hasonlit(
        "talca_email_gomb",
        referencia,
        &kijeloles,
        (634, 635, 53, 36),
        0,
    )?;
    // a bal szomszéd (Nyomtatás) itt még szürke, mert a PicaRust nem nyomtat: maszkolva
    let szomszedok = hasonlit(
        "talca_email_szomszedokkal",
        referencia,
        &kijeloles,
        (579, 635, 163, 36),
        53,
    )?;

    ablakkep(&proba, 1000)?;
    proba.kep_kattintas(6, &[])?;
    proba.kep_kattintas(30, &[Key::Shift])?;
    bal(&mut proba, LEVEL_GOMB);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(5.0, 100.0),
        });
    let kerdes = ablakkep(&proba, 1000)?;
    let kerdes_jo = hasonlit(
        "email_kerdes_25_kep",
        "picasapy-email-983/picasapy-1000x680-kerdes.png",
        &kerdes,
        (334, 291, 332, 99),
        0,
    )?;
    assert!(
        gomb && szomszedok && kerdes_jo,
        "5% fölötti eltérés, lásd a FELULETHUSEG sorokat"
    );
    Ok(())
}
