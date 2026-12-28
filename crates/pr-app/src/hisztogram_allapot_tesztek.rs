//! A hisztogramdoboz állapotváltásainak próbái (#611): a görbe és a látható kép együttese
//! húzás közben, a nyitási görbe sorsa hibás render után, az üres EXIF felirata és az ablak
//! minimális magassága nyitott nézővel.

use super::super::{foto_iras, Proba};
use super::{
    doboz_a_keprol, erkezik, hisztogram_elso_pixel, hisztogram_pixelei, kepernyo_megnyitasa,
    lathato_kep_gorbeje, megnyitott_foto, meresi_minta, picasapy_doboz_geometria,
    picasapy_geometria, sotet_keppontok, szines_hisztogram,
};
use crate::hisztogram::Hisztogram;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::munkasok::Eredmeny;
use crate::{DiavetitesAllapot, EffektAllapot, FinomAllapot, HisztogramAllapot};
use image::{imageops, ImageFormat, Rgb, RgbImage};
use pr_thumbs::belyegkep::Pixelek;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};
use std::io::Write;

/// Megnyitja a mérőképet, és megvárja a nyitási görbét.
fn nyitott_proba(nev: &str) -> Result<(TesztMappa, Proba), String> {
    let alap = TesztMappa::uj(nev)?;
    let album = alap.0.join("album");
    let foto = foto_iras(&album.join("minta.png"), &meresi_minta(), ImageFormat::Png)?;
    let mut proba = Proba::uj(&album, &[foto])?;
    let _ = proba.rajzol();
    kepernyo_megnyitasa(&mut proba)?;
    proba.varj("a nyitási hisztogram megérkezik", |p| {
        p.app.get_hisztogram_kep().to_rgb8().is_some()
    })?;
    Ok((alap, proba))
}

fn lathato_kep_elso_pixele(proba: &Proba) -> Result<[u8; 3], String> {
    let kep = proba.app.get_nezo_kep();
    let puffer = kep.to_rgb8().ok_or("nincs látható nagy kép")?;
    let pixel = puffer.as_slice().first().ok_or("üres a látható nagy kép")?;
    Ok([pixel.r, pixel.g, pixel.b])
}

/// Egy render válasza: egyszínű kép a belőle számolt görbével, ahogy a háttérmunkás küldi.
fn render_valasz(verzio: u64, szin: [u8; 3]) -> Eredmeny {
    let kep: Pixelek = RgbImage::from_pixel(8, 6, Rgb(szin)).into();
    let hisztogram = Some(Hisztogram::szamol(&kep).kep());
    Eredmeny::SzerkesztoKep {
        id: 0,
        verzio,
        kep: Ok(kep),
        figyelmeztetes: None,
        hisztogram,
    }
}

#[test]
fn huzas_kozben_a_gorbe_a_megjeleno_kozbenso_kepe() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let (_mappa, proba) = nyitott_proba("611-hisztogram-kozbenso")?;
        // három csúszkamozdulat három renderkérést ad; a válaszok ezután érkeznek
        let [elso, masodik, harmadik] = [(); 3].map(|()| {
            proba
                .kezelo
                .szerkeszto
                .borrow_mut()
                .render_verzio_novelese()
        });
        let szinek = [[200, 10, 10], [10, 200, 10], [10, 10, 200]];

        // az első, közbenső kép megérkezik, miközben két újabb kérés már úton van
        erkezik(&proba, render_valasz(elso, szinek[0]));
        assert_eq!(
            lathato_kep_elso_pixele(&proba)?,
            szinek[0],
            "a közbenső kép megjelenik"
        );
        assert_eq!(
            hisztogram_pixelei(&proba)?,
            lathato_kep_gorbeje(&proba)?,
            "a közbenső képpel a saját görbéje jelenik meg, nem marad kint a régi"
        );
        let kozbenso_gorbe = hisztogram_pixelei(&proba)?;

        // a legfrissebb válasz megelőzi a középsőt: a kép és a görbe együtt vált
        erkezik(&proba, render_valasz(harmadik, szinek[2]));
        assert_eq!(lathato_kep_elso_pixele(&proba)?, szinek[2]);
        assert_eq!(hisztogram_pixelei(&proba)?, lathato_kep_gorbeje(&proba)?);
        let friss_gorbe = hisztogram_pixelei(&proba)?;
        assert_ne!(friss_gorbe, kozbenso_gorbe);

        // a késve érkező középső válasz se a képet, se a görbét nem írja felül
        erkezik(&proba, render_valasz(masodik, szinek[1]));
        assert_eq!(lathato_kep_elso_pixele(&proba)?, szinek[2]);
        assert_eq!(
            hisztogram_pixelei(&proba)?,
            friss_gorbe,
            "az elavult render görbéje nem kerülhet a frissebb kép mellé"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a közbenső kép próbájának szála pánikolt".to_owned())?
}

