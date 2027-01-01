//! A rács adatmodellje: a Slint ListView csak a látható sorokat kéri el, és a hiányzó
//! bélyegképek ekkor kerülnek a sürgős munkasorba.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use slint::{
    Image, Model, ModelNotify, ModelRc, ModelTracker, Rgb8Pixel, SharedPixelBuffer, SharedString,
    VecModel,
};

use crate::belyegfelirat::{BelyegfeliratAllapot, KepFeliratAdat};
use crate::elrendezes::{self, SorTipus, Tartomany};
use crate::feladat::Sorban;
use crate::munkasok::Munka;
use crate::tipusok::{Foto, Mappa};
use crate::{Cella, Sor};
use pr_index::AllapotAdat;
use pr_scan::Valtozasok;
use pr_thumbs::belyegkep::Pixelek;

#[path = "atnevezes_kovetes.rs"]
mod atnevezes_kovetes;
#[path = "racs_borito.rs"]
mod racs_borito;
#[path = "racs_gyorsnezo.rs"]
mod racs_gyorsnezo;
#[path = "racs_kijeloles.rs"]
mod racs_kijeloles;
#[path = "racs_leiras.rs"]
mod racs_leiras;
#[path = "racs_szuro.rs"]
mod racs_szuro;

/// Ennyi bélyegkép marad a memóriában; a többi a lemezes gyorstárból jön újra.
const MEMORIABAN: usize = 600;

pub fn kep_slintbe(p: &Pixelek) -> Image {
    Image::from_rgb8(SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(
        &p.rgb, p.szel, p.mag,
    ))
}

/// A hibás kép helye: így nem kérjük újra meg újra.
fn hibas_kep() -> Image {
    kep_slintbe(&Pixelek {
        szel: 4,
        mag: 4,
        rgb: vec![160; 4 * 4 * 3],
    })
}

#[derive(Clone)]
pub struct MappaAdat {
    ut: std::path::PathBuf,
    pub nev: String,
    pub tartomany: Tartomany,
    teljes_db: usize,
}

pub struct Allapot {
    pub fotok: Vec<Foto>,
    pub mappak: Vec<MappaAdat>,
    pub sorok: Vec<SorTipus>,
    pub oszlop: usize,
    cella_meret: u16,
    /// A legutóbb mentett bélyegméret; None, amíg az induló beállítás meg nem érkezik.
    pub(crate) mentett_cella_meret: Option<u16>,
    pub nezett: Option<usize>,
    /// A fájlkezelőtől kapott gyorsnéző-lista, a PicasaPy bemeneti sorrendjében.
    gyorsnezo_sorrend: Option<Vec<PathBuf>>,
    kepek: HashMap<usize, Image>,
    kep_sorrend: VecDeque<usize>,
    kert: HashSet<usize>,
    kijelolt: BTreeSet<usize>,
    /// A kijelölés sorrendje (`selection.js`); a `kijelolt` halmaz a tagságra való.
    kijelolt_sorrend: Vec<usize>,
    csillagos_kepek: HashSet<PathBuf>,
    szerkesztett_kepek: HashSet<PathBuf>,
    felirat_adatok: HashMap<OsString, AllapotAdat>,
    pub(crate) felirat_adatok_valtozata: u64,
    felirat: BelyegfeliratAllapot,
    munkak: Arc<Sorban<Munka>>,
    szures: racs_szuro::Szures,
    /// A képlista és a szűrés változásszámlálója; az állapotsor ebből látja, mikor számoljon.
    valtozat: u64,
    /// A néző legutóbbi nagy képbetöltésének sorszáma.
    pub(crate) nagy_kep: crate::nagy_kep_sorszam::NagyKepSorszam,
    /// Sorban álló szerkesztési mentések, amelyeket újranyitáskor előbb kell figyelembe venni.
    fuggoben_szerkesztesek: HashMap<PathBuf, (u64, String, Option<String>)>,
    szerkesztes_mentes_sorszam: u64,
    atnevezesek: atnevezes_kovetes::Atnevezesek,
    /// A mappafejlécek dátumsora, mappaútvonal szerint.
    datumok: HashMap<PathBuf, String>,
    /// A mappafejlécek `[Picasa]/description` leírása, mappaútvonal szerint.
    leirasok: HashMap<PathBuf, String>,
    /// A leírásmező újrakötését jelző változáslépcső (sikertelen mentés visszaállításához is).
    leiras_valtozat: i32,
    /// Szöveges keresés aktív: kompakt 24 px-es `SearchGroupHeader` fejléc.
    pub(crate) szoveges_kereses: bool,
}

