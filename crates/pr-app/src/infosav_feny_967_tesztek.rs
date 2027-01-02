//! Az infósáv fénycsíkjának próbái: a háttérmunkát követi, és a képe a PicasaPy-éval egyezik (#967).

use std::io::Write;
use std::time::{Duration, Instant};

use super::*;

/// A kirajzolt ablak egy sora az infósávon (1000x680, a sáv y = 575..589).
fn infosav_sor(proba: &Proba) -> Vec<slint::Rgb8Pixel> {
    // üres felirattal a sorban csak a fény sáv látszik (#967)
    proba.app.set_allapot("".into());
    slint::platform::update_timers_and_animations();
    proba.ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    puffer[576 * 1000..577 * 1000].to_vec()
}

#[test]
fn az_infosav_feny_savja_a_hattermunkat_koveti() -> Result<(), String> {
    use crate::felulet::allapotsor::hattermunka::feny_szele;
    let mut proba = Proba::uj(680)?;
    let munka = |proba: &Proba| proba.app.global::<KeptalcaAllapot>().get_hatter_munka();
    // munkás nélkül a kért bélyegképek megérkezését itt zárjuk le (#967)
    belyegkepek_megjottek(&mut proba)?;
    while proba.kezelo.munkak.hossz() > 0 {
        let _ = proba.kezelo.munkak.kivesz();
    }
    lep(&mut proba);
    assert!(!munka(&proba), "tétlenül is fut a fény sáv");
    assert_eq!(
        feny_szele(&infosav_sor(&proba)),
        None,
        "tétlenül fény látszik"
    );
    proba.app.global::<crate::PoszterAllapot>().set_keszul(true);
    lep(&mut proba);
    std::thread::sleep(Duration::from_millis(350));
    lep(&mut proba);
    assert!(munka(&proba), "háttérmunka közben nincs fény sáv");
    // a sáv szélessége a PicasaPy mértéke (200), idővel jobbra mozdul (#967)
    let mut mintak: Vec<(usize, usize)> = Vec::new();
    let mut utolso: Option<(usize, usize)> = None;
    // egymás utáni minták közepe jobbra lép, a körbefordulás ugrása nem számít (#967)
    let elmozdult = |mintak: &[(usize, usize)]| {
        let kozep = |&(bal, jobb): &(usize, usize)| (bal + jobb) as i64;
        mintak
            .windows(2)
            .filter(|par| (40..=700).contains(&(kozep(&par[1]) - kozep(&par[0]))))
            .count()
            >= 2
    };
    for _ in 0..40 {
        lep(&mut proba);
        if let Some((bal, jobb)) = feny_szele(&infosav_sor(&proba)) {
            utolso = Some((bal, jobb));
            if (110..=170).contains(&(jobb - bal + 1)) {
                mintak.push((bal, jobb));
            }
        }
        if elmozdult(&mintak) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!mintak.is_empty(), "nincs fény sáv, utolsó: {utolso:?}");
    assert!(
        elmozdult(&mintak),
        "nem lépett jobbra egymás után: {mintak:?}"
    );
    proba
        .app
        .global::<crate::PoszterAllapot>()
        .set_keszul(false);
    // állapotra várunk: a sáv legalább 500 ezredmásodpercig látszik, utána eltűnik (#967)
    for _ in 0..40 {
        lep(&mut proba);
        if !munka(&proba) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!munka(&proba), "a munka vége után is fut a fény sáv");
    assert_eq!(
        feny_szele(&infosav_sor(&proba)),
        None,
        "a munka vége után fény látszik"
    );
    Ok(())
}

