//! A tömörítés ablaka a futó PicasaPy képéhez mérve (#994), és az ablak alatti
//! felület zárása.
//! A referencia a `picasapy-tomorites-994`, a PicasaPy ablakának tartalma 460x240 képponton.

use super::tesztek::{kattint, rajzol};
use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use image::imageops::crop_imm;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::PhysicalSize;
use std::io::Write;

type Eredmeny = Result<(), String>;
type Terulet = (u32, u32, u32, u32);

const TELJES: Terulet = (0, 0, 460, 240);
/// A magyarázó szöveg második sora; az elsőben a program neve más.
const MASODIK_SOR: Terulet = (14, 31, 432, 17);
const HALADAS: Terulet = (30, 89, 416, 24);
const GOMB: Terulet = (366, 201, 80, 25);

/// Az ablak tartalma (a címsor nélkül) az 1000x680-as próbaablakból.
fn tartalom(ablak: &MinimalSoftwareWindow) -> Result<image::RgbImage, String> {
    slint::platform::update_timers_and_animations();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    ablak.request_redraw();
    ablak.draw_if_needed(|r| {
        r.render(&mut puffer, 1000);
    });
    let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let kep = image::RgbImage::from_raw(1000, 680, nyers).ok_or("a kép mérete nem jó")?;
    Ok(crop_imm(&kep, 270, 234, 460, 240).to_image())
}

/// Az eltérő és az összes képpont a területen, 64-es küszöbbel.
fn elteres(
    sajat: &image::RgbImage,
    allapot: &str,
    (x, y, szel, mag): Terulet,
) -> Result<(usize, usize), String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-tomorites-994/{allapot}.png"))?;
    let minta = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let mert = kepek_osszevetese(
        &crop_imm(sajat, x, y, szel, mag).to_image(),
        &crop_imm(&minta, x, y, szel, mag).to_image(),
        64,
    )?;
    Ok((mert.eltero_pixel, mert.osszes_pixel))
}

fn hasonlit(sajat: &image::RgbImage, allapot: &str, teruletek: &[Terulet]) -> Eredmeny {
    let mut hibak = String::new();
    for &terulet in teruletek {
        let (eltero, osszes) = elteres(sajat, allapot, terulet)?;
        let (x, y, szel, mag) = terulet;
        let sor = format!(
            "FELULETHUSEG: tomorites-{allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={eltero}/{osszes}\n"
        );
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|h| h.to_string())?;
        if eltero * 20 > osszes {
            hibak.push_str(&sor);
        }
    }
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak)
    }
}

/// Az ablak három állapota a PicasaPy képéhez mérve; a szöveg nélküli állapotsor
/// ugyanazon a területen megbukik.
#[test]
fn az_ablak_a_picasapy_kepet_koveti() -> Eredmeny {
    let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let ures = image::RgbImage::from_pixel(460, 240, image::Rgb([234; 3]));
    let (eltero, osszes) = elteres(&ures, "fut", MASODIK_SOR)?;
    assert!(eltero * 20 > osszes, "a szöveg nélküli sor is átmenne");
    let g = app.global::<TomoritAllapot>();
    g.set_nyitva(true);
    for (allapot, szoveg, fut, hiba, szoveg_szel) in [
        ("fut", "Tömörítés…", true, false, 68),
        ("kesz", "Kész.", false, false, 32),
        (
            "megszakitva",
            "A tömörítés megszakítva. Az adatbázis változatlan.",
            false,
            false,
            290,
        ),
        ("hiba", "próbahiba", false, true, 58),
    ] {
        g.set_fut(fut);
        g.set_hiba(hiba);
        g.set_allapot_szoveg(szoveg.into());
        let kep = tartalom(&ablak)?;
        let allapotsor = (30, 60, szoveg_szel, 17);
        hasonlit(&kep, allapot, &[TELJES, MASODIK_SOR, allapotsor, GOMB])?;
        if fut {
            hasonlit(&kep, allapot, &[HALADAS])?;
        }
        g.set_allapot_szoveg("".into());
        let (eltero, osszes) = elteres(&tartalom(&ablak)?, allapot, allapotsor)?;
        assert!(
            eltero * 20 > osszes,
            "{allapot}: az üres állapotsor is átment, {eltero}/{osszes}"
        );
    }
    Ok(())
}

/// Az ablak alatti menüsor nyitott ablak mellett nem kap kattintást, bezárva igen.
#[test]
fn az_ablak_alatti_menusor_nem_kap_kattintast() -> Eredmeny {
    let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    crate::menusor_felulet::bekot(&app);
    let menu = app.global::<crate::felulet_generalt::MenuAllapot>();
    let g = app.global::<TomoritAllapot>();
    let kattintas_a_menure = || {
        rajzol(&ablak);
        kattint(&app, 20.0, 10.0);
        rajzol(&ablak);
        menu.get_nyitott()
    };
    g.set_nyitva(true);
    assert!(kattintas_a_menure() < 0, "az ablak alatt nyílt a menü");
    assert!(g.get_nyitva(), "a mellékattintás zárta az ablakot");
    g.set_nyitva(false);
    assert!(
        kattintas_a_menure() >= 0,
        "az ellenpróba kattintása sem nyitott menüt"
    );
    Ok(())
}