impl Allapot {
    pub fn uj(oszlop: usize, munkak: Arc<Sorban<Munka>>) -> Self {
        Self {
            fotok: Vec::new(),
            mappak: Vec::new(),
            sorok: Vec::new(),
            oszlop,
            cella_meret: 144,
            mentett_cella_meret: None,
            nezett: None,
            gyorsnezo_sorrend: None,
            kepek: HashMap::new(),
            kep_sorrend: VecDeque::new(),
            kert: HashSet::new(),
            kijelolt: BTreeSet::new(),
            kijelolt_sorrend: Vec::new(),
            csillagos_kepek: HashSet::new(),
            szerkesztett_kepek: HashSet::new(),
            felirat_adatok: HashMap::new(),
            felirat_adatok_valtozata: 0,
            felirat: BelyegfeliratAllapot::betolt(None),
            munkak,
            szures: racs_szuro::Szures::default(),
            valtozat: 0,
            nagy_kep: Default::default(),
            fuggoben_szerkesztesek: HashMap::new(),
            szerkesztes_mentes_sorszam: 0,
            atnevezesek: Default::default(),
            datumok: HashMap::new(),
            leirasok: HashMap::new(),
            leiras_valtozat: 0,
            szoveges_kereses: false,
        }
    }

    /// Üres könyvtárra áll vissza; a bélyegméret és a feliratmód marad (#932).
    pub(crate) fn konyvtar_uritese(&mut self) {
        let felirat = std::mem::replace(&mut self.felirat, BelyegfeliratAllapot::betolt(None));
        *self = Self {
            felirat,
            cella_meret: self.cella_meret,
            mentett_cella_meret: self.mentett_cella_meret,
            valtozat: self.valtozat + 1,
            ..Self::uj(self.oszlop, Arc::clone(&self.munkak))
        };
    }

    /// Új fejlécdátumok; visszaadja azokat a fejlécsorokat, amelyek felirata változott.
    pub(crate) fn datumok_beallit(&mut self, datumok: HashMap<PathBuf, String>) -> Vec<usize> {
        let valtozott = self
            .sorok
            .iter()
            .enumerate()
            .filter_map(|(sor, tipus)| {
                let SorTipus::Fejlec { mappa } = tipus else {
                    return None;
                };
                let ut = &self.mappak.get(*mappa)?.ut;
                (self.datumok.get(ut) != datumok.get(ut)).then_some(sor)
            })
            .collect();
        self.datumok = datumok;
        valtozott
    }

    /// A rács teljes magassága: a görgetés határa és a görgetősáv hüvelykje.
    pub(crate) fn teljes_magassag(&self) -> f32 {
        elrendezes::sor_teteje_fejleccel(
            &self.sorok,
            self.sorok.len(),
            self.sor_magassag(),
            self.fejlec_magassag(),
        )
    }

    pub(crate) fn valtozat(&self) -> u64 {
        self.valtozat
    }

    /// Vár-e még kért bélyegkép.
    pub(crate) fn belyegkepre_var(&self) -> bool {
        !self.kert.is_empty()
    }

    pub fn cella_meret(&self) -> u16 {
        self.cella_meret
    }

    pub fn sor_magassag(&self) -> f32 {
        self.sor_magassag_merettel(f32::from(self.cella_meret))
    }

    pub fn sor_magassag_merettel(&self, meret: f32) -> f32 {
        elrendezes::sor_magassag(meret) + f32::from(self.felirat.sav_magassag())
    }

    pub fn felirat_mod_beallit(&mut self, mod_ertek: &str) -> bool {
        self.felirat.valaszt(mod_ertek)
    }

    /// A kép felirata (beágyazott, hiányában ini); felirat nélkül üres szöveg.
    pub(crate) fn felirat_utja(&self, ut: &std::path::Path) -> String {
        self.felirat_adatok
            .get(ut.as_os_str())
            .and_then(|adat| adat.felirat.clone())
            .unwrap_or_default()
    }

    pub(crate) fn felirat_adatok(&self) -> &HashMap<OsString, AllapotAdat> {
        &self.felirat_adatok
    }

    pub(crate) fn belyegkep_cache(&self, id: usize) -> Option<Image> {
        self.kepek.get(&id).cloned()
    }

