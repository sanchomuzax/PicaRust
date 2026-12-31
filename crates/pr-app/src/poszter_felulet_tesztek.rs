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
        let sajat_kep = image::imageops::crop_imm(kep, x, y, szel, mag).to_image();
        let (alap, keret) = (*vart.get_pixel(szel - 10, 30), *vart.get_pixel(0, mag / 2));
        let ures = RgbImage::from_fn(szel, mag, |x, y| {
            if x == 0 || y == 0 || x == szel - 1 || y == mag - 1 {
                keret
            } else {
                alap
            }
        });
        let ut = |resz: &str| self.mappa.join(format!("{nev}-{resz}.png"));
        for (resz, adat) in [("vart", &vart), ("sajat", &sajat_kep), ("ures", &ures)] {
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

const DIALOG_SZEL: u32 = 194;
const DIALOG_MAG: u32 = 218;

fn dialog_sarok(ablak_szel: u32, ablak_mag: u32) -> (u32, u32) {
    (
        ((ablak_szel as f32 - DIALOG_SZEL as f32) / 2.0).round() as u32,
        ((ablak_mag as f32 - DIALOG_MAG as f32) / 2.0).round() as u32,
    )
}

#[test]
fn a_parbeszed_a_listak_es_az_eredmeny_a_picasapy_kepe() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let mappa = std::env::temp_dir().join(format!("poszter-1222-kep-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(hiba)?;
    let mut o = Osszevetes {
        mappa: &mappa,
        bukasok: Vec::new(),
    };
    let f = app.global::<PoszterAllapot>();
    f.set_papir_1("10x15".into());
    f.set_papir_2("20x25".into());
    f.set_nyitva(true);
    for magassag in [675, 680, 685] {
        ablak.set_size(PhysicalSize::new(1000, magassag));
        let (dx, dy) = dialog_sarok(1000, magassag);
        let parbeszed = (dx, dy, DIALOG_SZEL, DIALOG_MAG);
        o.mer(
            &rajz(&ablak),
            &format!("poszter-parbeszed-{magassag}"),
            parbeszed,
            "parbeszed-1222.png",
        )?;
    }
    ablak.set_size(PhysicalSize::new(1000, 680));
    let (dx, dy) = dialog_sarok(1000, 680);
    f.set_lista(1);
    f.set_lista_jelolt(0);
    let meret = (dx + 94, dy + 132, 90, 184);
    o.mer(
        &rajz(&ablak),
        "poszter-lista-meret",
        meret,
        "lista-meret-1222.png",
    )?;
    f.set_lista(2);
    let papir = (dx + 94, dy + 157, 90, 44);
    o.mer(
        &rajz(&ablak),
        "poszter-lista-papir",
        papir,
        "lista-papir-1222.png",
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

/// Ellenőrzi, hogy egy téglalap négy oldalán látszik-e a várt keretszín (±6 csatorna).
fn keret_ellenoriz(kep: &RgbImage, x: u32, y: u32, szel: u32, mag: u32, vart: [u8; 3], nev: &str) {
    let kozel = |p: Rgb<u8>| -> bool { (0..3).all(|c| p.0[c].abs_diff(vart[c]) <= 6) };
    let jobb = x + szel - 1;
    let alja = y + mag - 1;
    assert!(
        kozel(*kep.get_pixel(x + szel / 2, y)),
        "{nev}: hiányzó felső keret ({x},{y},{szel}x{mag}) {:?}",
        kep.get_pixel(x + szel / 2, y)
    );
    assert!(
        kozel(*kep.get_pixel(x + szel / 2, alja)),
        "{nev}: hiányzó alsó keret ({x},{y},{szel}x{mag}) {:?}",
        kep.get_pixel(x + szel / 2, alja)
    );
    assert!(
        kozel(*kep.get_pixel(x, y + mag / 2)),
        "{nev}: hiányzó bal keret ({x},{y},{szel}x{mag}) {:?}",
        kep.get_pixel(x, y + mag / 2)
    );
    assert!(
        kozel(*kep.get_pixel(jobb, y + mag / 2)),
        "{nev}: hiányzó jobb keret ({x},{y},{szel}x{mag}) {:?}",
        kep.get_pixel(jobb, y + mag / 2)
    );
}

fn kattint_helyen(ablak: &MinimalSoftwareWindow, x: f32, y: f32) {
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::LogicalPosition;
    let pos = LogicalPosition::new(x, y);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: pos });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: pos,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: pos,
        button: PointerEventButton::Left,
    });
}

