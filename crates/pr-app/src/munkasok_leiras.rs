//! A mappafejlécek leírása (#414): olvasás a háttérszálon, a szerkesztett leírás sorosított
//! mentése. A `.picasa.ini`-t csak a `pr-ini` írja, a felület szála nem végez lemezműveletet.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pr_ini::folder_category::{read_folder_category, FOLDER_SECTION};

use super::{Eredmeny, Foto, Mappa, INDEX_FAJL};
use crate::albumok_olvasas::AlbumForras;
use crate::felulet::oldalsav_felulet::gyujtemenyek::kovetes::MappaKategoriak;
use crate::{naplo, prioritas};

/// Kilépéskor ennyit vár a még függő mentések lezárására.
const LEZARASI_VARAKOZAS: Duration = Duration::from_millis(500);

/// A nem üres mappaleírások és a gyűjtemény-besorolások, mappaútvonal szerint. A hívó
/// háttérszál, mert minden mappa `.picasa.ini` fájlját megnyitja.
pub(crate) fn mappa_leirasok_olvas(mappak: &[Mappa], index_ut: Option<&Path>) -> Eredmeny {
    let olvasva = Instant::now();
    let mut leirasok = HashMap::new();
    let mut ertekek = HashMap::new();
    let mut olvasott = HashSet::new();
    let mut hianyzo = Vec::new();
    for mappa in mappak {
        if !olvasott.insert(&mappa.ut) {
            continue;
        }
        let ini_ut = mappa.ut.join(".picasa.ini");
        let Ok(ini) = pr_ini::iras::betolt_vagy_ures(&ini_ut) else {
            hianyzo.push(mappa.ut.clone());
            continue;
        };
        if !mappa.ut.is_dir() || pr_scan::ures_vagy_olvashatatlan(&mappa.ut) {
            // elérhetetlen mappa leírása és besorolása az indexből él tovább (#1021)
            hianyzo.push(mappa.ut.clone());
            continue;
        }
        let leiras = ini
            .section(FOLDER_SECTION)
            .and_then(|szakasz| szakasz.get("description"))
            .filter(|szoveg| !szoveg.is_empty());
        if let Some(szoveg) = leiras {
            leirasok.insert(mappa.ut.clone(), szoveg.to_owned());
        }
        let kategoria = read_folder_category(&ini);
        // a közben elérhetetlenné vált mappa vagy ini besorolása nem tűnik el, csak nem ismert
        if kategoria.is_some() || (mappa.ut.is_dir() && !ini_ut.is_dir()) {
            ertekek.insert(mappa.ut.clone(), kategoria);
        }
    }
    if let Some(index_ut) = index_ut.filter(|_| {
        !hianyzo.is_empty()
            && hianyzo.iter().any(|ut| {
                // csak akkor nyitjuk az indexet, ha van képe a listán maradt mappának
                mappak
                    .iter()
                    .any(|mappa| &mappa.ut == ut && !mappa.fotok.is_empty())
            })
    }) {
        let _sor = crate::index_sor::sorra_var(index_ut);
        if let Ok(index) = pr_index::Index::megnyit(index_ut) {
            if let Ok(tarolt) = index.mappa_leirasok() {
                for ut in hianyzo {
                    if let Some((leiras, kategoria)) = tarolt.get(&ut) {
                        if let Some(szoveg) = leiras {
                            leirasok.insert(ut.clone(), szoveg.clone());
                        }
                        ertekek.insert(ut, kategoria.clone());
                    }
                }
            }
        }
    }
    Eredmeny::MappaLeirasok {
        leirasok,
        kategoriak: MappaKategoriak { olvasva, ertekek },
    }
}

