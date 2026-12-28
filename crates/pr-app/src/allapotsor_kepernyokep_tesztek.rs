//! Az állapotsor képpontos összevetése a PicasaPy-mérésekkel.

use std::io::Write;

use super::*;

const CSATORNA_KUSZOB: u8 = 64;
const SZOMSZED_TURES: u32 = 1;

/// A PicasaPy nyitott néző- és rácssávjának mért képei az indexelt mintaképtárral.
#[test]
fn az_allapotsor_kepe_racsban_es_nezoben_a_picasapyval_egyezik() -> Result<(), String> {
    let alap = TesztMappa::uj("allapotsor")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    keptar_ir(&keptar, &gyorstar)?;
    allapotsor_cimkek_irasa(&keptar)?;
    allapotsor_index_frissit(&keptar, &gyorstar)?;

    let mut hibak = Vec::new();
    for (nev, nezo) in [
        ("racs", None),
        ("nezo", Some(0)),
        ("nezo-lapozott", Some(1)),
    ] {
        let py_kep = crate::kepernyokep::picasapy_referencia_fajl(&format!(
            "picasapy-racs/picasapy-allapotsor-{nev}.png"
        ))?;
        let (szelesseg, magassag) = image::image_dimensions(&py_kep)
            .map_err(|hiba| format!("{} mérete nem olvasható: {hiba}", py_kep.display()))?;
        assert_eq!(magassag, ALLAPOTSOR_MAG, "PicasaPy-sáv: {nev}");

        let teljes = alap.0.join(format!("picarust-{nev}.png"));
        let rust_szoveg = kepernyokep_allapotsorral(&keptar, &gyorstar, &teljes, szelesseg, nezo)?;
        let py_szoveg_ut = crate::kepernyokep::picasapy_referencia_fajl(&format!(
            "picasapy-racs/picasapy-allapotsor-{nev}.txt"
        ))?;
        let py_szoveg = std::fs::read_to_string(&py_szoveg_ut)
            .map_err(|hiba| format!("{} nem olvasható: {hiba}", py_szoveg_ut.display()))?;
        if py_szoveg.trim().is_empty() {
            hibak.push(format!("üres PicasaPy állapotszöveg: {nev}"));
        }
        if rust_szoveg != py_szoveg {
            hibak.push(format!("az állapotsor szövege eltér: {nev}"));
        }

        let rust_sav = alap.0.join(format!("picarust-allapotsor-{nev}.png"));
        kivag_es_ment(
            &teljes,
            &rust_sav,
            0,
            MAGASSAG - ALSO_SAV_MAG,
            szelesseg,
            ALLAPOTSOR_MAG,
        )?;

        let py_kivagas = image::open(&py_kep)
            .map_err(|hiba| format!("{} nem nyitható meg: {hiba}", py_kep.display()))?
            .into_rgb8();
        let rust_kivagas = image::open(&rust_sav)
            .map_err(|hiba| format!("{} nem nyitható meg: {hiba}", rust_sav.display()))?
            .into_rgb8();
        let (eltero_pixel, osszes_pixel) =
            szomszedos_osszevetes(&rust_kivagas, &py_kivagas, CSATORNA_KUSZOB)?;
        let nyers = kepek_osszevetese(&rust_kivagas, &py_kivagas, CSATORNA_KUSZOB)?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: allapotsor-{nev} terulet=0,{},{}x{} kuszob=64 eltero={eltero_pixel}/{osszes_pixel}",
            MAGASSAG - ALSO_SAV_MAG,
            szelesseg,
            ALLAPOTSOR_MAG
        )
        .map_err(|hiba| hiba.to_string())?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG-NYERS: allapotsor-{nev} terulet=0,{},{}x{} kuszob=64 eltero={}/{}",
            MAGASSAG - ALSO_SAV_MAG,
            szelesseg,
            ALLAPOTSOR_MAG,
            nyers.eltero_pixel,
            nyers.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
        if osszes_pixel == 0 || eltero_pixel as f64 / osszes_pixel as f64 > FELULETHUSEG_HATAR {
            hibak.push(format!(
                "az állapotsor képe 5% fölött eltér: {nev}, {eltero_pixel}/{osszes_pixel}"
            ));
        }

        let (py_bal, py_jobb) = tinta_szelessege(&py_kivagas)?;
        let (rust_bal, rust_jobb) = tinta_szelessege(&rust_kivagas)?;
        let bal_elteres = py_bal.abs_diff(rust_bal);
        let jobb_elteres = py_jobb.abs_diff(rust_jobb);
        writeln!(
            std::io::stdout(),
            "ALLAPOTSOR_SZOVEGSZEL: {nev} py={py_bal}..{py_jobb} pr={rust_bal}..{rust_jobb} elteres_bal={bal_elteres} elteres_jobb={jobb_elteres} tures=1"
        )
        .map_err(|hiba| hiba.to_string())?;
        if bal_elteres > 1 || jobb_elteres > 1 {
            hibak.push(format!(
                "az állapotsor szövegszéle eltér: {nev}, PicasaPy={py_bal}..{py_jobb}, PicaRust={rust_bal}..{rust_jobb}"
            ));
        }
    }
    assert!(
        hibak.is_empty(),
        "állapotsor eltérések: {}",
        hibak.join("; ")
    );
    Ok(())
}