    /// Új képfelirat-adatok; visszaadja azokat a képsorokat, amelyek cellafelirata változott.
    pub(crate) fn felirat_adatok_beallit(
        &mut self,
        adatok: HashMap<OsString, AllapotAdat>,
    ) -> Vec<usize> {
        let valtozott = if matches!(self.felirat.mod_ertek(), "caption" | "tags" | "resolution") {
            self.sorok
                .iter()
                .enumerate()
                .filter_map(|(sor, tipus)| {
                    let SorTipus::Kepek { elso, db } = tipus else {
                        return None;
                    };
                    let erintett = (*elso..*elso + *db)
                        .filter_map(|hely| self.foto_a_helyen(hely))
                        .any(|id| {
                            let kulcs = self.fotok[id].ut.as_os_str();
                            self.cella_felirat(id, self.felirat_adatok.get(kulcs))
                                != self.cella_felirat(id, adatok.get(kulcs))
                        });
                    erintett.then_some(sor)
                })
                .collect()
        } else {
            Vec::new()
        };
        self.felirat_adatok = adatok;
        self.felirat_adatok_valtozata += 1;
        valtozott
    }

    pub(crate) fn csillagok_beallit(&mut self, kepek: HashSet<PathBuf>) -> bool {
        if self.csillagos_kepek == kepek {
            return false;
        }
        self.csillagos_kepek = kepek;
        true
    }

    /// A méretváltás után újraszámolja a rács oszlopait, a felső tartalmat megőrizve.
    pub fn meret_valaszt(&mut self, meret: u16, oszlop: usize, felso: usize) -> usize {
        self.cella_meret = meret;
        self.atrendez(oszlop, felso)
    }

    fn tartomanyok(&self) -> Vec<Tartomany> {
        self.mappak.iter().map(|m| m.tartomany).collect()
    }

    /// Új mappa a lista végére (a meglévő sorok nem mozdulnak); visszaadja az új képeket.
    pub fn hozzaad(&mut self, mappa: Mappa, teljes_db: usize) -> (bool, Vec<(usize, Foto)>) {
        let elso = self.fotok.len();
        let folytatas = self
            .mappak
            .last()
            .is_some_and(|utolso| utolso.ut == mappa.ut);
        if folytatas {
            if let Some(utolso) = self.mappak.last_mut() {
                utolso.tartomany.db += mappa.fotok.len();
                // album-nézetből visszalépve a fejlécszám csak a betöltött darabé
                utolso.teljes_db = teljes_db;
            }
        } else {
            self.mappak.push(MappaAdat {
                ut: mappa.ut,
                nev: mappa.nev,
                tartomany: Tartomany {
                    elso,
                    db: mappa.fotok.len(),
                },
                teljes_db,
            });
        }
        self.fotok.extend(mappa.fotok.iter().cloned());
        self.valtozat += 1;
        self.elrendez();
        (!folytatas, (elso..).zip(mappa.fotok).collect())
    }

    /// A jelenlegi rács mappáit és képeit visszalépéshez elmenthető pillanatképként adja vissza.
    pub(crate) fn konyvtar_pillanatkep(&self) -> Vec<Mappa> {
        self.mappak
            .iter()
            .map(|m| {
                let vege = (m.tartomany.elso + m.tartomany.db).min(self.fotok.len());
                let elso = m.tartomany.elso.min(vege);
                Mappa {
                    ut: m.ut.clone(),
                    nev: m.nev.clone(),
                    fotok: self.fotok[elso..vege].to_vec(),
                }
            })
            .collect()
    }

