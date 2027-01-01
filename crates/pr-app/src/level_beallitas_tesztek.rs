//! A Beállítások E-mail lapja (#983) valódi egérkattintásokkal: a Mégse eldob, az OK a
//! `mail/...` kulcsokba ment, a lap a PicasaPy képét követi.

use std::fs;

use slint::{ComponentHandle, PhysicalSize};

use super::beallitasok_felulet_tesztek::{
    kattint, ures_rendszer_mappak, varj_feltetelre, varj_ini_feltetelre, DialogGeometria,
    MunkaMappa,
};
use super::bekot_kezelo;
use crate::beallitas_tar;
use crate::felulet::Kezelo;
use crate::felulet_generalt::{BeallitasokAllapot, LevelAllapot};
use crate::menusor_felulet::{bekot as menu_bekot, vegrehajt, Parancs};
use crate::ures_allapot::tesztek::probaablak;

/// A lap elemei az 1000x680-as ablakban: a párbeszéd tartalma a (160, 124) pontban kezdődik.
const MINDIG_KERDEZ: (f32, f32) = (293.0, 178.0);
const RENDSZER_LEVELEZO: (f32, f32) = (292.0, 203.0);
const CSUSZKA_ELEJE: (f32, f32) = (281.0, 251.0);
const CSUSZKA_VEGE: (f32, f32) = (398.0, 251.0);
const EGY_UGYANAKKORA: (f32, f32) = (339.0, 273.0);
const EGY_EREDETI: (f32, f32) = (339.0, 298.0);
const ELSO_KOCKA: (f32, f32) = (365.0, 323.0);
const TELJES_FILM: (f32, f32) = (364.0, 348.0);

#[test]
fn az_email_lap_a_megse_utan_eldob_az_ok_utan_ment() -> Result<(), String> {
    let munka = MunkaMappa::uj("email")?;
    let keptar = munka.0.join("Kepek");
    let gyorstar = munka.0.join("gyorstar");
    fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
    fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    fs::write(gyorstar.join("beallitasok.ini"), "mail/exportSize=1024\n")
        .map_err(|h| h.to_string())?;

    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let mut kezelo = Kezelo::teszt_uj(
        &app,
        keptar,
        gyorstar.clone(),
        ures_rendszer_mappak(),
        Vec::new(),
    );
    menu_bekot(&app);
    let _orzo = bekot_kezelo(&app, &kezelo);
    let geo = DialogGeometria::az_ablakban(&ablak);
    let b = app.global::<BeallitasokAllapot>();
    let l = app.global::<LevelAllapot>();

    vegrehajt(&app, Parancs::Beallitasok, &|| {});
    kezelo.utem(&app);
    b.set_ful(1);
    varj_feltetelre(
        "a tárolt méret betöltése",
        || kezelo.utem(&app),
        || l.get_p_meret() == 1024,
    )?;

    let valtoztat = || {
        for pont in [RENDSZER_LEVELEZO, CSUSZKA_ELEJE, EGY_EREDETI, TELJES_FILM] {
            kattint(&ablak, pont);
        }
    };
    valtoztat();
    assert!(l.get_p_alap_kliens() && l.get_p_egy_kep_eredeti() && l.get_p_teljes_film());
    assert_eq!(l.get_p_meret(), 160);
    // a másik irány is kattintható
    for pont in [MINDIG_KERDEZ, CSUSZKA_VEGE, EGY_UGYANAKKORA, ELSO_KOCKA] {
        kattint(&ablak, pont);
    }
    assert!(!l.get_p_alap_kliens() && !l.get_p_egy_kep_eredeti() && !l.get_p_teljes_film());
    assert_eq!(l.get_p_meret(), 1600);
    valtoztat();

    kattint(&ablak, geo.megse());
    kezelo.utem(&app);
    assert!(!l.get_alap_kliens() && !l.get_egy_kep_eredeti() && !l.get_teljes_film());
    assert_eq!(l.get_meret(), 1024, "a Mégse nem dobta el a méretet");

    vegrehajt(&app, Parancs::Beallitasok, &|| {});
    kezelo.utem(&app);
    assert!(!l.get_p_alap_kliens(), "az elvetett piszkozat visszajött");
    valtoztat();
    kattint(&ablak, geo.ok());
    kezelo.utem(&app);
    assert!(l.get_alap_kliens() && l.get_egy_kep_eredeti() && l.get_teljes_film());
    assert_eq!(l.get_meret(), 160);
    varj_ini_feltetelre(&gyorstar, "az E-mail kulcsok mentése", |ut| {
        [
            ("mail/useDefaultClient", "true"),
            ("mail/exportSize", "160"),
            ("mail/singlePictureOriginal", "true"),
            ("mail/movieFull", "true"),
        ]
        .iter()
        .all(|(kulcs, ertek)| beallitas_tar::ertek(ut, kulcs).as_deref() == Some(*ertek))
    })
}

#[test]
fn az_email_lap_a_picasapy_kepet_koveti() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let b = app.global::<BeallitasokAllapot>();
    b.invoke_nyitas_kerve();
    b.set_ful(1);
    slint::platform::update_timers_and_animations();
    ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let teljes = image::RgbImage::from_raw(1000, 680, nyers).ok_or("hibás képméret")?;
    // a PicasaPy képe a párbeszéd 680x460-as tartalma
    let tartalom = image::imageops::crop_imm(&teljes, 160, 124, 680, 460).to_image();
    let py = image::open(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-email-983/options-email.png",
    )?)
    .map_err(|h| h.to_string())?
    .into_rgb8();
    let (x, y, szel, mag) = (12, 43, 656, 222);
    let vag = |kep: &image::RgbImage| image::imageops::crop_imm(kep, x, y, szel, mag).to_image();
    let elteres = crate::kepernyokep::kepek_osszevetese(&vag(&py), &vag(&tartalom), 64)?;
    std::io::Write::write_all(
        &mut std::io::stdout(),
        format!(
            "FELULETHUSEG: email_beallitasok_lap terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        )
        .as_bytes(),
    )
    .map_err(|h| h.to_string())?;
    assert!(
        elteres.egyezik(0.05),
        "5% fölötti eltérés, lásd a FELULETHUSEG sort"
    );
    Ok(())
}
