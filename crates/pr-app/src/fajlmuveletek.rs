//! A képek mappába áthelyezésének és másolásának felület nélküli modellje (#302).
//!
//! A PicasaPy `FileOpsDialogs.qml` (`pasteConfirmDialog`, `moveConfirmDialog`,
//! `duplicateNamesDialog`, `fileOpsErrorDialog`, `batchSummaryDialog`), a
//! `fileops/batch.py`, `move.py`, `copy.py`, valamint a `FileOpsController`
//! viselkedését modellezi. A modell kizárólag memóriában dolgozik: lemezre
//! nem ír és lemezről nem olvas.
//!
//! A `UtSzabaly::Windows` fájlnév-ütközési, pótnév-szabadsági és
//! pillanatkép-foglaltsági szabályai a PicasaPy forráskódja alapján készültek
//! (`exists()`, `originals_names.py`, `batch.py`), mert Linuxon a Windows
//! viselkedése közvetlenül nem mérhető.

#[path = "fajlmuveletek_eredetik.rs"]
mod eredetik;
#[path = "fajlmuveletek_osszegzes.rs"]
mod osszegzes_modul;
#[path = "fajlmuveletek_purepath.rs"]
mod purepath;
#[path = "fajlmuveletek_url.rs"]
mod urlalak;
#[path = "fajlmuveletek_ut.rs"]
mod ut;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use eredetik::{eredeti_hely_szabad, EredetiHalmaz};
pub(crate) use eredetik::{nev_bontas, tizedes_szamjegy};
pub use eredetik::{EredetiMappaAllapot, EredetiMappaFajta, KiseroFajl};
pub use osszegzes_modul::{
    hiba_parbeszed, hibaok_szoveg, osszegzes, osszegzes_szamokbol, HibaParbeszed, KotegEredmeny,
    OsszegzoParbeszed,
};
pub(crate) use urlalak::{file_url_szoveg, url_helyi_utja};
pub(crate) use ut::ut_szulo_kulcs;
use ut::{fajlnev_kulcs, fajlnev_szoveg, helyi_celmappa, ut_szulo_szoveg};
pub use ut::{utkulcs, UtSzabaly};

/// A fájlművelet fajtája: másolás vagy áthelyezés.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MuveletFajta {
    /// Fájlok másolása (a forrás megmarad).
    Masolas,
    /// Fájlok áthelyezése (a forrás eltűnik).
    Athelyezes,
}

/// Honnan és milyen művelettel indul a folyamat (érvénytelen párosítás nem képezhető).
///
/// A „Move to Folder...” párbeszéd kizárólag áthelyezést indít, ezért másolással
/// kombinálva a típusrendszerben sem ábrázolható.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InditasMod {
    /// A „Move to Folder...” párbeszédből indított áthelyezés (`moveConfirmDialog`).
    MappabaAthelyezes,
    /// Vágólapos beillesztés (`pasteConfirmDialog`, `#7112`, `#7143`, `#7114`).
    VagolapBeillesztes {
        /// A vágólap művelete: másolás (`copy`) vagy áthelyezés (`cut`).
        muvelet: MuveletFajta,
        /// Igaz, ha a cél közönséges mappa (keresés/címke nézetben hamis).
        kozonseges_mappacel: bool,
    },
    /// Közvetlen kötegindítás megerősítő ablak nélkül (`startBatch`).
    Kozvetlen(MuveletFajta),
}

impl InditasMod {
    /// Az indítási módhoz tartozó fájlművelet-fajta.
    #[must_use]
    pub const fn muvelet(self) -> MuveletFajta {
        match self {
            Self::MappabaAthelyezes => MuveletFajta::Athelyezes,
            Self::VagolapBeillesztes { muvelet, .. } | Self::Kozvetlen(muvelet) => muvelet,
        }
    }
}

