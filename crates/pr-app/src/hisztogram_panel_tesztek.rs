//! A hisztogramdoboz és a szerkesztőpanel együttélésének, valamint a doboz ürítésének próbái
//! (#611): nyitott paraméterpanel, videó, a jobb kameraoszlop, mappaváltozás a nyitott néző alatt.

use super::super::{foto_iras, Proba};
use super::{
    doboz_a_keprol, exif_minta_foto, hisztogram_elso_pixel, hisztogram_pixelei,
    kepernyo_megnyitasa, megnyitott_foto, meresi_minta, picasapy_doboz_geometria, sotet_keppontok,
    szines_hisztogram, CIM_SAV, DOBOZ_MAGASSAG, DOBOZ_SZELESSEG,
};
use crate::felulet::nezo_felulet::feldolgoz_eredmenyt;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::munkasok::{Eredmeny, Foto};
use crate::EffektAllapot;
use image::{imageops, ImageFormat, Rgb, RgbImage};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, Model};
use std::io::Write;
use std::time::{Duration, Instant};

/// A doboz görbéje: a paraméterpanel előnézetének hisztogramja effektfüggő, külön mérjük.
const GORBE: (u32, u32, u32, u32) = (13, 25, 213, 59);
const HATTER: Rgb<u8> = Rgb([226, 226, 226]);

fn doboz_kepbol(kep: &RgbImage, hely: (u32, u32, u32, u32)) -> RgbImage {
    imageops::crop_imm(kep, hely.0, hely.1, hely.2, hely.3).to_image()
}

fn cimsav(doboz: &RgbImage) -> RgbImage {
    let (x, y, szel, mag) = CIM_SAV;
    imageops::crop_imm(doboz, x, y, szel, mag).to_image()
}

/// A címsáv a doboz két lekerekített sarka nélkül: a sarok élsimított képpontjai a doboz
/// mögötti tartalommal keverednek (a csemperács a doboz alá ér), a sáv többi része nem.
fn cimsav_sarkok_nelkul(doboz: &RgbImage) -> RgbImage {
    let cim = cimsav(doboz);
    imageops::crop_imm(&cim, 3, 0, cim.width() - 6, cim.height()).to_image()
}

fn gorbe_nelkul(doboz: &RgbImage) -> RgbImage {
    let mut kep = doboz.clone();
    let (x0, y0, szel, mag) = GORBE;
    for y in y0..y0 + mag {
        for x in x0..x0 + szel {
            kep.put_pixel(x, y, HATTER);
        }
    }
    kep
}

fn varj_hosszan(
    p: &mut Proba,
    hiba: &str,
    feltetel: impl Fn(&mut Proba) -> bool,
) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(180);
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        if feltetel(p) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!("időtúllépés: {hiba}"))
}

fn kiir(sor: &str) -> Result<(), String> {
    writeln!(std::io::stdout(), "{sor}").map_err(|hiba| hiba.to_string())
}

