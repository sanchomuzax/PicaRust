//! A képek mappa- és albumrendezése, lemezművelet nélkül.
//!
//! A hívó adja át a PicasaPy `photo_date` szerint feloldott dátumkulcsot és a
//! már normalizált mappaazonosítót, valamint a szín- és kézi hely adatokat.
//! Hibás dátumhoz a [`ROMLOTT_DATUM_KULCS`] értéket adja át. A rendező nem olvas
//! fájlt és nem függ az alkalmazás felületi állapotától.

use crate::casefold::casefold;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const MAPPA_RENDEZESI_MODOK: [&str; 5] = ["date", "name", "size", "color", "priority"];
pub const ALBUM_RENDEZESI_MODOK: [&str; 4] = ["date", "name", "size", "reverse"];
pub const ALAPERTELMEZETT_MAPPA_RENDEZES: &str = "name";
/// A PicasaPy által a hibás fájlidőhöz használt rendezési kulcs.
pub const ROMLOTT_DATUM_KULCS: &str = "~";

/// A színadat kulcsa: mappa, fájlnév, módosítási idő és méret.
pub type SzinAzonosito = (String, String, u128, u64);
/// A kézi hely kulcsa: mappa és fájlnév.
pub type KeziHelyAzonosito = (String, String);

/// A rendezéshez szükséges, már feloldott képmezők.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KepSorrendRekord {
    /// A hívó által már normalizált mappaazonosító.
    pub mappa: String,
    pub nev: String,
    pub meret: u64,
    pub mtime_ns: u128,
    /// A felvételi dátum vagy befagyasztott fájlidő PicasaPy szerinti kulcsa.
    /// Feloldását a hívó végzi; hibás fájlidőre [`ROMLOTT_DATUM_KULCS`] való.
    pub datum_kulcs: String,
}

/// A beállításból érkező irányérték lehetséges alakjai.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IranyErtek<'a> {
    Logikai(bool),
    Szoveg(&'a str),
    Szam(f64),
    Mas,
}

/// A PicasaPy beállításkezeléséhez igazított mapparendezési mód.
pub fn coerce_sort_mode(ertek: Option<&str>) -> &'static str {
    match ertek {
        Some(mod_) if MAPPA_RENDEZESI_MODOK.contains(&mod_) => MAPPA_RENDEZESI_MODOK
            .iter()
            .copied()
            .find(|ervenyes| *ervenyes == mod_)
            .unwrap_or(ALAPERTELMEZETT_MAPPA_RENDEZES),
        _ => ALAPERTELMEZETT_MAPPA_RENDEZES,
    }
}

/// A PicasaPy `coerce_reverse_flag` szabálya: csak igaz, `true`, `1` vagy 1.
pub fn coerce_reverse_flag(ertek: IranyErtek<'_>) -> bool {
    match ertek {
        IranyErtek::Logikai(ertek) => ertek,
        IranyErtek::Szoveg(ertek) => {
            matches!(ertek.trim().to_lowercase().as_str(), "true" | "1")
        }
        IranyErtek::Szam(ertek) => ertek == 1.0,
        IranyErtek::Mas => false,
    }
}

/// A természetes névkulcs a PicasaPy bájtszintű szabálya szerint.
pub fn natural_name_key(nev: &str) -> Vec<u32> {
    let bajtok = nev.as_bytes();
    let mut kulcs = Vec::with_capacity(bajtok.len());
    let mut index = 0;
    while index < bajtok.len() {
        let bajt = bajtok[index];
        if bajt.is_ascii_digit() {
            let mut szam = 0_u32;
            while index < bajtok.len() && bajtok[index].is_ascii_digit() {
                szam = szam
                    .wrapping_mul(10)
                    .wrapping_add(u32::from(bajtok[index] - b'0'));
                index += 1;
            }
            kulcs.push(szam);
            continue;
        }
        let normalizalt = if bajt.is_ascii_uppercase() {
            bajt + (b'a' - b'A')
        } else {
            bajt
        };
        let elojeles = if normalizalt < 0x80 {
            i32::from(normalizalt)
        } else {
            i32::from(normalizalt) - 0x100
        };
        kulcs.push((elojeles - 0x100) as u32);
        index += 1;
    }
    kulcs
}

/// A szín szerinti rendezési kulcs: színes, telítetlen, majd hiányzó adat.
pub fn szin_kulcs(
    kep: &KepSorrendRekord,
    hues: &BTreeMap<SzinAzonosito, Option<u8>>,
) -> (u8, u8, String) {
    let azon = (kep.mappa.clone(), kep.nev.clone(), kep.mtime_ns, kep.meret);
    let nev = casefold(&kep.nev);
    match hues.get(&azon) {
        Some(Some(arnyalat)) => (0, *arnyalat, nev),
        Some(None) => (1, 0, nev),
        None => (2, 0, nev),
    }
}

/// Igaz, ha valamelyik képhez még nincs színindex.
pub fn szin_adat_hiany(
    kepek: &[KepSorrendRekord],
    hues: &BTreeMap<SzinAzonosito, Option<u8>>,
) -> bool {
    kepek.iter().any(|kep| szin_kulcs(kep, hues).0 == 2)
}

/// A kézi rendezés kulcsa; adat nélküli vagy NaN helyű kép a lista végére kerül.
pub fn prioritas_kulcs(
    kep: &KepSorrendRekord,
    helyek: &BTreeMap<KeziHelyAzonosito, f64>,
) -> (u8, f64, String) {
    let azon = (kep.mappa.clone(), kep.nev.clone());
    match helyek.get(&azon) {
        Some(hely) if !hely.is_nan() => (0, *hely, casefold(&kep.nev)),
        Some(_) | None => (1, 0.0, casefold(&kep.nev)),
    }
}

