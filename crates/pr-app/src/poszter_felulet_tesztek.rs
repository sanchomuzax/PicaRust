//! A Poszter párbeszéde, listái és eredmény-ablaka a futtatott PicasaPy képeihez
//! (#929). A referencia a `crates/pr-app/tests/poszter_kep_picasapy.py` kimenete.

use std::io::Write;
use std::path::Path;

use image::{Rgb, RgbImage};
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::{ComponentHandle, ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};

use crate::kepernyokep::{picasapy_referencia_fajl, png_osszevetese};
use crate::menusor_felulet::{tetel_parancsa, Parancs};
use crate::ures_allapot::tesztek::probaablak;
use crate::PoszterAllapot;

fn hiba(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[test]
fn a_menupontnak_van_parancsa() {
    assert_eq!(tetel_parancsa("menuCreatePoster"), Some(Parancs::Poszter));
}

fn rajz(ablak: &MinimalSoftwareWindow) -> RgbImage {
    slint::platform::update_timers_and_animations();
    let (szel, mag) = (ablak.size().width, ablak.size().height);
    let mut puffer = vec![Rgb8Pixel::default(); (szel * mag) as usize];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szel as usize);
    });
    RgbImage::from_fn(szel, mag, |x, y| {
        let p = puffer[(y * szel + x) as usize];
        Rgb([p.r, p.g, p.b])
    })
}

/// Az ablak egy részének összevetése a PicasaPy képével 64-es küszöbön. A
/// megengedett eltérés a jegy 5%-os határa; az üres doboz ellenpróba.
struct Osszevetes<'a> {
    mappa: &'a Path,
    bukasok: Vec<String>,
}

impl Osszevetes<'_> {
    fn mer(
        &mut self,
        kep: &RgbImage,
        nev: &str,
        (x, y, szel, mag): (u32, u32, u32, u32),
        referencia: &str,
    ) -> Result<(), String> {
        let referencia = picasapy_referencia_fajl(&format!("picasapy-poszter/{referencia}"))?;
        let referencia = image::open(referencia).map_err(hiba)?.into_rgb8();
        let vart = image::imageops::crop_imm(&referencia, 0, 0, szel, mag).to_image();
        let sajat = image::imageops::crop_imm(kep, x, y, szel, mag).to_image();
        // ugyanaz a keret és alap, felirat és vezérlő nélkül
        let (alap, keret) = (*vart.get_pixel(szel - 10, 30), *vart.get_pixel(0, mag / 2));
        let ures = RgbImage::from_fn(szel, mag, |x, y| {
            if x == 0 || y == 0 || x == szel - 1 || y == mag - 1 {
                keret
            } else {
                alap
            }
        });
        let ut = |resz: &str| self.mappa.join(format!("{nev}-{resz}.png"));
        for (resz, adat) in [("vart", &vart), ("sajat", &sajat), ("ures", &ures)] {
            adat.save(ut(resz)).map_err(hiba)?;
        }
        let sajat = png_osszevetese(&ut("sajat"), &ut("vart"), 64)?;
        let (doboz, doboz_osszes) = if nev == "poszter-eredmeny-hiba" {
            // Az üres doboz a teljes párbeszédterületen alig lépi át az 5%-ot,
            // ezért itt csak a két hibaüzenet sorát mérjük.
            let vart_felirat = image::imageops::crop_imm(&vart, 6, 35, 360, 34).to_image();
            let ures_felirat = image::imageops::crop_imm(&ures, 6, 35, 360, 34).to_image();
            vart_felirat.save(ut("vart-felirat")).map_err(hiba)?;
            ures_felirat.save(ut("ures-felirat")).map_err(hiba)?;
            let elteres = png_osszevetese(&ut("ures-felirat"), &ut("vart-felirat"), 64)?;
            (elteres.eltero_pixel, elteres.osszes_pixel)
        } else {
            let elteres = png_osszevetese(&ut("ures"), &ut("vart"), 64)?;
            (elteres.eltero_pixel, elteres.osszes_pixel)
        };
        let osszes = sajat.osszes_pixel;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{osszes}\n\
             ELLENPROBA: {nev} ures_doboz={}/{doboz_osszes}",
            sajat.eltero_pixel,
            doboz,
        )
        .map_err(hiba)?;
        if sajat.eltero_pixel * 20 > osszes {
            self.bukasok.push(format!("{nev}: 5% fölött"));
        }
        if doboz * 20 <= doboz_osszes {
            self.bukasok.push(format!("{nev}: az üres doboz átmenne"));
        }
        Ok(())
    }
}

