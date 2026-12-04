//! A mappa tulajdonságai párbeszéd felület nélküli modellje (#279).
//!
//! Piszkozat, a mezők ellenőrzése és az OK-ra kimenő változtatások leírása a
//! PicasaPy `FolderPropertiesDialog.qml` futtatott értékei szerint
//! (`tests/mappa_tulajdonsag_meres.py`). A modell nem nyúl a lemezhez: sem a
//! `.picasa.ini` íróját, sem az átnevezést nem hívja. A lemezről tudható
//! tényeket a hívó adja át ([`MappaTenyek`]).

use std::fmt;
use std::path::{Path, PathBuf};

#[path = "mappa_tulajdonsag_datum.rs"]
mod datum;
#[path = "mappa_tulajdonsag_ut.rs"]
mod ut;

pub use datum::{Datum, DatumAlak, HonapNevek, Naptarnap};
#[cfg(test)]
use ut::meghajto_perjel_nelkul;
pub use ut::{helyi_utvonal, UtSzabaly};

/// A sikertelen átnevezés hibaablakának címe (angol forrásszöveg).
pub const ATNEVEZES_HIBA_CIM: &str = "Cannot Rename Folder";

/// A mappanévből kimaradó jelek.
const TILTOTT_JELEK: &str = "<>:\"/\\|?*";
/// A teljes egyezésnél aláhúzással megtoldott nevek.
const TOLDOTT_NEVEK: [&str; 4] = ["aux", "con", "nul", "prn"];
/// Ennél kisebb évet a PicasaPy dátumírója csendben eldob.
const LEGKISEBB_IRHATO_EV: u16 = 1000;

/// A mappa tárolt tulajdonságai, ahogy a hívó beolvasta.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MappaAdat {
    /// A mappa útvonala.
    pub utvonal: String,
    /// A kézi dátum-felülírás; `None`, ha nincs vagy nem érvényes.
    pub datum: Option<Naptarnap>,
    /// A `[Picasa]/description` értéke.
    pub leiras: String,
    /// A `[Picasa]/location` értéke.
    pub helyszin: String,
    /// A diavetítés és a film zenéje be van-e kapcsolva.
    pub zene_be: bool,
    /// A tárolt zenefájl útvonala; kikapcsolt zene mellett is megmaradhat.
    pub zene_fajl: String,
}

/// A lemezről és a program állapotáról tudható tények az átnevezés ellenőrzéséhez.
///
/// A hívó a felület szálán kívül gyűjti össze őket; csak megváltozott névnél számítanak.
#[derive(Clone, Copy)]
pub struct MappaTenyek<'a> {
    /// A forrás létező mappa.
    pub letezik: bool,
    /// A mappa rendszermappa (meghajtó gyökere, rendszerút vagy a saját könyvtár).
    pub rendszermappa: bool,
    /// A mappában vagy alatta lévő kép szerkesztés alatt áll.
    pub kep_szerkesztes_alatt: bool,
    /// Igaz, ha a szülőben a megadott néven az átnevezett mappától eltérő bejegyzés áll.
    pub nev_foglalt: &'a dyn Fn(&str) -> bool,
}

/// A párbeszédet lezáró gomb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gomb {
    /// Mentés (a mezőkben az Enter is ezt jelenti).
    Ok,
    /// Elvetés.
    Megse,
}

