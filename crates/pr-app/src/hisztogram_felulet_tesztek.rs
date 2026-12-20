//! A képnéző alsó hisztogramdobozának valódi megnyitási és képi próbái (#611).

use super::{foto_iras, Proba};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::munkasok::Eredmeny;
use image::{imageops, ImageFormat, Rgb, RgbImage};
use pr_thumbs::belyegkep::Pixelek;
use slint::PhysicalSize;
use std::cell::RefCell;
use std::io::Write;

const ABLAKMAGASSAGOK: [u32; 3] = [675, 680, 685];
const DOBOZ_SZELESSEG: u32 = 238;
const DOBOZ_MAGASSAG: u32 = 144;
const GEOMETRIA_TURES: u32 = 3;

fn picasapy_doboz_geometria(magassag: u32) -> Result<(u32, u32, u32, u32), String> {
    let ut = picasapy_referencia_fajl("picasapy-hisztogram/geometria.txt")?;
    let meres = std::fs::read_to_string(ut).map_err(|hiba| hiba.to_string())?;
    for (sorszam, sor) in meres.lines().enumerate() {
        let mezok = sor.split_whitespace().collect::<Vec<_>>();
        if mezok.len() != 5 {
            return Err(format!(
                "hibás PicasaPy-geometria a(z) {}. sorban",
                sorszam + 1
            ));
        }
        let ertekek = mezok
            .iter()
            .map(|mezo| mezo.parse::<u32>().map_err(|hiba| hiba.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        if ertekek[0] == magassag {
            return Ok((ertekek[1], ertekek[2], ertekek[3], ertekek[4]));
        }
    }
    Err(format!(
        "hiányzó PicasaPy-geometria {magassag} px-es ablakhoz"
    ))
}

fn meresi_minta() -> RgbImage {
    RgbImage::from_fn(512, 512, |x, y| {
        let ertek = ((y / 32) * 16 + x / 32) as u8;
        Rgb([ertek, ertek / 2, (ertek / 4) * 4])
    })
}

fn hisztogram_pixelei(proba: &Proba) -> Result<Vec<u8>, String> {
    let puffer = proba
        .app
        .get_hisztogram_kep()
        .to_rgb8()
        .ok_or("a hisztogram képe még nem érkezett meg")?;
    let mut pixelek = Vec::with_capacity(puffer.as_slice().len() * 3);
    for pixel in puffer.as_slice() {
        pixelek.extend([pixel.r, pixel.g, pixel.b]);
    }
    Ok(pixelek)
}

fn hamis_hisztogram() -> Pixelek {
    RgbImage::from_pixel(213, 59, Rgb([250, 10, 10])).into()
}

#[test]
fn a_hisztogram_a_valodi_megnyitasi_utban_es_harom_ablakmagassagnal_egyezik() -> Result<(), String>
{
    std::thread::spawn(|| -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("611-hisztogram")?;
        let album = alap.0.join("album");
        let foto = foto_iras(
            &album.join("minta.png"),
            &meresi_minta(),
            ImageFormat::Png,
        )?;
        let mut proba = Proba::uj(&album, &[foto])?;
        proba
            .ablak
            .set_size(PhysicalSize::new(1000, ABLAKMAGASSAGOK[0]));
        let _ = proba.rajzol();

        // A rács első cellájának tényleges mérete és helye alapján nyitunk.
        let racs_szel = 1000.0 - 278.0;
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
        proba.dupla_kattint(
            272.0 + cella_szel / 2.0,
            90.0 + 135.0 + 9.0 + 72.0,
        );
        proba.varj("a rácsos dupla kattintás megnyitja a szerkeszthető képet", |p| {
            p.app.get_nezo_nyitva() && p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        proba.varj("a háttérszálas hisztogram megérkezik", |p| {
            p.app
                .get_hisztogram_kep()
                .to_rgb8()
                .is_some_and(|kep| kep.as_slice().len() == 213 * 59)
        })?;

        for magassag in ABLAKMAGASSAGOK {
            proba
                .ablak
                .set_size(PhysicalSize::new(1000, magassag));
            proba.varj("az átméretezett ablak geometriája elkészül", |p| {
                p.rajzol().dimensions() == (1000, magassag)
            })?;
            let kepernyo = proba.rajzol();
            let py_ut = picasapy_referencia_fajl(&format!(
                "picasapy-hisztogram/picasapy-hisztogram-{magassag}.png"
            ))?;
            let py_kepernyo = image::open(py_ut)
                .map_err(|hiba| hiba.to_string())?
                .into_rgb8();
            let picasapy = picasapy_doboz_geometria(magassag)?;
            // A Slint-elrendezésből számított saját geometria: 20 px balról,
            // a néző aljától 148 px, a néző pedig 105 px-re végződik az ablaktól.
            let pica_rust = (20, magassag - 253, DOBOZ_SZELESSEG, DOBOZ_MAGASSAG);
            if kepernyo.dimensions() != (1000, magassag)
                || py_kepernyo.width() < picasapy.0 + picasapy.2
                || py_kepernyo.height() < picasapy.1 + picasapy.3
            {
                return Err(format!(
                    "a {magassag} px-es PicaRust/PicasaPy képpár mérete nem tartalmazza a mért dobozt {picasapy:?}: {:?} / {:?}",
                    kepernyo.dimensions(),
                    py_kepernyo.dimensions()
                ));
            }
            for (nev, rust_ertek, py_ertek) in [
                ("x", pica_rust.0, picasapy.0),
                ("y", pica_rust.1, picasapy.1),
                ("szélesség", pica_rust.2, picasapy.2),
                ("magasság", pica_rust.3, picasapy.3),
            ] {
                assert!(
                    rust_ertek.abs_diff(py_ertek) <= GEOMETRIA_TURES,
                    "a {nev} geometria {magassag} px-nél: PicaRust={rust_ertek}, PicasaPy={py_ertek}, tűrés={GEOMETRIA_TURES} px"
                );
            }

            let pica_rust_doboz = imageops::crop_imm(
                &kepernyo,
                pica_rust.0,
                pica_rust.1,
                DOBOZ_SZELESSEG,
                DOBOZ_MAGASSAG,
            )
            .to_image();
            let picasapy_doboz = imageops::crop_imm(
                &py_kepernyo,
                picasapy.0,
                picasapy.1,
                picasapy.2,
                picasapy.3,
            )
            .to_image();
            let elteres = kepek_osszevetese(&pica_rust_doboz, &picasapy_doboz, 64)?;
            let arany = elteres.eltero_pixel as f64 / elteres.osszes_pixel as f64;
            writeln!(
                std::io::stdout(),
                "FELULETHUSEG: hisztogram_nezo_{magassag} terulet={},{},{DOBOZ_SZELESSEG}x{DOBOZ_MAGASSAG} kuszob=64 eltero={}/{}",
                pica_rust.0,
                pica_rust.1,
                elteres.eltero_pixel, elteres.osszes_pixel
            )
            .map_err(|hiba| hiba.to_string())?;
            assert!(
                arany <= 0.05,
                "a {magassag} px-es hisztogramdoboz eltérése {:.2}% (küszöb 5%)",
                arany * 100.0
            );
        }

        proba
            .ablak
            .set_size(PhysicalSize::new(1000, 680));
        proba.varj("visszaméretezés a szerkesztés próbájához", |p| {
            p.rajzol().dimensions() == (1000, 680)
        })?;
        let elotte = hisztogram_pixelei(&proba)?;
        proba.huz(109.0, 350.0, 165.0, 350.0);
        proba.varj("a Derítőfény csúszka megváltozik", |p| {
            p.app.get_szerkeszto_allapot().deritofeny > 0.49
        })?;
        let utana = RefCell::new(elotte.clone());
        proba.varj("szerkesztés után frissül a hisztogram", |p| {
            if let Ok(pixelek) = hisztogram_pixelei(p) {
                if pixelek != elotte {
                    *utana.borrow_mut() = pixelek;
                    return true;
                }
            }
            false
        })?;
        assert_ne!(
            elotte,
            utana.into_inner(),
            "a szerkesztett kép új hisztogramot kapjon"
        );

        let jelenlegi_gorbe = hisztogram_pixelei(&proba)?;
        let (foto_id, foto, kep_sorszam) = {
            let allapot = proba.kezelo.allapot.borrow();
            let id = allapot.nezett.ok_or("nincs nyitott kép")?;
            let foto = allapot
                .fotok
                .get(id)
                .cloned()
                .ok_or("a megnyitott kép hiányzik a modellből")?;
            (id, foto, allapot.nagy_kep_sorszam())
        };
        let regi_kep_sorszam = kep_sorszam
            .checked_sub(1)
            .ok_or("a megnyitás nem adott sorszámot a késői esemény próbájához")?;
        let regi_keperedmeny = Eredmeny::NagyHisztogram {
            id: foto_id,
            megnyitas_sorszam: regi_kep_sorszam,
            foto,
            kep: hamis_hisztogram(),
            kamera_adat_bal: String::new(),
            kamera_adat_jobb: String::new(),
        };
        let _ = crate::felulet::nezo_felulet::feldolgoz_eredmenyt(
            &proba.app,
            &proba.kezelo.allapot,
            &proba.kezelo.szerkeszto,
            proba.kezelo.szerkeszto_munkas.as_ref(),
            regi_keperedmeny,
        );
        assert_eq!(
            jelenlegi_gorbe,
            hisztogram_pixelei(&proba)?,
            "egy korábbi kép hisztogramja nem írhatja felül az aktuálist"
        );

        let (szerkeszto_id, szerkeszto_verzio) = {
            let szerkeszto = proba.kezelo.szerkeszto.borrow();
            (
                szerkeszto.kep_id().ok_or("nincs aktív szerkesztőkép")?,
                szerkeszto.verzio(),
            )
        };
        let regi_szerkeszto_verzio = szerkeszto_verzio
            .checked_sub(1)
            .ok_or("a szerkesztő nem adott verziót a késői esemény próbájához")?;
        let regi_szerkeszto_eredmeny = Eredmeny::SzerkesztoHisztogram {
            id: szerkeszto_id,
            verzio: regi_szerkeszto_verzio,
            kep: hamis_hisztogram(),
        };
        let _ = crate::felulet::nezo_felulet::feldolgoz_eredmenyt(
            &proba.app,
            &proba.kezelo.allapot,
            &proba.kezelo.szerkeszto,
            proba.kezelo.szerkeszto_munkas.as_ref(),
            regi_szerkeszto_eredmeny,
        );
        assert_eq!(
            jelenlegi_gorbe,
            hisztogram_pixelei(&proba)?,
            "egy korábbi szerkesztőverzió hisztogramja nem írhatja felül az aktuálist"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a hisztogram-próba szála pánikolt".to_owned())?
}