/// Az infósáv fény sávja rögzített helyzetben a PicasaPy képéhez mérve; a
/// referenciát az `infosav_feny_picasapy_967.py` készíti (#967).
#[test]
fn az_infosav_feny_savjanak_kepe_a_picasapyval_egyezik() -> Result<(), String> {
    let referencia =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-infosav-967/infosav-feny.png")
            .map_err(|hiba| format!("{hiba}; a referenciát a mérő szkript készíti"))?;
    let minta = image::open(&referencia)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", referencia.display()))?
        .into_rgb8();
    assert_eq!(minta.dimensions(), (1000, 14), "a referencia mérete");
    let proba = Proba::uj(680)?;
    proba.app.set_allapot("".into());
    let allapot = proba.app.global::<KeptalcaAllapot>();
    allapot.set_hatter_munka(true);
    let sav_kep = |magassag: u32| -> Result<image::RgbImage, String> {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        slint::platform::update_timers_and_animations();
        proba.ablak.request_redraw();
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * magassag as usize];
        proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        // Az alsó sáv a képernyő aljától 105 px-re kezdődik, ezért az infósáv
        // 5 px-es ablakmagasság-változásnál is a saját geometriájából indul (#967).
        let y = magassag as usize - 105;
        let nyers: Vec<u8> = puffer[y * 1000..(y + 14) * 1000]
            .iter()
            .flat_map(|keppont| [keppont.r, keppont.g, keppont.b])
            .collect();
        image::RgbImage::from_raw(1000, 14, nyers)
            .ok_or_else(|| "az infósáv kivágása nem sikerült".to_owned())
    };
    let mut mert_64 = None;
    let mut mert_16 = None;
    for magassag in [675, 680, 685] {
        allapot.set_hatter_hullam(0.5);
        let sav = sav_kep(magassag)?;
        let elteres_64 = crate::kepernyokep::kepek_osszevetese(&sav, &minta, 64)?;
        let elteres_16 = crate::kepernyokep::kepek_osszevetese(&sav, &minta, 16)?;
        assert!(
            elteres_64.egyezik(0.05),
            "{} px magas ablakban (kuszob=64) az infósáv képe 5% fölött eltér: {}/{}",
            magassag,
            elteres_64.eltero_pixel,
            elteres_64.osszes_pixel
        );
        assert!(
            elteres_16.egyezik(0.05),
            "{} px magas ablakban (kuszob=16) az infósáv képe 5% fölött eltér: {}/{}",
            magassag,
            elteres_16.eltero_pixel,
            elteres_16.osszes_pixel
        );
        if magassag == 680 {
            mert_64 = Some(elteres_64);
            mert_16 = Some(elteres_16);
        }
    }
    let elteres_64 =
        mert_64.ok_or_else(|| "a 680 px-es PicasaPy-összevetés (64) hiányzik".to_owned())?;
    let elteres_16 =
        mert_16.ok_or_else(|| "a 680 px-es PicasaPy-összevetés (16) hiányzik".to_owned())?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: infosav-feny terulet=0,575,1000x14 kuszob=64 eltero={}/{} arany={:.2}%",
        elteres_64.eltero_pixel,
        elteres_64.osszes_pixel,
        elteres_64.eltero_arany() * 100.0
    )
    .map_err(|hiba| hiba.to_string())?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: infosav-feny-16 terulet=0,575,1000x14 kuszob=16 eltero={}/{} arany={:.2}%",
        elteres_16.eltero_pixel,
        elteres_16.osszes_pixel,
        elteres_16.eltero_arany() * 100.0
    )
    .map_err(|hiba| hiba.to_string())?;
    // ellenpróba: 16-os küszöb mellett csík nélkül és 100 px-szel eltolva is buknia kell (#967)
    allapot.set_hatter_munka(false);
    let csik_nelkul = sav_kep(680)?;
    let elteres_ures = crate::kepernyokep::kepek_osszevetese(&csik_nelkul, &minta, 16)?;
    assert!(
        !elteres_ures.egyezik(0.05),
        "csík nélkül is átment a 16-os küszöbű összevetés: {}/{}",
        elteres_ures.eltero_pixel,
        elteres_ures.osszes_pixel
    );
    allapot.set_hatter_munka(true);
    allapot.set_hatter_hullam(0.5 + 100.0 / 1200.0);
    let eltolt = sav_kep(680)?;
    let elteres_eltolt = crate::kepernyokep::kepek_osszevetese(&eltolt, &minta, 16)?;
    assert!(
        !elteres_eltolt.egyezik(0.05),
        "100 képponttal eltolva is átment a 16-os küszöbű összevetés: {}/{}",
        elteres_eltolt.eltero_pixel,
        elteres_eltolt.osszes_pixel
    );
    // második pont: 0,1-nél a sáv a képen kívülről érkezik, bal széle a 0-nál
    // vágódik, nem 80-nál kezdődik, ahogy a rossz képlet adná (#967)
    allapot.set_hatter_hullam(0.1);
    let szele = crate::felulet::allapotsor::hattermunka::feny_szele(&infosav_sor(&proba));
    assert!(
        matches!(szele, Some((0, jobb)) if (60..=110).contains(&jobb)),
        "0,1-nél rossz helyen a sáv: {szele:?}"
    );
    Ok(())
}