/// Egy kimenő változtatás leírása; a lista sorrendje a végrehajtás sorrendje.
///
/// Az átnevezés, a névsor vagy a helyszín hibájánál a PicasaPy a további
/// lépéseket elhagyja; a leírás, a dátum és a zene írása egymástól független.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Valtozas {
    /// A mappa átnevezése a szülőjén belül, az index útvonalaival együtt.
    Atnevezes { forras: PathBuf, cel: PathBuf },
    /// A `[Picasa]/name` sor egyeztetése a mappa nevével (egyező értéknél nincs írás).
    NevSor { mappa: PathBuf, nev: String },
    /// A `[Picasa]/location` beállítása; `None` törli a kulcsot.
    Helyszin {
        mappa: PathBuf,
        helyszin: Option<String>,
    },
    /// A `[Picasa]/description` beállítása; `None` törli a kulcsot.
    Leiras {
        mappa: PathBuf,
        leiras: Option<String>,
    },
    /// A kézi dátum beállítása; `None` az automatikus dátum (a kulcs törlése).
    /// Végrehajtás után a mappát újra kell szinkronizálni.
    Datum {
        mappa: PathBuf,
        datum: Option<Naptarnap>,
    },
    /// A `usemusic` jelző és a `music` útvonal; `None` fájl törli a `music` kulcsot.
    Zene {
        mappa: PathBuf,
        bekapcsolva: bool,
        fajl: Option<String>,
    },
}

/// Az átnevezés megtagadásának oka; a szövege a hibaablakban jelenik meg.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtnevezesHiba {
    SzerkesztesAlatt,
    NemTalalhato(PathBuf),
    Rendszermappa,
    UresNev,
    FenntartottNev,
    FoglaltNev,
}

impl fmt::Display for AtnevezesHiba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let szoveg = match self {
            Self::NemTalalhato(ut) => {
                return write!(f, "A mappa nem található: {}", ut.display());
            }
            Self::SzerkesztesAlatt => {
                "A mappa nem nevezhető át, amíg egy benne lévő kép szerkesztés alatt áll. \
                 Zárja be a szerkesztőt, majd próbálja újra."
            }
            Self::Rendszermappa => "Rendszermappa nem nevezhető át.",
            Self::UresNev => "A mappanév nem lehet üres.",
            Self::FenntartottNev => {
                "Ez a név a Windows rendszerben fenntartott, ezért nem használható."
            }
            Self::FoglaltNev => "Ilyen nevű mappa már létezik.",
        };
        f.write_str(szoveg)
    }
}

/// Miért nem megy ki semmi az OK után.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OkHiba {
    /// Hibás dátum: az OK gomb tiltott.
    HibasDatum,
    /// Az átnevezés nem indítható: hibaablak, a párbeszéd nyitva marad.
    Atnevezes(AtnevezesHiba),
    /// A mappának nincs neve (gyökér): a párbeszéd szó nélkül nyitva marad.
    NincsMappanev,
}

/// Az OK után megnyíló hibaablak tartalma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hibaablak {
    /// Az ablak címe (angol forrásszöveg).
    pub cim: &'static str,
    /// Az üzenet.
    pub szoveg: String,
}

impl OkHiba {
    /// A hibaablak, ha az OK ilyet nyit: a PicasaPy csak a meg nem engedett átnevezésnél teszi.
    #[must_use]
    pub fn hibaablak(&self) -> Option<Hibaablak> {
        match self {
            Self::Atnevezes(hiba) => Some(Hibaablak {
                cim: ATNEVEZES_HIBA_CIM,
                szoveg: hiba.to_string(),
            }),
            Self::HibasDatum | Self::NincsMappanev => None,
        }
    }
}

/// A párbeszéd mezői az OK vagy a Mégse megnyomásáig.
///
/// Minden módosító metódus új példányt ad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piszkozat {
    alap: MappaAdat,
    alak: DatumAlak,
    utszabaly: UtSzabaly,
    nev: String,
    datum_mezo: String,
    leiras: String,
    helyszin: String,
    zene_be: bool,
    zene_fajl: String,
}

/// A Név mező kezdőértéke: az utolsó `/` vagy `\` utáni rész.
fn kezdo_nev(utvonal: &str) -> &str {
    utvonal
        .rfind(['/', '\\'])
        .map_or(utvonal, |hely| &utvonal[hely + 1..])
}

