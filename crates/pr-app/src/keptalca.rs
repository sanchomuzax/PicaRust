//! A képtálca (`scratch`) Slint-től független adatmodellje, állapotátmenetei és
//! vezérlő-engedélyezése (#278).
//!
//! A tálca tartalma kizárólag memóriában él, újraindítás után üres
//! (`docs/specs/picasa-keptalca.md` 1. pont). A 2. mérföldkőben a modell nem ír
//! fájlba, `.picasa.ini`-be vagy adatbázisba: a műveletek csak az engedélyezést és
//! a kiadott parancsot adják vissza.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[path = "keptalca_felulet.rs"]
pub mod felulet;
#[path = "keptalca_parancsok.rs"]
mod parancsok;
#[path = "keptalca_regi.rs"]
mod regi;
#[path = "keptalca_szovegek.rs"]
mod szovegek;

pub use parancsok::{TalcaEngedelyezes, TalcaKontextus, TalcaMuvelet, TalcaParancs};
pub use szovegek::{
    ScratchVezerlo, ORFELTETEL_UZENET_ANGOL, ORFELTETEL_UZENET_MAGYAR,
    REGI_ELEMEK_URITES_IGEN_ANGOL, REGI_ELEMEK_URITES_IGEN_MAGYAR, REGI_ELEMEK_URITES_KERDES_ANGOL,
    REGI_ELEMEK_URITES_KERDES_MAGYAR, REGI_ELEMEK_URITES_NEM_ANGOL, REGI_ELEMEK_URITES_NEM_MAGYAR,
    SCRATCH_VEZERLOK, TELJES_URITES_IGEN_ANGOL, TELJES_URITES_IGEN_MAGYAR,
    TELJES_URITES_KERDES_ANGOL, TELJES_URITES_KERDES_MAGYAR,
};

/// A tálcán vagy a kijelölésben szereplő kép minimális leírója.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TalcaFoto {
    /// A kép egyedi útvonala a képtárban.
    pub ut: PathBuf,
    /// Igaz, ha a fájl videó (a forgatás tiltásához).
    pub video: bool,
}

impl TalcaFoto {
    /// Új kép- vagy videóleírót hoz létre.
    pub fn uj(ut: impl Into<PathBuf>, video: bool) -> Self {
        Self {
            ut: ut.into(),
            video,
        }
    }
}

/// A képtálca egy tárolt bejegyzése (memóriában él, újraindításkor elvész).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TalcaElem {
    /// A kép útvonala a képtárban.
    pub ut: PathBuf,
    /// Igaz, ha a fájl videó.
    pub video: bool,
    /// Kijelölés megtartása (`Hold`): a következő kijelölésváltás nem söpri el.
    pub megtartott: bool,
    /// Felhasznált állapot (kollázs Klipek fül): a kijelölésváltás megőrzi.
    pub felhasznalt: bool,
    /// A pillanatfelvételek száma a megtartás pillanatában (spec 13.); a kijelölés
    /// tükrénél nincs.
    megtartva_ota: Option<u32>,
}

impl TalcaElem {
    fn megtartast_kap(&mut self, pillanatfelvetel: u32) {
        self.megtartott = true;
        self.megtartva_ota.get_or_insert(pillanatfelvetel);
    }
}

/// A tálca tartalma, a PicasaPy `TrayState.items` megfelelője.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct TalcaTartalom {
    /// A képtárban meglévő képek elemei beszúrási sorrendben (`trayItems`).
    elemek: Vec<TalcaElem>,
    /// A képtárból törölt képek szellemelemei: nem látszanak, de a darabszámban és a
    /// `Hold`, illetve a felhasználtság szabályaiban tovább élnek.
    eltunt: Vec<TalcaElem>,
}

/// A képtálca memóriabeli állapota.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct KepTalca {
    tartalom: TalcaTartalom,
    /// A tálca saját kijelölése növekvő sorrendben. Törlés, `Clear` és zsugorodás után
    /// a látszó soron kívüli index is megmarad, mint a PicasaPy `_tray_selected`.
    nyers_talca_kijeloles: Vec<usize>,
    horgony: Option<usize>,
    megjegyzett_db: usize,
    /// Az eddigi pillanatfelvételek száma (spec 13.).
    pillanatfelvetelek: u32,
    /// A függő 4.2 kérdés a régóta tartott elemekről.
    regi_kerdes: Option<regi::RegiKerdes>,
    /// A tartalom a függő ürítés-kérdés pillanatában (spec 4.1).
    urites_kerdes: Option<TalcaTartalom>,
}