    /// Teljes bejárás után a rácsot útvonal szerint egyezteti és újraszámolja.
    pub(crate) fn alkalmaz_valtozasok(
        &mut self,
        mappak: &[Mappa],
        valtozasok: &Valtozasok,
    ) -> Vec<Munka> {
        // A néző a PicasaPy viewerPhotoAnchor viselkedése szerint a fotót követi.
        let horgony = self.horgony_utja();
        let regi_hely = self.nezo_rejtett_hely();
        let regi_nezett = self.nezett;
        let regi_nezett_ut =
            regi_nezett.and_then(|id| self.fotok.get(id).map(|foto| foto.ut.clone()));
        let regi_fotok = std::mem::take(&mut self.fotok);
        let regi_kepek = std::mem::take(&mut self.kepek);
        let regi_sorrend = std::mem::take(&mut self.kep_sorrend);
        let regi_kert = std::mem::take(&mut self.kert);
        let mut uj_fotok = Vec::new();
        let mut uj_mappak = Vec::with_capacity(mappak.len());
        for mappa in mappak {
            let elso = uj_fotok.len();
            let db = mappa.fotok.len();
            uj_mappak.push(MappaAdat {
                ut: mappa.ut.clone(),
                nev: mappa.nev.clone(),
                tartomany: Tartomany { elso, db },
                teljes_db: db,
            });
            uj_fotok.extend(mappa.fotok.iter().cloned());
        }

        let uj_sorok: HashMap<PathBuf, usize> = uj_fotok
            .iter()
            .enumerate()
            .map(|(sor, foto)| (foto.ut.clone(), sor))
            .collect();
        let modosult: HashSet<PathBuf> = valtozasok.modosult_kepek.iter().cloned().collect();
        let mut uj_kepek = HashMap::new();
        for (regi_id, kep) in regi_kepek {
            let Some(regi_foto) = regi_fotok.get(regi_id) else {
                continue;
            };
            if modosult.contains(&regi_foto.ut) {
                continue;
            }
            let Some(&uj_id) = uj_sorok.get(&regi_foto.ut) else {
                continue;
            };
            if uj_fotok.get(uj_id) == Some(regi_foto) {
                uj_kepek.insert(uj_id, kep);
            }
        }

        let mut uj_kep_sorrend = VecDeque::new();
        for regi_id in regi_sorrend {
            let Some(regi_foto) = regi_fotok.get(regi_id) else {
                continue;
            };
            let Some(&uj_id) = uj_sorok.get(&regi_foto.ut) else {
                continue;
            };
            if uj_kepek.contains_key(&uj_id) && uj_fotok.get(uj_id) == Some(regi_foto) {
                uj_kep_sorrend.push_back(uj_id);
            }
        }

        let mut uj_kert = HashSet::new();
        for regi_id in regi_kert {
            let Some(regi_foto) = regi_fotok.get(regi_id) else {
                continue;
            };
            if modosult.contains(&regi_foto.ut) {
                continue;
            }
            let Some(&uj_id) = uj_sorok.get(&regi_foto.ut) else {
                continue;
            };
            if uj_fotok.get(uj_id) == Some(regi_foto) {
                uj_kert.insert(uj_id);
            }
        }

        self.fotok = uj_fotok;
        // az átnevezett kép ugyanaz a fotó (#718)
        let [nezett_ut, horgony] = self.atnevezeseket_kovet(&regi_fotok, [regi_nezett_ut, horgony]);
        let uj_nezett = nezett_ut.as_ref().and_then(|ut| uj_sorok.get(ut).copied());
        // a gyorsnézőben az eltűnt kép helyére a megadott sorrend szomszédja lép
        let utod = nezett_ut
            .filter(|_| uj_nezett.is_none())
            .and_then(|ut| self.gyorsnezo_utod(&ut, &uj_sorok));
        // ha egy megadott kép sem maradt, nem kért kép nem léphet a helyére (#932)
        let marad = regi_nezett.filter(|_| !self.gyorsnezo_kifogyott(&uj_sorok));
        self.nezett = uj_nezett.or(utod).or(marad);
        self.valtozat += 1;
        self.mappak = uj_mappak;
        self.kepek = uj_kepek;
        self.kep_sorrend = uj_kep_sorrend;
        self.kert = uj_kert;
        self.elrendez();
        let uj_horgony = horgony.and_then(|ut| uj_sorok.get(&ut).copied());
        self.nezot_igazit(uj_nezett.is_none(), uj_horgony, regi_hely);
        self.kijelolt.retain(|&id| id < self.fotok.len());
        self.kijelolt_sorrend.retain(|&id| id < self.fotok.len());

        let mut felujitendo = BTreeSet::new();
        felujitendo.extend(valtozasok.uj_kepek.iter().cloned());
        felujitendo.extend(valtozasok.modosult_kepek.iter().cloned());
        felujitendo
            .into_iter()
            .filter_map(|ut| {
                let id = *uj_sorok.get(&ut)?;
                let foto = self.fotok.get(id)?.clone();
                let mutat = modosult.contains(&ut);
                if mutat {
                    self.kert.insert(id);
                }
                Some(Munka { id, foto, mutat })
            })
            .collect()
    }

