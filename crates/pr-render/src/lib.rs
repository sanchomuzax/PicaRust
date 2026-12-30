//! Memóriában futó képeffekt-lánc. A csomag nem olvas és nem ír fájlt.
//!
//! Az `src/effektek/` mappába kizárólag effektet megvalósító `.rs` fájl kerüljön.
//! Minden effektfájlnak tartalmaznia kell a kisbetűs `NEV` belső nevet, a
//! `KANONIKUS_EFFEKTEK` vagy `OROKOLT_ALIASOK` egyikében szereplő pontos
//! `LANC_NEV` láncnevet, és ezt a függvényt:
//! `pub fn alkalmaz(kep: &image::RgbImage, parameterek: &[String]) -> Result<image::RgbImage, crate::Hiba>`.
//! A `NEV` értéke pontosan `LANC_NEV.to_ascii_lowercase()`. Paraméterszámot
//! effektfájl nem ad meg: a láncolvasó a PicasaPy-ból átvett, közös
//! `kanonikus_adatok.rs` táblát használja, és csak a táblában szereplő neveknél
//! ellenőriz paraméterszámot. A `build.rs` a fájlnevekből hozza létre a
//! modulokat és a feldolgozó-jegyzéket.
//!
//! Effektelvárás képpontértéke kizárólag a PicasaPy futtatott kimenetéből vagy
//! rögzített elvárásokból származhat; levezetésből nem szabad elvárt értéket írni.

mod doboz;
mod geometria;
mod kanonikus_adatok;
pub mod kepernyo_meret;
pub mod lanc;
pub mod lanc_or;
pub mod megjelenitesi_modok;
mod redeye;
pub mod reszeredmeny;
mod retouch;
mod szin_besorolas;
mod szoveg_betu_ttf;
pub mod szoveg_egy_reteg;
pub mod szoveg_forgato;
pub mod szoveg_horgony;
pub mod szoveg_keret;
pub mod szoveg_rajz;
pub mod szoveg_rajzolo;
pub mod szoveg_tordeles;
pub mod vagas;

pub use szin_besorolas::szintokenek;

use std::cell::Cell;
use std::fmt::{Display, Formatter};

#[derive(Debug, PartialEq, Eq)]
pub enum Hiba {
    IsmeretlenEffekt(String),
    HibasLanc(String),
    HibasParameter { effekt: String, ok: String },
}

impl Display for Hiba {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::IsmeretlenEffekt(nev) => write!(formatter, "Ismeretlen effekt: {nev}"),
            Self::HibasLanc(lanc) => write!(formatter, "Hibás effektlánc: {lanc}"),
            Self::HibasParameter { effekt, ok } => {
                write!(formatter, "Hibás paraméter, effekt: {effekt}: {ok}")
            }
        }
    }
}

impl std::error::Error for Hiba {}

pub(crate) type EffektAlkalmazo = fn(&image::RgbImage, &[String]) -> Result<image::RgbImage, Hiba>;

include!(concat!(env!("OUT_DIR"), "/effektek.rs"));

std::thread_local! {
    static GRAIN_SORSZAM: Cell<usize> = const { Cell::new(0) };
    static ALPHA_ALLAPOT: Cell<u8> = const { Cell::new(255) };
}

pub(crate) fn picasapy_float(nyers: &str) -> Option<f64> {
    let nyers = nyers.trim();
    let bajtok = nyers.as_bytes();
    if bajtok.iter().enumerate().any(|(index, bajt)| {
        *bajt == b'_'
            && (index == 0
                || index + 1 == bajtok.len()
                || !bajtok[index - 1].is_ascii_digit()
                || !bajtok[index + 1].is_ascii_digit())
    }) {
        return None;
    }
    let normalizalt = nyers.replace('_', "");
    let (negativ, szamjegyek) = if let Some(szamjegyek) = normalizalt.strip_prefix('-') {
        (true, szamjegyek)
    } else if let Some(szamjegyek) = normalizalt.strip_prefix('+') {
        (false, szamjegyek)
    } else {
        (false, normalizalt.as_str())
    };
    match szamjegyek.to_ascii_lowercase().as_str() {
        "nan" => Some(f64::NAN),
        "inf" | "infinity" => Some(if negativ {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        }),
        _ => normalizalt.parse::<f64>().ok(),
    }
}

