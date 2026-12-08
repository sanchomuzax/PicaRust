//! A biztonsági mentés készlet-párbeszédének és visszaállító párbeszédének felület nélküli
//! modellje (#310). A modell lemezhez nem nyúl: a meglévő készleteket és a mezők tartalmát kapja,
//! és a mentés, a törlés, illetve a visszaállítás leírását adja vissza.
//!
//! Mérce: `docs/specs/biztonsagi-mentes.md`; ahol a spec hallgat, a futó PicasaPy
//! (`backup_controller*.py`, `backup/`, `BackupHost.qml`), a `tests/mentes_keszlet_meres.py`
//! mérővel mérve.
//!
//! # Ahol a spec dönt a PicasaPy ellen
//!
//! - A törlés kérdése magyarul a spec 10.2 `il_NewBkDialog_delete` szövege, a név körül »%s«
//!   idézőjellel (a modellben a helyőrző `%1`); a PicasaPy egyenes idézőjelet ad. Az angol
//!   alakot a spec nem adja meg, az a PicasaPy szövege.
//! - A törlés megerősítésének címe a spec 10.2 `il_NewBkDialogTitle` szövege („Mentési
//!   készlet”); a PicasaPy a „Készlet törlése” gombfeliratot adja címnek.
//! - Sikertelen átnevezéskor a spec 10.2 `il_NewBkDlgRenameError` szövege áll; a PicasaPy
//!   általános „nem sikerült módosítani” mondatot ad. Változatlan névnél a spec hallgat.
//! - CD/DVD típusú készletnek nincs `diskroot` mezője (spec 2. és 6.: a mező jelenléte hordozza
//!   a lemez-lemez típust); a PicasaPy a lemezkép alaphelyét célként is tárolja.
//! - A `type` mező a spec 2.1 három értéke (`bkallfiles`, `bkonlypics`, `bkonlyexif`); a
//!   PicasaPy a saját kulcsait tárolja (`minden`, `kepek`, `fenykepezogep`).
//!
//! A 10.2 `il_NewBkDialog::EditTitle` és `::EditOKButton` szövegét a PicasaPy betűre azonosan
//! adja. A tábla többi sora (feltöltés, online eltávolítás) a hatókörön kívüli webes ágé, a
//! modellben nincs.
//!
//! Névcsapda: a párbeszéd `type` rádiója (CD/DVD vagy lemez-lemez, [`Mentestipus`]) nem a
//! `backups.xml` `type` mezője; az utóbbit a fájlszűrő ([`TartalomMod`]) adja.
//!
//! # Ahol a spec hallgat vagy hézagos
//!
//! - A spec 4. a célmappa fordított nevét adja ([`alap_celmappa_neve`]), azt nem, hogy mikor
//!   kerül a mezőbe. A lemez-lemez típus mezője ezért a PicasaPy szerint üresen indul.
//! - A spec 9.1 alapneve az üres listára magától létrejövő készleté ([`megnyitas`]); az új
//!   készlet űrlapja üres névvel nyílik.
//! - A spec 10.2 az `il_NewBkDialogTitle` szövegét a készlet-párbeszéd címének nevezi; a
//!   `paritas-folyamat-7298.md` 5.1 szerint az a törlés megerősítésének címe, az új készlet
//!   ablakáé pedig „Új mentési készlet”. A modell az utóbbi olvasatot követi.
//! - A saját név kis- és nagybetűs átírása a PicasaPy szerint engedett (az eredeti tiltja,
//!   `paritas-folyamat-7298.md`), és a lista sorrendje is a PicasaPy bájtonkénti rendje.
//! - A `backups.xml` `filter` mezőjét a spec 2. csak megnevezi („a készlet szűrője”, mindig
//!   kikerül), az ÉRTÉKÉT NEM írja le. A modell a párbeszéd fájlszűrőjéből a PicasaPy
//!   szűrőkulcsát adja ([`KeszletTerv::filter`]); az eredeti alakja nincs mérve.