/// A megerősítő párbeszéd fajtája.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MegerositoFajta {
    /// A `Move to Folder...` elfogadása utáni `moveConfirmDialog`.
    MappaAthelyezes,
    /// A vágólapos beillesztés előtti `pasteConfirmDialog`.
    VagolapBeillesztes,
}

/// Az ütközés-feloldás választott házirendje (`duplicateNamesDialog`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UtkozesHazirend {
    /// Másodpéldányok átnevezése (`-1`, `-2`, ... utótaggal).
    Atnevezes,
    /// Másodpéldányok kihagyása (a már létező célfájlok kimaradnak).
    Kihagyas,
}

/// A fájlművelet-modell tiszta, lemezhozzáférés nélküli bemenete.
///
/// Fontos eltérés a PicasaPy `paths.normalize_path`-jától: a modell nem hív
/// `Path.resolve()`-ot és nem olvas fájlrendszert, csak lexikális `utkulcs`-ot
/// képez. Szimbolikus linket és munkakönyvtárhoz képesti relatív utat nem tud
/// feloldani, ezért a hívó felelőssége előre feloldott, abszolút útvonalakat
/// átadni (vagy szimbolikus linkekhez kitölteni a `mappa_azonositok` mezőt).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FajlmuveletBemenet {
    /// A kijelölt képek feloldott forrásútvonalai.
    pub kijelolt_utak: Vec<PathBuf>,
    /// A célmappa feloldott helyi útvonala vagy QML `file:` URL-je (`selectedFolder.toString()`).
    pub celmappa: PathBuf,
    /// A célmappában már meglévő fájlnevek.
    pub cel_meglevo_nevek: Vec<String>,
    /// A célmappa `Originals` és `.picasaoriginals` almappáiban lévő fájlnevek.
    pub cel_eredetik: EredetiMappaAllapot,
    /// Forrásmappánként a meglévő fájlnevek (áthelyezéskor a forrásban
    /// történő átmeneti átnevezés elkerüli ezeket a pótneveket; a kulcs feloldott mappaút).
    pub forras_meglevo_nevek: HashMap<PathBuf, Vec<String>>,
    /// Forrásmappánként az `Originals` és `.picasaoriginals` almappák állapota.
    pub forras_eredetik: HashMap<PathBuf, EredetiMappaAllapot>,
    /// Képenként a forráskép saját kísérőfájljai (megőrzött eredeti és pillanatképek).
    pub forras_kiserok: HashMap<PathBuf, Vec<KiseroFajl>>,
    /// Opcionális: az indexbeli mappaazonosítók feloldott útvonalanként
    /// (vágólapos azonosmappa-szűréshez, szimbolikus linkekhez is).
    pub mappa_azonositok: HashMap<PathBuf, i64>,
    /// A felosztás képei után, csak teljes sikerkor mozgó kísérők (#1000).
    pub felosztas_kiserok: Option<Vec<PathBuf>>,
    /// Az útvonal- és fájlnév-normalizálás platformszabálya (alapértelmezés szerint a futó rendszeré).
    pub ut_szabaly: UtSzabaly,
}

impl Default for FajlmuveletBemenet {
    fn default() -> Self {
        Self {
            kijelolt_utak: Vec::new(),
            celmappa: PathBuf::new(),
            cel_meglevo_nevek: Vec::new(),
            cel_eredetik: EredetiMappaAllapot::default(),
            forras_meglevo_nevek: HashMap::new(),
            forras_eredetik: HashMap::new(),
            forras_kiserok: HashMap::new(),
            mappa_azonositok: HashMap::new(),
            felosztas_kiserok: None,
            ut_szabaly: UtSzabaly::futo(),
        }
    }
}

impl FajlmuveletBemenet {
    /// Alap bemenet létrehozása a kijelölt utakból, a célmappából, valamint a cél- és
    /// forrásmappák meglévő fájlneveiből.
    #[must_use]
    pub fn uj(
        kijelolt_utak: Vec<PathBuf>,
        celmappa: impl Into<PathBuf>,
        cel_meglevo_nevek: Vec<String>,
        forras_meglevo_nevek: HashMap<PathBuf, Vec<String>>,
    ) -> Self {
        Self {
            kijelolt_utak,
            celmappa: celmappa.into(),
            cel_meglevo_nevek,
            forras_meglevo_nevek,
            ..Self::default()
        }
    }

