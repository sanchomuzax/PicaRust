//! A #580 Vágás/Kiegyenesítés kezelői valódi eseményei és PicasaPy-mérései.

use super::*;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::mappalista_nezet::TaroltErtek;
use crate::{EffektAllapot, VagasAllapot};
use slint::platform::Key;
use slint::SharedString;
use std::io::Write;
use std::path::PathBuf;

const KOMBO: (f32, f32) = (131.0, 227.0);
const LISTA_ELSO_SOR: f32 = 257.0;

fn proba(
    nazev: &str,
    kepek_szama: usize,
    iras: bool,
) -> Result<
    (
        VagasProba,
        crate::kepernyokep::racs_tesztek::TesztMappa,
        PathBuf,
        Vec<Foto>,
    ),
    String,
> {
    let alap =
        crate::kepernyokep::racs_tesztek::TesztMappa::uj(nazev).map_err(|hiba| hiba.to_string())?;
    let album = alap.0.join("album");
    let gyorstar = alap.0.join("gyorstar");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    let mut fotok = Vec::new();
    for index in 0..kepek_szama {
        let ut = album.join(format!("kep-{index}.png"));
        RgbImage::from_fn(320, 240, |x, y| {
            Rgb([
                ((x * 3 + index as u32 * 17) % 255) as u8,
                ((y * 5) % 255) as u8,
                70,
            ])
        })
        .save(&ut)
        .map_err(|hiba| hiba.to_string())?;
        let meret = std::fs::metadata(&ut)
            .map_err(|hiba| hiba.to_string())?
            .len();
        fotok.push(Foto {
            ut,
            meret,
            mtime_ns: index as i128 + 1,
        });
    }
    let iro = iras.then(|| BeallitasIro::indit(gyorstar.clone()));
    let mut p = VagasProba::uj_iroval(&album, &fotok, 888, 636, iro)?;
    p.kezelo.nyiss_nezot(&p.app, 0);
    p.varj("az első kép betöltődött", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    Ok((p, alap, gyorstar, fotok))
}

fn ablakmagassag_allit(p: &mut VagasProba, mag: u32) -> Result<(), String> {
    p.ablak.set_size(PhysicalSize::new(p.szel, mag));
    p.mag = mag;
    p.varj("az új ablakmagasság kirajzolódott", |p| {
        p.rajzol().height() == mag
    })
}

fn vagas_megnyit(p: &mut VagasProba) -> Result<(), String> {
    p.kattint(59.0, 152.0);
    p.varj("a Vágás megnyílt", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
            && p.app.global::<VagasAllapot>().get_javaslatok().row_count() == 3
    })
}

fn arany_valaszt(p: &mut VagasProba, index: usize) -> Result<(), String> {
    p.kattint(KOMBO.0, KOMBO.1);
    p.varj("a képarány-lista kinyílt", |p| {
        p.app.global::<VagasAllapot>().get_lista_nyitva()
    })?;
    p.kattint(131.0, LISTA_ELSO_SOR + 20.0 * index as f32);
    p.varj("a képarány kiválasztva", |p| {
        p.app.global::<VagasAllapot>().get_arany_index() == index as i32
            && !p.app.global::<VagasAllapot>().get_lista_nyitva()
    })
}

fn kijelol(p: &mut VagasProba) -> Result<(), String> {
    let (x, y, w, h) = p.festett_kep_doboz();
    p.huz(
        x + (w * 0.2).round(),
        y + (h * 0.2).round(),
        x + (w * 0.75).round(),
        y + (h * 0.75).round(),
    );
    p.varj("a vágókijelölés létrejött", |p| {
        p.app.global::<VagasAllapot>().get_sel_van()
    })
}

fn modositos_huzas(
    p: &mut VagasProba,
    modosito: Key,
    kezdo: LogicalPosition,
    veg: LogicalPosition,
) {
    let ablak = p.app.window();
    let billentyu: SharedString = modosito.into();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: billentyu.clone(),
    });
    ablak.dispatch_event(WindowEvent::PointerMoved { position: kezdo });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: kezdo,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::PointerMoved { position: veg });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: veg,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: billentyu });
}