/// Hibás szöveg és három képpontos eltolás is lépje át a felülethűségi korlátot.
#[test]
fn allapotsor_merese_rontas_kontrollal_elutasitja_a_hibas_kepeket() -> Result<(), String> {
    let py_kep =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-racs/picasapy-allapotsor-nezo.png")?;
    let eredeti = image::open(&py_kep)
        .map_err(|hiba| format!("{} nem nyitható meg: {hiba}", py_kep.display()))?
        .into_rgb8();
    let hatter = eredeti.get_pixel(0, 0).0;
    let (bal, jobb) = tinta_szelessege(&eredeti)?;
    let (felso, also) = tinta_magassaga(&eredeti, hatter)?;

    let mut hibas_szoveg = eredeti.clone();
    for y in felso..=also {
        for x in bal..=jobb {
            hibas_szoveg.put_pixel(x, y, image::Rgb([255, 0, 255]));
        }
    }
    rontas_bukik("hibas-szoveg", &eredeti, &hibas_szoveg)?;

    let mut eltolva =
        image::RgbImage::from_pixel(eredeti.width(), eredeti.height(), image::Rgb(hatter));
    image::imageops::overlay(&mut eltolva, &eredeti, 3, 0);
    rontas_bukik("eltolas-3px", &eredeti, &eltolva)?;
    Ok(())
}

fn rontas_bukik(nev: &str, jo: &image::RgbImage, hibas: &image::RgbImage) -> Result<(), String> {
    let (eltero, osszes) = szomszedos_osszevetes(jo, hibas, CSATORNA_KUSZOB)?;
    writeln!(
        std::io::stdout(),
        "RONTAS_KONTROLL: {nev} kuszob=64 eltero={eltero}/{osszes} elfogadasi_hatar=5%"
    )
    .map_err(|hiba| hiba.to_string())?;
    assert!(
        eltero as f64 / osszes as f64 > FELULETHUSEG_HATAR,
        "a képmérés nem utasította el a(z) {nev} rontást: {eltero}/{osszes}"
    );
    Ok(())
}

/// Koordinátánként keres egyező pixelt a másik kép ±1 pixeles környezetében.
pub(crate) fn szomszedos_osszevetes(
    elso: &image::RgbImage,
    masodik: &image::RgbImage,
    csatorna_kuszob: u8,
) -> Result<(usize, usize), String> {
    let (szelesseg, magassag) = elso.dimensions();
    if (szelesseg, magassag) != masodik.dimensions() {
        return Err(format!(
            "eltérő képméret: {}x{} != {}x{}",
            szelesseg,
            magassag,
            masodik.width(),
            masodik.height()
        ));
    }
    if szelesseg == 0 || magassag == 0 {
        return Err("üres állapotsor-kép".to_string());
    }

    let mut eltero = 0;
    for y in 0..magassag {
        for x in 0..szelesseg {
            let elso_pixel = elso.get_pixel(x, y).0;
            let masodik_pixel = masodik.get_pixel(x, y).0;
            if !van_egyezo_szomszed(masodik, elso_pixel, x, y, csatorna_kuszob)
                || !van_egyezo_szomszed(elso, masodik_pixel, x, y, csatorna_kuszob)
            {
                eltero += 1;
            }
        }
    }
    Ok((eltero, (szelesseg as usize) * (magassag as usize)))
}

fn van_egyezo_szomszed(
    kep: &image::RgbImage,
    keresett: [u8; 3],
    x: u32,
    y: u32,
    kuszob: u8,
) -> bool {
    let x_kezdet = x.saturating_sub(SZOMSZED_TURES);
    let x_veg = x.saturating_add(SZOMSZED_TURES).min(kep.width() - 1);
    let y_kezdet = y.saturating_sub(SZOMSZED_TURES);
    let y_veg = y.saturating_add(SZOMSZED_TURES).min(kep.height() - 1);
    (y_kezdet..=y_veg).any(|szomszed_y| {
        (x_kezdet..=x_veg).any(|szomszed_x| {
            let jelolt = kep.get_pixel(szomszed_x, szomszed_y).0;
            (0..3).all(|csatorna| jelolt[csatorna].abs_diff(keresett[csatorna]) <= kuszob)
        })
    })
}

fn tinta_szelessege(kep: &image::RgbImage) -> Result<(u32, u32), String> {
    let hatter = kep.get_pixel(0, 0).0;
    let tinta: Vec<u32> = (0..kep.width())
        .filter(|&x| {
            (0..kep.height()).any(|y| {
                let pixel = kep.get_pixel(x, y).0;
                (0..3).any(|csatorna| pixel[csatorna].abs_diff(hatter[csatorna]) > 48)
            })
        })
        .collect();
    match (tinta.first(), tinta.last()) {
        (Some(&bal), Some(&jobb)) => Ok((bal, jobb)),
        _ => Err("az állapotsor képén nincs kimutatható szövegtinta".to_string()),
    }
}

fn tinta_magassaga(kep: &image::RgbImage, hatter: [u8; 3]) -> Result<(u32, u32), String> {
    let tinta: Vec<u32> = (0..kep.height())
        .filter(|&y| {
            (0..kep.width()).any(|x| {
                let pixel = kep.get_pixel(x, y).0;
                (0..3).any(|csatorna| pixel[csatorna].abs_diff(hatter[csatorna]) > 48)
            })
        })
        .collect();
    match (tinta.first(), tinta.last()) {
        (Some(&felso), Some(&also)) => Ok((felso, also)),
        _ => Err("az állapotsor képén nincs kimutatható szövegtinta".to_string()),
    }
}