    /// A célmappa eredeti- és pillanatkép-állapotának megadása.
    #[must_use]
    pub fn with_cel_eredetik(mut self, cel_eredetik: EredetiMappaAllapot) -> Self {
        self.cel_eredetik = cel_eredetik;
        self
    }

    /// Forrásmappánként az eredeti- és pillanatkép-állapot megadása.
    #[must_use]
    pub fn with_forras_eredetik(
        mut self,
        forras_eredetik: HashMap<PathBuf, EredetiMappaAllapot>,
    ) -> Self {
        self.forras_eredetik = forras_eredetik;
        self
    }

    /// Képenként a forráskép saját kísérőfájljainak megadása.
    #[must_use]
    pub fn with_forras_kiserok(
        mut self,
        forras_kiserok: HashMap<PathBuf, Vec<KiseroFajl>>,
    ) -> Self {
        self.forras_kiserok = forras_kiserok;
        self
    }

    /// Indexbeli mappaazonosítók megadása útvonalanként.
    #[must_use]
    pub fn with_mappa_azonositok(mut self, mappa_azonositok: HashMap<PathBuf, i64>) -> Self {
        self.mappa_azonositok = mappa_azonositok;
        self
    }

    /// A felosztás kísérői: a köteg hibánál megáll (#1000).
    #[must_use]
    pub fn with_felosztas_kiserok(mut self, kiserok: Vec<PathBuf>) -> Self {
        self.felosztas_kiserok = Some(kiserok);
        self
    }

    /// Útvonal- és fájlnév-normalizálási szabály felülírása (tesztekhez).
    #[must_use]
    pub fn with_ut_szabaly(mut self, ut_szabaly: UtSzabaly) -> Self {
        self.ut_szabaly = ut_szabaly;
        self
    }
}

/// A megerősítő párbeszéd adatai (`moveConfirmDialog` vagy `pasteConfirmDialog`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MegerositoParbeszed {
    pub fajta: MegerositoFajta,
    pub muvelet: MuveletFajta,
    pub erintett_utak: Vec<PathBuf>,
    pub celmappa: PathBuf,
    pub cim_angol: &'static str,
    pub cim_magyar: &'static str,
    pub uzenet_angol: String,
    pub uzenet_magyar: String,
    pub elfogado_angol: &'static str,
    pub elfogado_magyar: &'static str,
    pub elveto_angol: &'static str,
    pub elveto_magyar: &'static str,
}

/// A névütközési párbeszéd adatai (`duplicateNamesDialog`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UtkozesParbeszed {
    pub muvelet: MuveletFajta,
    pub celmappa: PathBuf,
    pub erintett_utak: Vec<PathBuf>,
    pub utkozo_nevek: Vec<String>,
    pub utkozo_utak: Vec<PathBuf>,
    pub cim_angol: &'static str,
    pub cim_magyar: &'static str,
    pub uzenet_angol: &'static str,
    pub uzenet_magyar: &'static str,
    pub atnevezes_gomb_angol: &'static str,
    pub atnevezes_gomb_magyar: &'static str,
    pub kihagyas_gomb_angol: &'static str,
    pub kihagyas_gomb_magyar: &'static str,
    pub megse_gomb_angol: &'static str,
    pub megse_gomb_magyar: &'static str,
}

/// Egy kijelölt fájlra végrehajtandó művelet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FajlTeendo {
    Masolas,
    Athelyezes,
    Kihagyas,
}

/// Egyetlen fájl tervezett művelete és célneve.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FajlTerv {
    pub forras: PathBuf,
    pub teendo: FajlTeendo,
    pub celnev: Option<String>,
    pub cel_ut: Option<PathBuf>,
}

