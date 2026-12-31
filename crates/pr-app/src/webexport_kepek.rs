//! Képek és videók előkészítése a webexporthoz a meglévő exportáló motorral (#991).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use pr_ini::IniDocument;
use pr_scan::fajltipusok::{media_fajta, Fajta};

use crate::exportalas::{self, Beallitasok, Elem, MinosegFokozat};
use crate::webexport_adat::{FotoExportAdat, WebExportBeallitasok};

const BELYEG_ALMAPPA: &str = "thumbnail";
const KEP_ALMAPPA: &str = "image";

/// Egy exportálandó kép vagy videó bemeneti adatai.
#[derive(Debug, Clone)]
pub(crate) struct MediaBemenet {
    pub(crate) forras: PathBuf,
    pub(crate) felirat: String,
    pub(crate) meret_bajtok: u64,
    pub(crate) eredeti_szel: Option<u32>,
    pub(crate) eredeti_mag: Option<u32>,
}

/// A képelőkészítés eredménye: a kész képek és a kihagyott források oka.
#[derive(Debug, Clone, Default)]
pub(crate) struct KepekJelentes {
    pub(crate) fotok: Vec<FotoExportAdat>,
    pub(crate) kihagyott: Vec<String>,
}

/// Hibaállapot a webexport során.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WebExportHiba {
    Megszakitva,
    Hiba(String),
}

impl std::fmt::Display for WebExportHiba {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Megszakitva => f.write_str("A webexport megszakítva."),
            Self::Hiba(uzenet) => f.write_str(uzenet),
        }
    }
}

pub(crate) fn megszakitva_ellenorzes(megszakitas: &AtomicBool) -> Result<(), WebExportHiba> {
    if megszakitas.load(Ordering::SeqCst) {
        Err(WebExportHiba::Megszakitva)
    } else {
        Ok(())
    }
}

/// Bélyegképek (`thumbnail/`) és nagy képek (`image/`) legenerálása a `cel` alá.
pub(crate) fn kepek_elokeszitese(
    bemenetek: &[MediaBemenet],
    gyorstar: Option<&Path>,
    cel: &Path,
    beallitasok: &WebExportBeallitasok,
    megszakitas: &AtomicBool,
    haladas: &mut dyn FnMut(usize, usize),
) -> Result<KepekJelentes, WebExportHiba> {
    megszakitva_ellenorzes(megszakitas)?;
    let minoseg = MinosegFokozat::Egyeni(beallitasok.jpeg_minoseg.clamp(1, 100));
    let belyeg_beall = Beallitasok {
        max_meret: beallitasok.belyeg_max,
        fokozat: minoseg,
        sorszamozas: false,
        vizjel: None,
        film_teljes: false,
    };
    let kep_beall = Beallitasok {
        max_meret: beallitasok.kep_max,
        fokozat: minoseg,
        sorszamozas: false,
        vizjel: None,
        film_teljes: beallitasok.film_teljes,
    };
    let belyeg_mappa = cel.join(BELYEG_ALMAPPA);
    let kep_mappa = cel.join(KEP_ALMAPPA);
    let kezi_datumok = exportalas::kezi_datumok_betoltese(gyorstar, |_| {});
    let mut ini_gyorsitar: HashMap<PathBuf, Option<IniDocument>> = HashMap::new();

    let mut jelentes = KepekJelentes::default();
    let osszes = bemenetek.len();
    for (idx, bemenet) in bemenetek.iter().enumerate() {
        megszakitva_ellenorzes(megszakitas)?;
        let taken_at_override = kezi_datumok.get(&bemenet.forras).cloned();
        let felirat = if bemenet.felirat.is_empty() {
            // a fájl saját (IPTC) felirata az első, ahogy a képexportban
            iptc_felirat(&bemenet.forras)
                .unwrap_or_else(|| ini_felirat(&bemenet.forras, &mut ini_gyorsitar))
        } else {
            bemenet.felirat.clone()
        };
        let nev = bemenet
            .forras
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match egy_tetel(
            bemenet,
            &nev,
            &felirat,
            taken_at_override,
            (&belyeg_mappa, &kep_mappa),
            (&belyeg_beall, &kep_beall),
            megszakitas,
        )? {
            Ok(adat) => jelentes.fotok.push(adat),
            Err(ok) => jelentes.kihagyott.push(format!("{nev}: {ok}")),
        }
        haladas(idx + 1, osszes);
    }
    // a képexport a feliratot és a kulcsszavakat ini-be is írja: ez nem kerülhet a weboldalra
    for mappa in [&belyeg_mappa, &kep_mappa] {
        match std::fs::remove_file(mappa.join(".picasa.ini")) {
            Err(hiba) if hiba.kind() != std::io::ErrorKind::NotFound => {
                return Err(WebExportHiba::Hiba(hiba.to_string()));
            }
            _ => {}
        }
    }
    Ok(jelentes)
}

fn iptc_felirat(forras: &Path) -> Option<String> {
    if media_fajta(forras) == Some(Fajta::Video) {
        return None;
    }
    pr_meta::iptc::olvas(&std::fs::read(forras).ok()?)
        .felirat
        .filter(|felirat| !felirat.is_empty())
}