/// A fény sáv a munka indulásakor balról jön, folyamatosan halad, és 1800 ms után újrakezdi.
#[test]
fn az_infosav_feny_valos_idoben_siman_1800_ms_alatt_korbefordul() -> Result<(), String> {
    use crate::felulet::allapotsor::hattermunka::feny_szele;

    assert!(
        include_str!("../ui/app_allapot_sav.slint").contains("interval: 16ms;"),
        "a fény sáv időzítője 16 ezredmásodpercenként frissül"
    );
    let mut proba = Proba::uj(680)?;
    proba.app.set_allapot("".into());
    let allapot = proba.app.global::<KeptalcaAllapot>();
    allapot.set_hatter_hullam(-1.0);
    allapot.set_hatter_munka(false);
    // az első keret kirajzolása rögzíti a munka-fut kezdeti false állapotát (#967)
    let _ = infosav_sor(&proba);
    allapot.set_hatter_munka(true);
    slint::platform::update_timers_and_animations();
    let indult = Instant::now();
    let minta = |proba: &mut Proba, cel: u64| {
        let veg = indult + Duration::from_millis(cel);
        while Instant::now() < veg {
            slint::platform::update_timers_and_animations();
            std::thread::sleep(Duration::from_millis(5));
        }
        proba.app.set_allapot("".into());
        slint::platform::update_timers_and_animations();
        let valodi_ms = indult.elapsed().as_secs_f64() * 1000.0;
        proba.ablak.request_redraw();
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
        proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        (valodi_ms, feny_szele(&puffer[576 * 1000..577 * 1000]))
    };
    let vart_x = |ms: f64| -200.0 + ((ms % 1800.0) / 1800.0) * 1200.0;
    let vart_bal = |ms: f64| (vart_x(ms) + 32.0).max(0.0);
    let vart_jobb = |ms: f64| (vart_x(ms) + 168.0).min(999.0);
    let (bal_ms, bal) = minta(&mut proba, 120);
    let Some((bal_bal, bal_jobb)) = bal else {
        return Err("a kezdő fény sáv nem látszott".into());
    };
    if bal_ms < 200.0 {
        assert_eq!(
            bal_bal, 0,
            "az első minta a bal szélen indul ({bal_ms:.1} ms)"
        );
    }
    assert!(
        (bal_bal as f64 - vart_bal(bal_ms)).abs() <= 35.0
            && (bal_jobb as f64 - vart_jobb(bal_ms)).abs() <= 35.0,
        "a kezdő minta ({bal_ms:.1} ms) eltér a képlettől: {bal:?}, várt=({:.1}, {:.1})",
        vart_bal(bal_ms),
        vart_jobb(bal_ms)
    );

    let mut kozep = Vec::new();
    for cel in [400, 440, 480, 520, 560] {
        let (ido_ms, szele) = minta(&mut proba, cel);
        let Some((b, j)) = szele else {
            return Err(format!("{cel} ms-nál eltűnt a fény sáv"));
        };
        let k = (b + j) as f64 / 2.0;
        let vart_k = vart_x(ido_ms) + 100.0;
        assert!(
            (k - vart_k).abs() <= 35.0,
            "{cel} ms ({ido_ms:.1} ms) közepe eltér a képlettől: {k:.1} vs {vart_k:.1}"
        );
        kozep.push((ido_ms, b, j, k));
    }
    for par in kozep.windows(2) {
        assert!(
            par[1].3 > par[0].3,
            "a valós időminták között megállt vagy visszafordult a sáv: {kozep:?}"
        );
    }
    let (t1, b1, j1, k1) = kozep[0];
    let (t2, szele_2) = minta(&mut proba, 1_200);
    let Some((b2, j2)) = szele_2 else {
        return Err("1200 ms-nál eltűnt a fény sáv".into());
    };
    let k2 = (b2 + j2) as f64 / 2.0;
    assert!(
        b1 > 0 && j1 < 999 && b2 > 0 && j2 < 999,
        "a ciklusidőhöz vágatlan minták kellenek: s1=({b1}, {j1}), s2=({b2}, {j2})"
    );
    // a ciklusidőt a csík valódi elmozdulásából és az eltelt időből számoljuk (#967)
    let ciklus_ms = (t2 - t1) * 1200.0 / (k2 - k1);
    assert!(
        (1_650.0..=1_950.0).contains(&ciklus_ms),
        "a helyzetből számolt ciklusidő nem ~1800 ms: {ciklus_ms:.1} ms (t1={t1:.1}, k1={k1:.1}, t2={t2:.1}, k2={k2:.1})"
    );

    let (kor_ms, kor) = minta(&mut proba, 1_920);
    let Some((kor_bal, kor_jobb)) = kor else {
        return Err(format!(
            "a 1800 ms-os kör után ({kor_ms:.1} ms) nincs balról induló fény sáv"
        ));
    };
    assert!(
        kor_bal < b1,
        "a 1800 ms-os kör után nem fordult vissza balra: kor={kor:?}, b1={b1}"
    );
    if (1_860.0..2_000.0).contains(&kor_ms) {
        assert_eq!(
            kor_bal, 0,
            "a körbefordult sáv ismét balról érkezik ({kor_ms:.1} ms)"
        );
    }
    assert!(
        (kor_bal as f64 - vart_bal(kor_ms)).abs() <= 35.0
            && (kor_jobb as f64 - vart_jobb(kor_ms)).abs() <= 35.0,
        "a körbefordult minta ({kor_ms:.1} ms) eltér a képlettől: {kor:?}, várt=({:.1}, {:.1})",
        vart_bal(kor_ms),
        vart_jobb(kor_ms)
    );
    Ok(())
}