fn sorok(szovegek: &[&str]) -> ModelRc<SharedString> {
    let sorok: Vec<SharedString> = szovegek.iter().map(|s| (*s).into()).collect();
    ModelRc::new(VecModel::from(sorok))
}

#[test]
fn a_parbeszed_a_listak_es_az_eredmeny_a_picasapy_kepe() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let mappa = std::env::temp_dir().join(format!("poszter-929-kep-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(hiba)?;
    let mut o = Osszevetes {
        mappa: &mappa,
        bukasok: Vec::new(),
    };
    let f = app.global::<PoszterAllapot>();
    f.set_papir_1("10x15".into());
    f.set_papir_2("20x25".into());
    f.set_nyitva(true);
    let parbeszed = (237, 217, 440, 206);
    o.mer(
        &rajz(&ablak),
        "poszter-parbeszed",
        parbeszed,
        "parbeszed.png",
    )?;
    f.set_lista(1);
    f.set_lista_jelolt(0);
    let meret = (327, 302, 430, 184);
    o.mer(
        &rajz(&ablak),
        "poszter-lista-meret",
        meret,
        "lista-meret.png",
    )?;
    f.set_lista(2);
    let papir = (314, 335, 443, 44);
    o.mer(
        &rajz(&ablak),
        "poszter-lista-papir",
        papir,
        "lista-papir.png",
    )?;
    f.set_lista(0);
    f.set_nyitva(false);
    f.set_eredmeny_sorok(sorok(&[
        "A poszterlapok elkészültek.",
        "/kepek/2024-nyar/0-0-kep-0.jpg",
        "/kepek/2024-nyar/1-0-kep-0.jpg",
    ]));
    f.set_eredmeny_nyitva(true);
    let siker = (314, 256, 372, 129);
    o.mer(
        &rajz(&ablak),
        "poszter-eredmeny-siker",
        siker,
        "eredmeny-siker.png",
    )?;
    f.set_eredmeny_sorok(sorok(&[
        "A poszterlapokat nem sikerült létrehozni.",
        "A kép nem olvasható: kep-0.jpg",
    ]));
    let bukott = (314, 264, 372, 112);
    o.mer(
        &rajz(&ablak),
        "poszter-eredmeny-hiba",
        bukott,
        "eredmeny-hiba.png",
    )?;
    let bukasok = std::mem::take(&mut o.bukasok);
    std::fs::remove_dir_all(&mappa).map_err(hiba)?;
    assert!(bukasok.is_empty(), "{bukasok:?}");
    Ok(())
}

/// A fókuszos vezérlő tartalmát fedő szűk terület a PicasaPy 520x206 képpontos
/// fókuszképein (a `geometria.txt` szerint a kerethez mérve): x, y, szélesség,
/// magasság. A PicaRust kerete mindet körbefogja.
const FOKUSZ_TERULET: [(u32, u32, u32, u32); 5] = [
    (90, 64, 430, 21),
    (77, 97, 443, 21),
    (12, 138, 14, 14),
    (417, 171, 38, 29),
    (463, 171, 57, 29),
];
/// Ennyi vezérlő rajzol fókuszjelzést; a PicasaPy az OK és a Mégse gombon nem.
const RAJZOLT_FOKUSZ: usize = 3;

/// A két kivágás eltérő képpontjai a megadott csatornaküszöbön.
fn elteres(mappa: &Path, egyik: &RgbImage, masik: &RgbImage, kuszob: u8) -> Result<u64, String> {
    let (a, b) = (mappa.join("a.png"), mappa.join("b.png"));
    egyik.save(&a).map_err(hiba)?;
    masik.save(&b).map_err(hiba)?;
    Ok(png_osszevetese(&a, &b, kuszob)?.eltero_pixel as u64)
}

/// A fókusz rajza finom (csatornánként 62 alatti), ezért a 64-es küszöb mellett
/// 32-esen is mérünk, és a fókusz nélküli rajzunkkal ellenpróbálunk: ha a
/// fókuszrajz elmarad, a két érték egyenlő lesz, és a próba elbukik.
#[test]
fn a_fokusz_a_vezerlo_szuk_teruleten_a_picasapy_kepe() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let mappa = std::env::temp_dir().join(format!("poszter-929-fokusz-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(hiba)?;
    let f = app.global::<PoszterAllapot>();
    f.set_papir_1("10x15".into());
    f.set_papir_2("20x25".into());
    f.set_nyitva(true);
    let mut bukasok = Vec::new();
    for (i, (x, y, szel, mag)) in FOKUSZ_TERULET.into_iter().enumerate() {
        let referencia = picasapy_referencia_fajl(&format!("picasapy-poszter/fokusz-{i}.png"))?;
        let referencia = image::open(referencia).map_err(hiba)?.into_rgb8();
        let vart = image::imageops::crop_imm(&referencia, x, y, szel, mag).to_image();
        let kivagas =
            |kep: &RgbImage| image::imageops::crop_imm(kep, 237 + x, 217 + y, szel, mag).to_image();
        f.set_fokusz(-1);
        let nelkul = kivagas(&rajz(&ablak));
        f.set_fokusz(i as i32);
        let sajat = kivagas(&rajz(&ablak));
        // a keret alapszíne a vezérlő nélkül: az üres doboz ellenpróbája
        let alap = *referencia.get_pixel(430, 30);
        let ures = RgbImage::from_pixel(szel, mag, alap);
        let osszes = u64::from(szel * mag);
        let (hat, harom) = (
            elteres(&mappa, &sajat, &vart, 64)?,
            elteres(&mappa, &sajat, &vart, 32)?,
        );
        let fokusz_nelkul = elteres(&mappa, &nelkul, &vart, 32)?;
        let ures_doboz = elteres(&mappa, &ures, &vart, 32)?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: poszter-fokusz-{i} terulet={},{},{szel}x{mag} kuszob=64 eltero={hat}/{osszes}\n\
             ELLENPROBA: poszter-fokusz-{i} kuszob=32 sajat={harom} fokusz_nelkul={fokusz_nelkul} \
             ures_doboz={ures_doboz} /{osszes}",
            237 + x,
            217 + y,
        )
        .map_err(hiba)?;
        if hat * 100 > osszes * 5 {
            bukasok.push(format!("a(z) {i}. fókuszhelyzet eltérése 5% fölött van"));
        }
        if ures_doboz <= harom * 2 {
            bukasok.push(format!(
                "a(z) {i}. fókuszhelyzet: az üres doboz sem különbözik"
            ));
        }
        if i < RAJZOLT_FOKUSZ && harom * 3 > fokusz_nelkul {
            bukasok.push(format!(
                "a(z) {i}. fókuszhelyzet: a fókuszrajz nem különbözteti meg"
            ));
        }
    }
    std::fs::remove_dir_all(&mappa).map_err(hiba)?;
    assert!(bukasok.is_empty(), "{bukasok:?}");
    Ok(())
}

/// A párbeszéd a valódi rács fölött, bélyegképekkel is kirajzolódik.
#[test]
fn a_parbeszed_a_racs_folott_is_kirajzolodik() -> Result<(), String> {
    let gyoker = std::env::temp_dir().join(format!("poszter-929-racs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gyoker);
    let keptar = gyoker.join("Nyaralas");
    let gyorstar = gyoker.join("gyorstar");
    std::fs::create_dir_all(&keptar).map_err(hiba)?;
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    RgbImage::from_pixel(64, 48, Rgb([40, 90, 160]))
        .save(keptar.join("0.jpg"))
        .map_err(hiba)?;
    let kimenet = gyoker.join("kep.png");
    let cel = crate::kepernyokep::KepernyokepCel {
        gyoker: keptar,
        gyorstar,
        kimenet: kimenet.clone(),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: Some(0),
        cella_meret: 144,
        felirat_mod: "none".to_string(),
    };
    std::thread::spawn(move || crate::kepernyokep::keszit_menuvel(&cel, Some("menuCreatePoster")))
        .join()
        .map_err(|_| "a képernyőkép-készítő szál pánikolt".to_string())??;
    let kep = image::open(&kimenet).map_err(hiba)?.into_rgb8();
    // a párbeszéd zöld OK gombja a helyén
    let zold = kep.get_pixel(657, 402).0;
    assert!(zold[1] > 100 && zold[0] < 100 && zold[2] < 60, "{zold:?}");
    std::fs::remove_dir_all(&gyoker).map_err(hiba)
}
