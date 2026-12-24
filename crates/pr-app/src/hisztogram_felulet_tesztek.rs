//! A képnéző alsó hisztogramdobozának valódi megnyitási és képi próbái (#611).

use super::{foto_iras, Proba};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::munkasok::Eredmeny;
use image::{imageops, ImageFormat, Rgb, RgbImage};
use pr_thumbs::belyegkep::Pixelek;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};
use std::io::Write;

#[path = "hisztogram_allapot_tesztek.rs"]
mod allapot;
#[path = "hisztogram_gorbe_tesztek.rs"]
mod gorbe;
#[path = "hisztogram_panel_tesztek.rs"]
mod panel;

const ABLAKMAGASSAGOK: [u32; 3] = [675, 680, 685];
const DOBOZ_SZELESSEG: u32 = 238;
const DOBOZ_MAGASSAG: u32 = 144;
const GEOMETRIA_TURES: u32 = 3;
/// A doboz 1 képpontos keretének színe (`hisztogram.slint`).
const KERETSZIN: [u8; 3] = [0xb5, 0xb5, 0xb5];
/// A doboz fejlécsávja: a felső széltől a hisztogram tetejéig (25 képpont), a címmel és a
/// környezetével. A hiányzó cím itt 10% körüli, az 1 képponttal elcsúszott 11% körüli eltérés;
/// a betűk szűk sávja (213x15) azonos helyen is 5,7%, a Qt és a Slint betűsimítása miatt.
const CIM_SAV: (u32, u32, u32, u32) = (0, 0, 238, 25);

/// A felirat sötét képpontjai: a jelenlétét méri, a betűsimítás eltérésétől függetlenül.
fn sotet_keppontok(kep: &RgbImage) -> usize {
    kep.pixels()
        .filter(|keppont| keppont.0.iter().all(|csatorna| *csatorna < 150))
        .count()
}

/// A leghosszabb összefüggő futás kezdete és hossza.
fn leghosszabb_futas(jelek: impl Iterator<Item = bool>) -> (u32, u32) {
    let (mut legjobb, mut kezdet, mut hossz) = ((0, 0), 0, 0);
    for (hely, jel) in jelek.enumerate() {
        if !jel {
            hossz = 0;
            continue;
        }
        if hossz == 0 {
            kezdet = hely as u32;
        }
        hossz += 1;
        if hossz > legjobb.1 {
            legjobb = (kezdet, hossz);
        }
    }
    legjobb
}

/// A hisztogramdoboz helye és mérete a kirajzolt képről mérve (x, y, szélesség, magasság): a
/// 280 képpont széles szerkesztőpanelen a doboz keretszínű, hosszú vízszintes és függőleges
/// élei adják. Így a doboz elcsúszása vagy átméretezése a mért értéken látszik.
fn doboz_a_keprol(kep: &RgbImage) -> Result<(u32, u32, u32, u32), String> {
    let keret = |x: u32, y: u32| kep.get_pixel(x, y).0 == KERETSZIN;
    let panel_szel = kep.width().min(280);
    let sorok = (0..kep.height())
        .filter(|&y| leghosszabb_futas((0..panel_szel).map(|x| keret(x, y))).1 >= 200)
        .collect::<Vec<_>>();
    let oszlopok = (0..panel_szel)
        .filter(|&x| leghosszabb_futas((0..kep.height()).map(|y| keret(x, y))).1 >= 100)
        .collect::<Vec<_>>();
    match (sorok.as_slice(), oszlopok.as_slice()) {
        (&[teto, alj], &[bal, jobb]) => Ok((bal, teto, jobb - bal + 1, alj - teto + 1)),
        _ => Err(format!(
            "a hisztogramdoboz kerete nem mérhető a képről: élsorok {sorok:?}, éloszlopok {oszlopok:?}"
        )),
    }
}