impl Piszkozat {
    /// A párbeszéd nyitása a mappa tárolt értékeivel, a nyelvi dátumalakkal.
    #[must_use]
    pub fn megnyit(alap: MappaAdat, alak: DatumAlak) -> Self {
        Self {
            utszabaly: UtSzabaly::futo(),
            nev: kezdo_nev(&alap.utvonal).to_owned(),
            datum_mezo: alap.datum.map_or_else(String::new, |nap| alak.formaz(nap)),
            alak,
            leiras: alap.leiras.clone(),
            helyszin: alap.helyszin.clone(),
            zene_be: alap.zene_be,
            zene_fajl: alap.zene_fajl.clone(),
            alap,
        }
    }

    /// A Név mező.
    #[must_use]
    pub fn nev(&self) -> &str {
        &self.nev
    }

    /// A dátum állapota: a mező szövege úgy, ahogy a párbeszéd visszaolvassa.
    #[must_use]
    pub fn datum(&self) -> Datum {
        self.alak.elemez(&self.datum_mezo)
    }

    /// A Dátum mező szövege.
    #[must_use]
    pub fn datum_mezo(&self) -> &str {
        &self.datum_mezo
    }

    /// A leírás mező.
    #[must_use]
    pub fn leiras(&self) -> &str {
        &self.leiras
    }

    /// A helyszín mező.
    #[must_use]
    pub fn helyszin(&self) -> &str {
        &self.helyszin
    }

    /// A zene jelölőnégyzete.
    #[must_use]
    pub fn zene_be(&self) -> bool {
        self.zene_be
    }

    /// A zenefájl mező.
    #[must_use]
    pub fn zene_fajl(&self) -> &str {
        &self.zene_fajl
    }

    /// A zenefájl mező és a `Browse...` gomb csak bekapcsolt zenénél él.
    #[must_use]
    pub fn zene_mezo_engedett(&self) -> bool {
        self.zene_be
    }

    /// A `Choose date` naptárában kijelölt nap; `None` esetén a mai hónap nyílik.
    #[must_use]
    pub fn naptar_kezdonap(&self) -> Option<Naptarnap> {
        match self.datum() {
            Datum::Valasztott(nap) => Some(nap),
            Datum::Automatikus | Datum::Hibas(_) => None,
        }
    }

    /// Az OK gombot csak a hibás dátum tiltja; a nevet az OK ellenőrzi.
    #[must_use]
    pub fn ok_engedett(&self) -> bool {
        !matches!(self.datum(), Datum::Hibas(_))
    }

    /// Új név a Név mezőben, tisztítás nélkül.
    #[must_use]
    pub fn with_nev(&self, nev: &str) -> Self {
        Self {
            nev: nev.to_owned(),
            ..self.clone()
        }
    }

    /// Kézzel beírt dátum.
    #[must_use]
    pub fn with_datum_szoveg(&self, szoveg: &str) -> Self {
        Self {
            datum_mezo: szoveg.to_owned(),
            ..self.clone()
        }
    }

    /// Az `Automatic date` gomb: a mező kiürül.
    #[must_use]
    pub fn with_automatikus_datum(&self) -> Self {
        self.with_datum_szoveg("")
    }

    /// A naptárból választott nap: a nyelvi alakban kerül a mezőbe.
    #[must_use]
    pub fn with_valasztott_datum(&self, nap: Naptarnap) -> Self {
        self.with_datum_szoveg(&self.alak.formaz(nap))
    }

    /// Új leírás.
    #[must_use]
    pub fn with_leiras(&self, leiras: &str) -> Self {
        Self {
            leiras: leiras.to_owned(),
            ..self.clone()
        }
    }

    /// Új helyszín.
    #[must_use]
    pub fn with_helyszin(&self, helyszin: &str) -> Self {
        Self {
            helyszin: helyszin.to_owned(),
            ..self.clone()
        }
    }