/// A mappablokkok sorrendjét megtartva rendezi külön-külön az egymás melletti blokkokat.
pub fn sort_folder_blocks<'a>(
    kepek: &'a [KepSorrendRekord],
    mod_: Option<&str>,
    forditott: bool,
    hues: &BTreeMap<SzinAzonosito, Option<u8>>,
    helyek: &BTreeMap<KeziHelyAzonosito, f64>,
) -> Vec<&'a KepSorrendRekord> {
    let mod_ = coerce_sort_mode(mod_);
    let mut rendezett = Vec::with_capacity(kepek.len());
    let mut kezdet = 0;
    while kezdet < kepek.len() {
        let mut veg = kezdet + 1;
        while veg < kepek.len() && kepek[veg].mappa == kepek[kezdet].mappa {
            veg += 1;
        }
        let mut blokk = kepek[kezdet..veg].iter().collect::<Vec<_>>();
        blokk.sort_by(|bal, jobb| {
            let eredmeny = mappa_osszevetes(bal, jobb, mod_, hues, helyek);
            if forditott {
                eredmeny.reverse()
            } else {
                eredmeny
            }
        });
        rendezett.extend(blokk);
        kezdet = veg;
    }
    rendezett
}

/// Az albumok rendezési módja; üres album ismeretlen móddal is üres eredményt ad.
/// A fordított mód a tárolt sorrendet tükrözi.
pub fn sorted_album<'a>(
    kepek: &'a [KepSorrendRekord],
    mod_: &str,
    csokkeno: bool,
) -> Result<Vec<&'a KepSorrendRekord>, IsmeretlenAlbumRendezes> {
    if kepek.is_empty() {
        return Ok(Vec::new());
    }
    if mod_ == "reverse" {
        return Ok(kepek.iter().rev().collect());
    }
    if !["date", "name", "size"].contains(&mod_) {
        return Err(IsmeretlenAlbumRendezes(mod_.to_string()));
    }
    let mut rendezett = kepek.iter().collect::<Vec<_>>();
    rendezett.sort_by(|bal, jobb| album_osszevetes(bal, jobb, mod_));
    if csokkeno {
        rendezett.reverse();
    }
    Ok(rendezett)
}

/// Az albumrendezés eredményének egytől induló helyeit adja vissza.
pub fn new_places(rendezett: &[&KepSorrendRekord]) -> BTreeMap<KeziHelyAzonosito, f64> {
    rendezett
        .iter()
        .enumerate()
        .map(|(index, kep)| ((kep.mappa.clone(), kep.nev.clone()), (index + 1) as f64))
        .collect()
}

/// Nem üres albumon hibát jelez a PicasaPy által nem ismert módhoz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsmeretlenAlbumRendezes(String);

impl fmt::Display for IsmeretlenAlbumRendezes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ismeretlen albumrendezési mód: {:?}", self.0)
    }
}

impl Error for IsmeretlenAlbumRendezes {}

fn mappa_osszevetes(
    bal: &KepSorrendRekord,
    jobb: &KepSorrendRekord,
    mod_: &str,
    hues: &BTreeMap<SzinAzonosito, Option<u8>>,
    helyek: &BTreeMap<KeziHelyAzonosito, f64>,
) -> Ordering {
    match mod_ {
        "date" => bal
            .datum_kulcs
            .cmp(&jobb.datum_kulcs)
            .then_with(|| casefold(&bal.nev).cmp(&casefold(&jobb.nev))),
        "size" => bal
            .meret
            .cmp(&jobb.meret)
            .then_with(|| casefold(&bal.nev).cmp(&casefold(&jobb.nev))),
        "color" => szin_kulcs(bal, hues).cmp(&szin_kulcs(jobb, hues)),
        "priority" => prioritas_osszevetes(bal, jobb, helyek),
        _ => natural_name_key(&bal.nev).cmp(&natural_name_key(&jobb.nev)),
    }
}

fn prioritas_osszevetes(
    bal: &KepSorrendRekord,
    jobb: &KepSorrendRekord,
    helyek: &BTreeMap<KeziHelyAzonosito, f64>,
) -> Ordering {
    let (bal_osztaly, bal_hely, bal_nev) = prioritas_kulcs(bal, helyek);
    let (jobb_osztaly, jobb_hely, jobb_nev) = prioritas_kulcs(jobb, helyek);
    bal_osztaly
        .cmp(&jobb_osztaly)
        .then_with(|| bal_hely.partial_cmp(&jobb_hely).unwrap_or(Ordering::Equal))
        .then_with(|| bal_nev.cmp(&jobb_nev))
}

fn album_osszevetes(bal: &KepSorrendRekord, jobb: &KepSorrendRekord, mod_: &str) -> Ordering {
    match mod_ {
        "date" => bal
            .datum_kulcs
            .cmp(&jobb.datum_kulcs)
            .then_with(|| natural_name_key(&bal.nev).cmp(&natural_name_key(&jobb.nev)))
            .then_with(|| album_tiebreak(bal, jobb)),
        "size" => bal
            .meret
            .cmp(&jobb.meret)
            .then_with(|| album_tiebreak(bal, jobb)),
        _ => natural_name_key(&bal.nev)
            .cmp(&natural_name_key(&jobb.nev))
            .then_with(|| album_tiebreak(bal, jobb)),
    }
}

fn album_tiebreak(bal: &KepSorrendRekord, jobb: &KepSorrendRekord) -> Ordering {
    bal.mappa
        .cmp(&jobb.mappa)
        .then_with(|| bal.nev.cmp(&jobb.nev))
}
