//! A #751 zárókörének új felületi próbái: az álló felirat keretsávjába lógó
//! másik felirat kattintása, az átlátszóság csúszka frissülése feliratváltáskor,
//! valamint az elforgatott többsoros feliratban a fel és le nyíl.

use super::szoveg_751::{gepel, nagy_kepet_nyit, panelt_nyit};
use super::*;
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};

const HATTER: [u8; 3] = [40, 80, 120];

fn utem(p: &mut Proba) {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
    }
}

fn blokk(tartalom: &str, x: f64, y: f64, meret: f64) -> SzovegBlokk {
    let mut b = SzovegBlokk::uj(tartalom.to_owned(), x, y);
    b.betutipus = "Open Sans".to_owned();
    b.meret = meret / 360.0;
    b
}

fn szalon(proba: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<(), String> {
    std::thread::spawn(proba)
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

fn kep_terulet(p: &mut Proba) -> Result<(f32, f32, f32, f32), String> {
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
        -1,
    );
    (rajz.doboz_szel, rajz.doboz_mag)
}

#[test]
fn tdd751_allo_kijelolt_felirat_keretsavaba_logo_masik_felirat_kattinthato() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-keretsav-atfedes")?;
    let album = alap.0.join("album");
    let minta = RgbImage::from_pixel(720, 500, Rgb(HATTER));
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    let elso = blokk("ElsoAllo", 0.25, 0.35, 36.0);
    // A második blokk közvetlenül az első fölé nyúlik úgy, hogy az alja belóg
    // az első kijelölt blokk felső 6 képpontos keretsávjába.
    let masodik = blokk("MasodikLogo", 0.25, 0.205, 36.0);
    std::fs::write(
        album.join(".picasa.ini"),
        format!(
            "[kep.png]\ntext={}\ntextactive=1\n",
            sorosit(&[elso.clone(), masodik.clone()])
        ),
    )
    .map_err(|h| h.to_string())?;

    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        let (bal, felso, szel, mag) = kep_terulet(&mut p)?;
        let (_, doboz_mag) = doboz(&p, &elso, mag);
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "ElsoAllo"
        );
        // A második blokk alsó széle + a 6 px ráhagyás belóg az első blokk
        // felső 6 px-es keretsávjába (doboz_teto - 3 px).
        let masodik_alja = felso + masodik.y as f32 * mag + doboz_mag;
        let elso_teteje = felso + elso.y as f32 * mag;
        assert!(
            masodik_alja + 6.0 > elso_teteje - 4.0 && masodik_alja < elso_teteje,
            "a második felirat belóg a felső keretsávba: {masodik_alja} vs {elso_teteje}"
        );
        p.kattint(bal + elso.x as f32 * szel + 40.0, elso_teteje - 3.0);
        utem(&mut p);
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "MasodikLogo",
            "az álló felirat keretsávjába lógó másik feliratra kattintás nem veszhet el"
        );
        Ok(())
    })
}

