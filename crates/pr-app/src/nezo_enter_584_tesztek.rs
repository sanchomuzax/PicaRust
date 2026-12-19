//! A #584 Enter-útjainak valódi UI-eseményes és PicasaPy-képpontos próbái.

use super::VagasProba;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::munkasok::Foto;
use crate::EffektAllapot;
use image::{ImageFormat, RgbImage};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, SharedString};
use std::io::{Cursor, Write};
use std::path::Path;

const FELULET_X: u32 = 0;
const FELULET_Y: u32 = 29;
const FELULET_SZELESSEG: u32 = 1000;
const FELULET_MAGASSAG: u32 = 605;
const KUSZOB: u8 = 64;

fn racs_kattintasi_pont(index: usize) -> (f32, f32) {
    let racs_szel = 1000.0 - 278.0;
    let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
    (
        272.0 + cella_szel * (index as f32 + 0.5),
        90.0 + 135.0 + 9.0 + 72.0,
    )
}

fn nezot_nyit_valodi_dupla_kattintassal(
    p: &mut VagasProba,
    index: usize,
) -> Result<(), String> {
    let (x, y) = racs_kattintasi_pont(index);
    p.dupla_kattint(x, y);
    p.varj("a képnéző megnyílik", |p| {
        p.app.get_nezo_nyitva()
            && p.kezelo.allapot.borrow().nezett == Some(index)
            && p.app.get_szerkeszto_allapot().szerkesztheto
    })
}

fn enter_modositoval(p: &mut VagasProba, modosito: Key) {
    let ablak = p.app.window();
    let modosito_szoveg: SharedString = modosito.into();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: modosito_szoveg.clone(),
    });
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Return.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Return.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: modosito_szoveg,
    });
    let _ = p.rajzol();
}

fn picasapyval_osszevet(
    p: &mut VagasProba,
    nev: &str,
    referencia: &str,
    kimeneti_ut: &Path,
) -> Result<RgbImage, String> {
    let rust = p.rajzol();
    rust.save(kimeneti_ut).map_err(|hiba| hiba.to_string())?;
    let py_ut = picasapy_referencia_fajl(&format!("picasapy-enter-584/{referencia}"))?;
    let py = image::open(py_ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let rust_resz = image::imageops::crop_imm(
        &rust,
        FELULET_X,
        FELULET_Y,
        FELULET_SZELESSEG,
        FELULET_MAGASSAG,
    )
    .to_image();
    let py_resz = image::imageops::crop_imm(
        &py,
        FELULET_X,
        FELULET_Y,
        FELULET_SZELESSEG,
        FELULET_MAGASSAG,
    )
    .to_image();
    let elteres = kepek_osszevetese(&rust_resz, &py_resz, KUSZOB)?;
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={FELULET_X},{FELULET_Y},{FELULET_SZELESSEG}x{FELULET_MAGASSAG} kuszob={KUSZOB} eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        elteres.eltero_arany() <= 0.05,
        "A PicasaPy offscreen képeivel való eltérés {:.2}%, legfeljebb 5% lehet",
        elteres.eltero_arany() * 100.0
    );
    Ok(rust)
}

fn kiadas_kep(neve: &str, kep: &RgbImage) -> Result<(), String> {
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(kep.clone())
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    let hexa: String = png
        .get_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    for (sorszam, darab) in hexa.as_bytes().chunks(4000).enumerate() {
        let fejlec = format!("KIADASKEP {neve} {sorszam} ");
        let stdout = std::io::stdout();
        let mut stdout = stdout.lock();
        stdout
            .write_all(fejlec.as_bytes())
            .and_then(|_| stdout.write_all(darab))
            .and_then(|_| stdout.write_all(b"\n"))
            .map_err(|hiba| hiba.to_string())?;
    }
    std::io::stdout()
        .flush()
        .map_err(|hiba| hiba.to_string())
}

fn ket_foto(mappa: &Path) -> Result<Vec<Foto>, String> {
    std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    ["minta-0.jpg", "minta-1.jpg"]
        .into_iter()
        .enumerate()
        .map(|(index, nev)| {
            let forras = picasapy_referencia_fajl(&format!("picasapy-enter-584/{nev}"))?;
            let ut = mappa.join(format!("kep-{index}.jpg"));
            std::fs::copy(forras, &ut).map_err(|hiba| hiba.to_string())?;
            let meret = std::fs::metadata(&ut)
                .map_err(|hiba| hiba.to_string())?
                .len();
            Ok(Foto {
                ut,
                meret,
                mtime_ns: index as i128 + 1,
            })
        })
        .collect()
}