    /// A zene jelölőnégyzetének állítása; a fájlútvonal megmarad.
    #[must_use]
    pub fn with_zene_be(&self, zene_be: bool) -> Self {
        Self {
            zene_be,
            ..self.clone()
        }
    }

    /// Kézzel beírt zenefájl.
    #[must_use]
    pub fn with_zene_fajl(&self, fajl: &str) -> Self {
        Self {
            zene_fajl: fajl.to_owned(),
            ..self.clone()
        }
    }

    /// Más rendszer útvonalszabálya a zenefájlhoz; nyitáskor a futó programé érvényes.
    #[must_use]
    pub fn with_utszabaly(&self, utszabaly: UtSzabaly) -> Self {
        Self {
            utszabaly,
            ..self.clone()
        }
    }

    /// A `Browse...` választása: útvonal vagy `file:` URL, helyi útvonalként.
    #[must_use]
    pub fn with_tallozott_zene(&self, valasztott: &str) -> Self {
        self.with_zene_fajl(&helyi_utvonal(valasztott, self.utszabaly))
    }

    /// A párbeszéd lezárása: a Mégse után semmi, az OK után a kimenő változtatások.
    ///
    /// # Errors
    ///
    /// Hibás dátumnál, nem indítható átnevezésnél és név nélküli mappánál
    /// semmilyen változtatás nem megy ki.
    pub fn lezar(&self, gomb: Gomb, tenyek: &MappaTenyek<'_>) -> Result<Vec<Valtozas>, OkHiba> {
        if gomb == Gomb::Megse {
            return Ok(Vec::new());
        }
        let datum_iras = self.datum_iras()?;
        let forras = PathBuf::from(&self.alap.utvonal);
        let cel = self
            .atnevezes_celja(&forras, tenyek)
            .map_err(OkHiba::Atnevezes)?;
        let mappa = cel.clone().unwrap_or_else(|| forras.clone());
        let nev = mappa
            .file_name()
            .ok_or(OkHiba::NincsMappanev)?
            .to_string_lossy()
            .into_owned();
        let atnevezes = cel.map(|cel| Valtozas::Atnevezes { forras, cel });
        let nevsor = Valtozas::NevSor {
            mappa: mappa.clone(),
            nev,
        };
        Ok(atnevezes
            .into_iter()
            .chain([nevsor])
            .chain(self.mezo_valtozasok(&mappa, datum_iras))
            .collect())
    }

    /// A kiírandó dátum; a külső `None` azt jelenti, hogy a dátumhoz semmi nem nyúl.
    fn datum_iras(&self) -> Result<Option<Option<Naptarnap>>, OkHiba> {
        match self.datum() {
            Datum::Hibas(_) => Err(OkHiba::HibasDatum),
            Datum::Automatikus => Ok(Some(None)),
            Datum::Valasztott(nap) => Ok((nap.ev() >= LEGKISEBB_IRHATO_EV).then_some(Some(nap))),
        }
    }

    /// A helyszín (csak ha változott), a leírás, a dátum és a zene változtatása.
    fn mezo_valtozasok(
        &self,
        mappa: &Path,
        datum_iras: Option<Option<Naptarnap>>,
    ) -> impl Iterator<Item = Valtozas> {
        let helyszin = (self.helyszin != self.alap.helyszin).then(|| Valtozas::Helyszin {
            mappa: mappa.to_owned(),
            helyszin: nem_ures(szelek_nelkul(&self.helyszin)),
        });
        let leiras = Valtozas::Leiras {
            mappa: mappa.to_owned(),
            leiras: nem_ures(szelek_nelkul(&self.leiras)),
        };
        let datum = datum_iras.map(|datum| Valtozas::Datum {
            mappa: mappa.to_owned(),
            datum,
        });
        let zene = Valtozas::Zene {
            mappa: mappa.to_owned(),
            bekapcsolva: self.zene_be,
            fajl: nem_ures(&helyi_utvonal(&self.zene_fajl, self.utszabaly)),
        };
        [helyszin, Some(leiras), datum, Some(zene)]
            .into_iter()
            .flatten()
    }

