//! A Szöveg eszköz részleteinek mérése a PicasaPy képeihez (#751): körvonal,
//! aláhúzás, kétsoros felirat, színkerék, betűlista és megerősítő ablak. A
//! minta `.picasa.ini`-t is a PicasaPy írta, a referenciakészlet része.

use super::szoveg_751::{nagy_kepet_nyit, panelt_nyit};
use super::*;
use slint::{ModelRc, SharedString, VecModel};
use std::path::Path;
use std::rc::Rc;

const HATTER: [u8; 3] = [40, 80, 120];
const KESZLET: &str = "picasapy-szoveg-reszletek";
const CSALADOK: [&str; 4] = ["Arial", "Liberation Sans", "DejaVu Sans", "Open Sans"];

fn referencia(nev: &str) -> Result<std::path::PathBuf, String> {
    crate::kepernyokep::picasapy_referencia_fajl(&format!("{KESZLET}/{nev}"))
}

/// A mért rész neve, helye a saját képen és a PicasaPy képén, mérete.
struct Resz {
    nev: &'static str,
    sajat: (u32, u32),
    kep: &'static str,
    vart: (u32, u32),
    meret: (u32, u32),
}

/// Kivágás mindkét képből és összevetés; igaz, ha legfeljebb 5% az eltérés.
fn merj(kep: &RgbImage, resz: &Resz, mappa: &Path) -> Result<bool, String> {
    let Resz {
        nev,
        sajat: (x, y),
        meret: (szel, mag),
        ..
    } = *resz;
    let kesz = mappa.join(format!("{nev}.png"));
    image::imageops::crop_imm(kep, x, y, szel, mag)
        .to_image()
        .save(&kesz)
        .map_err(|h| h.to_string())?;
    let teljes = image::open(referencia(resz.kep)?)
        .map_err(|h| h.to_string())?
        .to_rgb8();
    let vart = mappa.join(format!("{nev}-picasapy.png"));
    image::imageops::crop_imm(&teljes, resz.vart.0, resz.vart.1, szel, mag)
        .to_image()
        .save(&vart)
        .map_err(|h| h.to_string())?;
    let e = crate::kepernyokep::png_osszevetese(&kesz, &vart, 64)?;
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        e.eltero_pixel, e.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    Ok(e.eltero_pixel * 20 <= e.osszes_pixel)
}

/// A nézőben kirajzolt egyszínű kép téglalapja: bal, felső, szélesség, magasság.
fn fotoresz(kep: &RgbImage) -> Result<(u32, u32, u32, u32), String> {
    let mut hatar: Option<(u32, u32, u32, u32)> = None;
    for (x, y, szin) in kep.enumerate_pixels() {
        if x > 280 && szin.0 == HATTER {
            let (a, b, c, d) = hatar.unwrap_or((x, y, x, y));
            hatar = Some((a.min(x), b.min(y), c.max(x), d.max(y)));
        }
    }
    let (a, b, c, d) = hatar.ok_or("nincs a kirajzolt kép a nézőben")?;
    Ok((a, b, c - a + 1, d - b + 1))
}

fn allo_kep(p: &mut Proba) -> RgbImage {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
    }
    p.rajzol()
}

#[test]
fn tdd751_reszletek_a_picasapy_kepehez_merve() -> Result<(), String> {
    let mappa = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-reszletek")?;
    let album = mappa.0.join("album");
    let minta = RgbImage::from_pixel(608, 456, Rgb(HATTER));
    let foto = foto_iras(&album.join("kep-0.png"), &minta, ImageFormat::Png)?;
    std::fs::copy(referencia("minta.ini")?, album.join(".picasa.ini"))
        .map_err(|h| h.to_string())?;
    let ki = mappa.0.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        let kep = allo_kep(&mut p);
        let (bal, felso, szel, mag) = fotoresz(&kep)?;
        assert_eq!((szel, mag), (608, 456), "a kép mérete, mint a PicasaPy-ban");

        let mut rossz = Vec::new();
        let mut ellenoriz = |kep: &RgbImage, resz: Resz| -> Result<(), String> {
            if !merj(kep, &resz, &ki)? {
                rossz.push(resz.nev);
            }
            Ok(())
        };
        // A feliratok a képhez képest ugyanott: a PicasaPy képe maga a fotó.
        let felirat = |nev, x, y, szel, mag| Resz {
            nev,
            sajat: (bal + x, felso + y),
            kep: "blokkok.png",
            vart: (x, y),
            meret: (szel, mag),
        };
        ellenoriz(&kep, felirat("szoveg-korvonal", 48, 96, 280, 76))?;
        ellenoriz(&kep, felirat("szoveg-alahuzas", 48, 212, 280, 70))?;
        ellenoriz(&kep, felirat("szoveg-tobbsoros-elso-sor", 48, 300, 144, 46))?;
        // A PicasaPy a kétsoros feliratot egy sorba teszi, a PicaRust a jegy
        // szerint két sorba: a teljes terület csak tájékoztató mérés.
        merj(
            &kep,
            &felirat("szoveg-tobbsoros-teljes", 48, 300, 380, 100),
            &ki,
        )?;

        let elougro = |nev, fajl, sajat, meret| Resz {
            nev,
            sajat,
            kep: fajl,
            vart: (0, 0),
            meret,
        };
        // Színkerék: a kitöltőszín melletti kis kör.
        p.kattint(91.0, 311.0);
        let kep = allo_kep(&mut p);
        ellenoriz(
            &kep,
            elougro("szoveg-szinkerek", "szinkerek.png", (10, 337), (225, 225)),
        )?;
        p.kattint(330.0, 150.0);

        // Betűlista: ugyanaz a négy család, mint a PicasaPy-képen. A nyitás
        // után állítjuk be, és ütem nélkül rajzolunk, hogy a háttérből érkező
        // betűkatalógus ne írja felül a kép előtt.
        p.kattint(170.0, 200.0);
        let nevek: Vec<SharedString> = CSALADOK.iter().map(|&n| n.into()).collect();
        p.app
            .global::<crate::SzovegAllapot>()
            .set_betutipusok(ModelRc::from(Rc::new(VecModel::from(nevek))));
        slint::platform::update_timers_and_animations();
        let _ = p.rajzol();
        let kep = p.rajzol();
        ellenoriz(
            &kep,
            elougro("szoveg-betulista", "betulista.png", (80, 211), (190, 84)),
        )?;
        p.kattint(170.0, 200.0);

        // Megerősítő ablak: nem üres piszkozatnál a felirat átvétele kérdez.
        p.kattint(140.0, 170.0);
        assert!(p
            .app
            .global::<crate::SzovegAllapot>()
            .get_felirat_kerdes_nyitva());
        let kep = allo_kep(&mut p);
        ellenoriz(
            &kep,
            elougro(
                "szoveg-megerosito",
                "megerosito.png",
                (334, 276),
                (332, 128),
            ),
        )?;
        assert!(rossz.is_empty(), "5% fölötti eltérés: {rossz:?}");
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}
