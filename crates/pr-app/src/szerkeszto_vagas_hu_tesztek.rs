//! A Vágás és Kiegyenesítés mind az öt mért PicasaPy-állapotának felülethűsége (#552):
//! `vagas-alap`, `vagas-lista`, `vagas-kijeloles`, `kiegyenesites`, `kiegyenesites-huzva`.
//!
//! Az ablak 916x680, így a 14/30 képpontos margó (#608) után a festett 320x240-es kép
//! pontosan 608x456 képpont, mint a PicasaPy képén: a kép felülete a mérce képéhez
//! képest csak eltolt ((48, 0) képpont), ezért a kép
//! rétegei (halványítás, keret, fogantyúk, rács) képpontra vethetők össze.

use super::*;

/// A PicasaPy festett képének bal felső sarka a mérce képén.
const PY_KEP_X: u32 = 342;
const PY_KEP_Y: u32 = 89;
/// A PicaRust festett képének bal felső sarka a 916x680-as ablakban.
const PR_KEP_X: u32 = 294;
const PR_KEP_Y: u32 = 89;
/// A kép felső sávjában a néző címe fut: az összevetés ez alatt kezdődik.
const CIM_SAV: u32 = 30;

#[derive(Clone, Copy)]
struct Terulet {
    nev: &'static str,
    x: u32,
    y: u32,
    szel: u32,
    mag: u32,
    /// A kép felületén van: a PicaRust-képen eltolva kell olvasni.
    kepen: bool,
}

const fn panel(nev: &'static str, x: u32, y: u32, szel: u32, mag: u32) -> Terulet {
    Terulet {
        nev,
        x,
        y,
        szel,
        mag,
        kepen: false,
    }
}

const fn kep(nev: &'static str, x: u32, y: u32, szel: u32, mag: u32) -> Terulet {
    Terulet {
        nev,
        x,
        y,
        szel,
        mag,
        kepen: true,
    }
}

fn py_kep_betoltese(fajl: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-szerkeszto/{fajl}"))?;
    Ok(image::open(ut).map_err(|h| h.to_string())?.into_rgb8())
}

/// Egy állapot összes területének összevetése; a `FELULETHUSEG:` sorokat kiírja.
fn terulet_osszevetes(
    allapot: &str,
    pr: &RgbImage,
    py: &RgbImage,
    teruletek: &[Terulet],
    hibak: &mut Vec<String>,
) -> Result<(), String> {
    let mut kimenet = std::io::stdout();
    for t in teruletek {
        let (px, py_y) = if t.kepen {
            (t.x - (PY_KEP_X - PR_KEP_X), t.y - (PY_KEP_Y - PR_KEP_Y))
        } else {
            (t.x, t.y)
        };
        let pr_resz = image::imageops::crop_imm(pr, px, py_y, t.szel, t.mag).to_image();
        let py_resz = image::imageops::crop_imm(py, t.x, t.y, t.szel, t.mag).to_image();
        let e = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
        let sor = format!(
            "FELULETHUSEG: {allapot}-{} terulet={},{},{}x{} kuszob=64 eltero={}/{}\n",
            t.nev, t.x, t.y, t.szel, t.mag, e.eltero_pixel, e.osszes_pixel
        );
        kimenet
            .write_all(sor.as_bytes())
            .map_err(|h| h.to_string())?;
        if e.eltero_arany() >= 0.05 {
            hibak.push(format!(
                "{allapot}-{}: {}/{}",
                t.nev, e.eltero_pixel, e.osszes_pixel
            ));
        }
    }
    Ok(())
}

/// A PicaRust öt mért állapota, ugyanabban a sorrendben, ahogy a PicasaPy-szkript készíti.
struct Allapotok {
    vagas_alap: RgbImage,
    vagas_lista: RgbImage,
    vagas_kijeloles: RgbImage,
    kiegyenesites: RgbImage,
    kiegyenesites_huzva: RgbImage,
}

