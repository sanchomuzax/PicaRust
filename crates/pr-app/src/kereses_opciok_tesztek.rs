//! A keresési beállítások legördülőjének valódi egéreseményes próbái (#443).
//!
//! Az elvárt viselkedés a futtatott PicasaPy-é (`tests/keresesi_opciok_picasapy.py`). Egy
//! eltérés szándékos: a PicasaPy üres mezőnél a `⌄` kattintásra nem nyit (a gomb a fókusz
//! elvesztésekor eltűnik), itt nyit.

use std::io::Write;
use std::path::PathBuf;

use image::{imageops, RgbImage};
use slint::PhysicalSize;

use super::*;

const KINT: (f32, f32) = (300.0, 100.0);
// a másodpéldány-jelző az eszköztáron, a videó gombja mellett
const DUPE_JELZO: (f32, f32) = (484.0, 46.5);
// a mező jobb széle az 1000 px-es ablakban
const MEZO_JOBB: f32 = 953.0;

const MASODPELDANYOK: [&str; 5] = [
    "kutya.png",
    "tenger-este.png",
    "Árvíz.png",
    "Tenger-reggel.png",
    "hegy.png",
];

fn opciok_gomb(p: &Proba) -> (f32, f32) {
    (
        p.app.get_keresesi_opcio_gomb_x(),
        p.app.get_keresesi_opcio_gomb_y(),
    )
}

fn opcio(p: &Proba, arc: bool) -> (f32, f32) {
    if arc {
        (
            p.app.get_keresesi_opcio_arc_x(),
            p.app.get_keresesi_opcio_arc_y(),
        )
    } else {
        (
            p.app.get_keresesi_opcio_dupe_x(),
            p.app.get_keresesi_opcio_dupe_y(),
        )
    }
}

fn sav(p: &Proba) -> KeresoAllapot<'_> {
    p.app.global::<KeresoAllapot>()
}

fn nyitva(p: &Proba) -> bool {
    sav(p).get_opciok_nyitva()
}

fn szoveg(p: &Proba) -> String {
    sav(p).get_opciok_szoveg().to_string()
}

/// A `⌄` fókuszban lévő mezőnél látszik: előbb a mezőbe kattint, azután a gombra.
fn nyit(p: &mut Proba) {
    p.kattint(MEZO);
    p.kattint(opciok_gomb(p));
}

/// A próbaképtár egyik képe megnevezett arcot kap a mappa ini-jében.
fn arcot_jelol(p: &Proba) -> Result<(), String> {
    std::fs::write(
        p.keptar.join("nyaralas").join(".picasa.ini"),
        "[Contacts2]\r\n0123456789abcdef=Minta Nev;;\r\n[Tenger-reggel.png]\r\nstar=yes\r\n\
         [hegy.png]\r\nstar=yes\r\nfaces=rect64(3f845bcb59418507),0123456789abcdef\r\n",
    )
    .map_err(|hiba| hiba.to_string())
}

#[test]
fn a_legordulo_valodi_egeresemenyre_nyit_zar_esc_es_kulso_kattintasra() -> Result<(), String> {
    let mut p = Proba::uj("keresesi-opciok-zaras")?;
    for magassag in [675, 680, 685] {
        p.ablak.set_size(PhysicalSize::new(1000, magassag));

        nyit(&mut p);
        assert!(
            nyitva(&p),
            "a gomb nem nyitotta ki a legördülőt {magassag}px-nél"
        );

        p.kattint(opciok_gomb(&p));
        assert!(
            !nyitva(&p),
            "az újbóli kattintás nem zárta be {magassag}px-nél"
        );

        nyit(&mut p);
        p.esc();
        assert!(
            !nyitva(&p),
            "az Esc nem zárta be a legördülőt {magassag}px-nél"
        );

        nyit(&mut p);
        p.kattint(KINT);
        assert!(
            !nyitva(&p),
            "a külső kattintás nem zárta be {magassag}px-nél"
        );
    }
    Ok(())
}

