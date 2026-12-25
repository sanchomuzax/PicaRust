//! A Szöveg eszköz egérkezelése és tartós jelölője (#751): kattintás a kijelölt
//! feliratba kurzort tesz, húzás mozgat (állva és elforgatva is), a szomszéd
//! felirat kijelölhető, a méretlista a legközelebbi értéket mutatja, a
//! "Ne kérdezze meg újra" újraindítás után is megmarad.

use super::szoveg_751::{gepel, nagy_kepet_nyit, panelt_nyit};
use super::*;
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};

const HATTER: [u8; 3] = [40, 80, 120];

pub(super) type Album = (
    crate::kepernyokep::racs_tesztek::TesztMappa,
    std::path::PathBuf,
    Foto,
);

pub(super) fn utem(p: &mut Proba) {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
    }
}

pub(super) fn blokk(tartalom: &str, x: f64, y: f64, meret: f64) -> SzovegBlokk {
    let mut blokk = SzovegBlokk::uj(tartalom.to_owned(), x, y);
    blokk.betutipus = "Open Sans".to_owned();
    blokk.meret = meret / 360.0;
    blokk
}

/// Egy képes próbamappa 720x500-as egyszínű fotóval és a megadott ini-vel.
pub(super) fn album(nev: &str, ini: &str) -> Result<Album, String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let album = alap.0.join("album");
    let minta = RgbImage::from_pixel(720, 500, Rgb(HATTER));
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    std::fs::write(album.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
    Ok((alap, album, foto))
}

pub(super) fn felirat_ini(blokkok: &[SzovegBlokk]) -> String {
    format!("[kep.png]\ntext={}\ntextactive=1\n", sorosit(blokkok))
}

pub(super) fn szalon(
    proba: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    std::thread::spawn(proba)
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// A megnyitott panel és a kirajzolt kép téglalapja: bal, felső, szélesség, magasság.
pub(super) fn panelt_es_kepet_nyit(p: &mut Proba) -> Result<(f32, f32, f32, f32), String> {
    nagy_kepet_nyit(p)?;
    panelt_nyit(p)?;
    utem(p);
    let kep = p.rajzol();
    let mut hatar: Option<(u32, u32, u32, u32)> = None;
    for (x, y, szin) in kep.enumerate_pixels() {
        if x > 280 && szin.0 == HATTER {
            let (a, b, c, d) = hatar.unwrap_or((x, y, x, y));
            hatar = Some((a.min(x), b.min(y), c.max(x), d.max(y)));
        }
    }
    let (a, b, c, d) = hatar.ok_or("nincs a kirajzolt kép a nézőben")?;
    Ok((a as f32, b as f32, (c - a + 1) as f32, (d - b + 1) as f32))
}

/// A felirat dobozának mérete képpontban, a rajzolóval mérve.
pub(super) fn doboz(p: &Proba, b: &SzovegBlokk, kep_mag: f32) -> (f32, f32) {
    let globalis = p.app.global::<crate::SzovegAllapot>();
    let rajz = globalis.invoke_szoveg_render(
        b.tartalom.clone().into(),
        b.betutipus.clone().into(),
        (b.meret as f32 * kep_mag).round().max(1.0),
        false,
        false,
        false,
        0,
        globalis.get_kitolto(),
        globalis.get_korvonal(),
        0.0,
        false,
        1.0,
        0.0,
        globalis.get_betu_verzio(),
        -1,
        -1,
    );
    (rajz.doboz_szel, rajz.doboz_mag)
}

pub(super) fn allapot(p: &Proba) -> (String, f32, f32, f32) {
    let a = p.app.global::<crate::SzovegAllapot>();
    (
        a.get_tartalom().to_string(),
        a.get_x(),
        a.get_y(),
        a.get_forgatas(),
    )
}

/// Bal gombbal húzás két pont között, egy köztes ponttal.
pub(super) fn huzas(p: &mut Proba, honnan: (f32, f32), hova: (f32, f32)) {
    let kozep = ((honnan.0 + hova.0) / 2.0, (honnan.1 + hova.1) / 2.0);
    let pont = |(x, y): (f32, f32)| LogicalPosition::new(x, y);
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: pont(honnan),
    });
    p.app.window().dispatch_event(WindowEvent::PointerPressed {
        position: pont(honnan),
        button: PointerEventButton::Left,
    });
    for hely in [kozep, hova] {
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: pont(hely),
        });
        utem(p);
    }
    p.app.window().dispatch_event(WindowEvent::PointerReleased {
        position: pont(hova),
        button: PointerEventButton::Left,
    });
    utem(p);
}