fn allapotok_keszitese(keptar: &Path, foto: Foto) -> Result<Allapotok, String> {
    let mut p = VagasProba::uj_merettel(keptar, &[foto], 916, 680)?;
    p.kezelo.nyiss_nezot(&p.app, 0);
    p.varj("nagy kép", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    let (fx, fy, fw, fh) = p.festett_kep_doboz();
    if (fx, fy, fw, fh) != (294.0, 89.0, 608.0, 456.0) {
        return Err(format!(
            "a festett kép nem a mérce 608x456-os mérete: {fx},{fy} {fw}x{fh}"
        ));
    }

    p.kattint(59.0, 152.0);
    p.varj(
        "a vágás panelje megnyílt és a három javaslat megérkezett",
        |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
                && p.app.global::<VagasAllapot>().get_javaslatok().row_count() == 3
        },
    )?;
    let vagas_alap = p.rajzol();

    p.kattint(131.0, 227.0);
    p.varj("a képarány-lista kinyílt", |p| {
        p.app.global::<VagasAllapot>().get_lista_nyitva()
    })?;
    let vagas_lista = p.rajzol();
    p.kattint(131.0, 227.0);
    p.varj("a képarány-lista bezárult", |p| {
        !p.app.global::<VagasAllapot>().get_lista_nyitva()
    })?;

    // A PicasaPy-szkript a festett kép 20 és 75 százaléka között húz.
    p.huz(
        fx + (fw * 0.2).round(),
        fy + (fh * 0.2).round(),
        fx + (fw * 0.75).round(),
        fy + (fh * 0.75).round(),
    );
    p.varj("a kijelölés megjelent", |p| {
        p.app.global::<VagasAllapot>().get_sel_van()
    })?;
    let vagas_kijeloles = p.rajzol();

    p.kattint(192.0, 413.0);
    p.varj("a vágás mégse kilépett", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
    })?;

    p.kattint(140.0, 152.0);
    p.varj("a kiegyenesítés megnyílt", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "tilt"
    })?;
    let kiegyenesites = p.rajzol();

    // A csúszka a PicasaPy-ban a sáv x=430..683 sávjában fut: középről a 80 százalékig húzzuk.
    let sav_x = fx + ((fw - 447.0) / 2.0).round();
    let sav_y = fy + fh - 38.0;
    p.huz(
        sav_x + 133.5,
        sav_y + 14.0,
        sav_x + 7.0 + (253.0_f32 * 0.8).round(),
        sav_y + 14.0,
    );
    let kiegyenesites_huzva = p.rajzol();
    Ok(Allapotok {
        vagas_alap,
        vagas_lista,
        vagas_kijeloles,
        kiegyenesites,
        kiegyenesites_huzva,
    })
}

