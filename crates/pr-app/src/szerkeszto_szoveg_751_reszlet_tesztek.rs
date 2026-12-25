//! A Szöveg eszköz részleteinek mérése a PicasaPy képeihez (#751): körvonal,
//! aláhúzás, kétsoros felirat, színkerék, betűlista és megerősítő ablak. A
//! minta `.picasa.ini`-t is a PicasaPy írta, a referenciakészlet része.

use super::szoveg_751::{nagy_kepet_nyit, panelt_nyit};
use super::*;
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk, SzovegErtek};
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

/// Kivágás mindkét képből és összevetés: (eltérő, összes) képpont.
fn merj(kep: &RgbImage, resz: &Resz, mappa: &Path) -> Result<(usize, usize), String> {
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
        "{}: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        // az ellenpróba szándékos eltérése nem felülethűségi mérés
        ["FELULETHUSEG", "ELLENPROBA"][usize::from(nev.starts_with("ellen-"))],
        e.eltero_pixel,
        e.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    Ok((e.eltero_pixel, e.osszes_pixel))
}

/// Legfeljebb 5% eltérés.
fn ot_szazalek((eltero, osszes): (usize, usize)) -> bool {
    eltero * 20 <= osszes
}

/// A körvonal és az aláhúzás küszöbe ezrelékben: a mért 0,4% és 0,0% fölött,
/// de jóval az alatt, amennyi a hiányuk (lásd az ellenpróbát).
const KORVONAL_EZRELEK: usize = 10;
const ALAHUZAS_EZRELEK: usize = 5;
/// A kétsoros teljes terület mért eltérése (a PicasaPy egy sorba rajzolja):
/// kevesebb a hiányzó második sort, több az elrontottat jelzi.
const TOBBSOROS_ELTERES: std::ops::RangeInclusive<usize> = 3300..=4200;

