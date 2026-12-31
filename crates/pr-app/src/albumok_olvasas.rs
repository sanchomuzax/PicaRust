//! Az Albumok szakasz adatainak háttérszálas beolvasása az indexből és a `.picasa.ini`-ből.
//!
//! Az [`AlbumForras`] az induló beolvasás után a mappafigyelő szálára kerül, és akkor ad új
//! listát, ha a képek vagy az ini-fájlok változtak.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pr_index::{
    album_mappa_adatok_mappakbol, mappa_rendezes::MappaRendezesiSor, Hiba, Index,
    IndexAlbumMappaAdat,
};

use crate::albumlista::{self, AlbumDefinicio, AlbumFotoAdat, AlbumLista, AlbumMappaAdat};
use crate::munkasok::{Mappa, INDEX_FAJL};
use crate::{index_sor, naplo, oldalsav};

#[path = "albumok_olvasas_feldolgozott.rs"]
mod feldolgozott;
#[path = "albumok_olvasas_megnyitas.rs"]
mod megnyitas;

#[cfg(test)]
std::thread_local! {
    static TESZT_OLVASOTTRA_HIBA: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn teszt_olvasottra_hiba_egyszer() {
    TESZT_OLVASOTTRA_HIBA.with(|hiba| hiba.set(true));
}

#[cfg(test)]
std::thread_local! {
    static TESZT_KOZBENI_IRAS: std::cell::RefCell<Vec<(PathBuf, Vec<PathBuf>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A próba a függő fájl beolvasása és törlése közé ír új megnyitást.
#[cfg(test)]
pub(crate) fn teszt_kozbeni_iras(tetelek: Vec<(PathBuf, Vec<PathBuf>)>) {
    TESZT_KOZBENI_IRAS.with(|iras| iras.replace(tetelek));
}

#[cfg(test)]
fn teszt_kozbeni_irast_vegrehajt(index_ut: &Path) {
    let tetelek = TESZT_KOZBENI_IRAS.with(std::cell::RefCell::take);
    if !tetelek.is_empty() {
        // a sikertelen írást a próba elvárása mutatja meg
        let _ = crate::olvasatlan_torles::tesztek::teszt_fuggoben_olvasott_ir(index_ut, &tetelek);
    }
}

fn indexbeli_olvasottra_allitas(index: &mut Index, mappa: &Path) -> Result<bool, Hiba> {
    #[cfg(test)]
    if TESZT_OLVASOTTRA_HIBA.with(|hiba| hiba.replace(false)) {
        return Err(Hiba::Lekerdezes(
            "szimulált olvasottra állítási hiba".to_owned(),
        ));
    }
    index.olvasottra_allit(mappa)
}

/// A mappák ini-fájljai a bejárás szerint (`pr_scan`, `pr_index`).
const INI_NEVEK: [&str; 2] = [".picasa.ini", "Picasa.ini"];
/// Ennyi egymás utáni indexhiba után a lista index nélkül, az ini-kből készül el. A programon
/// belül az index a közös soron megy (`index_sor`), a zárat csak másik program foghatja, és az
/// átmeneti.
const INDEX_PROBAK: u8 = 3;
const INDEX_PROBA_VARAKOZAS_KEZDETI: Duration = Duration::from_secs(2);
const INDEX_PROBA_VARAKOZAS_MAX: Duration = Duration::from_secs(60);

/// Az ini-fájlok módosítási ideje és mérete.
type Ujjlenyomat = BTreeMap<PathBuf, (i128, u64)>;

struct IndexEredmeny {
    sorok: Vec<MappaRendezesiSor>,
    lista: AlbumLista,
    csillagos: HashSet<PathBuf>,
    /// Az indexfrissítés után olvasatlanra jelölt mappák.
    olvasatlan: HashSet<PathBuf>,
}

/// Az albumlista háttérbeli forrása.
pub(crate) struct AlbumForras {
    index_ut: PathBuf,
    gyoker: Option<PathBuf>,
    inik: Ujjlenyomat,
    csillagos: HashSet<PathBuf>,
    rejtett_mappak: HashSet<PathBuf>,
    indulo_olvasatlan: HashSet<PathBuf>,
    fuggoben: bool,
    sikertelen: u8,
    index_elmaradt: bool,
    /// A legutóbbi sikeres indexolvasás időadatai: a tartaléklista ezeket viszi tovább.
    utolso_idok: Arc<albumlista::Kepidok>,
    utolso_mappa_sorok: Option<Vec<MappaRendezesiSor>>,
    olvasatlan_potlas_jelentendo: bool,
    fuggoben_ujabb_kep_mentes_elakadt: HashSet<PathBuf>,
    /// Az olvasottra állítás döntésekor ismert képek, amíg a függő bejegyzés fel nem dolgozódik:
    /// amit a hiba és az újrapróbálás között más szál indexel, az nem számít látottnak.
    olvasottra_dontes_kepei: HashMap<PathBuf, HashSet<PathBuf>>,
    indexhiba_varakozas: Duration,
    kovetkezo_indexproba: Option<Instant>,
    #[cfg(test)]
    indexproba_db: usize,
}

impl AlbumForras {
    #[cfg(test)]
    pub(crate) fn uj(gyorstar: &Path) -> Self {
        Self::belso_uj(gyorstar, None)
    }

    pub(crate) fn index_ut(&self) -> &Path {
        &self.index_ut
    }

    pub(crate) fn uj_gyokerrel(gyorstar: &Path, gyoker: &Path) -> Self {
        Self::belso_uj(gyorstar, Some(gyoker.to_path_buf()))
    }

    fn belso_uj(gyorstar: &Path, gyoker: Option<PathBuf>) -> Self {
        Self {
            index_ut: gyorstar.join(INDEX_FAJL),
            gyoker,
            inik: Ujjlenyomat::new(),
            csillagos: HashSet::new(),
            rejtett_mappak: HashSet::new(),
            indulo_olvasatlan: HashSet::new(),
            fuggoben: false,
            sikertelen: 0,
            index_elmaradt: false,
            utolso_idok: Arc::default(),
            utolso_mappa_sorok: None,
            olvasatlan_potlas_jelentendo: false,
            fuggoben_ujabb_kep_mentes_elakadt: HashSet::new(),
            olvasottra_dontes_kepei: HashMap::new(),
            indexhiba_varakozas: INDEX_PROBA_VARAKOZAS_KEZDETI,
            kovetkezo_indexproba: None,
            #[cfg(test)]
            indexproba_db: 0,
        }
    }

    /// Az induló beolvasás: rendezési sorok, albumlista és a csillagos képek útvonalai.
    pub(crate) fn olvas(
        &mut self,
        mappak: &[Mappa],
    ) -> (Vec<MappaRendezesiSor>, AlbumLista, HashSet<PathBuf>) {
        // az ujjlenyomat az olvasás előtt készül, így a közben történt írás nem vész el
        self.inik = ini_ujjlenyomat(mappak, &self.inik);
        self.indexhiba_varakozas = INDEX_PROBA_VARAKOZAS_KEZDETI;
        self.kovetkezo_indexproba = None;
        self.olvasatlan_potlas_jelentendo = false;
        #[cfg(test)]
        {
            self.indexproba_db += 1;
        }
        let (eredmeny, index_frissult) = match self.indexbol(mappak) {
            Ok(eredmeny) => (eredmeny, true),
            Err(hiba) => {
                naplo(&format!("index-frissitesi hiba, visszaeses: {hiba}"));
                self.kovetkezo_indexproba = Some(Instant::now() + self.indexhiba_varakozas);
                let (lista, csillagos) = index_nelkul(mappak);
                let lista = self.utolso_idokkal(lista, mappak);
                (
                    IndexEredmeny {
                        sorok: oldalsav::rendezesi_sorok_mappakbol(mappak),
                        lista,
                        csillagos,
                        olvasatlan: HashSet::new(),
                    },
                    false,
                )
            }
        };
        let IndexEredmeny {
            sorok,
            lista,
            csillagos,
            olvasatlan,
        } = eredmeny;
        self.index_elmaradt = !index_frissult;
        self.utolso_mappa_sorok = index_frissult.then(|| sorok.clone());
        if index_frissult {
            self.utolso_idok = lista.kepidok();
        }
        self.csillagos = csillagos.clone();
        let lista = crate::rejtett_mappak_pending::listaba(&self.index_ut, lista, mappak);
        self.rejtett_mappak = lista.rejtett_mappak().clone();
        self.indulo_olvasatlan = olvasatlan;
        (sorok, lista, csillagos)
    }

    /// Az induláskor olvasatlan mappák: a tárolt jelölés, az induló frissítés (új képek) után.
    pub(crate) fn indulo_olvasatlan(&self) -> &HashSet<PathBuf> {
        &self.indulo_olvasatlan
    }

    /// Igaz, ha a legelső sikeres pótló indexolvasás olvasatlan listáját felületre kell küldeni.
    pub(crate) fn olvasatlan_potlas_jelentendo(&mut self) -> bool {
        std::mem::take(&mut self.olvasatlan_potlas_jelentendo)
    }

    /// Igaz, ha a legutóbbi `frissites` valóban frissítette az indexet (nem tartalék visszaesés).
    pub(crate) fn utolso_index_frissult(&self) -> bool {
        self.utolso_mappa_sorok.is_some()
    }

    /// Új albumlista, ha a képek vagy az ini-fájlok változtak az előző olvasás óta.
    pub(crate) fn frissites(
        &mut self,
        mappak: &[Mappa],
        kepek_valtoztak: bool,
    ) -> Option<AlbumLista> {
        let inik = ini_ujjlenyomat(mappak, &self.inik);
        self.fuggoben |= kepek_valtoztak || inik != self.inik;
        self.inik = inik;
        if !self.fuggoben && !self.index_elmaradt {
            return None;
        }
        if !self.fuggoben
            && self
                .kovetkezo_indexproba
                .is_some_and(|kovetkezo| Instant::now() < kovetkezo)
        {
            return None;
        }
        #[cfg(test)]
        {
            self.indexproba_db += 1;
        }
        let indexpotlas = self.index_elmaradt;
        let (lista, csillagos, index_frissult, sorok) = match self.indexbol(mappak) {
            Ok(IndexEredmeny {
                lista,
                csillagos,
                olvasatlan,
                sorok,
            }) => {
                self.indulo_olvasatlan = olvasatlan;
                self.olvasatlan_potlas_jelentendo = indexpotlas;
                (lista, csillagos, true, Some(sorok))
            }
            Err(hiba) => {
                naplo(&format!("album-frissitesi hiba: {hiba}"));
                if !self.fuggoben {
                    self.indexhiba_varakozas = self
                        .indexhiba_varakozas
                        .saturating_mul(2)
                        .min(INDEX_PROBA_VARAKOZAS_MAX);
                    self.kovetkezo_indexproba = Some(Instant::now() + self.indexhiba_varakozas);
                    return None;
                }
                self.sikertelen += 1;
                if self.sikertelen < INDEX_PROBAK {
                    return None;
                }
                let jelenlegi: HashSet<PathBuf> =
                    mappak.iter().map(|mappa| mappa.ut.clone()).collect();
                let mut rejtett = rejtett_mappak_az_ini_bol(mappak);
                rejtett.extend(self.rejtett_mappak.intersection(&jelenlegi).cloned());
                let (lista, csillagos) = index_nelkul_mappakkal(mappak, rejtett);
                (self.utolso_idokkal(lista, mappak), csillagos, false, None)
            }
        };
        self.fuggoben = false;
        self.sikertelen = 0;
        self.index_elmaradt = !index_frissult;
        self.utolso_mappa_sorok = sorok;
        if index_frissult {
            self.utolso_idok = lista.kepidok();
            self.indexhiba_varakozas = INDEX_PROBA_VARAKOZAS_KEZDETI;
            self.kovetkezo_indexproba = None;
        } else {
            self.kovetkezo_indexproba = Some(Instant::now() + self.indexhiba_varakozas);
        }
        self.csillagos = csillagos;
        let lista = crate::rejtett_mappak_pending::listaba(&self.index_ut, lista, mappak);
        self.rejtett_mappak = lista.rejtett_mappak().clone();
        Some(lista)
    }

    fn utolso_idokkal(&self, lista: AlbumLista, mappak: &[Mappa]) -> AlbumLista {
        let kepek = mappak.iter().flat_map(|mappa| &mappa.fotok);
        lista.korabbi_idokkal(&self.utolso_idok, kepek.map(|foto| foto.ut.as_path()))
    }

    pub(crate) fn csillagos_kepek(&self) -> HashSet<PathBuf> {
        self.csillagos.clone()
    }

    fn indexbol(&mut self, mappak: &[Mappa]) -> Result<IndexEredmeny, Hiba> {
        // az őr az index lezárása után enged tovább
        let _sor = index_sor::sorra_var(&self.index_ut);
        let mut index = megnyitas::megnyit(&self.index_ut)?;
        let (mut fuggoben_olvasott, pillanat) =
            crate::olvasatlan_torles::fuggoben_olvasott_pillanatfelvetel(&self.index_ut);
        let fuggoben_mappak: HashSet<PathBuf> = fuggoben_olvasott
            .iter()
            .map(|tetel| tetel.mappa.clone())
            .collect();
        self.fuggoben_ujabb_kep_mentes_elakadt
            .retain(|mappa| fuggoben_mappak.contains(mappa));
        self.olvasottra_dontes_kepei
            .retain(|mappa, _| fuggoben_mappak.contains(mappa));
        for tetel in &mut fuggoben_olvasott {
            tetel.ujabb_kep |= self
                .fuggoben_ujabb_kep_mentes_elakadt
                .contains(&tetel.mappa);
        }
        let (utolag_olvasottra, ujabb_kepek) = utolag_olvasottra_mappak(
            &index,
            mappak,
            &fuggoben_olvasott,
            &self.olvasottra_dontes_kepei,
        )?;
        for mappa in &utolag_olvasottra {
            if let Some(elem) = mappak.iter().find(|elem| elem.ut == *mappa) {
                self.olvasottra_dontes_kepei
                    .entry(mappa.clone())
                    .or_insert_with(|| elem.fotok.iter().map(|foto| foto.ut.clone()).collect());
            }
        }
        let jeloles_elakadt = !ujabb_kepek.is_empty() && !self.ujabb_kepet_jelol(&ujabb_kepek);
        let frissites = index.frissit(mappak);
        if jeloles_elakadt {
            // a frissítés után az index már ismeri az újabb képet: ha a jelölés most sem jut
            // lemezre, és a program a következő indexolvasás előtt kilép, a bejegyzés
            // újraindításkor olvasottra állítaná a mappát
            let _ = self.ujabb_kepet_jelol(&ujabb_kepek);
        }
        frissites?;
        let mut sikeres_olvasottra_mappak = HashSet::new();
        let mut olvasottra_hiba = None;
        for mappa in &utolag_olvasottra {
            match indexbeli_olvasottra_allitas(&mut index, mappa) {
                Ok(_) => {
                    sikeres_olvasottra_mappak.insert(mappa.clone());
                }
                Err(hiba) => {
                    naplo(&format!(
                        "a függő olvasott mappa indexbeli törlése nem sikerült: {hiba}"
                    ));
                    if olvasottra_hiba.is_none() {
                        olvasottra_hiba = Some(hiba);
                    }
                }
            }
        }
        let volt_olvasottra_hiba = olvasottra_hiba.is_some();
        #[cfg(test)]
        teszt_kozbeni_irast_vegrehajt(&self.index_ut);
        if !fuggoben_olvasott.is_empty() {
            let ujabb_mappak: HashSet<PathBuf> = ujabb_kepek
                .iter()
                .map(|tetel| tetel.mappa.clone())
                .collect();
            let sorra_kerulok = fuggoben_olvasott.iter().filter(|tetel| {
                !volt_olvasottra_hiba || sikeres_olvasottra_mappak.contains(&tetel.mappa)
            });
            let kontextus =
                feldolgozott::SzabalyKontextus::uj(&self.index_ut, self.gyoker.as_deref(), mappak);
            let (feldolgozott, kepek_hiba) = feldolgozott::feldolgozott_tetelek(
                &index,
                sorra_kerulok,
                &ujabb_mappak,
                &kontextus,
            );
            olvasottra_hiba = olvasottra_hiba.or(kepek_hiba);
            if !feldolgozott.is_empty() {
                if let Err(hiba) = crate::olvasatlan_torles::fuggoben_olvasott_torol(
                    &self.index_ut,
                    &feldolgozott,
                    pillanat,
                ) {
                    naplo(&format!(
                        "a feldolgozott függő olvasott mappák törlése nem sikerült: {hiba}"
                    ));
                }
            }
        }
        if let Some(hiba) = olvasottra_hiba {
            return Err(hiba);
        }
        // a jelölést a frissítés írja (új kép), ezért csak utána olvasható; a keresőszál is
        // frissít, így a jelölés az indexben él, nem az induló összevetésben
        let olvasatlan = index.olvasatlan_mappak()?;
        let sorok = index.mappa_rendezesi_sorok(true)?;
        let lathato_mappak: HashSet<PathBuf> = index
            .mappa_rendezesi_sorok(false)?
            .into_iter()
            .map(|sor| PathBuf::from(sor.ut))
            .collect();
        let rejtett_mappak: HashSet<PathBuf> = sorok
            .iter()
            .map(|sor| PathBuf::from(&sor.ut))
            .filter(|ut| !lathato_mappak.contains(ut))
            .collect();
        let (adatok, index_sorrend) = index.album_mappa_adatok_es_index_sorrend(mappak)?;
        let csillagos = index.csillagos_kepek()?.into_iter().collect();
        let idok = index.idorend_idok()?;
        let albumdatumok = index.idorend_albumdatumok()?;
        let rejtett_mappa_kepek = mappak
            .iter()
            .filter(|mappa| rejtett_mappak.contains(&mappa.ut))
            .flat_map(|mappa| mappa.fotok.iter().map(|foto| foto.ut.clone()))
            .collect();
        let mut sajat_rejtettek = HashSet::new();
        for mappa in &rejtett_mappak {
            let kepek = index.kepek_bongeszeshez(mappa)?;
            sajat_rejtettek.extend(kepek.into_iter().filter(|kep| kep.rejtett).map(|k| k.ut));
        }
        let lista = albumlista_beolvas(mappak, Some(&adatok), Some(&index_sorrend), most_ns())
            .idokkal(idok.kepek, idok.helyi_eltolas_mp)
            .albumdatumokkal(albumdatumok)
            .rejtett_mappakkal(rejtett_mappak, rejtett_mappa_kepek)
            .sajat_rejtettekkel(sajat_rejtettek);
        Ok(IndexEredmeny {
            sorok,
            lista,
            csillagos,
            olvasatlan,
        })
    }
}

impl AlbumForras {
    /// Lemezre írja, hogy a függő bejegyzések mappáiba újabb kép érkezett. Hamis, ha az írás nem
    /// sikerült: ekkor megjegyzi a mappákat, és a következő indexolvasás újra megpróbálja.
    fn ujabb_kepet_jelol(
        &mut self,
        ujabb_kepek: &[crate::olvasatlan_torles::FuggobenOlvasott],
    ) -> bool {
        match crate::olvasatlan_torles::fuggoben_olvasott_ujabb_kep_jelol(
            &self.index_ut,
            ujabb_kepek,
        ) {
            Ok(()) => {
                for tetel in ujabb_kepek {
                    self.fuggoben_ujabb_kep_mentes_elakadt.remove(&tetel.mappa);
                }
                true
            }
            Err(hiba) => {
                for tetel in ujabb_kepek {
                    self.fuggoben_ujabb_kep_mentes_elakadt
                        .insert(tetel.mappa.clone());
                }
                naplo(&format!(
                    "a függő olvasott mappák újabb képjelölése nem sikerült: {hiba}"
                ));
                false
            }
        }
    }
}

fn utolag_olvasottra_mappak(
    index: &Index,
    mappak: &[Mappa],
    fuggoben_olvasott: &[crate::olvasatlan_torles::FuggobenOlvasott],
    dontes_kepei: &HashMap<PathBuf, HashSet<PathBuf>>,
) -> Result<
    (
        Vec<PathBuf>,
        Vec<crate::olvasatlan_torles::FuggobenOlvasott>,
    ),
    Hiba,
> {
    let mut mappa_adatok: BTreeMap<PathBuf, (HashSet<PathBuf>, bool)> = BTreeMap::new();
    for tetel in fuggoben_olvasott {
        let (kepek, ujabb_kep) = mappa_adatok.entry(tetel.mappa.clone()).or_default();
        kepek.extend(tetel.kepek.iter().cloned());
        *ujabb_kep |= tetel.ujabb_kep;
    }
    let mut torlendo = Vec::new();
    let mut ujabb_kepek = Vec::new();
    for (mappa, (megnyitott_kepek, ujabb_kep)) in &mappa_adatok {
        if *ujabb_kep {
            ujabb_kepek.extend(
                fuggoben_olvasott
                    .iter()
                    .filter(|tetel| tetel.mappa == *mappa)
                    .cloned(),
            );
            continue;
        }
        let mut ismert: HashSet<PathBuf> = match dontes_kepei.get(mappa) {
            Some(kepek) => kepek.clone(),
            None => index.kepek(mappa)?.into_iter().map(|kep| kep.ut).collect(),
        };
        ismert.extend(megnyitott_kepek.iter().cloned());
        let van_ujabb_kep = mappak
            .iter()
            .find(|elem| elem.ut == *mappa)
            .is_some_and(|elem| elem.fotok.iter().any(|foto| !ismert.contains(&foto.ut)));
        if van_ujabb_kep {
            ujabb_kepek.extend(
                fuggoben_olvasott
                    .iter()
                    .filter(|tetel| tetel.mappa == *mappa)
                    .cloned()
                    .map(|mut tetel| {
                        tetel.ujabb_kep = true;
                        tetel
                    }),
            );
        } else {
            torlendo.push(mappa.clone());
        }
    }
    Ok((torlendo, ujabb_kepek))
}

/// A már felépített indexből ismét lekéri a rejtett mappákat.
#[cfg(test)]
pub(crate) fn rejtett_mappak_ujraolvasasa(gyorstar: &Path) -> Result<HashSet<PathBuf>, String> {
    let (mappak, _) = rejtett_adatok_indexbol(&gyorstar.join(INDEX_FAJL))?;
    Ok(mappak)
}

/// Az indexből újraolvasott rejtett mappák és képek.
#[derive(Debug, Default)]
pub struct RejtettAdatok {
    pub mappak: HashSet<PathBuf>,
    /// Minden rejtett kép, a rejtett mappáké is.
    pub kepek: HashSet<PathBuf>,
    /// Közülük a saját `hidden` jelzőjükkel rejtettek.
    pub sajat: HashSet<PathBuf>,
}

/// Az újraolvasás könyvtár nélkül, vagyis csak az indexből.
#[cfg(test)]
pub(crate) fn rejtett_adatok_ujraolvasasa(gyorstar: &Path) -> Result<RejtettAdatok, String> {
    rejtett_adatok_ujraolvasasa_mappakkal(gyorstar, &[])
}

/// A rejtett képek és mappák útvonalai. Ahol van `.picasa.ini`, az dönt, máshol az index; így a
/// sikertelen indexfrissítés után sem látszik meg a csak az ini-ben rejtett mappa (#539).
pub(crate) fn rejtett_adatok_ujraolvasasa_mappakkal(
    gyorstar: &Path,
    konyvtar: &[Mappa],
) -> Result<RejtettAdatok, String> {
    let (index_mappak, index_kepek) = match rejtett_adatok_indexbol(&gyorstar.join(INDEX_FAJL)) {
        Ok(adatok) => adatok,
        Err(hiba) if konyvtar.is_empty() => return Err(hiba),
        Err(hiba) => {
            naplo(&format!(
                "rejtett-ujraolvasasi hiba, az ini-k dontenek: {hiba}"
            ));
            (HashSet::new(), IndexMappaKepek::new())
        }
    };
    let mappa_kepek = konyvtarral_kiegeszit(index_kepek, konyvtar);
    let osszes_mappa: BTreeSet<&PathBuf> = mappa_kepek.keys().chain(&index_mappak).collect();

    let mut adatok = RejtettAdatok::default();
    for mappa_ut in osszes_mappa {
        let ini = ini_dokumentum(mappa_ut);
        let mappa_rejtett = ini
            .as_ref()
            .map_or_else(|| index_mappak.contains(mappa_ut), doc_rejtett_mappa);
        if mappa_rejtett {
            adatok.mappak.insert(mappa_ut.clone());
        }
        for (kep_ut, index_rejtett) in mappa_kepek.get(mappa_ut).into_iter().flatten() {
            let sajat_rejtett = match (ini.as_ref(), kep_ut.file_name()) {
                (Some(doc), Some(nev)) => {
                    pr_ini::mezok::photo_fields(doc, &nev.to_string_lossy()).hidden
                }
                _ => *index_rejtett,
            };
            if sajat_rejtett {
                adatok.sajat.insert(kep_ut.clone());
            }
            if sajat_rejtett || mappa_rejtett {
                adatok.kepek.insert(kep_ut.clone());
            }
        }
    }
    crate::rejtett_mappak_pending::hozzaad(gyorstar, konyvtar, &mut adatok);
    Ok(adatok)
}

/// Mappánként a képek útja és az index szerinti saját rejtettsége.
type IndexMappaKepek = HashMap<PathBuf, Vec<(PathBuf, bool)>>;

/// Az index képei, kiegészítve a memóriában lévő könyvtár még nem indexelt képeivel.
fn konyvtarral_kiegeszit(mut mappa_kepek: IndexMappaKepek, konyvtar: &[Mappa]) -> IndexMappaKepek {
    for mappa in konyvtar {
        let bejegyzes = mappa_kepek.entry(mappa.ut.clone()).or_default();
        let meglevo: HashSet<PathBuf> = bejegyzes.iter().map(|(ut, _)| ut.clone()).collect();
        bejegyzes.extend(
            mappa
                .fotok
                .iter()
                .filter(|foto| !meglevo.contains(&foto.ut))
                .map(|foto| (foto.ut.clone(), false)),
        );
    }
    mappa_kepek
}

fn rejtett_adatok_indexbol(index_ut: &Path) -> Result<(HashSet<PathBuf>, IndexMappaKepek), String> {
    let _sor = index_sor::sorra_var(index_ut);
    if !index_ut.is_file() {
        return Err(format!("nincs index: {}", index_ut.display()));
    }
    let index = Index::megnyit(index_ut).map_err(|hiba| hiba.to_string())?;
    let minden = index
        .mappa_rendezesi_sorok(true)
        .map_err(|hiba| hiba.to_string())?;
    let lathato: HashSet<PathBuf> = index
        .mappa_rendezesi_sorok(false)
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .map(|sor| PathBuf::from(sor.ut))
        .collect();
    let rejtett_mappak: HashSet<PathBuf> = minden
        .into_iter()
        .map(|sor| PathBuf::from(sor.ut))
        .filter(|ut| !lathato.contains(ut))
        .collect();
    let mut kepek_mappankent = IndexMappaKepek::new();
    for mappa in index.mappak().map_err(|hiba| hiba.to_string())? {
        let sorok = index
            .kepek_bongeszeshez(&mappa.ut)
            .map_err(|hiba| hiba.to_string())?
            .into_iter()
            .map(|kep| (kep.ut, kep.rejtett))
            .collect();
        kepek_mappankent.insert(mappa.ut, sorok);
    }
    Ok((rejtett_mappak, kepek_mappankent))
}

/// A mappák `.picasa.ini` csillagai index nélkül (a gyorsnéző indulása, #932).
pub(crate) fn csillagok_az_inikbol(mappak: &[Mappa]) -> HashSet<PathBuf> {
    index_nelkul(mappak).1
}

fn index_nelkul(mappak: &[Mappa]) -> (AlbumLista, HashSet<PathBuf>) {
    index_nelkul_mappakkal(mappak, rejtett_mappak_az_ini_bol(mappak))
}

fn index_nelkul_mappakkal(
    mappak: &[Mappa],
    rejtett_mappak: HashSet<PathBuf>,
) -> (AlbumLista, HashSet<PathBuf>) {
    let adatok = album_mappa_adatok_mappakbol(mappak);
    let csillagos = adatok
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .filter(|foto| foto.csillagos)
        .map(|foto| foto.ut.clone())
        .collect();
    let rejtett_mappa_kepek = mappak
        .iter()
        .filter(|mappa| rejtett_mappak.contains(&mappa.ut))
        .flat_map(|mappa| mappa.fotok.iter().map(|foto| foto.ut.clone()))
        .collect();
    let lista = albumlista_beolvas(mappak, Some(&adatok), None, most_ns())
        .rejtett_mappakkal(rejtett_mappak, rejtett_mappa_kepek);
    (lista, csillagos)
}

fn rejtett_mappak_az_ini_bol(mappak: &[Mappa]) -> HashSet<PathBuf> {
    mappak
        .iter()
        .filter(|mappa| picasa_ini_rejtett_mappa(&mappa.ut))
        .map(|mappa| mappa.ut.clone())
        .collect()
}

fn ini_dokumentum(mappa: &Path) -> Option<pr_ini::IniDocument> {
    INI_NEVEK
        .iter()
        .map(|nev| mappa.join(nev))
        .find(|ut| ut.is_file())
        .and_then(|ut| std::fs::read(ut).ok())
        .and_then(|bajtok| pr_ini::IniDocument::parse(&bajtok).ok())
}

fn doc_rejtett_mappa(dokumentum: &pr_ini::IniDocument) -> bool {
    dokumentum
        .section("Picasa")
        .and_then(|szakasz| {
            ["P2category", "category"]
                .into_iter()
                .filter_map(|kulcs| szakasz.get(kulcs))
                .map(str::trim)
                .find(|ertek| !ertek.is_empty())
                .map(|ertek| ertek.eq_ignore_ascii_case("Hidden Folders"))
        })
        .unwrap_or(false)
}

fn picasa_ini_rejtett_mappa(mappa: &Path) -> bool {
    ini_dokumentum(mappa)
        .as_ref()
        .is_some_and(doc_rejtett_mappa)
}

fn most_ns() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}

fn ini_ujjlenyomat(mappak: &[Mappa], elozo: &Ujjlenyomat) -> Ujjlenyomat {
    let mut uj = Ujjlenyomat::new();
    for mappa in mappak {
        let elerheto = mappa.ut.is_dir();
        for ut in INI_NEVEK.iter().map(|nev| mappa.ut.join(nev)) {
            let adat = if elerheto {
                std::fs::metadata(&ut)
                    .ok()
                    .map(|a| (pr_scan::modositasi_ido_ns(&a), a.len()))
            } else {
                // leválasztott meghajtó: az ini hiánya nem változás
                elozo.get(&ut).copied()
            };
            if let Some(adat) = adat {
                uj.insert(ut, adat);
            }
        }
    }
    uj
}

/// Összeállítja az albumlistát a háttérből kapott indexelt és `.picasa.ini` adatokból.
pub(crate) fn albumlista_beolvas(
    mappak: &[Mappa],
    index_adatok: Option<&[IndexAlbumMappaAdat]>,
    index_sorrend: Option<&[PathBuf]>,
    most_ns: u128,
) -> AlbumLista {
    let tartalek;
    let forras = match index_adatok {
        Some(adatok) => adatok,
        None => {
            tartalek = album_mappa_adatok_mappakbol(mappak);
            &tartalek
        }
    };
    let rejtettek = forras
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .filter(|foto| foto.rejtett)
        .map(|foto| foto.ut.clone())
        .collect();
    let atalakitott: Vec<AlbumMappaAdat> = forras
        .iter()
        .map(|mappa| AlbumMappaAdat {
            albumok: mappa
                .albumok
                .iter()
                .map(|a| AlbumDefinicio::uj(&a.token, a.nev.as_deref()))
                .collect(),
            fotok: mappa
                .fotok
                .iter()
                .map(|f| AlbumFotoAdat {
                    ut: f.ut.clone(),
                    modositva_ns: f.modositva_ns,
                    felvetel_mp: f.felvetel_mp,
                    kezi_datum_mp: f.kezi_datum_mp,
                    csillagos: f.csillagos,
                    album_tokenek: f.album_tokenek.clone(),
                    albumorder: f.albumorder.clone(),
                })
                .collect(),
        })
        .collect();
    let lista = match index_sorrend {
        Some(sorrend) => albumlista::osszeallit_index_sorrenddel(&atalakitott, most_ns, sorrend),
        None => albumlista::osszeallit(&atalakitott, most_ns),
    };
    lista.rejtettekkel(rejtettek)
}

#[cfg(test)]
#[path = "albumok_olvasas_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "albumok_olvasas_664_tesztek.rs"]
mod tesztek_664;

#[cfg(test)]
#[path = "albumok_olvasas_772_tesztek.rs"]
mod tesztek_772;

#[cfg(test)]
#[path = "albumok_olvasas_719_tesztek.rs"]
mod tesztek_719;
