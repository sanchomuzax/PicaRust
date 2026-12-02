//! Objektívnév feloldása azonosítóból, a PicasaPy `metadata/objektiv.py` mért viselkedése szerint.
//!
//! A nyers (RAW) fájlok és a tükörreflexes gépek JPEG-jei az objektívet azonosítóként tárolják a
//! MakerNote-ban, nem emberi névként. Az eredeti Picasa két beépített táblából oldotta fel, két
//! külön kulccsal: a Canon táblája a `LensType` azonosítót és a gyújtótávolság/rekesz négyest
//! használja, a Nikoné a 8 bájtos `LensID` azonosítót. A modul fájlt nem nyit; a MakerNote
//! olvasása külön lépés.
//!
//! Két részlet a mérésből jön, és nem józan ész:
//!
//! 1. A Canon `LensType` ismétlődhet: egy azonosító több objektívet takar. Ilyenkor a
//!    gyújtótávolság/rekesz négyes választ a jelöltek közül, a tábla sorrendjében az első egyező
//!    nyer.
//! 2. A float-egyezés 8 ULP tűréssel megy: az eredeti a két `f32` bitmintáját vonja ki egészként,
//!    és az abszolút különbséget hasonlítja 8-hoz. A hiányzó mért érték a `0.0`-val ér fel.
//!
//! A táblák a `tabla.rs` fájlban vannak, a mérőszkript állítja elő őket (`crates/pr-meta/tests/
//! generate_objektiv.py`), kézzel nem szerkeszthetők.
//!
//! Ismert eltérések a PicasaPy-tól, amelyek a típusokból vagy a szövegkezelésből jönnek:
//! - a Canon tömb elemei `u16` értékek (a MakerNote `SHORT` tömbje), a PicasaPy tetszőleges egészet
//!   elfogadna;
//! - a Nikon sorozatszám csak ASCII számjegyekből állhat, a PicasaPy az `str.isdigit()` miatt
//!   más Unicode számjegyeket is elfogad (azok kivételt vagy más kulcsot adnának);
//! - a tartalék leírás `%.2g` formázása és a csonkítás a `f64` értéken megy, mint a PicasaPyban.

use std::borrow::Cow;
use std::fmt;

mod tabla;

#[cfg(test)]
mod elvart_canon;
#[cfg(test)]
mod elvart_canon_leiras;
#[cfg(test)]
mod elvart_nikon;
#[cfg(test)]
mod elvart_nikon_leiras;
#[cfg(test)]
mod elvart_tartalek;
#[cfg(test)]
mod tesztek;

/// A mért tűrés: a két `f32` bitmintájának egész különbsége ennél kisebb legyen.
pub const ULP_TURES: u32 = 8;

/// A `Make` mező előtagjai: az elosztó ez alapján választ ágat.
const CANON_ELOTAG: &str = "canon";
const NIKON_ELOTAG: &str = "nikon";
/// A Canon `CameraSettings` tömb legalább ennyi elemű legyen.
const CANON_MIN_ELEM: usize = 28;
/// Ezen kívül (1 és ennyi között van tábla-keresés) csak tartalék leírás jön.
const CANON_LENS_TYPE_MAX: i64 = 0xFFFE;
const NIKON_LENS_TYPE_MAX: i64 = 0xFFFE;
/// A Nikon-kulcs első 7 bájtja a `LensData` adatból.
const NIKON_P_HOSSZ: usize = 7;
/// A visszafejtés a 4. bájttól indul, a verzió nyílt marad.
const NIKON_TITKOS_KEZDET: usize = 4;
/// Sorozatszám nélkül a kulcs: D50-en 0x22, máshol 0x60.
const NIKON_D50_KULCS: u32 = 0x22;
const NIKON_ALAP_KULCS: u32 = 0x60;
/// `LensData` verzió, a 7 bájt eltolása, titkosított-e.
const NIKON_VERZIOK: [([u8; 4], usize, bool); 6] = [
    (*b"0100", 6, false),
    (*b"0101", 0x0B, false),
    (*b"0201", 0x0B, true),
    (*b"0202", 0x0B, true),
    (*b"0203", 0x0B, true),
    (*b"0204", 0x0C, true),
];
/// A legnagyobb véges `f32`; fölötte az eredeti `fstp dword` lépése végtelent ír.
const F32_MAX: f64 = f32::MAX as f64;

struct CanonRekord {
    lens_type: u16,
    /// A gyújtó min, gyújtó max, rekesz min, rekesz max `f32` bitmintája.
    bitek: [u32; 4],
    nev: &'static str,
}