#[test]
fn a_nyito_gomb_a_mezon_belul_all_es_csak_fokuszban_vagy_szovegnel_latszik() -> Result<(), String> {
    let mut p = Proba::uj("keresesi-opciok-gomb")?;
    p.var(&MIND)?;

    // fókusz és szöveg nélkül nem látszik: az első kattintás a mezőé
    let hely = opciok_gomb(&p);
    assert!(hely.0 < MEZO_JOBB, "a gomb a mezőn kívül áll: {hely:?}");
    p.kattint(hely);
    assert!(!nyitva(&p), "a rejtett gomb kattintásra nyitott");
    p.kattint(hely);
    assert!(nyitva(&p), "a fókuszban lévő mező gombja nem nyitott");
    p.kattint(hely);

    // szövegnél a törlőgomb elé húzódik
    p.kattint(MEZO);
    p.gepel("tenger");
    let szoveggel = opciok_gomb(&p);
    assert!(
        szoveggel.0 < hely.0,
        "{szoveggel:?} nem a törlőgomb előtt áll"
    );
    p.kattint(szoveggel);
    assert!(nyitva(&p));
    Ok(())
}

#[test]
fn az_eszkoztar_kattintasa_nem_zarja_a_legordulot() -> Result<(), String> {
    let mut p = Proba::uj("keresesi-opciok-eszkoztar")?;
    nyit(&mut p);

    p.kattint(CSILLAG);
    p.var(&["Tenger-reggel.png", "hegy.png"])?;
    assert!(nyitva(&p), "az eszköztár kattintása bezárta");
    assert_eq!(szoveg(&p), "2 találat: csillagozott");

    // a menüsor megnyitása viszont zárja
    p.kattint(FOMENU);
    assert!(!nyitva(&p), "a nyitott menü mellett nyitva maradt");
    Ok(())
}

#[test]
fn a_mezoben_az_esc_a_keresest_torli_a_legordulo_nyitva_marad() -> Result<(), String> {
    let mut p = Proba::uj("keresesi-opciok-mezo-esc")?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    p.kattint(opciok_gomb(&p));
    p.kattint(MEZO);
    assert!(nyitva(&p), "a mezőbe kattintás bezárta");

    p.esc();
    assert_eq!(p.mezo(), "");
    p.var(&MIND)?;
    assert!(nyitva(&p), "a mező Esc-je a legördülőt is bezárta");
    assert_eq!(szoveg(&p), "");
    Ok(())
}

#[test]
fn az_opcio_utan_az_esc_a_legordulot_zarja_es_a_szuro_marad() -> Result<(), String> {
    let mut p = Proba::uj("keresesi-opciok-opcio-esc")?;
    nyit(&mut p);
    p.kattint(MEZO);
    p.kattint(opcio(&p, true));
    p.kivar()?;
    assert!(nyitva(&p), "a kapcsoló bezárta a legördülőt");

    p.esc();
    assert!(!nyitva(&p), "az Esc nem zárta be");
    assert!(sav(&p).get_arc_aktiv(), "az Esc a szűrőt is törölte");
    Ok(())
}

#[test]
fn az_arc_es_duplikatum_opcio_valodi_egere_esemenyre_a_racsot_szuri() -> Result<(), String> {
    let mut p = Proba::uj("keresesi-opciok-szuro")?;
    p.var(&MIND)?;

    nyit(&mut p);
    p.kattint(opcio(&p, true));
    p.kivar()?;
    assert!(sav(&p).get_arc_aktiv(), "az arc-opció nem kapcsolt be");
    assert!(
        p.lathato().is_empty(),
        "arcadat nélkül a PicasaPy szerint üres rács kell"
    );
    assert_eq!(szoveg(&p), "0 találat: arc");

    p.kattint(opcio(&p, true));
    p.kivar()?;
    assert!(!sav(&p).get_arc_aktiv(), "az arc-opció nem kapcsolt ki");
    p.var(&MIND)?;

    // 675 és 685 px-es ablakmagasságnál is a kapcsolóra esik a kattintás
    for magassag in [675, 685] {
        p.ablak.set_size(PhysicalSize::new(1000, magassag));
        p.kattint(opcio(&p, false));
        p.kivar()?;
        assert!(
            sav(&p).get_dupe_aktiv(),
            "a duplikátum-opció nem kapcsolt be"
        );
        p.var(&MASODPELDANYOK)?;

        p.kattint(opcio(&p, false));
        p.kivar()?;
        assert!(
            !sav(&p).get_dupe_aktiv(),
            "a duplikátum-opció nem kapcsolt ki"
        );
        p.var(&MIND)?;
    }
    Ok(())
}

