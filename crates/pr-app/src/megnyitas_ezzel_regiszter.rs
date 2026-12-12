//! A Windows regisztrációs adatbázis kivonatának értelmezése a „Társítás” almenühöz (#395). A
//! héj a fájltípushoz társított programokat a kiterjesztés `OpenWithList` és `OpenWithProgids`
//! bejegyzéseiből építi (`docs/specs/ui-audit-context-menus.md` 6.3). A lekérdezés
//! (`megnyitas_ezzel_regiszter_lekerdezes.rs`) soronkénti kivonatot ad, ez a modul abból állít
//! elő programokat. Lemezhez és rendszerhíváshoz nem nyúl, ezért minden rendszeren, rögzített
//! bemenettel tesztelhető.
//!
//! # A kivonat
//!
//! Soronként, tabulátorral tagolva:
//!
//! - `K`, útvonal: egy létező kulcs (`HKCR\...` vagy `HKCU\...`); a következő sorok hozzá tartoznak
//! - `V`, név, adat: a kulcs egy értéke; az alapértelmezett érték neve üres; a nem szöveges
//!   értéknek nincs adata; a környezeti változók már behelyettesítve
//! - `S`, név: a kulcs egy alkulcsa
//!
//! Az útvonalak és a nevek kis- és nagybetűtől függetlenek, mint a regisztrációs adatbázisban.
//!
//! # A lista
//!
//! A héj sorrendjében: a felhasználó legutóbb használt programjai (`FileExts\<kit>\OpenWithList`,
//! az `MRUList` rendjében), a felhasználó és a gép `OpenWithProgids` bejegyzései, végül a gép
//! `OpenWithList` alkulcsai. Egy program a `shell\open\command` parancsával indul; amelyiknek
//! nincs szöveges parancsa (`DelegateExecute`, hiányzó kulcs), az kimarad, ahogy az azonos
//! azonosítójú és az azonos parancsú ismétlés is.

use std::collections::BTreeMap;

use super::windows_parancs::program_es_argumentumok;
use super::Program;

const FILEEXTS: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts";

/// A lekérdezett kulcsok, kisbetűs útvonal szerint.
#[derive(Debug, Clone, Default)]
pub struct Regisztracio {
    kulcsok: BTreeMap<String, Kulcs>,
}

#[derive(Debug, Clone, Default)]
struct Kulcs {
    ertekek: Vec<(String, String)>,
    alkulcsok: Vec<String>,
}

/// A lista egy jelöltje: amit a kiterjesztés bejegyzése megnevez.
enum Jelolt {
    /// Egy `Applications` alatti program (például `mspaint.exe`).
    Alkalmazas(String),
    /// Egy ProgID (például `jpegfile`).
    ProgId(String),
}

fn egyezik(egyik: &str, masik: &str) -> bool {
    egyik.to_lowercase() == masik.to_lowercase()
}

impl Kulcs {
    fn ertek(&self, nev: &str) -> Option<&str> {
        self.ertekek
            .iter()
            .find(|(ertek_neve, _)| egyezik(ertek_neve, nev))
            .map(|(_, adat)| adat.as_str())
    }

    /// Az `OpenWithList` programnevei: előbb az `MRUList` betűi szerint, utána a többi.
    fn mru_sorrendben(&self) -> Vec<&str> {
        let sorrend = self.ertek("MRUList").unwrap_or_default();
        let betu_nev = |betu: char| betu.to_string();
        let adatok: Vec<(&str, &str)> = self
            .ertekek
            .iter()
            .filter(|(nev, _)| !egyezik(nev, "MRUList"))
            .map(|(nev, adat)| (nev.as_str(), adat.as_str()))
            .collect();
        let elol = sorrend
            .chars()
            .filter_map(|betu| adatok.iter().find(|(nev, _)| egyezik(nev, &betu_nev(betu))));
        let maradek = adatok
            .iter()
            .filter(|(nev, _)| !sorrend.chars().any(|betu| egyezik(nev, &betu_nev(betu))));
        elol.chain(maradek)
            .map(|(_, adat)| *adat)
            .filter(|adat| !adat.is_empty())
            .collect()
    }
}

impl Regisztracio {
    /// A kivonat sorainak beolvasása; ami nem a leírt alakú, kimarad.
    pub fn kivonatbol(szoveg: &str) -> Self {
        let mut kulcsok: BTreeMap<String, Kulcs> = BTreeMap::new();
        let mut aktualis: Option<String> = None;
        for sor in szoveg.lines() {
            let mezok: Vec<&str> = sor.split('\t').collect();
            match mezok.as_slice() {
                ["K", ut, ..] => {
                    let ut = ut.to_lowercase();
                    kulcsok.entry(ut.clone()).or_default();
                    aktualis = Some(ut);
                }
                ["V", nev, adat @ ..] => {
                    if let Some(kulcs) = aktualis.as_ref().and_then(|ut| kulcsok.get_mut(ut)) {
                        kulcs.ertekek.push(((*nev).to_owned(), adat.join("\t")));
                    }
                }
                ["S", nev, ..] => {
                    if let Some(kulcs) = aktualis.as_ref().and_then(|ut| kulcsok.get_mut(ut)) {
                        kulcs.alkulcsok.push((*nev).to_owned());
                    }
                }
                _ => {}
            }
        }
        Self { kulcsok }
    }