struct NikonRekord {
    /// A 8 bájtos azonosító, nagy bájtsorrendben.
    kulcs: u64,
    nev: &'static str,
}

/// Egy Nikon `LensID` kétféle alakja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LensAzonosito<'a> {
    /// A 8 bájtos azonosító bájtjai.
    Bajtok(&'a [u8]),
    /// Hexadecimális szöveg, szóközökkel és kis- vagy nagybetűvel is.
    Szoveg(&'a str),
}

/// A Nikon `LensID` hossza nem 8 bájt (a PicasaPy `ValueError` üzenetével).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LensAzonositoHiba {
    /// A kapott azonosító bájtjainak száma (szövegnél a jegyek fele, lefelé kerekítve).
    pub bajt: usize,
}

impl fmt::Display for LensAzonositoHiba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a Nikon LensID 8 bájt (16 hexa jegy), ez {} bájt",
            self.bajt
        )
    }
}

impl std::error::Error for LensAzonositoHiba {}

/// Az elosztó kulcsai: a gyártó dönti el, melyiket használja.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Kulcsok<'a> {
    /// A Canon `LensType`.
    pub lens_type: Option<i64>,
    /// A Nikon `LensID`.
    pub lens_id: Option<LensAzonosito<'a>>,
    /// Canon: a legkisebb gyújtótávolság.
    pub gyujto_min: Option<f32>,
    /// Canon: a legnagyobb gyújtótávolság.
    pub gyujto_max: Option<f32>,
    /// Canon: a legkisebb rekeszszám.
    pub rekesz_min: Option<f32>,
    /// Canon: a legnagyobb rekeszszám.
    pub rekesz_max: Option<f32>,
}

/// A Nikon-ág bemenetei a `LensData` visszafejtéséhez.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NikonKulcsok<'a> {
    /// A `SerialNumber` mező (`0x001d`).
    pub sorozatszam: Option<&'a str>,
    /// A zárszámláló.
    pub zarszamlalo: Option<u32>,
    /// A gépmodell.
    pub modell: Option<&'a str>,
}

/// Egy feloldott leírás: a szöveg, és hogy táblanév-e (egyébként tartalék leírás).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Talalat {
    /// A leírás.
    pub szoveg: String,
    /// Igaz, ha a táblából való név.
    pub tablanev: bool,
}

/// A Python `str.strip()` szóköz-fogalma: a Unicode `White_Space` és a `\x1c` és `\x1f` közötti
/// elválasztó vezérlők.
fn py_szokoz(karakter: char) -> bool {
    karakter.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&karakter)
}

fn py_strip(szoveg: &str) -> &str {
    szoveg.trim_matches(py_szokoz)
}

/// A mért összevetés: a bitminták egész különbsége kisebb, mint a tűrés. A hiányzó mért érték a
/// `0.0` bitmintája.
fn egyezik(tabla_bitek: u32, mert: Option<f32>) -> bool {
    tabla_bitek.abs_diff(mert.map_or(0, f32::to_bits)) < ULP_TURES
}

/// A Canon-ág: `LensType`, majd a négyes dönt az ütközésnél. A `None` mért érték a `0.0`-val ér
/// fel, mert a táblában is `0.0` jelzi a fix gyújtótávolságot és az állandó rekeszt.
pub fn canon_objektiv(
    lens_type: i64,
    gyujto_min: Option<f32>,
    gyujto_max: Option<f32>,
    rekesz_min: Option<f32>,
    rekesz_max: Option<f32>,
) -> Option<&'static str> {
    let kulcs = u16::try_from(lens_type).ok()?;
    let mert = [gyujto_min, gyujto_max, rekesz_min, rekesz_max];
    tabla::CANON
        .iter()
        .filter(|rekord| rekord.lens_type == kulcs)
        .find(|rekord| {
            rekord
                .bitek
                .iter()
                .zip(mert)
                .all(|(&tabla_bitek, mert)| egyezik(tabla_bitek, mert))
        })
        .map(|rekord| rekord.nev)
}

/// A táblabeli név a 8 bájtos kulcshoz; az ELSŐ előfordulás nyer (a táblában 5 kulcs ismétlődik).
fn nikon_kulcs_nev(kulcs: u64) -> Option<&'static str> {
    tabla::NIKON
        .iter()
        .find(|rekord| rekord.kulcs == kulcs)
        .map(|rekord| rekord.nev)
}