#[test]
fn a_nyitasi_gorbe_hibas_render_utan_megmarad_es_kirajzolt_szerkesztest_nem_ir_felul(
) -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let (_mappa, proba) = nyitott_proba("611-hisztogram-sorrend")?;
        let (_, foto, megnyitas_sorszam) = megnyitott_foto(&proba)?;
        let nyitasi_gorbe = |szin: [u8; 3]| Eredmeny::NagyHisztogram {
            megnyitas_sorszam,
            foto: foto.clone(),
            kep: szines_hisztogram(Rgb(szin)),
        };

        // Egy render már kérve van, de még semmi nem rajzolódott ki: a nyitási kép látszik,
        // a késve érkező nyitási görbe tehát a látható képé.
        let verzio = proba
            .kezelo
            .szerkeszto
            .borrow_mut()
            .render_verzio_novelese();
        erkezik(&proba, nyitasi_gorbe([20, 220, 40]));
        assert_eq!(
            hisztogram_elso_pixel(&proba)?,
            [20, 220, 40],
            "a függő renderkérés önmagában nem dobhatja el a nyitási görbét"
        );

        // A render hibát ad: a nyitási kép marad kint, a görbéje sem veszhet el.
        erkezik(
            &proba,
            Eredmeny::SzerkesztoKep {
                id: 0,
                verzio,
                kep: Err("a render leállt".to_owned()),
                figyelmeztetes: None,
                hisztogram: None,
            },
        );
        assert_eq!(hisztogram_elso_pixel(&proba)?, [20, 220, 40]);
        erkezik(&proba, nyitasi_gorbe([40, 60, 230]));
        assert_eq!(
            hisztogram_elso_pixel(&proba)?,
            [40, 60, 230],
            "hibás render után a nyitási görbe továbbra is megjelenik"
        );

        // Kirajzolt szerkesztett kép után a késői nyitási görbe már nem a látható képé.
        let verzio = proba
            .kezelo
            .szerkeszto
            .borrow_mut()
            .render_verzio_novelese();
        erkezik(
            &proba,
            Eredmeny::SzerkesztoKep {
                id: 0,
                verzio,
                kep: Ok(RgbImage::from_pixel(8, 6, Rgb([10, 20, 30])).into()),
                figyelmeztetes: None,
                hisztogram: Some(szines_hisztogram(Rgb([220, 20, 40]))),
            },
        );
        assert_eq!(hisztogram_elso_pixel(&proba)?, [220, 20, 40]);
        erkezik(&proba, nyitasi_gorbe([20, 220, 40]));
        assert_eq!(
            hisztogram_elso_pixel(&proba)?,
            [220, 20, 40],
            "a késői nyitási görbe nem írhatja felül a kirajzolt szerkesztés görbéjét"
        );

        // a kameraadat a görbétől függetlenül, késve is megérkezik
        erkezik(
            &proba,
            Eredmeny::KameraAdat {
                megnyitas_sorszam,
                foto: foto.clone(),
                bal: "NIKON D850".to_owned(),
                jobb: "1/2 s".to_owned(),
            },
        );
        assert_eq!(proba.app.get_kamera_adat_bal().as_str(), "NIKON D850");
        assert_eq!(proba.app.get_kamera_adat_jobb().as_str(), "1/2 s");
        Ok(())
    })
    .join()
    .map_err(|_| "a nyitási görbe próbájának szála pánikolt".to_owned())?
}

