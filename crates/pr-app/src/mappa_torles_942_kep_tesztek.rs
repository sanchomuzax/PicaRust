//! #942: a két kérdés és a helyi menü megjelenítő tételének képe a PicasaPy offscreen képéhez
//! mérve (referencia/picasapy-mappa-torles és picasapy-mappa-megjelenites).

use super::*;
use crate::kepernyokep::{picasapy_referencia_fajl, png_osszevetese};
use crate::HelyiMenuAllapot;

/// A kérdés doboza az 1000x680-as ablakban; a PicasaPy képe pontosan ennyi.
const DOBOZ: (u32, u32, u32, u32) = (334, 282, 332, 116);

fn ablakkep(proba: &Proba) -> RgbImage {
    let puffer = rajz(&proba.ablak);
    let meret = proba.ablak.size();
    RgbImage::from_fn(meret.width, meret.height, |x, y| {
        let p = puffer[(y * meret.width + x) as usize];
        Rgb([p.r, p.g, p.b])
    })
}

/// A rontás: a doboz címét a doboz háttere takarja el, mintha ki sem íródott volna.
fn cim_nelkul(kep: &RgbImage) -> RgbImage {
    RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        if (4..124).contains(&x) && (4..24).contains(&y) {
            Rgb([0xea, 0xea, 0xea])
        } else {
            *kep.get_pixel(x, y)
        }
    })
}

/// Bukik 5 % vagy a saját kerete fölött, és akkor is, ha a cím nélküli rontás beleférne a
/// keretbe: ekkora dobozon az 5 % egy hiányzó feliratot is átengedne.
fn hasonlit(proba: &Proba, allapot: &str, fajl: &str, keret: usize, kimenet: &Path) -> Eredmeny942 {
    let (x, y, szeles, magas) = DOBOZ;
    let kivagas = image::imageops::crop_imm(&ablakkep(proba), x, y, szeles, magas).to_image();
    let referencia = picasapy_referencia_fajl(&format!("picasapy-mappa-torles/{fajl}"))?;
    let merd = |kep: &RgbImage, nev: String| {
        let ut = kimenet.join(nev);
        kep.save(&ut).map_err(hibaszoveg)?;
        png_osszevetese(&ut, &referencia, 64)
    };
    let elteres = merd(&kivagas, fajl.to_owned())?;
    let rontas = merd(&cim_nelkul(&kivagas), format!("rontott-{fajl}"))?;
    let sor = format!(
        "FELULETHUSEG: {allapot} terulet={x},{y},{szeles}x{magas} kuszob=64 eltero={}/{}\n\
         FELULETHUSEG-ELLENPROBA: {allapot} kuszob=64 eltero={} rontott={} keret={keret}\n",
        elteres.eltero_pixel, elteres.osszes_pixel, elteres.eltero_pixel, rontas.eltero_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(hibaszoveg)?;
    match elteres.egyezik(0.05) && elteres.eltero_pixel <= keret && rontas.eltero_pixel > keret {
        true => Ok(()),
        false => Err(format!(
            "{allapot}: kereten kívüli eltérés vagy vak keret: {sor}"
        )),
    }
}

#[test]
fn mappa_torles_942_a_ket_kerdes_kepe_egyezik_a_picasapy_kepevel() -> Eredmeny942 {
    let gyoker = keptar("942-kep", &["2024-nyar", "2025-tel"])?;
    let gyorstar = TesztGyorstar::uj("942-kep-adat")?;
    let kuka = TesztGyorstar::uj("942-kep-kuka")?;
    let kimenet = TesztGyorstar::uj("942-kep-kimenet")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;

    proba.helyi_menubol("2024-nyar", "folderMenuDeleteFolder")?;
    hasonlit(
        &proba,
        "mappa-torles-kerdes",
        "torles.png",
        1100,
        &kimenet.0,
    )?;
    proba.billentyu(Key::Escape);

    // az eltávolítás kérdésében a teljes út áll: a referencia semleges útjával rajzolva mérhető
    proba.valaszd_a_mappat("2025-tel")?;
    proba.fomenubol("menuFolderRemoveFromPicasa")?;
    proba
        .app
        .global::<MappaMuveletAllapot>()
        .set_kerdes(eltavolitas_kerdese(Path::new("/kepek/2025-tel")).into());
    proba.rajzol();
    hasonlit(
        &proba,
        "mappa-eltavolitas-kerdes",
        "eltavolitas.png",
        1300,
        &kimenet.0,
    )
}

/// A rács mappafejlécének helyi menüje a mappára.
pub(super) fn fejlec_menu(proba: &Proba, mappa: &Path) {
    let helyi = proba.app.global::<HelyiMenuAllapot>();
    helyi.set_mappa_ut(mappa.to_string_lossy().as_ref().into());
    proba.rajzoltak.borrow_mut().clear();
    helyi.invoke_racs_mappa_kerve(500.0, 200.0);
    proba.rajzol();
}

/// A fejlécmenü megjelenítő tétele a PicasaPy képéhez mérve. Az ellenpróba a nem rejtett mappa
/// ugyanazon tétele (elrejtő felirattal): annak a keret fölött kell lennie.
pub(super) fn megjelenito_tetel_merese(
    proba: &Proba,
    rejtett: &Path,
    lathato: &Path,
    kimenet: &Path,
) -> Eredmeny942 {
    let referencia =
        picasapy_referencia_fajl("picasapy-mappa-megjelenites/helyi-menu-megjelenites.png")?;
    let (szeles, magas) = image::image_dimensions(&referencia).map_err(hibaszoveg)?;
    let merd = |mappa: &Path, nev: &str| {
        fejlec_menu(proba, mappa);
        let (tetel, _) = proba.tetel("folderMenuHideFolder")?;
        let (x, y) = (tetel.x as u32, tetel.y as u32);
        let kivagas = image::imageops::crop_imm(&ablakkep(proba), x, y, szeles, magas).to_image();
        let ut = kimenet.join(nev);
        kivagas.save(&ut).map_err(hibaszoveg)?;
        let elteres = png_osszevetese(&ut, &referencia, 64)?;
        proba.app.global::<MenuAllapot>().invoke_zarj();
        proba.rajzol();
        Ok::<_, String>((x, y, elteres))
    };
    let (x, y, elteres) = merd(rejtett, "megjelenites.png")?;
    let (_, _, rontas) = merd(lathato, "elrejtes.png")?;
    let keret = 300;
    let sor = format!(
        "FELULETHUSEG: mappa-megjelenites-helyimenu terulet={x},{y},{szeles}x{magas} kuszob=64 \
         eltero={}/{}\n\
         FELULETHUSEG-ELLENPROBA: mappa-megjelenites-helyimenu kuszob=64 eltero={} rontott={} \
         keret={keret}\n",
        elteres.eltero_pixel, elteres.osszes_pixel, elteres.eltero_pixel, rontas.eltero_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(hibaszoveg)?;
    match elteres.egyezik(0.05) && elteres.eltero_pixel <= keret && rontas.eltero_pixel > keret {
        true => Ok(()),
        false => Err(format!("kereten kívüli eltérés vagy vak keret: {sor}")),
    }
}