/// A Nikon-ág: a 8 bájtos `LensID` közvetlen kulcs.
///
/// Bájtként és hexadecimális szövegként is megadható. Más hosszúságnál hiba jön (a csendes `None`
/// elrejtené a hívó hibáját); a hexa jegyeken kívüli karakter nem hiba, csak nincs találat.
pub fn nikon_objektiv(
    lens_id: LensAzonosito<'_>,
) -> Result<Option<&'static str>, LensAzonositoHiba> {
    match lens_id {
        LensAzonosito::Bajtok(bajtok) => {
            let kulcs: [u8; 8] = bajtok
                .try_into()
                .map_err(|_| LensAzonositoHiba { bajt: bajtok.len() })?;
            Ok(nikon_kulcs_nev(u64::from_be_bytes(kulcs)))
        }
        LensAzonosito::Szoveg(szoveg) => {
            let hexa = py_strip(szoveg).replace(' ', "").to_uppercase();
            let jegyek = hexa.chars().count();
            if jegyek != 16 {
                return Err(LensAzonositoHiba { bajt: jegyek / 2 });
            }
            if !hexa.bytes().all(|jegy| jegy.is_ascii_hexdigit()) {
                return Ok(None);
            }
            Ok(u64::from_str_radix(&hexa, 16)
                .ok()
                .and_then(nikon_kulcs_nev))
        }
    }
}

/// Az elosztó: a gyártót a `make` dönti el. Ismeretlen gyártónál vagy hiányzó kulcsnál `None`,
/// nem tippel.
pub fn objektiv_neve(
    make: Option<&str>,
    kulcsok: &Kulcsok<'_>,
) -> Result<Option<&'static str>, LensAzonositoHiba> {
    let gyarto = py_strip(make.unwrap_or("")).to_lowercase();
    if gyarto.starts_with(CANON_ELOTAG) {
        return Ok(kulcsok.lens_type.and_then(|lens_type| {
            canon_objektiv(
                lens_type,
                kulcsok.gyujto_min,
                kulcsok.gyujto_max,
                kulcsok.rekesz_min,
                kulcsok.rekesz_max,
            )
        }));
    }
    if gyarto.starts_with(NIKON_ELOTAG) {
        return kulcsok.lens_id.map_or(Ok(None), nikon_objektiv);
    }
    Ok(None)
}

/// Egyszeres pontosságra kerekítés, az eredeti `fstp dword` lépése: a tartományon kívüli érték
/// (sérült fájl) végtelen lesz, ahogy az x87-en is.
fn f32_kerekit(ertek: f64) -> f32 {
    if ertek.abs() <= F32_MAX {
        ertek as f32
    } else if ertek.is_sign_negative() {
        f32::NEG_INFINITY
    } else {
        f32::INFINITY
    }
}

/// A gyújtótávolság: `szamlalo / nevezo`, `f32`-re kerekítve.
fn gyujto_f32(szamlalo: u16, nevezo: u16) -> f32 {
    f32_kerekit(f64::from(szamlalo) / f64::from(nevezo))
}

/// A rekeszszám: `2 ** (e / 64)`, `f32`-re kerekítve.
fn rekesz_f32(e: u16) -> f32 {
    f32_kerekit(2.0_f64.powf(f64::from(e) / 64.0))
}

/// A Canon-ág teljes menete: név a táblából, vagy tartalék leírás.
pub fn canon_leiras(beallitasok: &[u16]) -> Option<String> {
    canon_talalat(beallitasok).map(|talalat| talalat.szoveg)
}

/// Mint a `canon_leiras`, de megmondja, táblanév-e (`true`) vagy tartalék leírás (`false`).
///
/// A `beallitasok` a MakerNote `0x0001` (`CameraSettings`) tömbje. `None`, ha a tömb rövid, vagy
/// ha a számokból semmi nem írható ki.
pub fn canon_talalat(beallitasok: &[u16]) -> Option<Talalat> {
    let e = beallitasok;
    if e.len() < CANON_MIN_ELEM {
        return None;
    }
    let gyujto_min = if e[25] != 0 && e[24] != 0 {
        gyujto_f32(e[24], e[25])
    } else {
        0.0
    };
    let gyujto_max = if e[25] != 0 && e[23] != 0 && e[23] != e[24] {
        gyujto_f32(e[23], e[25])
    } else {
        0.0
    };
    let rekesz_min = if e[26] != 0 { rekesz_f32(e[26]) } else { 0.0 };
    let rekesz_max = if e[27] != 0 && e[27] != e[26] {
        rekesz_f32(e[27])
    } else {
        0.0
    };
    let tablabol = Some(i64::from(e[22]))
        .filter(|lens_type| (1..=CANON_LENS_TYPE_MAX).contains(lens_type))
        .and_then(|lens_type| {
            canon_objektiv(
                lens_type,
                Some(gyujto_min),
                Some(gyujto_max),
                Some(rekesz_min),
                Some(rekesz_max),
            )
        });
    if let Some(nev) = tablabol {
        return Some(Talalat {
            szoveg: nev.to_string(),
            tablanev: true,
        });
    }
    let leiras = tartalek_leiras(
        f64::from(gyujto_min),
        f64::from(gyujto_max),
        f64::from(rekesz_min),
        f64::from(rekesz_max),
    );
    (!leiras.is_empty()).then_some(Talalat {
        szoveg: leiras,
        tablanev: false,
    })
}