/// A most nem elérhető mappák a képtárból, háttérszálon mérve (#1021): a leválasztott
/// gyökér, a hiányzó vagy nem listázható mappa, és az üresen maradt csatolási pont,
/// amelynek a közvetlen képei csak a visszatartott listában vannak meg. A beágyazott
/// csatolás alatt álló mappa is jelölt, ha egy őse üres csatolási pont; a nem
/// listázható ős önmagában nem jelöli a részfát. A
/// közönséges, olvasható üres mappa kép nélkül nem kerül a listára, ezért nem jelölt.
/// A PicasaPy `offline` jelölése.
pub(crate) fn elerhetetlen_mappak(mappak: &[Mappa]) -> HashSet<PathBuf> {
    elerhetetlen_mappak_olvasoval(mappak, &pr_scan::elso_bejegyzes)
}

/// Az [`elerhetetlen_mappak`] cserélhető mappaolvasóval.
fn elerhetetlen_mappak_olvasoval(
    mappak: &[Mappa],
    olvaso: &dyn Fn(&Path) -> pr_scan::ElsoBejegyzes,
) -> HashSet<PathBuf> {
    // az ősök vizsgálata gyorsítótárazott: közös ős vizsgálata körönként egyszer fut
    let mut os_gyorsitar: HashMap<PathBuf, bool> = HashMap::new();
    mappak
        .iter()
        .filter(|mappa| !mappa.fotok.is_empty())
        .filter(|mappa| {
            !mappa.ut.is_dir()
                || pr_scan::ures_vagy_olvashatatlan_olvasoval(&mappa.ut, olvaso)
                || mappa.ut.ancestors().skip(1).any(|os| {
                    *os_gyorsitar
                        .entry(os.to_path_buf())
                        .or_insert_with(|| pr_scan::ures_csatolasi_pont_olvasoval(os, olvaso))
                })
        })
        .map(|mappa| mappa.ut.clone())
        .collect()
}

/// Az induló listát az indexből visszavett lecsatolt mappákkal egészíti ki, útvonal szerint
/// rendezve (#1021).
pub(super) fn indexbol_kiegeszitve(
    mappak: Vec<Mappa>,
    gyorstar: &Path,
    jeloltek: &[String],
    kizart: &[String],
) -> Vec<Mappa> {
    let megtartott = indexbol_megtartott_mappak(gyorstar, jeloltek, kizart, &mappak);
    let mut egyutt = mappak;
    egyutt.extend(megtartott);
    egyutt.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    egyutt
}

/// Induláskor az indexből visszavett mappák (#1021): a bejárás nem találta őket, de a
/// figyelt gyökere lecsatolva áll, vagy egy fölötte álló mappa üres csatolási pont, illetve nem
/// listázható. A képeikkel együtt kerülnek az induló listára, így jelölve látszanak, és
/// az indexfrissítés sem törli őket, ahogy a PicasaPy `offline` jelölése tartja meg őket.
/// A ténylegesen törölt mappa, amelynek az ősei elérhetők, nem kerül vissza.
/// Háttérszálon hívandó: az indexet olvassa.
pub(crate) fn indexbol_megtartott_mappak(
    gyorstar: &Path,
    jeloltek: &[String],
    kizart: &[String],
    talalt: &[Mappa],
) -> Vec<Mappa> {
    let index_ut = gyorstar.join(INDEX_FAJL);
    if !index_ut.exists() {
        return Vec::new();
    }
    let _sor = crate::index_sor::sorra_var(&index_ut);
    let Ok(index) = pr_index::Index::megnyit(&index_ut) else {
        return Vec::new();
    };
    let Ok(sorok) = index.mappak() else {
        return Vec::new();
    };
    let gyokerek: Vec<PathBuf> = jeloltek.iter().map(PathBuf::from).collect();
    let szabaly =
        pr_scan::Lathatosag::uj(gyokerek.iter().cloned(), kizart.iter().map(PathBuf::from));
    let talalt_utak: HashSet<&Path> = talalt.iter().map(|mappa| mappa.ut.as_path()).collect();
    let mut megtartott = Vec::new();
    for sor in sorok {
        if sor.kep_db == 0
            || talalt_utak.contains(sor.ut.as_path())
            || !gyokerek.iter().any(|gyoker| sor.ut.starts_with(gyoker))
            || !szabaly.latszik(&sor.ut)
            || !levalasztott_os(&sor.ut, &gyokerek)
        {
            continue;
        }
        let Ok(kepek) = index.kepek(&sor.ut) else {
            continue;
        };
        if kepek.is_empty() {
            continue;
        }
        let mappa = Mappa {
            nev: sor.nev,
            fotok: kepek
                .into_iter()
                .map(|kep| Foto {
                    ut: kep.ut,
                    meret: kep.meret,
                    mtime_ns: kep.mtime_ns,
                })
                .collect(),
            ut: sor.ut,
        };
        megtartott.push(mappa);
    }
    megtartott
}

