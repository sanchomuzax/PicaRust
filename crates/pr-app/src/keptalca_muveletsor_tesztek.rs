//! A képtálca kimeneti gombsorának felületi próbái (#445): helyek, „További...” menü,
//! eszköztipp és a PicasaPy képével való összevetés. Minden elvárt szám a futó PicasaPy mérése
//! (`tests/keptalca_muveletsor_picasapy.py`); a próbák csak a kirajzolt képpontokat nézik és
//! valódi egér- és billentyűeseményeket küldenek.

use super::Proba;
use image::{imageops, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAGAS: u32 = 680;
/// A kimeneti gombok teteje 680 px magas ablakban.
const GOMB_TETEJE: u32 = 635;
const HATTER: [u8; 3] = [248, 248, 248];

/// `szélesség|gombok bal széle|elválasztó vonalak|a menü rejtett tételei` (PicasaPy-mérés).
const PICASAPY_TORESPONTOK: &str = "400|287 342||5
480|316 371 426||4
500|324 379 434||4
560|345 400 455 510||3
600|360 415 470 525 580||2
620|367 422 477 532 587||2
621|368 423 478 533 588||2
640|375 430 485 540 595||2
670|386 441 496 551 606||2
675|387 442 497 552 607||2
676|388 443 498 553 608 663||0
700|397 452 507 562 617 672||0
763|419 474 529 584 639 694||0
900|470 525 580 635 690 745||0
935|482 537 592 647 702 757||0
936|483 538 593 648 758 813|730 895|0
1000|506 561 616 671 781 836|753 918|0
1108|545 600 655 710 820 875|792 957|0
1109|546 601 656 711 766 821 931 986|903 1068|0
1200|579 634 689 744 799 854 964 1019|936 1101|0
1400|652 707 762 817 872 927 1037 1092|1009 1174|0";

struct Toresepont {
    szelesseg: u32,
    gombok: Vec<u32>,
    vonalak: Vec<u32>,
    rejtett: u32,
}

fn toresepontok() -> Result<Vec<Toresepont>, String> {
    let szamok = |resz: &str| -> Result<Vec<u32>, String> {
        resz.split_whitespace()
            .map(|szam| szam.parse::<u32>().map_err(|h| h.to_string()))
            .collect()
    };
    PICASAPY_TORESPONTOK
        .lines()
        .map(|sor| {
            let mezok: Vec<&str> = sor.split('|').collect();
            let [szelesseg, gombok, vonalak, rejtett] = mezok.as_slice() else {
                return Err(format!("hibás töréspont-sor: {sor}"));
            };
            Ok(Toresepont {
                szelesseg: szelesseg.parse().map_err(|_| format!("hibás: {sor}"))?,
                gombok: szamok(gombok)?,
                vonalak: szamok(vonalak)?,
                rejtett: rejtett.parse().map_err(|_| format!("hibás: {sor}"))?,
            })
        })
        .collect()
}

fn rajz(proba: &Proba, szelesseg: u32) -> Result<RgbImage, String> {
    proba.ablak.set_size(PhysicalSize::new(szelesseg, MAGAS));
    let mut puffer = vec![Rgb8Pixel::default(); (szelesseg * MAGAS) as usize];
    slint::platform::update_timers_and_animations();
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szelesseg as usize);
    });
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(szelesseg, MAGAS, nyers)
        .ok_or_else(|| "a kirajzolt puffer mérete nem egyezik a képével".to_string())
}

fn mutato(proba: &Proba, x: f32, y: f32) {
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
}

fn kattint(proba: &Proba, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    mutato(proba, x, y);
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
    slint::platform::update_timers_and_animations();
}

fn esc(proba: &Proba) {
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Escape.into(),
    });
    slint::platform::update_timers_and_animations();
}

/// A 670 px széles ablakban a „További...” gomb közepe (PicasaPy: 606..659 x 635..671).
const TOVABBI_670: (f32, f32) = (632.0, 653.0);

/// A menü nyitva van-e 670 px-en: a bal szegélye a menü helyén az állapotsor kékje helyett áll.
fn menu_nyitva(kep: &RgbImage) -> bool {
    kep.get_pixel(606, 580).0[0].abs_diff(86) > 40
}