/// A kamerasáv a dobozban: (13, 82)-től 213x41 képpont (`hisztogram.slint`).
const KAMERASAV: (u32, u32, u32, u32) = (13, 82, 213, 41);

/// A kamerasáv felirata a görbe sávba lógó alsó két sora nélkül.
fn kamerasav_sotet_keppontjai(kepernyo: &RgbImage, doboz: (u32, u32, u32, u32)) -> usize {
    let (x, y, szel, mag) = KAMERASAV;
    sotet_keppontok(
        &imageops::crop_imm(kepernyo, doboz.0 + x, doboz.1 + y + 2, szel, mag - 2).to_image(),
    )
}

#[test]
fn az_ures_exif_felirata_csak_lezarult_olvasas_utan_latszik() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let (_mappa, mut proba) = nyitott_proba("611-hisztogram-ures-exif")?;
        let olvasva = |p: &Proba| p.app.global::<HisztogramAllapot>().get_kamera_olvasva();
        proba.varj("az EXIF nélküli kép kameraolvasása lezárul", |p| olvasva(p))?;
        assert!(proba.app.get_kamera_adat_bal().is_empty());

        // lezárult olvasás, adat nélkül: a felirat kint van, a PicasaPyéval egyező helyen
        let kepernyo = proba.rajzol();
        let doboz = doboz_a_keprol(&kepernyo)?;
        let latszo_felirat = kamerasav_sotet_keppontjai(&kepernyo, doboz);
        assert!(
            latszo_felirat > 40,
            "EXIF nélküli képnél a \"Nincs elérhető EXIF-adat.\" felirat látsszon: {latszo_felirat} sötét képpont"
        );
        let py_ut = picasapy_referencia_fajl("picasapy-hisztogram/picasapy-hisztogram-680.png")?;
        let py = image::open(py_ut)
            .map_err(|hiba| hiba.to_string())?
            .into_rgb8();
        let py_doboz = picasapy_doboz_geometria(680)?;
        let (x, y, szel, mag) = KAMERASAV;
        let rust_sav = imageops::crop_imm(&kepernyo, doboz.0 + x, doboz.1 + y, szel, mag).to_image();
        let py_sav = imageops::crop_imm(&py, py_doboz.0 + x, py_doboz.1 + y, szel, mag).to_image();
        let elteres = kepek_osszevetese(&rust_sav, &py_sav, 64)?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: kamera_ures_exif terulet={},{},{szel}x{mag} kuszob=64 eltero={}/{}",
            doboz.0 + x,
            doboz.1 + y,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
        assert!(
            elteres.eltero_arany() <= 0.05,
            "az üres EXIF feliratának eltérése {:.2}% (küszöb 5%)",
            elteres.eltero_arany() * 100.0
        );

        // új kép nyitásakor a doboz kiürül: amíg az olvasás tart, a felirat nem látszik
        crate::hisztogram::doboz_uritese(&proba.app);
        assert!(!olvasva(&proba));
        let betoltes_kozben = proba.rajzol();
        assert_eq!(
            kamerasav_sotet_keppontjai(&betoltes_kozben, doboz),
            0,
            "betöltés közben a hiányt jelző felirat nem látszhat"
        );

        // egy korábbi megnyitás késői válasza nem zárja le a mostani olvasást
        let (_, foto, megnyitas_sorszam) = megnyitott_foto(&proba)?;
        let kameraadat = |megnyitas_sorszam: u64, bal: &str| Eredmeny::KameraAdat {
            megnyitas_sorszam,
            foto: foto.clone(),
            bal: bal.to_owned(),
            jobb: String::new(),
        };
        erkezik(&proba, kameraadat(megnyitas_sorszam.wrapping_sub(1), "RÉGI GÉP"));
        assert!(!olvasva(&proba));
        assert!(proba.app.get_kamera_adat_bal().is_empty());

        // a mostani olvasás adat nélkül zárul: a felirat megjelenik
        erkezik(&proba, kameraadat(megnyitas_sorszam, ""));
        assert!(olvasva(&proba));
        let olvasas_utan = proba.rajzol();
        assert!(
            kamerasav_sotet_keppontjai(&olvasas_utan, doboz) > 40,
            "adat nélkül lezárult olvasás után a felirat látsszon"
        );

        // adattal zárulva a felirat helyén a kameraadat áll
        erkezik(&proba, kameraadat(megnyitas_sorszam, "NIKON D850"));
        assert_eq!(proba.app.get_kamera_adat_bal().as_str(), "NIKON D850");
        Ok(())
    })
    .join()
    .map_err(|_| "az üres EXIF próbájának szála pánikolt".to_owned())?
}