/// Igaz, ha a mappa egy lecsatolt figyelt gyökér alatt áll, vagy maga nem elérhető
/// (#1021). Az ős csatolási pontja nem tart meg: a PicasaPy a mappát magát vizsgálja. A
/// gyökér üresen maradt csatolási pontként is visszatart, a szülőjével azonos eszközön is.
/// A hiányzó gyökér akkor is visszatart, ha a szülője nem üres, ahogy a PicasaPy gyökér
/// szabálya: a levált meghajtó szülője nem üres. Az átnevezett gyökeret a `gyoker_kovetes`
/// még a bejárás előtt az új nevére írja át.
fn levalasztott_os(ut: &Path, gyokerek: &[PathBuf]) -> bool {
    ut.ancestors().any(|os| {
        let gyoker_baja = gyokerek.iter().any(|gyoker| gyoker == os)
            && (pr_scan::ures_vagy_olvashatatlan(os) || !os.is_dir());
        gyoker_baja || (os == ut && pr_scan::levalasztottnak_latszik(os))
    })
}

/// Az eltűnt figyelt gyökerek, háttérszálon mérve (#1261): csak a gyökér maga
/// számít, ahogy a PicasaPy szinkronja nézi (`not root_path.is_dir()`,
/// scanner/walker.py), ezért az elérhetetlen almappa önmagában nem jelzi, a
/// soha nem indexelt gyökér viszont igen. Az üres csatolási pont könyvtár,
/// tehát nem eltűnt.
pub(crate) fn eltunt_figyelt_gyokerek(gyokerek: &[String]) -> Vec<PathBuf> {
    let mut eltunt: Vec<PathBuf> = Vec::new();
    for gyoker in gyokerek {
        let ut = PathBuf::from(gyoker);
        if !gyoker.is_empty() && !ut.is_dir() && !eltunt.contains(&ut) {
            eltunt.push(ut);
        }
    }
    eltunt
}