/// A vízszintes képsor háttértől eltérő futamai `(kezdet, hossz)` alakban.
fn futamok(kep: &RgbImage, y: u32, tol: u32) -> Vec<(u32, u32)> {
    let mut futamok: Vec<(u32, u32)> = Vec::new();
    for x in tol..kep.width() {
        if kep.get_pixel(x, y).0 == HATTER {
            continue;
        }
        match futamok.last_mut() {
            Some((eleje, hossz)) if *eleje + *hossz == x => *hossz += 1,
            _ => futamok.push((x, 1)),
        }
    }
    futamok
}

/// A két kép eltérő képpontjainak befoglalója `(x0, y0, x1, y1)` a megadott sor fölött.
fn valtozas_felett(elotte: &RgbImage, utana: &RgbImage, y_hatar: u32) -> Option<[u32; 4]> {
    let mut befoglalo: Option<[u32; 4]> = None;
    for y in 0..y_hatar {
        for x in 0..elotte.width() {
            if elotte.get_pixel(x, y) != utana.get_pixel(x, y) {
                let [x0, y0, x1, y1] = befoglalo.unwrap_or([x, y, x, y]);
                befoglalo = Some([x0.min(x), y0.min(y), x1.max(x), y1.max(y)]);
            }
        }
    }
    befoglalo
}

#[test]
fn a_gombsor_helyei_a_picasapy_toresponttablaja_szerint() -> Result<(), String> {
    let proba = Proba::uj(MAGAS)?;
    let mut hibak = Vec::new();
    for pont in toresepontok()? {
        let kep = rajz(&proba, pont.szelesseg)?;
        // a keskeny ablakban az utolsó gomb kilóg a jobb szélen, a PicasaPy-ban is
        let mut vart: Vec<(u32, u32)> = pont
            .gombok
            .iter()
            .map(|&x| (x, 53.min(pont.szelesseg - x)))
            .collect();
        vart.extend(pont.vonalak.iter().map(|&x| (x, 2)));
        vart.sort_unstable();
        let kapott = futamok(&kep, GOMB_TETEJE + 15, vart[0].0 - 4);
        if kapott != vart {
            hibak.push(format!(
                "{}: várt {vart:?}, kapott {kapott:?}",
                pont.szelesseg
            ));
        }
    }
    assert!(hibak.is_empty(), "{}", hibak.join("\n"));
    Ok(())
}

#[test]
fn a_menu_a_picasapy_tetelszama_szerint_a_gomb_folott_nyilik() -> Result<(), String> {
    let proba = Proba::uj(MAGAS)?;
    for pont in toresepontok()?.into_iter().filter(|p| p.rejtett > 0) {
        let tovabbi = *pont.gombok.last().ok_or("nincs gomb")?;
        let csukva = rajz(&proba, pont.szelesseg)?;
        kattint(&proba, tovabbi as f32 + 26.0, GOMB_TETEJE as f32 + 18.0);
        let nyitva = rajz(&proba, pont.szelesseg)?;
        let teteje = GOMB_TETEJE - pont.rejtett * 36 - 2;
        assert_eq!(
            valtozas_felett(&csukva, &nyitva, GOMB_TETEJE - 2),
            Some([
                tovabbi,
                teteje,
                (tovabbi + 54).min(pont.szelesseg - 1),
                GOMB_TETEJE - 3,
            ]),
            "{} px: a menü helye és mérete",
            pont.szelesseg
        );
        // a következő szélesség előtt a menü záruljon be
        kattint(&proba, 5.0, GOMB_TETEJE as f32 + 40.0);
        let _ = rajz(&proba, pont.szelesseg)?;
    }
    Ok(())
}

#[test]
fn a_menu_nyitva_marad_ujabb_kattintasra_escre_es_tiltott_tetelre() -> Result<(), String> {
    let proba = Proba::uj(MAGAS)?;
    assert!(!menu_nyitva(&rajz(&proba, 670)?), "induláskor csukva");
    kattint(&proba, TOVABBI_670.0, TOVABBI_670.1);
    assert!(menu_nyitva(&rajz(&proba, 670)?), "a kattintás nyitja");
    kattint(&proba, TOVABBI_670.0, TOVABBI_670.1);
    assert!(
        menu_nyitva(&rajz(&proba, 670)?),
        "az újabb kattintás nem zárja"
    );
    esc(&proba);
    assert!(menu_nyitva(&rajz(&proba, 670)?), "az Esc nem zárja");
    kattint(&proba, 633.0, 579.0);
    assert!(
        menu_nyitva(&rajz(&proba, 670)?),
        "a tiltott tétel nem zárja"
    );
    Ok(())
}

