//! A db3 adatainak átvétele a `.picasa.ini`-be a PicasaPy `db3_atvetel.py` szerint: kulcsszó,
//! hely, arc, kézi mappasorrend és albumsorrend. Az "A" szabály: ahol az ini-ben már áll érték,
//! oda nem írunk, és az a fotó kihagyottnak számít.

use std::collections::HashSet;
use std::ops::Add;

use crate::db3_formatum::{geotag_szoveg, hely_szoveg, meglevo_rectek, prioritas_szoveg};
use crate::mezok::is_photo_section;
use crate::{is_python_whitespace, IniDocument, IniError};

/// A db3 `deferredface` ismeretlen-személy jelzése; a `.picasa.ini`-ben ez mellőzést jelent.
pub const ISMERETLEN_SZEMELY: &str = "ffffffffffffffff";
/// Az arcátvételkor írt arcfelismerő-verzió.
pub const FRVERSION: &str = "1.5";

/// Egy db3-ban talált arcrégió: kanonikus (16 jegyű, kisbetűs) téglalap és a név.
#[derive(Clone, Debug, PartialEq)]
pub struct Db3Arc {
    pub rect: String,
    pub nev: String,
}

/// Egy fotó átveendő db3-adatai; a fájlnév a `.picasa.ini` szakaszneve.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Db3Foto {
    pub nev: String,
    pub kulcsszavak: Vec<String>,
    pub szelesseg: Option<f64>,
    pub hosszusag: Option<f64>,
    pub arcok: Vec<Db3Arc>,
    pub kezi_prioritas: Option<f64>,
    /// (albumtoken, hely) párok.
    pub album_helyek: Vec<(String, f64)>,
}

/// Mit végzett az átvétel (a PicasaPy `AtvetelJelentes` mezői).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AtvetelJelentes {
    /// Hány `.picasa.ini`-t érintettünk.
    pub mappak: u64,
    /// Kézi mappa- vagy albumsorrendbe vett képek száma.
    pub sorrend: u64,
    pub kulcsszo: u64,
    pub hely: u64,
    pub arc: u64,
    /// Hány fotón volt db3-adat, de az ini-ben már állt érték.
    pub kihagyott: u64,
}

impl Add for AtvetelJelentes {
    type Output = Self;

    fn add(self, masik: Self) -> Self {
        Self {
            mappak: self.mappak.saturating_add(masik.mappak),
            sorrend: self.sorrend.saturating_add(masik.sorrend),
            kulcsszo: self.kulcsszo.saturating_add(masik.kulcsszo),
            hely: self.hely.saturating_add(masik.hely),
            arc: self.arc.saturating_add(masik.arc),
            kihagyott: self.kihagyott.saturating_add(masik.kihagyott),
        }
    }
}

fn kulcs_erteke<'a>(dokumentum: &'a IniDocument, nev: &str, kulcs: &str) -> Option<&'a str> {
    dokumentum
        .section(nev)
        .and_then(|szakasz| szakasz.get(kulcs))
}

fn van_erteke(dokumentum: &IniDocument, nev: &str, kulcs: &str) -> bool {
    kulcs_erteke(dokumentum, nev, kulcs)
        .is_some_and(|ertek| !ertek.trim_matches(is_python_whitespace).is_empty())
}

/// A tényleges kulcsszavak: levágva, üresek és ismétlődések nélkül, az első előfordulás sorrendjében.
fn atveendo_kulcsszavak(kulcsszavak: &[String]) -> Vec<String> {
    let mut eredmeny: Vec<String> = Vec::new();
    for nyers in kulcsszavak {
        let szo = nyers.trim_matches(is_python_whitespace);
        if !szo.is_empty() && !eredmeny.iter().any(|van| van == szo) {
            eredmeny.push(szo.to_owned());
        }
    }
    eredmeny
}

pub(crate) fn atveendo_arcok(arcok: &[Db3Arc]) -> impl Iterator<Item = &Db3Arc> {
    arcok.iter().filter(|arc| {
        !arc.nev.trim_matches(is_python_whitespace).is_empty()
            && !arc.nev.eq_ignore_ascii_case(ISMERETLEN_SZEMELY)
    })
}

/// Az albumhivatkozások tokenjei (`albums=`).
fn tagsagok(nyers: Option<&str>) -> Vec<&str> {
    nyers
        .unwrap_or("")
        .split(',')
        .filter(|token| !token.is_empty())
        .collect()
}

/// Az `albumorder=` érvényes párjai: az első érvényes pár nyer tokenenként.
fn parse_helyek(nyers: Option<&str>) -> Vec<(String, f64)> {
    let mut helyek: Vec<(String, f64)> = Vec::new();
    for par in nyers.unwrap_or("").split(',') {
        let Some((token, hely)) = par.split_once(':') else {
            continue;
        };
        let token = token.trim_matches(is_python_whitespace);
        if token.is_empty() || helyek.iter().any(|(van, _)| van == token) {
            continue;
        }
        if let Ok(hely) = hely.trim_matches(is_python_whitespace).parse::<f64>() {
            if hely.is_finite() {
                helyek.push((token.to_owned(), hely));
            }
        }
    }
    helyek
}

