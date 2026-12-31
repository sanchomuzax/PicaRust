//! A webexport adatmodellje, valtozotablai es kepmeret-szabalyai (#991, #4610).

use std::collections::HashMap;

use crate::webexport_sablonok::SablonForras;
use crate::webexport_tpl::{parancsok_ertelmez, Parancs};

/// A `sizeradio` ot eleme (`Eredeti`, `1024`, `800`, `640`, `320`); a `0` eredeti meret.
pub(crate) const MERET_VALASZTASOK: [u32; 5] = [0, 1024, 800, 640, 320];
/// A `WebExportSize` alapertelmezese: index 3 -> 640 keppont.
pub(crate) const ALAP_MERET_INDEX: usize = 3;
/// A belyegkep alaperteke, ha a sablon `index.tpl`-je nem definialja (PicasaPy 144).
pub(crate) const ALAP_BELYEG_MERET: u32 = 144;

/// Egy elokeszitett kep/video exportadata a `.tpl` hurkokhoz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FotoExportAdat {
    pub(crate) nev: String,
    pub(crate) felirat: String,
    pub(crate) eredeti_szel: u32,
    pub(crate) eredeti_mag: u32,
    pub(crate) meret_bajtok: u64,
    pub(crate) belyeg_rel_ut: String,
    pub(crate) belyeg_szel: u32,
    pub(crate) belyeg_mag: u32,
    pub(crate) nagy_rel_ut: String,
    pub(crate) nagy_szel: u32,
    pub(crate) nagy_mag: u32,
    pub(crate) film_beagyazas: bool,
}

impl FotoExportAdat {
    pub(crate) fn nev_kiterj_nelkul(&self) -> &str {
        match self.nev.rsplit_once('.') {
            Some((torzs, _)) if !torzs.is_empty() => torzs,
            _ => &self.nev,
        }
    }
}

/// Az exportalt album/mappa bemeneti adatai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AlbumExportAdat {
    pub(crate) nev: String,
    pub(crate) felirat: String,
    pub(crate) datum: String,
    pub(crate) sorszam: usize,
    pub(crate) fotok: Vec<FotoExportAdat>,
}

impl Default for AlbumExportAdat {
    fn default() -> Self {
        Self {
            nev: String::new(),
            felirat: String::new(),
            datum: String::new(),
            sorszam: 1,
            fotok: Vec::new(),
        }
    }
}

/// A webexport futtatasi beallitasai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WebExportBeallitasok {
    pub(crate) belyeg_max: Option<u32>,
    pub(crate) kep_max: Option<u32>,
    pub(crate) jpeg_minoseg: u8,
    pub(crate) hatterszin: String,
    pub(crate) belyeg_arnyek: bool,
    pub(crate) kep_arnyek: bool,
    pub(crate) export_fajlnev: String,
    pub(crate) film_teljes: bool,
}

impl Default for WebExportBeallitasok {
    fn default() -> Self {
        Self {
            belyeg_max: None,
            kep_max: None,
            jpeg_minoseg: 85,
            hatterszin: "#FFFFFF".to_owned(),
            belyeg_arnyek: true,
            kep_arnyek: false,
            export_fajlnev: "index.html".to_owned(),
            film_teljes: false,
        }
    }
}

/// A valaszto indexehez tartozo keppontmeret; tartomanyon kivul eredeti meret (`0`).
pub(crate) fn kepmeret_indexre(index: usize) -> u32 {
    MERET_VALASZTASOK.get(index).copied().unwrap_or(0)
}

/// Az `index.tpl` `define` mereteinek kiolvasasa; a belyeg alapja 144, a nagy kepe a valasztas.
pub(crate) fn beallitasok_sablonhoz(
    sablon: &SablonForras,
    kep_valasztas: u32,
    alap: &WebExportBeallitasok,
) -> WebExportBeallitasok {
    let defineok = index_defineok(sablon);
    let belyeg = meret_doboz(&defineok, ("thumbnailWidth", "thumbnailHeight"), ALAP_BELYEG_MERET);
    let kep = meret_doboz(&defineok, ("imageWidth", "imageHeight"), kep_valasztas);
    let mut uj = alap.clone();
    uj.belyeg_max = (belyeg > 0).then_some(belyeg);
    uj.kep_max = (kep > 0).then_some(kep);
    uj
}

fn index_defineok(sablon: &SablonForras) -> HashMap<String, String> {
    let Ok(szoveg) = sablon.szoveg_olvas("index.tpl") else {
        return HashMap::new();
    };
    let Ok(parancsok) = parancsok_ertelmez(&szoveg) else {
        return HashMap::new();
    };
    let mut ki = HashMap::new();
    for p in parancsok {
        if let Parancs::Define { nev, ertek } = p {
            ki.insert(nev, ertek);
        }
    }
    ki
}

fn meret_doboz(defineok: &HashMap<String, String>, kulcsok: (&str, &str), alap: u32) -> u32 {
    let olvas = |k: &str| {
        defineok
            .get(k)
            .and_then(|s| s.trim().parse::<i64>().ok())
            .map(|v| v.max(0) as u32)
            .unwrap_or(alap)
    };
    let egyik = olvas(kulcsok.0);
    let masik = olvas(kulcsok.1);
    match (egyik > 0, masik > 0) {
        (true, true) => egyik.min(masik),
        (true, false) => egyik,
        (false, true) => masik,
        (false, false) => 0,
    }
}

fn bool_var(ertek: bool) -> String {
    if ertek {
        "true".to_owned()
    } else {
        String::new()
    }
}