pub(super) fn kozel(kapott: f32, vart: f32, tures: f32, mi: &str) {
    assert!(
        (kapott - vart).abs() <= tures,
        "{mi}: {kapott} helyett {vart} várt"
    );
}

#[test]
fn tdd751_kijelolt_feliraton_kattintas_kurzort_tesz_huzas_mozgat() -> Result<(), String> {
    let elso = blokk("ABCDEFGHIJ", 0.2, 0.3, 36.0);
    let masik = blokk("Masik felirat", 0.2, 0.55, 36.0);
    let (_alap, album, foto) = album(
        "751-eger-allo",
        &felirat_ini(&[elso.clone(), masik.clone()]),
    )?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let (bal, felso, szel, mag) = panelt_es_kepet_nyit(&mut p)?;
        let (_, doboz_mag) = doboz(&p, &elso, mag);
        let eleje = (
            bal + elso.x as f32 * szel,
            felso + elso.y as f32 * mag + doboz_mag / 2.0,
        );
        // az ötödik betű utáni határ
        let (ot_betu, _) = doboz(&p, &blokk("ABCDE", 0.0, 0.0, 36.0), mag);
        let (_, x0, y0, _) = allapot(&p);

        // egyszerű kattintás: kurzor, mozgás nélkül
        p.kattint(eleje.0 + ot_betu, eleje.1);
        utem(&mut p);
        gepel(&mut p, "X");
        let (tartalom, x, y, _) = allapot(&p);
        assert_eq!(
            tartalom, "ABCDEXFGHIJ",
            "a kattintás helyére kerül a kurzor"
        );
        kozel(x, x0, 1e-4, "x a kattintás után");
        kozel(y, y0, 1e-4, "y a kattintás után");

        // húzás a felirat széléről (a doboz fölötti sávból): a felirat vele
        // megy, a szöveg marad
        let szele = felso + elso.y as f32 * mag - 3.0;
        huzas(
            &mut p,
            (eleje.0 + 60.0, szele),
            (eleje.0 + 100.0, szele + 30.0),
        );
        let (utana, x, y, _) = allapot(&p);
        assert_eq!(utana, tartalom, "a húzás nem ír és nem tesz új feliratot");
        kozel(x, x0 + 40.0 / szel, 0.004, "húzás x");
        kozel(y, y0 + 30.0 / mag, 0.004, "húzás y");

        // a szomszéd felirat a saját területén kijelölhető
        p.kattint(
            bal + masik.x as f32 * szel + 40.0,
            felso + masik.y as f32 * mag + doboz_mag / 2.0,
        );
        utem(&mut p);
        assert_eq!(allapot(&p).0, "Masik felirat");
        Ok(())
    })
}