/// A teljes köteg fájlonkénti végrehajtási terve.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VegrehajtasiTerv {
    pub muvelet: MuveletFajta,
    pub hazirend: UtkozesHazirend,
    pub celmappa: PathBuf,
    pub megall_hibanal: bool,
    pub felosztas_kiserok: Option<Vec<PathBuf>>,
    pub lepesek: Vec<FajlTerv>,
}

/// A párbeszéd-folyamat aktuális állapota.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParbeszedAllapot {
    Megerosites(MegerositoParbeszed),
    UtkozesValasztas(UtkozesParbeszed),
    VegrehajtasraKesz(VegrehajtasiTerv),
    Megszakitva,
}

/// A másolás/áthelyezés párbeszéd-folyamatát vezető állapotgép.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FajlmuveletFolyamat {
    muvelet: MuveletFajta,
    megall_hibanal: bool,
    bemenet: FajlmuveletBemenet,
    allapot: ParbeszedAllapot,
}

impl FajlmuveletFolyamat {
    /// A művelet indítása a megadott móddal és bemenettel.
    #[must_use]
    pub fn indit(inditas: InditasMod, mut bemenet: FajlmuveletBemenet) -> Self {
        let muvelet = inditas.muvelet();
        let megall_hibanal = matches!(inditas, InditasMod::VagolapBeillesztes { .. })
            || bemenet.felosztas_kiserok.is_some();
        if megall_hibanal {
            bemenet.kijelolt_utak = szurt_utak_inditashoz(inditas, &bemenet);
        }

        let cel_helyi = helyi_celmappa(&bemenet.celmappa, bemenet.ut_szabaly);
        if bemenet.kijelolt_utak.is_empty() || cel_helyi.as_os_str().is_empty() {
            return Self {
                muvelet,
                megall_hibanal,
                bemenet,
                allapot: ParbeszedAllapot::Megszakitva,
            };
        }

        let allapot = if let Some(megerosito) = megerosito_parbeszed_kesz(inditas, &bemenet) {
            ParbeszedAllapot::Megerosites(megerosito)
        } else if matches!(
            inditas,
            InditasMod::VagolapBeillesztes {
                kozonseges_mappacel: false,
                ..
            }
        ) {
            ParbeszedAllapot::VegrehajtasraKesz(tervez_muveletet(
                muvelet,
                UtkozesHazirend::Atnevezes,
                &bemenet,
                true,
            ))
        } else {
            utkozes_vagy_terv(muvelet, &bemenet, megall_hibanal)
        };

        Self {
            muvelet,
            megall_hibanal,
            bemenet,
            allapot,
        }
    }

    /// Az aktuális párbeszéd-állapot.
    #[must_use]
    pub fn allapot(&self) -> &ParbeszedAllapot {
        &self.allapot
    }

    /// Válasz a megerősítő párbeszédre (`true` = elfogadás, `false` = Mégse).
    pub fn megerosites_valasz(&mut self, elfogadva: bool) -> &ParbeszedAllapot {
        if !matches!(self.allapot, ParbeszedAllapot::Megerosites(_)) {
            return &self.allapot;
        }
        self.allapot = if elfogadva {
            utkozes_vagy_terv(self.muvelet, &self.bemenet, self.megall_hibanal)
        } else {
            ParbeszedAllapot::Megszakitva
        };
        &self.allapot
    }

    /// Válasz az ütközési párbeszédre (`None` = Mégse).
    pub fn utkozes_valasz(&mut self, valasz: Option<UtkozesHazirend>) -> &ParbeszedAllapot {
        if !matches!(self.allapot, ParbeszedAllapot::UtkozesValasztas(_)) {
            return &self.allapot;
        }
        self.allapot = match valasz {
            Some(hazirend) => ParbeszedAllapot::VegrehajtasraKesz(tervez_muveletet(
                self.muvelet,
                hazirend,
                &self.bemenet,
                self.megall_hibanal,
            )),
            None => ParbeszedAllapot::Megszakitva,
        };
        &self.allapot
    }
}