use std::path::{Component, Path, PathBuf};

#[path = "mentes_keszlet_sav.rs"]
mod sav;
#[path = "mentes_keszlet_szovegek.rs"]
pub mod szovegek;
#[path = "mentes_keszlet_vissza.rs"]
mod vissza;

pub use sav::{Futtatas, Lemezfajta, MentesSav, TorlesMegerosites, Valasz};
pub use szovegek::{Nyelv, Szoveg};
pub use vissza::{
    visszaallitas_hiba_uzenet, visszaallitas_siker_uzenet, VisszaallitasKeres,
    VisszaallitoParbeszed,
};

/// A készlet fájlszűrője, a párbeszéd „Fájlok” választása (spec 2.1 és 15.8).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TartalomMod {
    MindenFajl,
    CsakKepek,
    CsakExif,
}

impl TartalomMod {
    /// A három mód a választólista sorrendjében.
    pub const MIND: [Self; 3] = [Self::MindenFajl, Self::CsakKepek, Self::CsakExif];

    /// A rekord `+0x0c` mezőjének értéke (spec 2.1).
    pub fn kod(self) -> u8 {
        match self {
            Self::MindenFajl => 0,
            Self::CsakKepek => 1,
            Self::CsakExif => 2,
        }
    }

    /// A `backups.xml` `type` mezőjének értéke (spec 2.1).
    pub fn type_ertek(self) -> &'static str {
        match self {
            Self::MindenFajl => "bkallfiles",
            Self::CsakKepek => "bkonlypics",
            Self::CsakExif => "bkonlyexif",
        }
    }

    /// A PicasaPy szűrőkulcsa.
    pub fn szuro_kulcs(self) -> &'static str {
        match self {
            Self::MindenFajl => "minden",
            Self::CsakKepek => "kepek",
            Self::CsakExif => "fenykepezogep",
        }
    }

    pub fn felirat(self) -> Szoveg {
        match self {
            Self::MindenFajl => szovegek::SZURO_MINDEN,
            Self::CsakKepek => szovegek::SZURO_KEPEK,
            Self::CsakExif => szovegek::SZURO_FENYKEPEZOGEP,
        }
    }

    pub fn type_ertekbol(ertek: &str) -> Option<Self> {
        Self::MIND.into_iter().find(|m| m.type_ertek() == ertek)
    }

    pub fn szuro_kulcsbol(kulcs: &str) -> Option<Self> {
        Self::MIND.into_iter().find(|m| m.szuro_kulcs() == kulcs)
    }
}

/// A párbeszéd `type` rádiója: hova megy a mentés.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mentestipus {
    CdDvd,
    Lemez,
}

impl Mentestipus {
    /// A PicasaPy típuskulcsa.
    pub fn kulcs(self) -> &'static str {
        match self {
            Self::CdDvd => "cddvd",
            Self::Lemez => "lemez",
        }
    }

    pub fn kulcsbol(kulcs: &str) -> Option<Self> {
        [Self::CdDvd, Self::Lemez]
            .into_iter()
            .find(|t| t.kulcs() == kulcs)
    }

    pub fn felirat(self) -> Szoveg {
        match self {
            Self::CdDvd => szovegek::TIPUS_CDDVD,
            Self::Lemez => szovegek::TIPUS_LEMEZ,
        }
    }
}

/// Egy meglévő mentési készlet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Keszlet {
    pub azonosito: i64,
    pub nev: String,
    pub cel: String,
    pub tartalom: TartalomMod,
    pub tipus: Mentestipus,
}

/// A fordított alapértelmezett célmappa-név a spec 4. alakjában (`il_BurnPanel::DefBkFolder`).
pub fn alap_celmappa_neve(nyelv: Nyelv) -> &'static str {
    match nyelv {
        Nyelv::Angol => "\\Picasa Backup\\",
        Nyelv::Magyar => "\\Picasa biztonsági másolat\\",
    }
}