pub(crate) fn grain_sorszam() -> usize {
    GRAIN_SORSZAM.with(Cell::get)
}

struct GrainSorszamVisszaallito(usize);

impl Drop for GrainSorszamVisszaallito {
    fn drop(&mut self) {
        GRAIN_SORSZAM.with(|sorszam| sorszam.set(self.0));
    }
}

fn grain_sorszam_kontextusban<T>(sorszam: usize, fut: impl FnOnce() -> T) -> T {
    GRAIN_SORSZAM.with(|aktualis| {
        let elozo = aktualis.replace(sorszam);
        let _visszaallito = GrainSorszamVisszaallito(elozo);
        fut()
    })
}

pub(crate) fn alpha_allapot() -> u8 {
    ALPHA_ALLAPOT.with(Cell::get)
}

struct AlphaAllapotVisszaallito(u8);

impl Drop for AlphaAllapotVisszaallito {
    fn drop(&mut self) {
        ALPHA_ALLAPOT.with(|allapot| allapot.set(self.0));
    }
}

fn alpha_allapot_kontextusban<T>(allapot: u8, fut: impl FnOnce() -> T) -> T {
    ALPHA_ALLAPOT.with(|aktualis| {
        let elozo = aktualis.replace(allapot);
        let _visszaallito = AlphaAllapotVisszaallito(elozo);
        fut()
    })
}

#[cfg(test)]
mod alpha_tabla_tesztek;
#[cfg(test)]
mod retouch_maradek_tesztek;
#[cfg(test)]
mod retouch_meres_tesztek;
#[cfg(test)]
mod szintokenek_tesztek;
#[cfg(test)]
mod ures_kep_tesztek;

pub fn ismert_effektek() -> Vec<&'static str> {
    let mut nevek: Vec<_> = effektek::JEGYZEK
        .iter()
        .filter(|(_, lanc_nev, _)| !kanonikus_adatok::OROKOLT_ALIASOK.contains(lanc_nev))
        .map(|(nev, _, _)| *nev)
        .collect();
    nevek.sort_unstable();
    nevek
}

pub(crate) fn effekt_nev_es_parameterek(lanc_nev: &str) -> Option<(String, Option<usize>)> {
    // Az örökölt alias a PicasaPy olvasóágában nem kap paraméterszám-korlátot.
    if kanonikus_adatok::OROKOLT_ALIASOK.contains(&lanc_nev) {
        return Some((lanc_nev.to_owned(), None));
    }
    if !kanonikus_adatok::KANONIKUS_EFFEKTEK.contains(&lanc_nev) {
        return None;
    }
    let parameterek = kanonikus_adatok::PARAMETER_SZAMOK
        .iter()
        .find(|(nev, _)| *nev == lanc_nev)
        .map(|(_, darab)| *darab);
    Some((lanc_nev.to_ascii_lowercase(), parameterek))
}

fn alkalmaz_lepest(
    kep: &image::RgbImage,
    lepes: &lanc::Lepes,
    grain_sorszam: usize,
    alpha_allapot: u8,
) -> Result<image::RgbImage, Hiba> {
    // A retus és a vörösszem történeti, régióadatot hordozó lépés, mint a
    // vágás: nem az effektjegyzékből fut, elvárásadatuk sincs a kanonikus
    // effektek között.
    if lepes.nev == "retouch" {
        return retouch::alkalmaz(kep, &lepes.parameterek);
    }
    if lepes.nev == "redeye" {
        return redeye::alkalmaz(kep, &lepes.parameterek);
    }
    let alkalmaz = effektek::JEGYZEK
        .iter()
        .find(|(nev, _, _)| *nev == lepes.nev)
        .map(|(_, _, alkalmaz)| *alkalmaz)
        .ok_or_else(|| Hiba::IsmeretlenEffekt(lepes.nev.clone()))?;
    if matches!(lepes.nev.as_str(), "grain" | "grain2") {
        grain_sorszam_kontextusban(grain_sorszam, || alkalmaz(kep, &lepes.parameterek))
    } else if matches!(
        lepes.nev.as_str(),
        "picnikgrain" | "polaroid" | "dropshadow" | "museummatte"
    ) {
        alpha_allapot_kontextusban(alpha_allapot, || alkalmaz(kep, &lepes.parameterek))
    } else {
        alkalmaz(kep, &lepes.parameterek)
    }
}