#[test]
fn a_nyitott_parameterpanel_a_hisztogramdoboz_alatt_marad_mint_a_picasapyban() -> Result<(), String>
{
    let minta = picasapy_referencia_fajl("picasapy-effekt-param/minta.jpg")?;
    let py = image::open(picasapy_referencia_fajl(
        "picasapy-effekt-param/vignette.png",
    )?)
    .map_err(|hiba| hiba.to_string())?
    .into_rgb8();
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("611-parampanel")?;
    let album = alap.0.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let ut = album.join("kep-0.jpg");
    std::fs::copy(&minta, &ut).map_err(|hiba| hiba.to_string())?;
    let meret = std::fs::metadata(&ut)
        .map_err(|hiba| hiba.to_string())?
        .len();
    let foto = Foto {
        ut,
        meret,
        mtime_ns: 1,
    };

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        varj_hosszan(&mut p, "a kép betöltése", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        varj_hosszan(&mut p, "a nyitási hisztogram", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
        })?;
        let nyitasi_gorbe = hisztogram_pixelei(&p)?;

        p.kattint(210.0, 97.0); // az ötödik fül
        varj_hosszan(&mut p, "az ötödik fül csempéi", |p| {
            let csempek = p.app.global::<EffektAllapot>().get_csempek();
            p.app.global::<EffektAllapot>().get_ful() == 4
                && csempek.row_count() > 2
                && csempek.iter().all(|csempe| csempe.kep.size().width > 0)
        })?;
        let elotti_kep = p.rajzol();
        let elotti_hely = doboz_a_keprol(&elotti_kep)?;
        let cim_elotte = cimsav_sarkok_nelkul(&doboz_kepbol(&elotti_kep, elotti_hely));

        p.kattint(227.0, 165.0); // Vignetta: három csúszka és egy színsor
        varj_hosszan(&mut p, "a Vignetta paraméterpanelje", |p| {
            let effekt = p.app.global::<EffektAllapot>();
            effekt.get_param_panel_nyitva() && effekt.get_param_panel_cim() == "Vignetta"
        })?;
        varj_hosszan(&mut p, "a Vignetta előnézetének hisztogramja", |p| {
            hisztogram_pixelei(p).is_ok_and(|gorbe| gorbe != nyitasi_gorbe)
        })?;
        let kep = p.rajzol();
        let rust_hely = doboz_a_keprol(&kep)?;
        let py_hely = picasapy_doboz_geometria(680)?;
        assert!(
            rust_hely.0.abs_diff(py_hely.0) <= 3
                && rust_hely.1.abs_diff(py_hely.1) <= 3
                && (rust_hely.2, rust_hely.3) == (DOBOZ_SZELESSEG, DOBOZ_MAGASSAG),
            "a hisztogramdoboz mért helye {rust_hely:?} egyezzen a PicasaPyval ({py_hely:?})"
        );
        let (rust_doboz, py_doboz) = (doboz_kepbol(&kep, rust_hely), doboz_kepbol(&py, py_hely));

        // A panel gombsora 680 px-es ablakban a doboz címére esne: a PicasaPyban a doboz takarja.
        let cim = cimsav(&rust_doboz);
        let onmagahoz = kepek_osszevetese(&cimsav_sarkok_nelkul(&rust_doboz), &cim_elotte, 8)?;
        assert_eq!(
            onmagahoz.eltero_pixel, 0,
            "a nyitott paraméterpanel nem rajzolhat a hisztogramdoboz címsávjára"
        );
        let cim_elteres = kepek_osszevetese(&cim, &cimsav(&py_doboz), 64)?;
        kiir(&format!(
            "FELULETHUSEG: parampanel_vignetta_cim terulet={},{},{}x{} kuszob=64 eltero={}/{}",
            rust_hely.0,
            rust_hely.1,
            cim.width(),
            cim.height(),
            cim_elteres.eltero_pixel,
            cim_elteres.osszes_pixel
        ))?;
        assert!(
            sotet_keppontok(&cim) * 2 >= sotet_keppontok(&cimsav(&py_doboz)),
            "a doboz címe nyitott paraméterpanelnél is látsszon"
        );
        assert!(
            cim_elteres.eltero_arany() <= 0.05,
            "a doboz címsávja nyitott paraméterpanelnél {:.2}%-ban tér el (küszöb 5%)",
            cim_elteres.eltero_arany() * 100.0
        );

        let teljes = kepek_osszevetese(&rust_doboz, &py_doboz, 64)?;
        kiir(&format!(
            "FELULETHUSEG: parampanel_vignetta_doboz terulet={},{},{DOBOZ_SZELESSEG}x{DOBOZ_MAGASSAG} kuszob=64 eltero={}/{}",
            rust_hely.0, rust_hely.1, teljes.eltero_pixel, teljes.osszes_pixel
        ))?;
        let maszkolt = (GORBE.2 * GORBE.3) as usize;
        let keret = kepek_osszevetese(&gorbe_nelkul(&rust_doboz), &gorbe_nelkul(&py_doboz), 64)?;
        kiir(&format!(
            "FELULETHUSEG: parampanel_vignetta_doboz_gorbe_nelkul terulet={},{},{DOBOZ_SZELESSEG}x{DOBOZ_MAGASSAG} kuszob=64 eltero={}/{} maszkolt_pixel={maszkolt}",
            rust_hely.0,
            rust_hely.1,
            keret.eltero_pixel,
            keret.osszes_pixel - maszkolt
        ))?;
        assert!(
            keret.eltero_pixel * 20 <= keret.osszes_pixel - maszkolt,
            "a doboz a görbe nélkül {} képpontban tér el a PicasaPytól (küszöb 5%)",
            keret.eltero_pixel
        );

        // A panel alja a színsorral, a doboz és a doboz mögül kilátszó Visszavonás sor. A görbe
        // itt is maszkolt: az előnézet hisztogramja az effekt képétől függ.
        let (sav_x, sav_y, sav_szel, sav_mag) = (0, 345, 280, 230);
        let sav_kivagas = |forras: &RgbImage, hely: (u32, u32, u32, u32)| {
            let mut sav = imageops::crop_imm(forras, sav_x, sav_y, sav_szel, sav_mag).to_image();
            let (x0, y0) = (hely.0 - sav_x + GORBE.0, hely.1 - sav_y + GORBE.1);
            for y in y0..y0 + GORBE.3 {
                for x in x0..x0 + GORBE.2 {
                    sav.put_pixel(x, y, HATTER);
                }
            }
            sav
        };
        let sav = kepek_osszevetese(&sav_kivagas(&kep, rust_hely), &sav_kivagas(&py, py_hely), 64)?;
        kiir(&format!(
            "FELULETHUSEG: parampanel_vignetta_also_sav terulet={sav_x},{sav_y},{sav_szel}x{sav_mag} kuszob=64 eltero={}/{} maszkolt_pixel={maszkolt}",
            sav.eltero_pixel,
            sav.osszes_pixel - maszkolt
        ))?;
        assert!(
            sav.eltero_pixel * 20 <= sav.osszes_pixel - maszkolt,
            "a panel alsó sávja a dobozzal {} képpontban tér el a PicasaPytól (küszöb 5%)",
            sav.eltero_pixel
        );

        // A gombsor a doboz magasságába esik: ott nem kattintható, az egérkerék viszont a doboz
        // fölé hozza (a tartalom 351, a látható rész 317 képpont magas).
        p.kattint(192.0, (rust_hely.1 + 12) as f32);
        assert!(
            p.app.global::<EffektAllapot>().get_param_panel_nyitva(),
            "a hisztogramdoboz alatt nincs kattintható Mégse gomb"
        );
        p.app
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(131.0, 130.0),
                delta_x: 0.0,
                delta_y: -400.0,
            });
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let gorgetve = p.rajzol();
        let gorgetve_hely = doboz_a_keprol(&gorgetve)?;
        assert_eq!(
            gorgetve_hely, rust_hely,
            "a panel görgetése nem mozdítja el a hisztogramdobozt"
        );
        let cim_gorgetve = kepek_osszevetese(
            &cimsav_sarkok_nelkul(&doboz_kepbol(&gorgetve, gorgetve_hely)),
            &cim_elotte,
            8,
        )?;
        assert_eq!(
            cim_gorgetve.eltero_pixel, 0,
            "a görgetett paraméterpanel sem rajzolhat a hisztogramdoboz címsávjára"
        );
        p.kattint(192.0, (gorgetve_hely.1 - 22) as f32);
        assert!(
            !p.app.global::<EffektAllapot>().get_param_panel_nyitva(),
            "görgetés után a Mégse gomb a doboz fölött elérhető"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a paraméterpanel-próba szála pánikolt".to_owned())?
}