#[test]
fn tdd751_elforgatott_kijelolt_feliraton_kattintas_kurzort_tesz_huzas_mozgat() -> Result<(), String>
{
    let mut felirat = blokk("ABCDEFGHIJ", 0.3, 0.2, 30.0);
    felirat.forgatas = std::f64::consts::FRAC_PI_2;
    let (_alap, album, foto) = album("751-eger-forgatott", &felirat_ini(&[felirat.clone()]))?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let (bal, felso, szel, mag) = panelt_es_kepet_nyit(&mut p)?;
        let (doboz_szel, doboz_mag) = doboz(&p, &felirat, mag);
        // a doboz a bal felső sarka körül fordul: negyedfordulattal attól balra áll (#843)
        let kozep = (
            bal + felirat.x as f32 * szel - doboz_mag / 2.0,
            felso + felirat.y as f32 * mag + doboz_szel / 2.0,
        );
        let (_, x0, y0, szog0) = allapot(&p);
        let (ot_betu, _) = doboz(&p, &blokk("ABCDE", 0.0, 0.0, 30.0), mag);

        // az álló szöveg balról jobbra haladó tengelye itt felülről lefelé tart
        p.kattint(kozep.0, kozep.1 - doboz_szel / 2.0 + ot_betu);
        utem(&mut p);
        gepel(&mut p, "X");
        let (tartalom, x, y, szog) = allapot(&p);
        assert_eq!(
            tartalom, "ABCDEXFGHIJ",
            "a kattintás helyére kerül a kurzor"
        );
        kozel(x, x0, 1e-4, "x a kattintás után");
        kozel(y, y0, 1e-4, "y a kattintás után");
        kozel(szog, szog0, 1e-4, "szög a kattintás után");

        // a forgatott doboz szélétől 3 képpontra: onnan húzható
        let szele = (kozep.0 - doboz_mag / 2.0 - 3.0, kozep.1);
        huzas(&mut p, szele, (szele.0 + 30.0, szele.1 + 20.0));
        let (utana, x, y, szog) = allapot(&p);
        assert_eq!(utana, tartalom, "a húzás nem ír és nem tesz új feliratot");
        kozel(x, x0 + 30.0 / szel, 0.004, "húzás x");
        kozel(y, y0 + 20.0 / mag, 0.004, "húzás y");
        kozel(szog, szog0, 1e-4, "a szög marad");
        Ok(())
    })
}

#[test]
fn tdd751_meretlista_a_legkozelebbi_erteket_mutatja_nyilakkal() -> Result<(), String> {
    let felirat = blokk("Nagy", 0.3, 0.3, 40.0);
    let (_alap, album, foto) = album(
        "751-meretlista",
        &felirat_ini(std::slice::from_ref(&felirat)),
    )?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let (bal, felso, szel, mag) = panelt_es_kepet_nyit(&mut p)?;
        {
            let a = p.app.global::<crate::SzovegAllapot>();
            assert_eq!(
                a.get_meret(),
                36,
                "kijelöléskor a legközelebbi listaértékkel rajzol tovább"
            );
            assert_eq!(a.get_meret_lista(), 36, "a lista a legközelebbi érték");
        }
        // a képen a felirat szélessége is a 36-os mérethez igazodik, nem a 40-hez
        let kep = p.rajzol();
        let (szel36, _) = doboz(&p, &blokk("Nagy", 0.3, 0.3, 36.0), mag);
        let (szel40, mag40) = doboz(&p, &felirat, mag);
        let (x0, y0) = (bal + 0.3 * szel, felso + 0.3 * mag);
        let (mut elso, mut utolso) = (u32::MAX, 0);
        for (x, y, szin) in kep.enumerate_pixels() {
            let (dx, dy) = (x as f32 - x0, y as f32 - y0);
            let benne = (0.0..=szel40).contains(&dx) && (0.0..=mag40).contains(&dy);
            if benne && szin.0 == [255, 255, 255] {
                (elso, utolso) = (elso.min(x), utolso.max(x));
            }
        }
        assert!(elso < utolso, "nincs fehér betű a felirat helyén");
        let mert = (utolso - elso + 1) as f32;
        assert!(
            (mert - szel36).abs() < (mert - szel40).abs(),
            "a rajz szélessége {mert}: 36-osnál {szel36}, 40-esnél {szel40}"
        );
        // lefelé mutató nyíl a betűtípus és a méret mező jobb szélén
        for (nev, x0, y0) in [("betűtípus", 255, 195), ("méret", 113, 226)] {
            let sotet = (y0..y0 + 12)
                .flat_map(|y| (x0..x0 + 11).map(move |x| (x, y)))
                .filter(|&(x, y)| kep.get_pixel(x, y).0.iter().all(|&v| v < 150))
                .count();
            assert!(sotet >= 6, "{nev}: nincs legördítő nyíl ({sotet})");
        }
        Ok(())
    })
}

