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
    let mut mert = None;
    for magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        allapot.set_hatter_hullam(0.5);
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
        let sav = image::RgbImage::from_raw(1000, 14, nyers)
            .ok_or_else(|| "az infósáv kivágása nem sikerült".to_owned())?;
        let elteres = crate::kepernyokep::kepek_osszevetese(&sav, &minta, 64)?;
        assert!(
            elteres.egyezik(0.05),
            "{} px magas ablakban az infósáv képe 5% fölött eltér: {}/{}",
            magassag,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
        if magassag == 680 {
            mert = Some(elteres);
        }
    }
    let elteres = mert.ok_or_else(|| "a 680 px-es PicasaPy-összevetés hiányzik".to_owned())?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: infosav-feny terulet=0,575,1000x14 kuszob=64 eltero={}/{} arany={:.2}%",
        elteres.eltero_pixel,
        elteres.osszes_pixel,
        elteres.eltero_arany() * 100.0
    )
    .map_err(|hiba| hiba.to_string())?;
    proba.ablak.set_size(slint::PhysicalSize::new(1000, 680));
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
    slint::platform::update_timers_and_animations();
    allapot.set_hatter_munka(true);
    slint::platform::update_timers_and_animations();
    let indult = Instant::now();
    let minta = |proba: &mut Proba, cel: u64| {
        let veg = indult + Duration::from_millis(cel);
        while Instant::now() < veg {
            slint::platform::update_timers_and_animations();
            std::thread::sleep(Duration::from_millis(5));
        }
        slint::platform::update_timers_and_animations();
        proba.ablak.request_redraw();
        (Instant::now(), feny_szele(&infosav_sor(proba)))
    };
    let (bal_ido, bal) = minta(&mut proba, 160);
    assert!(
        matches!(bal, Some((bal, jobb)) if bal <= 20 && (50..=150).contains(&(jobb - bal + 1))),
        "160 ms-nál a sáv balról érkezik: {bal:?}"
    );
    let mut kozep = Vec::new();
    for cel in [400, 420, 440, 460, 480, 500] {
        let (ido, szele) = minta(&mut proba, cel);
        let Some((bal, jobb)) = szele else {
            return Err(format!("{cel} ms-nál eltűnt a fény sáv"));
        };
        kozep.push((ido, (bal + jobb) / 2));
    }
    for par in kozep.windows(2) {
        assert!(
            par[1].1 > par[0].1,
            "a valós időminták között megállt vagy visszafordult a sáv: {kozep:?}"
        );
    }
    let (kor_ido, kor) = minta(&mut proba, 1_960);
    let ciklus = kor_ido.duration_since(bal_ido);
    assert!(
        (1_780..=1_820).contains(&ciklus.as_millis()),
        "a mért kör nem 1800 ms: {} ms",
        ciklus.as_millis()
    );
    let Some((kor_bal, kor_jobb)) = kor else {
        return Err("a 1800 ms-os kör után nincs balról induló fény sáv".into());
    };
    let Some((bal_bal, bal_jobb)) = bal else {
        return Err("a kezdő fény sáv nem látszott".into());
    };
    assert_eq!(bal_bal, 0, "az első minta a bal szélen indul");
    assert_eq!(kor_bal, 0, "a körbefordult sáv ismét balról érkezik");
    assert!(
        (bal_jobb as isize - kor_jobb as isize).unsigned_abs() <= 20,
        "a 1800 ms-os kör képe nem a kezdőhelyre tért vissza: első={bal:?}, kör={kor:?}, idő={ciklus:?}"
    );
    Ok(())
}
