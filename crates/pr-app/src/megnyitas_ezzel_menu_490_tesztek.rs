use std::fmt::Write as FmtWrite;
use std::io::{Cursor, Write as IoWrite};
use std::path::PathBuf;

use image::{imageops, DynamicImage, ImageFormat, Rgb, RgbImage};

use super::pad::{feliratok, Eredmeny, Tarsitas};
use super::super::probapad::{Rajzolt, MAGAS, SZELES};
use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;

#[test]
fn a_rejtett_tetel_szelesege_beleszamit_a_kep_helyi_menujebe() -> Eredmeny {
    let t = Tarsitas::uj("rejtett-szelesseg")?;
    t.jobb_kattint(1);
    t.szinkron()?;

    let gyoker = t.gyokerpanel();
    let elso = gyoker.first().ok_or("üres a kép helyi menüje")?;
    let kulso_szelesseg = elso.szelesseg + 2.0;

    assert!(
        (kulso_szelesseg - 280.0).abs() <= 3.0,
        "a menü szélessége a PicasaPy 280 px értékéhez képest legfeljebb 3 px-t térhet el: {kulso_szelesseg}"
    );
    assert!(
        !feliratok(&gyoker).contains(&"Eltávolítás az Emberek albumból"),
        "a szélességmérés ne jelenítse meg a rejtett sort"
    );
    Ok(())
}

#[test]
fn a_tarsitas_almenu_elso_sora_a_picasapy_kekjevel_jelolt() -> Eredmeny {
    let t = Tarsitas::uj("almenu-kek")?;
    let sorok = t.almenut_nyit(1)?;
    let elso = sorok.first().ok_or("üres a Társítás almenü")?;
    let pixel = t.pixel(elso.x + 3.0, elso.y + elso.magassag / 2.0)?;

    assert_eq!(pixel, [0x30, 0x8c, 0xc6]);
    Ok(())
}

fn teljes_kep(t: &Tarsitas) -> Result<RgbImage, String> {
    let puffer = t.proba.rajz();
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(SZELES as u32, MAGAS as u32, nyers)
        .ok_or_else(|| "a menüpróba képmérete nem 1000x680".to_string())
}

fn panel_merete(sorok: &[Rajzolt]) -> Result<(u32, u32, u32, u32), String> {
    let elso = sorok.first().ok_or("üres a menüpanel")?;
    let utolso = sorok.last().ok_or("üres a menüpanel")?;
    let bal = (elso.x - 1.0).round() as u32;
    let felso = (elso.y - 1.0).round() as u32;
    let jobb = (elso.x + elso.szelesseg + 1.0).round() as u32;
    let also = (utolso.y + utolso.magassag + 1.0).round() as u32;
    Ok((bal, felso, jobb - bal, also - felso))
}

fn panel_kivagat(kep: &RgbImage, sorok: &[Rajzolt]) -> Result<(RgbImage, u32, u32), String> {
    let (x, y, szelesseg, magassag) = panel_merete(sorok)?;
    if x + szelesseg > kep.width() || y + magassag > kep.height() {
        return Err("a menüpanel kilóg a képből".into());
    }
    Ok((
        imageops::crop_imm(kep, x, y, szelesseg, magassag).to_image(),
        x,
        y,
    ))
}

fn tiltott_sorok_maszkolasa(
    kep: &mut RgbImage,
    hely: (u32, u32),
    sorok: &[Rajzolt],
    t: &Tarsitas,
) -> Result<usize, String> {
    let mut maszkolt = 0;
    for sor in sorok {
        if !t.proba.tetel(sor.panel, sor.sor)?.tiltott {
            continue;
        }
        let felso = (sor.y - hely.1 as f32).round() as u32;
        let also = felso + sor.magassag.round() as u32;
        for y in felso..also {
            for x in 0..kep.width() {
                kep.put_pixel(x, y, Rgb([255, 0, 255]));
            }
        }
        maszkolt += 1;
    }
    Ok(maszkolt)
}