/// Az alapértelmezett célmappa egy gyökér alatt, a futó rendszer elválasztójával.
pub fn alap_celmappa(gyoker: &str, nyelv: Nyelv) -> String {
    osszefuzve(gyoker, &[alap_celmappa_neve(nyelv).trim_matches('\\')])
}

/// A CD/DVD típusú készlet lemezképeinek helye a Képek mappában (`lemezkepAlapHely`).
pub fn lemezkep_alaphely(kepek: &str, nyelv: Nyelv) -> String {
    osszefuzve(
        kepek,
        &[
            szovegek::MENTES_MAPPA.nyelven(nyelv),
            szovegek::ISO_MAPPA.nyelven(nyelv),
        ],
    )
}

/// A `pathlib` szerinti összefűzés: az ismételt és a záró elválasztó, valamint a `.` tag kiesik.
fn osszefuzve(gyoker: &str, tagok: &[&str]) -> String {
    let mut ut: PathBuf = Path::new(gyoker)
        .components()
        .filter(|tag| *tag != Component::CurDir)
        .collect();
    ut.extend(tagok);
    ut.to_string_lossy().into_owned()
}

/// Az üres listára magától létrejövő készlet neve (spec 9.1, `il_BurnPanel::bksetname`).
pub fn alap_keszletnev(nyelv: Nyelv) -> &'static str {
    szovegek::ALAP_KESZLETNEV.nyelven(nyelv)
}

/// A mentés-panel nyitásakor kiválasztandó készlet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Megnyitas {
    /// Meglévő készlet az azonosítójával.
    Meglevo(i64),
    /// Nincs egy készlet sem: előbb ezt kell létrehozni.
    AlapKeszlet(KeszletTerv),
}

/// Az utoljára használt készlet (`LastBkSet`, név szerint, bájtra pontosan), eltűnt névnél a
/// lista eleje; üres listánál az alapkészlet.
pub fn megnyitas(keszletek: &[Keszlet], utolso_nev: &str, nyelv: Nyelv, kepek: &str) -> Megnyitas {
    let valasztott = keszletek
        .iter()
        .find(|k| k.nev == utolso_nev)
        .or_else(|| keszletek.iter().min_by(|a, b| a.nev.cmp(&b.nev)));
    match valasztott {
        Some(keszlet) => Megnyitas::Meglevo(keszlet.azonosito),
        None => Megnyitas::AlapKeszlet(KeszletTerv {
            azonosito: None,
            nev: alap_keszletnev(nyelv).to_owned(),
            cel: lemezkep_alaphely(kepek, nyelv),
            tartalom: TartalomMod::MindenFajl,
            tipus: Mentestipus::CdDvd,
        }),
    }
}

/// A QML motorjának `trim`-je szerint üres-e a szöveg (a gombok engedélyezése ezt nézi).
fn qml_szerint_ures(szoveg: &str) -> bool {
    szoveg.chars().all(|c| c.is_whitespace() || c == '\u{feff}')
}

/// A Python `strip`-je: a Unicode szóközökön túl a négy információ-elválasztót is levágja.
fn python_vagas(szoveg: &str) -> &str {
    szoveg.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
}

fn python_szerint_ures(szoveg: &str) -> bool {
    python_vagas(szoveg).is_empty()
}

/// A mentés elmaradásának oka.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MentesHiba {
    /// A gomb tiltott; szöveg nem jár hozzá.
    GombTiltott,
    NincsNev,
    NincsCel,
    NevFoglalt,
}

impl MentesHiba {
    /// Az űrlap hibasorának szövege.
    pub fn szoveg(self) -> Option<Szoveg> {
        match self {
            Self::GombTiltott => None,
            Self::NincsNev => Some(szovegek::HIBA_NINCS_NEV),
            Self::NincsCel => Some(szovegek::HIBA_NINCS_CEL),
            Self::NevFoglalt => Some(szovegek::HIBA_NEV_FOGLALT),
        }
    }
}