/// A látható nagy képből számolt görbe: ennek kell a dobozban állnia.
fn lathato_kep_gorbeje(proba: &Proba) -> Result<Vec<u8>, String> {
    let kep = proba.app.get_nezo_kep();
    let puffer = kep.to_rgb8().ok_or("nincs látható nagy kép")?;
    let mut rgb = Vec::with_capacity(puffer.as_slice().len() * 3);
    for pixel in puffer.as_slice() {
        rgb.extend([pixel.r, pixel.g, pixel.b]);
    }
    let pixelek = Pixelek {
        szel: puffer.width(),
        mag: puffer.height(),
        rgb,
    };
    Ok(crate::hisztogram::Hisztogram::szamol(&pixelek).kep().rgb)
}

/// Egy háttéreredmény a néző feldolgozóján át, ahogy a felület ütemében érkezne.
fn erkezik(proba: &Proba, eredmeny: Eredmeny) {
    let _ = crate::felulet::nezo_felulet::feldolgoz_eredmenyt(
        &proba.app,
        &proba.kezelo.allapot,
        &proba.kezelo.szerkeszto,
        proba.kezelo.szerkeszto_munkas.as_ref(),
        eredmeny,
    );
}

fn picasapy_doboz_geometria(magassag: u32) -> Result<(u32, u32, u32, u32), String> {
    picasapy_geometria("picasapy-hisztogram", magassag)
}

