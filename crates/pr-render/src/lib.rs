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

mod kanonikus_adatok;
pub mod lanc;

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
) -> Result<image::RgbImage, Hiba> {
    let alkalmaz = effektek::JEGYZEK
        .iter()
        .find(|(nev, _, _)| *nev == lepes.nev)
        .map(|(_, _, alkalmaz)| *alkalmaz)
        .ok_or_else(|| Hiba::IsmeretlenEffekt(lepes.nev.clone()))?;
    if matches!(lepes.nev.as_str(), "grain" | "grain2") {
        grain_sorszam_kontextusban(grain_sorszam, || alkalmaz(kep, &lepes.parameterek))
    } else {
        alkalmaz(kep, &lepes.parameterek)
    }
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
    for lepes in ertelmezett.lepesek {
        if let Ok(uj_kep) = alkalmaz_lepest(&eredmeny, &lepes, grain_sorszam) {
            eredmeny = uj_kep;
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
    for lepes in ertelmezett.lepesek {
        eredmeny = alkalmaz_lepest(&eredmeny, &lepes, grain_sorszam)?;
        if szemcse_lepes(&lepes.nev) {
            grain_sorszam += 1;
        }
    }
    Ok(eredmeny)
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, alkalmaz_szigoruan, effektek, Hiba};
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
}