fn utkozes_vagy_terv(
    muvelet: MuveletFajta,
    bemenet: &FajlmuveletBemenet,
    megall_hibanal: bool,
) -> ParbeszedAllapot {
    let utkozo_utak = utkozo_utak(bemenet);
    if utkozo_utak.is_empty() {
        return ParbeszedAllapot::VegrehajtasraKesz(tervez_muveletet(
            muvelet,
            UtkozesHazirend::Atnevezes,
            bemenet,
            megall_hibanal,
        ));
    }
    let utkozo_nevek = utkozo_utak
        .iter()
        .map(|u| fajlnev_szoveg(u, bemenet.ut_szabaly))
        .collect();
    let (cim_angol, cim_magyar) = muvelet_cim(muvelet);
    ParbeszedAllapot::UtkozesValasztas(UtkozesParbeszed {
        muvelet,
        celmappa: helyi_celmappa(&bemenet.celmappa, bemenet.ut_szabaly),
        erintett_utak: bemenet.kijelolt_utak.clone(),
        utkozo_nevek,
        utkozo_utak,
        cim_angol,
        cim_magyar,
        uzenet_angol: "This folder already contains files with the same name.\n\nWould you like to rename or skip these files?",
        uzenet_magyar: "Ez a mappa már tartalmaz azonos nevű fájlokat.\n\nÁtnevezi vagy átugorja ezeket?",
        atnevezes_gomb_angol: "Rename Duplicates",
        atnevezes_gomb_magyar: "Másodpéldányok átnevezése",
        kihagyas_gomb_angol: "Skip Duplicates",
        kihagyas_gomb_magyar: "Másodpéldányok kihagyása",
        megse_gomb_angol: "Cancel",
        megse_gomb_magyar: "Mégse",
    })
}

fn muvelet_cim(muvelet: MuveletFajta) -> (&'static str, &'static str) {
    match muvelet {
        MuveletFajta::Masolas => ("Confirm Copy", "Másolás jóváhagyása"),
        MuveletFajta::Athelyezes => ("Confirm Move", "Áthelyezés jóváhagyása"),
    }
}

fn szurt_utak_inditashoz(inditas: InditasMod, bemenet: &FajlmuveletBemenet) -> Vec<PathBuf> {
    if !matches!(inditas, InditasMod::VagolapBeillesztes { .. }) {
        return bemenet.kijelolt_utak.clone();
    }
    let cel_helyi = helyi_celmappa(&bemenet.celmappa, bemenet.ut_szabaly);
    if cel_helyi.as_os_str().is_empty() {
        return Vec::new();
    }
    let cel_kulcs = utkulcs(&cel_helyi, bemenet.ut_szabaly);
    let azonositok: HashMap<String, i64> = bemenet
        .mappa_azonositok
        .iter()
        .map(|(mappa, id)| (utkulcs(mappa, bemenet.ut_szabaly), *id))
        .collect();
    let cel_id = azonositok.get(&cel_kulcs).copied();
    bemenet
        .kijelolt_utak
        .iter()
        .filter(|ut| {
            let azonos_mappa = ut_szulo_szoveg(ut, bemenet.ut_szabaly).is_some_and(|szulo| {
                let forras_kulcs = utkulcs(Path::new(&szulo), bemenet.ut_szabaly);
                if let (Some(forras_id), Some(c_id)) =
                    (azonositok.get(&forras_kulcs).copied(), cel_id)
                {
                    forras_id == c_id
                } else {
                    forras_kulcs == cel_kulcs
                }
            });
            !azonos_mappa
        })
        .cloned()
        .collect()
}