    fn kulcs(&self, ut: &str) -> Option<&Kulcs> {
        self.kulcsok.get(&ut.to_lowercase())
    }

    /// A kiterjesztéshez (ponttal, például `.jpg`) társított programok a héj sorrendjében.
    pub fn programok(&self, kiterjesztes: &str) -> Vec<Program> {
        let mut ki: Vec<Program> = Vec::new();
        for program in self
            .jeloltek(kiterjesztes)
            .iter()
            .filter_map(|jelolt| self.program(jelolt))
        {
            let ismetles = |p: &Program| {
                egyezik(&p.azonosito, &program.azonosito) || egyezik(&p.exec, &program.exec)
            };
            if !ki.iter().any(ismetles) {
                ki.push(program);
            }
        }
        ki
    }

    fn jeloltek(&self, kiterjesztes: &str) -> Vec<Jelolt> {
        if kiterjesztes.len() < 2 || !kiterjesztes.starts_with('.') {
            return Vec::new();
        }
        let felhasznaloi = format!(r"{FILEEXTS}\{kiterjesztes}");
        let mut ki: Vec<Jelolt> = Vec::new();
        if let Some(lista) = self.kulcs(&format!(r"{felhasznaloi}\OpenWithList")) {
            ki.extend(
                lista
                    .mru_sorrendben()
                    .into_iter()
                    .map(|nev| Jelolt::Alkalmazas(nev.to_owned())),
            );
        }
        for ut in [
            format!(r"{felhasznaloi}\OpenWithProgids"),
            format!(r"HKCR\{kiterjesztes}\OpenWithProgids"),
        ] {
            if let Some(kulcs) = self.kulcs(&ut) {
                ki.extend(
                    kulcs
                        .ertekek
                        .iter()
                        .map(|(nev, _)| Jelolt::ProgId(nev.clone())),
                );
            }
        }
        if let Some(lista) = self.kulcs(&format!(r"HKCR\{kiterjesztes}\OpenWithList")) {
            ki.extend(lista.alkulcsok.iter().cloned().map(Jelolt::Alkalmazas));
        }
        ki
    }

    /// A jelölt programja; `None`, ha nincs szöveges indító parancsa.
    fn program(&self, jelolt: &Jelolt) -> Option<Program> {
        let (azonosito, alap, parancs_kulcs) = match jelolt {
            Jelolt::Alkalmazas(exe) => (
                format!(r"Applications\{exe}"),
                format!(r"HKCR\Applications\{exe}"),
                format!(r"HKCR\Applications\{exe}\shell\open\command"),
            ),
            Jelolt::ProgId(id) => (
                id.clone(),
                format!(r"HKCR\{id}\shell\open"),
                format!(r"HKCR\{id}\shell\open\command"),
            ),
        };
        let parancs = self.kulcs(&parancs_kulcs)?;
        if parancs.ertek("DelegateExecute").is_some() {
            return None;
        }
        let exec = parancs.ertek("")?.trim();
        let (program, _) = program_es_argumentumok(exec)?;
        let nev = self
            .kulcs(&alap)
            .and_then(|kulcs| kulcs.ertek("FriendlyAppName"))
            .map(str::trim)
            // a `@dll,-12` alakú hivatkozás erőforrás-szöveg, amit itt nem lehet feloldani
            .filter(|nev| !nev.is_empty() && !nev.starts_with('@'))
            .map_or_else(
                || {
                    let forras = match jelolt {
                        Jelolt::Alkalmazas(exe) => exe.as_str(),
                        Jelolt::ProgId(_) => program,
                    };
                    fajlnev_torzs(forras).to_owned()
                },
                str::to_owned,
            );
        Some(Program {
            azonosito,
            nev,
            exec: exec.to_owned(),
        })
    }
}

/// A fájlnév kiterjesztés nélkül, a `\` és a `/` jelek szerint az útvonal végéről.
fn fajlnev_torzs(ut: &str) -> &str {
    let nev = ut.rsplit(['\\', '/']).next().unwrap_or(ut);
    match nev.rsplit_once('.') {
        Some((torzs, _)) if !torzs.is_empty() => torzs,
        _ => nev,
    }
}

#[cfg(test)]
#[path = "megnyitas_ezzel_regiszter_tesztek.rs"]
mod tesztek;
