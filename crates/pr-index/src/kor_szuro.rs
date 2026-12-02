//! A keresési idő-csúszka felület nélküli, PicasaPy-val mért modellje.
//!
//! A csúszka 0 értéke kikapcsolja a korhatárt. Más, 0 és 1 közötti értéknél
//! a megengedett kor napokban `2^(13 * (1 - s)) + 1`. A feliratokhoz tartozó
//! egész mértékegységek csonkoltak, nem kerekítettek.

use std::error::Error;
use std::fmt;

const NAP_PER_MIKROSZEKUNDUM: f64 = 86_400_000_000.0;
const NAP_PER_MIKROSZEKUNDUM_I128: i128 = 86_400_000_000;
const MIKROSZEKUNDUM_NAP: u64 = 86_400_000_000;
const MAX_DATUM_ORDINAL: i128 = 3_652_059;

/// A PicasaPy `datetime` napja, napközi ideje és opcionális, rögzített eltolása.
///
/// A nap sorszáma a Python `date.toordinal()` alakját követi, ahol az első nap
/// sorszáma 1. Az idő mikroszekundumban van éjfél óta. A vágópont számítása
/// falióra szerint történik, a megadott időzóna-eltolást változatlanul hagyja,
/// ahogy a Python `datetime - timedelta` teszi. Változó eltolású zónát a hívó
/// old fel a visszaadott dátum alapján.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Idopont {
    /// A naptári nap sorszáma a Python `date.toordinal()` szerint.
    pub datum_ordinal: i32,
    /// Mikroszekundumok száma éjfél óta, a napközi időzóna nélkül.
    pub mikroszekundum: u64,
    /// Rögzített UTC-eltolás mikroszekundumban; `None` jelöli a naiv dátumot.
    pub zonaeltolas_mikroszekundum: Option<i64>,
}

/// A modell bemenetének vagy dátumszámításának hibái.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hiba {
    /// A csúszka értéke nem esik a PicasaPy által elfogadott zárt intervallumba.
    CsuszkaTartomanyonKivul,
    /// A megadott naptári dátum vagy időzóna-eltolás érvénytelen.
    ErvenytelenIdopont,
    /// A PicasaPy `timedelta` művelete nem véges napértéket kapna.
    NemVegesNap,
    /// A kapott dátum kívül esik a Python `datetime` tartományán.
    DatumTulcsordulas,
    /// A PicasaPy `math.trunc` művelete nem véges napértéket kapna.
    NemVegesFeliratNap,
}

impl fmt::Display for Hiba {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CsuszkaTartomanyonKivul => {
                write!(formatter, "a csúszka értéke nem esik 0 és 1 közé")
            }
            Self::ErvenytelenIdopont => write!(formatter, "érvénytelen dátum vagy időzóna"),
            Self::NemVegesNap => write!(formatter, "a napérték nem véges"),
            Self::DatumTulcsordulas => {
                write!(formatter, "a vágópont kívül esik a dátumtartományon")
            }
            Self::NemVegesFeliratNap => write!(formatter, "a felirat napértéke nem véges"),
        }
    }
}

impl Error for Hiba {}

/// A feliratok nyelve. A magyar alakok a hivatalos PicasaPy `.ts` fordítások.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nyelv {
    /// Az eredeti Picasa angol szöveg.
    Angol,
    /// A PicasaPy hivatalos magyar fordítása.
    Magyar,
}

/// A csúszkaértékből számított maximális kor napban, vagy `None`, ha `s == 0`.
pub fn napok(s: f64) -> Result<Option<f64>, Hiba> {
    if !(0.0..=1.0).contains(&s) {
        return Err(Hiba::CsuszkaTartomanyonKivul);
    }
    if s == 0.0 {
        return Ok(None);
    }
    Ok(Some(2.0_f64.powf(13.0 * (1.0 - s)) + 1.0))
}

