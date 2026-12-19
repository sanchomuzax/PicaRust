//! A Finomhangolás csúszkáinak billentyűs kezelése valódi billentyűeseményekkel (#551, az 1. bukás
//! javítása). A PicasaPy `PicasaSlider.qml`-je a billentyűs lépést a tartomány 2%-ával végzi, a
//! húzás közbeni előnézethez hasonlóan mutatja, és a billentyű felengedésekor véglegesíti.

use slint::SharedString;

use super::*;

/// A PicasaPy `leptesAranya`: a billentyűs lépés a csúszka tartományának 2%-a.
const LEPES: f32 = 0.02;

/// Egy kattintás a csúszka bal végén: a csúszka fókuszt kap, a lánc viszont nem változik (a nulla
/// állás nem hoz létre réteget).
fn csuszkara_fokuszal(p: &mut Proba, y: f32) {
    p.kattint(csuszka_x(0.0), y);
    assert_eq!(lanc(p), "", "a nulla állásra kattintás nem ír láncot");
}

/// A nyíl lenyomása: az első valódi lenyomás, a többi automatikus ismétlés, mint a lenyomva tartott
/// billentyűnél. Felengedés nélkül: a húzás közbeni előnézettel egyező állapot.
fn nyil_le(p: &mut Proba, nyil: Key, db: usize) {
    let ablak = p.app.window();
    let szoveg = SharedString::from(nyil);
    for sorszam in 0..db {
        if sorszam == 0 {
            ablak.dispatch_event(WindowEvent::KeyPressed {
                text: szoveg.clone(),
            });
        } else {
            ablak.dispatch_event(WindowEvent::KeyPressRepeated {
                text: szoveg.clone(),
            });
        }
    }
    p.kezelo.utem(&p.app);
}

fn nyil_fel(p: &mut Proba, nyil: Key) {
    p.app.window().dispatch_event(WindowEvent::KeyReleased {
        text: SharedString::from(nyil),
    });
    p.kezelo.utem(&p.app);
}

fn kozel(van: f32, kell: f32) -> bool {
    (van - kell).abs() < 1e-4
}

#[test]
fn finomhangolas_a_fokuszalt_csuszka_nyillal_leptet_es_felengedeskor_egy_lepesben_veglegesit(
) -> Result<(), String> {
    let (alap, foto) = jpg_album("551-billentyu-lepes")?;
    let album = alap.0.join("album");
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        csuszkara_fokuszal(&mut p, FILL_Y);

        // három jobbra nyíl (az első lenyomás, kettő automatikus ismétlés): +3 lépés, csak előnézet
        nyil_le(&mut p, Key::RightArrow, 3);
        assert!(
            kozel(csuszkak(&p)[0], 3.0 * LEPES),
            "a Derítőfény 3 lépést tett: {:?}",
            csuszkak(&p)
        );
        assert_eq!(lanc(&p), "", "felengedésig a lánc nem változik");

        // a felengedés véglegesít: egy réteg, egy Visszavonás-lépés
        nyil_fel(&mut p, Key::RightArrow);
        let vart = "finetune2=1,0.060000,0.000000,0.000000,00000000,0.000000;";
        assert_eq!(lanc(&p), vart);
        assert_eq!(
            p.app.get_szerkeszto_allapot().visszavonas,
            "Visszavonás: Finomhangolás"
        );

        // egy balra nyíl egy lépést vissza, felengedéskor ugyanabba a rétegbe ír
        nyil_le(&mut p, Key::LeftArrow, 1);
        nyil_fel(&mut p, Key::LeftArrow);
        assert_eq!(
            lanc(&p),
            "finetune2=1,0.040000,0.000000,0.000000,00000000,0.000000;"
        );
        let vegso = lanc(&p);
        mentve(&mut p, &foto.ut, "kep.jpg", &vegso)?;

        // az egész billentyűs sorozat egyetlen visszavonási lépés
        p.kattint(VISSZAVONAS.0, VISSZAVONAS.1);
        assert_eq!(lanc(&p), "");
        assert_eq!(p.app.get_szerkeszto_allapot().visszavonas, "Visszavonás");
        mentve(&mut p, &foto.ut, "kep.jpg", "")
    })
}