const ALPHA_WORKER_OUTPUTS: &[(&str, u8)] = &[
    ("ansel", 255),
    ("blur", 0),
    ("dir_brite", 0),
    ("dir_sharp", 0),
    ("dir_sat", 0),
    ("shadow", 0),
    ("autobacklight", 255),
    ("autocontrast", 255),
    ("autocolor", 255),
    ("autolight", 255),
    ("backlight", 255),
    ("boost", 255),
    ("border", 255),
    ("cinemascope", 255),
    ("colorfix", 255),
    ("colortemp", 255),
    ("comicize", 255),
    ("contrast", 255),
    ("desat", 255),
    ("dir_tint", 255),
    ("dropshadow", 255),
    ("enhance", 255),
    ("finetune", 255),
    ("finetune2", 255),
    ("fill", 255),
    ("grain", 255),
    ("grain2", 255),
    ("glow", 255),
    ("glow2", 255),
    ("linblur", 255),
    ("localcontrast", 255),
    ("museummatte", 255),
    ("picnikgrain", 255),
    ("polaroid", 255),
    ("radblur", 255),
    ("rainbow", 255),
    ("radsat", 255),
    ("roundededges", 255),
    ("sat", 255),
    ("sixties", 255),
    ("tint", 255),
    ("triple", 255),
    ("triple2", 255),
    ("triple3", 255),
    ("warm", 255),
    ("whitept", 255),
];

const ALPHA_SOURCE_PRESERVING_WORKERS: &[&str] = &[
    "bw", "gamma", "invert", "radtint", "redeye", "retouch", "sepia", "tilt", "unsharp", "unsharp2",
];

const ALPHA_FADE_BLENDERS: &[(&str, usize)] = &[
    ("crossprocess", 0),
    ("focalzoom", 5),
    ("hdr", 2),
    ("heatmap", 1),
    ("holga", 2),
    ("ir", 0),
    ("lomo", 1),
    ("matte", 2),
    ("neon", 0),
    ("nightvision", 2),
    ("orton", 2),
    ("pencilsketch", 2),
    ("picnikfocalpixelate", 5),
    ("picniktint", 0),
    ("pixelate", 2),
    ("quantizepalette", 2),
    ("reanimatedeyecolor", 1),
    ("soften", 1),
    ("twotone", 2),
    ("vignette", 2),
];

const ALPHA_NO_WORKER_OPS: &[&str] = &[
    "crop",
    "crop64",
    "debug",
    "focalpixelate",
    "movieend",
    "moviestart",
    "picnik",
    "rot",
    "save",
];

fn alpha_utan_munkas(nev: &str, parameterek: &[String], elotte: u8) -> u8 {
    if ALPHA_SOURCE_PRESERVING_WORKERS.contains(&nev) || ALPHA_NO_WORKER_OPS.contains(&nev) {
        return elotte;
    }
    if let Some((_, index)) = ALPHA_FADE_BLENDERS
        .iter()
        .find(|(worker, _)| *worker == nev)
    {
        let alap = if nev == "soften" { 50.0 } else { 0.0 };
        let fade = parameterek
            .get(*index)
            .map_or(Some(alap), |nyers| crate::picasapy_float(nyers));
        return match fade {
            None => elotte,
            Some(ertek) if ertek >= 100.0 => elotte,
            Some(_) => 255,
        };
    }
    ALPHA_WORKER_OUTPUTS
        .iter()
        .find(|(worker, _)| *worker == nev)
        .map_or(elotte, |(_, alpha)| *alpha)
}