fn meres(
    p: &mut VagasProba,
    nev: &str,
    referencia: &str,
    x: u32,
    y: u32,
    szel: u32,
    mag: u32,
) -> Result<(), String> {
    let py_ut = picasapy_referencia_fajl(&format!("picasapy-szerkeszto/{referencia}"))?;
    let py = image::open(py_ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let rust = p.rajzol();
    let pr_resz = image::imageops::crop_imm(&rust, x, y, szel, mag).to_image();
    let py_resz = image::imageops::crop_imm(&py, x, y, szel, mag).to_image();
    let elteres = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    if elteres.eltero_arany() >= 0.05 {
        return Err(format!(
            "{nev}: {} / {} eltérő pixel",
            elteres.eltero_pixel, elteres.osszes_pixel
        ));
    }
    Ok(())
}

#[test]
fn tdd580_aranyvalasztas_beallitasba_kerul_es_visszatoltodik() -> Result<(), String> {
    let (mut p, _alap, gyorstar, _) = proba("580-last-ratio", 1, true)?;
    beallitas_tar::kiir(
        &gyorstar,
        &[(
            "crop/lastRatioKey",
            TaroltErtek::Szoveg("Manual".to_owned()),
        )],
    )?;
    p.app.global::<VagasAllapot>().set_arany_index(10);
    super::super::egyeni_aranyok_betoltese(gyorstar.clone(), p.kezelo.eredmeny_ki.clone());
    p.varj("a tárolt képarány beolvasása", |p| {
        p.app.global::<VagasAllapot>().get_arany_index() == 0
    })?;

    let egyeni = crate::vagas_arany::EgyeniArany {
        nev: "Saját".to_owned(),
        szelesseg: 504.0,
        magassag: 622.0,
    };
    super::super::vagas_arany_felulet::betoltve(&p.app, vec![egyeni.clone()], false, "Manual");
    assert_eq!(p.app.global::<VagasAllapot>().get_arany_index(), 0);
    super::super::vagas_arany_felulet::betoltve(&p.app, Vec::new(), false, "custom:Saját:504x622");
    assert_eq!(
        p.app.global::<VagasAllapot>().get_arany_index(),
        13,
        "a custom: kulcs visszatöltse az egyéni arányt"
    );
    p.app.global::<VagasAllapot>().set_arany_index(10);
    super::super::vagas_arany_felulet::betoltve(&p.app, Vec::new(), false, "ismeretlen-kulcs");
    assert_eq!(
        p.app.global::<VagasAllapot>().get_arany_index(),
        0,
        "ismeretlen képarány-kulcsnál a Kézi legyen az alapérték"
    );

    vagas_megnyit(&mut p)?;
    arany_valaszt(&mut p, 11)?;
    super::super::vagas_arany_felulet::betoltve(&p.app, Vec::new(), false, "Manual");
    assert_eq!(
        p.app.global::<VagasAllapot>().get_arany_index(),
        11,
        "a késői Manual visszatöltés ne írja felül a felhasználó HDTV-választását"
    );
    let iro = p
        .kezelo
        .oldalsav_kezelo
        .borrow()
        .iro
        .clone()
        .ok_or("hiányzó beállításíró")?;
    iro.kivar();
    let tartalom = std::fs::read_to_string(gyorstar.join(beallitas_tar::BEALLITAS_FAJL))
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        tartalom
            .lines()
            .any(|sor| sor == "crop/lastRatioKey=HDTV16x9"),
        "a PicasaPy-kulcs nincs mentve: {tartalom}"
    );

    p.kattint(192.0, 413.0);
    p.varj("a vágó bezárult", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
    })?;
    p.app.global::<VagasAllapot>().set_arany_valasztott(false);
    p.app.global::<VagasAllapot>().set_arany_index(0);
    super::super::egyeni_aranyok_betoltese(gyorstar, p.kezelo.eredmeny_ki.clone());
    p.varj("az elmentett arány visszatöltődött", |p| {
        p.app.global::<VagasAllapot>().get_arany_index() == 11
    })?;
    Ok(())
}