#[test]
fn a_vagas_es_kiegyenesites_mind_az_ot_allapota_egyezik_a_picasapyvel() -> Result<(), String> {
    let py_vagas_alap = py_kep_betoltese("picasapy-szerkeszto-vagas-alap.png")?;
    let py_vagas_lista = py_kep_betoltese("picasapy-szerkeszto-vagas-lista.png")?;
    let py_vagas_kijeloles = py_kep_betoltese("picasapy-szerkeszto-vagas-kijeloles.png")?;
    let py_kiegyenesites = py_kep_betoltese("picasapy-szerkeszto-kiegyenesites.png")?;
    let py_kiegyenesites_huzva = py_kep_betoltese("picasapy-szerkeszto-kiegyenesites-huzva.png")?;

    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-ot-allapot")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    crate::kepernyokep::racs_tesztek::keptar_ir(&keptar, &gyorstar)?;
    let kep0_ut = keptar.join("2024-nyar").join("kep-0.jpg");
    let meret = std::fs::metadata(&kep0_ut)
        .map_err(|h| h.to_string())?
        .len();
    let foto = Foto {
        ut: kep0_ut,
        meret,
        mtime_ns: 1,
    };
    let pr = std::thread::spawn(move || allapotok_keszitese(&keptar, foto))
        .join()
        .map_err(|_| "az öt állapot tesztszála pánikolt".to_owned())??;

    let mut hibak = Vec::new();
    let vagas_panel = [
        panel("fejlec", 10, 120, 260, 34),
        panel("kombo", 10, 217, 260, 21),
        panel("javaslatok", 10, 248, 260, 71),
        panel("gombok", 39, 327, 202, 100),
    ];
    let kep_felulet = kep("kep", PY_KEP_X, PY_KEP_Y + CIM_SAV, 608, 456 - CIM_SAV);
    terulet_osszevetes(
        "vagas-alap",
        &pr.vagas_alap,
        &py_vagas_alap,
        &[
            vagas_panel[0],
            vagas_panel[1],
            vagas_panel[2],
            vagas_panel[3],
            kep_felulet,
        ],
        &mut hibak,
    )?;
    terulet_osszevetes(
        "vagas-lista",
        &pr.vagas_lista,
        &py_vagas_lista,
        &[panel("lista", 10, 246, 260, 180)],
        &mut hibak,
    )?;
    // A kijelölés a festett kép (0,2;0,2)-(0,75;0,75) része: a PicasaPy-n 464,180 és 798,431.
    terulet_osszevetes(
        "vagas-kijeloles",
        &pr.vagas_kijeloles,
        &py_vagas_kijeloles,
        &[
            panel("kombo", 10, 217, 260, 21),
            panel("gombok", 39, 327, 202, 100),
            kep_felulet,
            kep("sarok-eszak-nyugat", 452, 168, 24, 24),
            kep("sarok-del-kelet", 786, 419, 24, 24),
            kep("fogantyu-eszak", 619, 168, 24, 24),
        ],
        &mut hibak,
    )?;
    let kiegy_panel = panel("panel", 19, 120, 242, 250);
    let kiegy_sav = kep("sav", 423, 507, 447, 28);
    // a PicasaPy kiegyenesítés közben elrejti a Visszavonás és Újra sort: a helyén sima panelszín áll
    let kiegy_visszavonas = panel("visszavonas-sor-rejtve", 7, 372, 269, 26);
    let racs = kep("racs", PY_KEP_X, PY_KEP_Y + CIM_SAV, 608, 418 - CIM_SAV);
    terulet_osszevetes(
        "kiegyenesites",
        &pr.kiegyenesites,
        &py_kiegyenesites,
        &[kiegy_panel, kiegy_visszavonas, kiegy_sav, racs],
        &mut hibak,
    )?;
    terulet_osszevetes(
        "kiegyenesites-huzva",
        &pr.kiegyenesites_huzva,
        &py_kiegyenesites_huzva,
        &[kiegy_panel, kiegy_visszavonas, kiegy_sav, racs],
        &mut hibak,
    )?;

    if !hibak.is_empty() {
        return Err(format!(
            "a felülethűség 5% fölött van: {}",
            hibak.join(", ")
        ));
    }
    Ok(())
}

/// A lekerekített téglalap tartalmazza-e a pontot (a PicasaPy `_lekerekitett_pont_benne`-je).
fn lekerekitett_benne(x: f32, y: f32, szel: f32, mag: f32, sugar: f32) -> bool {
    let cx = x.clamp(sugar, szel - sugar);
    let cy = y.clamp(sugar, mag - sugar);
    (x - cx).powi(2) + (y - cy).powi(2) <= sugar * sugar
}

/// A sáv 0xce átlátszóságú rétege az `alap` fölött.
fn savval_kevert(alap: [u8; 3], elo: [u8; 3]) -> [u8; 3] {
    const ALFA: f32 = 206.0 / 255.0;
    std::array::from_fn(|i| {
        (f32::from(alap[i]) * (1.0 - ALFA) + f32::from(elo[i]) * ALFA).round() as u8
    })
}

fn szin_kozel(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(&a, b)| a.abs_diff(b) <= 5)
}