fn szemcse_lepes(nev: &str) -> bool {
    matches!(nev, "grain" | "grain2")
}

/// A PicasaPy-val egyezően az érvényes láncelőtagot dolgozza fel.
///
/// Az első hibás vagy ismeretlen tag után az olvasó megáll. A hibás paraméterű
/// effektlépés kimarad, a következő érvényes lépés viszont továbbra is lefut.
pub fn alkalmaz(lanc: &str, kep: &image::RgbImage) -> Result<image::RgbImage, Hiba> {
    let ertelmezett = lanc::ertelmez(lanc);
    let mut eredmeny = kep.clone();
    let mut grain_sorszam = 0;
    let mut alpha_allapot = 255;
    for lepes in ertelmezett.lepesek {
        if let Ok(uj_kep) = alkalmaz_lepest(&eredmeny, &lepes, grain_sorszam, alpha_allapot) {
            eredmeny = uj_kep;
            alpha_allapot = alpha_utan_munkas(&lepes.nev, &lepes.parameterek, alpha_allapot);
            if szemcse_lepes(&lepes.nev) {
                grain_sorszam += 1;
            }
        }
    }
    Ok(eredmeny)
}

/// Szigorúan alkalmazza a teljes láncot, és hibát ad csonkolás vagy kihagyott lépés esetén.
pub fn alkalmaz_szigoruan(lanc: &str, kep: &image::RgbImage) -> Result<image::RgbImage, Hiba> {
    let ertelmezett = lanc::ertelmez(lanc);
    if let Some(ok) = ertelmezett.elvagva {
        return Err(Hiba::HibasLanc(ok));
    }

    let mut eredmeny = kep.clone();
    let mut grain_sorszam = 0;
    let mut alpha_allapot = 255;
    for lepes in ertelmezett.lepesek {
        eredmeny = alkalmaz_lepest(&eredmeny, &lepes, grain_sorszam, alpha_allapot)?;
        alpha_allapot = alpha_utan_munkas(&lepes.nev, &lepes.parameterek, alpha_allapot);
        if szemcse_lepes(&lepes.nev) {
            grain_sorszam += 1;
        }
    }
    Ok(eredmeny)
}

#[cfg(test)]
mod tesztek {
    use super::{
        alkalmaz, alkalmaz_szigoruan, alpha_utan_munkas, effektek, Hiba, ALPHA_FADE_BLENDERS,
        ALPHA_NO_WORKER_OPS, ALPHA_SOURCE_PRESERVING_WORKERS, ALPHA_WORKER_OUTPUTS,
    };
    use crate::kanonikus_adatok::{KANONIKUS_EFFEKTEK, OROKOLT_ALIASOK};
    use crate::lanc;
    use std::collections::HashSet;

    fn tesztkep() -> image::RgbImage {
        image::RgbImage::from_pixel(1, 1, image::Rgb([81, 139, 204]))
    }

    #[test]
    fn effektjegyzek_nevei_nem_ures_kisbetusek_es_egyediek() {
        let mut nevek = HashSet::new();
        let mut lanc_nevek = HashSet::new();

        assert!(!effektek::JEGYZEK.is_empty(), "Üres az effektjegyzék");
        for (nev, lanc_nev, _) in effektek::JEGYZEK {
            assert!(!nev.is_empty(), "Üres NEV szerepel az effektjegyzékben");
            assert!(nev.chars().all(|karakter| !";=,".contains(karakter)));
            assert!(lanc_nev.chars().all(|karakter| !";=,".contains(karakter)));
            assert_eq!(*nev, nev.to_ascii_lowercase(), "A NEV nem kisbetűs: {nev}");
            assert!(nevek.insert(*nev), "Ismétlődő NEV: {nev}");
            assert!(
                lanc_nevek.insert(*lanc_nev),
                "Ismétlődő LANC_NEV: {lanc_nev}"
            );
            assert!(
                KANONIKUS_EFFEKTEK.contains(lanc_nev) || OROKOLT_ALIASOK.contains(lanc_nev),
                "A LANC_NEV sem kanonikus, sem örökölt alias: {lanc_nev}"
            );
            assert_eq!(
                *nev,
                lanc_nev.to_ascii_lowercase(),
                "A NEV és a LANC_NEV kisbetűs alakja eltér: {nev}, {lanc_nev}"
            );
        }
    }