#[test]
fn tdd751_ne_kerdezze_meg_ujra_ujraindulas_utan_is_megmarad() -> Result<(), String> {
    let (alap, album, foto) = album("751-ujraindulas", "[kep.png]\ncaption=Alairas\n")?;
    let gyorstar = alap.0.join("beallitas");
    let (album_elso, foto_elso, gyorstar_elso) = (album.clone(), foto.clone(), gyorstar.clone());
    // első indulás: a jelölőt bepipálva fogadjuk el a felülírást
    szalon(move || {
        let iro = crate::beallitas_tar::BeallitasIro::indit(gyorstar_elso.clone());
        let mut p = Proba::uj_iroval(&album_elso, &[foto_elso], Some(iro))?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        p.kattint(560.0, 365.0);
        gepel(&mut p, "Piszkozat");
        p.kattint(140.0, 170.0);
        assert!(p
            .app
            .global::<crate::SzovegAllapot>()
            .get_felirat_kerdes_nyitva());
        p.kattint(353.0, 343.0);
        p.kattint(518.0, 383.0);
        assert_eq!(allapot(&p).0, "Alairas");
        p.varj("a jelölő mentése", |_| {
            crate::beallitas_tar::beolvas(&gyorstar_elso)
                .felirat_atvetel_kihagyva
                .as_deref()
                == Some("true")
        })
    })?;
    // újraindulás: valódi induló beolvasó szállal tölti be a beállításokat
    szalon(move || {
        let _ = foto;
        let mut p = Proba::uj(&album, &[])?;
        let munkak = Arc::clone(&p.kezelo.munkak);
        *p.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
        p.kezelo.modell.ujraepit();
        p.kezelo.indulo = crate::felulet::felulet_indulo::InduloAllapot::default();
        crate::munkasok::indit_indulo_beolvasas_csak_gyokerrel(
            album.clone(),
            gyorstar.clone(),
            gyorstar.join("arc.log"),
            p.kezelo.eredmeny_kuldo().clone(),
            true,
        );
        p.kezelo.varj_indulora(&p.app, Duration::from_secs(20))?;
        utem(&mut p);
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        p.kattint(560.0, 365.0);
        gepel(&mut p, "Piszkozat");
        p.kattint(140.0, 170.0);
        assert!(!p
            .app
            .global::<crate::SzovegAllapot>()
            .get_felirat_kerdes_nyitva());
        assert_eq!(allapot(&p).0, "Alairas");
        Ok(())
    })
}

/// A PicasaPy kijelölésének háttere (Qt kiemelőszín).
const KIEMELES: [u8; 3] = [0, 0, 128];

fn kiemelt_kepontok(p: &mut Proba) -> usize {
    utem(p);
    p.rajzol().pixels().filter(|k| k.0 == KIEMELES).count()
}

/// A felirat eleje (bal széle, a sor közepe) és a `jel`-ek utáni x eltolás.
fn feliratpont(
    p: &Proba,
    b: &SzovegBlokk,
    (bal, felso, szel, mag): (f32, f32, f32, f32),
) -> (f32, f32) {
    let (_, doboz_mag) = doboz(p, b, mag);
    (
        bal + b.x as f32 * szel,
        felso + b.y as f32 * mag + doboz_mag / 2.0,
    )
}

fn betuk_szele(p: &Proba, jelek: &str, meret: f64, mag: f32) -> f32 {
    doboz(p, &blokk(jelek, 0.0, 0.0, meret), mag).0
}