impl KepTalca {
    /// Üres képtálcát hoz létre (induláskor mindig üres).
    pub fn uj() -> Self {
        Self::default()
    }

    /// A tálca látszó elemei beszúrási sorrendben.
    pub fn elemek(&self) -> &[TalcaElem] {
        &self.tartalom.elemek
    }

    /// A tálca képelemeinek száma (`heldCount`), a szellemelemekkel együtt.
    pub fn darab(&self) -> usize {
        self.tartalom.elemek.len() + self.tartalom.eltunt.len()
    }

    /// Igaz, ha a tálcán szellemelem sincs.
    pub fn ures(&self) -> bool {
        self.darab() == 0
    }

    /// A tálca minden képének útvonala beszúrási sorrendben.
    pub fn utak(&self) -> Vec<PathBuf> {
        self.utak_szurve(|_| true)
    }

    /// A tálcán rögzített (`Hold`) képek útvonalai.
    pub fn megtartott_utak(&self) -> Vec<PathBuf> {
        self.utak_szurve(|elem| elem.megtartott)
    }

    /// A tálcán felhasználtként jelölt képek útvonalai.
    pub fn felhasznalt_utak(&self) -> Vec<PathBuf> {
        self.utak_szurve(|elem| elem.felhasznalt)
    }

    /// A tálcán még fel nem használt képek útvonalai.
    pub fn fel_nem_hasznalt_utak(&self) -> Vec<PathBuf> {
        self.utak_szurve(|elem| !elem.felhasznalt)
    }

    fn utak_szurve(&self, feltetel: impl Fn(&TalcaElem) -> bool) -> Vec<PathBuf> {
        self.elemek()
            .iter()
            .filter(|elem| feltetel(elem))
            .map(|elem| elem.ut.clone())
            .collect()
    }

    /// A fel nem használt elemek száma (`trayUnusedCount`), a szellemelemekkel együtt.
    pub fn fel_nem_hasznalt_db(&self) -> usize {
        let tartalom = &self.tartalom;
        tartalom
            .elemek
            .iter()
            .chain(&tartalom.eltunt)
            .filter(|elem| !elem.felhasznalt)
            .count()
    }

    /// Igaz, ha a megadott kép szerepel a tálcán.
    pub fn tartalmazza(&self, ut: &Path) -> bool {
        self.elemek().iter().any(|elem| elem.ut == ut)
    }

    /// Igaz, ha a megadott kép megtartott (`Hold`) a tálcán.
    pub fn megtartott_e(&self, ut: &Path) -> bool {
        self.elemek()
            .iter()
            .any(|elem| elem.ut == ut && elem.megtartott)
    }

    /// A tálcán belül kijelölt látszó indexek növekvő sorrendben.
    pub fn talca_kijeloles(&self) -> &[usize] {
        let latszo = self.elemek().len();
        let vege = self.nyers_talca_kijeloles.partition_point(|&i| i < latszo);
        &self.nyers_talca_kijeloles[..vege]
    }

    /// A tálcán belüli Shift-kattintás horgonyindexe.
    pub fn talca_horgony(&self) -> Option<usize> {
        self.horgony
    }

    /// Igaz, ha a teljes ürítés megerősítésre vár (spec 4.1).
    pub fn urites_megerosites_fuggoben(&self) -> bool {
        self.urites_kerdes.is_some()
    }

    /// A rács kijelölésének változásakor frissíti a tálcát:
    /// a nem megtartott és nem felhasznált elemeket elsöpri, majd hozzáadja az újakat.
    /// A tálca saját nyers kijelölése és horgonya a PicasaPy `syncSelection`
    /// működéséhez hasonlóan index-alapú marad, nem rendeződik át útvonal szerint.
    pub fn kijeloles_valtozik(&mut self, kijelolt: &[TalcaFoto]) {
        let marad = |elem: &TalcaElem| elem.megtartott || elem.felhasznalt;
        self.tartalom.elemek.retain(marad);
        self.tartalom.eltunt.retain(marad);
        self.hozzaad_hianyzo_fotok(kijelolt, false);
        self.elavult_kerdesek_elvetese();
    }

