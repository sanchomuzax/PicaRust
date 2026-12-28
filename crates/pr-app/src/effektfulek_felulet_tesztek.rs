//! A négy effektfül valódi egér- és billentyűeseményes, képpontot is néző próbái (#547).

use std::io::Write;

use slint::{Model, SharedString};

use super::*;
use crate::effekt_csempek::{erkezett, Csempekep};
use crate::{EffektAllapot, EffektCsempeAdat};

#[path = "effektfulek_diagnosztika_tesztek.rs"]
mod diagnosztika;
#[path = "effektfulek_takart_csempe_tesztek.rs"]
mod takart_csempe;
#[path = "szerkeszto_terheles_felulet_tesztek.rs"]
mod terheles;
#[path = "effektfulek_zaras_tesztek.rs"]
mod zaras;

/// A csempeképek háttérben készülnek, a lassú próbagépre hosszabb a határ.
const CSEMPE_VARAKOZAS: Duration = Duration::from_secs(180);

/// A fülgombok közepe (x=3+46*i, y=85..110).
fn ful_kozep(ful: i32) -> (f32, f32) {
    (26.0 + 46.0 * ful as f32, 97.0)
}

/// A csempe bal felső sarka az ablakban (görgetés nélkül).
fn csempe_sarok(sorszam: u32) -> (u32, u32) {
    (8 + (sorszam % 3) * 88, 120 + (sorszam / 3) * 92)
}

fn csempe_kozep(sorszam: u32) -> (f32, f32) {
    let (x, y) = csempe_sarok(sorszam);
    (x as f32 + 43.0, y as f32 + 45.0)
}

fn undo_sor_kozep(p: &Proba) -> f32 {
    p.ablak.size().height as f32 - 276.0
}

fn felulethuseg_sor(
    nev: &str,
    picasapy: &RgbImage,
    rust: &RgbImage,
    x: u32,
    y: u32,
    szel: u32,
    mag: u32,
) -> Result<(), String> {
    let py = image::imageops::crop_imm(picasapy, x, y, szel, mag).to_image();
    let pr = image::imageops::crop_imm(rust, x, y, szel, mag).to_image();
    let elteres = kepek_osszevetese(&pr, &py, 64)?;
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    if elteres.eltero_arany() >= 0.05 {
        return Err(format!(
            "{nev}: {} / {} eltérő képpont",
            elteres.eltero_pixel, elteres.osszes_pixel
        ));
    }
    Ok(())
}

/// A csempe bélyegképének közepe a kirajzolt ablakon.
fn belyeg_pont(kep: &RgbImage, sorszam: u32) -> [u8; 3] {
    let (x, y) = csempe_sarok(sorszam);
    kep.get_pixel(x + 43, y + 29).0
}

/// A jelvény belsejének egy pontja a kirajzolt ablakon.
fn jelveny_pont(kep: &RgbImage, sorszam: u32) -> [u8; 3] {
    let (x, y) = csempe_sarok(sorszam);
    kep.get_pixel(x + 75, y + 48).0
}

const JELVENY_KEK: [u8; 3] = [0x37, 0x9f, 0xfd];

fn minta() -> RgbImage {
    RgbImage::from_fn(692, 456, |x, y| {
        Rgb([
            ((x * 3 + 40) % 210 + 25) as u8,
            ((y * 2 + 60) % 180 + 30) as u8,
            ((x + y + 90) % 200 + 20) as u8,
        ])
    })
}

fn csempek(p: &Proba) -> Vec<EffektCsempeAdat> {
    p.app
        .global::<EffektAllapot>()
        .get_csempek()
        .iter()
        .collect()
}

fn mind_kesz(p: &Proba) -> bool {
    let csempek = csempek(p);
    !csempek.is_empty()
        && csempek
            .iter()
            .all(|a| a.kep.size().width > 0 && (!a.van_shift || a.shift_kep.size().width > 0))
}