#[test]
fn a_masodpeldany_mod_a_savszoveget_irja_es_a_jelzo_gomb_kivezet() -> Result<(), String> {
    let mut p = Proba::uj("keresesi-opciok-dupe")?;
    p.var(&MIND)?;
    nyit(&mut p);
    p.kattint(opcio(&p, false));
    p.kivar()?;
    p.var(&MASODPELDANYOK)?;
    assert_eq!(
        szoveg(&p),
        "2 mappa / 5 kép látható (0,000 másodperc) 0,0 GB"
    );

    p.kattint(KINT);
    p.kattint(DUPE_JELZO);
    assert!(!sav(&p).get_dupe_aktiv(), "a jelző gomb nem vezetett ki");
    p.var(&MIND)?;
    Ok(())
}

#[test]
fn a_masodpeldany_modbol_az_esc_es_a_gepeles_is_kivezet() -> Result<(), String> {
    let mut p = Proba::uj("keresesi-opciok-dupe-esc")?;
    p.var(&MIND)?;
    nyit(&mut p);
    p.kattint(opcio(&p, false));
    p.kivar()?;
    p.kattint(KINT);
    p.esc();
    assert!(!sav(&p).get_dupe_aktiv(), "az Esc nem vezetett ki");
    p.var(&MIND)?;

    nyit(&mut p);
    p.kattint(opcio(&p, false));
    p.kivar()?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    assert!(!sav(&p).get_dupe_aktiv(), "a gépelés nem vezetett ki");
    Ok(())
}

#[test]
fn az_arc_szuro_az_eszkoztar_gombjaval_es_a_legordulobol_is_mukodik() -> Result<(), String> {
    let mut p = Proba::uj("keresesi-opciok-arc")?;
    p.var(&MIND)?;
    arcot_jelol(&p)?;

    p.kattint(ARC);
    p.kivar()?;
    p.var(&["hegy.png"])?;
    nyit(&mut p);
    assert_eq!(szoveg(&p), "1 találat: arc");

    p.kattint(opcio(&p, true));
    p.var(&MIND)?;
    Ok(())
}

#[test]
fn a_keresesi_beallitasok_a_picasapy_keresesi_szoveget_mutatjak() -> Result<(), String> {
    let mut p = Proba::uj("keresesi-opciok-eredmeny")?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;

    p.kattint(opciok_gomb(&p));
    assert_eq!(szoveg(&p), "Találatok a(z) \"tenger\" kifejezésre");
    Ok(())
}

#[test]
fn a_darabszam_ezres_tagolasu() {
    assert_eq!(ezres(7), "7");
    assert_eq!(ezres(999), "999");
    assert_eq!(ezres(1000), "1\u{a0}000");
    assert_eq!(ezres(1_234_567), "1\u{a0}234\u{a0}567");
}

/// A PicasaPy referenciaképeinek mappája.
fn picasapy_referencia() -> Result<PathBuf, String> {
    crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-keresesi-opciok",
        "keresesi_opciok_picasapy.py",
        Some("PICARUST_PICASAPY_KERESES_DIR"),
    )
}

pub(super) fn kepernyo(p: &mut Proba) -> Result<RgbImage, String> {
    // az egér a PicasaPy-méréshez hasonlóan elhagyja a gombokat, hogy ne legyen rámutatás
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(5.0, 400.0),
    });
    p.kezelo.utem(&p.app);
    slint::platform::update_timers_and_animations();
    let meret = p.ablak.size();
    let nyers: Vec<u8> = rajz(&p.ablak)
        .iter()
        .flat_map(|kp| [kp.r, kp.g, kp.b])
        .collect();
    RgbImage::from_raw(meret.width, meret.height, nyers)
        .ok_or_else(|| "a kirajzolt puffer mérete nem egyezik a képével".to_string())
}

/// A keret sötét, szöveg nélküli vízszintes képpontsora.
fn sotet_sor_szakasza(kep: &RgbImage, y: u32, x0: u32, x1: u32) -> Option<(u32, u32)> {
    if y >= kep.height() || x0 >= x1 || x1 > kep.width() {
        return None;
    }
    let mut legjobb = None;
    let mut kezdet = None;
    for x in x0..=x1 {
        let sotet = x < x1 && kep.get_pixel(x, y).0.iter().all(|csatorna| *csatorna < 220);
        if sotet && kezdet.is_none() {
            kezdet = Some(x);
        } else if !sotet {
            if let Some(bal) = kezdet.take() {
                if legjobb.is_none_or(|(regi_bal, regi_jobb)| regi_jobb - regi_bal < x - bal) {
                    legjobb = Some((bal, x));
                }
            }
        }
    }
    legjobb.filter(|(bal, jobb)| jobb - bal >= 100)
}