/// Lassú olvasásnál az EXIF az ablak átméretezése után is megérkezhet: ugyanannak a képnek a
/// kameraadata és nyitási görbéje ilyenkor is a dobozba kerül.
#[test]
fn az_atmeretezes_utan_erkezo_kameraadat_es_nyitasi_gorbe_megjelenik() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let olvasva = |p: &Proba| p.app.global::<HisztogramAllapot>().get_kamera_olvasva();
        let alap = TesztMappa::uj("611-atmeretezes-kozben")?;
        let album = alap.0.join("album");
        let nagy = RgbImage::from_pixel(2400, 1600, Rgb([90, 120, 150]));
        let foto = foto_iras(&album.join("nagy.png"), &nagy, ImageFormat::Png)?;
        let mut proba = Proba::uj(&album, &[foto])?;
        let _ = proba.rajzol();
        kepernyo_megnyitasa(&mut proba)?;
        proba.varj("a megnyitás háttérmunkái lezárulnak", |p| {
            olvasva(p) && p.app.get_hisztogram_kep().to_rgb8().is_some()
        })?;
        let (_, foto, megnyitas) = megnyitott_foto(&proba)?;

        proba.ablak.set_size(slint::PhysicalSize::new(1920, 1200));
        proba.varj("az átméretezés nagyobb forrást kér", |p| {
            megnyitott_foto(p).is_ok_and(|(.., sorszam)| sorszam != megnyitas)
        })?;
        crate::hisztogram::doboz_uritese(&proba.app);

        erkezik(
            &proba,
            Eredmeny::KameraAdat {
                megnyitas_sorszam: megnyitas,
                foto: foto.clone(),
                bal: "NIKON D850".to_owned(),
                jobb: String::new(),
            },
        );
        assert!(olvasva(&proba), "az olvasás az átméretezés után is lezárul");
        assert_eq!(proba.app.get_kamera_adat_bal().as_str(), "NIKON D850");

        let gorbe = |megnyitas_sorszam, szin| Eredmeny::NagyHisztogram {
            megnyitas_sorszam,
            foto: foto.clone(),
            kep: szines_hisztogram(Rgb(szin)),
        };
        erkezik(&proba, gorbe(megnyitas, [10, 20, 30]));
        assert_eq!(hisztogram_elso_pixel(&proba)?, [10, 20, 30]);

        // a kép korábbi megnyitásának késői válasza továbbra sem jelenik meg
        erkezik(&proba, gorbe(megnyitas.wrapping_sub(1), [200, 20, 30]));
        assert_eq!(hisztogram_elso_pixel(&proba)?, [10, 20, 30]);
        Ok(())
    })
    .join()
    .map_err(|_| "az átméretezés közbeni olvasás próbájának szála pánikolt".to_owned())?
}

