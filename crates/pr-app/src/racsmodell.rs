//! A rács adatmodellje: a Slint ListView csak a látható sorokat kéri el, és a hiányzó
//! bélyegképek ekkor kerülnek a sürgős munkasorba.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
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
use pr_scan::Valtozasok;
use pr_thumbs::belyegkep::Pixelek;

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
    pub nezett: Option<usize>,
    kepek: HashMap<usize, Image>,
    kep_sorrend: VecDeque<usize>,
    kert: HashSet<usize>,
    kijelolt: BTreeSet<usize>,
    csillagos_kepek: HashSet<PathBuf>,
    felirat: BelyegfeliratAllapot,
    munkak: Arc<Sorban<Munka>>,
    szures: racs_szuro::Szures,
    /// A képlista és a szűrés változásszámlálója; az állapotsor ebből látja, mikor számoljon.
    valtozat: u64,
    /// A mappafejlécek dátumsora, mappaútvonal szerint.
    datumok: HashMap<PathBuf, String>,
    /// A mappafejlécek `[Picasa]/description` leírása, mappaútvonal szerint.
    leirasok: HashMap<PathBuf, String>,
    /// A leírásmező újrakötését jelző változáslépcső (sikertelen mentés visszaállításához is).
    leiras_valtozat: i32,
}