#[test]
fn videonal_a_szerkesztopanel_rejtve_van_es_a_hisztogramdoboz_marad() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("611-video")?;
        let album = alap.0.join("album");
        let foto = foto_iras(&album.join("minta.png"), &meresi_minta(), ImageFormat::Png)?;
        let mut p = Proba::uj(&album, &[foto])?;
        let _ = p.rajzol();
        kepernyo_megnyitasa(&mut p)?;
        p.varj("a nyitási hisztogram megérkezik", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
        })?;

        // a panel területe a fülsávtól a doboz tetejéig
        let panel_resz =
            |kep: &RgbImage| imageops::crop_imm(kep, 2, 80, 268, 340).to_image();
        let nem_hatter =
            |kep: &RgbImage| kep.pixels().filter(|keppont| **keppont != HATTER).count();
        let fotonal = p.rajzol();
        assert!(
            nem_hatter(&panel_resz(&fotonal)) > 1000,
            "fotónál a szerkesztőpanel fülei és gombjai látszanak"
        );

        p.app.set_nezo_aktualis_video(true);
        let videonal = p.rajzol();
        let video_hely = doboz_a_keprol(&videonal)?;
        assert_eq!(
            video_hely,
            doboz_a_keprol(&fotonal)?,
            "videónál a hisztogramdoboz a helyén marad"
        );
        assert_eq!(
            nem_hatter(&panel_resz(&videonal)),
            0,
            "videónál a szerkesztőpanel rejtve van, a fiók háttere marad (PhotoViewerEditorPanel.qml:19)"
        );
        assert!(
            sotet_keppontok(&cimsav(&doboz_kepbol(&videonal, video_hely))) > 50,
            "videónál a hisztogramdoboz a címével a helyén marad"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a videós próba szála pánikolt".to_owned())?
}