#[test]
fn nezo_enter_584_valodi_ui_esemenyekkel_es_picasapy_meressel() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("584-enter-valodi-ui")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let fotok = ket_foto(&album)?;
    let album = album.clone();
    let kepek = fotok.clone();
    let kimenet = alap.0.clone();

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = VagasProba::uj_merettel(&album, &kepek, 1000, 680)?;
        assert!(!p.app.get_nezo_egy_kattintas_kilepes());
        let _ = p.rajzol();
        nezot_nyit_valodi_dupla_kattintassal(&mut p, 0)?;

        // A PicasaPy meres_3_shift_meta_alapertelmezes.py szerint Shift és Meta
        // mellett is a néző bezárása az alapértelmezett út.
        for modosito in [Key::Shift, Key::Meta] {
            enter_modositoval(&mut p, modosito);
            assert!(
                !p.app.get_nezo_nyitva(),
                "A PicasaPy meres_3_shift_meta_alapertelmezes.py szerint {modosito:?}+Enter bezárja a nézőt"
            );
            nezot_nyit_valodi_dupla_kattintassal(&mut p, 0)?;
        }

        // Alt+Enter Shortcut nélkül a PicasaPy meres_2_modositos_enter.py szerint visszalép.
        enter_modositoval(&mut p, Key::Alt);
        assert!(
            !p.app.get_nezo_nyitva(),
            "A PicasaPy meres_2_modositos_enter.py szerint Alt+Enter bezárja a nézőt eszköz nélkül"
        );
        nezot_nyit_valodi_dupla_kattintassal(&mut p, 0)?;

        // A crop és az effektpanel valódi eszköznyitási útja egérkattintás.
        p.kattint(59.0, 152.0);
        p.varj("a Vágás eszköz megnyílik", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
        })?;
        p.billentyu(Key::Return);
        assert!(
            p.app.get_nezo_nyitva()
                && p.kezelo.allapot.borrow().nezett == Some(0)
                && p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop",
            "A PicasaPy meres_1_crop_enter_kijeloles_nelkul.py szerint Enter kijelölés nélkül nem változtat az állapoton"
        );
        p.kattint(164.0, 97.0);
        assert_eq!(
            p.app.global::<EffektAllapot>().get_ful(),
            0,
            "A PicasaPy meres_5_crop_es_effekt.py szerint nyitott Vágásnál az effektfül nem nyitható meg"
        );
        assert!(!p.app.global::<EffektAllapot>().get_param_panel_nyitva());

        // A PicasaPy meres_1_crop_enter_kijeloles_nelkul.py szerint a valódi crop-keret Enterre
        // elfogadódik, és a következő fotó nyílik meg.
        let (fx, fy, fw, fh) = p.festett_kep_doboz();
        p.huz(fx + fw * 0.2, fy + fh * 0.2, fx + fw * 0.7, fy + fh * 0.7);
        assert!(p.app.global::<crate::VagasAllapot>().get_sel_van());
        p.billentyu(Key::Return);
        p.varj("Enter elfogadja a crop-ot és elmenti a crop64 kulcsot", |p| {
            p.app.get_nezo_nyitva()
                && p.kezelo.allapot.borrow().nezett == Some(1)
                && p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
                && std::fs::read_to_string(&ini).is_ok_and(|s| s.contains("crop64="))
        })?;
        assert!(
            std::fs::read_to_string(&ini).is_ok_and(|s| s.contains("crop64=")),
            "A PicasaPy mérés szerint Enter elfogadta a crop-kijelölést; a .picasa.ini crop64= kulcsa hiányzik"
        );
        let crop_kep = picasapyval_osszevet(
            &mut p,
            "584-vagas-enter-elfogadva",
            "picasapy-enter-584-crop-enter.png",
            &kimenet.join("picarust-crop-enter.png"),
        )?;
        kiadas_kep("nezo-enter-584-crop", &crop_kep)?;

        // Vágásból Esc, majd Esc a nézőből; az újranyitás a valódi rácsdupla-kattintás.
        p.billentyu(Key::Escape);
        assert!(p.app.get_nezo_nyitva());
        p.billentyu(Key::Escape);
        assert!(!p.app.get_nezo_nyitva());
        nezot_nyit_valodi_dupla_kattintassal(&mut p, 0)?;

        // A PicasaPy meres_4_mappavegi_enter.py szerint a Straighten Entere lapoz és bezárja
        // az eszközt; a következő fotó a mappa utolsó eleme.
        p.kattint(140.0, 152.0);
        p.varj("a Kiegyenesítés megnyílik", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "tilt"
        })?;
        p.billentyu(Key::Return);
        p.varj("Kiegyenesítés Enterre a következő fotóra lapoz", |p| {
            p.kezelo.allapot.borrow().nezett == Some(1)
                && p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
        })?;
        let tilt_kep = picasapyval_osszevet(
            &mut p,
            "584-kiegyenesites-enter-lapoz",
            "picasapy-enter-584-tilt-enter.png",
            &kimenet.join("picarust-tilt-enter.png"),
        )?;
        kiadas_kep("nezo-enter-584-tilt", &tilt_kep)?;

        // A PicasaPy mérés szerint a mappa utolsó képén a lapozás nem zárja be az eszközt.
        p.kattint(140.0, 152.0);
        p.varj("kiegyenesítés a mappa utolsó fotóján megnyílik", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "tilt"
        })?;
        p.billentyu(Key::Return);
        assert!(
            p.app.get_nezo_nyitva()
                && p.kezelo.allapot.borrow().nezett == Some(1)
                && p.app.get_szerkeszto_allapot().aktiv_eszkoz == "tilt",
            "A PicasaPy meres_4_mappavegi_enter.py szerint az utolsó fotón a Kiegyenesítés nyitva marad"
        );
        p.billentyu(Key::Escape);

        // A PicasaPy meres_4_mappavegi_enter.py szerint a Radblur panel utolsó képen Enterre
        // nyitva marad; a panelt a valódi fülnyitás és csempekattintás állítja elő.
        p.kattint(118.0, 97.0);
        p.varj("az effektcsempék betöltődnek", |p| {
            p.app.global::<EffektAllapot>().get_csempek().row_count() == 12
        })?;
        p.kattint(139.0, 349.0);
        p.varj("a Lágy fókusz paraméterpanel megnyílik", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_nyitva()
        })?;
        p.billentyu(Key::Return);
        assert!(
            p.app.get_nezo_nyitva()
                && p.kezelo.allapot.borrow().nezett == Some(1)
                && p.app.global::<EffektAllapot>().get_param_panel_nyitva(),
            "A PicasaPy meres_4_mappavegi_enter.py szerint a Radblur panel Enterre nyitva marad a mappa végén"
        );

        // A PicasaPy meres_5_crop_es_effekt.py szerint egyidejű, látható Crop és paraméterpanel
        // állapot nem állítható elő. A PicaRust a paraméterpanelt felfüggeszti, így a két UI-út
        // nem jelenik meg aktívan egyszerre. Az Enter ágát ezen a nem mérhető állapoton nem állítjuk.
        p.kattint(25.0, 97.0);
        p.varj("a paraméterpanel felfüggesztődik a fülsáv váltásakor", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_felfuggesztve()
        })?;
        p.kattint(59.0, 152.0);
        p.varj("a felfüggesztett panel mellett a Crop nyílik meg", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
                && p.app.global::<EffektAllapot>().get_param_panel_felfuggesztve()
        })?;
        assert!(p.app.get_nezo_nyitva());
        Ok(())
    })
    .join()
    .map_err(|_| "a #584 valódi UI-eseményteszt pánikolt".to_owned())?
}

#[test]
fn ctrl_enter_nyitott_vagassal_nem_zarja_be_es_nem_lapoz() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("584-ctrl-enter-vagassal")?;
    let album = alap.0.join("album");
    let kepek = ket_foto(&album)?;
    let album = album.clone();

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = VagasProba::uj_merettel(&album, &kepek, 1000, 680)?;
        let _ = p.rajzol();
        nezot_nyit_valodi_dupla_kattintassal(&mut p, 0)?;
        p.kattint(59.0, 152.0);
        p.varj("a Vágás eszköz megnyílik", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
        })?;

        // Ez az utolsó esemény: a PicasaPy Shortcut lefut, az esetleges lemezműveletet a próba
        // nem dolgozza fel, de a néző és a nyitott eszköz állapotát ellenőrzi.
        enter_modositoval(&mut p, Key::Control);
        assert!(
            p.app.get_nezo_nyitva()
                && p.kezelo.allapot.borrow().nezett == Some(0)
                && p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop",
            "A PicasaPy meres_2_modositos_enter.py szerint Ctrl+Enter nyitott Croppal a Shortcuté, nem zárja be és nem lapozza a nézőt"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a Ctrl+Enter crop-teszt pánikolt".to_owned())?
}