/// A PicasaPy főablakának mért minimális magassága a megadott állapotban.
fn picasapy_ablak_minimum(allapot: &str) -> Result<f32, String> {
    let ut = picasapy_referencia_fajl("picasapy-hisztogram/ablak-minimum.txt")?;
    let meres = std::fs::read_to_string(ut).map_err(|hiba| hiba.to_string())?;
    meres
        .lines()
        .find_map(|sor| sor.strip_prefix(allapot)?.trim().parse::<f32>().ok())
        .ok_or_else(|| format!("hiányzó PicasaPy-ablakminimum: {allapot}"))
}

#[test]
fn nyitott_nezonel_az_ablak_minimalis_magassaga_a_picasapybol_mert() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let alap = TesztMappa::uj("611-hisztogram-ablakmin")?;
        let album = alap.0.join("album");
        let foto = foto_iras(&album.join("minta.png"), &meresi_minta(), ImageFormat::Png)?;
        let mut proba = Proba::uj(&album, &[foto])?;
        let _ = proba.rajzol();
        // a rácsban a néző megnyitása előtt a PicasaPy minimuma csak a menüsor (#1014)
        assert_eq!(
            proba.app.get_ablak_min_magassag(),
            picasapy_ablak_minimum("racs")?
        );

        kepernyo_megnyitasa(&mut proba)?;
        let vart = picasapy_ablak_minimum("nezo")?;
        assert_eq!(
            proba.app.get_ablak_min_magassag(),
            vart,
            "nyitott nézővel az ablak a PicasaPy mért minimumáig mehet össze"
        );

        // a megengedett legkisebb ablakban a doboz teljes egészében a fülsáv alatt áll
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, vart as u32));
        proba.varj("a legkisebb ablak kirajzolódik", |p| {
            p.rajzol().dimensions() == (1000, vart as u32)
        })?;
        let kepernyo = proba.rajzol();
        let doboz = doboz_a_keprol(&kepernyo)?;
        assert_eq!(
            (doboz.2, doboz.3),
            (238, 144),
            "a doboz mérete nem változik"
        );
        assert!(
            doboz.1 >= 29 + 35 + 35,
            "a doboz a legkisebb ablakban sem takarhatja a fülsávot: y={}",
            doboz.1
        );
        Ok(())
    })
    .join()
    .map_err(|_| "az ablakminimum próbájának szála pánikolt".to_owned())?
}