#[test]
fn a_jobb_kameraoszlop_nem_tordel_csak_a_vegen_rovidul() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("611-jobb-oszlop")?;
        let album = alap.0.join("album");
        let foto = foto_iras(&album.join("minta.png"), &meresi_minta(), ImageFormat::Png)?;
        let mut p = Proba::uj(&album, &[foto])?;
        let _ = p.rajzol();
        kepernyo_megnyitasa(&mut p)?;
        p.varj("a nyitási hisztogram megérkezik", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
        })?;

        let (_, foto, megnyitas_sorszam) = megnyitott_foto(&p)?;
        for eredmeny in [
            Eredmeny::NagyHisztogram {
                megnyitas_sorszam,
                foto: foto.clone(),
                kep: szines_hisztogram(HATTER),
            },
            Eredmeny::KameraAdat {
                megnyitas_sorszam,
                foto,
                bal: "NIKON D850\nFókusztávolság: 35.0 mm".to_owned(),
                jobb: "30.0 s nagyon hosszú záridő\nf/2.8".to_owned(),
            },
        ] {
            let _ = feldolgoz_eredmenyt(
                &p.app,
                &p.kezelo.allapot,
                &p.kezelo.szerkeszto,
                p.kezelo.szerkeszto_munkas.as_ref(),
                eredmeny,
            );
        }
        let kep = p.rajzol();
        let doboz_hely = doboz_a_keprol(&kep)?;
        let py_hely = picasapy_doboz_geometria(680)?;
        assert!(
            doboz_hely.0.abs_diff(py_hely.0) <= 3 && doboz_hely.1.abs_diff(py_hely.1) <= 3,
            "a doboz mért helye {doboz_hely:?} egyezzen a PicasaPyval ({py_hely:?})"
        );
        // A kamerasáv a dobozban (13, 82)-nél kezdődik, a sorok 1 képponttal lejjebb, 15
        // képpontonként követik egymást: a második sor a sáv 16-29. sora.
        let masodik_sor = |x: u32, szel: u32| {
            imageops::crop_imm(
                &kep,
                doboz_hely.0 + 13 + x,
                doboz_hely.1 + 82 + 17,
                szel,
                12,
            )
            .to_image()
        };
        assert!(
            sotet_keppontok(&masodik_sor(0, 138)) > 20,
            "a hosszú jobb cella nem tördelhet: a bal oszlop második sora a helyén marad"
        );
        assert!(
            sotet_keppontok(&masodik_sor(144, 69)) > 5,
            "a jobb oszlop második sora a helyén marad"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a jobb oszlop próbájának szála pánikolt".to_owned())?
}

fn ures_a_doboz(p: &Proba) -> bool {
    p.app.get_hisztogram_kep().size().width == 0
        && p.app.get_kamera_adat_bal().is_empty()
        && p.app.get_kamera_adat_jobb().is_empty()
        && p.app.get_kamera_adat_sorok().row_count() == 0
}