/// A Nikon `LensData` visszafejtése: a 4. bájttól XOR-folyam, az exiftool `Decrypt` szerkezetével
/// (a zárszámláló négy bájtja XOR-olva adja a második kulcsot). A `sorozat_kulcs` csak az alsó
/// bájtja számít.
pub fn nikon_visszafejt(lens_data: &[u8], sorozat_kulcs: u32, zarszamlalo: u32) -> Vec<u8> {
    let szamlalo_kulcs = zarszamlalo
        .to_le_bytes()
        .into_iter()
        .fold(0_u8, |kulcs, bajt| kulcs ^ bajt);
    let ci = tabla::NIKON_XLAT[0][usize::from(sorozat_kulcs.to_le_bytes()[0])];
    let mut cj = tabla::NIKON_XLAT[1][usize::from(szamlalo_kulcs)];
    let mut ck: u8 = 0x60;
    let mut ki = lens_data.to_vec();
    for bajt in ki.iter_mut().skip(NIKON_TITKOS_KEZDET) {
        cj = cj.wrapping_add(ci.wrapping_mul(ck));
        ck = ck.wrapping_add(1);
        *bajt ^= cj;
    }
    ki
}

/// A számjegyes sorozatszám maga a kulcs (alsó 32 bitje); különben a modell dönt: `D50`
/// utolsó szó esetén 0x22, máshol 0x60.
pub fn nikon_sorozat_kulcs(sorozatszam: Option<&str>, modell: Option<&str>) -> u32 {
    let szoveg = py_strip(sorozatszam.unwrap_or(""));
    if !szoveg.is_empty() && szoveg.bytes().all(|jegy| jegy.is_ascii_digit()) {
        return szoveg.bytes().fold(0_u32, |kulcs, jegy| {
            kulcs.wrapping_mul(10).wrapping_add(u32::from(jegy - b'0'))
        });
    }
    let utolso_szo = modell
        .unwrap_or("")
        .rsplit(py_szokoz)
        .find(|resz| !resz.is_empty());
    if utolso_szo == Some("D50") {
        NIKON_D50_KULCS
    } else {
        NIKON_ALAP_KULCS
    }
}

/// A Nikon-ág teljes menete: név a táblából, vagy tartalék leírás.
pub fn nikon_leiras(
    lens_data: Option<&[u8]>,
    lens_type: Option<i64>,
    kulcsok: &NikonKulcsok<'_>,
) -> Option<String> {
    nikon_talalat(lens_data, lens_type, kulcsok).map(|talalat| talalat.szoveg)
}

/// Mint a `nikon_leiras`, de megmondja, táblanév-e (`true`) vagy tartalék leírás (`false`).
///
/// `None`, ha a `LensData` hiányzik, ismeretlen verziójú, vagy nem hosszabb, mint `eltolás + 7`.
/// Titkosított verziónál zárszámláló nélkül is `None`: az eredeti ilyenkor is visszafejtene, de a
/// kulcs fele hiányzik, és a szemét kulcsból jövő név rosszabb a semminél.
pub fn nikon_talalat(
    lens_data: Option<&[u8]>,
    lens_type: Option<i64>,
    kulcsok: &NikonKulcsok<'_>,
) -> Option<Talalat> {
    let adat = lens_data.filter(|adat| !adat.is_empty())?;
    let elotag = adat.get(..4)?;
    let &(_, eltolas, titkos) = NIKON_VERZIOK
        .iter()
        .find(|(verzio, _, _)| verzio.as_slice() == elotag)?;
    if adat.len() <= eltolas + NIKON_P_HOSSZ {
        return None;
    }
    let nyers: Cow<'_, [u8]> = if titkos {
        let sorozat_kulcs = nikon_sorozat_kulcs(kulcsok.sorozatszam, kulcsok.modell);
        Cow::Owned(nikon_visszafejt(adat, sorozat_kulcs, kulcsok.zarszamlalo?))
    } else {
        Cow::Borrowed(adat)
    };
    let p = nyers.get(eltolas..eltolas + NIKON_P_HOSSZ)?;
    let tablabol = lens_type
        .filter(|lens_type| (1..=NIKON_LENS_TYPE_MAX).contains(lens_type))
        .and_then(|lens_type| {
            let alsobajt = (lens_type & 0xFF) as u8;
            nikon_kulcs_nev(u64::from_be_bytes([
                p[0], p[1], p[2], p[3], p[4], p[5], p[6], alsobajt,
            ]))
        });
    if let Some(nev) = tablabol {
        return Some(Talalat {
            szoveg: nev.to_string(),
            tablanev: true,
        });
    }
    let leiras = tartalek_leiras(
        5.0 * nikon_g(p[2]),
        5.0 * nikon_g(p[3]),
        nikon_g(p[4]),
        nikon_g(p[5]),
    );
    (!leiras.is_empty()).then_some(Talalat {
        szoveg: leiras,
        tablanev: false,
    })
}