    #[test]
    fn sepia_szerepel_az_effektjegyzekben() {
        assert!(
            effektek::JEGYZEK.iter().any(|(nev, _, _)| *nev == "sepia"),
            "A sepia effekt nincs regisztrálva"
        );
    }

    #[test]
    fn nem_veges_boost_parameternel_az_alaperteket_hasznalja() {
        let kep = tesztkep();
        let alap = alkalmaz("Boost=1;", &kep);

        for ertek in ["nan", "inf", "1e999"] {
            assert_eq!(alkalmaz(&format!("Boost=1,{ertek};"), &kep), alap);
        }
    }

    #[test]
    fn nagy_veges_boost_parameternel_visszateres_utan_is_ervenyes_a_kimenet() {
        let kep = tesztkep();

        assert!(matches!(
            alkalmaz("Boost=1,1e300;", &kep),
            Ok(ref kimenet) if kimenet.dimensions() == kep.dimensions()
        ));
        assert!(matches!(
            alkalmaz_szigoruan("Boost=1,1e300;", &kep),
            Ok(ref kimenet) if kimenet.dimensions() == kep.dimensions()
        ));
    }

    #[test]
    fn negativ_boost_is_lefut_a_lancban() {
        let kep = tesztkep();

        assert_eq!(
            alkalmaz("Boost=1,-50;", &kep),
            Ok(image::RgbImage::from_pixel(
                1,
                1,
                image::Rgb([91, 119, 150])
            ))
        );
    }

    #[test]
    fn szazotvenes_boost_a_picasapy_kimenetet_adja() {
        let kep = image::RgbImage::from_pixel(1, 1, image::Rgb([81, 139, 204]));

        assert_eq!(
            alkalmaz("Boost=1,150;", &kep),
            Ok(image::RgbImage::from_pixel(1, 1, image::Rgb([0, 255, 255])))
        );
    }

    #[test]
    fn melegites_utan_a_lanc_folytatodik() {
        let kep = tesztkep();
        let warm_es_invert = alkalmaz("warm=1;Invert=1;", &kep);
        let csak_invert = alkalmaz("Invert=1;", &kep);

        assert_ne!(warm_es_invert, csak_invert);
        assert_eq!(
            warm_es_invert,
            alkalmaz("warm=1;", &kep).and_then(|melegitett| alkalmaz("Invert=1;", &melegitett))
        );
    }

    #[test]
    fn szigoru_alkalmazas_elfogadja_a_kanonikus_warm_lepest() {
        let kep = tesztkep();

        assert_eq!(
            alkalmaz_szigoruan("warm=1;Invert=1;", &kep),
            alkalmaz("warm=1;Invert=1;", &kep)
        );
    }

    #[test]
    fn kanonikus_feldolgozo_nelkuli_lepes_kimarad_es_a_lanc_folytatodik() {
        let kep = tesztkep();

        assert_eq!(
            alkalmaz("save=1;Invert=1;", &kep),
            alkalmaz("Invert=1;", &kep)
        );
    }

    #[test]
    fn szigoru_alkalmazas_hibat_ad_kanonikus_feldolgozo_nelkuli_lepesre() {
        let kep = tesztkep();

        assert_eq!(
            alkalmaz_szigoruan("save=1;Invert=1;", &kep),
            Err(Hiba::IsmeretlenEffekt("save".to_owned()))
        );
    }

    #[test]
    fn moviestart_parameterekkel_is_tovabbengedi_a_lancot() {
        let kep = tesztkep();

        assert_eq!(
            alkalmaz("moviestart=1,5;Invert=1;", &kep),
            alkalmaz("Invert=1;", &kep)
        );
    }