#[test]
fn tdd580_alaphelyzet_megtartja_a_kivalasztott_aranyt_es_torli_a_hatalyos_cropot(
) -> Result<(), String> {
    let (mut p, _alap, _, _) = proba("580-reset", 1, false)?;
    vagas_megnyit(&mut p)?;
    arany_valaszt(&mut p, 9)?;
    kijelol(&mut p)?;
    p.kattint(88.0, 413.0);
    p.varj("a vágás alkalmazódott", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
            && p.kezelo.szerkeszto.borrow().hatalyos_crop().is_some()
    })?;
    p.kattint(59.0, 152.0);
    p.varj("az alkalmazott vágás kijelölése megjelent", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
            && p.app.global::<VagasAllapot>().get_sel_van()
    })?;
    arany_valaszt(&mut p, 11)?;
    p.kattint(140.0, 377.0);
    p.varj(
        "az Alaphelyzet eltávolította az alkalmazott vágást",
        |p| {
            p.kezelo.szerkeszto.borrow().hatalyos_crop().is_none()
                && !p.app.global::<VagasAllapot>().get_sel_van()
        },
    )?;
    assert_eq!(
        p.app.global::<VagasAllapot>().get_arany_index(),
        11,
        "Alaphelyzet ne váltsa Kézire a választott arányt"
    );
    meres(
        &mut p,
        "crop-alaphelyzet-gomb",
        "picasapy-szerkeszto-vagas-alap.png",
        90,
        363,
        100,
        29,
    )
}

#[test]
fn tdd580_kezi_meretfeliratban_szokoz_valasztja_el_a_mereteket() -> Result<(), String> {
    let (mut p, _alap, _, _) = proba("580-manual-label", 1, false)?;
    vagas_megnyit(&mut p)?;
    let mut allapot = p.app.get_szerkeszto_allapot();
    allapot.forras_szel = 504;
    allapot.forras_mag = 622;
    p.app.set_szerkeszto_allapot(allapot);
    let vagas = p.app.global::<VagasAllapot>();
    vagas.set_sel_van(true);
    vagas.set_sel_szel(1.0);
    vagas.set_sel_mag(1.0);
    for (mag, valtozat) in [(631, "minusz5"), (636, "alap"), (641, "plusz5")] {
        ablakmagassag_allit(&mut p, mag)?;
        arany_valaszt(&mut p, 0)?;
        p.varj("a Kézi méretfelirat frissült", |p| {
            p.app.global::<VagasAllapot>().get_arany_felirat().as_str() == "Kézi: 504 x 622"
        })?;
        assert_eq!(
            p.app.global::<VagasAllapot>().get_arany_felirat().as_str(),
            "Kézi: 504 x 622",
            "a méretek között szóköz kell ({valtozat})"
        );
    }
    Ok(())
}