#[test]
fn a_menun_kivuli_kattintas_barhol_zarja() -> Result<(), String> {
    let proba = Proba::uj(MAGAS)?;
    let _ = rajz(&proba, 670)?;
    // tálca, rács, oldalsáv, állapotsor, a tálca alsó széle a gomb mellett
    for (x, y) in [
        (120.0, 660.0),
        (366.0, 305.0),
        (60.0, 246.0),
        (100.0, 582.0),
        (668.0, 676.0),
    ] {
        kattint(&proba, TOVABBI_670.0, TOVABBI_670.1);
        assert!(
            menu_nyitva(&rajz(&proba, 670)?),
            "nem nyílt ki ({x}, {y}) előtt"
        );
        kattint(&proba, x, y);
        assert!(
            !menu_nyitva(&rajz(&proba, 670)?),
            "a ({x}, {y}) nem zárta be"
        );
    }
    Ok(())
}

#[test]
fn a_fomenu_nyitasa_zarja_a_tovabbi_menut() -> Result<(), String> {
    let proba = Proba::uj(MAGAS)?;
    let _ = rajz(&proba, 670)?;
    kattint(&proba, TOVABBI_670.0, TOVABBI_670.1);
    assert!(menu_nyitva(&rajz(&proba, 670)?));
    // a menüsor a menü fölött van: a „Fájl” egyszerre zárja a tálcamenüt és nyitja a sajátját
    kattint(&proba, 12.0, 12.0);
    let kep = rajz(&proba, 670)?;
    let nyitott = proba.app.global::<crate::MenuAllapot>().get_nyitott();
    assert!(nyitott >= 0, "a főmenü nyílik");
    assert!(!menu_nyitva(&kep), "a főmenü nyitása zárja a tálcamenüt");
    Ok(())
}

#[test]
fn a_nezobol_visszaterve_a_tovabbi_menu_csukva() -> Result<(), String> {
    let proba = Proba::uj(MAGAS)?;
    let _ = rajz(&proba, 670)?;
    kattint(&proba, TOVABBI_670.0, TOVABBI_670.1);
    assert!(menu_nyitva(&rajz(&proba, 670)?));
    proba.app.set_nezo_nyitva(true);
    let _ = rajz(&proba, 670)?;
    proba.app.set_nezo_nyitva(false);
    assert!(
        !menu_nyitva(&rajz(&proba, 670)?),
        "a néző nyitása zárja a tálcamenüt"
    );
    Ok(())
}

#[test]
fn a_menu_bezar_ha_minden_gomb_kifer() -> Result<(), String> {
    let proba = Proba::uj(MAGAS)?;
    let _ = rajz(&proba, 670)?;
    kattint(&proba, TOVABBI_670.0, TOVABBI_670.1);
    assert!(menu_nyitva(&rajz(&proba, 670)?));
    let _ = rajz(&proba, 1200)?;
    let _ = rajz(&proba, 1200)?;
    assert!(
        !menu_nyitva(&rajz(&proba, 670)?),
        "szélesítés után csukva marad"
    );
    Ok(())
}

#[test]
fn a_tobbi_kimeneti_gomb_kijelolessel_is_tiltott_marad() -> Result<(), String> {
    let mut proba = Proba::uj(MAGAS)?;
    // a Nyomtatás és a Megosztástól jobbra álló gombok; az E-mail (634, #983) kijelölésre él
    let sav = |kep: &RgbImage| {
        [
            imageops::crop_imm(kep, 576, 633, 57, 42).to_image(),
            imageops::crop_imm(kep, 688, 633, 512, 42).to_image(),
        ]
    };
    let elotte = sav(&rajz(&proba, 1200)?);
    // a rács-segéd 1000 px széles ablakban kattint
    let _ = rajz(&proba, 1000)?;
    proba.kep_kattintas(0, &[])?;
    assert_eq!(
        proba.app.get_kijelolt_db(),
        1,
        "a próba nem jelölt ki képet"
    );
    // az Exportálás gombja kijelöléssel élne (#738); a többi kimeneti gomb tiltott marad
    let export = proba.app.global::<crate::AthelyezesAllapot>();
    assert!(export.get_export_engedelyezett());
    export.set_export_engedelyezett(false);
    mutato(&proba, 5.0, 100.0);
    assert!(
        elotte == sav(&rajz(&proba, 1200)?),
        "a kijelölés engedélyezett gombot"
    );
    Ok(())
}