fn varj_also_csempere(p: &mut Proba, ablakmagassag: u32) -> Result<(), String> {
    let csempe_teteje = ablakmagassag.saturating_sub(387);
    let hatarido = Instant::now() + Duration::from_secs(3);
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let kep = p.rajzol();
        if kep.get_pixel(11, csempe_teteje).0 == [0xcd, 0xcd, 0xcd] {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("a 25. csempe nem ért a PicasaPy szerinti alsó helyre".to_owned())
}

/// Vár a feltételre; a várakozás maga nem rajzol, hogy a háttérszálak haladjanak.
fn var_csempere(
    p: &mut Proba,
    hiba: &str,
    feltetel: impl Fn(&mut Proba) -> bool,
) -> Result<(), String> {
    let hatarido = Instant::now() + CSEMPE_VARAKOZAS;
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        if feltetel(p) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let kesz = csempek(p).iter().filter(|a| a.kep.size().width > 0).count();
    Err(format!("időtúllépés: {hiba} (kész csempekép: {kesz})"))
}

fn megnyit(p: &mut Proba) -> Result<(), String> {
    p.kezelo.nyiss_nezot(&p.app, 0);
    p.varj("nagy kép betöltés", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })
}

fn fulre(p: &mut Proba, ful: i32) -> Result<(), String> {
    let (x, y) = ful_kozep(ful);
    p.kattint(x, y);
    var_csempere(p, "a fül csempeképei", |p| mind_kesz(p))
}

fn lanc(p: &Proba) -> String {
    p.kezelo.szerkeszto.borrow().lanc().to_owned()
}

fn kattint_csempe(p: &mut Proba, sorszam: u32) {
    let (x, y) = csempe_kozep(sorszam);
    p.kattint(x, y);
}

fn shift(p: &mut Proba, lenyomva: bool) {
    let text = SharedString::from(Key::Shift);
    let esemeny = if lenyomva {
        WindowEvent::KeyPressed { text }
    } else {
        WindowEvent::KeyReleased { text }
    };
    p.app.window().dispatch_event(esemeny);
    p.kezelo.utem(&p.app);
}