/// Sikertelen módosítás szövege: átnevezésnél a spec 10.2, egyébként a PicasaPy mondata.
pub fn modositas_hiba(regi_nev: &str, uj_nev: &str) -> Szoveg {
    if regi_nev == uj_nev {
        szovegek::HIBA_MODOSITAS
    } else {
        szovegek::HIBA_ATNEVEZES
    }
}

/// Egy elfogadott űrlap leírása: ezt kell a készletlistába írni.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeszletTerv {
    /// `None`: új készlet.
    pub azonosito: Option<i64>,
    pub nev: String,
    pub cel: String,
    pub tartalom: TartalomMod,
    pub tipus: Mentestipus,
}

impl KeszletTerv {
    /// A `backups.xml` `filter` mezője (spec 2.): a párbeszéd fájlszűrőjéből, mindig kikerül.
    /// Az értékét a spec nem írja le: ez a PicasaPy szűrőkulcsa, nem az eredeti mért alakja.
    pub fn filter(&self) -> &'static str {
        self.tartalom.szuro_kulcs()
    }

    /// A `backups.xml` `type` mezője.
    pub fn type_ertek(&self) -> &'static str {
        self.tartalom.type_ertek()
    }

    /// A `backups.xml` `diskroot` mezője: csak lemez-lemez típusnál, nem üres céllal.
    pub fn diskroot(&self) -> Option<&str> {
        (self.tipus == Mentestipus::Lemez && !self.cel.is_empty()).then_some(self.cel.as_str())
    }
}

/// Az „Új mentési készlet” és a „Mentési készlet szerkesztése” űrlap állapota.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeszletUrlap {
    /// A szerkesztett készlet azonosítója; `None`: új készlet.
    szerkesztett: Option<i64>,
    nev: String,
    cel: String,
    tartalom: TartalomMod,
    tipus: Mentestipus,
    alaphely: String,
}

impl KeszletUrlap {
    /// Üres név, CD/DVD típus, minden fájltípus.
    pub fn uj(nyelv: Nyelv, kepek: &str) -> Self {
        let alaphely = lemezkep_alaphely(kepek, nyelv);
        Self {
            szerkesztett: None,
            nev: String::new(),
            cel: alaphely.clone(),
            tartalom: TartalomMod::MindenFajl,
            tipus: Mentestipus::CdDvd,
            alaphely,
        }
    }

    pub fn szerkeszt(keszlet: &Keszlet, nyelv: Nyelv, kepek: &str) -> Self {
        Self {
            szerkesztett: Some(keszlet.azonosito),
            nev: keszlet.nev.clone(),
            cel: keszlet.cel.clone(),
            tartalom: keszlet.tartalom,
            tipus: keszlet.tipus,
            alaphely: lemezkep_alaphely(kepek, nyelv),
        }
    }

    pub fn with_nev(&self, nev: &str) -> Self {
        Self {
            nev: nev.to_owned(),
            ..self.clone()
        }
    }

    /// A célmező beírása; tiltott mezőnél nem változik semmi.
    pub fn with_cel(&self, cel: &str) -> Self {
        if !self.hely_valaszthato() {
            return self.clone();
        }
        Self {
            cel: cel.to_owned(),
            ..self.clone()
        }
    }

    pub fn with_tartalom(&self, tartalom: TartalomMod) -> Self {
        Self {
            tartalom,
            ..self.clone()
        }
    }

    /// A típus-rádió kattintása. Lemez-lemezre váltva a lemezkép alaphelye nem marad célnak.
    pub fn with_tipus(&self, tipus: Mentestipus) -> Self {
        if !self.tipus_modosithato() {
            return self.clone();
        }
        let torlendo = self.tipus == Mentestipus::CdDvd
            && tipus == Mentestipus::Lemez
            && azonos_ut(&self.cel, &self.alaphely);
        let cel = if torlendo {
            String::new()
        } else {
            self.cel.clone()
        };
        Self {
            tipus,
            cel,
            ..self.clone()
        }
    }

    pub fn nev(&self) -> &str {
        &self.nev
    }