/// Egy billentyű valódi leütése a felület eseményein át.
fn billentyu(proba: &Proba, szoveg: slint::SharedString) {
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: szoveg.clone(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
}

/// A doboz üres: nincs görbe, nincs kameraadat, az olvasás sem zárult le.
fn doboz_ures(proba: &Proba) -> bool {
    proba.app.get_hisztogram_kep().to_rgb8().is_none()
        && proba.app.get_kamera_adat_bal().is_empty()
        && proba.app.get_kamera_adat_jobb().is_empty()
        && !proba.app.global::<HisztogramAllapot>().get_kamera_olvasva()
}

/// A nyitott nézőből indított diavetítésből másik képre kilépve és a néző bezárásakor a doboz
/// azonnal kiürül: az előző kép görbéje nem maradhat kint az új kép adata helyén (#673).
#[test]
fn a_diavetitesbol_kilepve_es_a_nezot_bezarva_a_doboz_kiurul() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let alap = TesztMappa::uj("673-doboz-urites")?;
        let album = alap.0.join("album");
        let elso = foto_iras(&album.join("elso.png"), &meresi_minta(), ImageFormat::Png)?;
        let masodik_kep = RgbImage::from_pixel(512, 512, Rgb([200, 30, 30]));
        let masodik = foto_iras(&album.join("masodik.png"), &masodik_kep, ImageFormat::Png)?;
        let mut proba = Proba::uj(&album, &[elso, masodik])?;
        let _ = proba.rajzol();
        kepernyo_megnyitasa(&mut proba)?;
        proba.varj(
            "az első kép görbéje és kameraolvasása megérkezik",
            |p| {
                p.app.get_hisztogram_kep().to_rgb8().is_some()
                    && p.app.global::<HisztogramAllapot>().get_kamera_olvasva()
            },
        )?;
        let elso_gorbe = hisztogram_pixelei(&proba)?;

        // diavetítés a nyitott nézőből (Ctrl+4), lapozás a második képre, kilépés Esc-cel
        let vezerlo: slint::SharedString = Key::Control.into();
        proba.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: vezerlo.clone(),
        });
        billentyu(&proba, "4".into());
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: vezerlo });
        proba.varj("a diavetítés elindul", |p| {
            p.app.global::<DiavetitesAllapot>().get_nyitva()
        })?;
        proba.jobb_nyil();
        proba.varj("a diavetítés a második képre lép", |p| {
            p.app.global::<DiavetitesAllapot>().get_aktualis_index() == 1
        })?;
        billentyu(&proba, Key::Escape.into());
        assert!(
            !proba.app.global::<DiavetitesAllapot>().get_nyitva(),
            "az Esc kilép a diavetítésből"
        );
        assert!(proba.app.get_nezo_nyitva(), "a néző nyitva marad");
        assert!(
            doboz_ures(&proba),
            "a másik képre kilépve a doboz azonnal üres, nem az előző kép görbéje látszik"
        );

        // az új kép adata megérkezik, és nem az előző kép görbéje
        proba.varj("a második kép görbéje megérkezik", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
                && p.app.global::<HisztogramAllapot>().get_kamera_olvasva()
        })?;
        assert_ne!(
            hisztogram_pixelei(&proba)?,
            elso_gorbe,
            "a dobozban a második kép görbéje áll"
        );

        // a néző bezárása (Esc) szintén kiüríti a dobozt
        billentyu(&proba, Key::Escape.into());
        assert!(!proba.app.get_nezo_nyitva(), "az Esc bezárja a nézőt");
        assert!(
            doboz_ures(&proba),
            "a néző bezárásakor a doboz kiürül, a bezárt kép görbéje nem marad kint"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a doboz ürítésének próbája pánikolt".to_owned())?
}