#[test]
fn tdd751_a_felirat_belsejeben_huzva_a_szoveg_jelolodik_ki() -> Result<(), String> {
    let elso = blokk("ABCDEFGHIJ", 0.2, 0.3, 36.0);
    let (_alap, album, foto) = album(
        "751-kijeloles-huzas",
        &felirat_ini(std::slice::from_ref(&elso)),
    )?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let kep = panelt_es_kepet_nyit(&mut p)?;
        let (x, y) = feliratpont(&p, &elso, kep);
        let (_, x0, y0, _) = allapot(&p);
        assert_eq!(kiemelt_kepontok(&mut p), 0, "még nincs kijelölés");

        // balról jobbra: a lenyomás helyétől az egérig
        let ab = betuk_szele(&p, "AB", 36.0, kep.3);
        let abcdef = betuk_szele(&p, "ABCDEF", 36.0, kep.3);
        huzas(&mut p, (x + ab, y), (x + abcdef, y));
        assert!(kiemelt_kepontok(&mut p) > 200, "a kijelölés látszik");
        gepel(&mut p, "X");
        let (tartalom, xx, yy, _) = allapot(&p);
        assert_eq!(tartalom, "ABXGHIJ", "a kijelölt betűk helyére ír");
        kozel(xx, x0, 1e-4, "a belső húzás nem mozgat (x)");
        kozel(yy, y0, 1e-4, "a belső húzás nem mozgat (y)");

        // jobbról balra is, a dobozból kilépő egérrel is
        let a = betuk_szele(&p, "A", 36.0, kep.3);
        let abxgh = betuk_szele(&p, "ABXGH", 36.0, kep.3);
        huzas(&mut p, (x + abxgh, y), (x + a, y + 60.0));
        gepel(&mut p, "Y");
        assert_eq!(allapot(&p).0, "AYIJ");
        Ok(())
    })
}

#[test]
fn tdd751_elforgatott_felirat_belsejeben_huzva_is_kijelol() -> Result<(), String> {
    let mut felirat = blokk("ABCDEFGHIJ", 0.3, 0.2, 30.0);
    felirat.forgatas = std::f64::consts::FRAC_PI_2;
    let (_alap, album, foto) = album(
        "751-kijeloles-forgatott",
        &felirat_ini(std::slice::from_ref(&felirat)),
    )?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let (bal, felso, szel, mag) = panelt_es_kepet_nyit(&mut p)?;
        let (doboz_szel, doboz_mag) = doboz(&p, &felirat, mag);
        let x = bal + felirat.x as f32 * szel - doboz_mag / 2.0;
        let y = felso + felirat.y as f32 * mag;
        let (_, x0, y0, szog0) = allapot(&p);
        let ab = betuk_szele(&p, "AB", 30.0, mag);
        let abcdef = betuk_szele(&p, "ABCDEF", 30.0, mag);
        assert!(abcdef < doboz_szel, "a mért rész a feliraton belül van");

        huzas(&mut p, (x, y + ab), (x, y + abcdef));
        assert!(
            kiemelt_kepontok(&mut p) > 200,
            "a kijelölés elforgatva is látszik"
        );
        gepel(&mut p, "X");
        let (tartalom, xx, yy, szog) = allapot(&p);
        assert_eq!(tartalom, "ABXGHIJ", "a kijelölt betűk helyére ír");
        kozel(xx, x0, 1e-4, "x");
        kozel(yy, y0, 1e-4, "y");
        kozel(szog, szog0, 1e-4, "szög");
        Ok(())
    })
}

#[test]
fn tdd751_dupla_kattintas_a_szot_jeloli_ki() -> Result<(), String> {
    let elso = blokk("alma korte szilva", 0.1, 0.3, 36.0);
    let (_alap, album, foto) = album(
        "751-kijeloles-dupla",
        &felirat_ini(std::slice::from_ref(&elso)),
    )?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let kep = panelt_es_kepet_nyit(&mut p)?;
        let (x, y) = feliratpont(&p, &elso, kep);
        let elotte = betuk_szele(&p, "alma k", 36.0, kep.3);
        // két kattintás ugyanott, a dupla kattintás idején belül
        p.kattint(x + elotte, y);
        p.kattint(x + elotte, y);
        utem(&mut p);
        gepel(&mut p, "X");
        assert_eq!(allapot(&p).0, "alma X szilva");
        Ok(())
    })
}

