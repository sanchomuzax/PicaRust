//! Az Eszközök, Nyelv almenü és a megerősítő ablaka (#997): valódi kattintással és billentyűvel,
//! a futó PicasaPy mért viselkedése és képe szerint (referencia/picasapy-nyelv).

use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use image::{imageops, Rgb, RgbImage};
use slint::{ComponentHandle, Model, Rgb8Pixel};

use super::probapad::Rajzolt;
use super::{Proba, MAGAS, SZELES};
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet_generalt::BeallitasokAllapot;
use crate::menusor::fomenuk;
use crate::FigyelmeztetoAllapot;

const KERDES: i32 = 7;
const KULCS: &str = "general/language_pending";
const TETELEK: [&str; 3] = [
    "menuLanguageSystem",
    "menuLanguageEnglish",
    "menuLanguageHungarian",
];

// a mért kérdés elemeinek közepe (referencia/picasapy-nyelv/geometria.txt)
const IGEN: (f32, f32) = (518.0, 400.0);
const NEM: (f32, f32) = (571.0, 400.0);
const MEGSE: (f32, f32) = (631.0, 400.0);

/// A próba saját, üres adatmappája és a beállításmentő; a mappa a próba végén törlődik.
struct Tar {
    mappa: PathBuf,
    iro: Rc<BeallitasIro>,
}

impl Tar {
    fn uj(p: &Proba, nev: &str) -> Result<Self, String> {
        let mappa =
            std::env::temp_dir().join(format!("picarust-997-nyelv-{}-{nev}", std::process::id()));
        std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
        let iro = Rc::new(BeallitasIro::indit(mappa.clone()));
        crate::nyelvvaltas::bekot(&p.app, Some(Rc::clone(&iro)));
        Ok(Self { mappa, iro })
    }

    /// A lemezen várakozó nyelv, a sorban álló mentések lefutása után.
    fn mentett(&self) -> Option<String> {
        assert!(
            self.iro.varj_hataridovel(Duration::from_secs(10)),
            "a mentés"
        );
        beallitas_tar::ertek(&self.mappa, KULCS)
    }
}

impl Drop for Tar {
    fn drop(&mut self) {
        // a próba ideiglenes mappája: a törlés hibája nem befolyásolja az eredményt
        drop(std::fs::remove_dir_all(&self.mappa));
    }
}

fn nyelv(p: &Proba) -> String {
    p.app.global::<BeallitasokAllapot>().get_nyelv().to_string()
}

fn allit(p: &Proba, kod: &str) {
    p.app.global::<BeallitasokAllapot>().set_nyelv(kod.into());
}

fn ablak(p: &Proba) -> i32 {
    p.app.global::<FigyelmeztetoAllapot>().get_ablak()
}

/// Eszközök, majd a Nyelv sorára kattintva a kirajzolt almenü sorai.
fn almenu(p: &Proba) -> Result<Vec<Rajzolt>, String> {
    let eszkozok = fomenuk()
        .iter()
        .position(|menu| menu.azonosito == "menuTools")
        .ok_or("nincs Eszközök menü")?;
    let menu = p.menut_nyit(eszkozok)?;
    let pont = p.keresd(&menu, "menuToolsLanguage")?;
    let panel = p.tetel(pont.panel, pont.sor)?.almenu;
    p.al_almenut_bezar();
    p.rajzoltak.borrow_mut().clear();
    p.sorra_kattint(&pont);
    Ok(p.panel_sorai(panel))
}

/// A nyelv kiválasztása az almenüben, valódi kattintással.
fn valaszt(p: &Proba, azonosito: &str) -> Result<(), String> {
    let sorok = almenu(p)?;
    let pont = p.keresd(&sorok, azonosito)?;
    assert!(
        !p.tetel(pont.panel, pont.sor)?.tiltott,
        "{azonosito} nem szürke"
    );
    p.sorra_kattint(&pont);
    Ok(())
}

fn kerdest_nyit(p: &Proba) -> Result<(), String> {
    valaszt(p, "menuLanguageEnglish")?;
    assert_eq!(ablak(p), KERDES, "a kérdés megnyílt");
    Ok(())
}

fn pipak(p: &Proba) -> Result<Vec<bool>, String> {
    let sorok = almenu(p)?;
    TETELEK
        .iter()
        .map(|azonosito| {
            let pont = p.keresd(&sorok, azonosito)?;
            let tetel = p.tetel(pont.panel, pont.sor)?;
            assert!(!tetel.tiltott, "{azonosito} nem szürke");
            Ok(tetel.pipalt)
        })
        .collect()
}