impl Allapot {
    pub fn uj(oszlop: usize, munkak: Arc<Sorban<Munka>>) -> Self {
        Self {
            fotok: Vec::new(),
            mappak: Vec::new(),
            sorok: Vec::new(),
            oszlop,
            cella_meret: 144,
            nezett: None,
            kepek: HashMap::new(),
            kep_sorrend: VecDeque::new(),
            kert: HashSet::new(),
            kijelolt: BTreeSet::new(),
            csillagos_kepek: HashSet::new(),
            felirat: BelyegfeliratAllapot::betolt(None),
            munkak,
            szures: racs_szuro::Szures::default(),
            valtozat: 0,
            datumok: HashMap::new(),
            leirasok: HashMap::new(),
            leiras_valtozat: 0,
        }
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
        elrendezes::sor_teteje(&self.sorok, self.sorok.len(), self.sor_magassag())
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

    /// A kijelölés változását az érintett képsorokként adja vissza.
    pub(crate) fn kijeloles_frissit(&mut self, kijelolt: &[usize]) -> Vec<usize> {
        let uj: BTreeSet<usize> = kijelolt
            .iter()
            .copied()
            .filter(|&id| id < self.fotok.len())
            .collect();
        let erintett: BTreeSet<usize> = self
            .kijelolt
            .symmetric_difference(&uj)
            // a képsorok a rács helyeire mutatnak, ami szűrés közben nem az azonosító
            .filter_map(|&id| elrendezes::foto_sora(&self.sorok, self.foto_helye(id)?))
            .collect();
        self.kijelolt = uj;
        erintett.into_iter().collect()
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
        let regi_fotok = std::mem::take(&mut self.fotok);
        let regi_kepek = std::mem::take(&mut self.kepek);
        let regi_sorrend = std::mem::take(&mut self.kep_sorrend);
        let regi_kert = std::mem::take(&mut self.kert);
        let regi_nezett = self.nezett;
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

        // A PicasaPy nézője modellcsere után a korábbi számszerű soron marad,
        // akkor is, ha az index ideiglenesen a lista végén túlra esik.
        // Ha a lista később újra megnő, a megjelenítő az új képet mutatja.
        self.nezett = regi_nezett;
        self.fotok = uj_fotok;
        self.valtozat += 1;
        self.mappak = uj_mappak;
        self.kepek = uj_kepek;
        self.kep_sorrend = uj_kep_sorrend;
        self.kert = uj_kert;
        self.elrendez();
        self.kijelolt.retain(|&id| id < self.fotok.len());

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

    pub fn megnyit(&mut self, id: usize) -> Option<(Foto, Option<Image>)> {
        let foto = self.fotok.get(id)?.clone();
        self.nezett = Some(id);
        Some((foto, self.kepek.get(&id).cloned()))
    }

    /// Az adott sorszámú mappa útvonala.
    pub(crate) fn mappa_utja(&self, index: usize) -> Option<String> {
        self.mappak
            .get(index)
            .map(|m| m.ut.to_string_lossy().into_owned())
    }

    pub(crate) fn mappa_ut(&self, index: usize) -> Option<PathBuf> {
        self.mappak.get(index).map(|m| m.ut.clone())
    }

    pub(crate) fn mappa_index_ut(&self, ut: &str) -> Option<usize> {
        let cel = std::path::Path::new(ut);
        self.mappak.iter().position(|m| m.ut == cel)
    }

    pub(crate) fn borito_frissites(&self, regi_id: usize, foto: &Foto) -> Option<(String, Image)> {
        let id = if self.fotok.get(regi_id) == Some(foto) {
            regi_id
        } else {
            self.fotok.iter().position(|aktualis| aktualis == foto)?
        };
        let mappa = self
            .mappak
            .iter()
            .find(|m| m.tartomany.db > 0 && m.tartomany.elso == id)?;
        let kep = self.kepek.get(&id)?.clone();
        Some((mappa.ut.to_string_lossy().into_owned(), kep))
    }

    pub(crate) fn munkak(&self) -> &Arc<Sorban<Munka>> {
        &self.munkak
    }

    /// Minden képes mappa első képe: ezekből lesz az oldalsáv borítója.
    pub(crate) fn elso_kepek(&self) -> Vec<Munka> {
        self.mappak
            .iter()
            .filter(|mappa| mappa.tartomany.db > 0)
            .filter_map(|mappa| {
                let id = mappa.tartomany.elso;
                self.fotok.get(id).map(|foto| Munka {
                    id,
                    foto: foto.clone(),
                    mutat: true,
                })
            })
            .collect()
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
        let fajlnev = self.fotok[id]
            .ut
            .file_name()
            .and_then(|nev| nev.to_str())
            .unwrap_or_default();
        let cimkek: [String; 0] = [];
        let felirat = self.felirat.megjelenit(&KepFeliratAdat {
            fajlnev,
            felirat: "",
            cimkek: &cimkek,
            szelesseg: None,
            magassag: None,
            tajolas: 1,
        });
        Cella {
            kep: kep.unwrap_or_default(),
            van: self.kepek.contains_key(&id),
            kep_szel: kep_meret.map_or(0, |meret| meret.width as i32),
            kep_mag: kep_meret.map_or(0, |meret| meret.height as i32),
            id: id as i32,
            kijelolt: self.kijelolt.contains(&id),
            csillag: self.csillagos_kepek.contains(&self.fotok[id].ut),
            felirat: felirat.szoveg.into_owned().into(),
            felirat_sav: i32::from(felirat.sav_magassag),
        }
    }

    fn sor_adat(&mut self, i: usize) -> Option<Sor> {
        let koz = elrendezes::koz_utana(&self.sorok, i);
        let teteje = elrendezes::sor_teteje(&self.sorok, i, self.sor_magassag());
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
                Sor {
                    fejlec: false,
                    mappa: -1,
                    cim: SharedString::default(),
                    nev: SharedString::default(),
                    datum: SharedString::default(),
                    leiras: SharedString::default(),
                    leiras_valtozat: 0,
                    csillagos_db: 0,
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
}

impl RacsModell {
    pub fn uj(allapot: Rc<RefCell<Allapot>>) -> Self {
        Self {
            allapot,
            jelzo: ModelNotify::default(),
        }
    }

    // A hívó ezek előtt engedje el az állapot kölcsönzését: a jelzés után sorokat kérnek el.
    pub fn sor_valtozott(&self, sor: usize) {
        self.jelzo.row_changed(sor);
    }

    pub fn sorok_hozzaadva(&self, elso: usize, db: usize) {
        self.jelzo.row_added(elso, db);
    }

    pub fn ujraepit(&self) {
        self.jelzo.reset();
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
mod tesztek {
    use super::*;
    use crate::feladat::Sorban;
    use std::path::PathBuf;

    #[test]
    fn egy_mappa_utemei_egy_fejlec_alatt_maradnak() {
        let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
        let (uj_mappa, elso) = allapot.hozzaad(
            Mappa {
                ut: "album".into(),
                nev: "album".to_string(),
                fotok: vec![Foto {
                    ut: "album/1.jpg".into(),
                    meret: 1,
                    mtime_ns: 0,
                }],
            },
            2,
        );
        let (uj_mappa_masodik, masodik) = allapot.hozzaad(
            Mappa {
                ut: "album".into(),
                nev: "album".to_string(),
                fotok: vec![Foto {
                    ut: "album/2.jpg".into(),
                    meret: 2,
                    mtime_ns: 0,
                }],
            },
            2,
        );

        assert!(uj_mappa);
        assert_eq!(elso.len(), 1);
        assert!(!uj_mappa_masodik);
        assert_eq!(masodik[0].0, 1);
        assert_eq!(allapot.mappak.len(), 1);
        assert_eq!(allapot.mappak[0].teljes_db, 2);
        assert_eq!(allapot.fotok.len(), 2);
    }

    #[test]
    fn a_belyegfelirat_modja_a_sormagassagba_es_a_cellaba_is_beszamit() -> Result<(), String> {
        let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
        allapot.hozzaad(
            Mappa {
                ut: "album".into(),
                nev: "album".to_string(),
                fotok: vec![Foto {
                    ut: "album/foto.jpg".into(),
                    meret: 1,
                    mtime_ns: 0,
                }],
            },
            1,
        );
        assert!(allapot.felirat.valaszt("filename"));

        assert_eq!(allapot.sor_magassag(), 178.0);
        let Some(cella) = allapot.sor_adat(1).and_then(|sor| sor.cellak.row_data(0)) else {
            return Err("a bélyegfeliratú cellának léteznie kell".to_string());
        };
        assert_eq!(cella.felirat.as_str(), "foto.jpg");
        assert_eq!(cella.felirat_sav, 16);
        Ok(())
    }

    #[test]
    fn a_gyorsitotar_es_a_fuggoben_levo_belyegkepkeres_a_fotokkal_mozog() {
        let munkak = Arc::new(Sorban::<Munka>::uj());
        let mut allapot = Allapot::uj(2, Arc::clone(&munkak));
        let regi = vec![
            Foto {
                ut: "album/a.jpg".into(),
                meret: 1,
                mtime_ns: 1,
            },
            Foto {
                ut: "album/b.jpg".into(),
                meret: 2,
                mtime_ns: 2,
            },
            Foto {
                ut: "album/c.jpg".into(),
                meret: 3,
                mtime_ns: 3,
            },
        ];
        allapot.hozzaad(
            Mappa {
                ut: "album".into(),
                nev: "album".to_string(),
                fotok: regi.clone(),
            },
            3,
        );
        for id in [0, 2] {
            let _ = allapot.kep_erkezett(
                id,
                &regi[id],
                Some(Pixelek {
                    szel: 1,
                    mag: 1,
                    rgb: vec![id as u8; 3],
                }),
            );
        }
        allapot.kert.insert(1);

        let uj = vec![
            Foto {
                ut: "album/0.jpg".into(),
                meret: 4,
                mtime_ns: 4,
            },
            regi[0].clone(),
            Foto {
                ut: regi[2].ut.clone(),
                meret: 30,
                mtime_ns: 30,
            },
        ];
        let mappak = [Mappa {
            ut: "album".into(),
            nev: "album".to_string(),
            fotok: uj,
        }];
        let valtozasok = Valtozasok {
            uj_kepek: vec![PathBuf::from("album/0.jpg")],
            modosult_kepek: vec![PathBuf::from("album/c.jpg")],
            ..Valtozasok::default()
        };

        let munkak = allapot.alkalmaz_valtozasok(&mappak, &valtozasok);

        assert_eq!(allapot.kep_sorrend, VecDeque::from([1]));
        assert_eq!(allapot.kert, HashSet::from([2]));
        assert!(allapot.kepek.contains_key(&1));
        assert!(!allapot.kepek.contains_key(&3));
        assert!(munkak.iter().any(|munka| munka.mutat && munka.id == 2));
        assert!(munkak.iter().any(|munka| !munka.mutat && munka.id == 0));
    }

    #[test]
    fn a_folyamatban_levo_regi_belyegkep_eredmeny_az_uj_fotosorba_kerul() {
        let munkak = Arc::new(Sorban::<Munka>::uj());
        let mut allapot = Allapot::uj(3, Arc::clone(&munkak));
        let regi = vec![
            Foto {
                ut: "album/a.jpg".into(),
                meret: 1,
                mtime_ns: 1,
            },
            Foto {
                ut: "album/b.jpg".into(),
                meret: 2,
                mtime_ns: 2,
            },
        ];
        allapot.hozzaad(
            Mappa {
                ut: "album".into(),
                nev: "album".to_string(),
                fotok: regi.clone(),
            },
            2,
        );
        let folyamatban = regi[1].clone();
        allapot.kert.insert(1);
        let uj = [Mappa {
            ut: "album".into(),
            nev: "album".to_string(),
            fotok: vec![
                Foto {
                    ut: "album/0.jpg".into(),
                    meret: 3,
                    mtime_ns: 3,
                },
                regi[0].clone(),
                regi[1].clone(),
            ],
        }];
        let valtozasok = Valtozasok {
            uj_kepek: vec![PathBuf::from("album/0.jpg")],
            ..Valtozasok::default()
        };
        allapot.alkalmaz_valtozasok(&uj, &valtozasok);

        let sor = allapot.kep_erkezett(
            1,
            &folyamatban,
            Some(Pixelek {
                szel: 1,
                mag: 1,
                rgb: vec![70; 3],
            }),
        );

        assert!(sor.is_some());
        assert!(allapot.kepek.contains_key(&2));
        assert!(!allapot.kepek.contains_key(&1));
        assert!(!allapot.kert.contains(&2));
    }
}
