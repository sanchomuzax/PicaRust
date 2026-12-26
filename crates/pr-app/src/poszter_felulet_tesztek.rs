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
/// megengedett eltérés 3,5%: a felirat nélküli doboz ezen már elbukik.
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
        let doboz = png_osszevetese(&ut("ures"), &ut("vart"), 64)?;
        let osszes = sajat.osszes_pixel;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{osszes}\n\
             ELLENPROBA: {nev} ures_doboz={}/{osszes}",
            sajat.eltero_pixel,
            doboz.eltero_pixel,
        )
        .map_err(hiba)?;
        if sajat.eltero_pixel * 1000 > osszes * 35 {
            self.bukasok.push(format!("{nev}: 3,5% fölött"));
        }
        if doboz.eltero_pixel * 1000 <= osszes * 35 {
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
    let parbeszed = (280, 217, 440, 206);
    o.mer(
        &rajz(&ablak),
        "poszter-parbeszed",
        parbeszed,
        "parbeszed.png",
    )?;
    for fokusz in 0..5 {
        f.set_fokusz(fokusz);
        let (nev, referencia) = (
            format!("poszter-fokusz-{fokusz}"),
            format!("fokusz-{fokusz}.png"),
        );
        o.mer(&rajz(&ablak), &nev, parbeszed, &referencia)?;
    }
    f.set_fokusz(-1);
    f.set_lista(1);
    f.set_lista_jelolt(0);
    let meret = (370, 302, 430, 184);
    o.mer(
        &rajz(&ablak),
        "poszter-lista-meret",
        meret,
        "lista-meret.png",
    )?;
    f.set_lista(2);
    let papir = (357, 335, 443, 44);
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
    let zold = kep.get_pixel(700, 402).0;
    assert!(zold[1] > 100 && zold[0] < 100 && zold[2] < 60, "{zold:?}");
    std::fs::remove_dir_all(&gyoker).map_err(hiba)
}