#[test]
fn tdd751_negyven_kattintas_utan_is_a_helyere_kerul_a_kurzor() -> Result<(), String> {
    let elso = blokk("ABCDEFGHIJ", 0.2, 0.3, 36.0);
    let (_alap, album, foto) = album(
        "751-negyven-kattintas",
        &felirat_ini(std::slice::from_ref(&elso)),
    )?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let kep = panelt_es_kepet_nyit(&mut p)?;
        let (x, y) = feliratpont(&p, &elso, kep);
        // két, egymástól távoli hely: nem olvadnak dupla kattintássá, és a
        // forgatófogantyún kívül esnek. Páratlan helyek: a 2^24 fölötti
        // lebegőpontos kerekítés ezeket rontaná el.
        let egy = betuk_szele(&p, "A", 36.0, kep.3);
        let ot = betuk_szele(&p, "ABCDE", 36.0, kep.3);
        for kor in 0..40 {
            let (eltolas, vart) = if kor % 2 == 0 {
                (egy, "AXBCDEFGHIJ")
            } else {
                (ot, "ABCDEXFGHIJ")
            };
            p.kattint(x + eltolas, y);
            utem(&mut p);
            gepel(&mut p, "X");
            assert_eq!(allapot(&p).0, vart, "{}. kattintás", kor + 1);
            gepel(&mut p, &slint::SharedString::from(Key::Backspace));
            assert_eq!(allapot(&p).0, "ABCDEFGHIJ", "{}. törlés", kor + 1);
        }
        Ok(())
    })
}

#[test]
fn tdd751_kozepre_es_jobbra_igazitott_feliratban_is_a_helyere_kerul_a_kurzor() -> Result<(), String>
{
    // a rövid második sor miatt a sor saját eltolása is számít
    let mut kozep = blokk("ABCDEFGHIJ\nKLMN", 0.5, 0.15, 36.0);
    kozep.stilus_beallitasa(false, false, false, 1, false);
    let mut jobb = blokk("OPQRSTUVWX\nabcd", 0.6, 0.55, 36.0);
    jobb.stilus_beallitasa(false, false, false, 2, false);
    let (_alap, album, foto) = album(
        "751-igazitott-kurzor",
        &felirat_ini(&[kozep.clone(), jobb.clone()]),
    )?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let (bal, felso, szel, mag) = panelt_es_kepet_nyit(&mut p)?;
        for (b, arany, rovid, vart) in [
            (&kozep, 0.5, "KLMN", "ABCDEFGHIJ\nKLXMN"),
            (&jobb, 1.0, "abcd", "OPQRSTUVWX\nabXcd"),
        ] {
            let (szeles, magas) = doboz(&p, b, mag);
            let rovid_szel = betuk_szele(&p, rovid, 36.0, mag);
            // a mentett pont a doboz bal széle, a sor a dobozon belül igazodik (#843)
            let sor_bal = bal + b.x as f32 * szel + (szeles - rovid_szel) * arany;
            let elotte = betuk_szele(&p, &rovid[..2], 36.0, mag);
            let pont = (sor_bal + elotte, felso + b.y as f32 * mag + magas * 0.75);
            if !p
                .app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .ends_with(rovid)
            {
                // másik felirat: az első kattintás csak kijelöli
                p.kattint(pont.0, pont.1);
                utem(&mut p);
                std::thread::sleep(std::time::Duration::from_millis(550));
            }
            p.kattint(pont.0, pont.1);
            utem(&mut p);
            gepel(&mut p, "X");
            assert_eq!(allapot(&p).0, vart);
        }
        Ok(())
    })
}