#[test]
fn a_nyelv_almenu_elo_tetelei_a_mostani_nyelvet_pipaljak() -> Result<(), String> {
    let p = Proba::uj()?;
    assert_eq!(pipak(&p)?, [false, false, true], "magyar");
    allit(&p, "en");
    assert_eq!(pipak(&p)?, [false, true, false], "angol");
    allit(&p, "system");
    assert_eq!(pipak(&p)?, [true, false, false], "rendszer");
    Ok(())
}

#[test]
fn a_rendszer_tetel_a_teruleti_beallitast_is_kiirja() -> Result<(), String> {
    let p = Proba::uj()?;
    p.app
        .global::<BeallitasokAllapot>()
        .set_rendszer_utotag("hu-HU".into());
    let sorok = almenu(&p)?;
    let pont = p.keresd(&sorok, "menuLanguageSystem")?;
    assert_eq!(pont.felirat, "Alapértelmezett rendszerbeállítás (hu-HU)");
    Ok(())
}

#[test]
fn a_mas_nyelv_kerdest_nyit_es_az_igen_menti() -> Result<(), String> {
    let p = Proba::uj()?;
    let tar = Tar::uj(&p, "igen")?;
    for (azonosito, kod) in [
        ("menuLanguageEnglish", "en"),
        ("menuLanguageSystem", "system"),
    ] {
        allit(&p, "hu");
        valaszt(&p, azonosito)?;
        assert_eq!(ablak(&p), KERDES, "a kérdés megnyílt");
        let sorok: Vec<String> = p
            .app
            .global::<FigyelmeztetoAllapot>()
            .get_sorok()
            .iter()
            .map(|sor| sor.to_string())
            .collect();
        assert_eq!(
            sorok,
            [
                "Módosítja a PicaRust kezelőfelületének nyelvét?",
                "",
                "A változás a program következő megnyitásakor lép",
                "érvénybe.",
            ]
        );
        assert_eq!(nyelv(&p), "hu", "a kérdés előtt nem vált");
        p.kattint(IGEN.0, IGEN.1);
        assert_eq!(ablak(&p), 0, "az Igen bezárja");
        assert_eq!(nyelv(&p), kod, "a választott nyelv");
        assert_eq!(tar.mentett().as_deref(), Some(kod), "a lemezen");
    }
    Ok(())
}

#[test]
fn a_nem_a_megse_az_esc_es_a_mellekattintas_nem_ment() -> Result<(), String> {
    let p = Proba::uj()?;
    let tar = Tar::uj(&p, "elvetes")?;
    for (nev, pont) in [("Nem", NEM), ("Mégse", MEGSE), ("mellé", (20.0, 660.0))] {
        kerdest_nyit(&p)?;
        p.kattint(pont.0, pont.1);
        assert_eq!(ablak(&p), 0, "{nev} bezárja");
    }
    kerdest_nyit(&p)?;
    p.billentyuzik("Esc")?;
    assert_eq!(ablak(&p), 0, "az Esc bezárja");
    assert_eq!(nyelv(&p), "hu");
    assert_eq!(tar.mentett(), None, "nincs mentés");
    Ok(())
}

#[test]
fn a_mar_kivalasztott_nyelv_nem_kerdez() -> Result<(), String> {
    let p = Proba::uj()?;
    valaszt(&p, "menuLanguageHungarian")?;
    assert_eq!(ablak(&p), 0);
    allit(&p, "en");
    valaszt(&p, "menuLanguageEnglish")?;
    assert_eq!(ablak(&p), 0);
    Ok(())
}

