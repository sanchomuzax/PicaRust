//! A hisztogram görbéje valódi JPEG-fotón, a PicasaPy mért görbéihez (#716).

use super::tesztek::{kep_gorbe_nelkul, kovetkezo_gorbe, sajat_munkas};
use super::*;
use crate::hisztogram::meresi_gorbe;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use pr_thumbs::belyegkep::Pixelek;

const VARAKOZAS: Duration = Duration::from_secs(30);

/// Legfeljebb a képpontok 5%-a térhet el, 64-es küszöbbel.
fn gorbe_egyezik(nev: &str, kapott: Pixelek, vart: &Pixelek) -> Result<(), String> {
    let kapott = RgbImage::from_raw(kapott.szel, kapott.mag, kapott.rgb)
        .ok_or("hibás PicaRust-görbe képpuffer")?;
    let vart = RgbImage::from_raw(vart.szel, vart.mag, vart.rgb.clone())
        .ok_or("hibás PicasaPy-görbe képpuffer")?;
    let elteres = kepek_osszevetese(&kapott, &vart, 64)?;
    assert!(
        elteres.eltero_pixel * 20 <= elteres.osszes_pixel,
        "a {nev} görbe eltér a PicasaPy mérésétől: {}/{} képpont",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}

/// A PicasaPy-fotó JPEG-dekódolása és nem egész arányú kicsinyítése után is egyezik a nyitási,
/// szerkesztett 2560-as és `fullres` görbe; a két felbontás PicasaPy-mérése eltér (#716).
#[test]
fn a_valodi_jpeg_nyitasi_es_szerkesztett_gorbeje_picasapyeval_egyezik_716() -> Result<(), String> {
    let ut = picasapy_referencia_fajl("picasapy-hisztogram-jpeg-716/minta-jpeg.jpg")?;
    assert_eq!(
        image::image_dimensions(&ut).map_err(|hiba| hiba.to_string())?,
        (3201, 2137)
    );
    let nyitasi = meresi_gorbe("picasapy-hisztogram-jpeg-716/gorbe-jpeg.tsv")?;
    let invert = meresi_gorbe("picasapy-hisztogram-jpeg-716/gorbe-jpeg-invert.tsv")?;
    let fullres = meresi_gorbe("picasapy-hisztogram-jpeg-716/gorbe-jpeg-fullres.tsv")?;
    assert_ne!(
        nyitasi.rgb, fullres.rgb,
        "a fotó nem különbözteti meg a 2560-as és teljes forrást"
    );

    let meret = std::fs::metadata(&ut)
        .map_err(|hiba| hiba.to_string())?
        .len();
    let (nyitasi_ki, nyitasi_be) = mpsc::channel();
    let mut elso_nyitasi: Option<Vec<u8>> = None;
    for (megnyitas_sorszam, terulet) in [(1, (692, 456)), (2, (1640, 1034))] {
        crate::munkasok::kepterulet::beallit(terulet);
        crate::munkasok::nagy_kep(
            0,
            megnyitas_sorszam,
            Foto {
                ut: ut.clone(),
                meret,
                mtime_ns: 1,
            },
            None,
            nyitasi_ki.clone(),
        );
        let hatarido = Instant::now() + VARAKOZAS;
        let nyitasi_gorbe = loop {
            if Instant::now() >= hatarido {
                return Err(format!(
                    "a(z) {terulet:?} képterület nyitási görbéje nem érkezett meg"
                ));
            }
            match nyitasi_be.recv_timeout(Duration::from_millis(100)) {
                Ok(Eredmeny::NagyHisztogram {
                    megnyitas_sorszam: kapott,
                    kep,
                    ..
                }) if kapott == megnyitas_sorszam => break kep,
                Ok(_) => continue,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(hiba) => return Err(format!("nem érkezett nyitási görbe: {hiba}")),
            }
        };
        if let Some(elso) = &elso_nyitasi {
            assert_eq!(
                nyitasi_gorbe.rgb.as_slice(),
                elso.as_slice(),
                "a nyitási görbe az ablakmérettel változik {terulet:?} képterületnél"
            );
        } else {
            elso_nyitasi = Some(nyitasi_gorbe.rgb.clone());
        }
        gorbe_egyezik("nyitási", nyitasi_gorbe, &nyitasi)?;
    }
    crate::munkasok::kepterulet::beallit((1024, 768));

    let (munkas, be, _tar) = sajat_munkas();
    for (verzio, terulet) in [(1_u64, (692, 456)), (2, (1640, 1034))] {
        let eredeti = crate::munkasok::dekodolt_forras(&ut, terulet)?;
        munkas.render_kepernyomerettel(0, verzio, eredeti, "Invert=1;".to_owned(), None, terulet);
        kep_gorbe_nelkul(&be, verzio)?;
        let kapott_gorbe = kovetkezo_gorbe(&be, verzio)?;
        gorbe_egyezik("szerkesztett", kapott_gorbe, &invert)?;
    }
    let eredeti = crate::munkasok::dekodolt_forras(&ut, (692, 456))?;
    munkas.render_kepernyomerettel(
        0,
        3,
        eredeti,
        "unsharp2=1,0.000000;".to_owned(),
        None,
        (692, 456),
    );
    kep_gorbe_nelkul(&be, 3)?;
    let kapott_gorbe = kovetkezo_gorbe(&be, 3)?;
    assert_ne!(
        elso_nyitasi.as_ref(),
        Some(&kapott_gorbe.rgb),
        "a PicaRust nem különbözteti meg a 2560-as és teljes felbontású görbét"
    );
    gorbe_egyezik("teljes felbontású", kapott_gorbe, &fullres)
}