#[test]
fn tdd580_kezi_forgatas_nem_billent_a_kotott_forgatas_teruletet_tart() -> Result<(), String> {
    let (mut p, _alap, _, _) = proba("580-rotate", 1, false)?;
    vagas_megnyit(&mut p)?;
    kijelol(&mut p)?;
    let vagas = p.app.global::<VagasAllapot>();
    let kezi_area =
        f64::from(vagas.get_sel_szel()) * 320.0 * f64::from(vagas.get_sel_mag()) * 240.0;
    let kezi_arany =
        f64::from(vagas.get_sel_szel()) * 320.0 / (f64::from(vagas.get_sel_mag()) * 240.0);
    meres(
        &mut p,
        "crop-kezi-kijeloles",
        "picasapy-szerkeszto-vagas-kijeloles.png",
        10,
        217,
        243,
        21,
    )?;
    p.kattint(88.0, 341.0);
    let utana = p.app.global::<VagasAllapot>();
    assert_eq!(utana.get_arany_index(), 0);
    assert!(!utana.get_arany_forgatva());
    let kezi_area_utana =
        f64::from(utana.get_sel_szel()) * 320.0 * f64::from(utana.get_sel_mag()) * 240.0;
    let kezi_arany_utana =
        f64::from(utana.get_sel_szel()) * 320.0 / (f64::from(utana.get_sel_mag()) * 240.0);
    assert!(
        (kezi_area_utana - kezi_area).abs() / kezi_area < 0.02,
        "a Kézi Forgatás tartsa meg a kijelölés területét: {kezi_area} -> {kezi_area_utana}"
    );
    assert!(
        (kezi_arany_utana - 1.0 / kezi_arany).abs() < 0.03,
        "a Kézi Forgatás fordítsa meg a kijelölés arányát: {kezi_arany} -> {kezi_arany_utana}"
    );

    arany_valaszt(&mut p, 11)?;
    let before = p.app.global::<VagasAllapot>();
    let area_before =
        f64::from(before.get_sel_szel()) * 320.0 * f64::from(before.get_sel_mag()) * 240.0;
    let aspect_before =
        f64::from(before.get_sel_szel()) * 320.0 / (f64::from(before.get_sel_mag()) * 240.0);
    p.kattint(88.0, 341.0);
    let after = p.app.global::<VagasAllapot>();
    let area_after =
        f64::from(after.get_sel_szel()) * 320.0 * f64::from(after.get_sel_mag()) * 240.0;
    let aspect_after =
        f64::from(after.get_sel_szel()) * 320.0 / (f64::from(after.get_sel_mag()) * 240.0);
    assert!(
        (area_after - area_before).abs() / area_before < 0.02,
        "a Forgatásnak meg kell tartania a területet: {area_before} -> {area_after}"
    );
    assert!(
        (aspect_after - 1.0 / aspect_before).abs() < 0.03,
        "a Kézi Forgatás fordítsa meg a kijelölés arányát: {aspect_before} -> {aspect_after}"
    );
    assert_eq!(
        after.get_arany_index(),
        11,
        "a kötött Forgatás tartsa meg a kiválasztott arányt"
    );
    assert!(
        after.get_arany_forgatva(),
        "kötött arányú Forgatás rögzítse a fordítást"
    );
    Ok(())
}