pub(crate) fn parancs_valtozok(b: &WebExportBeallitasok) -> HashMap<String, String> {
    HashMap::from([
        ("exportFileName".to_owned(), b.export_fajlnev.clone()),
        (
            "imageWidth".to_owned(),
            b.kep_max.unwrap_or(0).to_string(),
        ),
        (
            "imageHeight".to_owned(),
            b.kep_max.unwrap_or(0).to_string(),
        ),
        (
            "thumbnailWidth".to_owned(),
            b.belyeg_max.unwrap_or(0).to_string(),
        ),
        (
            "thumbnailHeight".to_owned(),
            b.belyeg_max.unwrap_or(0).to_string(),
        ),
        ("bgColor".to_owned(), b.hatterszin.clone()),
        (
            "shadowedThumbnails".to_owned(),
            bool_var(b.belyeg_arnyek),
        ),
        ("shadowedImages".to_owned(), bool_var(b.kep_arnyek)),
    ])
}

pub(crate) fn album_valtozok(album: &AlbumExportAdat) -> HashMap<String, String> {
    HashMap::from([
        ("albumNumber".to_owned(), album.sorszam.to_string()),
        ("albumName".to_owned(), album.nev.clone()),
        ("albumCaption".to_owned(), album.felirat.clone()),
        ("albumDate".to_owned(), album.datum.clone()),
        ("albumItemCount".to_owned(), album.fotok.len().to_string()),
    ])
}

pub(crate) fn kep_hurok_valtozok(
    fotok: &[FotoExportAdat],
    index: usize,
) -> HashMap<String, String> {
    let foto = &fotok[index];
    let elso_e = index == 0;
    let utolso_e = index + 1 == fotok.len();
    let elozo = (!elso_e).then(|| &fotok[index - 1]);
    let kov = (!utolso_e).then(|| &fotok[index + 1]);
    let elso = &fotok[0];
    let utolso = &fotok[fotok.len() - 1];
    let kib_meret = ((foto.meret_bajtok as f64) / 1024.0).round() as u64;
    HashMap::from([
        ("itemNumber".to_owned(), (index + 1).to_string()),
        ("itemName".to_owned(), foto.nev.clone()),
        (
            "itemNameOnly".to_owned(),
            foto.nev_kiterj_nelkul().to_owned(),
        ),
        ("itemOriginalPath".to_owned(), foto.nev.clone()),
        ("itemCaption".to_owned(), foto.felirat.clone()),
        ("itemWidth".to_owned(), foto.nagy_szel.to_string()),
        ("itemHeight".to_owned(), foto.nagy_mag.to_string()),
        ("itemSize".to_owned(), kib_meret.to_string()),
        ("itemThumbnailImage".to_owned(), foto.belyeg_rel_ut.clone()),
        ("itemThumbnailWidth".to_owned(), foto.belyeg_szel.to_string()),
        (
            "itemThumbnailHeight".to_owned(),
            foto.belyeg_mag.to_string(),
        ),
        ("itemLargeImage".to_owned(), foto.nagy_rel_ut.clone()),
        ("isFirstImage".to_owned(), bool_var(elso_e)),
        ("isLastImage".to_owned(), bool_var(utolso_e)),
        ("isNextImage".to_owned(), bool_var(!utolso_e)),
        ("isPrevImage".to_owned(), bool_var(!elso_e)),
        ("isImage".to_owned(), bool_var(!foto.film_beagyazas)),
        ("isSimpleEmbed".to_owned(), bool_var(foto.film_beagyazas)),
        ("isExtendedEmbed".to_owned(), bool_var(false)),
        (
            "nextImage".to_owned(),
            kov.map_or_else(String::new, |p| p.nagy_rel_ut.clone()),
        ),
        (
            "prevImage".to_owned(),
            elozo.map_or_else(String::new, |p| p.nagy_rel_ut.clone()),
        ),
        (
            "nextThumbnail".to_owned(),
            kov.map_or_else(String::new, |p| p.belyeg_rel_ut.clone()),
        ),
        (
            "prevThumbnail".to_owned(),
            elozo.map_or_else(String::new, |p| p.belyeg_rel_ut.clone()),
        ),
        ("firstImage".to_owned(), elso.nagy_rel_ut.clone()),
        ("lastImage".to_owned(), utolso.nagy_rel_ut.clone()),
        ("firstThumbnail".to_owned(), elso.belyeg_rel_ut.clone()),
        ("lastThumbnail".to_owned(), utolso.belyeg_rel_ut.clone()),
    ])
}

pub(crate) fn cel_oldal_valtozok(
    cel_fajlnevek: &[String],
    index: usize,
    hivatkozo: &str,
) -> HashMap<String, String> {
    let elso_e = index == 0;
    let utolso_e = index + 1 == cel_fajlnevek.len();
    HashMap::from([
        ("referrer".to_owned(), hivatkozo.to_owned()),
        ("outputIndex".to_owned(), index.to_string()),
        ("isFirstTarget".to_owned(), bool_var(elso_e)),
        ("isLastTarget".to_owned(), bool_var(utolso_e)),
        ("isNextTarget".to_owned(), bool_var(!utolso_e)),
        ("isPrevTarget".to_owned(), bool_var(!elso_e)),
        (
            "nextTarget".to_owned(),
            if utolso_e {
                String::new()
            } else {
                cel_fajlnevek[index + 1].clone()
            },
        ),
        (
            "prevTarget".to_owned(),
            if elso_e {
                String::new()
            } else {
                cel_fajlnevek[index - 1].clone()
            },
        ),
        ("firstTarget".to_owned(), cel_fajlnevek[0].clone()),
        (
            "lastTarget".to_owned(),
            cel_fajlnevek[cel_fajlnevek.len() - 1].clone(),
        ),
    ])
}
