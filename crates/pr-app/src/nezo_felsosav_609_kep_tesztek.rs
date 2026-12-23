//! A #609 felső sávjának PicasaPy képpróbái.

use super::*;

const ABLAKOK: [(u32, u32); 3] = [(800, 295), (1000, 410), (1280, 550)];
const MAGASSAGOK: [u32; 3] = [675, 680, 685];

fn referencia(szel: u32) -> Result<RgbImage, String> {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(&format!(
        "picasapy-nezo-felsosav-609/picasapy-{szel}.png"
    ))?;
    image::open(ut)
        .map_err(|hiba| hiba.to_string())
        .map(|kep| kep.into_rgb8())
}

pub(super) fn referencia_resz(nev: &str) -> Result<RgbImage, String> {
    let ut =
        crate::kepernyokep::picasapy_referencia_fajl(&format!("picasapy-nezo-felsosav-609/{nev}"))?;
    image::open(ut)
        .map_err(|hiba| hiba.to_string())
        .map(|kep| kep.into_rgb8())
}

fn nyil_ikon_pixel_db(kep: &RgbImage, x: u32, y: u32) -> usize {
    (y + 8..y + 23)
        .flat_map(|py| (x + 8..x + 22).map(move |px| (px, py)))
        .filter(|&(px, py)| {
            kep.get_pixel(px, py)
                .0
                .iter()
                .all(|csatorna| (70..=130).contains(csatorna))
        })
        .count()
}

fn sotet_pixel_db(kep: &RgbImage) -> usize {
    kep.pixels()
        .filter(|pixel| pixel.0.iter().all(|csatorna| *csatorna < 180))
        .count()
}