#[test]
fn tdd580_fogantyu_es_modositobillentyu_valodi_huzasnal() -> Result<(), String> {
    let (mut p, _alap, _, _) = proba("580-handles", 1, false)?;
    vagas_megnyit(&mut p)?;
    arany_valaszt(&mut p, 10)?;
    ablakmagassag_allit(&mut p, 631)?;
    kijelol(&mut p)?;
    let (fx, fy, fw, fh) = p.festett_kep_doboz();
    let vagas = p.app.global::<VagasAllapot>();
    let top = fy + vagas.get_sel_felso() * fh;
    let bottom_before = top + vagas.get_sel_mag() * fh;
    let midx = fx + (vagas.get_sel_bal() + vagas.get_sel_szel() / 2.0) * fw;
    p.huz(midx, top, midx, top + 18.0);
    let vagas = p.app.global::<VagasAllapot>();
    let top_after = fy + vagas.get_sel_felso() * fh;
    let bottom_after = fy + (vagas.get_sel_felso() + vagas.get_sel_mag()) * fh;
    assert!(
        top_after > top + 1.0,
        "az n fogantyú húzásakor a felső élnek ténylegesen mozdulnia kell: {top} -> {top_after}"
    );
    assert!(
        (bottom_after - bottom_before).abs() <= 1.5,
        "az n fogantyú nem mozdíthatja el a szemközti élt: {bottom_before} -> {bottom_after}"
    );
    let n_arany =
        f64::from(vagas.get_sel_szel()) * 320.0 / (f64::from(vagas.get_sel_mag()) * 240.0);
    assert!(
        (n_arany - 1.6).abs() < 0.04,
        "az n fogantyú tartsa a 16:10 arányt: {n_arany}"
    );

    p.kattint(140.0, 377.0);
    p.varj("a próbakijelölés törlődött", |p| {
        !p.app.global::<VagasAllapot>().get_sel_van()
    })?;
    ablakmagassag_allit(&mut p, 641)?;
    arany_valaszt(&mut p, 10)?;
    kijelol(&mut p)?;
    let (fx, fy, fw, fh) = p.festett_kep_doboz();
    let vagas = p.app.global::<VagasAllapot>();
    let top_before = fy + vagas.get_sel_felso() * fh;
    let bottom_before = top_before + vagas.get_sel_mag() * fh;
    let midx = fx + (vagas.get_sel_bal() + vagas.get_sel_szel() / 2.0) * fw;
    p.huz(midx, bottom_before, midx, bottom_before - 18.0);
    let vagas = p.app.global::<VagasAllapot>();
    let top_after = fy + vagas.get_sel_felso() * fh;
    let bottom_after = top_after + vagas.get_sel_mag() * fh;
    assert!(
        (top_after - top_before).abs() <= 1.5,
        "az s fogantyú nem mozdíthatja el a szemközti élt: {top_before} -> {top_after}"
    );
    assert!(
        bottom_after < bottom_before - 1.0,
        "az s fogantyú húzásakor az alsó élnek ténylegesen mozdulnia kell: {bottom_before} -> {bottom_after}"
    );
    let s_arany =
        f64::from(vagas.get_sel_szel()) * 320.0 / (f64::from(vagas.get_sel_mag()) * 240.0);
    assert!(
        (s_arany - 1.6).abs() < 0.04,
        "az s fogantyú tartsa a 16:10 arányt: {s_arany}"
    );

    p.kattint(140.0, 377.0);
    p.varj("az s fogantyú próbája törlődött", |p| {
        !p.app.global::<VagasAllapot>().get_sel_van()
    })?;
    ablakmagassag_allit(&mut p, 636)?;
    arany_valaszt(&mut p, 10)?;
    kijelol(&mut p)?;
    let (fx, fy, fw, fh) = p.festett_kep_doboz();
    let vagas = p.app.global::<VagasAllapot>();
    let jobb = fx + (vagas.get_sel_bal() + vagas.get_sel_szel()) * fw;
    let also = fy + (vagas.get_sel_felso() + vagas.get_sel_mag()) * fh;
    modositos_huzas(
        &mut p,
        Key::Shift,
        LogicalPosition::new(jobb, also),
        LogicalPosition::new(jobb + 20.0, also + 8.0),
    );
    let vagas = p.app.global::<VagasAllapot>();
    let shift_fogantyu_arany =
        f64::from(vagas.get_sel_szel()) * 320.0 / (f64::from(vagas.get_sel_mag()) * 240.0);
    assert!(
        (shift_fogantyu_arany - 1.6).abs() < 0.04,
        "a Shift ne váltsa le a kiválasztott 16:10 arányt sarokfogantyú húzásakor: {shift_fogantyu_arany}"
    );

    p.kattint(140.0, 377.0);
    p.varj("a módosítós fogantyú próbája törlődött", |p| {
        !p.app.global::<VagasAllapot>().get_sel_van()
    })?;
    arany_valaszt(&mut p, 10)?;
    for (modosito, vart) in [
        (Key::Shift, 4.0 / 3.0),
        (Key::Control, 16.0 / 9.0),
        (Key::Alt, 2.0),
    ] {
        let (x, y, w, h) = p.festett_kep_doboz();
        let kezd = LogicalPosition::new(x + w * 0.25, y + h * 0.25);
        let veg = LogicalPosition::new(x + w * 0.62, y + h * 0.60);
        modositos_huzas(&mut p, modosito, kezd, veg);
        let vagas = p.app.global::<VagasAllapot>();
        let arany =
            f64::from(vagas.get_sel_szel()) * 320.0 / (f64::from(vagas.get_sel_mag()) * 240.0);
        assert!(
            (arany - vart).abs() < 0.04,
            "{modosito:?} húzás közben {vart} arányt vártunk, ténylegesen {arany}"
        );
        p.kattint(140.0, 377.0);
        p.varj("az aránypróba kijelölése törlődött", |p| {
            !p.app.global::<VagasAllapot>().get_sel_van()
        })?;
        arany_valaszt(&mut p, 10)?;
    }
    Ok(())
}