    /// Új oszlopszám; visszaadja, melyik sor legyen felül.
    pub fn atrendez(&mut self, oszlop: usize, felso: usize) -> usize {
        let uj = self.sorok_oszlopra(oszlop);
        let cel = elrendezes::horgony(&self.sorok, &uj, felso);
        self.sorok = uj;
        self.oszlop = oszlop;
        cel
    }

    /// A megérkezett bélyegkép eltárolása; visszaadja az érintett sort.
    pub fn kep_erkezett(
        &mut self,
        regi_id: usize,
        foto: &Foto,
        kep: Option<Pixelek>,
    ) -> Option<usize> {
        let id = if self.fotok.get(regi_id) == Some(foto) {
            regi_id
        } else {
            self.fotok.iter().position(|aktualis| aktualis == foto)?
        };
        self.kert.remove(&id);
        let kep = kep.map(|p| kep_slintbe(&p)).unwrap_or_else(hibas_kep);
        if self.kepek.insert(id, kep).is_none() {
            self.kep_sorrend.push_back(id);
        }
        while self.kep_sorrend.len() > MEMORIABAN {
            if let Some(regi) = self.kep_sorrend.pop_front() {
                self.kepek.remove(&regi);
            }
        }
        elrendezes::foto_sora(&self.sorok, self.foto_helye(id)?)
    }

    /// A megérkezett bélyegkép sarokjel-állapotának frissítése; visszaadja az érintett sort.
    pub fn szerkesztett_erkezett(
        &mut self,
        regi_id: usize,
        foto: &Foto,
        szerkesztett: bool,
    ) -> Option<usize> {
        let id = if self.fotok.get(regi_id) == Some(foto) {
            regi_id
        } else {
            self.fotok.iter().position(|aktualis| aktualis == foto)?
        };
        let valtozott = if szerkesztett {
            self.szerkesztett_kepek.insert(foto.ut.clone())
        } else {
            self.szerkesztett_kepek.remove(&foto.ut)
        };
        valtozott
            .then(|| elrendezes::foto_sora(&self.sorok, self.foto_helye(id)?))
            .flatten()
    }

    pub fn megnyit(&mut self, id: usize) -> Option<(Foto, Option<Image>)> {
        let foto = self.fotok.get(id)?.clone();
        self.nezett = Some(id);
        self.nezo_megnyitas(id);
        Some((foto, self.kepek.get(&id).cloned()))
    }

    pub(crate) fn nagy_kep_sorszam_novel(&mut self) -> u64 {
        self.nagy_kep.uj_megnyitas()
    }

    pub(crate) fn nagy_kep_sorszam(&self) -> u64 {
        self.nagy_kep.legutobbi()
    }

    pub(crate) fn szerkesztes_mentese_kerve(
        &mut self,
        ut: &std::path::Path,
        lanc: String,
        crop: Option<String>,
    ) -> u64 {
        self.szerkesztes_mentes_sorszam = self.szerkesztes_mentes_sorszam.wrapping_add(1);
        let sorszam = self.szerkesztes_mentes_sorszam;
        self.fuggoben_szerkesztesek
            .insert(ut.to_path_buf(), (sorszam, lanc, crop));
        sorszam
    }

    pub(crate) fn fuggoben_levo_szerkesztes(
        &self,
        ut: &std::path::Path,
    ) -> Option<(String, Option<String>)> {
        self.fuggoben_szerkesztesek
            .get(ut)
            .map(|(_, lanc, crop)| (lanc.clone(), crop.clone()))
    }

    /// A néző balra-jobbra lépése a látható listán, az aktuális mappa határain belül marad.
    pub(crate) fn nezo_szomszed(&self, irany: i32) -> Option<usize> {
        if let Some(sorrend) = self.gyorsnezo_sorrend_idk() {
            let id = self.nezo_horgony()?;
            let hely = sorrend.iter().position(|&sorszam| sorszam == id)?;
            let masik = match irany {
                -1 => hely.checked_sub(1)?,
                1 => hely.checked_add(1)?,
                _ => return None,
            };
            return sorrend.get(masik).copied();
        }
        let hely = self.nezo_helye()?;
        let id = self.foto_a_helyen(hely)?;
        let cel_hely = match irany {
            -1 => hely.checked_sub(1)?,
            1 => hely.checked_add(1)?,
            _ => return None,
        };
        let cel = self.foto_a_helyen(cel_hely)?;
        let mappa = |id: usize| {
            self.mappak.iter().position(|m| {
                id >= m.tartomany.elso && id.saturating_sub(m.tartomany.elso) < m.tartomany.db
            })
        };
        (mappa(id) == mappa(cel)).then_some(cel)
    }