/// A sáv mértana a két kép (eszköz nélkül és kiegyenesítés közben) képpontjain: 447x28 (267 +
/// 11 + 82 + 5 + 82), 7 képpontos sarok, 2 képpontos keret, egész képpontos élek, és a gombpár
/// alatt nincs rács (PicasaPy `test_kiegyenesites_savforma_4073.py`).
fn sav_mertana(alap: &RgbImage, kep: &RgbImage, sav_x: u32, sav_y: u32) -> Result<(), String> {
    let hatter = alap.get_pixel(sav_x + 100, sav_y + 14).0;
    let toltes = savval_kevert(hatter, [80, 80, 80]);
    let keretek = [
        savval_kevert(hatter, [203, 202, 202]),
        savval_kevert(toltes, [203, 202, 202]),
    ];
    // a rács 44 képpontonként ismétlődik: a sáv fölött ugyanott keressük a vonalait
    let racsos =
        |x: u32, y: u32| !szin_kozel(kep.get_pixel(x, y - 44).0, alap.get_pixel(x, y - 44).0);
    let (mut vizsgalt, mut racs_a_gombok_alatt) = (0_usize, 0_usize);
    let mut hibak = Vec::new();
    for (bal, szel) in [(0_u32, 267_u32), (278, 82), (365, 82)] {
        let gomb = bal > 0;
        for (dx, dy) in (0..szel).flat_map(|dx| (0..28_u32).map(move |dy| (dx, dy))) {
            let (x, y) = (sav_x + bal + dx, sav_y + dy);
            if gomb && racsos(x, y) {
                racs_a_gombok_alatt += 1;
            }
            // a fogantyú és a gombfelirat a sáv fölött áll, a csúszka alatt a rács látszik
            let takart = if gomb {
                (8..74).contains(&dx) && (6..22).contains(&dy)
            } else {
                (122..146).contains(&dx) || racsos(x, y)
            };
            if takart {
                continue;
            }
            let (px, py) = (dx as f32 + 0.5, dy as f32 + 0.5);
            let kint = |x: f32, y: f32| lekerekitett_benne(x, y, szel as f32, 28.0, 7.0);
            let bent =
                |x: f32, y: f32| lekerekitett_benne(x - 2.0, y - 2.0, szel as f32 - 4.0, 24.0, 5.0);
            let (benne, belso) = (kint(px, py), bent(px, py));
            // az élsimított határ raszterezése nem mérce
            let szomszedok = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];
            if szomszedok
                .iter()
                .any(|&(a, b)| kint(px + a, py + b) != benne)
                || (benne
                    && szomszedok
                        .iter()
                        .any(|&(a, b)| bent(px + a, py + b) != belso))
            {
                continue;
            }
            let kapott = kep.get_pixel(x, y).0;
            let jo = if !benne {
                szin_kozel(kapott, alap.get_pixel(x, y).0)
            } else if belso {
                szin_kozel(kapott, toltes)
            } else {
                keretek.iter().any(|&k| szin_kozel(kapott, k))
            };
            vizsgalt += 1;
            if !jo {
                hibak.push((bal + dx, dy, kapott));
            }
        }
        // egész képpontos élek: a két szélső oszlop teljes keret, a következő külső érintetlen
        let y = sav_y + 14;
        for dx in [0, 1, szel - 2, szel - 1] {
            let kapott = kep.get_pixel(sav_x + bal + dx, y).0;
            if !keretek.iter().any(|&k| szin_kozel(kapott, k)) {
                hibak.push((bal + dx, 14, kapott));
            }
        }
        for x in [sav_x + bal - 1, sav_x + bal + szel] {
            // a gombpár (278..447) maszkján belül a rács sem látszhat
            let maszkolt = (sav_x + 278..sav_x + 447).contains(&x);
            if (maszkolt || !racsos(x, y))
                && !szin_kozel(kep.get_pixel(x, y).0, alap.get_pixel(x, y).0)
            {
                hibak.push((x - sav_x, 14, kep.get_pixel(x, y).0));
            }
        }
    }
    // a két gomb közti 5 képpontos rés is a gombpár maszkja
    for (dx, dy) in (360..365_u32).flat_map(|dx| (0..28_u32).map(move |dy| (dx, dy))) {
        let (x, y) = (sav_x + dx, sav_y + dy);
        racs_a_gombok_alatt += usize::from(racsos(x, y));
        if !szin_kozel(kep.get_pixel(x, y).0, alap.get_pixel(x, y).0) {
            hibak.push((dx, dy, kep.get_pixel(x, y).0));
        }
    }
    if vizsgalt < 1000 || racs_a_gombok_alatt < 10 {
        return Err(format!(
            "a mérés semmitmondó: {vizsgalt} képpont, {racs_a_gombok_alatt} rácspont a gombok alatt"
        ));
    }
    if hibak.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} eltérő képpont a sávban, az elsők: {:?}",
        hibak.len(),
        &hibak[..hibak.len().min(5)]
    ))
}