/// A doboz PicasaPyban mért helye és mérete a megadott referencia-mappából.
fn picasapy_geometria(mappa: &str, magassag: u32) -> Result<(u32, u32, u32, u32), String> {
    let ut = picasapy_referencia_fajl(&format!("{mappa}/geometria.txt"))?;
    let meres = std::fs::read_to_string(ut).map_err(|hiba| hiba.to_string())?;
    for (sorszam, sor) in meres.lines().enumerate() {
        let mezok = sor.split_whitespace().collect::<Vec<_>>();
        if mezok.len() != 5 {
            return Err(format!(
                "hibás PicasaPy-geometria a(z) {}. sorban",
                sorszam + 1
            ));
        }
        let ertekek = mezok
            .iter()
            .map(|mezo| mezo.parse::<u32>().map_err(|hiba| hiba.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        if ertekek[0] == magassag {
            return Ok((ertekek[1], ertekek[2], ertekek[3], ertekek[4]));
        }
    }
    Err(format!(
        "hiányzó PicasaPy-geometria {magassag} px-es ablakhoz"
    ))
}

fn meresi_minta() -> RgbImage {
    RgbImage::from_fn(512, 512, |x, y| {
        let ertek = ((y / 32) * 16 + x / 32) as u8;
        Rgb([ertek, ertek / 2, (ertek / 4) * 4])
    })
}

fn hisztogram_pixelei(proba: &Proba) -> Result<Vec<u8>, String> {
    let puffer = proba
        .app
        .get_hisztogram_kep()
        .to_rgb8()
        .ok_or("a hisztogram képe még nem érkezett meg")?;
    let mut pixelek = Vec::with_capacity(puffer.as_slice().len() * 3);
    for pixel in puffer.as_slice() {
        pixelek.extend([pixel.r, pixel.g, pixel.b]);
    }
    Ok(pixelek)
}

fn hisztogram_elso_pixel(proba: &Proba) -> Result<[u8; 3], String> {
    let pixelek = hisztogram_pixelei(proba)?;
    let elso = pixelek
        .get(..3)
        .ok_or("a hisztogram képe nem tartalmaz pixelt")?;
    Ok([elso[0], elso[1], elso[2]])
}

fn hamis_hisztogram() -> Pixelek {
    RgbImage::from_pixel(213, 59, Rgb([250, 10, 10])).into()
}

fn szines_hisztogram(szin: Rgb<u8>) -> Pixelek {
    RgbImage::from_pixel(213, 59, szin).into()
}

fn kepernyo_megnyitasa(proba: &mut Proba) -> Result<(), String> {
    let racs_szel = 1000.0 - 278.0;
    let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
    proba.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
    proba.varj(
        "a valódi dupla kattintás megnyitja a szerkeszthető képet",
        |p| p.app.get_nezo_nyitva() && p.app.get_szerkeszto_allapot().szerkesztheto,
    )
}

fn megnyitott_foto(proba: &Proba) -> Result<(usize, crate::munkasok::Foto, u64), String> {
    let allapot = proba.kezelo.allapot.borrow();
    let id = allapot.nezett.ok_or("nincs nyitott kép")?;
    let foto = allapot
        .fotok
        .get(id)
        .cloned()
        .ok_or("a megnyitott kép hiányzik a modellből")?;
    Ok((id, foto, allapot.nagy_kep_sorszam()))
}

fn exif_minta_foto(album: &std::path::Path) -> Result<crate::munkasok::Foto, String> {
    let minta_ut = picasapy_referencia_fajl("picasapy-hisztogram-exif/hisztogram-exif-minta.png")?;
    let bajtok = std::fs::read(minta_ut).map_err(|hiba| hiba.to_string())?;
    let ut = album.join("minta.png");
    std::fs::create_dir_all(album).map_err(|hiba| hiba.to_string())?;
    std::fs::write(&ut, &bajtok).map_err(|hiba| hiba.to_string())?;
    Ok(crate::munkasok::Foto {
        ut,
        meret: bajtok.len() as u64,
        mtime_ns: 1,
    })
}

#[test]
fn a_hisztogram_a_valodi_megnyitasi_utban_es_harom_ablakmagassagnal_egyezik() -> Result<(), String>
{
    std::thread::spawn(|| -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("611-hisztogram")?;
        let album = alap.0.join("album");
        let foto = foto_iras(
            &album.join("minta.png"),
            &meresi_minta(),
            ImageFormat::Png,
        )?;
        let mut proba = Proba::uj(&album, &[foto])?;
        proba
            .ablak
            .set_size(PhysicalSize::new(1000, ABLAKMAGASSAGOK[0]));
        let _ = proba.rajzol();

        // A rács első cellájának tényleges mérete és helye alapján nyitunk.
        let racs_szel = 1000.0 - 278.0;
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
        proba.dupla_kattint(
            272.0 + cella_szel / 2.0,
            90.0 + 135.0 + 9.0 + 72.0,
        );
        proba.varj("a rácsos dupla kattintás megnyitja a szerkeszthető képet", |p| {
            p.app.get_nezo_nyitva() && p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        proba.varj("a háttérszálas hisztogram megérkezik", |p| {
            p.app
                .get_hisztogram_kep()
                .to_rgb8()
                .is_some_and(|kep| kep.as_slice().len() == 213 * 59)
        })?;

        for magassag in ABLAKMAGASSAGOK {
            proba
                .ablak
                .set_size(PhysicalSize::new(1000, magassag));
            proba.varj("az átméretezett ablak geometriája elkészül", |p| {
                p.rajzol().dimensions() == (1000, magassag)
            })?;
            let kepernyo = proba.rajzol();
            let py_ut = picasapy_referencia_fajl(&format!(
                "picasapy-hisztogram/picasapy-hisztogram-{magassag}.png"
            ))?;
            let py_kepernyo = image::open(py_ut)
                .map_err(|hiba| hiba.to_string())?
                .into_rgb8();
            let picasapy = picasapy_doboz_geometria(magassag)?;
            // a PicaRust doboza a kirajzolt képről mérve, nem az elrendezés képletéből
            let pica_rust = doboz_a_keprol(&kepernyo)?;
            if kepernyo.dimensions() != (1000, magassag)
                || py_kepernyo.width() < picasapy.0 + picasapy.2
                || py_kepernyo.height() < picasapy.1 + picasapy.3
            {
                return Err(format!(
                    "a {magassag} px-es PicaRust/PicasaPy képpár mérete nem tartalmazza a mért dobozt {picasapy:?}: {:?} / {:?}",
                    kepernyo.dimensions(),
                    py_kepernyo.dimensions()
                ));
            }
            for (nev, rust_ertek, py_ertek) in [
                ("x", pica_rust.0, picasapy.0),
                ("y", pica_rust.1, picasapy.1),
                ("szélesség", pica_rust.2, picasapy.2),
                ("magasság", pica_rust.3, picasapy.3),
            ] {
                assert!(
                    rust_ertek.abs_diff(py_ertek) <= GEOMETRIA_TURES,
                    "a {nev} geometria {magassag} px-nél: PicaRust={rust_ertek}, PicasaPy={py_ertek}, tűrés={GEOMETRIA_TURES} px"
                );
            }

            let pica_rust_doboz = imageops::crop_imm(
                &kepernyo,
                pica_rust.0,
                pica_rust.1,
                pica_rust.2,
                pica_rust.3,
            )
            .to_image();
            let picasapy_doboz = imageops::crop_imm(
                &py_kepernyo,
                picasapy.0,
                picasapy.1,
                picasapy.2,
                picasapy.3,
            )
            .to_image();
            // A cím külön sávban: a teljes doboz 5%-os határa alatt a hiányzó felirat is elfért.
            let (cim_x, cim_y, cim_szel, cim_mag) = CIM_SAV;
            let rust_cim =
                imageops::crop_imm(&pica_rust_doboz, cim_x, cim_y, cim_szel, cim_mag).to_image();
            let py_cim =
                imageops::crop_imm(&picasapy_doboz, cim_x, cim_y, cim_szel, cim_mag).to_image();
            let cim_elteres = kepek_osszevetese(&rust_cim, &py_cim, 64)?;
            writeln!(
                std::io::stdout(),
                "FELULETHUSEG: hisztogram_cim_{magassag} terulet={},{},{cim_szel}x{cim_mag} kuszob=64 eltero={}/{}",
                pica_rust.0 + cim_x,
                pica_rust.1 + cim_y,
                cim_elteres.eltero_pixel,
                cim_elteres.osszes_pixel
            )
            .map_err(|hiba| hiba.to_string())?;
            let (rust_sotet, py_sotet) = (sotet_keppontok(&rust_cim), sotet_keppontok(&py_cim));
            assert!(
                py_sotet > 0 && rust_sotet * 2 >= py_sotet,
                "a hisztogramdoboz címe {magassag} px-nél hiányzik: PicaRust={rust_sotet}, PicasaPy={py_sotet} sötét képpont"
            );
            assert!(
                cim_elteres.eltero_arany() <= 0.05,
                "a {magassag} px-es hisztogramcím eltérése {:.2}% (küszöb 5%)",
                cim_elteres.eltero_arany() * 100.0
            );
            let elteres = kepek_osszevetese(&pica_rust_doboz, &picasapy_doboz, 64)?;
            let arany = elteres.eltero_pixel as f64 / elteres.osszes_pixel as f64;
            writeln!(
                std::io::stdout(),
                "FELULETHUSEG: hisztogram_nezo_{magassag} terulet={},{},{}x{} kuszob=64 eltero={}/{}",
                pica_rust.0,
                pica_rust.1,
                pica_rust.2,
                pica_rust.3,
                elteres.eltero_pixel,
                elteres.osszes_pixel
            )
            .map_err(|hiba| hiba.to_string())?;
            assert!(
                arany <= 0.05,
                "a {magassag} px-es hisztogramdoboz eltérése {:.2}% (küszöb 5%)",
                arany * 100.0
            );
        }

        proba
            .ablak
            .set_size(PhysicalSize::new(1000, 680));
        proba.varj("visszaméretezés a szerkesztés próbájához", |p| {
            p.rajzol().dimensions() == (1000, 680)
        })?;
        assert_eq!(
            hisztogram_pixelei(&proba)?,
            lathato_kep_gorbeje(&proba)?,
            "megnyitás után a doboz a látható kép görbéjét mutatja"
        );

        // Folyamatos húzás a Derítőfény csúszkán, lenyomva tartott gombbal: minden megállónál
        // új közbenső kép jelenik meg, és a doboz görbéje ebből a képből számolt görbe.
        let hely = |x: f32| LogicalPosition::new(x, 350.0);
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position: hely(109.0) });
        proba.app.window().dispatch_event(WindowEvent::PointerPressed {
            position: hely(109.0),
            button: PointerEventButton::Left,
        });
        for x in [128.0, 147.0, 165.0] {
            let elotte = hisztogram_pixelei(&proba)?;
            proba
                .app
                .window()
                .dispatch_event(WindowEvent::PointerMoved { position: hely(x) });
            proba.kezelo.utem(&proba.app);
            proba.varj("húzás közben a közbenső kép görbéje megérkezik", |p| {
                hisztogram_pixelei(p).is_ok_and(|pixelek| pixelek != elotte)
            })?;
            assert_eq!(
                hisztogram_pixelei(&proba)?,
                lathato_kep_gorbeje(&proba)?,
                "húzás közben ({x} px) a görbe a megjelenő közbenső képé"
            );
        }
        proba.app.window().dispatch_event(WindowEvent::PointerReleased {
            position: hely(165.0),
            button: PointerEventButton::Left,
        });
        proba.kezelo.utem(&proba.app);
        proba.varj("a Derítőfény csúszka megváltozik", |p| {
            p.app.get_szerkeszto_allapot().deritofeny > 0.49
        })?;
        proba.varj("a húzás végén is a látható kép görbéje áll a dobozban", |p| {
            hisztogram_pixelei(p).ok() == lathato_kep_gorbeje(p).ok()
        })?;

        let jelenlegi_gorbe = hisztogram_pixelei(&proba)?;
        let (_, foto, kep_sorszam) = megnyitott_foto(&proba)?;
        let regi_kep_sorszam = kep_sorszam
            .checked_sub(1)
            .ok_or("a megnyitás nem adott sorszámot a késői esemény próbájához")?;
        erkezik(
            &proba,
            Eredmeny::NagyHisztogram {
                megnyitas_sorszam: regi_kep_sorszam,
                foto,
                kep: hamis_hisztogram(),
            },
        );
        assert_eq!(
            jelenlegi_gorbe,
            hisztogram_pixelei(&proba)?,
            "egy korábbi kép hisztogramja nem írhatja felül az aktuálist"
        );

        Ok(())
    })
    .join()
    .map_err(|_| "a hisztogram-próba szála pánikolt".to_owned())?
}

#[test]
fn a_picasapybol_mert_exif_adat_es_a_kameraoszlopok_megegyeznek() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("611-hisztogram-exif")?;
        let album = alap.0.join("album");
        let foto = exif_minta_foto(&album)?;
        let mut proba = Proba::uj(&album, &[foto])?;
        let _ = proba.rajzol();
        kepernyo_megnyitasa(&mut proba)?;
        proba.varj("az EXIF-es hisztogram és kameraadat megérkezik", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
                && !p.app.get_kamera_adat_bal().is_empty()
        })?;

        let meres_ut =
            picasapy_referencia_fajl("picasapy-hisztogram-exif/kamera-osszefoglalo.txt")?;
        let meres = std::fs::read_to_string(meres_ut).map_err(|hiba| hiba.to_string())?;
        let vart_bal = meres
            .lines()
            .map(|sor| {
                sor.split_once('\t')
                    .map(|(bal, _)| bal)
                    .ok_or_else(|| "hibás PicasaPy-kameraösszefoglaló".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let vart_jobb = meres
            .lines()
            .map(|sor| {
                sor.split_once('\t')
                    .map(|(_, jobb)| jobb)
                    .ok_or_else(|| "hibás PicasaPy-kameraösszefoglaló".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|cella| !cella.is_empty())
            .collect::<Vec<_>>();
        assert_eq!(
            proba
                .app
                .get_kamera_adat_bal()
                .as_str()
                .lines()
                .collect::<Vec<_>>(),
            vart_bal,
            "a bal kameraoszlop egyezzen a futó PicasaPy mérésével"
        );
        assert_eq!(
            proba
                .app
                .get_kamera_adat_jobb()
                .as_str()
                .lines()
                .collect::<Vec<_>>(),
            vart_jobb,
            "a jobb kameraoszlop egyezzen a futó PicasaPy mérésével"
        );

        let kepernyo = proba.rajzol();
        let py_ut =
            picasapy_referencia_fajl("picasapy-hisztogram-exif/picasapy-hisztogram-680.png")?;
        let py = image::open(py_ut)
            .map_err(|hiba| hiba.to_string())?
            .into_rgb8();
        let py_doboz = picasapy_doboz_geometria(680)?;
        let rust_doboz = doboz_a_keprol(&kepernyo)?;
        let rust_kamera =
            imageops::crop_imm(&kepernyo, rust_doboz.0 + 13, rust_doboz.1 + 82, 213, 41).to_image();
        let py_kamera =
            imageops::crop_imm(&py, py_doboz.0 + 13, py_doboz.1 + 82, 213, 41).to_image();
        let elteres = kepek_osszevetese(&rust_kamera, &py_kamera, 64)?;
        let arany = elteres.eltero_pixel as f64 / elteres.osszes_pixel as f64;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: kamera_exif terulet={},{},213x41 kuszob=64 eltero={}/{}",
            rust_doboz.0 + 13,
            rust_doboz.1 + 82,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
        assert!(
            arany <= 0.05,
            "az EXIF-adatos kameraoszlop eltérése {:.2}% (küszöb 5%)",
            arany * 100.0
        );

        // A görbe teljes területe a PicasaPy képéhez mérve, az átfedő alsó sávval együtt.
        let rust_gorbe =
            imageops::crop_imm(&kepernyo, rust_doboz.0 + 13, rust_doboz.1 + 25, 213, 59).to_image();
        let py_gorbe =
            imageops::crop_imm(&py, py_doboz.0 + 13, py_doboz.1 + 25, 213, 59).to_image();
        let gorbe_elteres = kepek_osszevetese(&rust_gorbe, &py_gorbe, 64)?;
        let gorbe_arany = gorbe_elteres.eltero_pixel as f64 / gorbe_elteres.osszes_pixel as f64;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: hisztogram_gorbe terulet={},{},213x59 kuszob=64 eltero={}/{}",
            rust_doboz.0 + 13,
            rust_doboz.1 + 25,
            gorbe_elteres.eltero_pixel,
            gorbe_elteres.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
        assert!(
            gorbe_arany <= 0.05,
            "a görbe területének eltérése {:.2}% (küszöb 5%)",
            gorbe_arany * 100.0
        );

        // A görbe és a kameraadat két képpontos átfedése (a doboz 82. és 83. sora):
        // itt a görbe takar, ahogy a PicasaPy, a szöveg nem üt át rajta. Az ékezetes
        // nagybetűk tintája biztosan eléri a sávot, így a próba a régi sorrenddel bukik.
        let (_, foto, megnyitas_sorszam) = megnyitott_foto(&proba)?;
        erkezik(
            &proba,
            Eredmeny::KameraAdat {
                megnyitas_sorszam,
                foto,
                bal: "ÁÉŐ ÁÉŐ ÁÉŐ".to_owned(),
                jobb: "ÁÉŐ".to_owned(),
            },
        );
        let kepernyo = proba.rajzol();
        let rust_sav =
            imageops::crop_imm(&kepernyo, rust_doboz.0 + 13, rust_doboz.1 + 82, 213, 2).to_image();
        let gorbe = hisztogram_pixelei(&proba)?;
        let gorbe_alja = &gorbe[gorbe.len() - 213 * 2 * 3..];
        assert_eq!(
            rust_sav.as_raw().as_slice(),
            gorbe_alja,
            "az átfedésben a görbe alsó két sora látszik, a szöveg nem takarja"
        );

        // A görbe képe nélkül a terület tömör háttere takarja a szöveget az átfedésben.
        proba.app.set_hisztogram_kep(slint::Image::default());
        let kepernyo = proba.rajzol();
        let ures_sav =
            imageops::crop_imm(&kepernyo, rust_doboz.0 + 13, rust_doboz.1 + 82, 213, 2).to_image();
        assert!(
            ures_sav
                .pixels()
                .all(|keppont| keppont.0 == [0xe2, 0xe2, 0xe2]),
            "a görbe képe nélkül is a doboz színe látszik az átfedésben, a szöveg nem üt át"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "az EXIF-hisztogrampróba szála pánikolt".to_owned())?
}

#[test]
fn a_nagy_hisztogram_es_a_kameraadat_eszkoznyitas_utan_is_megerkezik() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("611-hisztogram-eszkoz")?;
        let album = alap.0.join("album");
        let kep = meresi_minta();
        let foto = foto_iras(&album.join("minta.png"), &kep, ImageFormat::Png)?;
        let mut proba = Proba::uj(&album, &[foto])?;
        let _ = proba.rajzol();
        kepernyo_megnyitasa(&mut proba)?;
        proba.varj("a nyitási hisztogram megérkezik", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
        })?;
        proba
            .kezelo
            .szerkeszto
            .borrow_mut()
            .set_aktiv_eszkoz("crop");

        let (_, foto, megnyitas_sorszam) = megnyitott_foto(&proba)?;
        erkezik(
            &proba,
            Eredmeny::NagyHisztogram {
                megnyitas_sorszam,
                foto: foto.clone(),
                kep: szines_hisztogram(Rgb([20, 220, 40])),
            },
        );
        erkezik(
            &proba,
            Eredmeny::KameraAdat {
                megnyitas_sorszam,
                foto,
                bal: "NIKON D850".to_owned(),
                jobb: "1/2 s".to_owned(),
            },
        );
        assert_eq!(
            hisztogram_elso_pixel(&proba)?,
            [20, 220, 40],
            "eszköznyitás után is be kell állítani a nyitási görbét"
        );
        assert_eq!(proba.app.get_kamera_adat_bal().as_str(), "NIKON D850");
        assert_eq!(proba.app.get_kamera_adat_jobb().as_str(), "1/2 s");
        Ok(())
    })
    .join()
    .map_err(|_| "az eszköznyitási próba szála pánikolt".to_owned())?
}