    /// Az adott sorszámú mappa útvonala.
    pub(crate) fn mappa_utja(&self, index: usize) -> Option<String> {
        self.mappak
            .get(index)
            .map(|m| m.ut.to_string_lossy().into_owned())
    }

    /// A kép sorszáma útvonal szerint, ha már a rácsban van.
    pub(crate) fn foto_id_ut(&self, ut: &std::path::Path) -> Option<usize> {
        self.fotok.iter().position(|foto| foto.ut == ut)
    }

    pub(crate) fn csillag_e(&self, ut: &std::path::Path) -> bool {
        self.csillagos_kepek.contains(ut)
    }

    pub(crate) fn csillag_kapcsol(&mut self, ut: &std::path::Path) -> Vec<usize> {
        if !self.csillagos_kepek.remove(ut) {
            self.csillagos_kepek.insert(ut.to_path_buf());
        }
        let mut sorok = Vec::new();
        for (id, foto) in self.fotok.iter().enumerate() {
            if foto.ut == ut {
                if let Some(sor) = self
                    .foto_helye(id)
                    .and_then(|hely| elrendezes::foto_sora(&self.sorok, hely))
                {
                    if !sorok.contains(&sor) {
                        sorok.push(sor);
                    }
                }
            }
        }
        sorok
    }

    pub(crate) fn mappa_ut(&self, index: usize) -> Option<PathBuf> {
        self.mappak.get(index).map(|m| m.ut.clone())
    }

    pub(crate) fn mappa_index_ut(&self, ut: &str) -> Option<usize> {
        let cel = std::path::Path::new(ut);
        self.mappak.iter().position(|m| m.ut == cel)
    }

    pub(crate) fn munkak(&self) -> &Arc<Sorban<Munka>> {
        &self.munkak
    }

    fn cella_felirat<'a>(
        &'a self,
        id: usize,
        adat: Option<&'a AllapotAdat>,
    ) -> crate::belyegfelirat::BelyegfeliratEredmeny<'a> {
        let fajlnev = self.fotok[id]
            .ut
            .file_name()
            .and_then(|nev| nev.to_str())
            .unwrap_or_default();
        self.felirat.megjelenit(&KepFeliratAdat {
            fajlnev,
            felirat: adat
                .and_then(|adat| adat.felirat.as_deref())
                .unwrap_or_default(),
            cimkek: adat.map(|adat| adat.cimkek.as_slice()).unwrap_or_default(),
            szelesseg: adat.and_then(|adat| adat.szelesseg),
            magassag: adat.and_then(|adat| adat.magassag),
            tajolas: adat.map_or(1, |adat| adat.tajolas),
        })
    }

    pub(crate) fn cella(&mut self, id: usize) -> Cella {
        let kep = self.kepek.get(&id).cloned();
        let kep_meret = kep.as_ref().map(slint::Image::size);
        if kep.is_none() && self.kert.insert(id) {
            self.munkak.surgos(Munka {
                id,
                foto: self.fotok[id].clone(),
                mutat: true,
            });
        }
        let adat = self.felirat_adatok.get(self.fotok[id].ut.as_os_str());
        let felirat = self.cella_felirat(id, adat);
        Cella {
            kep: kep.unwrap_or_default(),
            van: self.kepek.contains_key(&id),
            kep_szel: kep_meret.map_or(0, |meret| meret.width as i32),
            kep_mag: kep_meret.map_or(0, |meret| meret.height as i32),
            id: id as i32,
            kijelolt: self.kijelolt.contains(&id),
            rejtett: self.halvany_e(&self.fotok[id].ut),
            csillag: self.csillagos_kepek.contains(&self.fotok[id].ut),
            szerkesztett: self.szerkesztett_kepek.contains(&self.fotok[id].ut),
            felirat: felirat.szoveg.into_owned().into(),
            felirat_sav: i32::from(felirat.sav_magassag),
        }
    }

    fn sor_adat(&mut self, i: usize) -> Option<Sor> {
        // keresés közben nincs csoportköz (`elrendezes::csoport_koz`)
        let koz = !self.szoveges_kereses && elrendezes::koz_utana(&self.sorok, i);
        let teteje = elrendezes::sor_teteje_fejleccel(
            &self.sorok,
            i,
            self.sor_magassag(),
            self.fejlec_magassag(),
        );
        Some(match self.sorok.get(i)?.clone() {
            SorTipus::Fejlec { mappa } => {
                let m = &self.mappak[mappa];
                let datum = self.datumok.get(&m.ut).map(String::as_str);
                let leiras = self.leirasok.get(&m.ut).map(String::as_str);
                let csillagos_db = self.csillagos_db_csoportban(mappa);
                Sor {
                    fejlec: true,
                    mappa: i32::try_from(mappa).unwrap_or(-1),
                    cim: format!("{} ({})", m.nev, self.fejlec_db(mappa)).into(),
                    nev: m.nev.as_str().into(),
                    datum: datum.unwrap_or_default().into(),
                    leiras: leiras.unwrap_or_default().into(),
                    leiras_valtozat: self.leiras_valtozat,
                    csillagos_db: i32::try_from(csillagos_db).unwrap_or(i32::MAX),
                    mappa_ut: m.ut.to_string_lossy().into_owned().into(),
                    koz,
                    teteje,
                    cellak: ModelRc::default(),
                }
            }
            SorTipus::Kepek { elso, db } => {
                let azonositok: Vec<usize> = (elso..elso + db)
                    .filter_map(|hely| self.foto_a_helyen(hely))
                    .collect();
                let cellak: Vec<Cella> = azonositok.into_iter().map(|id| self.cella(id)).collect();
                // a képsor a fölötte lévő fejléc mappájáé: a gumikeret ezen belül jelöl ki (#966)
                let mappa = self.sorok[..i].iter().rev().find_map(|sor| match sor {
                    SorTipus::Fejlec { mappa } => i32::try_from(*mappa).ok(),
                    SorTipus::Kepek { .. } => None,
                });
                Sor {
                    fejlec: false,
                    mappa: mappa.unwrap_or(-1),
                    cim: SharedString::default(),
                    nev: SharedString::default(),
                    datum: SharedString::default(),
                    leiras: SharedString::default(),
                    leiras_valtozat: 0,
                    csillagos_db: 0,
                    mappa_ut: SharedString::default(),
                    koz,
                    teteje,
                    cellak: ModelRc::new(VecModel::from(cellak)),
                }
            }
        })
    }
}