#[test]
fn tdd580_vagas_nyil_modalis_ful_lista_es_enter_viselkedes() -> Result<(), String> {
    let (mut p, _alap, _, fotok) = proba("580-navigation", 3, false)?;
    vagas_megnyit(&mut p)?;
    p.kattint(118.0, 97.0);
    assert_eq!(
        p.app.global::<EffektAllapot>().get_ful(),
        0,
        "nyitott eszköznél a fül nem váltható"
    );
    assert!(p.app.get_nezo_nyitva());
    p.kattint(KOMBO.0, KOMBO.1);
    p.varj("a képarány-lista kinyílt", |p| {
        p.app.global::<VagasAllapot>().get_lista_nyitva()
    })?;
    meres(
        &mut p,
        "crop-aranylista",
        "picasapy-szerkeszto-vagas-lista.png",
        10,
        247,
        243,
        120,
    )?;
    let (kep_x, kep_y, kep_szel, kep_mag) = p.festett_kep_doboz();
    p.kattint(kep_x + kep_szel / 2.0, kep_y + kep_mag / 2.0);
    assert!(
        !p.app.global::<VagasAllapot>().get_lista_nyitva(),
        "kívülre kattintva záródjon a lista"
    );
    for (mag, valtozat) in [(631, "minusz5"), (641, "plusz5")] {
        ablakmagassag_allit(&mut p, mag)?;
        p.kattint(KOMBO.0, KOMBO.1);
        p.varj("a lista kinyílt eltérő ablakmagasságnál", |p| {
            p.app.global::<VagasAllapot>().get_lista_nyitva()
        })?;
        meres(
            &mut p,
            &format!("crop-aranylista-{valtozat}"),
            "picasapy-szerkeszto-vagas-lista.png",
            10,
            247,
            243,
            120,
        )?;
        let (kep_x, kep_y, kep_szel, kep_mag) = p.festett_kep_doboz();
        p.kattint(kep_x + kep_szel / 2.0, kep_y + kep_mag / 2.0);
        assert!(
            !p.app.global::<VagasAllapot>().get_lista_nyitva(),
            "eltérő ablakmagasságnál kívülre kattintva is záródjon a lista"
        );
    }
    p.kattint(KOMBO.0, KOMBO.1);
    p.varj("a lista újra kinyílt", |p| {
        p.app.global::<VagasAllapot>().get_lista_nyitva()
    })?;
    // a Shift lenyomása előtt görget: a Shift a kereket vízszintes görgetéssé tenné
    let feljebb = p.lista_gorget();
    let shift: SharedString = Key::Shift.into();
    p.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: shift.clone(),
    });
    assert!(p.app.global::<EffektAllapot>().get_shift());
    p.kattint(131.0, LISTA_ELSO_SOR + 20.0 * 14.0 - feljebb);
    p.varj("az egyéni arány párbeszéde megnyílt", |p| {
        p.app.global::<VagasAllapot>().get_parbeszed() == 1
    })?;
    p.app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: shift });
    assert!(
        !p.app.global::<EffektAllapot>().get_shift(),
        "modális párbeszéd alatt is törlődjön a felengedett Shift állapota"
    );
    p.billentyu(Key::RightArrow);
    assert_eq!(
        p.kezelo.allapot.borrow().nezett,
        Some(0),
        "a modális párbeszéd alatti billentyű nem lapozhat"
    );
    p.billentyu(Key::Escape);
    p.varj("a párbeszéd bezárult", |p| {
        p.app.global::<VagasAllapot>().get_parbeszed() == 0
    })?;
    assert_eq!(
        p.app.get_szerkeszto_allapot().aktiv_eszkoz,
        "crop",
        "a párbeszéd bezárásakor a Vágás maradjon nyitva"
    );
    kijelol(&mut p)?;
    p.billentyu(Key::RightArrow);
    assert_eq!(
        p.kezelo.allapot.borrow().nezett,
        Some(1),
        "a párbeszéd bezárása után azonnal visszatérjen a fő billentyűfókusz"
    );
    assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "crop");
    assert!(
        !p.app.global::<VagasAllapot>().get_sel_van(),
        "a lapozás után a régi kijelölés tűnjön el"
    );
    p.varj("a második kép betöltődött Vágásban", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
            && p.kezelo.szerkeszto.borrow().foto_ut() == Some(fotok[1].ut.as_path())
    })?;
    kijelol(&mut p)?;
    p.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Return.into(),
    });
    p.app.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Return.into(),
    });
    assert_eq!(p.kezelo.allapot.borrow().nezett, Some(2));
    assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "crop");
    assert!(
        !p.app.global::<VagasAllapot>().get_sel_van(),
        "lapozáskor a régi kép kijelölése azonnal tűnjön el"
    );
    p.varj("az utolsó kép betöltődött Vágásban", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
            && p.kezelo.szerkeszto.borrow().foto_ut() == Some(fotok[2].ut.as_path())
    })?;
    kijelol(&mut p)?;
    p.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Return.into(),
    });
    p.app.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Return.into(),
    });
    assert!(
        p.app.get_nezo_nyitva(),
        "az utolsó képen a numerikus Enter ne zárja be a nézőt"
    );
    assert_eq!(p.kezelo.allapot.borrow().nezett, Some(2));
    assert_eq!(
        p.app.get_szerkeszto_allapot().aktiv_eszkoz,
        "crop",
        "az utolsó képen a Vágás maradjon nyitva"
    );
    assert!(
        !p.app.global::<VagasAllapot>().get_sel_van(),
        "az utolsó képen az Enter alkalmazza a vágást, de törölje a fogantyúkat"
    );
    assert!(
        p.kezelo.szerkeszto.borrow().hatalyos_crop().is_some(),
        "az utolsó képen az Enter tényleg alkalmazza a vágást"
    );
    assert_eq!(
        p.kezelo.szerkeszto.borrow().foto_ut(),
        Some(fotok[2].ut.as_path()),
        "az utolsó képen az Enter ne lapozzon el"
    );

    p.kattint(192.0, 413.0);
    p.varj("a Vágás bezárult", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
    })?;
    p.kattint(140.0, 152.0);
    p.varj("a Kiegyenesítés megnyílt", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "tilt"
    })?;
    p.billentyu(Key::LeftArrow);
    assert_eq!(
        p.kezelo.allapot.borrow().nezett,
        Some(1),
        "Kiegyenesítés közben a nyíl zárjon és lapozzon"
    );
    assert!(p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty());

    p.kattint(25.0, 97.0);
    p.varj("visszaváltott a Vágás fülre az ellenpróbához", |p| {
        p.app.global::<EffektAllapot>().get_ful() == 0
    })?;
    // a csempe a lapozott kép betöltéséig letiltott, a korai kattintás elveszne
    p.varj("a lapozott kép szerkeszthető", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
            && p.kezelo.szerkeszto.borrow().foto_ut() == Some(fotok[1].ut.as_path())
    })?;
    p.kattint(59.0, 152.0);
    p.varj("a Vágás megnyílt a fül ellenpróbájához", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
    })?;
    p.kattint(118.0, 97.0);
    assert_eq!(p.app.global::<EffektAllapot>().get_ful(), 0);
    p.kattint(192.0, 413.0);
    p.varj("a fül ellenpróbájához a Vágás bezárult", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
    })?;
    p.kattint(118.0, 97.0);
    assert_eq!(
        p.app.global::<EffektAllapot>().get_ful(),
        2,
        "ugyanaz a tab2 kattintás zárt eszköznél váltson fület"
    );
    p.kattint(25.0, 97.0);
    p.varj("visszaváltott a Vágás fülre", |p| {
        p.app.global::<EffektAllapot>().get_ful() == 0
    })?;
    p.kattint(59.0, 152.0);
    p.varj("a Vágás újra megnyílt a fejlécméréshez", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
    })?;
    p.kattint(KOMBO.0, KOMBO.1);
    p.varj(
        "az egyéni aránylista megnyílt a fejlécméréshez",
        |p| p.app.global::<VagasAllapot>().get_lista_nyitva(),
    )?;
    // A cím ott mérhető, ahol a PicasaPyban is látszik: magas ablakban a hisztogramdoboz és
    // az eszközterület alsó vágása is alatta marad.
    ablakmagassag_allit(&mut p, 880)?;
    meres(
        &mut p,
        "crop-egyeni-aranyok-fejlec",
        "picasapy-szerkeszto-vagas-egyeni-lista.png",
        10,
        507,
        260,
        20,
    )?;
    // Rövid ablakban a PicasaPy a listát a panel alja fölött 42 képponttal levágja: a cím nem
    // látszik, a lista nem rajzol a hisztogramdoboz alá és a kék sávra. A sáv az ablak aljához
    // igazodik: a doboz alsó széle, a panel alja és a kék sáv első két sora van benne.
    for magassag in [631, 636, 641] {
        ablakmagassag_allit(&mut p, magassag)?;
        meres(
            &mut p,
            &format!("crop-lista-also-vagas-{magassag}"),
            &format!("picasapy-szerkeszto-vagas-egyeni-lista-888x{magassag}.png"),
            10,
            magassag - 123,
            260,
            20,
        )?;
    }
    Ok(())
}