/// Az eltűnt gyökerek hibasávja szövege a PicasaPy mondatával (#1261).
pub(crate) fn eltunt_gyokerek_szovege(gyokerek: &[PathBuf]) -> String {
    gyokerek
        .iter()
        .map(|gyoker| {
            format!(
                "{0}: A szkennelendő gyökér nem létezik: {0}",
                gyoker.display()
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// A figyelő elérhetetlen mérés legfeljebb tíz másodpercenként fut, és csak változásnál
/// ad üzenetet (#1021). Az első mérés mindig üzen: az induláskor küldött jelölés így nem
/// ragadhat be, ha a mappa a figyelő első mérése előtt visszatér.
#[derive(Default)]
pub(crate) struct ElerhetetlenFigyelo {
    utolso_meres: Option<Instant>,
    lista: Option<HashSet<PathBuf>>,
    gyokerek: Vec<String>,
    eltunt_utolso_meres: Option<Instant>,
    eltunt_lista: Option<Vec<PathBuf>>,
    /// Egyszer már hiányzónak mért, de még meg nem erősített gyökerek.
    eltunt_jelolt: Vec<PathBuf>,
}

impl ElerhetetlenFigyelo {
    pub(crate) fn uj() -> Self {
        Self::default()
    }

    /// A figyelt gyökerek friss listája a következő méréshez (#1261); a hívó
    /// háttérszál, a beállítások olvasása is ott történik.
    pub(crate) fn gyokerek_beallit(&mut self, gyokerek: Vec<String>) {
        self.gyokerek = gyokerek;
    }

    /// Az újonnan eltűnt figyelt gyökerek, legfeljebb tíz másodpercenként
    /// mérve (#1261). Az első mérés csak rögzíti az állapotot, mert az
    /// induláskori mérést a felület már megkapta; utána csak változás
    /// ad üzenetet, üres listával is, ha a gyökér visszatért. Az új eltűnést a következő
    /// lépés mérése erősíti meg: közben a figyelő követi az átnevezett mappát, és a régi
    /// neve kikerül a figyeltek közül.
    pub(crate) fn eltunt_frissites(&mut self, most: Instant) -> Option<Vec<PathBuf>> {
        if self.eltunt_jelolt.is_empty()
            && self
                .eltunt_utolso_meres
                .is_some_and(|utolso| most.duration_since(utolso) < Duration::from_secs(10))
        {
            return None;
        }
        self.eltunt_utolso_meres = Some(most);
        let uj = eltunt_figyelt_gyokerek(&self.gyokerek);
        let Some(regi) = self.eltunt_lista.clone() else {
            self.eltunt_lista = Some(uj);
            return None;
        };
        let ujak: Vec<PathBuf> = uj.iter().filter(|ut| !regi.contains(ut)).cloned().collect();
        let jelolt = std::mem::take(&mut self.eltunt_jelolt);
        if ujak.iter().any(|ut| !jelolt.contains(ut)) {
            self.eltunt_jelolt = ujak;
            return None;
        }
        let valtozott = regi != uj;
        self.eltunt_lista = Some(uj.clone());
        // új eltűnésnél a sáv minden hiányzó gyökeret felsorol, ahogy a PicasaPy szinkronja
        valtozott.then_some(if ujak.is_empty() { ujak } else { uj })
    }

    pub(crate) fn frissites(
        &mut self,
        mappak: &[Mappa],
        most: Instant,
    ) -> Option<HashSet<PathBuf>> {
        if self
            .utolso_meres
            .is_some_and(|utolso| most.duration_since(utolso) < Duration::from_secs(10))
        {
            return None;
        }
        self.utolso_meres = Some(most);
        let uj = elerhetetlen_mappak(mappak);
        (self.lista.as_ref() != Some(&uj)).then(|| {
            self.lista = Some(uj.clone());
            uj
        })
    }
}

/// A figyelő egy lépése után, ha a képek vagy az ini-fájlok változtak: a csillagok, a mappák
/// leírása és besorolása, majd az albumlista. Minden figyelő ezt küldi, így a más programmal
/// módosított ini a figyelt mappákban is látszik (#904). `None`, ha a fogadó már leállt.
pub(super) fn albumfrissites_kuldese(
    albumok: Option<&mut AlbumForras>,
    elerhetetlen: &mut ElerhetetlenFigyelo,
    mappak: &[Mappa],
    valtozott: bool,
    ki: &Sender<Eredmeny>,
) -> Option<()> {
    // az eltűnt gyökerek mérése megelőzi az első üzenetet: aki arra vár, annak a későbbi
    // törlése már nem kerülhet az első, csak rögzítő mérésbe (#1261)
    let eltunt = elerhetetlen.eltunt_frissites(Instant::now());
    // a jelölés a meghajtó visszatérésekor magától eltűnik, képváltozás nélkül is (#1021)
    if let Some(lista) = elerhetetlen.frissites(mappak, Instant::now()) {
        ki.send(Eredmeny::ElerhetetlenMappak(lista)).ok()?;
    }
    // az eltűnt figyelt gyökér külön eredményben megy a felületre (#1261)
    if let Some(ujak) = eltunt {
        if !ujak.is_empty() {
            ki.send(Eredmeny::EltuntFigyeltGyokerek(ujak)).ok()?;
        }
    }
    let Some(forras) = albumok else {
        return Some(());
    };
    let Some(lista) = forras.frissites(mappak, valtozott) else {
        return Some(());
    };
    let index_frissult = forras.utolso_index_frissult();
    let kepek = forras.csillagos_kepek();
    ki.send(Eredmeny::Csillagok { kepek }).ok()?;
    ki.send(mappa_leirasok_olvas(mappak, Some(forras.index_ut())))
        .ok()?;
    if index_frissult && forras.olvasatlan_potlas_jelentendo() {
        let olvasatlan = forras.indulo_olvasatlan().clone();
        ki.send(Eredmeny::OlvasatlanMappak(olvasatlan)).ok()?;
    }
    // a frissítés közben lekérdezett mappasorok mennek tovább, újabb teljes lekérdezés nélkül
    if let Some(sorok) = index_frissult
        .then(|| forras.utolso_mappa_sorok())
        .flatten()
    {
        ki.send(Eredmeny::MappaDatumok(sorok)).ok()?;
    }
    let eredmeny = if index_frissult {
        Eredmeny::AlbumAdat(lista, None)
    } else {
        Eredmeny::AlbumAdatIndexNelkul(lista)
    };
    ki.send(eredmeny).ok()
}

enum LeirasUzenet {
    Ment(PathBuf, String),
    /// Nyugtát küld, ha az addig sorba állított mentések mind lefutottak.
    Szinkron(Sender<()>),
}

/// Sorosított háttérszálon író mappaleírás-mentő; az eredményt `MappaLeirasMentve` üzenet hozza.
pub(crate) struct LeirasIro {
    ki: Sender<LeirasUzenet>,
    fuggoben: Arc<AtomicUsize>,
}

impl LeirasIro {
    pub(crate) fn indit(eredmeny_ki: Sender<Eredmeny>) -> Self {
        let (ki, be) = mpsc::channel::<LeirasUzenet>();
        std::thread::spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            for uzenet in be {
                match uzenet {
                    LeirasUzenet::Ment(mappa, szoveg) => {
                        let eredmeny = pr_ini::iras::mappa_leiras_ir(&mappa, &szoveg)
                            .map_err(|hiba| hiba.to_string());
                        let _ = eredmeny_ki.send(Eredmeny::MappaLeirasMentve { mappa, eredmeny });
                    }
                    LeirasUzenet::Szinkron(nyugta) => {
                        let _ = nyugta.send(());
                    }
                }
            }
        });
        Self {
            ki,
            fuggoben: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Sorba állítja a leírás mentését; a lemezt a háttérszál írja.
    pub(crate) fn ment(&self, mappa: PathBuf, szoveg: String) {
        self.fuggoben.fetch_add(1, Ordering::SeqCst);
        if self.ki.send(LeirasUzenet::Ment(mappa, szoveg)).is_err() {
            self.fuggoben.fetch_sub(1, Ordering::SeqCst);
            naplo("a mappaleiras-mento szal leallt");
        }
    }

    /// A felület szála jelzi, hogy egy mentés eredményét feldolgozta.
    pub(crate) fn befejezve(&self) {
        let _ = self
            .fuggoben
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |ertek| {
                Some(ertek.saturating_sub(1))
            });
    }

    #[cfg(test)]
    pub(crate) fn var_e(&self) -> bool {
        self.fuggoben.load(Ordering::SeqCst) > 0
    }
}

impl Drop for LeirasIro {
    /// Kilépéskor a függő mentéseket még kiírja, hogy a gyors Enter és bezárás ne vesszen el.
    fn drop(&mut self) {
        if self.fuggoben.load(Ordering::SeqCst) == 0 {
            return;
        }
        let (nyugta_ki, nyugta_be) = mpsc::channel();
        if self.ki.send(LeirasUzenet::Szinkron(nyugta_ki)).is_ok() {
            let _ = nyugta_be.recv_timeout(LEZARASI_VARAKOZAS);
        }
    }
}

#[cfg(test)]
#[path = "munkasok_leiras_elerhetetlen_tesztek.rs"]
mod elerhetetlen_1021_tesztek;