/// Egy elem összevetése: a PicasaPy-ban és itt is a saját helyéről kivágva.
pub(super) struct Elem {
    pub(super) allapot: &'static str,
    pub(super) py_kep: &'static str,
    pub(super) py_hely: (u32, u32),
    pub(super) hely: (u32, u32),
    pub(super) meret: (u32, u32),
}

pub(super) fn merj(mappa: &Path, kep: &RgbImage, elem: &Elem) -> Result<Option<String>, String> {
    let ut = mappa.join(elem.py_kep);
    let py = image::open(&ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
        .into_rgb8();
    let (szeles, magas) = elem.meret;
    let vag = |forras: &RgbImage, (x, y): (u32, u32)| {
        imageops::crop_imm(forras, x, y, szeles, magas).to_image()
    };
    let (vart, kapott) = (vag(&py, elem.py_hely), vag(kep, elem.hely));
    let e = crate::kepernyokep::kepek_osszevetese(&vart, &kapott, 64)?;
    writeln!(
        std::io::stdout().lock(),
        "FELULETHUSEG: {} terulet={},{},{szeles}x{magas} kuszob=64 eltero={}/{}",
        elem.allapot,
        elem.hely.0,
        elem.hely.1,
        e.eltero_pixel,
        e.osszes_pixel
    )
    .map_err(|h| h.to_string())?;
    Ok((!e.egyezik(0.05))
        .then(|| format!("{}: {:.2}% eltérés", elem.allapot, e.eltero_arany() * 100.0)))
}

#[test]
fn a_legordulo_es_a_gombjai_a_picasapy_kepevel_egyeznek() -> Result<(), String> {
    let mappa = picasapy_referencia()?;
    for fajl in [
        "1000/picasapy-mezo-szoveg.png",
        "1000/picasapy-nyitva-kereses.png",
        "1000/picasapy-arc.png",
        "1000/picasapy-dupe.png",
    ] {
        crate::kepernyokep::referencia_mappabol(
            &mappa,
            "picasapy-keresesi-opciok",
            fajl,
            "keresesi_opciok_picasapy.py",
        )?;
    }
    let mut hibak = Vec::new();
    let mut p = Proba::uj("keresesi-opciok-kep")?;
    p.var(&MIND)?;

    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    let kep = kepernyo(&mut p)?;
    hibak.extend(merj(
        &mappa,
        &kep,
        &Elem {
            allapot: "kereso-nyito-gomb",
            py_kep: "1000/picasapy-mezo-szoveg.png",
            py_hely: (908, 39),
            hely: (908, 39),
            meret: (20, 18),
        },
    )?);

    p.kattint(opciok_gomb(&p));
    let kep = kepernyo(&mut p)?;
    hibak.extend(merj(
        &mappa,
        &kep,
        &Elem {
            allapot: "legordulo-kereses",
            py_kep: "1000/picasapy-nyitva-kereses.png",
            py_hely: (673, 64),
            hely: (673, 64),
            meret: (280, 101),
        },
    )?);

    // keresés nélkül: arc, majd másodpéldány
    p.kattint(MEZO);
    p.esc();
    p.var(&MIND)?;
    p.kattint(opcio(&p, true));
    p.kivar()?;
    let kep = kepernyo(&mut p)?;
    hibak.extend(merj(
        &mappa,
        &kep,
        &Elem {
            allapot: "legordulo-arc",
            py_kep: "1000/picasapy-arc.png",
            py_hely: (673, 64),
            hely: (673, 64),
            meret: (280, 101),
        },
    )?);

    p.kattint(opcio(&p, true));
    p.kivar()?;
    p.kattint(opcio(&p, false));
    p.kivar()?;
    p.var(&MASODPELDANYOK)?;
    let kep = kepernyo(&mut p)?;
    hibak.extend(merj(
        &mappa,
        &kep,
        &Elem {
            allapot: "legordulo-masodpeldany",
            py_kep: "1000/picasapy-dupe.png",
            py_hely: (673, 64),
            hely: (673, 64),
            meret: (280, 101),
        },
    )?);
    hibak.extend(merj(
        &mappa,
        &kep,
        &Elem {
            allapot: "masodpeldany-jelzo",
            py_kep: "1000/picasapy-dupe.png",
            py_hely: (473, 41),
            hely: (473, 37),
            meret: (22, 20),
        },
    )?);

    assert!(hibak.is_empty(), "{hibak:?}");
    Ok(())
}

#[test]
fn a_keresomezo_es_a_legordulo_helye_a_picasapy_meresehez_igazodik() -> Result<(), String> {
    let mappa = picasapy_referencia()?;
    for fajl in [
        "1000/picasapy-nyitva-kereses.png",
        "1280/picasapy-nyitva-kereses.png",
    ] {
        crate::kepernyokep::referencia_mappabol(
            &mappa,
            "picasapy-keresesi-opciok",
            fajl,
            "keresesi_opciok_picasapy.py",
        )?;
    }
    let mut hibak = Vec::new();
    let mut p = Proba::uj("keresesi-opciok-elrendezes-462")?;
    p.var(&MIND)?;

    // A PicasaPy mindkét ablakméreténél futtatott offscreen mérésből származó adatok.
    for (szelesseg, mezo_x, mezo_szel, mezo_jobb, legordulo_x, gomb_x, kepnev) in [
        (
            1000_u32,
            638_u32,
            315_u32,
            953_u32,
            673_u32,
            681_u32,
            "1000/picasapy-nyitva-kereses.png",
        ),
        (
            1280_u32,
            750_u32,
            483_u32,
            1233_u32,
            953_u32,
            961_u32,
            "1280/picasapy-nyitva-kereses.png",
        ),
    ] {
        p.ablak.set_size(PhysicalSize::new(szelesseg, 680));
        p.kattint((szelesseg as f32 - 300.0, 46.5));
        if p.mezo().is_empty() {
            p.gepel("tenger");
            p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
        }
        if !nyitva(&p) {
            p.kattint(opciok_gomb(&p));
        }
        if !nyitva(&p) {
            hibak.push(format!("a legördülő nem nyílt ki {szelesseg}px-nél"));
            continue;
        }

        let kep = kepernyo(&mut p)?;
        let py_ut = mappa.join(kepnev);
        let py = image::open(&py_ut)
            .map_err(|hiba| format!("{} nem olvasható: {hiba}", py_ut.display()))?
            .into_rgb8();
        let mezo_jobb_pr = opciok_gomb(&p).0 + 35.0;
        println!(
            "FELULETPOZICIO: keresomezo-{szelesseg} PicasaPy=({mezo_x},36,{mezo_szel},24) PicaRust=jobb:{mezo_jobb_pr:.1}"
        );
        if (mezo_jobb_pr - mezo_jobb as f32).abs() > 3.0 {
            hibak.push(format!(
                "a keresőmező jobb széle {szelesseg}px-nél {mezo_jobb_pr:.1}, várt {mezo_jobb}"
            ));
        }

        for (sor, nev) in [(36_u32, "felso"), (59_u32, "also")] {
            let roi_x = mezo_x.saturating_sub(4);
            let roi_jobb = (mezo_x + mezo_szel + 4).min(kep.width());
            let py_szakasz = sotet_sor_szakasza(&py, sor, roi_x, roi_jobb);
            let pr_szakasz = sotet_sor_szakasza(&kep, sor, roi_x, roi_jobb);
            println!(
                "FELULETPOZICIO: keresomezo-{szelesseg}-{nev} PicasaPy={py_szakasz:?} PicaRust={pr_szakasz:?}"
            );
            match (py_szakasz, pr_szakasz) {
                (Some((py_bal, py_jobb)), Some((pr_bal, pr_jobb)))
                    if py_bal.abs_diff(pr_bal) <= 3 && py_jobb.abs_diff(pr_jobb) <= 3 => {}
                _ => hibak.push(format!(
                    "a keresőmező {nev} kerete {szelesseg}px-nél nem egyezik: PicasaPy={py_szakasz:?}, PicaRust={pr_szakasz:?}"
                )),
            }
            let allapot = match (szelesseg, nev) {
                (1000, "felso") => "eszkoztar-keresomezo-1000-felso",
                (1000, _) => "eszkoztar-keresomezo-1000-also",
                (1280, "felso") => "eszkoztar-keresomezo-1280-felso",
                _ => "eszkoztar-keresomezo-1280-also",
            };
            if let Some(hiba) = merj(
                &mappa,
                &kep,
                &Elem {
                    allapot,
                    py_kep: kepnev,
                    py_hely: (mezo_x, sor),
                    hely: (mezo_x, sor),
                    meret: (mezo_szel, 1),
                },
            )? {
                hibak.push(hiba);
            }
        }

        let arc = opcio(&p, true);
        let dupe = opcio(&p, false);
        let legordulo_pr_x = arc.0 - 113.5;
        println!(
            "FELULETPOZICIO: legordulo-{szelesseg} PicasaPy=({legordulo_x},64,280,101) PicaRust-x={legordulo_pr_x:.1}; arc PicasaPy=({},108.5) PicaRust=({:.1},{:.1}); dupe PicasaPy=({},142.5) PicaRust=({:.1},{:.1})",
            gomb_x + 105,
            arc.0,
            arc.1,
            gomb_x + 105,
            dupe.0,
            dupe.1,
        );
        for (nev, mert, vart) in [
            ("legördülő bal széle", legordulo_pr_x, legordulo_x as f32),
            ("arc gomb középpontja", arc.0, gomb_x as f32 + 105.5),
            ("arc gomb függőleges középpontja", arc.1, 108.5),
            ("másodpéldány gomb függőleges középpontja", dupe.1, 142.5),
        ] {
            if (mert - vart).abs() > 3.0 {
                hibak.push(format!(
                    "{nev} {szelesseg}px-nél {mert:.1}, PicasaPy {vart:.1}"
                ));
            }
        }

        for (sor, nev, py_x, meret) in [
            (64_u32, "legordulo-keret", legordulo_x, 280_u32),
            (94_u32, "legordulo-arc-felso", gomb_x, 211_u32),
            (122_u32, "legordulo-arc-also", gomb_x, 211_u32),
            (128_u32, "legordulo-dupe-felso", gomb_x, 211_u32),
            (156_u32, "legordulo-dupe-also", gomb_x, 211_u32),
        ] {
            if sor != 64 {
                let roi_x = py_x.saturating_sub(4);
                let roi_jobb = (py_x + meret + 4).min(kep.width());
                let py_szakasz = sotet_sor_szakasza(&py, sor, roi_x, roi_jobb);
                let pr_szakasz = sotet_sor_szakasza(&kep, sor, roi_x, roi_jobb);
                println!(
                    "FELULETPOZICIO: {nev}-{szelesseg} PicasaPy={py_szakasz:?} PicaRust={pr_szakasz:?}"
                );
                match (py_szakasz, pr_szakasz) {
                    (Some((py_bal, py_jobb)), Some((pr_bal, pr_jobb)))
                        if py_bal.abs_diff(pr_bal) <= 3 && py_jobb.abs_diff(pr_jobb) <= 3 => {}
                    _ => hibak.push(format!(
                        "{nev} {szelesseg}px-nél nem egyezik: PicasaPy={py_szakasz:?}, PicaRust={pr_szakasz:?}"
                    )),
                }
            }
            let allapot = match (szelesseg, nev) {
                (1000, "legordulo-keret") => "legordulo-kereses-1000-keret",
                (1000, "legordulo-arc-felso") => "legordulo-kereses-1000-arc-felso",
                (1000, "legordulo-arc-also") => "legordulo-kereses-1000-arc-also",
                (1000, "legordulo-dupe-felso") => "legordulo-kereses-1000-dupe-felso",
                (1000, _) => "legordulo-kereses-1000-dupe-also",
                (1280, "legordulo-keret") => "legordulo-kereses-1280-keret",
                (1280, "legordulo-arc-felso") => "legordulo-kereses-1280-arc-felso",
                (1280, "legordulo-arc-also") => "legordulo-kereses-1280-arc-also",
                (1280, "legordulo-dupe-felso") => "legordulo-kereses-1280-dupe-felso",
                _ => "legordulo-kereses-1280-dupe-also",
            };
            if let Some(hiba) = merj(
                &mappa,
                &kep,
                &Elem {
                    allapot,
                    py_kep: kepnev,
                    py_hely: (py_x, sor),
                    hely: (py_x, sor),
                    meret: (meret, 1),
                },
            )? {
                hibak.push(hiba);
            }
        }
    }

    assert!(hibak.is_empty(), "{hibak:?}");
    Ok(())
}