fn egy_tetel(
    bemenet: &MediaBemenet,
    nev: &str,
    felirat: &str,
    taken_at_override: Option<String>,
    (belyeg_mappa, kep_mappa): (&Path, &Path),
    (belyeg_beall, kep_beall): (&Beallitasok, &Beallitasok),
    megszakitas: &AtomicBool,
) -> Result<Result<FotoExportAdat, String>, WebExportHiba> {
    let video_e = media_fajta(&bemenet.forras) == Some(Fajta::Video);
    let elem = Elem {
        forras: bemenet.forras.clone(),
        taken_at_override,
    };
    megszakitva_ellenorzes(megszakitas)?;
    let belyeg_j = exportalas::exportal(std::slice::from_ref(&elem), belyeg_mappa, belyeg_beall);
    megszakitva_ellenorzes(megszakitas)?;
    let kep_j = exportalas::exportal(&[elem], kep_mappa, kep_beall);
    megszakitva_ellenorzes(megszakitas)?;

    let (Some(belyeg_ut), Some(kep_ut)) = (belyeg_j.kesz.first(), kep_j.kesz.first()) else {
        for ut in belyeg_j.kesz.iter().chain(&kep_j.kesz) {
            let _ = std::fs::remove_file(ut);
        }
        let ok = belyeg_j
            .okok
            .first()
            .or_else(|| kep_j.okok.first())
            .cloned()
            .unwrap_or_else(|| "ismeretlen hiba".to_owned());
        return Ok(Err(ok));
    };

    let film_beagyazas = video_e && kep_beall.film_teljes;
    if video_e && !kocka_hasznalhato(belyeg_ut, kep_ut, film_beagyazas) {
        let _ = std::fs::remove_file(belyeg_ut);
        let _ = std::fs::remove_file(kep_ut);
        return Ok(Err("a videó első képkockája nem olvasható".to_owned()));
    }

    let (belyeg_szel, belyeg_mag) = kepmeret(belyeg_ut);
    let (nagy_szel, nagy_mag) = if film_beagyazas {
        videomeret(bemenet)
    } else {
        kepmeret(kep_ut)
    };
    let meret_bajtok = if bemenet.meret_bajtok > 0 {
        bemenet.meret_bajtok
    } else {
        std::fs::metadata(&bemenet.forras)
            .map(|m| m.len())
            .unwrap_or(0)
    };
    let belyeg_nev = belyeg_ut
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let kep_nev = kep_ut
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    Ok(Ok(FotoExportAdat {
        nev: nev.to_owned(),
        felirat: felirat.to_owned(),
        eredeti_szel: bemenet.eredeti_szel.unwrap_or(nagy_szel),
        eredeti_mag: bemenet.eredeti_mag.unwrap_or(nagy_mag),
        meret_bajtok,
        belyeg_rel_ut: format!("{BELYEG_ALMAPPA}/{belyeg_nev}"),
        belyeg_szel,
        belyeg_mag,
        nagy_rel_ut: format!("{KEP_ALMAPPA}/{kep_nev}"),
        nagy_szel,
        nagy_mag,
        film_beagyazas,
    }))
}

fn kocka_hasznalhato(belyeg_ut: &Path, kep_ut: &Path, film_beagyazas: bool) -> bool {
    let jpg = |ut: &Path| {
        ut.extension()
            .and_then(|k| k.to_str())
            .is_some_and(|k| k.eq_ignore_ascii_case("jpg"))
    };
    jpg(belyeg_ut) && (film_beagyazas || jpg(kep_ut))
}

fn kepmeret(ut: &Path) -> (u32, u32) {
    if let Ok((szel, mag)) = image::image_dimensions(ut) {
        return (szel, mag);
    }
    match pr_thumbs::belyegkep::dekodol_tajolva(ut, u16::MAX) {
        Ok(kep) => kep.dimensions(),
        Err(hiba) => {
            crate::naplo(&format!(
                "A webexport nem tudta beolvasni a kép méretét ({}): {hiba}",
                ut.display()
            ));
            (0, 0)
        }
    }
}

fn videomeret(bemenet: &MediaBemenet) -> (u32, u32) {
    if let (Some(sz), Some(m)) = (
        bemenet.eredeti_szel.filter(|v| *v > 0),
        bemenet.eredeti_mag.filter(|v| *v > 0),
    ) {
        return (sz, m);
    }
    pr_thumbs::belyegkep::dekodol_tajolva(&bemenet.forras, u16::MAX)
        .map(|k| k.dimensions())
        .unwrap_or((0, 0))
}

fn ini_felirat(forras: &Path, gyorsitar: &mut HashMap<PathBuf, Option<IniDocument>>) -> String {
    let (Some(mappa), Some(nev)) = (forras.parent(), forras.file_name().and_then(|n| n.to_str()))
    else {
        return String::new();
    };
    let dok = gyorsitar.entry(mappa.to_path_buf()).or_insert_with(|| {
        [".picasa.ini", "Picasa.ini"]
            .iter()
            .map(|f| mappa.join(f))
            .find_map(|ut| {
                std::fs::read(&ut)
                    .ok()
                    .and_then(|b| IniDocument::parse(&b).ok())
            })
    });
    dok.as_ref()
        .and_then(|d| d.section(nev))
        .and_then(|sz| sz.get("caption"))
        .unwrap_or_default()
        .to_owned()
}