fn megerosito_parbeszed_kesz(
    inditas: InditasMod,
    bemenet: &FajlmuveletBemenet,
) -> Option<MegerositoParbeszed> {
    let cel_helyi = helyi_celmappa(&bemenet.celmappa, bemenet.ut_szabaly);
    if bemenet.kijelolt_utak.is_empty() || cel_helyi.as_os_str().is_empty() {
        return None;
    }
    let fajta = match inditas {
        InditasMod::MappabaAthelyezes => MegerositoFajta::MappaAthelyezes,
        InditasMod::VagolapBeillesztes {
            kozonseges_mappacel: true,
            ..
        } => MegerositoFajta::VagolapBeillesztes,
        InditasMod::VagolapBeillesztes {
            kozonseges_mappacel: false,
            ..
        }
        | InditasMod::Kozvetlen(_) => return None,
    };
    let muvelet = inditas.muvelet();
    let (cim_angol, cim_magyar) = muvelet_cim(muvelet);
    // A moveFolderDialog a QML selectedFolder.toString()-et (`file:///...` URL-t)
    // adja át a moveConfirmDialog-nak, a pasteConfirmDialog viszont a kapott célt.
    let cel = match fajta {
        MegerositoFajta::MappaAthelyezes => file_url_szoveg(&bemenet.celmappa, bemenet.ut_szabaly),
        MegerositoFajta::VagolapBeillesztes => bemenet.celmappa.to_string_lossy().into_owned(),
    };
    let (uzenet_angol, uzenet_magyar, elfogado_angol, elfogado_magyar) = match muvelet {
        MuveletFajta::Masolas => (
            format!("Are you sure you want to copy the file(s) to\n{cel} ?"),
            format!("Biztosan ide szeretné másolni a fájl(oka)t:\n{cel}?"),
            "Copy Files",
            "Fájlok másolása",
        ),
        MuveletFajta::Athelyezes => (
            format!("Are you sure you want to move the file(s) to\n{cel} ?"),
            format!("Biztosan áthelyezi a fájl(oka)t ide:\n{cel}?"),
            "Move Files",
            "Fájlok áthelyezése",
        ),
    };
    Some(MegerositoParbeszed {
        fajta,
        muvelet,
        erintett_utak: bemenet.kijelolt_utak.clone(),
        celmappa: cel_helyi,
        cim_angol,
        cim_magyar,
        uzenet_angol,
        uzenet_magyar,
        elfogado_angol,
        elfogado_magyar,
        elveto_angol: "Cancel",
        elveto_magyar: "Mégse",
    })
}

/// Megadja, kell-e megerősítő párbeszéd a művelethez.
#[must_use]
pub fn kell_megerosites(
    inditas: InditasMod,
    bemenet: &FajlmuveletBemenet,
) -> Option<MegerositoParbeszed> {
    let mut szurt = bemenet.clone();
    szurt.kijelolt_utak = szurt_utak_inditashoz(inditas, bemenet);
    megerosito_parbeszed_kesz(inditas, &szurt)
}

fn forras_foglalt_halmazok(bemenet: &FajlmuveletBemenet) -> HashMap<String, HashSet<String>> {
    let mut halmazok: HashMap<String, HashSet<String>> = HashMap::new();
    for (mappa, nevek) in &bemenet.forras_meglevo_nevek {
        halmazok
            .entry(utkulcs(mappa, bemenet.ut_szabaly))
            .or_default()
            .extend(
                nevek
                    .iter()
                    .map(|nev| fajlnev_kulcs(nev, bemenet.ut_szabaly)),
            );
    }
    for ut in &bemenet.kijelolt_utak {
        if let Some(szulo) = ut_szulo_szoveg(ut, bemenet.ut_szabaly) {
            let nev = fajlnev_szoveg(ut, bemenet.ut_szabaly);
            halmazok
                .entry(utkulcs(Path::new(&szulo), bemenet.ut_szabaly))
                .or_default()
                .insert(fajlnev_kulcs(&nev, bemenet.ut_szabaly));
        }
    }
    halmazok
}