    pub fn tipus(&self) -> Mentestipus {
        self.tipus
    }

    pub fn tartalom(&self) -> TartalomMod {
        self.tartalom
    }

    pub fn cim(&self) -> Szoveg {
        match self.szerkesztett {
            None => szovegek::URLAP_CIM_UJ,
            Some(_) => szovegek::URLAP_CIM_SZERKESZTES,
        }
    }

    pub fn gomb_felirat(&self) -> Szoveg {
        match self.szerkesztett {
            None => szovegek::URLAP_GOMB_UJ,
            Some(_) => szovegek::URLAP_GOMB_SZERKESZTES,
        }
    }

    /// Szerkesztéskor a típus-csoport tiltott.
    pub fn tipus_modosithato(&self) -> bool {
        self.szerkesztett.is_none()
    }

    /// A célmező és a „Kiválasztás...” gomb csak lemez-lemez típusnál él.
    pub fn hely_valaszthato(&self) -> bool {
        self.tipus == Mentestipus::Lemez
    }

    /// A célmezőben látható célmappa; CD/DVD típusnál mindig a lemezkép alaphelye.
    pub fn cel_mezo(&self) -> &str {
        match self.tipus {
            Mentestipus::CdDvd => &self.alaphely,
            Mentestipus::Lemez => &self.cel,
        }
    }

    /// Foglalt-e a név: egy másik készleté, csak az ASCII betűk méretétől eltekintve.
    pub fn nev_foglalt(&self, keszletek: &[Keszlet]) -> bool {
        keszletek
            .iter()
            .filter(|k| Some(k.azonosito) != self.szerkesztett)
            .any(|k| k.nev.eq_ignore_ascii_case(&self.nev))
    }

    /// A „Létrehozás”, illetve „Módosítás” gomb engedélye.
    pub fn mentheto(&self, keszletek: &[Keszlet]) -> bool {
        let hianyzo_hely = self.hely_valaszthato() && qml_szerint_ures(&self.cel);
        !self.nev.is_empty() && !hianyzo_hely && !self.nev_foglalt(keszletek)
    }

    /// A gomb megnyomása. Új készletnél a név széle lemarad, átnevezésnél nem.
    pub fn mentes(&self, keszletek: &[Keszlet]) -> Result<KeszletTerv, MentesHiba> {
        if !self.mentheto(keszletek) {
            return Err(MentesHiba::GombTiltott);
        }
        let nev = match self.szerkesztett {
            Some(_) => self.nev.clone(),
            None => self.uj_keszlet_neve(keszletek)?,
        };
        Ok(KeszletTerv {
            azonosito: self.szerkesztett,
            nev,
            cel: self.cel_mezo().to_owned(),
            tartalom: self.tartalom,
            tipus: self.tipus,
        })
    }

    /// A létrehozás saját ellenőrzései, amelyek a gomb engedélyén túl is elutasíthatnak.
    fn uj_keszlet_neve(&self, keszletek: &[Keszlet]) -> Result<String, MentesHiba> {
        let nev = python_vagas(&self.nev);
        if nev.is_empty() {
            return Err(MentesHiba::NincsNev);
        }
        if python_szerint_ures(self.cel_mezo()) {
            return Err(MentesHiba::NincsCel);
        }
        if keszletek.iter().any(|k| k.nev == nev) {
            return Err(MentesHiba::NevFoglalt);
        }
        Ok(nev.to_owned())
    }
}

#[cfg(test)]
#[path = "mentes_keszlet_meres_tesztek.rs"]
mod meres_tesztek;
#[cfg(test)]
#[path = "mentes_keszlet_tesztek.rs"]
mod tesztek;

/// Két út azonos-e; Windowson a `/` és a `\\` elválasztó egyenértékű (a rendszer mindkettőt elfogadja),
/// Unixon a `\\` közönséges fájlnévkarakter, ezért ott szó szerinti az összevetés.
fn azonos_ut(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.replace('\\', "/") == b.replace('\\', "/")
    } else {
        a == b
    }
}