/// Alacsony ablakban (500 és 429 px) a Finomhangolás fül tartalma a Visszavonás sor fölött
/// vágódik: nem lóg rá a hisztogramdobozra, nem kattintható át rajta, és a PicasaPyval egyezik.
#[test]
fn alacsony_ablakban_a_finomhangolas_nem_log_a_hisztogramdobozra() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let (_mappa, mut proba) = nyitott_proba("691-alacsony-finom")?;
        proba.varj("a kameraolvasás lezárul", |p| {
            p.app.global::<HisztogramAllapot>().get_kamera_olvasva()
        })?;
        // Finomhangolás fül (2. fül a fülsávban)
        proba.kattint(72.0, 97.0);
        assert_eq!(proba.app.global::<EffektAllapot>().get_ful(), 1);
        // Kontroll: 680 px-es ablakban ugyanaz a pont valóban a pipetta gombja.
        proba.kattint(140.0, 369.0);
        assert!(
            proba.app.global::<FinomAllapot>().get_pipetta_aktiv(),
            "a (140, 369) pont a magas ablakban a pipetta"
        );
        proba.kattint(140.0, 369.0);
        assert!(!proba.app.global::<FinomAllapot>().get_pipetta_aktiv());

        for magassag in [500_u32, 429_u32] {
            proba.ablak.set_size(PhysicalSize::new(1000, magassag));
            proba.varj("az alacsony ablak kirajzolódik", |p| {
                p.rajzol().dimensions() == (1000, magassag)
            })?;
            let kepernyo = proba.rajzol();
            let doboz = doboz_a_keprol(&kepernyo)?;
            let py_doboz = picasapy_geometria("picasapy-hisztogram-alacsony", magassag)?;
            assert!(
                doboz.0.abs_diff(py_doboz.0) <= 3
                    && doboz.1.abs_diff(py_doboz.1) <= 3
                    && (doboz.2, doboz.3) == (py_doboz.2, py_doboz.3),
                "{magassag} px-en a doboz helye {doboz:?}, a PicasaPyban {py_doboz:?}"
            );

            // a Visszavonás sor alatti 5 px-es rés a doboz teteje fölött tiszta: semmi nem lóg bele
            let res = imageops::crop_imm(&kepernyo, 10, doboz.1 - 6, 260, 5).to_image();
            assert_eq!(
                sotet_keppontok(&res),
                0,
                "{magassag} px-es ablakban a Finomhangolás nem lóghat a doboz teteje fölé"
            );

            // PicasaPy-összevetés a bal panelről (a fülsáv tetejétől a doboz aljáig)
            // A fülsáv és a Visszavonás sor közötti, levágott sávban a feliratok külön is
            // megmaradnak: az egész panel aránya ezt a pár sort nem mutatná ki.
            let py_ut = picasapy_referencia_fajl(&format!(
                "picasapy-hisztogram-alacsony/picasapy-hisztogram-{magassag}-finom.png"
            ))?;
            let py_kep = image::open(py_ut)
                .map_err(|hiba| hiba.to_string())?
                .into_rgb8();
            let panel_mag = doboz.1 + doboz.3 - 75;
            let rust_panel = imageops::crop_imm(&kepernyo, 0, 75, 280, panel_mag).to_image();
            let py_panel = imageops::crop_imm(&py_kep, 0, 75, 280, panel_mag).to_image();
            let vagott_sav = |kep: &RgbImage| {
                imageops::crop_imm(kep, 0, 110, 280, py_doboz.1 - 42 - 110).to_image()
            };
            let (rust_sotet, py_sotet) = (
                sotet_keppontok(&vagott_sav(&kepernyo)),
                sotet_keppontok(&vagott_sav(&py_kep)),
            );
            assert!(
                rust_sotet * 2 >= py_sotet && rust_sotet <= py_sotet * 2,
                "{magassag} px-en a levágott sáv sötét képpontjai: {rust_sotet}, a PicasaPyban {py_sotet}"
            );
            let elteres = kepek_osszevetese(&rust_panel, &py_panel, 64)?;
            writeln!(
                std::io::stdout(),
                "FELULETHUSEG: hisztogram_alacsony_finom_{magassag} terulet=0,75,280x{panel_mag} kuszob=64 eltero={}/{}",
                elteres.eltero_pixel,
                elteres.osszes_pixel
            )
            .map_err(|hiba| hiba.to_string())?;
            assert!(
                elteres.eltero_arany() <= 0.05,
                "{magassag} px-es ablakban a Finomhangolás panel eltérése {:.2}% (küszöb 5%)",
                elteres.eltero_arany() * 100.0
            );
        }

        // 500 px-es ablakban a pipetta eredeti helye (140, 369) a hisztogramdobozra esik: nem aktiválhatja
        proba.ablak.set_size(PhysicalSize::new(1000, 500));
        proba.varj("500 px-es ablak kirajzolódik", |p| {
            p.rajzol().dimensions() == (1000, 500)
        })?;
        proba.kattint(140.0, 369.0);
        assert!(
            !proba.app.global::<FinomAllapot>().get_pipetta_aktiv(),
            "a levágott pipetta gombra nem lehet a hisztogramdobozon át kattintani"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "az alacsony Finomhangolás próbájának szála pánikolt".to_owned())?
}