/// A főhurok a buboréksúgók 600 ms-os késleltetésén túl jár: ami az egér alatt súgót kap, az
/// ezután már látszik.
fn sugo_kesleltetesen_tul(p: &mut Proba) {
    for _ in 0..18 {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A nagy kép területe (692x456, a címsor alatt) a megadott sarokból kivágva.
fn kivagas(kep: &RgbImage, x0: u32, y0: u32) -> Vec<u8> {
    image::imageops::crop_imm(kep, x0, y0 + 30, 692, 426)
        .to_image()
        .into_raw()
}

fn nagy_reszlet(kep: &RgbImage) -> Vec<u8> {
    kivagas(kep, 294, 89)
}

fn vart_reszlet(lanc: &str) -> Result<Vec<u8>, String> {
    let kep = pr_render::alkalmaz(lanc, &minta()).map_err(|h| h.to_string())?;
    Ok(kivagas(&kep, 0, 0))
}

/// Egy album a PicasaPy-referenciák mintafotójával.
fn minta_album(nev: &str) -> Result<(crate::kepernyokep::racs_tesztek::TesztMappa, Foto), String> {
    let minta = picasapy_referencia_fajl("picasapy-effektfulek/minta.jpg")?;
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let album = alap.0.join("album");
    std::fs::create_dir_all(&album).map_err(|h| h.to_string())?;
    let ut = album.join("kep.jpg");
    let meret = std::fs::copy(&minta, &ut).map_err(|h| h.to_string())?;
    let foto = Foto {
        ut,
        meret,
        mtime_ns: 1,
    };
    Ok((alap, foto))
}

fn egy_kepes_album(
    nev: &str,
) -> Result<(crate::kepernyokep::racs_tesztek::TesztMappa, Foto), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let foto = foto_iras(
        &alap.0.join("album").join("kep.png"),
        &minta(),
        ImageFormat::Png,
    )?;
    Ok((alap, foto))
}

#[test]
fn effekt_csempe_shift_visszavonas_ujra_es_ujranyitas() -> Result<(), String> {
    let (alap, foto) = egy_kepes_album("547-csempe")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let (album1, ini1, kepek1) = (album.clone(), ini.clone(), vec![foto.clone()]);
    let (vegso_lanc, vegso_kep) =
        std::thread::spawn(move || -> Result<(String, Vec<u8>), String> {
            let mut p = Proba::uj(&album1, &kepek1)?;
            megnyit(&mut p)?;
            fulre(&mut p, 2)?;
            assert_eq!(p.app.global::<EffektAllapot>().get_ful(), 2);
            assert_eq!(csempek(&p).len(), 12);

            // a kirajzolt csempék a saját effektjüket mutatják, a jelvény a szűrőkön van
            let kep = p.rajzol();
            let [r, g, b] = belyeg_pont(&kep, 1);
            assert!(r > g && g > b, "szépia csempe: {r} {g} {b}");
            let [r, g, b] = belyeg_pont(&kep, 2);
            assert!(
                r.abs_diff(g) < 4 && g.abs_diff(b) < 4,
                "fekete-fehér csempe: {r} {g} {b}"
            );
            assert_eq!(jelveny_pont(&kep, 1), JELVENY_KEK);
            assert_ne!(jelveny_pont(&kep, 0), JELVENY_KEK);
            assert_ne!(jelveny_pont(&kep, 4), JELVENY_KEK);
            let elotte = belyeg_pont(&kep, 0);

            // egy kattintás: azonnali kép, egy visszavonási lépés, ini
            kattint_csempe(&mut p, 1);
            assert_eq!(lanc(&p), "sepia=1;");
            let vart = vart_reszlet("sepia=1;")?;
            var_csempere(&mut p, "szépia a nagy képen és az ini-ben", |p| {
                nagy_reszlet(&p.rajzol()) == vart
                    && std::fs::read_to_string(&ini1).is_ok_and(|s| s.contains("filters=sepia=1;"))
            })?;
            // a csempeképek a lánc fölé épülnek
            var_csempere(&mut p, "a csempekép a szépiára épül", |p| {
                let [r, g, b] = belyeg_pont(&p.rajzol(), 0);
                [r, g, b] != elotte && r > g && g > b
            })?;

            // Shift: a felirat és a jelvény a másodlagos változaté, a kattintás is azt adja
            shift(&mut p, true);
            assert!(p.app.global::<EffektAllapot>().get_shift());
            assert_eq!(jelveny_pont(&p.rajzol(), 4), JELVENY_KEK);
            kattint_csempe(&mut p, 4);
            assert_eq!(lanc(&p), "sepia=1;grain=1;");
            shift(&mut p, false);
            assert!(!p.app.global::<EffektAllapot>().get_shift());
            assert_ne!(jelveny_pont(&p.rajzol(), 4), JELVENY_KEK);

            // az ismételt kattintás is új réteg; Visszavonás és Újra valódi kattintással
            kattint_csempe(&mut p, 1);
            assert_eq!(lanc(&p), "sepia=1;grain=1;sepia=1;");
            for magassag in [675, 680, 685] {
                p.ablak.set_size(PhysicalSize::new(1000, magassag));
                let _ = p.rajzol();
                let undo_y = undo_sor_kozep(&p);
                p.kattint(73.0, undo_y);
                assert_eq!(lanc(&p), "sepia=1;grain=1;");
                p.kattint(210.0, undo_y);
                assert_eq!(lanc(&p), "sepia=1;grain=1;sepia=1;");
            }
            // A képrészlet mérése a 1000x680-as nézőterülethez tartozik.
            p.ablak.set_size(PhysicalSize::new(1000, 680));
            let _ = p.rajzol();
            // Az Újra gomb a kattintás után letilt, az egér rajta marad. A gomb mögötti, takart
            // 12. csempe súgója régen 600 ms után rálógott a mért képterületre (#611). A mérés
            // ezért a súgó késleltetésén túl történik: nem az időzítésen múlik, hogy a kép
            // vagy egy súgó ér-e oda előbb, és a takart csempe súgója itt is megbuktatja.
            sugo_kesleltetesen_tul(&mut p);
            let teljes_lanc = "sepia=1;grain=1;sepia=1;";
            let teljes = vart_reszlet(teljes_lanc)?;
            if let Err(hiba) = var_csempere(&mut p, "a lánc kirajzolva és mentve", |p| {
                nagy_reszlet(&p.rajzol()) == teljes
                    && std::fs::read_to_string(&ini1)
                        .is_ok_and(|s| s.contains("filters=sepia=1;grain=1;sepia=1;"))
            }) {
                // a hibaüzenet megmondja, mi látszik a várt kép helyett
                let leiras = diagnosztika::nagy_kep_leirasa(&mut p, teljes_lanc);
                let ini = std::fs::read_to_string(&ini1).unwrap_or_default();
                return Err(format!("{hiba}; ini={ini:?}; {leiras}"));
            }

            // a Gyakori javítások fülre visszaváltva a régi csempék élnek
            let (x, y) = ful_kozep(0);
            p.kattint(x, y);
            assert_eq!(p.app.global::<EffektAllapot>().get_ful(), 0);
            Ok((lanc(&p), nagy_reszlet(&p.rajzol())))
        })
        .join()
        .map_err(|_| "az első ablak szála pánikolt".to_owned())??;

    let kepek2 = vec![foto];
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &kepek2)?;
        megnyit(&mut p)?;
        assert_eq!(lanc(&p), vegso_lanc);
        var_csempere(&mut p, "újranyitás után ugyanaz a kép", |p| {
            nagy_reszlet(&p.rajzol()) == vegso_kep
        })
    })
    .join()
    .map_err(|_| "a második ablak szála pánikolt".to_owned())?
}