fn munkafa() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn jelent_felulethuseg(sor: &str) -> Result<(), String> {
    std::io::stdout()
        .write_all(format!("{sor}\n").as_bytes())
        .map_err(|hiba| hiba.to_string())
}

fn kiadaskep(kep: &RgbImage) -> Result<(), String> {
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(kep.clone())
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    let png = png.into_inner();
    for (sorszam, darab) in png.chunks(1800).enumerate() {
        let mut hexa = String::with_capacity(darab.len() * 2);
        for byte in darab {
            write!(&mut hexa, "{byte:02x}").map_err(|hiba| hiba.to_string())?;
        }
        let sor = format!("KIADASKEP tarsitas-almenu {sorszam} {hexa}\n");
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

#[test]
fn a_helyi_menu_es_a_tarsitas_almenu_kepe_ot_szazalek_alatt_egyezik() -> Eredmeny {
    let referencia = munkafa().join(".meres/picasapy-megnyitas-ezzel");
    let py_menu = referencia.join("picasapy-helyimenu-panel.png");
    let py_almenu = referencia.join("picasapy-tarsitas-panel.png");
    if !py_menu.exists() || !py_almenu.exists() {
        jelent_felulethuseg("FELULETHUSEG: kihagyva, nincs PicasaPy-referencia")?;
        return Ok(());
    }

    let t = Tarsitas::uj("kep-osszevetes")?;
    let almenu = t.almenut_nyit(1)?;
    let gyoker = t.gyokerpanel();
    let puffer = teljes_kep(&t)?;
    let (mut menu_kep, menu_x, menu_y) = panel_kivagat(&puffer, &gyoker)?;
    let (almenu_kep, _, _) = panel_kivagat(&puffer, &almenu)?;
    let maszkolt = tiltott_sorok_maszkolasa(&mut menu_kep, (menu_x, menu_y), &gyoker, &t)?;
    assert_eq!(maszkolt, 11, "a 11 letiltott sor kimarad a színmérésből");

    let munkamappa = munkafa().join(".tmp/490-menu-meres");
    std::fs::create_dir_all(&munkamappa).map_err(|hiba| hiba.to_string())?;
    let rust_menu = munkamappa.join("picarust-helyimenu-panel.png");
    let rust_almenu = munkamappa.join("picarust-tarsitas-panel.png");
    menu_kep.save(&rust_menu).map_err(|hiba| hiba.to_string())?;
    almenu_kep
        .save(&rust_almenu)
        .map_err(|hiba| hiba.to_string())?;

    let menu_elteres = crate::kepernyokep::png_osszevetese(&rust_menu, &py_menu, 64)?;
    jelent_felulethuseg(&format!(
        "FELULETHUSEG: kep_helyi_menu kuszob=64 eltero={}/{} maszkolt_letiltott={maszkolt}",
        menu_elteres.eltero_pixel, menu_elteres.osszes_pixel
    ))?;
    assert!(
        menu_elteres.egyezik(0.05),
        "a kép helyi menüjének eltérése meghaladja az 5%-ot: {}/{}",
        menu_elteres.eltero_pixel,
        menu_elteres.osszes_pixel
    );

    let almenu_elteres = crate::kepernyokep::png_osszevetese(&rust_almenu, &py_almenu, 64)?;
    jelent_felulethuseg(&format!(
        "FELULETHUSEG: tarsitas_almenu kuszob=64 eltero={}/{}",
        almenu_elteres.eltero_pixel, almenu_elteres.osszes_pixel
    ))?;
    assert!(
        almenu_elteres.egyezik(0.05),
        "a Társítás almenü eltérése meghaladja az 5%-ot: {}/{}",
        almenu_elteres.eltero_pixel,
        almenu_elteres.osszes_pixel
    );

    let mappa = Probamappa::uj("kiadas-kep")?;
    let teljes = super::kepernyokep(&mappa, "contextMenuOpenWithMenu")?;
    kiadaskep(&teljes)?;
    Ok(())
}