#[test]
fn a_nezo_ujratoltese_es_kiuritese_a_hisztogramot_es_a_kameraadatot_is_uriti() -> Result<(), String>
{
    std::thread::spawn(|| -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("611-urites")?;
        let album = alap.0.join("album");
        let foto = exif_minta_foto(&album)?;
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        let _ = p.rajzol();
        kepernyo_megnyitasa(&mut p)?;
        p.varj("az EXIF-es hisztogram és kameraadat megérkezik", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
                && !p.app.get_kamera_adat_bal().is_empty()
        })?;

        // a fájl megváltozott a lemezen: a néző újratölt, addig az előző adat nem maradhat kint
        let modosult = Foto {
            mtime_ns: 2,
            ..foto.clone()
        };
        p.kezelo.valtozasok_erkeztek(
            &p.app,
            pr_scan::Valtozasok {
                modosult_kepek: vec![modosult.ut.clone()],
                ..pr_scan::Valtozasok::default()
            },
            vec![pr_scan::Mappa {
                ut: album.clone(),
                nev: "album".to_owned(),
                fotok: vec![modosult.clone()],
            }],
        );
        assert!(
            ures_a_doboz(&p),
            "újratöltéskor a hisztogram és a kameraadat is ürüljön"
        );
        p.varj("az újratöltött kép hisztogramja és kameraadata", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
                && !p.app.get_kamera_adat_bal().is_empty()
        })?;

        // az utolsó kép is eltűnt: a néző kiürül
        std::fs::remove_file(&modosult.ut).map_err(|hiba| hiba.to_string())?;
        p.kezelo.valtozasok_erkeztek(
            &p.app,
            pr_scan::Valtozasok {
                megszunt_kepek: vec![modosult.ut.clone()],
                ..pr_scan::Valtozasok::default()
            },
            vec![pr_scan::Mappa {
                ut: album.clone(),
                nev: "album".to_owned(),
                fotok: Vec::new(),
            }],
        );
        assert!(
            ures_a_doboz(&p),
            "a néző kiürítésekor a hisztogram és a kameraadat is ürüljön"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "az ürítés próbájának szála pánikolt".to_owned())?
}

#[test]
fn az_azonositocsere_utan_a_futo_render_kepe_es_hisztogramja_egyutt_erkezik() -> Result<(), String>
{
    std::thread::spawn(|| -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("611-azonositocsere")?;
        let album = alap.0.join("album");
        let b_foto = foto_iras(&album.join("b.png"), &meresi_minta(), ImageFormat::Png)?;
        let mut p = Proba::uj(&album, std::slice::from_ref(&b_foto))?;
        let _ = p.rajzol();
        kepernyo_megnyitasa(&mut p)?;
        p.varj("a nyitási hisztogram megérkezik", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
        })?;

        // egy render már úton van, amikor a mappafigyelő új képet tesz a nyitott elé
        let verzio = p.kezelo.szerkeszto.borrow_mut().render_verzio_novelese();
        let a_foto = foto_iras(
            &album.join("a.png"),
            &RgbImage::from_pixel(80, 60, Rgb([190, 80, 70])),
            ImageFormat::Png,
        )?;
        p.kezelo.valtozasok_erkeztek(
            &p.app,
            pr_scan::Valtozasok {
                uj_kepek: vec![a_foto.ut.clone()],
                ..pr_scan::Valtozasok::default()
            },
            vec![pr_scan::Mappa {
                ut: album.clone(),
                nev: "album".to_owned(),
                fotok: vec![a_foto, b_foto],
            }],
        );
        assert_eq!(p.kezelo.allapot.borrow().nezett, Some(1));
        assert_eq!(p.kezelo.szerkeszto.borrow().kep_id(), Some(1));

        // a render még a régi sorszámmal (0) válaszol: a kép a hisztogramjával egy üzenetben
        let szin = Rgb([30, 200, 60]);
        let _ = feldolgoz_eredmenyt(
            &p.app,
            &p.kezelo.allapot,
            &p.kezelo.szerkeszto,
            p.kezelo.szerkeszto_munkas.as_ref(),
            Eredmeny::SzerkesztoKep {
                id: 0,
                verzio,
                kep: Ok(RgbImage::from_pixel(8, 6, Rgb([10, 20, 30])).into()),
                figyelmeztetes: None,
                hisztogram: Some(szines_hisztogram(szin)),
            },
        );
        let nezo_kep = p.app.get_nezo_kep().size();
        assert_eq!(
            (nezo_kep.width, nezo_kep.height),
            (8, 6),
            "a futó render képe az azonosítócsere után is megjelenik"
        );
        assert_eq!(
            hisztogram_elso_pixel(&p)?,
            szin.0,
            "a megjelent képhez tartozó hisztogram nem dobódhat el: a kép és a görbe együtt marad"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "az azonosítócsere próbájának szála pánikolt".to_owned())?
}