#[test]
fn effekt_torolt_kep_csempeje_nem_marad_az_azonos_sorszamu_kovetkezo_foton() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("547-torolt")?;
    let album = alap.0.join("album");
    let piros = RgbImage::from_pixel(320, 240, Rgb([200, 40, 40]));
    let zold = RgbImage::from_pixel(320, 240, Rgb([40, 170, 70]));
    let regi = foto_iras(&album.join("a.png"), &piros, ImageFormat::Png)?;
    let uj = foto_iras(&album.join("b.png"), &zold, ImageFormat::Png)?;
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[regi.clone(), uj.clone()])?;
        megnyit(&mut p)?;
        fulre(&mut p, 2)?;
        let [r, g, _] = belyeg_pont(&p.rajzol(), 0);
        assert!(r > 150 && g < 90, "a törlendő kép csempéje piros");

        std::fs::remove_file(&regi.ut).map_err(|h| h.to_string())?;
        p.kezelo.valtozasok_erkeztek(
            &p.app,
            pr_scan::Valtozasok {
                megszunt_kepek: vec![regi.ut.clone()],
                ..pr_scan::Valtozasok::default()
            },
            vec![pr_scan::Mappa {
                ut: album.clone(),
                nev: "album".to_owned(),
                fotok: vec![uj],
            }],
        );
        // a következő fotó sorszáma (0) és üres lánca ugyanaz, mint a töröltté volt
        p.kezelo.utem(&p.app);
        assert!(
            csempek(&p).iter().all(|a| a.kep.size().width == 0),
            "a törölt kép csempéje nem maradhat"
        );
        p.varj("a következő kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        var_csempere(&mut p, "a következő kép csempéi", |p| mind_kesz(p))?;
        let [r, g, _] = belyeg_pont(&p.rajzol(), 0);
        assert!(g > 140 && r < 90, "a következő kép csempéje zöld");
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn effekt_elavult_csempekep_eldobva_lapozaskor_es_fulvaltaskor() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("547-elavult")?;
    let album = alap.0.join("album");
    let piros = RgbImage::from_pixel(320, 240, Rgb([200, 40, 40]));
    let zold = RgbImage::from_pixel(320, 240, Rgb([40, 170, 70]));
    let kepek = vec![
        foto_iras(&album.join("kep-0.png"), &piros, ImageFormat::Png)?,
        foto_iras(&album.join("kep-1.png"), &zold, ImageFormat::Png)?,
    ];
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &kepek)?;
        megnyit(&mut p)?;
        fulre(&mut p, 2)?;
        let [r, g, _] = belyeg_pont(&p.rajzol(), 0);
        assert!(r > 150 && g < 90, "az első kép csempéje piros");

        // lapozás: az előző kép csempéje azonnal eltűnik, majd az új képé jön
        p.jobb_nyil();
        let [r, g, _] = belyeg_pont(&p.rajzol(), 0);
        assert!(!(r > 150 && g < 90), "az előző kép csempéje nem maradhat");
        p.varj("lapozott kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        var_csempere(&mut p, "a második kép csempéi", |p| mind_kesz(p))?;
        let jo = p.rajzol();
        let [r, g, _] = belyeg_pont(&jo, 0);
        assert!(g > 140 && r < 90, "a második kép csempéje zöld");

        // késve érkező válasz másik képre, fotóra, fülre vagy láncra: eldobódik
        let (elso, masodik) = (kepek[0].ut.clone(), kepek[1].ut.clone());
        let kek = [0, 0, 255];
        for elavult in [
            Csempekep::proba((0, &elso), "", 2, 0, kek),
            Csempekep::proba((1, &elso), "", 2, 0, kek),
            Csempekep::proba((1, &masodik), "", 3, 0, kek),
            Csempekep::proba((1, &masodik), "sepia=1;", 2, 0, kek),
            Csempekep::proba((1, &masodik), "", 2, 0, kek).vagassal("rect64(80000000ffffffff)"),
        ] {
            erkezett(&p.app, &p.kezelo.szerkeszto.borrow(), elavult);
            assert_eq!(belyeg_pont(&p.rajzol(), 0), belyeg_pont(&jo, 0));
        }
        erkezett(
            &p.app,
            &p.kezelo.szerkeszto.borrow(),
            Csempekep::proba((1, &masodik), "", 2, 0, kek),
        );
        assert_eq!(belyeg_pont(&p.rajzol(), 0), kek);

        // fülváltás: az új fül feliratai azonnal, a saját csempéivel
        fulre(&mut p, 3)?;
        assert_eq!(csempek(&p)[7].sor1, "Színinvertálás");
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn effekt_hatodik_ful_gorgetheto_es_a_masodik_a_finomhangolas() -> Result<(), String> {
    let (alap, foto) = minta_album("547-gorgetes")?;
    let album = alap.0.join("album");
    let kepek = vec![foto];
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &kepek)?;
        megnyit(&mut p)?;
        // a Finomhangolás fül (#551) a többihez hasonlóan vált, és vissza is lehet lépni
        let (x, y) = ful_kozep(1);
        p.kattint(x, y);
        assert_eq!(p.app.global::<EffektAllapot>().get_ful(), 1);
        let (x, y) = ful_kozep(0);
        p.kattint(x, y);
        assert_eq!(p.app.global::<EffektAllapot>().get_ful(), 0);
        // a Gyakori javítások fülön a rácshely nem effekt
        kattint_csempe(&mut p, 6);
        assert_eq!(lanc(&p), "");

        fulre(&mut p, 5)?;
        assert_eq!(csempek(&p).len(), 25);
        let picasapy_alul = image::open(picasapy_referencia_fajl(
            "picasapy-effektfulek/picasapy-effektful-6-alul.png",
        )?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
        for magassag in [675, 680, 685] {
            p.ablak.set_size(PhysicalSize::new(1000, magassag));
            let _ = p.rajzol();
            p.app.window().dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(140.0, 300.0),
                delta_x: 0.0,
                delta_y: -2000.0,
            });
            varj_also_csempere(&mut p, magassag)?;
            // A PicasaPyban a 25. csempe közepe 1000x680-nál (51,338); a rövid ablak magassága
            // ugyanennyivel tolja a görgetési végpontot.
            if magassag == 680 {
                let rust = p.rajzol();
                felulethuseg_sor(
                    "effekt6-visszavonas-sor",
                    &picasapy_alul,
                    &rust,
                    7,
                    391,
                    269,
                    26,
                )?;
                felulethuseg_sor("effekt6-25-csempe", &picasapy_alul, &rust, 8, 293, 86, 90)?;
            }
            p.kattint(51.0, magassag as f32 - 342.0);
            assert_eq!(lanc(&p), "autocontrast=1;");
            p.kattint(73.0, undo_sor_kozep(&p));
            assert_eq!(lanc(&p), "");
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// A krém buboréksúgó belsejének befoglaló téglalapja: (x, y, szélesség, magasság).
/// A mintakép egyik képpontja sem lehet ilyen színű.
fn sugo_doboz(kep: &RgbImage) -> Option<(u32, u32, u32, u32)> {
    let mut doboz: Option<(u32, u32, u32, u32)> = None;
    for (x, y, p) in kep.enumerate_pixels() {
        if p.0 != [0xf4, 0xf1, 0xe5] {
            continue;
        }
        doboz = Some(match doboz {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    }
    doboz.map(|(x0, y0, x1, y1)| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

/// Az egér valódi mozgással a pontra ér és ott marad a súgó késleltetésén túl.
fn egeret_ravisz(p: &mut Proba, x: f32, y: f32) {
    for hely in [(600.0, 500.0), (x, y)] {
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(hely.0, hely.1),
        });
        for _ in 0..18 {
            slint::platform::update_timers_and_animations();
            p.kezelo.utem(&p.app);
            let _ = p.rajzol();
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// A súgó a PicasaPyban mért helyen áll: `kulso` a kerettel vett (x, y, szélesség).
fn sugo_helyen(p: &mut Proba, kulso: (u32, u32, u32), nev: &str) -> Result<(), String> {
    let (x, y, szel, mag) =
        sugo_doboz(&p.rajzol()).ok_or_else(|| format!("{nev}: nincs buboréksúgó"))?;
    let (vx, vy, vszel) = (kulso.0 + 1, kulso.1 + 1, kulso.2 - 2);
    assert!(
        x.abs_diff(vx) <= 2 && y == vy && szel.abs_diff(vszel) <= 3 && mag == 18,
        "{nev}: súgó {x},{y} {szel}x{mag}, a PicasaPy szerint {vx},{vy} {vszel}x18"
    );
    Ok(())
}

/// A súgó belsejében a betűk sötét képpontjainak befoglaló téglalapja (a mért Szépia-súgóé).
fn felirat_doboza(kep: &RgbImage) -> Option<[u32; 4]> {
    let mut doboz: Option<[u32; 4]> = None;
    for y in 97..115 {
        for x in 46..232 {
            if kep.get_pixel(x, y).0.iter().all(|&c| c < 128) {
                let [x0, y0, x1, y1] = doboz.unwrap_or([x, y, x, y]);
                doboz = Some([x0.min(x), y0.min(y), x1.max(x), y1.max(y)]);
            }
        }
    }
    doboz
}

/// A súgó a gazdacsempéjével együtt a PicasaPy képével összevetve, a felirat helye pedig
/// 1 képpontra: a betűrajz eltér (Slint és Qt), a helye viszont mérhető.
fn sugo_felulethusege(sajat: &RgbImage) -> Result<(), String> {
    let ut = picasapy_referencia_fajl("picasapy-effektfulek/picasapy-effektful-3-sugo.png")?;
    let picasapy = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let vag = |k: &RgbImage| image::imageops::crop_imm(k, 45, 96, 190, 114).to_image();
    let elteres = kepek_osszevetese(&vag(sajat), &vag(&picasapy), 64)?;
    let sor = format!(
        "FELULETHUSEG: effektful-sugo terulet=45,96,190x114 kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(
        elteres.eltero_pixel as usize * 20 <= elteres.osszes_pixel,
        "5% fölött: {sor}"
    );
    let kapott = felirat_doboza(sajat).ok_or("nincs felirat a súgóban")?;
    let vart = felirat_doboza(&picasapy).ok_or("nincs felirat a PicasaPy súgójában")?;
    assert!(
        kapott.iter().zip(vart).all(|(a, b)| a.abs_diff(b) <= 1),
        "a felirat helye {kapott:?}, a PicasaPy-ban {vart:?}"
    );
    Ok(())
}

#[test]
fn effekt_csempe_sugoja_a_csempe_folott_kozepen_jelenik_meg() -> Result<(), String> {
    let (alap, foto) = minta_album("547-sugo")?;
    let album = alap.0.join("album");
    let kepek = vec![foto];
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &kepek)?;
        megnyit(&mut p)?;
        fulre(&mut p, 2)?;

        // a helyek a PicasaPy 3. fülén, valódi hover-eseménnyel mérve
        let (x, y) = csempe_kozep(1);
        egeret_ravisz(&mut p, x, y);
        sugo_helyen(&mut p, (45, 96, 188), "Szépia")?;
        sugo_felulethusege(&p.rajzol())?;
        // a bal oszlopban a súgó az ablak szélénél megáll
        let (x, y) = csempe_kozep(0);
        egeret_ravisz(&mut p, x, y);
        sugo_helyen(&mut p, (0, 96, 147), "Élesítés")?;
        let (x, y) = csempe_kozep(3);
        egeret_ravisz(&mut p, x, y);
        sugo_helyen(&mut p, (0, 188, 280), "Melegítés")?;

        // az egér elmegy: a súgó eltűnik
        egeret_ravisz(&mut p, 600.0, 450.0);
        assert_eq!(sugo_doboz(&p.rajzol()), None);

        // a görgetett 6. fülön a súgó az elgörgetett csempét követi
        fulre(&mut p, 5)?;
        p.app.window().dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(140.0, 300.0),
            delta_x: 0.0,
            delta_y: -60.0,
        });
        for _ in 0..40 {
            slint::platform::update_timers_and_animations();
            p.kezelo.utem(&p.app);
            let _ = p.rajzol();
            std::thread::sleep(Duration::from_millis(15));
        }
        // az 5. csempe (2. sor) teteje 212 helyett 152
        let (x, y) = csempe_kozep(4);
        egeret_ravisz(&mut p, x, y - 60.0);
        let (_, y, _, _) = sugo_doboz(&p.rajzol()).ok_or("görgetve nincs buboréksúgó")?;
        assert_eq!(y, 152 - 24 + 1);

        // a 6. fül örökölt effektjeinek a PicasaPyban sincs súgója
        let (x, y) = csempe_kozep(7);
        egeret_ravisz(&mut p, x, y - 60.0);
        assert_eq!(sugo_doboz(&p.rajzol()), None);
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// Az ablak 1000x900-on: ekkora ablakban a PicasaPy panelje is a PicaRustéval egyezik.
fn rajzol_magas(p: &mut Proba) -> RgbImage {
    let szel = 1000_usize;
    let mut puffer = vec![Rgb8Pixel::default(); szel * 900];
    p.ablak.request_redraw();
    p.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szel);
    });
    RgbImage::from_fn(1000, 900, |x, y| {
        let p = puffer[(y as usize) * szel + (x as usize)];
        Rgb([p.r, p.g, p.b])
    })
}

#[test]
fn effekt_felulethuseg_a_negy_fulon() -> Result<(), String> {
    let (alap, foto) = minta_album("547-huseg")?;
    let album = alap.0.join("album");
    let kepek = vec![foto];
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &kepek)?;
        megnyit(&mut p)?;
        // innen már csak a magas ablakot rajzoló segéd hívható
        p.ablak.set_size(PhysicalSize::new(1000, 900));
        let mut eltero_fulek = Vec::new();
        for ful in 2..6 {
            fulre(&mut p, ful)?;
            // az egér elmegy a fülről, hogy ne takarjon buboréksúgó
            p.app.window().dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(600.0, 500.0),
            });
            let n = ful + 1;
            let magassag = if ful == 5 { 413 } else { 366 };
            let sajat = rajzol_magas(&mut p);
            let ut = picasapy_referencia_fajl(&format!(
                "picasapy-effektfulek/picasapy-effektful-{n}-magas.png"
            ))?;
            let picasapy = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
            let vag = |k: &RgbImage| image::imageops::crop_imm(k, 8, 120, 262, magassag).to_image();
            let elteres = kepek_osszevetese(&vag(&sajat), &vag(&picasapy), 64)?;
            let osszes = elteres.osszes_pixel;
            let sor = format!(
                "FELULETHUSEG: effektful-{n} terulet=8,120,262x{magassag} kuszob=64 eltero={}/{osszes}\n",
                elteres.eltero_pixel
            );
            std::io::stdout()
                .write_all(sor.as_bytes())
                .map_err(|h| h.to_string())?;
            if elteres.eltero_pixel as usize * 20 > osszes {
                eltero_fulek.push(sor);
            }
        }
        assert!(eltero_fulek.is_empty(), "5% fölött: {eltero_fulek:?}");
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// A fülsáv jobb vége a PicasaPy képével; a pont szűk környezetét külön is méri, mert a
/// hiányzó pont a teljes kivágásnak csak 1%-a.
fn ful_jelolese_picasapy_szerint(p: &mut Proba, nev: &str) -> Result<(), String> {
    // az első fülön nincs effektcsempe, ezért elég a kattintás
    let (x, y) = ful_kozep(0);
    p.kattint(x, y);
    p.kezelo.utem(&p.app);
    egeret_ravisz(p, 600.0, 500.0);
    let ut = picasapy_referencia_fajl(&format!("picasapy-effektfulek/picasapy-ful-{nev}.png"))?;
    let picasapy = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let kep = p.rajzol();
    for (resz, (x, y, szel, mag), hatar) in
        [("sav", (0, 0, 102, 33), 168), ("pont", (82, 4, 12, 12), 8)]
    {
        let vag = |k: &RgbImage, dx: u32, dy: u32| {
            image::imageops::crop_imm(k, dx + x, dy + y, szel, mag).to_image()
        };
        let elteres = kepek_osszevetese(&vag(&kep, 185, 81), &vag(&picasapy, 0, 0), 64)?;
        let sor = format!(
            "FELULETHUSEG: regi-effektek-ful-{nev}-{resz} terulet={},{},{szel}x{mag} kuszob=64 eltero={}/{}\n",
            185 + x,
            81 + y,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|h| h.to_string())?;
        assert!(elteres.eltero_pixel <= hatar, "{sor}");
    }
    Ok(())
}