/// `g(b) = 2 ** (b / 24)`.
fn nikon_g(bajt: u8) -> f64 {
    2.0_f64.powf(f64::from(bajt) / 24.0)
}

/// A tartalék leírás próbája, hogy van-e érték: ugyanaz a 8 ULP, a `0.0` ellen. A nem véges
/// számot (a túlcsorduló sérült érték) nem tekinti értéknek.
fn nem_nulla(ertek: f64) -> bool {
    ertek.is_finite() && !egyezik(0, Some(ertek as f32))
}

/// A `%d` formázás `int(ertek)` után: a törtrészt elhagyja, nullához csonkít.
fn egesz_csonkitva(ertek: f64) -> String {
    let csonkolt = ertek.trunc();
    if csonkolt == 0.0 {
        "0".to_string()
    } else {
        format!("{csonkolt:.0}")
    }
}

fn nulla_levag(szam: &str) -> String {
    if szam.contains('.') {
        szam.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        szam.to_string()
    }
}

/// A C `%.2g` formázás: két értékes jegy, a kitevő -4 és 1 között tizedes tört, azon kívül
/// kitevős alak (legalább két jegyű kitevővel), a záró nullák levágva.
fn ket_jegyu(ertek: f64) -> String {
    let nagysag = ertek.abs();
    let kitevos = format!("{nagysag:.1e}");
    let Some((mantissza, kitevo_szoveg)) = kitevos.split_once('e') else {
        return format!("{nagysag}");
    };
    let Ok(kitevo) = kitevo_szoveg.parse::<i32>() else {
        return format!("{nagysag}");
    };
    let torzs = if (-4..2).contains(&kitevo) {
        let tizedes = usize::try_from(1 - kitevo).unwrap_or(0);
        nulla_levag(&format!("{nagysag:.tizedes$}"))
    } else {
        let elojel = if kitevo < 0 { '-' } else { '+' };
        format!(
            "{}e{elojel}{:02}",
            nulla_levag(mantissza),
            kitevo.unsigned_abs()
        )
    };
    if ertek.is_sign_negative() {
        format!("-{torzs}")
    } else {
        torzs
    }
}

/// A tartalék leírás: a gyújtó csonkolva (`35-105mm`), a rekesz `%.2g`-vel (`f/3.5-4.5`). A két
/// rész közé csak akkor kerül szóköz, ha az első nem üres; ha egyik sincs, a szöveg üres.
pub fn tartalek_leiras(
    gyujto_min: f64,
    gyujto_max: f64,
    rekesz_min: f64,
    rekesz_max: f64,
) -> String {
    let gyujto = if !nem_nulla(gyujto_min) {
        String::new()
    } else if nem_nulla(gyujto_max) {
        format!(
            "{}-{}mm",
            egesz_csonkitva(gyujto_min),
            egesz_csonkitva(gyujto_max)
        )
    } else {
        format!("{}mm", egesz_csonkitva(gyujto_min))
    };
    let rekesz = if !nem_nulla(rekesz_min) {
        String::new()
    } else if nem_nulla(rekesz_max) {
        format!("f/{}-{}", ket_jegyu(rekesz_min), ket_jegyu(rekesz_max))
    } else {
        format!("f/{}", ket_jegyu(rekesz_min))
    };
    if gyujto.is_empty() || rekesz.is_empty() {
        gyujto + &rekesz
    } else {
        format!("{gyujto} {rekesz}")
    }
}