#[test]
fn tdd580_picasa_ini_arcai_a_valodi_vagas_javaslatba_kerulnek() -> Result<(), String> {
    let (mut p, alap, _, fotok) = proba("580-picasa-ini-faces", 1, false)?;
    let album = alap.0.join("album");
    std::fs::write(
        album.join(".picasa.ini"),
        "[masik-kep.png]\nfaces=rect64(2000200060008000)\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        album.join("Picasa.ini"),
        "[kep-0.png]\nfaces=rect64(2000200060008000)\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    vagas_megnyit(&mut p)?;
    let faces = crate::szerkeszto_vagas::ini_arcok_olvasasa(&album.join("Picasa.ini"), "kep-0.png");
    assert!(
        !faces.is_empty(),
        "a Picasa.ini fallback arcai beolvashatók"
    );
    let foto = &fotok[0];
    let kep = image::open(&foto.ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let arc_nelkul = crate::vagas_javaslat::vagas_javaslatok(&kep, &[], 0.0);
    let regi_fajlos = crate::vagas_javaslat::vagas_javaslatok(&kep, &faces, 0.0);
    let tenyleges = p.app.global::<VagasAllapot>().get_javaslatok();
    assert_eq!(tenyleges.row_count(), 3);
    assert!(
        (tenyleges.row_data(0).ok_or("nincs első javaslat")?.bal - arc_nelkul[0].keret.bal as f32)
            .abs()
            < 0.002,
        "meglévő .picasa.ini mellett a Picasa.ini arcai nem módosíthatják a javaslatot"
    );
    assert!(
        (regi_fajlos[0].keret.bal - arc_nelkul[0].keret.bal).abs() > 0.01,
        "a Picasa.ini próbaarca ténylegesen módosítaná a javaslatot"
    );
    Ok(())
}

#[path = "szerkeszto_vagas_580_picasa_ini_tesztek.rs"]
mod picasa_ini_tesztek;

#[path = "szerkeszto_vagas_580_forgatas_tesztek.rs"]
mod forgatas_tesztek;

#[path = "szerkeszto_vagas_580_szelso_kep_tesztek.rs"]
mod szelso_kep_tesztek;
