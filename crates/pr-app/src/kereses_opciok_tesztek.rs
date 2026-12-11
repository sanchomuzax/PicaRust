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
const MEZO_JOBB: f32 = 860.0;

const MASODPELDANYOK: [&str; 5] = [
    "kutya.png",
    "tenger-este.png",
    "Árvíz.png",
    "Tenger-reggel.png",
    "hegy.png",
];

fn opciok_gomb(p: &Proba) -> (f32, f32) {
    (
        p.app.get_keresesi_opcio_gomb_x() as f32,
        p.app.get_keresesi_opcio_gomb_y() as f32,
    )
}

fn opcio(p: &Proba, arc: bool) -> (f32, f32) {
    if arc {
        (
            p.app.get_keresesi_opcio_arc_x() as f32,
            p.app.get_keresesi_opcio_arc_y() as f32,
        )
    } else {
        (
            p.app.get_keresesi_opcio_dupe_x() as f32,
            p.app.get_keresesi_opcio_dupe_y() as f32,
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

/// A PicasaPy referenciaképeinek mappája; `None`, ha nincs lemérve.
fn picasapy_referencia() -> Option<PathBuf> {
    if let Some(mappa) = std::env::var_os("PICARUST_PICASAPY_KERESES_DIR") {
        return Some(PathBuf::from(mappa));
    }
    let alap = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)?
        .join(".meres")
        .join("picasapy-keresesi-opciok");
    alap.join("picasapy-dupe.png").is_file().then_some(alap)
}

fn kepernyo(p: &mut Proba) -> Result<RgbImage, String> {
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

/// Egy elem összevetése: a PicasaPy-ban és itt is a saját helyéről kivágva.
struct Elem {
    allapot: &'static str,
    py_kep: &'static str,
    py_hely: (u32, u32),
    hely: (u32, u32),
    meret: (u32, u32),
}

fn merj(mappa: &Path, kep: &RgbImage, elem: &Elem) -> Result<Option<String>, String> {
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
        "FELULETHUSEG: {} kuszob=64 eltero={}/{}",
        elem.allapot,
        e.eltero_pixel,
        e.osszes_pixel
    )
    .map_err(|h| h.to_string())?;
    Ok((!e.egyezik(0.05))
        .then(|| format!("{}: {:.2}% eltérés", elem.allapot, e.eltero_arany() * 100.0)))
}

#[test]
fn a_legordulo_es_a_gombjai_a_picasapy_kepevel_egyeznek() -> Result<(), String> {
    let Some(mappa) = picasapy_referencia() else {
        return writeln!(
            std::io::stdout().lock(),
            "FELULETHUSEG: kimarad, nincs PicasaPy-referencia (.meres)"
        )
        .map_err(|h| h.to_string());
    };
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
            py_kep: "picasapy-mezo-szoveg.png",
            py_hely: (908, 39),
            hely: (815, 37),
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
            py_kep: "picasapy-nyitva-kereses.png",
            py_hely: (673, 64),
            hely: (580, 64),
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
            py_kep: "picasapy-arc.png",
            py_hely: (673, 64),
            hely: (580, 64),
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
            py_kep: "picasapy-dupe.png",
            py_hely: (654, 64),
            hely: (580, 64),
            meret: (280, 101),
        },
    )?);
    hibak.extend(merj(
        &mappa,
        &kep,
        &Elem {
            allapot: "masodpeldany-jelzo",
            py_kep: "picasapy-dupe.png",
            py_hely: (473, 41),
            hely: (473, 37),
            meret: (22, 20),
        },
    )?);

    assert!(hibak.is_empty(), "{hibak:?}");
    Ok(())
}