/// A mutatót a pontra viszi, kivárja a 600 ms-os késleltetést, és visszaadja a változás
/// befoglalóját a gombok fölött.
fn eszkoztipp(
    proba: &Proba,
    szelesseg: u32,
    x: f32,
) -> Result<(Option<[u32; 4]>, RgbImage), String> {
    mutato(proba, 5.0, 100.0);
    let elotte = rajz(proba, szelesseg)?;
    mutato(proba, x, GOMB_TETEJE as f32 + 18.0);
    slint::platform::update_timers_and_animations();
    std::thread::sleep(Duration::from_millis(700));
    let utana = rajz(proba, szelesseg)?;
    Ok((valtozas_felett(&elotte, &utana, GOMB_TETEJE - 2), utana))
}

#[test]
fn az_eszkoztipp_a_gomb_folott_kozepen_jelenik_meg_tiltott_gombon_is() -> Result<(), String> {
    let proba = Proba::uj(MAGAS)?;
    // nyomtatás, rendelés, Blogger, kollázs, film: a gomb közepe 1200 px-en
    for kozep in [605.5_f32, 770.5, 880.5, 990.5, 1045.5] {
        let (befoglalo, kep) = eszkoztipp(&proba, 1200, kozep)?;
        let [x0, y0, x1, y1] = befoglalo.ok_or_else(|| format!("nincs eszköztipp: {kozep}"))?;
        // 20 px magas doboz és 2 px árnyék, a gombtól 4 px-re
        assert_eq!((y0, y1), (611, 632), "{kozep}: függőleges hely");
        // az árnyék a jobb szélen 2 px
        let doboz_kozepe = (x0 + x1 - 1) as f32 / 2.0;
        assert!(
            (doboz_kozepe - kozep).abs() <= 1.5,
            "{kozep}: nincs középen ({x0}..{x1})"
        );
        let x = kozep as u32;
        assert_eq!(kep.get_pixel(x, 611).0, [183, 181, 172], "{kozep}: keret");
        assert_eq!(
            kep.get_pixel(x0 + 2, 612).0,
            [244, 241, 229],
            "{kozep}: kitöltés"
        );
    }
    // a megosztás gombnak nincs eszköztippje
    assert_eq!(eszkoztipp(&proba, 1200, 825.5)?.0, None);
    Ok(())
}

#[test]
fn a_tovabbi_gomb_eszkoztippje_az_ablakon_belul_marad() -> Result<(), String> {
    let proba = Proba::uj(MAGAS)?;
    let (befoglalo, kep) = eszkoztipp(&proba, 670, TOVABBI_670.0)?;
    let [x0, y0, x1, _] = befoglalo.ok_or("nincs eszköztipp")?;
    assert_eq!((x1, y0), (669, 611), "a jobb szélhez igazodik");
    assert!(x0 > 400, "a doboz a feliratnyi széles: {x0}");
    assert_eq!(
        kep.get_pixel(669, 620).0,
        [183, 181, 172],
        "a jobb keret látszik"
    );
    Ok(())
}

/// A PicasaPy-referenciaképek mappája.
fn picasapy_referencia() -> Result<PathBuf, String> {
    crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-keptalca-445",
        "keptalca_muveletsor_picasapy.py",
        Some("PICARUST_PICASAPY_KEPTALCA_DIR"),
    )
}