pub struct RacsModell {
    allapot: Rc<RefCell<Allapot>>,
    jelzo: ModelNotify,
    #[cfg(test)]
    ujraepitesek: std::cell::Cell<usize>,
    #[cfg(test)]
    valtozott_sorok: RefCell<Vec<usize>>,
}

impl RacsModell {
    pub fn uj(allapot: Rc<RefCell<Allapot>>) -> Self {
        Self {
            allapot,
            jelzo: ModelNotify::default(),
            #[cfg(test)]
            ujraepitesek: std::cell::Cell::new(0),
            #[cfg(test)]
            valtozott_sorok: RefCell::new(Vec::new()),
        }
    }

    // A hívó ezek előtt engedje el az állapot kölcsönzését: a jelzés után sorokat kérnek el.
    pub fn sor_valtozott(&self, sor: usize) {
        #[cfg(test)]
        self.valtozott_sorok.borrow_mut().push(sor);
        self.jelzo.row_changed(sor);
    }

    pub fn sorok_hozzaadva(&self, elso: usize, db: usize) {
        self.jelzo.row_added(elso, db);
    }

    pub fn ujraepit(&self) {
        #[cfg(test)]
        self.ujraepitesek.set(self.ujraepitesek.get() + 1);
        self.jelzo.reset();
    }

    #[cfg(test)]
    pub(crate) fn teszt_jelzesek_torol(&self) {
        self.ujraepitesek.set(0);
        self.valtozott_sorok.borrow_mut().clear();
    }

    #[cfg(test)]
    pub(crate) fn teszt_jelzesek(&self) -> (usize, Vec<usize>) {
        (
            self.ujraepitesek.get(),
            self.valtozott_sorok.borrow().clone(),
        )
    }
}

impl Model for RacsModell {
    type Data = Sor;

    fn row_count(&self) -> usize {
        self.allapot.borrow().sorok.len()
    }

    fn row_data(&self, sor: usize) -> Option<Sor> {
        self.allapot.borrow_mut().sor_adat(sor)
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.jelzo
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
#[path = "racsmodell_tesztek.rs"]
mod tesztek;