#[test]
fn finomhangolas_a_billentyu_es_az_eger_ugyanabba_a_latogatasba_ir_a_tartomany_szeleig(
) -> Result<(), String> {
    let (alap, foto) = jpg_album("551-billentyu-eger")?;
    let album = alap.0.join("album");
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;

        // az egér a Derítőfényt húzza: látogatás nyílik
        huz_csuszkat(&mut p, FILL_Y, 0.5);
        let eger = lanc(&p);
        assert!(eger.starts_with("finetune2=1,0.5"), "{eger}");

        // az Árnyékok csúszka a tartomány 2%-ával (0,48 * 0,02) lép, és a tartomány szélén megáll
        csuszkara_fokuszal_latogatas(&mut p, ARNYEK_Y);
        nyil_le(&mut p, Key::LeftArrow, 2);
        nyil_fel(&mut p, Key::LeftArrow);
        assert!(kozel(csuszkak(&p)[2], 0.0), "balra a nulla alatt nem megy");
        nyil_le(&mut p, Key::RightArrow, 1);
        nyil_fel(&mut p, Key::RightArrow);
        assert!(
            kozel(csuszkak(&p)[2], 0.48 * LEPES),
            "az Árnyékok lépése a 0,48 tartomány 2%-a: {:?}",
            csuszkak(&p)
        );
        // a Derítőfény megmaradt, és még mindig egyetlen réteg
        assert!(kozel(csuszkak(&p)[0], 0.5), "{:?}", csuszkak(&p));
        let lanc_most = lanc(&p);
        assert_eq!(lanc_most.matches("finetune2=").count(), 1, "{lanc_most}");

        // egyetlen Visszavonás mindent visz
        p.kattint(VISSZAVONAS.0, VISSZAVONAS.1);
        assert_eq!(lanc(&p), "");
        Ok(())
    })
}

/// Kattintás a csúszka bal végére nyitott látogatás közben: az érték nullára áll, de a fókusz a
/// csúszkára kerül. A lánc ilyenkor a látogatás többi értékével marad meg.
fn csuszkara_fokuszal_latogatas(p: &mut Proba, y: f32) {
    p.kattint(csuszka_x(0.0), y);
}

#[test]
fn finomhangolas_fokusz_nelkul_a_nyil_a_kepet_lapozza_es_nem_leptet_csuszkat() -> Result<(), String>
{
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("551-billentyu-lapoz")?;
    let album = alap.0.join("album");
    let a = foto_iras(
        &album.join("a.png"),
        &RgbImage::from_pixel(80, 60, Rgb([120, 80, 60])),
        ImageFormat::Png,
    )?;
    let b = foto_iras(
        &album.join("b.png"),
        &RgbImage::from_pixel(80, 60, Rgb([60, 100, 140])),
        ImageFormat::Png,
    )?;
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, &[a.clone(), b.clone()])?;
        hangolasra(&mut p)?;
        p.jobb_nyil();
        p.varj("a lapozott kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.kezelo.allapot.borrow().nezett == Some(1)
        })?;
        assert!(csuszkak_egyeznek(&p, [0.0; 4]));
        assert_eq!(lanc(&p), "");
        Ok(())
    })
}

#[test]
fn finomhangolas_fulvaltas_utan_a_nyil_ismet_lapoz_es_nem_marad_halott_a_billentyuzet(
) -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("551-billentyu-fokusz-vissza")?;
    let album = alap.0.join("album");
    let a = foto_iras(
        &album.join("a.png"),
        &RgbImage::from_pixel(80, 60, Rgb([120, 80, 60])),
        ImageFormat::Png,
    )?;
    let b = foto_iras(
        &album.join("b.png"),
        &RgbImage::from_pixel(80, 60, Rgb([60, 100, 140])),
        ImageFormat::Png,
    )?;
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, &[a.clone(), b.clone()])?;
        hangolasra(&mut p)?;
        csuszkara_fokuszal(&mut p, FILL_Y);

        // a Finomhangolás fül elhagyása a csúszka fókuszát is elveszi: a nyíl újra lapoz
        p.kattint(FUL_GYAKORI.0, FUL_GYAKORI.1);
        p.jobb_nyil();
        p.varj("a fülváltás után a nyíl lapoz", |p| {
            p.kezelo.allapot.borrow().nezett == Some(1)
        })?;
        assert_eq!(lanc(&p), "");
        Ok(())
    })
}

#[test]
fn finomhangolas_a_nezo_bezarasa_utan_a_konyvtar_billentyuzete_elo() -> Result<(), String> {
    let (alap, foto) = jpg_album("551-billentyu-bezaras")?;
    let album = alap.0.join("album");
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        csuszkara_fokuszal(&mut p, FILL_Y);

        // vissza a könyvtárba: a fókuszált csúszka a nézővel együtt eltűnik
        p.kattint(VISSZA_A_KONYVTARHOZ.0, VISSZA_A_KONYVTARHOZ.1);
        p.varj("a néző bezárult", |p| !p.app.get_nezo_nyitva())?;

        // a könyvtári Esc törli a kijelölést, a Ctrl+A kijelöli a képet: a billentyűzet nem halt meg
        let ablak = p.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: Key::Escape.into(),
        });
        p.kezelo.utem(&p.app);
        assert!(p.kezelo.kijeloles.kijelolt().is_empty());
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Control.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: SharedString::from("a"),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: SharedString::from("a"),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: Key::Control.into(),
        });
        p.kezelo.utem(&p.app);
        assert_eq!(p.kezelo.kijeloles.kijelolt(), &[0]);
        Ok(())
    })
}