/// A gomb feliratsávjában a háttértől eltérő képpontok befoglalója `[x0, y0, x1, y1]`.
fn felirat_befoglalo(kep: &RgbImage, x: u32, y: u32, szelesseg: u32) -> Option<[u32; 4]> {
    let mut befoglalo: Option<[u32; 4]> = None;
    for sor in y + 17..y + 34 {
        let hatter = kep.get_pixel(x + 2, sor).0;
        for oszlop in x + 2..x + szelesseg - 2 {
            let pont = kep.get_pixel(oszlop, sor).0;
            if pont.iter().zip(hatter).any(|(a, b)| a.abs_diff(b) > 8) {
                let [x0, y0, x1, y1] = befoglalo.unwrap_or([oszlop, sor, oszlop, sor]);
                befoglalo = Some([x0.min(oszlop), y0.min(sor), x1.max(oszlop), y1.max(sor)]);
            }
        }
    }
    befoglalo
}

/// A PicasaPy-képpel való összevetés egy állapota.
struct Osszevetes<'a> {
    allapot: &'a str,
    py_nev: &'a str,
    /// `[x, y, szélesség, magasság]`
    terulet: [u32; 4],
    /// feliratos gombok: `(x, y, szélesség)`
    feliratok: &'a [(u32, u32, u32)],
}