#[test]
fn regi_effekt_zold_pontja_a_hatodik_fulon() -> Result<(), String> {
    let (alap, foto) = egy_kepes_album("1008-regi-jelzes")?;
    let album = alap.0.join("album");
    let kepek = vec![foto];
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &kepek)?;
        megnyit(&mut p)?;
        p.ablak.set_size(PhysicalSize::new(1000, 680));
        // a zöld pont közepe a hatodik fül jobb felső sarkában
        let pont = |p: &mut Proba| {
            p.kezelo.utem(&p.app);
            p.rajzol().get_pixel(273, 91).0
        };
        assert!(!p.app.global::<EffektAllapot>().get_regi_jelzes());
        assert_ne!(pont(&mut p), [0x3b, 0x8f, 0x00], "üres láncnál nincs pont");
        ful_jelolese_picasapy_szerint(&mut p, "jeloletlen")?;

        // a hatodik fül régi csempéje valódi kattintással a láncba kerül
        fulre(&mut p, 5)?;
        assert_eq!(csempek(&p).len(), 25);
        kattint_csempe(&mut p, 6);
        assert_eq!(lanc(&p), "autobacklight=1;");
        assert_eq!(pont(&mut p), [0x3b, 0x8f, 0x00], "a zöld pont látszik");
        assert!(p.app.global::<EffektAllapot>().get_regi_jelzes());
        ful_jelolese_picasapy_szerint(&mut p, "jelolt")?;

        // a mérés az első fülre váltott, a Visszavonás gomb helye fülenként más
        fulre(&mut p, 5)?;
        // visszavonás után a pont eltűnik
        let undo_y = undo_sor_kozep(&p);
        p.kattint(73.0, undo_y);
        assert_eq!(lanc(&p), "");
        assert_ne!(pont(&mut p), [0x3b, 0x8f, 0x00], "visszavonva nincs pont");
        assert!(!p.app.global::<EffektAllapot>().get_regi_jelzes());
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}