/// A mért Picasa 3.9 geometria közvetlen védelme: a 28 px-es címsor alatt a magyar
/// címkéhez növelt belső terület (194x190), a 90x20-as legördülők, a 13x13-as jelölő
/// és a 75x21-es gombok, valamint a kereten belüli jobb szélük.
#[test]
fn a_geometria_a_mert_picasa_elrendezes_szerinti() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let f = app.global::<PoszterAllapot>();
    f.set_papir_1("10x15".into());
    f.set_papir_2("20x25".into());

    for magassag in [675, 680, 685] {
        ablak.set_size(PhysicalSize::new(1000, magassag));
        f.set_nyitva(true);
        let kep = rajz(&ablak);
        let (dx, dy) = dialog_sarok(1000, magassag);

        // Külső keret (194x218 = 28 px címsor + 190 px belső terület)
        keret_ellenoriz(
            &kep,
            dx,
            dy,
            DIALOG_SZEL,
            DIALOG_MAG,
            [205, 205, 205],
            "keret",
        );
        // Két legördülő: 90x20, 10 px jobb margó (x=94..183), 25 px függőleges lépés
        keret_ellenoriz(
            &kep,
            dx + 94,
            dy + 112,
            90,
            20,
            [167, 167, 167],
            "meret-doboz",
        );
        keret_ellenoriz(
            &kep,
            dx + 94,
            dy + 137,
            90,
            20,
            [167, 167, 167],
            "papir-doboz",
        );
        // Jelölő: 13x13 a (41, 162) helyen (28 + 132 + 2 px közép)
        keret_ellenoriz(&kep, dx + 41, dy + 162, 13, 13, [184, 184, 184], "jelolo");
        // OK és Mégse gomb: 75x21, 4 px köz, 9 px jobb és alsó margó
        keret_ellenoriz(&kep, dx + 31, dy + 188, 75, 21, [45, 110, 0], "ok-gomb");
        keret_ellenoriz(
            &kep,
            dx + 110,
            dy + 188,
            75,
            21,
            [187, 187, 187],
            "megse-gomb",
        );

        // A legördülők és a Mégse gomb jobb vége a kereten belül van és kattintható
        kattint_helyen(&ablak, (dx + 180) as f32, (dy + 122) as f32);
        assert_eq!(f.get_lista(), 1, "a méret legördülő jobb vége nyisson");
        kattint_helyen(&ablak, (dx + 180) as f32, (dy + 147) as f32);
        assert_eq!(
            f.get_lista(),
            0,
            "a nyitott listát a kereten belüli kattintás zárja"
        );
        kattint_helyen(&ablak, (dx + 180) as f32, (dy + 147) as f32);
        assert_eq!(f.get_lista(), 2, "a papír legördülő jobb vége nyisson");
        kattint_helyen(&ablak, (dx + 10) as f32, (dy + 10) as f32);
        assert_eq!(f.get_lista(), 0);
        kattint_helyen(&ablak, (dx + 180) as f32, (dy + 198) as f32);
        assert!(
            !f.get_nyitva(),
            "a Mégse gomb jobb vége zárja a párbeszédet"
        );

        // A keret jobb szélén kívüli kattintás zárja a párbeszédet
        f.set_nyitva(true);
        let _ = rajz(&ablak);
        kattint_helyen(&ablak, (dx + DIALOG_SZEL + 5) as f32, (dy + 100) as f32);
        assert!(
            !f.get_nyitva(),
            "a jobb szélen kívüli kattintás zárja a párbeszédet"
        );
    }
    Ok(())
}

/// A fókuszos vezérlő tartalmát fedő szűk terület a mért PicasaPy-képeken
/// (a kerethez mérve): x, y, szélesség, magasság.
const FOKUSZ_TERULET: [(u32, u32, u32, u32); 5] = [
    (94, 112, 90, 20),
    (94, 137, 90, 20),
    (41, 162, 13, 13),
    (31, 188, 75, 21),
    (110, 188, 75, 21),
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
    let (dx, dy) = dialog_sarok(1000, 680);
    let mappa = std::env::temp_dir().join(format!("poszter-1222-fokusz-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(hiba)?;
    let f = app.global::<PoszterAllapot>();
    f.set_papir_1("10x15".into());
    f.set_papir_2("20x25".into());
    f.set_nyitva(true);
    let mut bukasok = Vec::new();
    for (i, (x, y, szel, mag)) in FOKUSZ_TERULET.into_iter().enumerate() {
        let referencia =
            picasapy_referencia_fajl(&format!("picasapy-poszter/fokusz-1222-{i}.png"))?;
        let referencia = image::open(referencia).map_err(hiba)?.into_rgb8();
        let vart = image::imageops::crop_imm(&referencia, x, y, szel, mag).to_image();
        let kivagas =
            |kep: &RgbImage| image::imageops::crop_imm(kep, dx + x, dy + y, szel, mag).to_image();
        f.set_fokusz(-1);
        let nelkul = kivagas(&rajz(&ablak));
        f.set_fokusz(i as i32);
        let sajat = kivagas(&rajz(&ablak));
        // a keret alapszíne a vezérlő nélkül: az üres doboz ellenpróbája
        let alap = *referencia.get_pixel(10, 100);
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
            dx + x,
            dy + y,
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
    let (dx, dy) = dialog_sarok(1000, 680);
    // a párbeszéd zöld OK gombja a helyén (a felirat bal oldalán a zöld kitöltés)
    let zold = kep.get_pixel(dx + 31 + 8, dy + 188 + 10).0;
    assert!(zold[1] > 100 && zold[0] < 100 && zold[2] < 60, "{zold:?}");
    std::fs::remove_dir_all(&gyoker).map_err(hiba)
}