    /// Megtartja (`Hold`) a megadott képeket a tálcán; a hiányzókat felveszi.
    pub fn megtart(&mut self, kijelolt: &[TalcaFoto]) {
        let kertek: HashSet<&Path> = kijelolt.iter().map(|foto| foto.ut.as_path()).collect();
        for elem in &mut self.tartalom.elemek {
            if kertek.contains(elem.ut.as_path()) {
                elem.megtartast_kap(self.pillanatfelvetelek);
            }
        }
        self.hozzaad_hianyzo_fotok(kijelolt, true);
        self.elavult_kerdesek_elvetese();
    }

    fn hozzaad_hianyzo_fotok(&mut self, kijelolt: &[TalcaFoto], megtartott: bool) {
        // A szellemelem útvonala nem számít: a visszakerülő kép új elem (38. sor).
        let mut meglevo: HashSet<PathBuf> = self.utak().into_iter().collect();
        for foto in kijelolt {
            if meglevo.insert(foto.ut.clone()) {
                self.tartalom.elemek.push(TalcaElem {
                    ut: foto.ut.clone(),
                    video: foto.video,
                    megtartott,
                    felhasznalt: false,
                    megtartva_ota: megtartott.then_some(self.pillanatfelvetelek),
                });
            }
        }
    }

    /// A tálcán jelenleg lévő minden elemet megtartottként jelöl.
    pub fn megtart_mindet(&mut self) {
        let tartalom = &mut self.tartalom;
        for elem in tartalom.elemek.iter_mut().chain(&mut tartalom.eltunt) {
            elem.megtartast_kap(self.pillanatfelvetelek);
        }
        self.elavult_kerdesek_elvetese();
    }

    /// A megadott képek felhasználtsági jelzőjét állítja meglévő elemeken.
    pub fn felhasznalt_beallit(&mut self, utak: &[PathBuf], felhasznalt: bool) {
        let jelolendo: HashSet<&Path> = utak.iter().map(PathBuf::as_path).collect();
        for elem in &mut self.tartalom.elemek {
            if jelolendo.contains(elem.ut.as_path()) {
                elem.felhasznalt = felhasznalt;
            }
        }
        self.elavult_kerdesek_elvetese();
    }

    /// Az átnevezett és elmozgatott képek a tálcán az új útvonalukon maradnak (#967).
    pub fn utakat_atir(&mut self, parok: &[(PathBuf, PathBuf)]) {
        if parok.is_empty() {
            return;
        }
        let uj: HashMap<&Path, &Path> = parok
            .iter()
            .map(|(regi, uj)| (regi.as_path(), uj.as_path()))
            .collect();
        let tartalom = &mut self.tartalom;
        for elem in tartalom.elemek.iter_mut().chain(&mut tartalom.eltunt) {
            if let Some(ut) = uj.get(elem.ut.as_path()) {
                elem.ut = ut.to_path_buf();
            }
        }
        self.elavult_kerdesek_elvetese();
    }

    /// Teljes ürítés (`Clear`): minden elemet, a megtartottakat és a szellemelemeket is
    /// törli. A tálca saját kijelöléséhez és horgonyához a PicasaPy `clearHeld`-hez
    /// hasonlóan nem nyúl, ezért az a később érkező elemeken újra látszhat.
    pub fn urites(&mut self) {
        self.tartalom = TalcaTartalom::default();
        self.megjegyzett_db = 0;
        self.urites_kerdes = None;
        self.regi_kerdes = None;
    }

    /// Kattintás a tálca egyik elemére (`Ctrl`/`Shift` módosítókkal).
    pub fn talca_kattintas(&mut self, index: usize, ctrl: bool, shift: bool) {
        let db = self.elemek().len();
        if index >= db {
            return;
        }
        if shift {
            if let Some(horgony) = self.horgony {
                let (eleje, vege) = if horgony <= index {
                    (horgony, index)
                } else {
                    (index, horgony)
                };
                self.nyers_kijeloles_beallit((eleje..=vege).collect(), Some(horgony));
                return;
            }
        }
        if ctrl {
            let mut uj = self.nyers_talca_kijeloles.clone();
            if let Some(pozicio) = uj.iter().position(|&i| i == index) {
                uj.remove(pozicio);
            } else {
                uj.push(index);
            }
            self.nyers_kijeloles_beallit(uj, Some(index));
            return;
        }
        self.nyers_kijeloles_beallit(vec![index], Some(index));
    }

