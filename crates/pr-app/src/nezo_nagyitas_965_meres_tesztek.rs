//! A néző képe és tálcavezérlői PicasaPy képkockáihoz mérve (#965).

use super::{foto_iras, VagasProba};
use crate::felulet_generalt::{MenuAllapot, NezoNagyitasAllapot};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::munkasok::Foto;
use image::{ImageFormat, Rgb, RgbImage};
use slint::ComponentHandle;
use std::io::Write;
use std::path::Path;

pub(super) fn a_nezo_illesztett_tenyleges_es_400_szazalekos_kepe_picasapyhoz_merve(
) -> Result<(), String> {
    for minta in ["reszletes", "egyszinu"] {
        for magassag in [675, 680, 685] {
            let minta = minta.to_owned();
            std::thread::Builder::new()
                .name("965-keppontmeres".to_owned())
                .spawn(move || meres(magassag, &minta))
                .map_err(|hiba| hiba.to_string())?
                .join()
                .map_err(|_| "a képpontmérő szál hibával leállt".to_owned())??;
        }
    }
    Ok(())
}

fn meres(magassag: u32, minta: &str) -> Result<(), String> {
    let alap = TesztMappa::uj(&format!("965-picasapy-meres-{minta}-{magassag}"))?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let foto = if minta == "reszletes" {
        foto_bajtok_iras(
            &mappa.join("kep.jpg"),
            include_bytes!("../referencia/picasapy-nezo-nagyitas-965/minta-reszletes.jpg"),
        )?
    } else {
        let kep = RgbImage::from_pixel(320, 160, Rgb([255, 0, 0]));
        foto_iras(&mappa.join("kep.jpg"), &kep, ImageFormat::Jpeg)?
    };
    let mut proba = VagasProba::uj_merettel(&mappa, &[foto], 1000, magassag)?;
    crate::nezo_kijelzo::bekot(&proba.app);
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a mérőkép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;

    let ablakmeret = proba.app.window().size();
    let kepterulet_szel = proba.app.get_nezo_kepterulet_szel().round() as u32;
    let kepterulet_mag = proba.app.get_nezo_kepterulet_mag().round() as u32;
    let kepterulet_x = ablakmeret.width - kepterulet_szel - 14;
    let kepterulet_y = proba.app.global::<MenuAllapot>().get_magassag().round() as u32 + 61;
    let vezerlok_x = proba.app.get_nezo_nagyitas_x().round() as u32 - 110;
    let vezerlok_y = ablakmeret.height - 85;
    let kep_elo = if minta == "reszletes" {
        "reszletes-"
    } else {
        ""
    };

    for (allapot, ertek) in [("illesztett", 0.0), ("tenyleges", 0.5), ("400", 1.0)] {
        proba.app.global::<NezoNagyitasAllapot>().set_ertek(ertek);
        slint::platform::update_timers_and_animations();
        let kepernyo = proba.rajzol();
        let kepterulet = kivagas(
            &kepernyo,
            kepterulet_x,
            kepterulet_y,
            kepterulet_szel,
            kepterulet_mag,
        );
        merosor(
            &format!("nezo-{allapot}-{magassag}"),
            (kepterulet_x, kepterulet_y, kepterulet_szel, kepterulet_mag),
            &kepterulet,
            &format!("picasapy-nezo-nagyitas-965/{magassag}-{kep_elo}{allapot}-kep.png"),
        )?;
        if allapot == "400" {
            let (nw, nh) = (196_u32.min(kepterulet_szel), 132_u32.min(kepterulet_mag));
            let (nx, ny) = (kepterulet_szel - nw, kepterulet_mag - nh);
            let nav_kivagas = kivagas(&kepterulet, nx, ny, nw, nh);
            let ref_ut = picasapy_referencia_fajl(&format!(
                "picasapy-nezo-nagyitas-965/{magassag}-{kep_elo}{allapot}-kep.png"
            ))?;
            let ref_teljes = image::open(&ref_ut)
                .map_err(|hiba| format!("{}: {hiba}", ref_ut.display()))?
                .into_rgb8();
            let ref_nav = kivagas(&ref_teljes, nx, ny, nw, nh);
            merosor_navigator(
                &format!("zoom-navigator-{kep_elo}{allapot}-{magassag}"),
                (kepterulet_x + nx, kepterulet_y + ny, nw, nh),
                &nav_kivagas,
                &ref_nav,
            )?;
        }

        {
            let vezerlo = kivagas(&kepernyo, vezerlok_x, vezerlok_y, 237, 22);
            merosor(
                &format!("nezo-vezerlok-{allapot}-{magassag}"),
                (vezerlok_x, vezerlok_y, 237, 22),
                &vezerlo,
                &format!("picasapy-nezo-nagyitas-965/{magassag}-{allapot}-vezerlok.png"),
            )?;
            if allapot == "tenyleges" {
                let referencia_ut = picasapy_referencia_fajl(&format!(
                    "picasapy-nezo-nagyitas-965/{magassag}-tenyleges-vezerlok.png"
                ))?;
                let referencia = image::open(&referencia_ut)
                    .map_err(|hiba| format!("{}: {hiba}", referencia_ut.display()))?
                    .into_rgb8();
                let sajat = kivagas(&kepernyo, vezerlok_x, vezerlok_y, 237, 22);
                for (nev, dx, dy, szel, mag) in [
                    ("illesztes-gomb", 0, 0, 37, 22),
                    ("tenyleges-meret-gomb", 37, 0, 37, 22),
                    ("nagyitas-csuszka", 110, 0, 127, 22),
                ] {
                    merosor_keppel(
                        &format!("nezo-{nev}-{magassag}"),
                        (vezerlok_x + dx, vezerlok_y + dy, szel, mag),
                        &kivagas(&sajat, dx, dy, szel, mag),
                        &kivagas(&referencia, dx, dy, szel, mag),
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// A képterületnél nagyobb minta: illesztés és 100% között a szűrt kicsinyítés rajzolódik.
/// A két állás helye és mérete a futtatott PicasaPy képkockáival egyezik.
#[test]
fn tdd965_a_nagy_kep_kicsinyitve_es_egy_az_egyben_picasapyhoz_merve() -> Result<(), String> {
    let alap = TesztMappa::uj("965-picasapy-meres-nagy")?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let foto = foto_bajtok_iras(
        &mappa.join("kep.jpg"),
        include_bytes!("../referencia/picasapy-nezo-nagyitas-965/minta-nagy.jpg"),
    )?;
    let mut proba = VagasProba::uj_merettel(&mappa, &[foto], 1000, 680)?;
    crate::nezo_kijelzo::bekot(&proba.app);
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a mérőkép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;
    let _orzo =
        crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);

    let szel = proba.app.get_nezo_kepterulet_szel().round() as u32;
    let mag = proba.app.get_nezo_kepterulet_mag().round() as u32;
    let x = proba.app.window().size().width - szel - 14;
    let y = proba.app.global::<MenuAllapot>().get_magassag().round() as u32 + 61;
    for (allapot, ertek) in [("koztes", 0.25), ("tenyleges", 0.5)] {
        proba.app.global::<NezoNagyitasAllapot>().set_ertek(ertek);
        let szurt = allapot == "koztes";
        proba.varj("a teljes és a kicsinyített kép", move |p| {
            let gyors = p.app.global::<crate::GyorsNezoAllapot>();
            gyors.get_teljes_kep().size().width == 1800
                && (gyors.get_kicsinyitett_kep().size().width > 0) == szurt
        })?;
        proba.varj("egy ütem", |_| true)?;
        let kepernyo = proba.rajzol();
        let kepterulet = kivagas(&kepernyo, x, y, szel, mag);
        let nev = format!("nezo-nagy-{allapot}-680");
        let referencia = format!("picasapy-nezo-nagyitas-965/680-nagy-{allapot}-kep.png");
        if allapot == "koztes" {
            // a koztes referencia-képben a PicasaPy belső előnézeti képe még töltődik
            merosor_maszkolt(&nev, (x, y, szel, mag), &kepterulet, &referencia)?;
        } else {
            merosor(&nev, (x, y, szel, mag), &kepterulet, &referencia)?;
            let (nw, nh) = (186_u32.min(szel), 157_u32.min(mag));
            let (nx, ny) = (szel - nw, mag - nh);
            let nav_kivagas = kivagas(&kepterulet, nx, ny, nw, nh);
            let ref_ut = picasapy_referencia_fajl(&referencia)?;
            let ref_teljes = image::open(&ref_ut)
                .map_err(|hiba| format!("{}: {hiba}", ref_ut.display()))?
                .into_rgb8();
            let ref_nav = kivagas(&ref_teljes, nx, ny, nw, nh);
            merosor_navigator(
                "zoom-navigator-nagy-tenyleges-680",
                (x + nx, y + ny, nw, nh),
                &nav_kivagas,
                &ref_nav,
            )?;
        }
    }
    Ok(())
}

fn foto_bajtok_iras(ut: &Path, bajtok: &[u8]) -> Result<Foto, String> {
    std::fs::write(ut, bajtok).map_err(|hiba| hiba.to_string())?;
    let meret = std::fs::metadata(ut)
        .map_err(|hiba| hiba.to_string())?
        .len();
    Ok(Foto {
        ut: ut.to_path_buf(),
        meret,
        mtime_ns: 1,
    })
}

fn kivagas(kep: &RgbImage, x: u32, y: u32, szel: u32, mag: u32) -> RgbImage {
    image::imageops::crop_imm(kep, x, y, szel, mag).to_image()
}

fn merosor(
    nev: &str,
    (x, y, szel, mag): (u32, u32, u32, u32),
    sajat: &RgbImage,
    referencia: &str,
) -> Result<(), String> {
    let ut = picasapy_referencia_fajl(referencia)?;
    let minta = image::open(&ut)
        .map_err(|hiba| format!("{}: {hiba}", ut.display()))?
        .into_rgb8();
    merosor_keppel(nev, (x, y, szel, mag), sajat, &minta)
}

fn merosor_maszkolt(
    nev: &str,
    (x, y, _szel, _mag): (u32, u32, u32, u32),
    sajat: &RgbImage,
    referencia: &str,
) -> Result<(), String> {
    let ut = picasapy_referencia_fajl(referencia)?;
    let minta = image::open(&ut)
        .map_err(|hiba| format!("{}: {hiba}", ut.display()))?
        .into_rgb8();
    let kozos_szel = sajat.width().min(minta.width());
    let kozos_mag = sajat.height().min(minta.height());
    let sajat = kivagas(sajat, 0, 0, kozos_szel, kozos_mag);
    let minta = kivagas(&minta, 0, 0, kozos_szel, kozos_mag);
    // A PicasaPy-nál a mostani körből kihagyott navigátor 196x132 képpontos
    // keretben jelenik meg a nézőkép-kivágás jobb alsó sarkában.
    let (mw, mh) = (196, 132);
    let (mx, my) = (kozos_szel - mw, kozos_mag - mh);
    let osszes = (kozos_szel * kozos_mag - mw * mh) as usize;
    let mut eltero = 0usize;
    for py in 0..kozos_mag {
        for px in 0..kozos_szel {
            if px >= mx && px < mx + mw && py >= my && py < my + mh {
                continue;
            }
            let a = sajat.get_pixel(px, py);
            let b = minta.get_pixel(px, py);
            let max_kulonbseg = a.0[0]
                .abs_diff(b.0[0])
                .max(a.0[1].abs_diff(b.0[1]))
                .max(a.0[2].abs_diff(b.0[2]));
            if max_kulonbseg > 64 {
                eltero += 1;
            }
        }
    }
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{kozos_szel}x{kozos_mag} kuszob=64 eltero={eltero}/{osszes} maszkolt_pixel={}",
        mw * mh,
    );
    std::io::stdout()
        .write_all(format!("{sor}\n").as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    if eltero * 100 > osszes * 5 {
        return Err(format!("{sor}: az eltérés több mint 5%"));
    }
    Ok(())
}

fn merosor_keppel(
    nev: &str,
    (x, y, _szel, _mag): (u32, u32, u32, u32),
    sajat: &RgbImage,
    minta: &RgbImage,
) -> Result<(), String> {
    let kozos_szel = sajat.width().min(minta.width());
    let kozos_mag = sajat.height().min(minta.height());
    let sajat = kivagas(sajat, 0, 0, kozos_szel, kozos_mag);
    let minta = kivagas(minta, 0, 0, kozos_szel, kozos_mag);
    let elteres = kepek_osszevetese(&sajat, &minta, 64)?;
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{kozos_szel}x{kozos_mag} kuszob=64 eltero={}/{}",
        elteres.eltero_pixel, elteres.osszes_pixel,
    );
    std::io::stdout()
        .write_all(format!("{sor}\n").as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    if elteres.eltero_pixel * 100 > elteres.osszes_pixel * 5 {
        return Err(format!("{sor}: az eltérés több mint 5%"));
    }
    Ok(())
}

/// A PicaPy `ZoomNavigator.qml`-ben az `anchors.right` és az `x`/`width` kötési kör
/// miatt a kék kerettől jobbra eső sötétítő fátyol hiányzik; a PicaRust mind a négy
/// oldalt árnyalja, ezért a hiányzó jobb sávot külön maszkolva mérjük az elem hűségét.
fn merosor_navigator(
    nev: &str,
    (x, y, _szel, _mag): (u32, u32, u32, u32),
    sajat: &RgbImage,
    minta: &RgbImage,
) -> Result<(), String> {
    let kozos_szel = sajat.width().min(minta.width());
    let kozos_mag = sajat.height().min(minta.height());
    let mut vp_min_x = u32::MAX;
    let mut vp_max_x = 0u32;
    let mut vp_min_y = u32::MAX;
    let mut vp_max_y = 0u32;
    for py in 0..kozos_mag {
        for px in 0..kozos_szel {
            let p = minta.get_pixel(px, py).0;
            if p[0] < 95 && (120..=160).contains(&p[1]) && p[2] > 220 {
                vp_min_x = vp_min_x.min(px);
                vp_max_x = vp_max_x.max(px);
                vp_min_y = vp_min_y.min(py);
                vp_max_y = vp_max_y.max(py);
            }
        }
    }
    let mask_bal = vp_max_x.saturating_add(1);
    let mask_felso = vp_min_y;
    let mask_also = vp_max_y.saturating_add(1);
    let mask_van = vp_max_x > vp_min_x && vp_max_y > vp_min_y && mask_bal < kozos_szel;
    let mut eltero = 0usize;
    let mut osszes = 0usize;
    let mut maszkolt = 0usize;
    for py in 0..kozos_mag {
        for px in 0..kozos_szel {
            if mask_van && px >= mask_bal && py >= mask_felso && py < mask_also {
                maszkolt += 1;
                continue;
            }
            osszes += 1;
            let a = sajat.get_pixel(px, py).0;
            let b = minta.get_pixel(px, py).0;
            let d = a[0]
                .abs_diff(b[0])
                .max(a[1].abs_diff(b[1]))
                .max(a[2].abs_diff(b[2]));
            if d > 64 {
                eltero += 1;
            }
        }
    }
    let sor = if maszkolt > 0 {
        format!(
            "FELULETHUSEG: {nev} terulet={x},{y},{kozos_szel}x{kozos_mag} kuszob=64 eltero={eltero}/{osszes} maszkolt_pixel={maszkolt}",
        )
    } else {
        format!(
            "FELULETHUSEG: {nev} terulet={x},{y},{kozos_szel}x{kozos_mag} kuszob=64 eltero={eltero}/{osszes}",
        )
    };
    std::io::stdout()
        .write_all(format!("{sor}\n").as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    if eltero * 100 > osszes.max(1) * 5 {
        return Err(format!("{sor}: az eltérés több mint 5%"));
    }
    Ok(())
}