/// Egy kép szakaszának érvényes albumtokenjei: csak az `albums=`-ben is szereplő pár érvényes.
fn szakasz_albumtokenjei(dokumentum: &IniDocument, nev: &str) -> Vec<String> {
    let Some(szakasz) = dokumentum.section(nev) else {
        return Vec::new();
    };
    let Some(nyers) = szakasz.get("albumorder") else {
        return Vec::new();
    };
    let tagok = tagsagok(szakasz.get("albums"));
    parse_helyek(Some(nyers))
        .into_iter()
        .filter(|(token, _)| tagok.contains(&token.as_str()))
        .map(|(token, _)| token)
        .collect()
}

/// A dokumentum képszakaszaiban már álló, érvényes albumhelyek tokenjei.
pub fn meglevo_albumtokenek(dokumentum: &IniDocument) -> HashSet<String> {
    dokumentum
        .sections()
        .filter(|szakasz| is_photo_section(szakasz.name()))
        .flat_map(|szakasz| szakasz_albumtokenjei(dokumentum, szakasz.name()))
        .collect()
}

/// Az `albumorder=` nyers szövegében csak a token párja cserélődik, a többi bájtra marad.
fn par_cserelve(nyers: Option<&str>, token: &str, hely: f64) -> String {
    let uj_par = format!("{token}:{}", hely_szoveg(hely));
    let mut parok: Vec<&str> = match nyers {
        Some(nyers) if !nyers.is_empty() => nyers.split(',').collect(),
        _ => Vec::new(),
    };
    let talalat = parok
        .iter()
        .position(|par| parse_helyek(Some(par)).iter().any(|(van, _)| van == token));
    match talalat {
        Some(index) => parok[index] = &uj_par,
        None => parok.push(&uj_par),
    }
    parok.join(",")
}

fn albumhelyek_beirva(
    dokumentum: IniDocument,
    token: &str,
    helyek: &[(String, f64)],
) -> Result<IniDocument, IniError> {
    let mut eredmeny = dokumentum;
    for (nev, hely) in helyek {
        let Some(szakasz) = eredmeny.section(nev) else {
            continue;
        };
        if !tagsagok(szakasz.get("albums")).contains(&token) {
            continue;
        }
        let ertek = par_cserelve(szakasz.get("albumorder"), token, *hely);
        eredmeny = eredmeny.ertek_beallitva(nev, "albumorder", &ertek)?;
    }
    Ok(eredmeny)
}

fn kulcsszavak_atvetele(
    dokumentum: &IniDocument,
    foto: &Db3Foto,
) -> Result<Option<IniDocument>, IniError> {
    let atveendo = atveendo_kulcsszavak(&foto.kulcsszavak);
    if atveendo.is_empty() || van_erteke(dokumentum, &foto.nev, "keywords") {
        return Ok(None);
    }
    dokumentum
        .ertek_beallitva(&foto.nev, "keywords", &atveendo.join(","))
        .map(Some)
}

fn hely_atvetele(
    dokumentum: &IniDocument,
    foto: &Db3Foto,
) -> Result<Option<IniDocument>, IniError> {
    let (Some(szelesseg), Some(hosszusag)) = (foto.szelesseg, foto.hosszusag) else {
        return Ok(None);
    };
    if van_erteke(dokumentum, &foto.nev, "geotag") {
        return Ok(None);
    }
    let Some(ertek) = geotag_szoveg(szelesseg, hosszusag) else {
        return Ok(None);
    };
    dokumentum
        .ertek_beallitva(&foto.nev, "geotag", &ertek)
        .map(Some)
}

/// EGY mappa átvétele; a jelentés a dokumentum előtti állapotából számol. Az `uj_azonosito` az
/// új személyek `[Contacts2]` azonosítóját adja.
pub fn mappa_atvetel(
    dokumentum: &IniDocument,
    fotok: &[Db3Foto],
    jogosult_albumok: Option<&HashSet<String>>,
    uj_azonosito: &mut dyn FnMut() -> String,
) -> Result<(IniDocument, AtvetelJelentes), IniError> {
    let nevek = &mut HashSet::new();
    mappa_atvetel_nevekkel(dokumentum, fotok, jogosult_albumok, uj_azonosito, nevek)
}

