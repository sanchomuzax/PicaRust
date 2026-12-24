//! A #488-as kizárás utáni oldalsávképet méri PicasaPy-referenciához.

use std::io::Write;
use std::path::Path;
use std::thread;

use image::RgbImage;
use slint::Model;

use super::super::Proba;

const KEP_SZELESSEG: u32 = 1000;
const KEP_MAGASSAG: u32 = 680;
const OLDALSAV_SZELESSEG: u32 = 230;
const MAPPA_SOR_MAGASSAG: u32 = 22;
const SOROK_MAGASSAGA: u32 = MAPPA_SOR_MAGASSAG * 2;
const PICASAPY_ELSO_SOR_Y: u32 = 213;
const TERULET: (u32, u32) = (0, OLDALSAV_SZELESSEG);
const REFERENCIA: &str = "referencia/mappakezelo-kizaras-utan-picasapy.png";
const KUSZOB: u8 = 64;
const FELULETHUSEG_HATAR: f64 = 0.05;

fn kep_keszit(proba: &Proba) -> RgbImage {
    let pontok = proba.rajz();
    RgbImage::from_fn(KEP_SZELESSEG, KEP_MAGASSAG, |x, y| {
        let pont = pontok[y as usize * KEP_SZELESSEG as usize + x as usize];
        image::Rgb([pont.r, pont.g, pont.b])
    })
}

fn mappa_sor_index(proba: &Proba, ut: &Path) -> Result<usize, String> {
    let keresett = ut.to_string_lossy();
    let sorok = proba.app.get_mappak();
    let talalatok: Vec<usize> = (0..sorok.row_count())
        .filter_map(|index| {
            sorok
                .row_data(index)
                .filter(|sor| sor.ut.as_str() == keresett)
                .map(|_| index)
        })
        .collect();
    if talalatok.len() != 1 {
        return Err(format!(
            "a képtár oldalsávjában {ut:?} útvonalból {} sor van",
            talalatok.len()
        ));
    }
    Ok(talalatok[0])
}

fn mappa_sor_y(proba: &Proba, index: usize) -> u32 {
    (proba.app.get_mappafejlec_y()
        + MAPPA_SOR_MAGASSAG as f32
        + index as f32 * MAPPA_SOR_MAGASSAG as f32
        - proba.app.get_oldalsav_gorgetes())
    .round()
    .max(0.0) as u32
}

fn azonos_sorok_kivagasa(proba: &Proba, kep: &RgbImage) -> Result<(RgbImage, u32, u32), String> {
    let megmarado_index = mappa_sor_index(proba, &proba.megse_mappa)?;
    let gyoker_index = mappa_sor_index(proba, &proba.gyoker)?;
    let sorok = proba.app.get_mappak();
    if sorok.row_count() != 2 || megmarado_index.abs_diff(gyoker_index) != 1 {
        return Err(format!(
            "a mérés két egymás melletti mappasort vár, de {} sort látott",
            sorok.row_count()
        ));
    }

    let megmarado_y = mappa_sor_y(proba, megmarado_index);
    let gyoker_y = mappa_sor_y(proba, gyoker_index);
    let mut kivagat = RgbImage::new(OLDALSAV_SZELESSEG, SOROK_MAGASSAGA);
    for (cel_y, forras_y) in [(0, megmarado_y), (MAPPA_SOR_MAGASSAG, gyoker_y)] {
        if forras_y + MAPPA_SOR_MAGASSAG > kep.height() {
            return Err(format!("a mappasor kívül esik a képen: y={forras_y}"));
        }
        let sor =
            image::imageops::crop_imm(kep, 0, forras_y, OLDALSAV_SZELESSEG, MAPPA_SOR_MAGASSAG)
                .to_image();
        image::imageops::replace(&mut kivagat, &sor, 0, i64::from(cel_y));
    }
    Ok((kivagat, megmarado_y, gyoker_y))
}

fn egyezik(a: image::Rgb<u8>, b: image::Rgb<u8>) -> bool {
    (0..3).all(|csatorna| a.0[csatorna].abs_diff(b.0[csatorna]) <= KUSZOB)
}

fn van_par(kep: &RgbImage, x: u32, y: u32, cel: image::Rgb<u8>) -> bool {
    let elso_merendo_sor = MAPPA_SOR_MAGASSAG;
    let x_kezdet = x.saturating_sub(1);
    let x_veg = (x + 1).min(kep.width() - 1);
    let y_kezdet = y.saturating_sub(1).max(elso_merendo_sor);
    let y_veg = (y + 1).min(kep.height() - 1);
    (y_kezdet..=y_veg).any(|szomszed_y| {
        (x_kezdet..=x_veg).any(|szomszed_x| egyezik(*kep.get_pixel(szomszed_x, szomszed_y), cel))
    })
}

fn elteres_merese(elso: &RgbImage, masodik: &RgbImage) -> Result<(usize, usize, usize), String> {
    if elso.dimensions() != (OLDALSAV_SZELESSEG, SOROK_MAGASSAGA)
        || masodik.dimensions() != elso.dimensions()
    {
        return Err("a két azonos mappasor kivágatának mérete nem egyezik".to_owned());
    }

    let mut eltero = 0;
    let mut nyers_eltero = 0;
    let mut osszes = 0;
    for y in MAPPA_SOR_MAGASSAG..SOROK_MAGASSAGA {
        for x in 0..OLDALSAV_SZELESSEG {
            let a = *elso.get_pixel(x, y);
            let b = *masodik.get_pixel(x, y);
            let nyers = !egyezik(a, b);
            if nyers {
                nyers_eltero += 1;
            }
            osszes += 1;
            if !van_par(masodik, x, y, a) || !van_par(elso, x, y, b) {
                eltero += 1;
            }
        }
    }
    Ok((eltero, nyers_eltero, osszes))
}