fn felsosav_proba(alap: crate::kepernyokep::racs_tesztek::TesztMappa) -> Result<(), String> {
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    crate::kepernyokep::racs_tesztek::keptar_ir(&keptar, &gyorstar)?;
    let album = keptar.join("2024-nyar");
    let fotok: Vec<Foto> = (0..5)
        .map(|sorszam| {
            let ut = album.join(format!("kep-{sorszam}.jpg"));
            let meret = std::fs::metadata(&ut)
                .map_err(|hiba| format!("{}: {hiba}", ut.display()))?
                .len();
            Ok(Foto {
                ut,
                meret,
                mtime_ns: 0,
            })
        })
        .collect::<Result<_, String>>()?;

    let mut proba = Proba::uj(&album, &fotok)?;
    munkasok::indit_belyegkep_szalak(
        1,
        &proba.kezelo.munkak,
        proba.kezelo.eredmeny_kuldo(),
        &gyorstar,
    );
    let _ = proba.rajzol();
    let racs_szel = 1000.0 - 278.0;
    let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
    proba.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
    if !proba.app.get_nezo_nyitva() {
        return Err("a rács dupla kattintása nem nyitotta meg a képnézőt".to_owned());
    }
    proba.varj("az első kép betöltése", |proba| {
        proba.kezelo.allapot.borrow().nezett == Some(0)
            && proba.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    proba.varj("a filmszalag szomszédos bélyegképei", |proba| {
        let cellak = proba.app.get_nezo_filmszalag();
        cellak.row_count() == 7
            && (0..cellak.row_count()).all(|i| {
                cellak
                    .row_data(i)
                    .is_some_and(|cella| cella.id < 0 || cella.van)
            })
    })?;

    let mut hibak = Vec::new();
    let mut kimenet = std::io::stdout();
    for (szel, x) in ABLAKOK {
        let py = referencia(szel)?;
        for magassag in MAGASSAGOK {
            proba.ablak.set_size(PhysicalSize::new(szel, magassag));
            let pr = proba.rajzol();
            let pr_sav = image::imageops::crop_imm(&pr, x, 36, 497, 31).to_image();
            let py_sav = image::imageops::crop_imm(&py, x, 36, 497, 31).to_image();
            let elteres = kepek_osszevetese(&pr_sav, &py_sav, 64)?;
            let sor = format!(
                "FELULETHUSEG: nezo-felsosav-{szel}-{magassag} terulet={x},36,497x31 kuszob=64 eltero={}/{}\n",
                elteres.eltero_pixel, elteres.osszes_pixel
            );
            kimenet
                .write_all(sor.as_bytes())
                .map_err(|hiba| hiba.to_string())?;
            if elteres.eltero_arany() >= 0.05 {
                hibak.push(format!(
                    "{szel}x{magassag}: {}/{} ({:.2}%)",
                    elteres.eltero_pixel,
                    elteres.osszes_pixel,
                    elteres.eltero_arany() * 100.0
                ));
            }
            if szel == 1000 && magassag == 680 {
                // a letiltott AB és AA halvány rajza 64-es küszöbön eltűnhet észrevétlenül,
                // ezért ott 16-os küszöb is mér, és a rontás-próba ugyanazon a küszöbön fut
                for (nev, terulet, py_terulet, py_fajl, szoros) in [
                    ("teljes-sav", (0, 29, 1000, 46), (0, 29, 1000, 46), None, 64),
                    ("vissza-gomb", (8, 35, 118, 34), (8, 35, 118, 34), None, 64),
                    (
                        "belyegkepsor",
                        (533, 38, 214, 28),
                        (533, 38, 214, 28),
                        None,
                        64,
                    ),
                    ("lejatszas", (410, 37, 83, 29), (410, 37, 83, 29), None, 64),
                    ("nezet-egy", (793, 41, 38, 22), (793, 41, 38, 22), None, 64),
                    (
                        "nezet-ab",
                        (831, 41, 38, 22),
                        (0, 0, 38, 22),
                        Some("picasapy-nezo-nezet-ab-letiltva.png"),
                        16,
                    ),
                    (
                        "nezet-aa",
                        (869, 41, 38, 22),
                        (0, 0, 38, 22),
                        Some("picasapy-nezo-nezet-aa-letiltva.png"),
                        16,
                    ),
                ] {
                    let (x, y, resz_szel, resz_mag) = terulet;
                    let py_resz = if let Some(fajl) = py_fajl {
                        referencia_resz(fajl)?
                    } else {
                        let (py_x, py_y, _, _) = py_terulet;
                        image::imageops::crop_imm(&py, py_x, py_y, resz_szel, resz_mag).to_image()
                    };
                    let pr_resz =
                        image::imageops::crop_imm(&pr, x, y, resz_szel, resz_mag).to_image();
                    let mut kuszobok = vec![64];
                    if szoros < 64 {
                        kuszobok.push(szoros);
                    }
                    for kuszob in kuszobok {
                        let elteres = kepek_osszevetese(&pr_resz, &py_resz, kuszob)?;
                        kimenet
                            .write_all(
                                format!(
                                    "FELULETHUSEG: nezo-felsosav-{nev} terulet={x},{y},{resz_szel}x{resz_mag} kuszob={kuszob} eltero={}/{}\n",
                                    elteres.eltero_pixel, elteres.osszes_pixel
                                )
                                .as_bytes(),
                            )
                            .map_err(|hiba| hiba.to_string())?;
                        if elteres.eltero_arany() >= 0.05 {
                            hibak.push(format!(
                                "{nev} {kuszob}-es küszöbön: {}/{} ({:.2}%)",
                                elteres.eltero_pixel,
                                elteres.osszes_pixel,
                                elteres.eltero_arany() * 100.0
                            ));
                        }
                    }
                    if nev.starts_with("nezet-") && sotet_pixel_db(&pr_resz) == 0 {
                        hibak.push(format!("{nev}: a betűjel nem rajzolódik ki"));
                    }
                    let mut rontott = pr.clone();
                    for py in y..y + resz_mag {
                        for px in x..x + resz_szel {
                            rontott.put_pixel(px, py, Rgb([226, 226, 226]));
                        }
                    }
                    let rontott_resz =
                        image::imageops::crop_imm(&rontott, x, y, resz_szel, resz_mag).to_image();
                    let rontas = kepek_osszevetese(&rontott_resz, &py_resz, szoros)?;
                    kimenet
                        .write_all(
                            format!(
                                "FELULETHUSEG-RONTAS: nezo-felsosav-{nev} kuszob={szoros} eltero={}/{}\n",
                                rontas.eltero_pixel, rontas.osszes_pixel
                            )
                            .as_bytes(),
                        )
                        .map_err(|hiba| hiba.to_string())?;
                    if rontas.eltero_arany() < 0.05 {
                        hibak.push(format!(
                            "a {nev} elem eltüntetése nem piros {szoros}-es küszöbbel: {}/{}",
                            rontas.eltero_pixel, rontas.osszes_pixel
                        ));
                    }
                }
                let ab = image::imageops::crop_imm(&pr, 831, 41, 38, 22).to_image();
                let aa = image::imageops::crop_imm(&pr, 869, 41, 38, 22).to_image();
                // a két saját gombunk egymáshoz mérve: a halvány betű 16-os küszöbön látszik
                let ab_aa = kepek_osszevetese(&ab, &aa, 16)?;
                kimenet
                    .write_all(
                        format!(
                            "JELKULONBSEG: nezet-ab és nezet-aa kuszob=16 eltero={}/{}\n",
                            ab_aa.eltero_pixel, ab_aa.osszes_pixel
                        )
                        .as_bytes(),
                    )
                    .map_err(|hiba| hiba.to_string())?;
                if ab_aa.eltero_pixel < 8 {
                    hibak.push("az AB és az AA jelölés nem különböztethető meg".to_owned());
                }

                for (nev, terulet) in [
                    ("elozo", (498, 36, 30, 31)),
                    ("kovetkezo", (752, 36, 30, 31)),
                ] {
                    let (x, y, resz_szel, resz_mag) = terulet;
                    let py_resz =
                        image::imageops::crop_imm(&py, x, y, resz_szel, resz_mag).to_image();
                    let pr_resz =
                        image::imageops::crop_imm(&pr, x, y, resz_szel, resz_mag).to_image();
                    let elteres = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
                    kimenet
                        .write_all(
                            format!(
                                "FELULETHUSEG: nezo-felsosav-{nev} terulet={x},{y},{resz_szel}x{resz_mag} kuszob=64 eltero={}/{}\n",
                                elteres.eltero_pixel, elteres.osszes_pixel
                            )
                            .as_bytes(),
                        )
                        .map_err(|hiba| hiba.to_string())?;
                    if elteres.eltero_arany() >= 0.05 {
                        hibak.push(format!(
                            "{nev}: {}/{} ({:.2}%)",
                            elteres.eltero_pixel,
                            elteres.osszes_pixel,
                            elteres.eltero_arany() * 100.0
                        ));
                    }

                    if nev == "kovetkezo" {
                        let ikon = (x + 8, y + 8, 14, 15);
                        let (ikon_x, ikon_y, ikon_szel, ikon_mag) = ikon;
                        let mut rontott = pr.clone();
                        for py in ikon_y..ikon_y + ikon_mag {
                            for px in ikon_x..ikon_x + ikon_szel {
                                rontott.put_pixel(px, py, Rgb([226, 226, 226]));
                            }
                        }
                        let rontott_nyil =
                            image::imageops::crop_imm(&rontott, x, y, resz_szel, resz_mag)
                                .to_image();
                        let rontas = kepek_osszevetese(&rontott_nyil, &py_resz, 64)?;
                        kimenet
                            .write_all(
                                format!(
                                    "FELULETHUSEG-RONTAS: nezo-felsosav-{nev} terulet={x},{y},{resz_szel}x{resz_mag} kuszob=64 eltero={}/{}\n",
                                    rontas.eltero_pixel, rontas.osszes_pixel
                                )
                                .as_bytes(),
                            )
                            .map_err(|hiba| hiba.to_string())?;
                        if rontas.eltero_arany() < 0.05 {
                            hibak.push(format!(
                                "a {nev} elem eltüntetése nem piros: {}/{}",
                                rontas.eltero_pixel, rontas.osszes_pixel
                            ));
                        }
                    }
                    if nev == "elozo" {
                        let (ikon_x, ikon_y, ikon_szel, ikon_mag) = (x + 8, y + 8, 14, 15);
                        let py_ikon =
                            image::imageops::crop_imm(&py, ikon_x, ikon_y, ikon_szel, ikon_mag)
                                .to_image();
                        let pr_ikon =
                            image::imageops::crop_imm(&pr, ikon_x, ikon_y, ikon_szel, ikon_mag)
                                .to_image();
                        let szigoru = kepek_osszevetese(&pr_ikon, &py_ikon, 16)?;
                        kimenet
                            .write_all(
                                format!(
                                    "FELULETHUSEG: nezo-felsosav-elozo-letiltva-icon terulet={ikon_x},{ikon_y},{ikon_szel}x{ikon_mag} kuszob=16 eltero={}/{}\n",
                                    szigoru.eltero_pixel, szigoru.osszes_pixel
                                )
                                .as_bytes(),
                            )
                            .map_err(|hiba| hiba.to_string())?;
                        if szigoru.eltero_arany() >= 0.05 {
                            hibak.push(format!(
                                "a letiltott előző nyíl színe eltér a PicasaPy-tól: {}/{} ({:.2}%)",
                                szigoru.eltero_pixel,
                                szigoru.osszes_pixel,
                                szigoru.eltero_arany() * 100.0
                            ));
                        }
                    }
                    if nev == "kovetkezo" && nyil_ikon_pixel_db(&pr, x, y) < 48 {
                        hibak.push(format!(
                            "a {nev} nyíl rajza nem éri el a PicasaPy sötét képpontjainak számát: {}",
                            nyil_ikon_pixel_db(&pr, x, y)
                        ));
                    }
                }
            }
        }
    }
    proba.ablak.set_size(PhysicalSize::new(1000, 680));
    proba.kattint(767.0, 52.0);
    proba.varj("a korábbi nyíl engedélyezése", |proba| {
        proba.kezelo.allapot.borrow().nezett == Some(1)
    })?;
    let elozo_pr = image::imageops::crop_imm(&proba.rajzol(), 498, 36, 30, 31).to_image();
    let elozo_py = referencia_resz("picasapy-nezo-elozo-engedelyezett.png")?;
    let elozo_py = image::imageops::crop_imm(&elozo_py, 0, 0, 30, 31).to_image();
    let elozo_elteres = kepek_osszevetese(&elozo_pr, &elozo_py, 64)?;
    kimenet
        .write_all(
            format!(
                "FELULETHUSEG: nezo-felsosav-elozo-engedelyezett terulet=498,36,30x31 kuszob=64 eltero={}/{}\n",
                elozo_elteres.eltero_pixel, elozo_elteres.osszes_pixel
            )
            .as_bytes(),
        )
        .map_err(|hiba| hiba.to_string())?;
    if elozo_elteres.eltero_arany() >= 0.05 {
        hibak.push(format!(
            "engedélyezett előző nyíl: {}/{} ({:.2}%)",
            elozo_elteres.eltero_pixel,
            elozo_elteres.osszes_pixel,
            elozo_elteres.eltero_arany() * 100.0
        ));
    }
    let ikon_x = 506;
    let ikon_y = 44;
    let mut rontott = proba.rajzol();
    for y in ikon_y..ikon_y + 15 {
        for x in ikon_x..ikon_x + 14 {
            rontott.put_pixel(x, y, Rgb([226, 226, 226]));
        }
    }
    let rontott_nyil = image::imageops::crop_imm(&rontott, 498, 36, 30, 31).to_image();
    let rontas = kepek_osszevetese(&rontott_nyil, &elozo_py, 64)?;
    kimenet
        .write_all(
            format!(
                "FELULETHUSEG-RONTAS: nezo-felsosav-elozo terulet=498,36,30x31 kuszob=64 eltero={}/{}\n",
                rontas.eltero_pixel, rontas.osszes_pixel
            )
            .as_bytes(),
        )
        .map_err(|hiba| hiba.to_string())?;
    if rontas.eltero_arany() < 0.05 {
        hibak.push(format!(
            "az engedélyezett előző nyíl eltüntetése nem piros: {}/{}",
            rontas.eltero_pixel, rontas.osszes_pixel
        ));
    }
    proba.kattint(513.0, 52.0);
    proba.varj("visszalépés az első képhez", |proba| {
        proba.kezelo.allapot.borrow().nezett == Some(0)
    })?;
    if hibak.is_empty() {
        proba.ablak.set_size(PhysicalSize::new(1000, 680));
        let _ = proba.rajzol();
        proba.kattint(513.0, 52.0);
        if proba.kezelo.allapot.borrow().nezett != Some(0) {
            return Err("a letiltott előző nyíl elmozdította az első képet".to_owned());
        }
        proba.kattint(767.0, 52.0);
        proba.varj("a következő nyíl lapozása", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(1)
        })?;
        proba.kattint(609.0, 52.0);
        proba.varj("a bélyegképről megnyitott kép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(0)
        })?;
        proba.kattint(767.0, 52.0);
        proba.varj("a Lejátszás előtt kiválasztott kép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(1)
        })?;
        for id in 2..=4 {
            proba.kattint(767.0, 52.0);
            proba.varj("a következő kép megnyitása", |proba| {
                proba.kezelo.allapot.borrow().nezett == Some(id)
            })?;
        }
        proba.kattint(767.0, 52.0);
        if proba.kezelo.allapot.borrow().nezett != Some(4) {
            return Err("a letiltott következő nyíl elmozdította az utolsó képet".to_owned());
        }
        proba.kattint(451.0, 52.0);
        proba.varj("a diavetítés a nézett képtől indul", |proba| {
            let dia = proba.app.global::<crate::DiavetitesAllapot>();
            dia.get_nyitva() && dia.get_aktualis_index() == 4
        })?;
        proba
            .app
            .global::<crate::DiavetitesAllapot>()
            .invoke_kilepes();
        Ok(())
    } else {
        Err(format!(
            "a felső sáv eltérése meghaladja az 5%-ot: {}",
            hibak.join(", ")
        ))
    }
}