#[test]
fn tdd751_az_atlatszosag_feliratvaltaskor_megmarad_mint_a_picasapyban() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-atlatszosag-valtas")?;
    let album = alap.0.join("album");
    let minta = RgbImage::from_pixel(720, 500, Rgb(HATTER));
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    let elso = blokk("Elso", 0.2, 0.2, 36.0);
    let masodik = blokk("Masodik", 0.2, 0.6, 36.0);
    std::fs::write(
        album.join(".picasa.ini"),
        format!(
            "[kep.png]\ntext={}\ntextactive=1\n",
            sorosit(&[elso, masodik.clone()])
        ),
    )
    .map_err(|h| h.to_string())?;

    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        let (bal, felso, szel, mag) = kep_terulet(&mut p)?;
        // Az átlátszóság csúszkát ~0,25-re állítjuk az első feliraton.
        p.kattint(75.0, 457.0);
        utem(&mut p);
        let a_elso = p.app.global::<crate::SzovegAllapot>().get_atlatszosag();
        assert!(a_elso < 0.4, "első felirat átlátszósága: {a_elso}");
        let csuszka_kozep = |kep: &RgbImage| -> Option<f32> {
            let feher_x: Vec<f32> = (10..270)
                .filter(|&x| kep.get_pixel(x, 452).0.iter().all(|&c| c > 240))
                .map(|x| x as f32)
                .collect();
            (!feher_x.is_empty()).then(|| feher_x.iter().sum::<f32>() / feher_x.len() as f32)
        };
        let gomb_elso = csuszka_kozep(&p.rajzol()).ok_or("nincs csúszkagomb (első)")?;
        assert!(gomb_elso < 110.0, "a csúszka gombja balra áll: {gomb_elso}");

        // Váltás a második feliratra: a PicasaPy `_load_text_settings_from_block` az
        // átlátszóságot nem tölti, ezért az érték és a csúszka is marad.
        let (_, doboz_mag) = doboz(&p, &masodik, mag);
        p.kattint(
            bal + masodik.x as f32 * szel + 30.0,
            felso + masodik.y as f32 * mag + doboz_mag / 2.0,
        );
        utem(&mut p);
        assert_eq!(
            p.app.global::<crate::SzovegAllapot>().get_atlatszosag(),
            a_elso
        );
        let gomb_masodik = csuszka_kozep(&p.rajzol()).ok_or("nincs csúszkagomb (második)")?;
        assert!(
            (gomb_masodik - gomb_elso).abs() < 1.0,
            "feliratváltáskor a csúszka gombja elugrott: {gomb_elso} -> {gomb_masodik}"
        );
        Ok(())
    })
}

#[test]
fn tdd751_elforgatott_feliratban_a_fel_es_le_nyil() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-forgatott-nyil")?;
    let album = alap.0.join("album");
    let minta = RgbImage::from_pixel(720, 500, Rgb(HATTER));
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    let mut felirat = blokk("ABCD\nEFGH", 0.3, 0.2, 36.0);
    felirat.forgatas = std::f64::consts::FRAC_PI_2;
    std::fs::write(
        album.join(".picasa.ini"),
        format!(
            "[kep.png]\ntext={}\ntextactive=1\n",
            sorosit(std::slice::from_ref(&felirat))
        ),
    )
    .map_err(|h| h.to_string())?;

    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        let (bal, felso, szel, mag) = kep_terulet(&mut p)?;
        let (_, doboz_mag) = doboz(&p, &felirat, mag);
        let (elotag, _) = doboz(&p, &blokk("AB", 0.0, 0.0, 36.0), mag);
        // 90 fokos elforgatásnál a doboz a mentett ponttól balra fekszik (#843), az 1. sor a jobb
        // oldalán van (kozep_x + doboz_mag / 4), a karakterek fentről lefelé követik egymást.
        let kozep_x = bal + felirat.x as f32 * szel - doboz_mag / 2.0;
        let felso_y = felso + felirat.y as f32 * mag;
        p.kattint(kozep_x + doboz_mag / 4.0, felso_y + elotag);
        utem(&mut p);

        let billentyu = |p: &mut Proba, k: Key| {
            let jel: slint::SharedString = k.into();
            p.app
                .window()
                .dispatch_event(WindowEvent::KeyPressed { text: jel.clone() });
            p.app
                .window()
                .dispatch_event(WindowEvent::KeyReleased { text: jel });
            utem(p);
        };
        billentyu(&mut p, Key::DownArrow);
        gepel(&mut p, "X");
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "ABCD\nEFXGH",
            "le nyíl a második sorba viszi a kurzort"
        );
        billentyu(&mut p, Key::UpArrow);
        gepel(&mut p, "Y");
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "ABCYD\nEFXGH",
            "fel nyíl visszaviszi az első sorba a kurzort"
        );
        Ok(())
    })
}
