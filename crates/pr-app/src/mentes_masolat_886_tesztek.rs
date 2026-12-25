//! A #886 próbái: elforgatott és vágott kép másolatának mentése a néző és az
//! exportálás sorrendjében (előbb vágás, lánc és felirat, utána tükrözés és forgatás).

use super::*;
use crate::exportalas::{exportal, Beallitasok, Elem, MinosegFokozat};
use crate::kepernyokep::kepek_osszevetese;
use image::imageops;
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
use std::sync::atomic::{AtomicUsize, Ordering};

type Eredmeny = Result<(), String>;

fn jo<T, E: std::fmt::Debug>(eredmeny: Result<T, E>) -> Result<T, String> {
    eredmeny.map_err(|hiba| format!("{hiba:?}"))
}

fn probamappa(nev: &str) -> Result<PathBuf, String> {
    static SORSZAM: AtomicUsize = AtomicUsize::new(0);
    let tmp = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tmp");
    jo(fs::create_dir_all(&tmp))?;
    let mappa = tmp.join(format!(
        "picarust-886-{nev}-{}-{}",
        std::process::id(),
        SORSZAM.fetch_add(1, Ordering::Relaxed)
    ));
    drop(fs::remove_dir_all(&mappa));
    jo(fs::create_dir_all(&mappa))?;
    Ok(mappa)
}

/// 80x48-as aszimmetrikus négynegyedes minta: bal felül piros, jobb felül zöld,
/// bal alul kék, jobb alul sárga.
fn negyedes_minta() -> RgbImage {
    RgbImage::from_fn(80, 48, |x, y| match (x >= 40, y >= 24) {
        (false, false) => image::Rgb([220, 40, 40]),
        (true, false) => image::Rgb([40, 210, 40]),
        (false, true) => image::Rgb([40, 40, 220]),
        (true, true) => image::Rgb([220, 210, 40]),
    })
}

fn kozos_export(forras: &Path, celmappa: &Path) -> Result<RgbImage, String> {
    let jelentes = exportal(
        &[Elem {
            forras: forras.to_path_buf(),
            taken_at_override: None,
        }],
        celmappa,
        &Beallitasok {
            fokozat: MinosegFokozat::Egyeni(95),
            ..Default::default()
        },
    );
    if !jelentes.hibas.is_empty() || jelentes.kesz.len() != 1 {
        return Err(format!("az export sikertelen: {:?}", jelentes.okok));
    }
    Ok(jo(image::open(&jelentes.kesz[0]))?.into_rgb8())
}

#[test]
fn forgatott_es_vagott_kep_masolata_es_mentese_maskent_egyezik_az_exporttal_886() -> Eredmeny {
    let esetek = [
        (
            "r1-vagas",
            "rotate=rotate(1)\nfilters=crop64=1,100020007000a000;\ncrop=rect64(100020007000a000)\n",
            (24, 30),
        ),
        (
            "r3-vagas",
            "rotate=rotate(3)\nfilters=crop64=1,60003000e000b000;\ncrop=rect64(60003000e000b000)\n",
            (24, 40),
        ),
        (
            "r1-tukor1-vagas",
            "rotate=rotate(1)\nflipped=flipped(1)\nfilters=crop64=1,100020007000a000;\ncrop=rect64(100020007000a000)\n",
            (24, 30),
        ),
        (
            "r3-tukor2-vagas",
            "rotate=rotate(3)\nflipped=flipped(2)\nfilters=crop64=1,60003000e000b000;\ncrop=rect64(60003000e000b000)\n",
            (24, 40),
        ),
        (
            "r1-szemcse-vagas",
            "rotate=rotate(1)\nfilters=crop64=1,100020007000a000;grain=1;\ncrop=rect64(100020007000a000)\n",
            (24, 30),
        ),
        (
            "r0-vagas",
            "filters=crop64=1,100020007000a000;\ncrop=rect64(100020007000a000)\n",
            (30, 24),
        ),
    ];

    let minta = negyedes_minta();
    for (nev, ini_sorok, vart_meret) in esetek {
        let mappa = probamappa(nev)?;
        let forras = mappa.join("kep.jpg");
        jo(minta.save(&forras))?;
        let ini_tartalom = format!("[kep.jpg]\n{ini_sorok}");
        jo(fs::write(mappa.join(".picasa.ini"), &ini_tartalom))?;
        let forras_elotte = jo(fs::read(&forras))?;

        let masolat_ut = jo(masolat_mentese(&forras, None))?;
        let maskent_ut = mappa.join("maskent.jpg");
        jo(masolat_mentese(&forras, Some(&maskent_ut)))?;

        assert_eq!(jo(fs::read(&forras))?, forras_elotte, "{nev}: forras");
        assert_eq!(
            jo(fs::read_to_string(mappa.join(".picasa.ini")))?,
            ini_tartalom,
            "{nev}: .picasa.ini"
        );

        let export_kep = kozos_export(&forras, &mappa.join("export"))?;
        let masolat_kep = jo(image::open(&masolat_ut))?.into_rgb8();
        let maskent_kep = jo(image::open(&maskent_ut))?.into_rgb8();

        assert_eq!(masolat_kep.dimensions(), vart_meret, "{nev}: masolat meret");
        assert_eq!(maskent_kep.dimensions(), vart_meret, "{nev}: maskent meret");
        assert_eq!(export_kep.dimensions(), vart_meret, "{nev}: export meret");

        let e_masolat = kepek_osszevetese(&masolat_kep, &export_kep, 2)?;
        assert_eq!(
            e_masolat.eltero_pixel, 0,
            "{nev}: a masolat elter az exporttol: {e_masolat:?}"
        );
        let e_maskent = kepek_osszevetese(&maskent_kep, &export_kep, 2)?;
        assert_eq!(
            e_maskent.eltero_pixel, 0,
            "{nev}: a mentes maskent elter az exporttol: {e_maskent:?}"
        );
        drop(fs::remove_dir_all(&mappa));
    }
    Ok(())
}