#[cfg(unix)]
#[test]
fn oldalsav_kizaras_utan_picasapy_keppel_osszevetheto() -> Result<(), String> {
    thread::spawn(|| {
        let mut proba = Proba::uj_regi_szimlinkes_kizarassal()?;
        proba.indulo_beolvasas()?;
        proba.varj("az induló mappasorok betöltésére", |proba| {
            proba.oldalsavban_latszik(&proba.megse_mappa)
                && proba.oldalsavban_latszik(&proba.gyoker)
        })?;
        if proba.oldalsavban_latszik(&proba.kizarando) {
            return Err("a linkesen kizárt mappa az indulás után látható".to_owned());
        }

        proba.menubol_megnyit(6, "menuToolsFolderManager")?;
        proba.varj("a Mappakezelő scanlist-betöltésére", |proba| {
            !proba.app.get_mappakezelo_betoltes()
        })?;
        if proba.oldalsavban_latszik(&proba.kizarando) {
            return Err("a Mappakezelő megnyitása után megjelent a kizárt mappa".to_owned());
        }
        if !proba.oldalsavban_latszik(&proba.megse_mappa)
            || !proba.oldalsavban_latszik(&proba.gyoker)
        {
            return Err("a két várt mappasor egyike eltűnt az oldalsávból".to_owned());
        }
        proba.kattint(
            proba.app.get_mappakezelo_megse_x(),
            proba.app.get_mappakezelo_megse_y(),
        );
        proba.varj("a Mappakezelő bezárására", |proba| {
            !proba.app.get_mappakezelo_nyitva()
        })?;

        // induláskor már van jelenlegi mappa (#735); a PicasaPy-referencia készítője törli a
        // sajátját, ezért a próba is ugyanazt az állapotot méri
        proba.racs.teszt_aktiv_mappa_elengedese(&proba.app);
        let kep = kep_keszit(&proba);
        let referencia = Path::new(env!("CARGO_MANIFEST_DIR")).join(REFERENCIA);
        if !referencia.is_file() {
            return Err(format!(
                "hiányzik a kötelező PicasaPy-referencia: {}",
                referencia.display()
            ));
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

        let (rust_kivagat, megmarado_y, gyoker_y) = azonos_sorok_kivagasa(&proba, &kep)?;
        let py_kivagat = image::imageops::crop_imm(
            &minta,
            0,
            PICASAPY_ELSO_SOR_Y,
            OLDALSAV_SZELESSEG,
            SOROK_MAGASSAGA,
        )
        .to_image();
        let (eltero, nyers_eltero, osszes) = elteres_merese(&rust_kivagat, &py_kivagat)?;
        let mut rontott_kivagat = rust_kivagat.clone();
        for y in MAPPA_SOR_MAGASSAG..SOROK_MAGASSAGA {
            for x in 0..15 {
                rontott_kivagat.put_pixel(x, y, image::Rgb([0, 0, 0]));
            }
        }
        let (rontott_eltero, _, rontott_osszes) = elteres_merese(&rontott_kivagat, &py_kivagat)?;
        let rontas_arany = rontott_eltero as f64 / rontott_osszes as f64;
        assert!(
            rontas_arany > FELULETHUSEG_HATAR,
            "a szándékosan elrontott kivágatnak át kell lépnie az 5%-os határt, eltérés: {:.2}%",
            rontas_arany * 100.0
        );
        let maszkolt = usize::try_from(OLDALSAV_SZELESSEG * MAPPA_SOR_MAGASSAG)
            .map_err(|hiba| hiba.to_string())?;
        let arany = eltero as f64 / osszes as f64;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG-NYERS: oldalsav-kizaras-utan kuszob={KUSZOB} eltero={nyers_eltero}/{osszes}"
        )
        .map_err(|hiba| hiba.to_string())?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG-RONTAS: eltero={rontott_eltero}/{rontott_osszes} kuszob={KUSZOB}"
        )
        .map_err(|hiba| hiba.to_string())?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG-SOROK: Rust megse-mappa y={megmarado_y}, keptar y={gyoker_y}; PicasaPy megse-mappa y={PICASAPY_ELSO_SOR_Y}, keptar y={}",
            PICASAPY_ELSO_SOR_Y + MAPPA_SOR_MAGASSAG
        )
        .map_err(|hiba| hiba.to_string())?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: oldalsav-kizaras-utan terulet={},{},{OLDALSAV_SZELESSEG}x{SOROK_MAGASSAGA} kuszob={KUSZOB} eltero={eltero}/{osszes} maszkolt_pixel={maszkolt}",
            TERULET.0,
            megmarado_y.min(gyoker_y)
        )
        .map_err(|hiba| hiba.to_string())?;
        assert!(
            arany <= FELULETHUSEG_HATAR,
            "a felülethűség eltérése {:.2}% a megengedett 5,00% fölött",
            arany * 100.0
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}
