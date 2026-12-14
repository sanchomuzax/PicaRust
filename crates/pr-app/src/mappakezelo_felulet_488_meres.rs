//! A #488-as kizárás utáni oldalsávképet méri PicasaPy-referenciához.

use std::io::Write;
use std::path::Path;
use std::thread;

use image::RgbImage;

use super::super::Proba;

const KEP_SZELESSEG: u32 = 1000;
const KEP_MAGASSAG: u32 = 680;
const TERULET: (u32, u32, u32, u32) = (0, 133, 230, 44);
const PICASAPY_SOR_Y: u32 = 215;
const REFERENCIA: &str = "referencia/mappakezelo-kizaras-utan-picasapy.png";

fn kep_keszit(proba: &Proba) -> RgbImage {
    let pontok = proba.rajz();
    RgbImage::from_fn(KEP_SZELESSEG, KEP_MAGASSAG, |x, y| {
        let pont = pontok[y as usize * KEP_SZELESSEG as usize + x as usize];
        image::Rgb([pont.r, pont.g, pont.b])
    })
}

fn terulet_kivag(kep: &RgbImage, (x, y, szel, mag): (u32, u32, u32, u32)) -> RgbImage {
    image::imageops::crop_imm(kep, x, y, szel, mag).to_image()
}

#[cfg(unix)]
#[test]
fn oldalsav_kizaras_utan_picasapy_keppel_osszevetheto() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    thread::spawn(|| {
        let mut proba = Proba::uj(KEP_MAGASSAG)?;
        let link = proba.ideiglenes.join("mentett-linkes-kizaras");
        symlink(&proba.kizarando, &link).map_err(|hiba| hiba.to_string())?;
        if !proba.oldalsavban_latszik(&proba.kizarando) {
            return Err("a mentési próba induló oldalsávjából hiányzik a mappa".to_owned());
        }

        proba.menubol_megnyit(6, "menuToolsFolderManager")?;
        proba.varj("a Mappakezelő scanlist-betöltésére", |proba| {
            !proba.app.get_mappakezelo_betoltes()
        })?;
        proba
            .app
            .invoke_mappakezelo_mappa_valasztva(link.to_string_lossy().into_owned().into());
        proba.kattint_allapot("none");
        if proba.app.get_mappakezelo_kijelolt_allapot().as_str() != "none" {
            return Err("a linkes útvonal kizárása nem lett kijelölve".to_owned());
        }
        proba.kattint(
            proba.app.get_mappakezelo_ok_x(),
            proba.app.get_mappakezelo_ok_y(),
        );
        proba.varj("a linkes kizárás mentésére", |proba| {
            !proba.app.get_mappakezelo_nyitva()
        })?;

        let scanlista = crate::beallitas_tar::scanlista_beolvas(&proba.adatmappa);
        if !scanlista
            .excluded
            .contains(&link.to_string_lossy().into_owned())
        {
            return Err("a Mappakezelő nem a linkes útvonalat mentette kizárásként".to_owned());
        }
        if proba.oldalsavban_latszik(&proba.kizarando) {
            return Err("a mentett linkes kizárás után a mappa az oldalsávban maradt".to_owned());
        }
        if !proba.oldalsavban_latszik(&proba.megse_mappa) {
            return Err("a kizáratlan testvérmappa eltűnt az oldalsávból".to_owned());
        }

        let kep = kep_keszit(&proba);
        let ideiglenes_kep = proba.ideiglenes.join("488-oldalsav-rust.png");
        kep.save(&ideiglenes_kep).map_err(|hiba| hiba.to_string())?;
        let referencia = Path::new(env!("CARGO_MANIFEST_DIR")).join(REFERENCIA);
        if !referencia.is_file() {
            return Err(format!("hiányzik a kötelező PicasaPy-referencia: {}", referencia.display()));
        }
        let minta = image::open(&referencia)
            .map_err(|hiba| format!("{} nem olvasható: {hiba}", referencia.display()))?
            .into_rgb8();
        if minta.dimensions() != (KEP_SZELESSEG, KEP_MAGASSAG) {
            return Err(format!(
                "a PicasaPy-referencia mérete nem {KEP_SZELESSEG}x{KEP_MAGASSAG}: {}x{}",
                minta.width(),
                minta.height()
            ));
        }
        let (x, y, szel, mag) = TERULET;
        let rust_kivagat = terulet_kivag(&kep, TERULET);
        let py_kivagat = terulet_kivag(&minta, (0, PICASAPY_SOR_Y, szel, mag));
        let rust_ut = proba.ideiglenes.join("488-oldalsav-rust-kivagat.png");
        let py_ut = proba.ideiglenes.join("488-oldalsav-py-kivagat.png");
        rust_kivagat.save(&rust_ut).map_err(|hiba| hiba.to_string())?;
        py_kivagat.save(&py_ut).map_err(|hiba| hiba.to_string())?;
        let elteres = crate::kepernyokep::png_osszevetese(&rust_ut, &py_ut, 64)?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: oldalsav-kizaras-utan terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}",
            elteres.eltero_pixel, elteres.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
        Ok(())
    })
    .join()
    .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}