    #[test]
    fn regi_desat_alias_tovabbengedi_a_lancot() {
        let kep = tesztkep();

        assert_eq!(
            alkalmaz("desat=1;Invert=1;", &kep),
            Ok(image::RgbImage::from_pixel(
                1,
                1,
                image::Rgb([122, 122, 122])
            ))
        );
        assert_eq!(lanc::ertelmez("desat=1,1,2,3;Invert=1;").lepesek.len(), 2);
        let tobb_param = lanc::ertelmez("desat=1,1,2,3,4;Invert=1;");
        assert_eq!(tobb_param.lepesek.len(), 2);
        assert_eq!(tobb_param.elvagva, None);
        assert!(lanc::ertelmez("Desat=1;Invert=1;").elvagva.is_some());
    }

    #[test]
    fn movieend_parameterekkel_is_tovabbengedi_a_lancot() {
        let eredmeny = lanc::ertelmez("movieend=1,2,3,4,5;Invert=1;");

        assert_eq!(eredmeny.lepesek.len(), 2);
        assert_eq!(eredmeny.elvagva, None);
    }

    #[test]
    fn invert_tobb_parametere_picasapy_olvasoja_szerint_elvagja_a_lancot() {
        let eredmeny = lanc::ertelmez("Invert=1,5;Boost=1,50;");

        assert!(eredmeny.lepesek.is_empty());
        assert!(eredmeny.elvagva.is_some());
    }

    #[test]
    fn a_hibas_tag_utan_a_picasapy_szerinti_ervenyes_elotag_fut_le() {
        let kep = tesztkep();

        assert_eq!(
            alkalmaz("Boost=1,75;ismeretlen=1;Invert=1;", &kep),
            alkalmaz("Boost=1,75;", &kep)
        );
    }

    #[test]
    fn az_elso_mezo_erteket_nem_ellenorzi() {
        let kep = tesztkep();

        assert_eq!(alkalmaz("Boost=0,75;", &kep), alkalmaz("Boost=1,75;", &kep));
    }

    #[test]
    fn hibas_effektparameternel_kimarad_a_lepes_es_a_lanc_folytatodik() {
        let kep = tesztkep();

        assert_eq!(
            alkalmaz("Boost=1,hibas;Invert=1;", &kep),
            alkalmaz("Invert=1;", &kep)
        );
        assert!(matches!(
            alkalmaz_szigoruan("Boost=1,hibas;Invert=1;", &kep),
            Err(Hiba::HibasParameter { .. })
        ));
    }

    #[test]
    fn szigoru_alkalmazas_hibat_ad_elvagott_lancra() {
        assert!(matches!(
            alkalmaz_szigoruan("Boost=1;ismeretlen=1;Invert=1;", &tesztkep()),
            Err(Hiba::HibasLanc(_))
        ));
    }