#[test]
fn a_deritofeny_nullara_visszahuzva_felengedes_utan_a_szerkesztetlen_kep_gorbejet_mutatja(
) -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("672-deritofeny-nulla")?;
        let album = alap.0.join("album");
        let foto = foto_iras(&album.join("minta.png"), &meresi_minta(), ImageFormat::Png)?;
        let mut proba = Proba::uj(&album, &[foto])?;
        let _ = proba.rajzol();
        kepernyo_megnyitasa(&mut proba)?;
        proba.varj("a nyitási hisztogram megérkezik", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
        })?;
        let eredeti_gorbe = hisztogram_pixelei(&proba)?;
        assert_eq!(eredeti_gorbe, lathato_kep_gorbeje(&proba)?);

        // 1. Húzás 0.5-re, majd visszahúzás 0-ra és felengedés: a görbe visszaáll az eredetire.
        let hely = |x: f32| LogicalPosition::new(x, 350.0);
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: hely(109.0),
            });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerPressed {
                position: hely(109.0),
                button: PointerEventButton::Left,
            });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: hely(165.0),
            });
        proba.kezelo.utem(&proba.app);
        proba.varj(
            "a közbenső derítőfény-előnézet görbéje megérkezik",
            |p| hisztogram_pixelei(p).is_ok_and(|pixelek| pixelek != eredeti_gorbe),
        )?;
        assert_eq!(hisztogram_pixelei(&proba)?, lathato_kep_gorbeje(&proba)?);

        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: hely(109.0),
            });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerReleased {
                position: hely(109.0),
                button: PointerEventButton::Left,
            });
        proba.kezelo.utem(&proba.app);
        proba.varj(
            "a 0-ra visszahúzott Derítőfény görbéje visszaáll",
            |p| {
                p.kezelo.szerkeszto.borrow().render_kesz()
                    && hisztogram_pixelei(p).as_ref() == Ok(&eredeti_gorbe)
            },
        )?;
        assert!(proba.app.get_szerkeszto_allapot().deritofeny < 0.001);
        assert!(!proba.app.get_szerkeszto_allapot().visszavonhato);
        assert!(proba.kezelo.szerkeszto.borrow().lanc().is_empty());
        assert_eq!(hisztogram_pixelei(&proba)?, eredeti_gorbe);
        assert_eq!(hisztogram_pixelei(&proba)?, lathato_kep_gorbeje(&proba)?);

        // 2. Ugyanez köztes PointerMoved nélkül, közvetlenül 0-n felengedve.
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: hely(109.0),
            });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerPressed {
                position: hely(109.0),
                button: PointerEventButton::Left,
            });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: hely(165.0),
            });
        proba.kezelo.utem(&proba.app);
        proba.varj(
            "a második közbenső előnézet görbéje megérkezik",
            |p| hisztogram_pixelei(p).is_ok_and(|pixelek| pixelek != eredeti_gorbe),
        )?;
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerReleased {
                position: hely(109.0),
                button: PointerEventButton::Left,
            });
        proba.kezelo.utem(&proba.app);
        proba.varj(
            "a közvetlenül 0-n felengedett Derítőfény görbéje visszaáll",
            |p| {
                p.kezelo.szerkeszto.borrow().render_kesz()
                    && hisztogram_pixelei(p).as_ref() == Ok(&eredeti_gorbe)
            },
        )?;
        assert_eq!(hisztogram_pixelei(&proba)?, eredeti_gorbe);
        assert_eq!(hisztogram_pixelei(&proba)?, lathato_kep_gorbeje(&proba)?);

        // 3. Külön felengedés 0.5-nél (mentett fill), majd visszahúzás 0-ra.
        proba.huz(109.0, 350.0, 165.0, 350.0);
        proba.varj("a mentett derítőfény görbéje megérkezik", |p| {
            p.kezelo.szerkeszto.borrow().render_kesz()
                && hisztogram_pixelei(p).is_ok_and(|pixelek| pixelek != eredeti_gorbe)
        })?;
        proba.huz(165.0, 350.0, 109.0, 350.0);
        proba.varj("a mentett derítőfény 0-ra visszahúzva frissül", |p| {
            p.kezelo.szerkeszto.borrow().render_kesz()
                && hisztogram_pixelei(p).as_ref() == Ok(&eredeti_gorbe)
        })?;
        assert!(proba.kezelo.szerkeszto.borrow().lanc().is_empty());
        assert_eq!(hisztogram_pixelei(&proba)?, lathato_kep_gorbeje(&proba)?);

        // 4. Ha a felület közvetlenül fill-commit(0)-t kap fill-preview(0) nélkül is visszaáll.
        proba
            .app
            .invoke_szerkeszto_esemeny("fill-preview".into(), 0.5);
        proba.varj("a közvetlen fill-preview görbéje megérkezik", |p| {
            p.kezelo.szerkeszto.borrow().render_kesz()
                && hisztogram_pixelei(p).is_ok_and(|pixelek| pixelek != eredeti_gorbe)
        })?;
        proba
            .app
            .invoke_szerkeszto_esemeny("fill-commit".into(), 0.0);
        proba.varj(
            "a közvetlen fill-commit(0) visszaállítja a görbét",
            |p| {
                p.kezelo.szerkeszto.borrow().render_kesz()
                    && hisztogram_pixelei(p).as_ref() == Ok(&eredeti_gorbe)
            },
        )?;
        assert_eq!(hisztogram_pixelei(&proba)?, lathato_kep_gorbeje(&proba)?);
        Ok(())
    })
    .join()
    .map_err(|_| "a derítőfény 0-ra húzási próba szála pánikolt".to_owned())?
}