    /// Eltávolítja a tálca saját kijelölését, vagy annak hiányában a rács kijelölését.
    ///
    /// A PicasaPy `TrayBar.qml` `trayHasSelection` kötése csak a tálca kijelölésének
    /// változásakor értékelődik újra. Ha a kijelölt indexek törlés, `Clear` vagy
    /// zsugorodás miatt a látszó soron kívülre kerültek, a menü még a tálca ágát
    /// választja, ott pedig nincs mit eltávolítani (mérés: 29. és 34. sor).
    pub fn kijeloles_eltavolitasa(&mut self, racs_kijeloles: &[TalcaFoto]) -> Vec<PathBuf> {
        if self.nyers_talca_kijeloles.is_empty() {
            let torlendo = racs_kijeloles.iter().map(|foto| foto.ut.clone()).collect();
            return self.eltavolit_halmazzal(&torlendo);
        }
        let torlendo: HashSet<PathBuf> = self.talca_kijelolt_utak().into_iter().collect();
        if torlendo.is_empty() {
            return Vec::new();
        }
        let eltavolitottak = self.eltavolit_halmazzal(&torlendo);
        self.nyers_talca_kijeloles.clear();
        self.horgony = None;
        eltavolitottak
    }

    /// A képtárból törölt kép kikerül a látszó elemek közül, szellemelemként viszont a
    /// tálcán marad: a darabszám, valamint a Törlés, az Albumhoz adás és a Feltöltés
    /// gomb számol vele. A spec erről nem szól, ezért ez a PicasaPy mért viselkedése
    /// (11., 21-30. és 35-38. sor). A tálca saját kijelölése és horgonya index szerinti
    /// marad, így a törölt elem helyére csúszó szomszédra mutat.
    pub fn kep_torlese(&mut self, ut: &Path) -> bool {
        let Some(hely) = self.elemek().iter().position(|elem| elem.ut == ut) else {
            return false;
        };
        let torolt = self.tartalom.elemek.remove(hely);
        self.tartalom.eltunt.push(torolt);
        self.elavult_kerdesek_elvetese();
        true
    }

    fn talca_kijelolt_utak(&self) -> Vec<PathBuf> {
        self.talca_kijeloles()
            .iter()
            .filter_map(|&index| self.elemek().get(index).map(|elem| elem.ut.clone()))
            .collect()
    }

    fn eltavolit_halmazzal(&mut self, torlendo: &HashSet<PathBuf>) -> Vec<PathBuf> {
        let mut eltavolitottak = Vec::new();
        self.tartalom.elemek.retain(|elem| {
            if torlendo.contains(&elem.ut) {
                eltavolitottak.push(elem.ut.clone());
                false
            } else {
                true
            }
        });
        self.elavult_kerdesek_elvetese();
        eltavolitottak
    }

    /// Elveti a függő ürítés-kérdéseket, ha a tálca tartalma a kérdés óta megváltozott:
    /// a válasz mindig arra a tartalomra szól, amelyre a kérdés vonatkozott.
    fn elavult_kerdesek_elvetese(&mut self) {
        if self.urites_kerdes.as_ref() != Some(&self.tartalom) {
            self.urites_kerdes = None;
        }
        if self
            .regi_kerdes
            .as_ref()
            .is_some_and(|kerdes| kerdes.tartalom != self.tartalom)
        {
            self.regi_kerdes = None;
        }
    }

    fn nyers_kijeloles_beallit(&mut self, kijelolt: Vec<usize>, horgony: Option<usize>) {
        let db = self.elemek().len();
        let mut tiszta: Vec<usize> = kijelolt.into_iter().filter(|&i| i < db).collect();
        tiszta.sort_unstable();
        tiszta.dedup();
        self.nyers_talca_kijeloles = tiszta;
        self.horgony = horgony.filter(|&i| i < db);
    }
}

#[cfg(test)]
#[path = "keptalca_celpont_tesztek.rs"]
mod celpont_tesztek;

#[cfg(test)]
#[path = "keptalca_lefedettseg_tesztek.rs"]
mod lefedettseg_tesztek;

#[cfg(test)]
#[path = "keptalca_regi_tesztek.rs"]
mod regi_tesztek;

#[cfg(test)]
#[path = "keptalca_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "keptalca_meres_tesztek.rs"]
mod meres_tesztek;