/// Mint a [`mappa_atvetel`], és az `irt_kepek` halmazba teszi azoknak a képeknek a nevét,
/// amelyekhez legalább egy mezőt írt (#1206).
pub(crate) fn mappa_atvetel_nevekkel(
    dokumentum: &IniDocument,
    fotok: &[Db3Foto],
    jogosult_albumok: Option<&HashSet<String>>,
    uj_azonosito: &mut dyn FnMut() -> String,
    irt_kepek: &mut HashSet<String>,
) -> Result<(IniDocument, AtvetelJelentes), IniError> {
    let mut eredmeny = dokumentum.clone();
    let mut jelentes = AtvetelJelentes::default();
    for foto in fotok {
        let volt_kulcsszo = !atveendo_kulcsszavak(&foto.kulcsszavak).is_empty()
            && van_erteke(&eredmeny, &foto.nev, "keywords");
        let volt_hely = foto.szelesseg.is_some()
            && foto.hosszusag.is_some()
            && van_erteke(&eredmeny, &foto.nev, "geotag");
        let foglalt = kulcs_erteke(&eredmeny, &foto.nev, "faces").map(meglevo_rectek);
        let volt_arc = atveendo_arcok(&foto.arcok).any(|arc| {
            foglalt
                .as_ref()
                .is_some_and(|rectek| rectek.contains(&arc.rect))
        });

        if let Some(uj) = kulcsszavak_atvetele(&eredmeny, foto)? {
            eredmeny = uj;
            jelentes.kulcsszo += 1;
            irt_kepek.insert(foto.nev.clone());
        }
        if let Some(uj) = hely_atvetele(&eredmeny, foto)? {
            eredmeny = uj;
            jelentes.hely += 1;
            irt_kepek.insert(foto.nev.clone());
        }
        if let Some(uj) = crate::db3_arc::arcok_atvetele(&eredmeny, foto, uj_azonosito)? {
            eredmeny = uj;
            jelentes.arc += 1;
            irt_kepek.insert(foto.nev.clone());
        }
        jelentes.kihagyott += u64::from(volt_kulcsszo || volt_hely || volt_arc);
    }
    let (eredmeny, sorrend, sorrend_kepek) = sorrendek_atvetele(eredmeny, fotok, jogosult_albumok)?;
    jelentes.sorrend = sorrend;
    irt_kepek.extend(sorrend_kepek);
    Ok((eredmeny, jelentes))
}

/// A kézi mappasorrend (`priority=`) és az albumsorrend (`albumorder=`) átvétele.
fn sorrendek_atvetele(
    dokumentum: IniDocument,
    fotok: &[Db3Foto],
    jogosult_albumok: Option<&HashSet<String>>,
) -> Result<(IniDocument, u64, Vec<String>), IniError> {
    let mut eredmeny = dokumentum;
    let mut sorrend = 0_u64;
    let mut irt_kepek: Vec<String> = Vec::new();
    let mut feldolgozott: HashSet<String> = HashSet::new();
    let van_mappasorrend = eredmeny
        .sections()
        .filter(|szakasz| is_photo_section(szakasz.name()))
        .any(|szakasz| szakasz.get("priority").is_some());
    if !van_mappasorrend {
        for foto in fotok {
            let Some(prioritas) = foto.kezi_prioritas else {
                continue;
            };
            if !feldolgozott.insert(foto.nev.clone()) {
                continue;
            }
            eredmeny =
                eredmeny.ertek_beallitva(&foto.nev, "priority", &prioritas_szoveg(prioritas))?;
            sorrend += 1;
            irt_kepek.push(foto.nev.clone());
        }
    }

    let meglevo = meglevo_albumtokenek(&eredmeny);
    let mut uj_helyek: Vec<(String, Vec<(String, f64)>)> = Vec::new();
    for foto in fotok {
        let Some(szakasz) = eredmeny.section(&foto.nev) else {
            continue;
        };
        let tagok = tagsagok(szakasz.get("albums"));
        for (token, hely) in &foto.album_helyek {
            if meglevo.contains(token)
                || jogosult_albumok.is_some_and(|jogosult| !jogosult.contains(token))
                || !tagok.contains(&token.as_str())
            {
                continue;
            }
            let csoport = match uj_helyek.iter().position(|(van, _)| van == token) {
                Some(index) => &mut uj_helyek[index].1,
                None => {
                    uj_helyek.push((token.clone(), Vec::new()));
                    let utolso = uj_helyek.len() - 1;
                    &mut uj_helyek[utolso].1
                }
            };
            match csoport.iter().position(|(nev, _)| *nev == foto.nev) {
                Some(index) => csoport[index].1 = *hely,
                None => csoport.push((foto.nev.clone(), *hely)),
            }
        }
    }
    for (token, helyek) in &uj_helyek {
        eredmeny = albumhelyek_beirva(eredmeny, token, helyek)?;
        irt_kepek.extend(helyek.iter().map(|(nev, _)| nev.clone()));
        for (nev, _) in helyek {
            if feldolgozott.insert(nev.clone()) {
                sorrend += 1;
            }
        }
    }
    Ok((eredmeny, sorrend, irt_kepek))
}
