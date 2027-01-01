//! Az infósáv fénycsíkjának próbái: a háttérmunkát követi, és a képe a PicasaPy-éval egyezik (#967).

use std::io::Write;
use std::time::Duration;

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
    allapot.set_hatter_hullam(0.5);
    allapot.set_hatter_munka(true);
    slint::platform::update_timers_and_animations();
    proba.ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let nyers: Vec<u8> = puffer[575 * 1000..589 * 1000]
        .iter()
        .flat_map(|keppont| [keppont.r, keppont.g, keppont.b])
        .collect();
    let sav = image::RgbImage::from_raw(1000, 14, nyers)
        .ok_or_else(|| "az infósáv kivágása nem sikerült".to_owned())?;
    let elteres = crate::kepernyokep::kepek_osszevetese(&sav, &minta, 16)?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: infosav-feny terulet=0,575,1000x14 kuszob=16 eltero={}/{} arany={:.2}%",
        elteres.eltero_pixel,
        elteres.osszes_pixel,
        elteres.eltero_arany() * 100.0
    )
    .map_err(|hiba| hiba.to_string())?;
    assert!(
        elteres.egyezik(0.05),
        "az infósáv képe 5% fölött eltér: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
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