fn forras_eredeti_halmazok(bemenet: &FajlmuveletBemenet) -> HashMap<String, EredetiHalmaz> {
    bemenet
        .forras_eredetik
        .iter()
        .map(|(mappa, allapot)| {
            (
                utkulcs(mappa, bemenet.ut_szabaly),
                EredetiHalmaz::from_allapot(allapot, bemenet.ut_szabaly),
            )
        })
        .collect()
}

fn kep_kiserok<'a>(bemenet: &'a FajlmuveletBemenet, forras: &Path) -> &'a [KiseroFajl] {
    if let Some(lista) = bemenet.forras_kiserok.get(forras) {
        return lista;
    }
    let cel_kulcs = utkulcs(forras, bemenet.ut_szabaly);
    bemenet
        .forras_kiserok
        .iter()
        .find(|(ut, _)| utkulcs(ut, bemenet.ut_szabaly) == cel_kulcs)
        .map_or(&[], |(_, lista)| lista.as_slice())
}

/// A célmappa meglévő neveivel ütköző forrásfájlok nevei (bemeneti sorrendben).
#[must_use]
pub fn utkozo_nevek(bemenet: &FajlmuveletBemenet) -> Vec<String> {
    utkozo_utak(bemenet)
        .iter()
        .map(|ut| fajlnev_szoveg(ut, bemenet.ut_szabaly))
        .collect()
}

/// A célmappa meglévő neveivel ütköző forrásútvonalak (bemeneti sorrendben).
#[must_use]
pub fn utkozo_utak(bemenet: &FajlmuveletBemenet) -> Vec<PathBuf> {
    let cel_nevek: HashSet<String> = bemenet
        .cel_meglevo_nevek
        .iter()
        .map(|n| fajlnev_kulcs(n, bemenet.ut_szabaly))
        .collect();
    let cel_eredetik = EredetiHalmaz::from_allapot(&bemenet.cel_eredetik, bemenet.ut_szabaly);
    bemenet
        .kijelolt_utak
        .iter()
        .filter(|ut| {
            let nev = fajlnev_szoveg(ut, bemenet.ut_szabaly);
            let kulcs = fajlnev_kulcs(&nev, bemenet.ut_szabaly);
            let kiseros = !kep_kiserok(bemenet, ut).is_empty();
            cel_nevek.contains(&kulcs)
                || !eredeti_hely_szabad(&nev, &cel_nevek, &cel_eredetik, kiseros)
        })
        .cloned()
        .collect()
}

fn kovetkezo_szabad_nev(
    fajlnev: &str,
    kezdoszam: usize,
    mut szabad_e: impl FnMut(&str) -> bool,
) -> String {
    let (torzs, kit) = nev_bontas(fajlnev);
    let mut szamlalo = kezdoszam;
    loop {
        let jelolt = if szamlalo == 0 {
            fajlnev.to_owned()
        } else {
            format!("{torzs}-{szamlalo}{kit}")
        };
        if szabad_e(&jelolt) {
            return jelolt;
        }
        szamlalo += 1;
    }
}