/// A Kiegyenesítés sávformája rögzített ablakmagasságoknál és szélesség-söprésnél (#4073, #1115).
#[test]
fn a_kiegyenesites_savforma_tobb_ablakmagassagnal_es_szelessegnel_ep_4073_1115(
) -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("kiegyenesites-sav-1115")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    std::fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let kep0_ut = keptar.join("kep.png");
    RgbImage::from_pixel(240, 180, Rgb([40, 90, 160]))
        .save_with_format(&kep0_ut, ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    let meret = std::fs::metadata(&kep0_ut)
        .map_err(|h| h.to_string())?
        .len();
    let foto = Foto {
        ut: kep0_ut,
        meret,
        mtime_ns: 1,
    };

    for (szel, mag) in [
        (1000_u32, 675_u32),
        (1000, 680),
        (1000, 685),
        (1001, 680),
        (1280, 680),
    ] {
        let k_ut = keptar.clone();
        let f_klon = foto.clone();
        std::thread::spawn(move || -> Result<(), String> {
            let mut p =
                super::VagasProba::uj_merettel(&k_ut, std::slice::from_ref(&f_klon), szel, mag)?;
            if !p.kezelo.nyiss_nezot(&p.app, 0) {
                return Err("a kép nem nyílt meg".to_owned());
            }
            p.varj("kép betöltése", |p| {
                p.kezelo.szerkeszto.borrow().eredeti().is_some()
            })?;
            let elotte = p.rajzol();
            p.app.invoke_szerkeszto_esemeny("tilt-enter".into(), 0.0);
            p.varj("a kiegyenesítés megnyílt", |p| {
                p.app.get_szerkeszto_allapot().aktiv_eszkoz == "tilt"
            })?;
            let utana = p.rajzol();
            let (fx, fy, fw, fh) = p.festett_kep_doboz();
            let sav_x = (fx + (fw - 447.0) / 2.0).round() as u32;
            let sav_y = (fy + fh - 38.0).round() as u32;
            sav_mertana(&elotte, &utana, sav_x, sav_y)
        })
        .join()
        .map_err(|_| "szálhiba".to_owned())?
        .map_err(|h| format!("{szel}x{mag}: {h}"))?;
    }
    Ok(())
}

/// A PicaRust négy állapota az egyéni arányokhoz, 888x880-as ablakban (a PicasaPy-képek 1013x880-asak).
struct EgyeniAllapotok {
    lista: RgbImage,
    kijelolve: RgbImage,
    torles: RgbImage,
    hozzaad: RgbImage,
}

/// A PicasaPy-szkript két mintaaránya, a PicasaPy által írt alakban.
const EGYENI_JSON: &str = r#"[{"name": "Kisméretű nyomat", "width": 4.0, "height": 6.0}, {"name": "Panoráma", "width": 2.5, "height": 1.25}]"#;
/// A két ablak szélességkülönbségéből adódó eltolás a középre igazított párbeszédeken.
const PARBESZED_ELTOLAS_X: u32 = 63;
/// A PicaRust ablakmagassága az egyéni arány-állapotokhoz (a PicasaPy-szkript `ABLAK_MAGAS`-a).
const EGYENI_ABLAK_MAGAS: u32 = 880;