#[test]
fn a_kerdes_billentyui_a_picasapye() -> Result<(), String> {
    let p = Proba::uj()?;
    let tar = Tar::uj(&p, "billentyuk")?;
    kerdest_nyit(&p)?;
    // nyitáskor semmi sincs kijelölve: sem az Enter, sem a szóköz nem hat
    for billentyu in ["Enter", "Space"] {
        p.billentyuzik(billentyu)?;
        assert_eq!(ablak(&p), KERDES, "{billentyu} után nyitva marad");
    }
    let kor: Vec<i32> = (0..5)
        .map(|_| {
            p.billentyuzik("Tab")?;
            Ok(p.app.global::<FigyelmeztetoAllapot>().get_fokusz())
        })
        .collect::<Result<_, String>>()?;
    assert_eq!(kor, [1, 2, 3, 4, 1], "jelölő, Igen, Nem, Mégse, jelölő");
    // a jelölőn az Enter nem hat, a szóköz átkapcsolja
    p.billentyuzik("Enter")?;
    assert_eq!(ablak(&p), KERDES);
    p.billentyuzik("Space")?;
    assert!(p.app.global::<FigyelmeztetoAllapot>().get_kihagy());
    assert_eq!(ablak(&p), KERDES);
    // a Nem szóközre zár, mentés nélkül
    p.billentyuzik("Tab")?;
    p.billentyuzik("Tab")?;
    p.billentyuzik("Space")?;
    assert_eq!(ablak(&p), 0);
    assert_eq!(tar.mentett(), None);
    // az Igen Enterre ment
    kerdest_nyit(&p)?;
    p.billentyuzik("Tab")?;
    p.billentyuzik("Tab")?;
    p.billentyuzik("Enter")?;
    assert_eq!(ablak(&p), 0);
    assert_eq!(tar.mentett().as_deref(), Some("en"));
    Ok(())
}

fn kepre(kep: &[Rgb8Pixel]) -> RgbImage {
    RgbImage::from_fn(SZELES as u32, MAGAS as u32, |x, y| {
        let p = kep[y as usize * SZELES + x as usize];
        Rgb([p.r, p.g, p.b])
    })
}

/// Két, külön helyen álló téglalap összevetése; a `FELULETHUSEG:` sort a kimenetre írja.
fn osszevet(
    allapot: &str,
    (kep, (x, y)): (&RgbImage, (u32, u32)),
    (referencia, (rx, ry)): (&RgbImage, (u32, u32)),
    (szel, mag): (u32, u32),
) -> Result<(), String> {
    let a = imageops::crop_imm(kep, x, y, szel, mag).to_image();
    let b = imageops::crop_imm(referencia, rx, ry, szel, mag).to_image();
    let elteres = crate::kepernyokep::kepek_osszevetese(&a, &b, 64)?;
    let sor = format!(
        "\nFELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(
        elteres.eltero_pixel * 20 <= elteres.osszes_pixel,
        "{allapot}: az eltérés 5% fölötti ({}/{})",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}

fn referencia(nev: &str) -> Result<RgbImage, String> {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(&format!("picasapy-nyelv/{nev}"))?;
    Ok(image::open(ut).map_err(|h| h.to_string())?.into_rgb8())
}

#[test]
fn a_nyelv_kerdes_kepe_egyezik_a_picasapyval() -> Result<(), String> {
    let p = Proba::uj()?;
    kerdest_nyit(&p)?;
    let kep = kepre(&p.rajz());
    let vart = referencia("picasapy-nyelv-kerdes.png")?;
    for (nev, (x, y, szel, mag)) in [
        ("nyelv-kerdes", (334, 259, 332, 162)),
        ("nyelv-kerdes-szoveg", (340, 265, 320, 68)),
        ("nyelv-kerdes-jelolo", (340, 345, 154, 29)),
        ("nyelv-kerdes-gombok", (496, 386, 164, 29)),
    ] {
        osszevet(nev, (&kep, (x, y)), (&vart, (x, y)), (szel, mag))?;
    }
    Ok(())
}

#[test]
fn a_nyelv_almenu_sorai_egyeznek_a_picasapyval() -> Result<(), String> {
    let p = Proba::uj()?;
    p.app
        .global::<BeallitasokAllapot>()
        .set_rendszer_utotag("hu-HU".into());
    let sorok = almenu(&p)?;
    let kep = kepre(&p.rajz());
    let vart = referencia("picasapy-nyelv-menu.png")?;
    // a PicasaPy almenüjében a tételek között a többi nyelv áll: soronként vetjük össze. A
    // rendszer tétele a PicasaPy képén rámutatott (kék), ezért a feliratát a felirat próbája méri.
    for (nev, azonosito, mert) in [
        ("nyelv-menu-angol", "menuLanguageEnglish", (511, 262)),
        ("nyelv-menu-magyar", "menuLanguageHungarian", (511, 465)),
    ] {
        let sor = p.keresd(&sorok, azonosito)?;
        let hely = (sor.x.round() as u32, sor.y.round() as u32);
        osszevet(nev, (&kep, hely), (&vart, mert), (260, 29))?;
    }
    Ok(())
}