#[test]
fn tdd609_a_nezo_felsosavja_a_picasapy_kepehez_egyezik() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("609-felsosav")?;
    nagy_vermu_proba(move || felsosav_proba(alap))
}

pub(super) fn egeret_mozgat(proba: &Proba, x: f32, y: f32) {
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(x, y),
        });
}

pub(super) fn egeret_lenyom(proba: &Proba, x: f32, y: f32) {
    let hely = slint::LogicalPosition::new(x, y);
    let ablak = proba.app.window();
    ablak.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(slint::platform::WindowEvent::PointerPressed {
        position: hely,
        button: slint::platform::PointerEventButton::Left,
    });
}

pub(super) fn egeret_felenged(proba: &Proba, x: f32, y: f32) {
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::PointerReleased {
            position: slint::LogicalPosition::new(x, y),
            button: slint::platform::PointerEventButton::Left,
        });
}

#[test]
fn a_felsosav_aktiv_gombjai_picasapy_hover_es_pressed_visszajelzest_adnak() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-gomb-visszajelzes")?;
        pad.proba.ablak.set_size(PhysicalSize::new(1000, 675));
        let menu_y = pad.proba.app.global::<crate::MenuAllapot>().get_magassag();
        let ablak_szel = pad.proba.ablak.size().width as f32;
        let nav_x = (ablak_szel / 2.0 - 90.0).min(ablak_szel - 505.0).max(138.0);
        let gomb_y = menu_y + 22.0;

        let letiltott_elozo_pixel = *pad
            .proba
            .rajzol()
            .get_pixel((nav_x + 92.0) as u32, (menu_y + 16.0) as u32);
        egeret_lenyom(&pad.proba, nav_x + 103.0, gomb_y);
        let letiltott_elozo_nyomva = *pad
            .proba
            .rajzol()
            .get_pixel((nav_x + 92.0) as u32, (menu_y + 16.0) as u32);
        assert_eq!(
            letiltott_elozo_nyomva, letiltott_elozo_pixel,
            "a letiltott előző nyíl lenyomáskor se kapjon aktív hátteret",
        );
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(0));
        egeret_felenged(&pad.proba, nav_x + 103.0, gomb_y);

        egeret_mozgat(&pad.proba, nav_x + 41.0, gomb_y);
        let hover = pad.proba.rajzol();
        assert_eq!(
            *hover.get_pixel((nav_x + 5.0) as u32, (menu_y + 9.0) as u32),
            Rgb([214, 214, 214]),
            "a Lejátszás felső hover-sora a PicasaPy #d6d6d6 árnyéka",
        );
        egeret_lenyom(&pad.proba, nav_x + 41.0, gomb_y);
        let nyomva = pad.proba.rajzol();
        let meleg = nyomva
            .get_pixel((nav_x + 5.0) as u32, (menu_y + 17.0) as u32)
            .0;
        assert!(
            meleg[0] > meleg[2] + 4,
            "a Lejátszás lenyomott gradiense meleg, PicasaPy-színű legyen: {meleg:?}",
        );
        egeret_felenged(&pad.proba, nav_x + 41.0, gomb_y);
        pad.proba
            .app
            .global::<crate::DiavetitesAllapot>()
            .invoke_kilepes();

        pad.kovetkezo(1)?;
        egeret_mozgat(&pad.proba, 10.0, 100.0);
        let kovetkezo_sark_alap = *pad
            .proba
            .rajzol()
            .get_pixel((nav_x + 350.0) as u32, (menu_y + 8.0) as u32);
        egeret_mozgat(&pad.proba, nav_x + 350.0, gomb_y);
        let kovetkezo_hover = pad.proba.rajzol();
        assert_eq!(
            *kovetkezo_hover.get_pixel((nav_x + 350.0) as u32, (menu_y + 8.0) as u32),
            kovetkezo_sark_alap,
            "a következő nyíl rámutatáskor ne kapjon PicasaPy-tól eltérő hover-sávot",
        );
        let kovetkezo_korong =
            *kovetkezo_hover.get_pixel((nav_x + 367.0) as u32, (menu_y + 22.0) as u32);
        egeret_lenyom(&pad.proba, nav_x + 357.0, gomb_y);
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(2),
            "a következő nyíl lenyomása azonnal a következő képre lépjen",
        );
        let kovetkezo_korong_nyomva = *pad
            .proba
            .rajzol()
            .get_pixel((nav_x + 367.0) as u32, (menu_y + 22.0) as u32);
        assert_eq!(kovetkezo_korong, Rgb([220, 220, 220]));
        assert_eq!(
            kovetkezo_korong_nyomva, kovetkezo_korong,
            "a PicasaPy nyílkorong lenyomáskor se sötétedjen",
        );
        egeret_felenged(&pad.proba, nav_x + 357.0, gomb_y);

        egeret_mozgat(&pad.proba, 10.0, 100.0);
        let elozo_sark_alap = *pad
            .proba
            .rajzol()
            .get_pixel((nav_x + 96.0) as u32, (menu_y + 8.0) as u32);
        egeret_mozgat(&pad.proba, nav_x + 103.0, gomb_y);
        let elozo_hover = pad.proba.rajzol();
        assert_eq!(
            *elozo_hover.get_pixel((nav_x + 96.0) as u32, (menu_y + 8.0) as u32),
            elozo_sark_alap,
            "az előző nyíl rámutatáskor ne kapjon PicasaPy-tól eltérő hover-sávot",
        );
        let elozo_korong = *elozo_hover.get_pixel((nav_x + 93.0) as u32, (menu_y + 22.0) as u32);
        egeret_lenyom(&pad.proba, nav_x + 103.0, gomb_y);
        let elozo_korong_nyomva = *pad
            .proba
            .rajzol()
            .get_pixel((nav_x + 93.0) as u32, (menu_y + 22.0) as u32);
        assert_eq!(elozo_korong, Rgb([220, 220, 220]));
        assert_eq!(
            elozo_korong_nyomva, elozo_korong,
            "a PicasaPy előző nyílkorongja lenyomáskor se sötétedjen",
        );
        egeret_felenged(&pad.proba, nav_x + 103.0, gomb_y);

        egeret_mozgat(&pad.proba, nav_x + 440.0, menu_y + 23.0);
        let tiltott_hover = pad.proba.rajzol();
        let tiltott_hatter = tiltott_hover
            .get_pixel((nav_x + 422.0) as u32, (menu_y + 23.0) as u32)
            .0;
        assert!(
            tiltott_hatter[0] < 226,
            "a letiltott AB gomb rámutatáskor a PicasaPy szegmenshátterét mutassa: {tiltott_hatter:?}",
        );
        let kep_index = pad.proba.kezelo.allapot.borrow().nezett;
        egeret_lenyom(&pad.proba, nav_x + 440.0, menu_y + 23.0);
        egeret_felenged(&pad.proba, nav_x + 440.0, menu_y + 23.0);
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            kep_index,
            "a letiltott kétképes mód kattintása ne lapozzon",
        );
        for magassag in [675, 680, 685] {
            pad.proba.ablak.set_size(PhysicalSize::new(1000, magassag));
            let menu_y = pad.proba.app.global::<crate::MenuAllapot>().get_magassag();
            let nyugalmi = *pad
                .proba
                .rajzol()
                .get_pixel((nav_x + 387.0) as u32, (menu_y + 23.0) as u32);
            egeret_lenyom(&pad.proba, nav_x + 402.0, menu_y + 23.0);
            let lenyomott = *pad
                .proba
                .rajzol()
                .get_pixel((nav_x + 387.0) as u32, (menu_y + 23.0) as u32);
            assert!(
                lenyomott[0] + 20 < nyugalmi[0],
                "{magassag}px magas ablakban az egyképes gomb nyomott rétege sötétítsen: nyugalmi={nyugalmi:?}, lenyomott={lenyomott:?}",
            );
            egeret_felenged(&pad.proba, nav_x + 402.0, menu_y + 23.0);
        }
        Ok(())
    })
}