#[test]
fn tdd751_a_meretmezo_a_legkozelebbi_listaerteket_irja_ki() -> Result<(), String> {
    let blokkok = [
        blokk("Elso", 0.2, 0.15, 40.0),
        blokk("Masodik", 0.2, 0.45, 36.0),
        blokk("Harmadik", 0.2, 0.75, 48.0),
    ];
    let (_alap, album, foto) = album("751-meretmezo", &felirat_ini(&blokkok))?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let (bal, felso, szel, mag) = panelt_es_kepet_nyit(&mut p)?;
        // a méretmező kiírt szövege (a nyíl nélkül)
        let mezo = |p: &mut Proba| {
            utem(p);
            image::imageops::crop_imm(&p.rajzol(), 16, 224, 90, 16).to_image()
        };
        let negyven = mezo(&mut p);
        let kivalaszt = |p: &mut Proba, b: &SzovegBlokk| {
            let (_, magas) = doboz(p, b, mag);
            p.kattint(
                bal + b.x as f32 * szel + 20.0,
                felso + b.y as f32 * mag + magas / 2.0,
            );
            mezo(p)
        };
        let harminchat = kivalaszt(&mut p, &blokkok[1]);
        let negyvennyolc = kivalaszt(&mut p, &blokkok[2]);
        assert!(
            harminchat != negyvennyolc,
            "a mért terület a kiírt méretet fedi"
        );
        assert!(negyven == harminchat, "a 40-es felirat 36-ot ír ki");
        Ok(())
    })
}

#[test]
fn tdd751_a_felirat_atvetele_utan_a_szoveg_vegen_all_a_kurzor() -> Result<(), String> {
    let (_alap, album, foto) = album("751-eger-atvetel", "[kep.png]\ncaption=Alairas\n")?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let (bal, felso, _, _) = panelt_es_kepet_nyit(&mut p)?;
        p.kattint(bal + 60.0, felso + 60.0);
        utem(&mut p);
        // Felirat átvétele
        p.kattint(140.0, 170.0);
        utem(&mut p);
        gepel(&mut p, "!");
        utem(&mut p);
        assert_eq!(allapot(&p).0, "Alairas!");
        Ok(())
    })
}

#[test]
fn tdd751_festek_nelkuli_feliratban_is_a_helyere_kerul_a_kurzor() -> Result<(), String> {
    let mut felirat = blokk("ABCDEFGHIJ", 0.2, 0.3, 36.0);
    felirat.stilus_beallitasa(false, false, false, 0, true);
    let (_alap, album, foto) = album("751-eger-festektelen", &felirat_ini(&[felirat.clone()]))?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let (bal, felso, szel, mag) = panelt_es_kepet_nyit(&mut p)?;
        let (_, doboz_mag) = doboz(&p, &felirat, mag);
        let (ot_betu, _) = doboz(&p, &blokk("ABCDE", 0.0, 0.0, 36.0), mag);
        p.kattint(
            bal + felirat.x as f32 * szel + ot_betu,
            felso + felirat.y as f32 * mag + doboz_mag / 2.0,
        );
        utem(&mut p);
        gepel(&mut p, "X");
        assert_eq!(allapot(&p).0, "ABCDEXFGHIJ");
        Ok(())
    })
}

#[test]
fn tdd751_megcsuszo_kattintas_is_uj_helyet_ad_es_kijelol() -> Result<(), String> {
    let elso = blokk("Elso", 0.2, 0.3, 36.0);
    let masik = blokk("Masik felirat", 0.2, 0.55, 36.0);
    let (_alap, album, foto) = album("751-eger-csuszo", &felirat_ini(&[elso, masik.clone()]))?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        let (bal, felso, szel, mag) = panelt_es_kepet_nyit(&mut p)?;
        let (_, doboz_mag) = doboz(&p, &masik, mag);
        let kezdet = (
            bal + masik.x as f32 * szel + 40.0,
            felso + masik.y as f32 * mag + doboz_mag / 2.0,
        );
        huzas(&mut p, kezdet, (kezdet.0 + 5.0, kezdet.1));
        assert_eq!(allapot(&p).0, "Masik felirat");

        let ures = (bal + 0.7 * szel, felso + 0.8 * mag);
        huzas(&mut p, ures, (ures.0 + 5.0, ures.1));
        let (_, x, y, _) = allapot(&p);
        kozel(x, 0.7 + 5.0 / szel, 0.004, "az új hely x");
        kozel(y, 0.8, 0.004, "az új hely y");
        Ok(())
    })
}