    #[test]
    fn picnikgrain_alfa_atmenetei_a_picasapy_munkas_tablajat_kovetik() {
        assert_eq!(alpha_utan_munkas("ismeretlen", &[], 17), 17);
        assert_eq!(crate::picasapy_float("1_00"), Some(100.0));
        assert_eq!(crate::picasapy_float("9_.999"), None);
        assert_eq!(crate::picasapy_float("+infinity"), Some(f64::INFINITY));

        for &(nev, vart) in ALPHA_WORKER_OUTPUTS {
            assert_eq!(alpha_utan_munkas(nev, &[], 17), vart, "{nev}");
        }
        for &nev in ALPHA_SOURCE_PRESERVING_WORKERS {
            assert_eq!(alpha_utan_munkas(nev, &[], 17), 17, "{nev}");
        }
        for &nev in ALPHA_NO_WORKER_OPS {
            assert_eq!(alpha_utan_munkas(nev, &[], 17), 17, "{nev}");
        }

        for &(nev, index) in ALPHA_FADE_BLENDERS {
            let mut parameterek = vec!["0".to_owned(); index + 1];
            assert_eq!(alpha_utan_munkas(nev, &parameterek, 0), 255, "{nev}: alap");
            parameterek[index] = "99.999".to_owned();
            assert_eq!(
                alpha_utan_munkas(nev, &parameterek, 0),
                255,
                "{nev}: 99.999"
            );
            parameterek[index] = "100".to_owned();
            assert_eq!(alpha_utan_munkas(nev, &parameterek, 0), 0, "{nev}: 100");
            assert_eq!(
                alpha_utan_munkas(nev, &parameterek, 17),
                17,
                "{nev}: 100 megőrzi az előzőt"
            );
            parameterek[index] = "1_00".to_owned();
            assert_eq!(alpha_utan_munkas(nev, &parameterek, 0), 0, "{nev}: 1_00");
            parameterek[index] = "nan".to_owned();
            assert_eq!(alpha_utan_munkas(nev, &parameterek, 0), 255, "{nev}: nan");
            parameterek[index] = "inf".to_owned();
            assert_eq!(alpha_utan_munkas(nev, &parameterek, 0), 0, "{nev}: inf");
            parameterek[index] = "-inf".to_owned();
            assert_eq!(alpha_utan_munkas(nev, &parameterek, 0), 255, "{nev}: -inf");
            parameterek[index] = "hibas".to_owned();
            assert_eq!(alpha_utan_munkas(nev, &parameterek, 0), 0, "{nev}: hibas");
            assert_eq!(
                alpha_utan_munkas(nev, &parameterek, 17),
                17,
                "{nev}: hibás érték megőrzi az előzőt"
            );
        }
    }

    #[test]
    fn picnikgrain_alfa_picasapy_meresekkel_ellenorizve_es_hibas_blur_nem_irja_at() {
        let parameterek = |ertekek: &[&str]| {
            ertekek
                .iter()
                .map(|ertek| (*ertek).to_owned())
                .collect::<Vec<_>>()
        };
        let alfa_blur_utan = alpha_utan_munkas("blur", &parameterek(&["0.5"]), 255);
        assert_eq!(alfa_blur_utan, 0, "PicasaPy blur után alfa 0");

        for nev in ["ansel", "autolight", "warm"] {
            assert_eq!(
                alpha_utan_munkas(nev, &[], alfa_blur_utan),
                255,
                "PicasaPy {nev} alfa kimenete"
            );
        }
        assert_eq!(
            alpha_utan_munkas("bw", &[], alfa_blur_utan),
            0,
            "PicasaPy bw megőrzi a bemeneti alfát"
        );

        assert_eq!(
            alpha_utan_munkas("soften", &parameterek(&["100", "50"]), 0),
            255,
            "PicasaPy Soften 50-es fade"
        );
        assert_eq!(
            alpha_utan_munkas("soften", &parameterek(&["0", "100"]), 0),
            0,
            "PicasaPy Soften 100-as fade"
        );
        assert_eq!(
            alpha_utan_munkas("hdr", &parameterek(&["20", "100", "50"]), 0),
            255,
            "PicasaPy HDR a harmadik fade paramétert olvassa"
        );
        assert_eq!(
            alpha_utan_munkas("hdr", &parameterek(&["20", "3", "100"]), 0),
            0,
            "PicasaPy HDR 100-as fade"
        );

        let kep = tesztkep();
        assert_eq!(
            alkalmaz("blur=1,x;PicnikGrain=1,10,0;", &kep),
            alkalmaz("PicnikGrain=1,10,0;", &kep),
            "a sikertelen blur nem frissíti az alfát"
        );
    }

    #[test]
    fn picnikgrain_szigoru_lancban_is_megkapja_a_nullas_alfaallapotot() {
        let kep = tesztkep();

        assert_eq!(
            alkalmaz_szigoruan("blur=1,0.5;PicnikGrain=1,10,1;", &kep),
            Ok(image::RgbImage::from_pixel(1, 1, image::Rgb([255; 3])))
        );
    }
}