/// A `most - nap` művelet a Python `datetime` mikroszekundumos pontosságával.
pub fn vagopont(nap: f64, most: Idopont) -> Result<Idopont, Hiba> {
    if !(1..=MAX_DATUM_ORDINAL).contains(&i128::from(most.datum_ordinal))
        || most.mikroszekundum >= MIKROSZEKUNDUM_NAP
        || most
            .zonaeltolas_mikroszekundum
            .is_some_and(|eltolas| !(-86_399_999_999_i64..=86_399_999_999_i64).contains(&eltolas))
    {
        return Err(Hiba::ErvenytelenIdopont);
    }
    if !nap.is_finite() {
        return Err(Hiba::NemVegesNap);
    }

    let egesz_nap = nap.trunc();
    if egesz_nap.abs() > MAX_DATUM_ORDINAL as f64 {
        return Err(Hiba::DatumTulcsordulas);
    }
    let tort_nap = nap - egesz_nap;
    let eltolasi_mikroszekundum = (egesz_nap as i128)
        .checked_mul(NAP_PER_MIKROSZEKUNDUM_I128)
        .and_then(|egesz| {
            egesz.checked_add(kerekites_feleven_parosra(tort_nap * NAP_PER_MIKROSZEKUNDUM))
        })
        .ok_or(Hiba::DatumTulcsordulas)?;
    let most_mikroszekundum = (i128::from(most.datum_ordinal) - 1) * NAP_PER_MIKROSZEKUNDUM_I128
        + i128::from(most.mikroszekundum);
    let cel_mikroszekundum = most_mikroszekundum - eltolasi_mikroszekundum;
    let max_mikroszekundum = MAX_DATUM_ORDINAL * NAP_PER_MIKROSZEKUNDUM_I128 - 1;
    if !(0..=max_mikroszekundum).contains(&cel_mikroszekundum) {
        return Err(Hiba::DatumTulcsordulas);
    }

    let ordinal = cel_mikroszekundum.div_euclid(NAP_PER_MIKROSZEKUNDUM_I128) + 1;
    let mikroszekundum = cel_mikroszekundum.rem_euclid(NAP_PER_MIKROSZEKUNDUM_I128);
    Ok(Idopont {
        datum_ordinal: i32::try_from(ordinal).map_err(|_| Hiba::DatumTulcsordulas)?,
        mikroszekundum: u64::try_from(mikroszekundum).map_err(|_| Hiba::DatumTulcsordulas)?,
        zonaeltolas_mikroszekundum: most.zonaeltolas_mikroszekundum,
    })
}

/// A PicasaPy `felirat` függvénye az eredeti angol vagy a hivatalos magyar szöveggel.
pub fn felirat(nap: f64, nyelv: Nyelv) -> Result<String, Hiba> {
    if nap < 30.0 {
        return uzenet(nyelv, "days", csonkolt_szam(nap)?);
    }
    let hetek_nap = nap / 7.0;
    let hetek = csonkolt_szam(hetek_nap)?;
    if hetek_nap.trunc() < 10.0 {
        return uzenet(nyelv, "weeks", hetek);
    }
    let honapok_nap = nap / 30.0;
    let evek_nap = nap / 365.0;
    let honapok = csonkolt_szam(honapok_nap)?;
    let evek = csonkolt_szam(evek_nap)?;
    if honapok_nap.trunc() <= 12.0 || evek_nap.trunc() == 0.0 {
        uzenet(nyelv, "months", honapok)
    } else {
        uzenet(nyelv, "years", evek)
    }
}

/// A PicasaPy `sav_felirat` függvénye, beleértve a mért kettős szóközt.
pub fn sav_felirat(nap: f64, nyelv: Nyelv) -> Result<String, Hiba> {
    let elo = match nyelv {
        Nyelv::Angol => "Date Range: ",
        Nyelv::Magyar => "Dátumtartomány: ",
    };
    Ok(format!("{elo} {}", felirat(nap, nyelv)?))
}

fn csonkolt_szam(ertek: f64) -> Result<String, Hiba> {
    if !ertek.is_finite() {
        return Err(Hiba::NemVegesFeliratNap);
    }
    let csonkolt = ertek.trunc();
    if csonkolt == 0.0 {
        Ok("0".to_string())
    } else {
        Ok(format!("{csonkolt:.0}"))
    }
}

fn uzenet(nyelv: Nyelv, egyseg: &str, mennyiseg: String) -> Result<String, Hiba> {
    let sablon = match (nyelv, egyseg) {
        (Nyelv::Angol, "days") => "Pictures up to %d days old.",
        (Nyelv::Angol, "weeks") => "Pictures up to %d weeks old.",
        (Nyelv::Angol, "months") => "Pictures up to %d months old.",
        (Nyelv::Angol, "years") => "Pictures up to %d years old.",
        (Nyelv::Magyar, "days") => "Legfeljebb %d napos képek.",
        (Nyelv::Magyar, "weeks") => "Legfeljebb %d hetes képek.",
        (Nyelv::Magyar, "months") => "Legfeljebb %d hónapos képek.",
        (Nyelv::Magyar, "years") => "Legfeljebb %d éves képek.",
        _ => return Err(Hiba::NemVegesFeliratNap),
    };
    Ok(sablon.replacen("%d", &mennyiseg, 1))
}

fn kerekites_feleven_parosra(ertek: f64) -> i128 {
    let csonkolt = ertek.trunc();
    let tort = ertek - csonkolt;
    let egesz = csonkolt as i128;
    if tort.abs() < 0.5 || (tort.abs() == 0.5 && egesz % 2 == 0) {
        egesz
    } else if tort.is_sign_negative() {
        egesz - 1
    } else {
        egesz + 1
    }
}
