//! A mappa helyi menüjének névcímke-keresése (#986).

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use image::{Rgb, RgbImage};
use slint::platform::PointerEventButton;

use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};

const MENU_SOR_SZELESSEG: u32 = 204;
const MENU_SOR_MAGASSAG: u32 = 29;

fn nevcimke_menu_merese(proba: &Proba) -> Result<(), String> {
    let (felirat_x, kozep_y) = proba.sor("Névcímkék hozzáadása")?;
    let x = (felirat_x - 12.0).round() as u32;
    let y = (kozep_y - 3.5 * MENU_SOR_MAGASSAG as f32).round() as u32;
    let meret = proba.ablak.size();
    let puffer = rajz(&proba.ablak);
    let teljes = RgbImage::from_fn(meret.width, meret.height, |px, py| {
        let p = puffer[(py * meret.width + px) as usize];
        Rgb([p.r, p.g, p.b])
    });
    let kivagas =
        image::imageops::crop_imm(&teljes, x, y, MENU_SOR_SZELESSEG, MENU_SOR_MAGASSAG * 4)
            .to_image();
    let referencia =
        picasapy_referencia_fajl("picasapy-folder-nevcimke-986/mappa-nevcimke-menu.png")?;
    let referencia = image::open(referencia)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let mut sajat_nyers = Vec::new();
    let mut referencia_nyers = Vec::new();
    let mut maszkolt = 0usize;
    for py in 0..MENU_SOR_MAGASSAG * 4 {
        for px in 0..MENU_SOR_SZELESSEG {
            // A két szomszédos művelet a jelenlegi PicaRustban szürke, a PicasaPy-ban aktív.
            // Csak e két, jegyen kívüli felirat raszterét hagyjuk ki; a menüsorok és elválasztók
            // háttere, valamint a névcímke tétel teljes tartalma összevetésben marad.
            let masik_muvelet_szovege =
                (3..169).contains(&px) && ((32..51).contains(&py) || (64..83).contains(&py));
            if masik_muvelet_szovege {
                maszkolt += 1;
                continue;
            }
            sajat_nyers.extend_from_slice(&kivagas.get_pixel(px, py).0);
            referencia_nyers.extend_from_slice(&referencia.get_pixel(px, py).0);
        }
    }
    let vizsgalt = (MENU_SOR_SZELESSEG * MENU_SOR_MAGASSAG * 4) as usize - maszkolt;
    let sajat = RgbImage::from_raw(vizsgalt as u32, 1, sajat_nyers)
        .ok_or("a vizsgált felületi pixelek mérete hibás")?;
    let referencia = RgbImage::from_raw(vizsgalt as u32, 1, referencia_nyers)
        .ok_or("a referencia felületi pixelek mérete hibás")?;
    let meres = kepek_osszevetese(&sajat, &referencia, 64)?;
    let felulethuseg = format!(
        "FELULETHUSEG: mappa-nevcimke-helyimenu terulet={x},{y},{}x{} kuszob=64 eltero={}/{} maszkolt_pixel={maszkolt}\n",
        MENU_SOR_SZELESSEG,
        MENU_SOR_MAGASSAG * 4,
        meres.eltero_pixel,
        meres.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), felulethuseg.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        meres.egyezik(0.05),
        "a mappa névcímke menüsora több mint 5%-ban eltér a PicasaPy-tól"
    );
    Ok(())
}

#[test]
fn a_mappa_nevcimke_menuje_az_adott_mappa_kepeit_arckeresi_sorba_teszi() -> Result<(), String> {
    let mut proba = Proba::uj("986-mappa-nevcimke")?;
    let (ki, be) = std::sync::mpsc::channel();
    proba.kezelo.arc_ki = ki;
    let eddig = proba.kezelo.arc_szamlalo.osszes.load(Ordering::SeqCst);

    let lista = proba.kezelo.oldalsav_lista();
    let sor = (0..lista.row_count())
        .find(|&i| lista.row_data(i).is_some_and(|e| e.fajta == "folder"))
        .and_then(|i| u16::try_from(i).ok())
        .ok_or("nincs mappasor az oldalsávban")?;
    let elso = proba.app.get_mappafejlec_y() + 33.0;
    proba.jobb_kattint((60.0, elso + 22.0 * f32::from(sor)));
    assert!(proba.helyi_nyitva(), "a mappamenü nem nyílt meg");
    nevcimke_menu_merese(&proba)?;

    proba.kattint(proba.sor("Névcímkék hozzáadása")?, PointerEventButton::Left);
    proba.feldolgoz();

    let kuldott: Vec<PathBuf> = be.try_iter().map(|foto: Foto| foto.ut).collect();
    let vart = mappa(2)
        .fotok
        .into_iter()
        .map(|foto| foto.ut)
        .collect::<Vec<_>>();
    assert_eq!(
        kuldott, vart,
        "nem a mappa képei kerültek az arcellenőrzőbe"
    );
    assert_eq!(
        proba.kezelo.arc_szamlalo.osszes.load(Ordering::SeqCst),
        eddig + 2,
        "az arcellenőrző számlálója nem követte a menü műveletét"
    );
    Ok(())
}