/// Kiírja a mért sorokat, és visszaadja a határ fölötti eltéréseket. A teljes területen a
/// 64-es küszöb a cél. A negyed alfájú gombok eltérése azonban 64-en nem látszana, ezért a
/// feliratsorokon kívül (keret, ikon, háttér) a 12-es küszöbön 1% a határ. A betűrajzot a
/// Slint és a Qt eltérően készíti, ezért a feliratoknál a befoglaló helye a mérce (1 px).
fn merj(mappa: &Path, kep: &RgbImage, o: &Osszevetes<'_>) -> Result<Vec<String>, String> {
    let ut = crate::kepernyokep::referencia_mappabol(
        mappa,
        "picasapy-keptalca-445",
        o.py_nev,
        "keptalca_muveletsor_picasapy.py",
    )?;
    let py = image::open(&ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
        .into_rgb8();
    let [x, y, szelesseg, magassag] = o.terulet;
    let vag = |forras: &RgbImage| imageops::crop_imm(forras, x, y, szelesseg, magassag).to_image();
    let mut hibak = Vec::new();
    for kuszob in [64_u8, 12] {
        let e = crate::kepernyokep::kepek_osszevetese(&vag(&py), &vag(kep), kuszob)?;
        writeln!(
            std::io::stdout().lock(),
            "FELULETHUSEG: {} kuszob={kuszob} eltero={}/{}",
            o.allapot,
            e.eltero_pixel,
            e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        if kuszob == 64 && !e.egyezik(0.05) {
            hibak.push(format!(
                "{}: {:.2}% eltérés",
                o.allapot,
                e.eltero_arany() * 100.0
            ));
        }
    }

    // a feliratsorok kitakarva mindkét képen
    let kitakar = |forras: &RgbImage| {
        let mut masolat = forras.clone();
        for &(gx, gy, gsz) in o.feliratok {
            for sor in gy + 19..gy + 34 {
                for oszlop in gx + 1..gx + gsz - 1 {
                    masolat.put_pixel(oszlop, sor, image::Rgb([0, 0, 0]));
                }
            }
        }
        vag(&masolat)
    };
    let e = crate::kepernyokep::kepek_osszevetese(&kitakar(&py), &kitakar(kep), 12)?;
    writeln!(
        std::io::stdout().lock(),
        "FELULETHUSEG: {} felirat-nelkul kuszob=12 eltero={}/{}",
        o.allapot,
        e.eltero_pixel,
        e.osszes_pixel
    )
    .map_err(|h| h.to_string())?;
    if !e.egyezik(0.01) {
        hibak.push(format!(
            "{} (felirat nélkül): {:.2}% eltérés",
            o.allapot,
            e.eltero_arany() * 100.0
        ));
    }

    for &(gx, gy, gsz) in o.feliratok {
        let vart = felirat_befoglalo(&py, gx, gy, gsz);
        let kapott = felirat_befoglalo(kep, gx, gy, gsz);
        let kozel = match (vart, kapott) {
            (Some(a), Some(b)) => a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1),
            _ => false,
        };
        if !kozel {
            hibak.push(format!(
                "{}: felirat ({gx}, {gy}) {kapott:?}, a PicasaPy-ban {vart:?}",
                o.allapot
            ));
        }
    }
    Ok(hibak)
}

#[test]
fn a_gombsor_es_a_menu_a_picasapy_kepevel_egyezik() -> Result<(), String> {
    let mappa = picasapy_referencia()?;
    let proba = Proba::uj(MAGAS)?;

    let kep = rajz(&proba, 1200)?;
    let mut hibak = merj(
        &mappa,
        &kep,
        &Osszevetes {
            allapot: "1200x680 gombsor",
            py_nev: "picasapy-1200x680.png",
            terulet: [577, 633, 530, 40],
            feliratok: &[
                (579, 635, 53),
                (634, 635, 53),
                (689, 635, 53),
                (964, 635, 53),
            ],
        },
    )?;

    let kep = rajz(&proba, 670)?;
    hibak.extend(merj(
        &mappa,
        &kep,
        &Osszevetes {
            allapot: "670x680 gombsor",
            py_nev: "picasapy-670x680.png",
            terulet: [384, 633, 277, 40],
            feliratok: &[
                (386, 635, 53),
                (441, 635, 53),
                (496, 635, 53),
                (606, 635, 53),
            ],
        },
    )?);

    kattint(&proba, TOVABBI_670.0, TOVABBI_670.1);
    // a mutató elkerül a gombról, mint a PicasaPy-mérésben
    mutato(&proba, 5.0, 400.0);
    let kep = rajz(&proba, 670)?;
    hibak.extend(merj(
        &mappa,
        &kep,
        &Osszevetes {
            allapot: "670x680 További menü",
            py_nev: "picasapy-670x680-menu.png",
            terulet: [606, 561, 55, 72],
            feliratok: &[(606, 561, 55)],
        },
    )?);

    assert!(hibak.is_empty(), "{}", hibak.join("; "));
    Ok(())
}

/// A buboréksúgó doboza és szövege: a keret bal és jobb oszlopa, majd a sötét képpontok
/// befoglalója `[x0, y0, x1, y1]` a `[x, x + szélesség)` sávban.
fn tipp_merete(kep: &RgbImage, x: u32, szelesseg: u32) -> Option<([u32; 2], [u32; 4])> {
    let mut keretek = (x..x + szelesseg).filter(|&o| kep.get_pixel(o, 614).0 == [183, 181, 172]);
    let bal = keretek.next()?;
    let jobb = keretek.next_back()?;
    let mut szoveg: Option<[u32; 4]> = None;
    for sor in 613..629 {
        for oszlop in bal + 3..jobb - 2 {
            let fenyesseg: u32 = kep.get_pixel(oszlop, sor).0.map(u32::from).iter().sum();
            if fenyesseg < 420 {
                let [x0, y0, x1, y1] = szoveg.unwrap_or([oszlop, sor, oszlop, sor]);
                szoveg = Some([x0.min(oszlop), y0.min(sor), x1.max(oszlop), y1.max(sor)]);
            }
        }
    }
    Some(([bal, jobb], szoveg?))
}

#[test]
fn az_eszkoztipp_a_picasapy_kepevel_egyezik() -> Result<(), String> {
    let mappa = picasapy_referencia()?;
    let proba = Proba::uj(MAGAS)?;
    // (állapot, referenciakép, ablakszélesség, gombközép, a gombsor és a súgó sávja `x, szélesség`)
    let esetek: [(&str, &str, u32, f32, [u32; 2]); 3] = [
        (
            "1200x680 eszköztipp Nyomtatás",
            "picasapy-1200-buborek-trayPrintButton.png",
            1200,
            605.5,
            [566, 541],
        ),
        (
            "1200x680 eszköztipp rendelés",
            "picasapy-1200-buborek-trayOrderButton.png",
            1200,
            770.5,
            [566, 541],
        ),
        (
            "670x680 eszköztipp További",
            "picasapy-670-buborek-trayMoreButton.png",
            670,
            TOVABBI_670.0,
            [384, 286],
        ),
    ];
    let mut hibak = Vec::new();
    for (allapot, py_nev, szelesseg, kozep, [x, sz]) in esetek {
        let (_, kep) = eszkoztipp(&proba, szelesseg, kozep)?;
        let ut = crate::kepernyokep::referencia_mappabol(
            &mappa,
            "picasapy-keptalca-445",
            py_nev,
            "keptalca_muveletsor_picasapy.py",
        )?;
        let py = image::open(&ut)
            .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
            .into_rgb8();
        let vag = |forras: &RgbImage| imageops::crop_imm(forras, x, 609, sz, 64).to_image();
        let e = crate::kepernyokep::kepek_osszevetese(&vag(&py), &vag(&kep), 64)?;
        writeln!(
            std::io::stdout().lock(),
            "FELULETHUSEG: {allapot} kuszob=64 eltero={}/{}",
            e.eltero_pixel,
            e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        if !e.egyezik(0.05) {
            hibak.push(format!(
                "{allapot}: {:.2}% eltérés",
                e.eltero_arany() * 100.0
            ));
        }
        // a betűrajz eltér (Slint és Qt), a doboz és a szöveg helye viszont mérhető; a szöveg
        // teteje képpontra egyezzen, az alja (a lelógó szár élsimítása) 1 px-re
        let vart = tipp_merete(&py, x, sz).ok_or_else(|| format!("{allapot}: nincs súgó"))?;
        let kapott = tipp_merete(&kep, x, sz).ok_or_else(|| format!("{allapot}: nincs súgó"))?;
        let ([kb, kj], [x0, y0, x1, y1]) = kapott;
        let ([vkb, vkj], [vx0, vy0, vx1, vy1]) = vart;
        let vizszintes = [(kb, vkb), (kj, vkj), (x0, vx0), (x1, vx1)];
        if vizszintes.iter().any(|(a, b)| a.abs_diff(*b) > 1) || y0 != vy0 || y1.abs_diff(vy1) > 1 {
            hibak.push(format!("{allapot}: {kapott:?}, a PicasaPy-ban {vart:?}"));
        }
    }
    assert!(hibak.is_empty(), "{}", hibak.join("; "));
    Ok(())
}

/// A főablak legkisebb szélessége (#1014) a PicasaPy-é: ekkora ablakban a tálca gombjai
/// ugyanott vannak, mint a PicasaPyban, és egyik sem lóg ki.
#[test]
fn foablak_geometria_a_legkisebb_szelessegen_a_talca_egyezik() -> Result<(), String> {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-foablak-1014/picasapy-1013x680.png",
    )?;
    let py = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let proba = Proba::uj(MAGAS)?;
    let meres = |allapot: &str, terulet: [u32; 4], kuszob: u8, kep: &RgbImage| {
        let [x, y, szel, mag] = terulet;
        let vag = |forras: &RgbImage| imageops::crop_imm(forras, x, y, szel, mag).to_image();
        let e = crate::kepernyokep::kepek_osszevetese(&vag(&py), &vag(kep), kuszob)?;
        writeln!(
            std::io::stdout().lock(),
            "FELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob={kuszob} eltero={}/{}",
            e.eltero_pixel,
            e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        Ok::<_, String>(e)
    };
    // a gombsor, a tálca jobb oldala és a teljes tálca a képdobozzal
    let gombsor = [509, 633, 390, 40];
    let kep = rajz(&proba, 1013)?;
    for (allapot, terulet) in [
        ("talca_1013_gombsor", gombsor),
        ("talca_1013_jobb_oldal", [366, 590, 647, 90]),
        ("talca_1013_teljes", [0, 590, 1013, 90]),
    ] {
        let e = meres(allapot, terulet, 64, &kep)?;
        assert!(
            e.egyezik(0.05),
            "{allapot}: {:.2}% eltérés",
            e.eltero_arany() * 100.0
        );
    }
    // a letiltott gombok halványak: a 12-es küszöb látja őket, és egy 13 képponttal
    // keskenyebb ablak eltolt gombsora rosszabbul egyezik
    let pontos = meres("talca_1013_gombsor", gombsor, 12, &kep)?;
    let keskenyebb = rajz(&proba, 1000)?;
    let ellenproba = meres("talca_1000_ellenproba", gombsor, 12, &keskenyebb)?;
    assert!(
        pontos.eltero_pixel < ellenproba.eltero_pixel,
        "a mérés nem érzékeny a gombsor helyére"
    );
    Ok(())
}