#[test]
fn forgatott_es_vagott_kepen_a_mentett_felirat_a_latott_helyen_es_meretben_van_886() -> Eredmeny {
    let minta = RgbImage::from_fn(320, 192, |x, y| {
        image::Rgb([
            if x < 160 { 60 } else { 30 },
            if y < 96 { 40 } else { 80 },
            90,
        ])
    });
    let mut blokk = SzovegBlokk::uj("III".to_owned(), 0.15, 0.25);
    blokk.meret = 0.20;
    blokk.kitolto_argb = 0xffff_ff20;
    blokk.korvonal_argb = 0xff00_0000;
    blokk.korvonal_vastagsag = 1.0;
    let text_sor = sorosit(&[blokk]);

    for (nev, forgatas, crop, vart_meret) in [
        ("r1-felirat", 1u32, "rect64(100020007000a000)", (96, 120)),
        ("r3-felirat", 3u32, "rect64(60003000e000b000)", (96, 160)),
    ] {
        let hex = crop.trim_start_matches("rect64(").trim_end_matches(')');
        let mappa = probamappa(nev)?;
        let forras = mappa.join("kep.jpg");
        jo(minta.save(&forras))?;

        let alap_ini =
            format!("[kep.jpg]\nrotate=rotate({forgatas})\nfilters=crop64=1,{hex};\ncrop={crop}\n");
        let feliratos_ini = format!("{alap_ini}text={text_sor}\ntextactive=1\n");

        jo(fs::write(mappa.join(".picasa.ini"), &feliratos_ini))?;
        let masolat_ut = jo(masolat_mentese(&forras, None))?;
        let maskent_ut = mappa.join("maskent.jpg");
        jo(masolat_mentese(&forras, Some(&maskent_ut)))?;
        let export_kep = kozos_export(&forras, &mappa.join("export"))?;

        let masolat_kep = jo(image::open(&masolat_ut))?.into_rgb8();
        let maskent_kep = jo(image::open(&maskent_ut))?.into_rgb8();
        assert_eq!(masolat_kep.dimensions(), vart_meret, "{nev}: masolat");
        assert_eq!(maskent_kep.dimensions(), vart_meret, "{nev}: maskent");
        assert_eq!(export_kep.dimensions(), vart_meret, "{nev}: export");

        let e_masolat = kepek_osszevetese(&masolat_kep, &export_kep, 2)?;
        assert_eq!(
            e_masolat.eltero_pixel, 0,
            "{nev}: a feliratos masolat elter az exporttol: {e_masolat:?}"
        );
        let e_maskent = kepek_osszevetese(&maskent_kep, &export_kep, 2)?;
        assert_eq!(
            e_maskent.eltero_pixel, 0,
            "{nev}: a feliratos mentes maskent elter az exporttol: {e_maskent:?}"
        );

        // A felirat a forgatas elotti vagott kepen (0.15, 0.25)-nel van: forgatast visszaveve
        // ellenorizzuk, hogy tenyleg ott es akkora meretben egett be.
        let csupasz_mappa = mappa.join("csupasz");
        jo(fs::create_dir_all(&csupasz_mappa))?;
        let csupasz_forras = csupasz_mappa.join("kep.jpg");
        jo(minta.save(&csupasz_forras))?;
        jo(fs::write(csupasz_mappa.join(".picasa.ini"), &alap_ini))?;
        let nelkule_ut = jo(masolat_mentese(&csupasz_forras, None))?;
        let nelkule_kep = jo(image::open(&nelkule_ut))?.into_rgb8();

        let vissza = |k: &RgbImage| match forgatas % 4 {
            1 => imageops::rotate270(k),
            2 => imageops::rotate180(k),
            3 => imageops::rotate90(k),
            _ => k.clone(),
        };
        let (vele_vissza, nelkule_vissza) = (vissza(&masolat_kep), vissza(&nelkule_kep));
        let doboz = super::tesztek::elteres_doboz(&vele_vissza, &nelkule_vissza)
            .ok_or_else(|| format!("{nev}: a felirat nem latszik"))?;
        let (x, y, w, h) = (
            doboz.0,
            doboz.1,
            doboz.2 - doboz.0 + 1,
            doboz.3 - doboz.1 + 1,
        );
        let vart_x = f64::from(vele_vissza.width()) * 0.15;
        let vart_y = f64::from(vele_vissza.height()) * 0.25;
        let vart_h = f64::from(vele_vissza.height()) * 0.20;
        assert!(
            (f64::from(x) - vart_x).abs() <= 4.0 && (f64::from(y) - vart_y).abs() <= 4.0,
            "{nev}: a felirat helye elter: kapott=({x},{y}), vart=({vart_x},{vart_y})"
        );
        assert!(
            (f64::from(h) - vart_h).abs() <= vart_h * 0.35 && w > 0,
            "{nev}: a felirat merete elter: kapott={w}x{h}, vart mag={vart_h}"
        );

        drop(fs::remove_dir_all(&mappa));
    }
    Ok(())
}