fn egyeni_allapotok_keszitese(
    keptar: &Path,
    gyorstar: &Path,
    foto: Foto,
) -> Result<EgyeniAllapotok, String> {
    use super::egyeni_tesztek::{kiir_egyeni, lista_sor, BEEPITETT, KOMBO, KUKA};

    std::fs::create_dir_all(gyorstar).map_err(|h| h.to_string())?;
    kiir_egyeni(gyorstar, EGYENI_JSON, None)?;
    let iro = BeallitasIro::indit(gyorstar.to_path_buf());
    let mut p = VagasProba::uj_iroval(keptar, &[foto], 888, EGYENI_ABLAK_MAGAS, Some(iro))?;
    super::super::egyeni_aranyok_betoltese(gyorstar.to_path_buf(), p.kezelo.eredmeny_ki.clone());
    p.kezelo.nyiss_nezot(&p.app, 0);
    p.varj("nagy kép", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    p.kattint(59.0, 152.0);
    p.varj(
        "a vágás panelje, a javaslatok és az egyéni arányok",
        |p| {
            let vagas = p.app.global::<VagasAllapot>();
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
                && vagas.get_javaslatok().row_count() == 3
                && vagas.get_egyeni_aranyok().row_count() == 2
        },
    )?;

    // a lista kinyitva, két egyéni sorral
    p.kattint(KOMBO.0, KOMBO.1);
    p.varj("a lista kinyílt", |p| {
        p.app.global::<VagasAllapot>().get_lista_nyitva()
    })?;
    let lista = p.rajzol();

    // az első egyéni arány kiválasztva: él a kuka, a javaslatok az új aránnyal újra elkészülnek
    let (x, y) = lista_sor(BEEPITETT + 1.0);
    p.kattint(x, y);
    p.varj("az első egyéni arány kiválasztva", |p| {
        let vagas = p.app.global::<VagasAllapot>();
        vagas.get_arany_index() == 13 && vagas.get_javaslatok().row_count() == 3
    })?;
    let kijelolve = p.rajzol();

    // a törlés megerősítése (332x111, középen)
    let megerosites_x = ((888.0_f32 - 332.0) / 2.0).round();
    let megerosites_y = ((EGYENI_ABLAK_MAGAS as f32 - 111.0) / 2.0).round();
    p.kattint(KUKA.0, KUKA.1);
    p.varj("a törlés megerősítése megnyílt", |p| {
        p.app.global::<VagasAllapot>().get_parbeszed() == 2
    })?;
    let torles = p.rajzol();
    // Mégse
    p.kattint(megerosites_x + 269.0 + 28.0, megerosites_y + 76.0 + 14.0);
    p.varj("a megerősítés bezárult", |p| {
        p.app.global::<VagasAllapot>().get_parbeszed() == 0
    })?;

    // a hozzáadó párbeszéd (265x161, középen): 16 x 9, Szeles
    let felvetel_x = ((888.0_f32 - 265.0) / 2.0).round();
    let felvetel_y = ((EGYENI_ABLAK_MAGAS as f32 - 161.0) / 2.0).round();
    p.kattint(KOMBO.0, KOMBO.1);
    p.varj("a lista újra kinyílt", |p| {
        p.app.global::<VagasAllapot>().get_lista_nyitva()
    })?;
    let (x, y) = lista_sor(BEEPITETT + 1.0 + 2.0);
    p.kattint(x, y);
    p.varj("a hozzáadó párbeszéd megnyílt", |p| {
        p.app.global::<VagasAllapot>().get_parbeszed() == 1
    })?;
    p.gepel("16");
    p.kattint(felvetel_x + 130.0 + 23.0, felvetel_y + 34.0 + 12.0);
    p.gepel("9");
    p.kattint(felvetel_x + 64.0 + 97.0, felvetel_y + 68.0 + 12.0);
    p.gepel("Szeles");
    let hozzaad = p.rajzol();
    Ok(EgyeniAllapotok {
        lista,
        kijelolve,
        torles,
        hozzaad,
    })
}

/// A PicaRust-kép egy területe a PicasaPy-képéhez képest `dx` képponttal balra áll (a középre
/// igazított párbeszédek ablakszélesség-különbsége).
fn eltolt_osszevetes(
    allapot: &str,
    pr: &RgbImage,
    py: &RgbImage,
    teruletek: &[Terulet],
    dx: u32,
    hibak: &mut Vec<String>,
) -> Result<(), String> {
    let mut kimenet = std::io::stdout();
    for t in teruletek {
        let pr_resz = image::imageops::crop_imm(pr, t.x - dx, t.y, t.szel, t.mag).to_image();
        let py_resz = image::imageops::crop_imm(py, t.x, t.y, t.szel, t.mag).to_image();
        let e = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
        let sor = format!(
            "FELULETHUSEG: {allapot}-{} terulet={},{},{}x{} kuszob=64 eltero={}/{}\n",
            t.nev, t.x, t.y, t.szel, t.mag, e.eltero_pixel, e.osszes_pixel
        );
        kimenet
            .write_all(sor.as_bytes())
            .map_err(|h| h.to_string())?;
        if e.eltero_arany() >= 0.05 {
            hibak.push(format!(
                "{allapot}-{}: {}/{}",
                t.nev, e.eltero_pixel, e.osszes_pixel
            ));
        }
    }
    Ok(())
}

#[test]
fn az_egyeni_arany_lista_es_a_ket_parbeszed_egyezik_a_picasapyvel() -> Result<(), String> {
    let py_lista = py_kep_betoltese("picasapy-szerkeszto-vagas-egyeni-lista.png")?;
    let py_kijelolve = py_kep_betoltese("picasapy-szerkeszto-vagas-egyeni-kijelolve.png")?;
    let py_torles = py_kep_betoltese("picasapy-szerkeszto-vagas-egyeni-torles.png")?;
    let py_hozzaad = py_kep_betoltese("picasapy-szerkeszto-vagas-egyeni-hozzaad.png")?;

    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-egyeni-allapot")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    crate::kepernyokep::racs_tesztek::keptar_ir(&keptar, &gyorstar)?;
    let kep0_ut = keptar.join("2024-nyar").join("kep-0.jpg");
    let meret = std::fs::metadata(&kep0_ut)
        .map_err(|h| h.to_string())?
        .len();
    let foto = Foto {
        ut: kep0_ut,
        meret,
        mtime_ns: 1,
    };
    let beallitas_tar = alap.0.join("egyeni-gyorstar");
    let pr = std::thread::spawn(move || egyeni_allapotok_keszitese(&keptar, &beallitas_tar, foto))
        .join()
        .map_err(|_| "az egyéni arány állapotainak tesztszála pánikolt".to_owned())??;

    let mut hibak = Vec::new();
    // a lista: a 13 beépített sor, a cím, a két egyéni sor és a hozzáadó sor (342 px magas)
    terulet_osszevetes(
        "egyeni-lista",
        &pr.lista,
        &py_lista,
        &[
            panel("kombo", 10, 217, 260, 21),
            panel("lista", 10, 246, 260, 342),
        ],
        &mut hibak,
    )?;
    // az első egyéni arány: a kombó felirata, az élő kuka és a három új javaslat
    terulet_osszevetes(
        "egyeni-kijelolve",
        &pr.kijelolve,
        &py_kijelolve,
        &[
            panel("kombo", 10, 217, 260, 21),
            panel("javaslatok", 10, 248, 260, 71),
        ],
        &mut hibak,
    )?;
    // a megerősítés: a 332x111-es párbeszéd 4 képpontos környezettel, és az elhalványított panel
    eltolt_osszevetes(
        "egyeni-torles",
        &pr.torles,
        &py_torles,
        &[panel("parbeszed", 337, 381, 340, 119)],
        PARBESZED_ELTOLAS_X,
        &mut hibak,
    )?;
    // a bal panel a modális réteg alatt, elhalványítva (a panel nem tolódik el az ablakszélességgel)
    terulet_osszevetes(
        "egyeni-torles",
        &pr.torles,
        &py_torles,
        &[panel("halvany-panel", 10, 120, 260, 300)],
        &mut hibak,
    )?;
    // a felvétel: a 265x161-es párbeszéd 4 képpontos környezettel
    eltolt_osszevetes(
        "egyeni-hozzaad",
        &pr.hozzaad,
        &py_hozzaad,
        &[panel("parbeszed", 371, 356, 273, 169)],
        PARBESZED_ELTOLAS_X,
        &mut hibak,
    )?;

    if !hibak.is_empty() {
        return Err(format!(
            "a felülethűség 5% fölött van: {}",
            hibak.join(", ")
        ));
    }
    Ok(())
}