fn ezrelekben_belul((eltero, osszes): (usize, usize), ezrelek: usize) -> bool {
    eltero * 1000 <= osszes * ezrelek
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
            if !ot_szazalek(merj(kep, &resz, &ki)?) {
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
        let korvonal = merj(&kep, &felirat("szoveg-korvonal", 48, 96, 280, 76), &ki)?;
        assert!(
            ezrelekben_belul(korvonal, KORVONAL_EZRELEK),
            "körvonal: {korvonal:?}"
        );
        let alahuzas = merj(&kep, &felirat("szoveg-alahuzas", 48, 212, 280, 70), &ki)?;
        assert!(
            ezrelekben_belul(alahuzas, ALAHUZAS_EZRELEK),
            "aláhúzás: {alahuzas:?}"
        );
        ellenoriz(&kep, felirat("szoveg-tobbsoros-elso-sor", 48, 300, 144, 46))?;
        // A két sor külön sávban: az első és a második sorban is vannak fehér
        // betűképpontok, köztük a sortávolság látszik.
        let feher_sorban = |y0: u32, y1: u32| {
            (y0..y1)
                .flat_map(|y| (bal + 48..bal + 280).map(move |x| (x, y)))
                .filter(|&(x, y)| kep.get_pixel(x, y).0 == [255, 255, 255])
                .count()
        };
        let sor1 = feher_sorban(felso + 300, felso + 340);
        let sor2 = feher_sorban(felso + 345, felso + 395);
        assert!(
            sor1 > 80 && sor2 > 80,
            "a kétsoros szöveg mindkét sora rajzolódjon: {sor1}, {sor2}"
        );
        // A PicasaPy a kétsoros feliratot egy sorba teszi, a PicaRust a jegy
        // szerint két sorba: a teljes terület a mért eltéréshez kötött.
        let (teljes, _) = merj(
            &kep,
            &felirat("szoveg-tobbsoros-teljes", 48, 300, 380, 100),
            &ki,
        )?;
        assert!(TOBBSOROS_ELTERES.contains(&teljes), "kétsoros: {teljes}");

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

/// A minta `.picasa.ini` aláhúzás és körvonal nélkül.
fn disz_nelkul(ini: &str) -> Result<String, String> {
    let sorok: Vec<String> = ini
        .lines()
        .map(|sor| {
            let Some(ertek) = sor.strip_prefix("text=") else {
                return Ok(sor.to_owned());
            };
            let SzovegErtek::Blokkok(mut blokkok) = SzovegErtek::ertelmez(ertek) else {
                return Err("a minta felirata értelmezhető".to_owned());
            };
            for blokk in &mut blokkok {
                blokk.korvonal_vastagsag = 0.0;
                blokk.stilus_beallitasa(
                    blokk.felkover(),
                    blokk.dolt(),
                    false,
                    blokk.igazitas(),
                    false,
                );
            }
            Ok(format!("text={}", sorosit(&blokkok)))
        })
        .collect::<Result<_, String>>()?;
    Ok(sorok.join("\n") + "\n")
}

/// Ellenpróba: aláhúzás és körvonal nélkül a két mérésnek el kell buknia.
#[test]
fn tdd751_alahuzas_es_korvonal_nelkul_a_meres_elbukik() -> Result<(), String> {
    let mappa = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-ellenproba")?;
    let album = mappa.0.join("album");
    let minta = RgbImage::from_pixel(608, 456, Rgb(HATTER));
    let foto = foto_iras(&album.join("kep-0.png"), &minta, ImageFormat::Png)?;
    let ini = std::fs::read_to_string(referencia("minta.ini")?).map_err(|h| h.to_string())?;
    std::fs::write(album.join(".picasa.ini"), disz_nelkul(&ini)?).map_err(|h| h.to_string())?;
    let ki = mappa.0.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        let kep = allo_kep(&mut p);
        let (bal, felso, ..) = fotoresz(&kep)?;
        for (nev, y, mag, ezrelek) in [
            ("ellenproba-korvonal", 96, 76, KORVONAL_EZRELEK),
            ("ellenproba-alahuzas", 212, 70, ALAHUZAS_EZRELEK),
        ] {
            let resz = Resz {
                nev,
                sajat: (bal + 48, felso + y),
                kep: "blokkok.png",
                vart: (48, y),
                meret: (280, mag),
            };
            let meres = merj(&kep, &resz, &ki)?;
            assert!(!ezrelekben_belul(meres, ezrelek), "{nev}: {meres:?}");
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// A feliratban egérrel kijelölt betűk a PicasaPy kiemelésével.
#[test]
fn tdd751_a_kijeloles_a_picasapy_kepehez_merve() -> Result<(), String> {
    let mappa = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-kijeloles-meres")?;
    let album = mappa.0.join("album");
    let minta = RgbImage::from_pixel(608, 456, Rgb(HATTER));
    let foto = foto_iras(&album.join("kep-0.png"), &minta, ImageFormat::Png)?;
    let mut blokk = SzovegBlokk::uj("Kijelölés".to_owned(), 0.5, 0.03);
    blokk.betutipus = "Open Sans".to_owned();
    blokk.meret = 48.0 / 360.0;
    std::fs::write(
        album.join(".picasa.ini"),
        format!(
            "[kep-0.png]\ntext={}\ntextactive=1\n",
            sorosit(std::slice::from_ref(&blokk))
        ),
    )
    .map_err(|h| h.to_string())?;
    let ki = mappa.0.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        let kep = allo_kep(&mut p);
        let (bal, felso, _, mag) = fotoresz(&kep)?;
        let szelesseg = |jelek: &str| {
            let globalis = p.app.global::<crate::SzovegAllapot>();
            let betu = (48.0 * mag as f32 / 360.0).round();
            globalis
                .invoke_szoveg_render(
                    jelek.into(),
                    blokk.betutipus.clone().into(),
                    betu,
                    false,
                    false,
                    false,
                    0,
                    globalis.get_kitolto(),
                    globalis.get_korvonal(),
                    0.0,
                    false,
                    1.0,
                    0.0,
                    globalis.get_betu_verzio(),
                    -1,
                    -1,
                )
                .doboz_szel
        };
        // „jelö": a harmadik betűtől a hatodikig, mint a PicasaPy-képen
        let (tol, ig) = (szelesseg("Ki"), szelesseg("Kijelö"));
        let x = bal as f32 + 0.5 * 608.0;
        let y = felso as f32 + 0.03 * 456.0 + 40.0;
        let pont = |x: f32| LogicalPosition::new(x, y);
        let ablak = p.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved {
            position: pont(x + tol),
        });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: pont(x + tol),
            button: PointerEventButton::Left,
        });
        ablak.dispatch_event(WindowEvent::PointerMoved {
            position: pont(x + ig),
        });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: pont(x + ig),
            button: PointerEventButton::Left,
        });
        let kep = allo_kep(&mut p);
        let resz = Resz {
            nev: "szoveg-kijelolt-betuk",
            sajat: (bal + 296, felso + 8),
            kep: "kijeloles.png",
            vart: (0, 0),
            meret: (240, 96),
        };
        let meres = merj(&kep, &resz, &ki)?;
        assert!(ot_szazalek(meres), "kijelölés: {meres:?}");
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// Ellenpróba az 5 százalékos képküszöbökre: ha az adott felületi elem vagy
/// kiemelés hiányzik, minden 5 százalékos mérés elbukik.
#[test]
fn tdd751_ot_szazalekos_kepkuszobok_ellenprobaja() -> Result<(), String> {
    let mappa = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-5szazalek-ellen")?;
    let album = mappa.0.join("album");
    let minta = RgbImage::from_pixel(608, 456, Rgb(HATTER));
    let foto = foto_iras(&album.join("kep-0.png"), &minta, ImageFormat::Png)?;
    let mut blokk = SzovegBlokk::uj("Kijelölés".to_owned(), 0.5, 0.03);
    blokk.betutipus = "Open Sans".to_owned();
    blokk.meret = 48.0 / 360.0;
    std::fs::write(
        album.join(".picasa.ini"),
        format!(
            "[kep-0.png]\ntext={}\ntextactive=1\n",
            sorosit(std::slice::from_ref(&blokk))
        ),
    )
    .map_err(|h| h.to_string())?;
    let ki = mappa.0.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        let kep = allo_kep(&mut p);
        let (bal, felso, ..) = fotoresz(&kep)?;
        for (nev, fajl, sajat, vart, meret) in [
            (
                "ellen-szinkerek",
                "szinkerek.png",
                (10, 337),
                (0, 0),
                (225, 225),
            ),
            (
                "ellen-betulista",
                "betulista.png",
                (80, 211),
                (0, 0),
                (190, 84),
            ),
            (
                "ellen-megerosito",
                "megerosito.png",
                (334, 276),
                (0, 0),
                (332, 128),
            ),
            (
                "ellen-kijeloles",
                "kijeloles.png",
                (bal + 296, felso + 8),
                (0, 0),
                (240, 96),
            ),
            (
                "ellen-tobbsoros-elso-sor",
                "blokkok.png",
                (bal + 48, felso + 300),
                (48, 300),
                (144, 46),
            ),
        ] {
            let resz = Resz {
                nev,
                sajat,
                kep: fajl,
                vart,
                meret,
            };
            let meres = merj(&kep, &resz, &ki)?;
            assert!(
                !ot_szazalek(meres),
                "{nev}: az ellenpróbának 5% fölött kell eltérnie ({meres:?})"
            );
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}