/// Alacsony ablakban (500 és 429 px) a Retusálás panel a hisztogramdoboz fölött ér véget, és
/// egérgörgetéssel a Mégse gomb a doboz fölé hozható és kattintható.
#[test]
fn alacsony_ablakban_a_retusalas_gorgetheto_a_hisztogramdoboz_folott() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let (_mappa, mut proba) = nyitott_proba("691-alacsony-retouch")?;
        // A görgetősáv helye a fülsáv alatt: háttértől eltérő képpontok az x = 272..278 sávban.
        let gorgetosav = |kep: &RgbImage, also: u32| {
            imageops::crop_imm(kep, 272, 112, 6, also - 112)
                .to_image()
                .pixels()
                .filter(|keppont| keppont.0 != [226, 226, 226])
                .count()
        };
        for magassag in [500_u32, 429_u32] {
            proba.ablak.set_size(PhysicalSize::new(1000, 680));
            let _ = proba.rajzol();
            // Retusálás csempe
            proba.kattint(59.0, 280.0);
            assert_eq!(proba.app.get_szerkeszto_allapot().aktiv_eszkoz, "retouch");

            // 680 px-en kijelölt célpontnál sincs görgetősáv, mint a PicasaPyban
            let mut allapot = proba.app.get_szerkeszto_allapot();
            allapot.retouch_cel_van = true;
            proba.app.set_szerkeszto_allapot(allapot);
            let magas = proba.rajzol();
            let py_magas = image::open(picasapy_referencia_fajl(
                "picasapy-hisztogram-alacsony/picasapy-retusalas-680-celpont.png",
            )?)
            .map_err(|hiba| hiba.to_string())?
            .into_rgb8();
            assert_eq!(gorgetosav(&py_magas, 420), 0);
            assert_eq!(
                gorgetosav(&magas, 420),
                0,
                "680 px-en a Retusálás mellett nincs görgetősáv"
            );
            let mut allapot = proba.app.get_szerkeszto_allapot();
            allapot.retouch_cel_van = false;
            proba.app.set_szerkeszto_allapot(allapot);

            proba.ablak.set_size(PhysicalSize::new(1000, magassag));
            proba.varj("alacsony Retusálás ablak kirajzolódik", |p| {
                p.rajzol().dimensions() == (1000, magassag)
            })?;
            let kepernyo = proba.rajzol();
            let doboz = doboz_a_keprol(&kepernyo)?;

            // alacsony ablakban a PicasaPyhoz hasonlóan görgetősáv jelenik meg
            let py_alacsony = image::open(picasapy_referencia_fajl(&format!(
                "picasapy-hisztogram-alacsony/picasapy-retusalas-{magassag}-ures.png"
            ))?)
            .map_err(|hiba| hiba.to_string())?
            .into_rgb8();
            assert!(gorgetosav(&py_alacsony, doboz.1) > 0);
            assert!(
                gorgetosav(&kepernyo, doboz.1) > 0,
                "{magassag} px-en a Retusálás mellett görgetősáv látszik"
            );

            // a Mégse eredeti helye 500 px-en a doboz mögé esik: ott nem kattintható
            if magassag == 500 {
                proba.kattint(203.0, 385.0);
                assert_eq!(
                    proba.app.get_szerkeszto_allapot().aktiv_eszkoz,
                    "retouch",
                    "a hisztogramdobozon át nem lehet a Mégse gombra kattintani"
                );
            }

            // görgetés a legalsó gombokhoz (Mégse x=203), majd kattintás a doboz teteje fölött
            for _ in 0..3 {
                proba
                    .app
                    .window()
                    .dispatch_event(WindowEvent::PointerScrolled {
                        position: LogicalPosition::new(140.0, (doboz.1 - 20) as f32),
                        delta_x: 0.0,
                        delta_y: -300.0,
                    });
                slint::platform::update_timers_and_animations();
                proba.kezelo.utem(&proba.app);
            }
            let _ = proba.rajzol();
            let megse_y = doboz.1 as f32 - 21.0;
            proba.kattint(203.0, megse_y);
            assert_eq!(
                proba.app.get_szerkeszto_allapot().aktiv_eszkoz,
                "",
                "{magassag} px-en a görgetett Mégse gomb kilép a Retusálásból"
            );
        }
        Ok(())
    })
    .join()
    .map_err(|_| "az alacsony Retusálás próbájának szála pánikolt".to_owned())?
}
