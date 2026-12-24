//! A Szöveg eszköz egérkezelése és tartós jelölője (#751): kattintás a kijelölt
//! feliratba kurzort tesz, húzás mozgat (állva és elforgatva is), a szomszéd
//! felirat kijelölhető, a méretlista a legközelebbi értéket mutatja, a
//! "Ne kérdezze meg újra" újraindítás után is megmarad.

use super::szoveg_751::{gepel, nagy_kepet_nyit, panelt_nyit};
use super::*;
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};

const HATTER: [u8; 3] = [40, 80, 120];

type Album = (
    crate::kepernyokep::racs_tesztek::TesztMappa,
    std::path::PathBuf,
    Foto,
);

fn utem(p: &mut Proba) {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
    }
}

fn blokk(tartalom: &str, x: f64, y: f64, meret: f64) -> SzovegBlokk {
    let mut blokk = SzovegBlokk::uj(tartalom.to_owned(), x, y);
    blokk.betutipus = "Open Sans".to_owned();
    blokk.meret = meret / 360.0;
    blokk
}

/// Egy képes próbamappa 720x500-as egyszínű fotóval és a megadott ini-vel.
fn album(nev: &str, ini: &str) -> Result<Album, String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let album = alap.0.join("album");
    let minta = RgbImage::from_pixel(720, 500, Rgb(HATTER));
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    std::fs::write(album.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
    Ok((alap, album, foto))
}

fn felirat_ini(blokkok: &[SzovegBlokk]) -> String {
    format!("[kep.png]\ntext={}\ntextactive=1\n", sorosit(blokkok))
}

fn szalon(proba: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<(), String> {
    std::thread::spawn(proba)
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// A megnyitott panel és a kirajzolt kép téglalapja: bal, felső, szélesség, magasság.
fn panelt_es_kepet_nyit(p: &mut Proba) -> Result<(f32, f32, f32, f32), String> {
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
fn doboz(p: &Proba, b: &SzovegBlokk, kep_mag: f32) -> (f32, f32) {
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
    );
    (rajz.doboz_szel, rajz.doboz_mag)
}

fn allapot(p: &Proba) -> (String, f32, f32, f32) {
    let a = p.app.global::<crate::SzovegAllapot>();
    (
        a.get_tartalom().to_string(),
        a.get_x(),
        a.get_y(),
        a.get_forgatas(),
    )
}

/// Bal gombbal húzás két pont között, egy köztes ponttal.
fn huzas(p: &mut Proba, honnan: (f32, f32), hova: (f32, f32)) {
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

fn kozel(kapott: f32, vart: f32, tures: f32, mi: &str) {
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

        // húzás a doboz belsejéből: a felirat vele megy, a szöveg marad
        huzas(
            &mut p,
            (eleje.0 + 60.0, eleje.1),
            (eleje.0 + 100.0, eleje.1 + 30.0),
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
        // negyedfordulatnál a befoglaló oldalai felcserélődnek
        let kozep = (
            bal + felirat.x as f32 * szel + doboz_mag / 2.0,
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

        huzas(&mut p, kozep, (kozep.0 + 30.0, kozep.1 + 20.0));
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
    let (_alap, album, foto) = album("751-meretlista", &felirat_ini(&[felirat]))?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        panelt_es_kepet_nyit(&mut p)?;
        {
            let a = p.app.global::<crate::SzovegAllapot>();
            assert_eq!(a.get_meret(), 40, "a rajz a mentett méretet követi");
            assert_eq!(a.get_meret_lista(), 36, "a lista a legközelebbi érték");
        }
        // lefelé mutató nyíl a betűtípus és a méret mező jobb szélén
        let kep = p.rajzol();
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
    // újraindulás: az induló beállítások alapján már nem kérdez
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        crate::felulet::nezo_felulet::felirat_atvetel_kihagyva_beallit(
            &crate::beallitas_tar::beolvas(&gyorstar),
        );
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