    /// Az átnevezés ellenőrzése a PicasaPy sorrendjében; `None`, ha nincs mit átnevezni
    /// (a Név mező érintetlen, vagy a tisztított név a mai).
    fn atnevezes_celja(
        &self,
        forras: &Path,
        tenyek: &MappaTenyek<'_>,
    ) -> Result<Option<PathBuf>, AtnevezesHiba> {
        if self.nev == kezdo_nev(&self.alap.utvonal) {
            return Ok(None);
        }
        if tenyek.kep_szerkesztes_alatt {
            return Err(AtnevezesHiba::SzerkesztesAlatt);
        }
        if !tenyek.letezik {
            return Err(AtnevezesHiba::NemTalalhato(forras.components().collect()));
        }
        if tenyek.rendszermappa {
            return Err(AtnevezesHiba::Rendszermappa);
        }
        let nev = nevtisztitas(&self.nev);
        if nev.is_empty() {
            return Err(AtnevezesHiba::UresNev);
        }
        if forras.file_name().is_some_and(|mai| mai == nev.as_str()) {
            return Ok(None);
        }
        if windows_eszkoznev(&nev) {
            return Err(AtnevezesHiba::FenntartottNev);
        }
        if (tenyek.nev_foglalt)(&nev) {
            return Err(AtnevezesHiba::FoglaltNev);
        }
        Ok(Some(forras.with_file_name(nev)))
    }
}

/// A Python `str.isspace` készlete: a Rust nem sorolja ide az U+001C..U+001F jeleket.
fn szokoz(jel: char) -> bool {
    jel.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&jel)
}

fn szelek_nelkul(szoveg: &str) -> &str {
    szoveg.trim_matches(szokoz)
}

fn nem_ures(szoveg: &str) -> Option<String> {
    (!szelek_nelkul(szoveg).is_empty()).then(|| szoveg.to_owned())
}

/// A meglévő mappa új nevének Picasa-féle tisztítása; üres eredmény tiltott név.
#[must_use]
pub fn nevtisztitas(nev: &str) -> String {
    let jelek: String = nev
        .chars()
        .filter(|&jel| !TILTOTT_JELEK.contains(jel) && (jel >= ' ' || szokoz(jel)))
        .map(|jel| if szokoz(jel) { ' ' } else { jel })
        .collect();
    let tiszta = jelek.trim_matches([' ', '.']);
    let toldas = TOLDOTT_NEVEK
        .iter()
        .any(|tiltott| tiszta.eq_ignore_ascii_case(tiltott));
    format!("{tiszta}{}", if toldas { "_" } else { "" })
}

/// A Windows eszköznevei, kiterjesztéssel együtt is: `COM1-9`, `LPT1-9`, valamint
/// a toldott négy név (puszta alakjuk addigra aláhúzást kapott, de a `con.txt` nem).
fn windows_eszkoznev(nev: &str) -> bool {
    let torzs = nev.split_once('.').map_or(nev, |(torzs, _)| torzs);
    let torzs = torzs.to_ascii_uppercase();
    let sorszamos = ["COM", "LPT"].iter().any(|elotag| {
        torzs
            .strip_prefix(elotag)
            .is_some_and(|szam| matches!(szam.as_bytes(), [b'1'..=b'9']))
    });
    sorszamos || TOLDOTT_NEVEK.iter().any(|n| torzs.eq_ignore_ascii_case(n))
}

/// A `Browse...` fájlszűrőjének hangformátumai a futó platformon.
#[must_use]
pub fn zene_kiterjesztesek() -> [&'static str; 2] {
    ["mp3", if cfg!(windows) { "wma" } else { "m4a" }]
}

#[cfg(test)]
#[path = "mappa_tulajdonsag_tesztek.rs"]
mod tesztek;