/// Fájlonkénti végrehajtási terv összeállítása a választott házirenddel.
#[must_use]
pub fn tervez_muveletet(
    muvelet: MuveletFajta,
    hazirend: UtkozesHazirend,
    bemenet: &FajlmuveletBemenet,
    megall_hibanal: bool,
) -> VegrehajtasiTerv {
    let szabaly = bemenet.ut_szabaly;
    let celmappa = helyi_celmappa(&bemenet.celmappa, szabaly);
    let mut cel_nevek: HashSet<String> = bemenet
        .cel_meglevo_nevek
        .iter()
        .map(|n| fajlnev_kulcs(n, szabaly))
        .collect();
    let mut cel_eredetik = EredetiHalmaz::from_allapot(&bemenet.cel_eredetik, szabaly);
    let mut forras_nevek = forras_foglalt_halmazok(bemenet);
    let mut forras_eredetik = forras_eredeti_halmazok(bemenet);
    let mut lepesek = Vec::with_capacity(bemenet.kijelolt_utak.len());

    for forras in &bemenet.kijelolt_utak {
        let nev = fajlnev_szoveg(forras, szabaly);
        let nev_kulcs = fajlnev_kulcs(&nev, szabaly);
        let kiserok = kep_kiserok(bemenet, forras);
        let kiseros = !kiserok.is_empty();
        let utkozik = cel_nevek.contains(&nev_kulcs)
            || !eredeti_hely_szabad(&nev, &cel_nevek, &cel_eredetik, kiseros);
        if hazirend == UtkozesHazirend::Kihagyas && utkozik {
            lepesek.push(FajlTerv {
                forras: forras.clone(),
                teendo: FajlTeendo::Kihagyas,
                celnev: None,
                cel_ut: None,
            });
            continue;
        }

        let (teendo, celnev) = match muvelet {
            MuveletFajta::Masolas => {
                let celnev = kovetkezo_szabad_nev(&nev, 0, |jelolt| {
                    let j_kulcs = fajlnev_kulcs(jelolt, szabaly);
                    !cel_nevek.contains(&j_kulcs)
                        && eredeti_hely_szabad(jelolt, &cel_nevek, &cel_eredetik, kiseros)
                });
                (FajlTeendo::Masolas, celnev)
            }
            MuveletFajta::Athelyezes => {
                let szulo_kulcs =
                    ut_szulo_szoveg(forras, szabaly).map(|sz| utkulcs(Path::new(&sz), szabaly));
                let uj_nev = if utkozik {
                    let f_nevek = szulo_kulcs.as_ref().and_then(|k| forras_nevek.get(k));
                    let f_eredetik = szulo_kulcs.as_ref().and_then(|k| forras_eredetik.get(k));
                    let ures_nevek = HashSet::new();
                    kovetkezo_szabad_nev(&nev, 1, |jelolt| {
                        let j_kulcs = fajlnev_kulcs(jelolt, szabaly);
                        let szabad_cel = !cel_nevek.contains(&j_kulcs)
                            && eredeti_hely_szabad(jelolt, &cel_nevek, &cel_eredetik, kiseros);
                        let szabad_forras = f_nevek.is_none_or(|h| !h.contains(&j_kulcs))
                            && f_eredetik.is_none_or(|e| {
                                eredeti_hely_szabad(
                                    jelolt,
                                    f_nevek.unwrap_or(&ures_nevek),
                                    e,
                                    kiseros,
                                )
                            });
                        szabad_cel && szabad_forras
                    })
                } else {
                    nev.clone()
                };
                if let Some(kulcs) = szulo_kulcs {
                    if let Some(halmaz) = forras_nevek.get_mut(&kulcs) {
                        halmaz.remove(&nev_kulcs);
                    }
                    if let Some(ered) = forras_eredetik.get_mut(&kulcs) {
                        ered.eltavolit_kiserok(&nev, kiserok);
                    }
                }
                (FajlTeendo::Athelyezes, uj_nev)
            }
        };

        cel_nevek.insert(fajlnev_kulcs(&celnev, szabaly));
        cel_eredetik.hozzaad_kiserok(&celnev, kiserok);
        let cel_ut = celmappa.join(&celnev);
        lepesek.push(FajlTerv {
            forras: forras.clone(),
            teendo,
            celnev: Some(celnev),
            cel_ut: Some(cel_ut),
        });
    }

    VegrehajtasiTerv {
        muvelet,
        hazirend,
        celmappa,
        megall_hibanal,
        felosztas_kiserok: bemenet.felosztas_kiserok.clone(),
        lepesek,
    }
}

#[cfg(test)]
#[path = "fajlmuveletek_tesztek.rs"]
mod tesztek;
#[cfg(test)]
#[path = "fajlmuveletek_tesztek_url.rs"]
mod url_tesztek;
#[cfg(test)]
#[path = "fajlmuveletek_tesztek_windows.rs"]
mod windows_tesztek;
