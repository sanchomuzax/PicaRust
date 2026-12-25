//! A Duplikátum-kereső háttérszálai (#630): hatókör, gyorstár, bélyegképek és feloldás, a
//! PicasaPy `app/dedup_controller.py` munkás-oldala. A felület szála ide nem nyúl.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pr_index::duplikatum_gyorsitar::HashKulcs;
use pr_index::Index;
use pr_scan::fajltipusok::{media_fajta, Fajta};
use pr_scan::{Foto, Mappa};
use pr_thumbs::belyegkep::{self, Pixelek};
use pr_thumbs::dhash::compute_dhash;

use crate::belyeg_szerkesztes::{belyegkep_szerkesztve, Szerkesztesek};
use crate::duplikatum::{
    athelyezes_duplikatumok_mappaba, keres_duplikatumokat, HasonloCsoport, KeresesFazis,
    PontosCsoport, ALAP_PHASH_KUSZOB, DUPLIKATUMOK_ALMAPPA,
};
use crate::felulet::konyvtar_valtozas::KizarasSzuro;
use crate::lomtar::kep_kukaba_kerdezzel;
use crate::munkasok::{figyelt_gyokerek, picasa_gyorskulcs, INDEX_FAJL};

const HASH_FLUSHLIMIT: usize = 200;
const HALADAS_KOZ: Duration = Duration::from_millis(60);

/// Egy mappa mai saját képei; az üres lista azt jelenti, hogy a mappában nem maradt kép.
pub(crate) type FrissMappa = (PathBuf, Vec<Mappa>);

pub(super) struct KepAdat {
    pub(super) ut: PathBuf,
    pub(super) mtime_ns: i128,
    pub(super) meret: u64,
}

pub(super) enum HatterUzenet {
    Haladas {
        generacio: u64,
        fazis: KeresesFazis,
        kesz: usize,
        osszes: usize,
    },
    KeresesKesz {
        generacio: u64,
        pontos: Vec<PontosCsoport>,
        hasonlo: Vec<HasonloCsoport>,
        megszakitva: bool,
        hiba: Option<String>,
        belyegek: HashMap<PathBuf, Pixelek>,
    },
    Belyegek {
        generacio: u64,
        belyegek: HashMap<PathBuf, Pixelek>,
    },
    VeglegesTorlesKerdes {
        valasz: Sender<bool>,
    },
    MuveletKesz {
        feloldott: HashSet<PathBuf>,
        hibak: Vec<String>,
        frissek: Vec<FrissMappa>,
    },
}

pub(super) struct MuveletMunka {
    pub(super) megtartando: PathBuf,
    pub(super) torlendok: Vec<PathBuf>,
    pub(super) kukaba: bool,
    pub(super) teszt_kuka: Option<PathBuf>,
    pub(super) gyorstar: Option<PathBuf>,
    pub(super) kuldo: Sender<HatterUzenet>,
}

pub(super) enum HatokorCel {
    Kijeloles(Vec<KepAdat>),
    Mappa(PathBuf, Vec<KepAdat>),
    TeljesKonyvtar(Vec<KepAdat>),
}

/// A hatókör képei. Megnyitott indexnél az üres válasz is válasz: a főablak listája a rejtett
/// mappák képeit is tartalmazza, ezért az csak index nélkül használható.
fn kepek_lekerese(
    cel: HatokorCel,
    rejtettek: bool,
    kizaras: Option<&KizarasSzuro>,
    index: Option<&Index>,
) -> Result<Vec<KepAdat>, String> {
    let atalakit = |lista: Vec<pr_index::KepSor>| -> Vec<KepAdat> {
        lista
            .into_iter()
            .map(|k| KepAdat {
                ut: k.ut,
                mtime_ns: k.mtime_ns,
                meret: k.meret,
            })
            .collect()
    };
    let mut kepek = match cel {
        HatokorCel::Kijeloles(kepek) => kepek,
        HatokorCel::Mappa(mappa, tartalek) => {
            if let Some(idx) = index {
                atalakit(
                    idx.kepek_mappa_alatt(&mappa, rejtettek)
                        .map_err(|h| h.to_string())?,
                )
            } else {
                tartalek
                    .into_iter()
                    .filter(|k| k.ut.parent().is_some_and(|p| p.starts_with(&mappa)))
                    .collect()
            }
        }
        HatokorCel::TeljesKonyvtar(tartalek) => {
            if let Some(idx) = index {
                atalakit(idx.osszes_kep(rejtettek).map_err(|h| h.to_string())?)
            } else {
                tartalek
            }
        }
    };
    if let Some(szuro) = kizaras {
        kepek.retain(|kep| !kep.ut.parent().is_some_and(|p| szuro.erinti(p)));
    }
    Ok(kepek)
}

/// A gyorstárak kulcsa a lemez mai állapota, nem az index régi adata (PicasaPy
/// `_fajl_azonossagok`); elérhetetlen fájlnál marad a rekord értéke.
fn friss_azonossagok(kepek: Vec<KepAdat>) -> Vec<KepAdat> {
    kepek
        .into_iter()
        .map(|kep| match std::fs::metadata(&kep.ut) {
            Ok(adat) => KepAdat {
                mtime_ns: pr_scan::modositasi_ido_ns(&adat),
                meret: adat.len(),
                ..kep
            },
            Err(_) => kep,
        })
        .collect()
}

struct GyorstarFolyamat {
    index: Option<Index>,
    kulcsok: HashMap<PathBuf, (i128, u64)>,
    elozetes_dhash: HashMap<PathBuf, u64>,
    elozetes_gyorskulcs: HashMap<PathBuf, u64>,
    uj_dhash: Vec<(HashKulcs, u64)>,
    uj_gyorskulcs: Vec<(HashKulcs, u64)>,
}

impl GyorstarFolyamat {
    fn urit(&mut self) -> Vec<String> {
        let mut hibak = Vec::new();
        let Some(idx) = self.index.as_mut() else {
            return hibak;
        };
        if !self.uj_dhash.is_empty() {
            let k = std::mem::take(&mut self.uj_dhash);
            if let Err(hiba) = idx.dhashek_mentese(&k) {
                hibak.push(format!("a lenyomatok mentése sikertelen: {hiba}"));
            }
        }
        if !self.uj_gyorskulcs.is_empty() {
            let k = std::mem::take(&mut self.uj_gyorskulcs);
            if let Err(hiba) = idx.gyorskulcsok_mentese(&k) {
                hibak.push(format!("a gyorskulcsok mentése sikertelen: {hiba}"));
            }
        }
        hibak
    }

    fn urit_naplozva(&mut self) {
        for hiba in self.urit() {
            crate::naplo(&hiba);
        }
    }

    fn dhash(&mut self, ut: &Path) -> Option<u64> {
        if let Some(&ertek) = self.elozetes_dhash.get(ut) {
            return Some(ertek);
        }
        let Some(ertek) = compute_dhash(ut) else {
            if media_fajta(ut) == Some(Fajta::Nyers) && std::fs::File::open(ut).is_ok() {
                crate::naplo(&format!(
                    "a hasonló képek kereséséből kimaradt a nyers fájl, mert nem olvasható belőle előnézet: {}",
                    ut.display()
                ));
            }
            return None;
        };
        if let Some(&(mtime_ns, meret)) = self.kulcsok.get(ut) {
            self.uj_dhash
                .push(((ut.to_path_buf(), mtime_ns, meret), ertek));
            if self.uj_dhash.len() >= HASH_FLUSHLIMIT {
                self.urit_naplozva();
            }
        }
        Some(ertek)
    }

    fn gyorskulcs(&mut self, ut: &Path) -> Option<u64> {
        if let Some(&ertek) = self.elozetes_gyorskulcs.get(ut) {
            return Some(ertek);
        }
        let ertek = picasa_gyorskulcs(ut)?;
        if let Some(&(mtime_ns, meret)) = self.kulcsok.get(ut) {
            self.uj_gyorskulcs
                .push(((ut.to_path_buf(), mtime_ns, meret), ertek));
            if self.uj_gyorskulcs.len() >= HASH_FLUSHLIMIT {
                self.urit_naplozva();
            }
        }
        Some(ertek)
    }
}

/// A találatok bélyegképei; `None`, ha közben megszakították.
#[cfg(test)]
pub(super) fn belyegkepek_keszitese(
    utak: &HashSet<PathBuf>,
    kulcsok: &HashMap<PathBuf, (i128, u64)>,
    gyorstar: Option<&Path>,
    megszakit: impl FnMut() -> bool,
) -> Option<HashMap<PathBuf, Pixelek>> {
    let mut osszes = HashMap::new();
    let teljes = belyegkepek_adagokban(utak, kulcsok, gyorstar, megszakit, |adag| {
        osszes.extend(adag)
    });
    teljes.then_some(osszes)
}

/// A találatok bélyegképei adagokban, a kapott sorrendben; `false`, ha megszakították.
pub(super) fn belyegkepek_adagokban<'a>(
    utak: impl IntoIterator<Item = &'a PathBuf>,
    kulcsok: &HashMap<PathBuf, (i128, u64)>,
    gyorstar: Option<&Path>,
    mut megszakit: impl FnMut() -> bool,
    mut adag: impl FnMut(HashMap<PathBuf, Pixelek>),
) -> bool {
    let mut belyegek = HashMap::new();
    let szerkesztesek = Szerkesztesek::uj();
    for ut in utak {
        if megszakit() {
            if !belyegek.is_empty() {
                adag(belyegek);
            }
            return false;
        }
        let betoltott = match (gyorstar, kulcsok.get(ut)) {
            (Some(g), Some(&(mtime_ns, meret))) => {
                let foto = crate::munkasok::Foto {
                    ut: ut.clone(),
                    mtime_ns,
                    meret,
                };
                let szerkesztes = szerkesztesek.olvas(ut);
                belyegkep_szerkesztve(&foto, g, &szerkesztes, |_| {})
            }
            _ => belyegkep::tajolt_belyegkep(ut),
        };
        if let Ok(px) = betoltott {
            belyegek.insert(ut.clone(), px);
        }
        if belyegek.len() >= 8 {
            adag(std::mem::take(&mut belyegek));
        }
    }
    if !belyegek.is_empty() {
        adag(belyegek);
    }
    true
}

/// A keresés végén is meglévő fájlok csoportjai; a kettőnél kevesebb képre fogyott csoport
/// kiesik. Ez a háttérszál dolga: a felület szála a kész eredményt már nem veti össze a lemezzel.
pub(super) fn letezo_csoportok(
    pontos: Vec<PontosCsoport>,
    hasonlo: Vec<HasonloCsoport>,
) -> (Vec<PontosCsoport>, Vec<HasonloCsoport>) {
    let pontos = pontos
        .into_iter()
        .filter_map(|csoport| {
            let utak = meglevo_utak(csoport.utak)?;
            Some(PontosCsoport { utak, ..csoport })
        })
        .collect();
    let hasonlo = hasonlo
        .into_iter()
        .filter_map(|csoport| {
            let utak = meglevo_utak(csoport.utak)?;
            Some(HasonloCsoport { utak, ..csoport })
        })
        .collect();
    (pontos, hasonlo)
}

/// A csoport ma is meglévő fájljai; `None`, ha kettőnél kevesebb maradt.
fn meglevo_utak(utak: Vec<PathBuf>) -> Option<Vec<PathBuf>> {
    let maradt: Vec<PathBuf> = utak.into_iter().filter(|ut| ut.is_file()).collect();
    (maradt.len() >= 2).then_some(maradt)
}

/// Az összeomló keresés is választ ad: enélkül a folyamatjelző bezárásig futna.
pub(super) fn vedett_kereses(generacio: u64, kuldo: &Sender<HatterUzenet>, kereses: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(kereses)).is_err() {
        crate::naplo("a duplikátumkeresés váratlanul leállt");
        let _ = kuldo.send(HatterUzenet::KeresesKesz {
            generacio,
            pontos: Vec::new(),
            hasonlo: Vec::new(),
            megszakitva: false,
            hiba: Some("A keresés váratlanul leállt.".to_owned()),
            belyegek: HashMap::new(),
        });
    }
}

pub(super) fn vedett_belyegek(munka: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(munka)).is_err() {
        crate::naplo("a bélyegképek készítése váratlanul leállt");
    }
}

/// Az összeomló művelet is választ ad: enélkül a következő művelet soha nem indulna el.
pub(super) fn vedett_muvelet(kuldo: &Sender<HatterUzenet>, muvelet: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(muvelet)).is_err() {
        crate::naplo("a duplikátumok áthelyezése vagy törlése váratlanul leállt");
        let _ = kuldo.send(HatterUzenet::MuveletKesz {
            feloldott: HashSet::new(),
            hibak: vec!["A művelet váratlanul leállt.".to_owned()],
            frissek: Vec::new(),
        });
    }
}

/// A keresés és a kész találat bélyegképei külön állíthatók le: a Mégse csak a keresést állítja
/// meg, a bezárás és az új keresés mindkettőt.
pub(super) struct Leallitok {
    pub(super) kereses: Arc<AtomicBool>,
    pub(super) belyegek: Arc<AtomicBool>,
}

impl From<Arc<AtomicBool>> for Leallitok {
    fn from(kereses: Arc<AtomicBool>) -> Self {
        Self {
            kereses,
            belyegek: Arc::new(AtomicBool::new(false)),
        }
    }
}

#[cfg(test)]
pub(super) fn keres_hatterszalon(
    generacio: u64,
    cel: HatokorCel,
    rejtettek: bool,
    gyorstar: Option<PathBuf>,
    leallitok: impl Into<Leallitok>,
    kuldo: Sender<HatterUzenet>,
) {
    keres_hatterszalon_szurovel(generacio, cel, rejtettek, None, gyorstar, leallitok, kuldo);
}

pub(super) fn keres_hatterszalon_szurovel(
    generacio: u64,
    cel: HatokorCel,
    rejtettek: bool,
    kizaras: Option<KizarasSzuro>,
    gyorstar: Option<PathBuf>,
    leallitok: impl Into<Leallitok>,
    kuldo: Sender<HatterUzenet>,
) {
    let Leallitok {
        kereses: stop,
        belyegek: belyeg_stop,
    } = leallitok.into();
    let index = match gyorstar.as_deref() {
        Some(g) => match Index::megnyit(&g.join(INDEX_FAJL)) {
            Ok(index) => Some(index),
            Err(hiba) => {
                let _ = kuldo.send(HatterUzenet::KeresesKesz {
                    generacio,
                    pontos: Vec::new(),
                    hasonlo: Vec::new(),
                    megszakitva: false,
                    hiba: Some(format!("A duplikátumindex nem nyitható meg: {hiba}")),
                    belyegek: HashMap::new(),
                });
                return;
            }
        },
        None => None,
    };

    let kepek = match kepek_lekerese(cel, rejtettek, kizaras.as_ref(), index.as_ref()) {
        Ok(lista) => friss_azonossagok(lista),
        Err(hiba) => {
            let _ = kuldo.send(HatterUzenet::KeresesKesz {
                generacio,
                pontos: Vec::new(),
                hasonlo: Vec::new(),
                megszakitva: false,
                hiba: Some(hiba),
                belyegek: HashMap::new(),
            });
            return;
        }
    };

    let hash_kulcsok: Vec<HashKulcs> = kepek
        .iter()
        .map(|k| (k.ut.clone(), k.mtime_ns, k.meret))
        .collect();
    let elozetes_dhash = index
        .as_ref()
        .and_then(|idx| idx.dhashek_betoltese(&hash_kulcsok).ok())
        .unwrap_or_default();
    let elozetes_gyorskulcs = index
        .as_ref()
        .and_then(|idx| idx.gyorskulcsok_betoltese(&hash_kulcsok).ok())
        .unwrap_or_default();

    let mut kulcs_terkep = HashMap::with_capacity(kepek.len());
    let mut utak = Vec::with_capacity(kepek.len());
    for k in &kepek {
        kulcs_terkep.insert(k.ut.clone(), (k.mtime_ns, k.meret));
        utak.push(k.ut.clone());
    }

    let cache = RefCell::new(GyorstarFolyamat {
        index,
        kulcsok: kulcs_terkep.clone(),
        elozetes_dhash,
        elozetes_gyorskulcs,
        uj_dhash: Vec::new(),
        uj_gyorskulcs: Vec::new(),
    });

    let mut utolso_kuld = Instant::now() - HALADAS_KOZ;
    let mut utolso_fazis: Option<KeresesFazis> = None;

    let jelentes = keres_duplikatumokat(
        &utak,
        ALAP_PHASH_KUSZOB,
        |fazis, kesz, osszes| {
            if stop.load(Ordering::Relaxed) {
                return true;
            }
            let most = Instant::now();
            if utolso_fazis != Some(fazis)
                || kesz == osszes
                || most.duration_since(utolso_kuld) >= HALADAS_KOZ
            {
                utolso_fazis = Some(fazis);
                utolso_kuld = most;
                let _ = kuldo.send(HatterUzenet::Haladas {
                    generacio,
                    fazis,
                    kesz,
                    osszes,
                });
            }
            stop.load(Ordering::Relaxed)
        },
        || stop.load(Ordering::Relaxed),
        |ut| cache.borrow_mut().dhash(ut),
        |ut| cache.borrow_mut().gyorskulcs(ut),
    );

    cache.borrow_mut().urit_naplozva();

    let megszakitva = jelentes.megszakitva;
    let (pontos, hasonlo) = letezo_csoportok(jelentes.pontos_csoportok, jelentes.hasonlo_csoportok);
    let mut latott = HashSet::new();
    let szukseges: Vec<PathBuf> = pontos
        .iter()
        .flat_map(|g| &g.utak)
        .chain(hasonlo.iter().flat_map(|g| &g.utak))
        .filter(|ut| latott.insert((*ut).clone()))
        .cloned()
        .collect();
    let _ = kuldo.send(HatterUzenet::KeresesKesz {
        generacio,
        pontos,
        hasonlo,
        megszakitva,
        hiba: None,
        belyegek: HashMap::new(),
    });
    if !megszakitva && !szukseges.is_empty() {
        vedett_belyegek(|| {
            belyegkepek_adagokban(
                &szukseges,
                &kulcs_terkep,
                gyorstar.as_deref(),
                || belyeg_stop.load(Ordering::Relaxed),
                |belyegek| {
                    let _ = kuldo.send(HatterUzenet::Belyegek {
                        generacio,
                        belyegek,
                    });
                },
            );
        });
    }
}

/// Az `erintett` mappák mai saját képei, az almappák nélkül (a PicasaPy `resyncOutputFolder`-e).
/// A nem olvasható mappa kimarad, így a korábbi tartalma marad érvényben.
pub(super) fn mappak_ujraolvasasa(
    erintett: &BTreeSet<PathBuf>,
    kizart: &[PathBuf],
) -> Vec<FrissMappa> {
    erintett
        .iter()
        .filter(|mappa| std::fs::read_dir(mappa).is_ok())
        .map(|mappa| {
            let mut kihagyando = kizart.to_vec();
            kihagyando.extend(pr_scan::almappak(mappa));
            let kepek = pr_scan::fa_beolvas_kizarasokkal(mappa, &kihagyando);
            (mappa.clone(), kepek)
        })
        .collect()
}

/// A `frissek` mappáit lecseréli a képtárban, a többi változatlan.
pub(crate) fn mappak_csereje(regiek: &[Mappa], frissek: &[FrissMappa]) -> Vec<Mappa> {
    let cserelt: HashSet<&Path> = frissek.iter().map(|(ut, _)| ut.as_path()).collect();
    let mut mappak: Vec<Mappa> = regiek
        .iter()
        .filter(|mappa| !cserelt.contains(mappa.ut.as_path()))
        .cloned()
        .chain(frissek.iter().flat_map(|(_, uj)| uj.iter().cloned()))
        .collect();
    mappak.sort_by(|a, b| a.ut.cmp(&b.ut));
    mappak
}

/// Az index mai tartalmában csak az érintett mappákat cseréli le.
fn indexet_frissit(gyorstar: &Path, frissek: &[FrissMappa]) -> Result<(), pr_index::Hiba> {
    let index_ut = gyorstar.join(INDEX_FAJL);
    let _sor = crate::index_sor::sorra_var(&index_ut);
    let mut index = Index::megnyit(&index_ut)?;
    let mut kepek: HashMap<PathBuf, Vec<Foto>> = HashMap::new();
    for kep in index.osszes_kep(true)? {
        kepek.entry(kep.mappa).or_default().push(Foto {
            ut: kep.ut,
            meret: kep.meret,
            mtime_ns: kep.mtime_ns,
        });
    }
    let regiek: Vec<Mappa> = index
        .mappak()?
        .into_iter()
        .map(|sor| Mappa {
            fotok: kepek.remove(&sor.ut).unwrap_or_default(),
            ut: sor.ut,
            nev: sor.nev,
        })
        .collect();
    index.frissit(&mappak_csereje(&regiek, frissek))?;
    Ok(())
}

/// Hibát ad, ha a két út ugyanarra a lemezen levő fájlra mutat (mappalink, betűváltás). A bejárás
/// a mappalinkeket is követi, így egy fájl kétszer is a csoportba kerülhet; ilyenkor a "másolat"
/// törlése az egyetlen példányt vinné el. Feloldhatatlan útnál is hiba: bizonytalanul nem törlünk.
fn kulon_fajlok(megtartando: &Path, torlendo: &Path) -> Result<(), String> {
    match (megtartando.canonicalize(), torlendo.canonicalize()) {
        (Ok(egyik), Ok(masik)) if egyik != masik => Ok(()),
        (Ok(_), Ok(_)) => Err(format!(
            "Ez maga a megtartandó fájl, más útvonalon elérve, ezért a helyén maradt: {}",
            torlendo.display()
        )),
        (Err(hiba), _) | (_, Err(hiba)) => Err(format!(
            "Nem ellenőrizhető, hogy valóban másolat-e, ezért a helyén maradt: {} ({hiba})",
            torlendo.display()
        )),
    }
}

/// Igaz, ha a kép igazoltan átkerült: a forrás eltűnt, a célfájl megvan. Leszakadt
/// meghajtónál a cél sem látszik, így a kép a listában marad.
pub(super) fn igazoltan_atkerult(ut: &Path, kukaba: bool) -> bool {
    let cel = ut
        .parent()
        .zip(ut.file_name())
        .map(|(szulo, nev)| szulo.join(DUPLIKATUMOK_ALMAPPA).join(nev));
    !kukaba && !ut.is_file() && cel.as_deref().is_some_and(Path::is_file)
}

pub(super) fn muvelet_hatterszalon(munka: MuveletMunka) {
    let MuveletMunka {
        megtartando,
        torlendok,
        kukaba,
        teszt_kuka,
        gyorstar,
        kuldo,
    } = munka;
    let mut feloldott = HashSet::new();
    let mut hibak = Vec::new();
    let mut erintett = BTreeSet::new();

    if megtartando.is_file() {
        for ut in torlendok {
            if !megtartando.is_file() {
                hibak.push(format!(
                    "A megtartandó fájl eltűnt, a további képek helyben maradtak: {}",
                    megtartando.display()
                ));
                break;
            }
            // a PicasaPy `move_photo` és a kukába törlés is hibát ad, a kép a listában marad
            if !ut.is_file() {
                hibak.push(format!("A fájl nem létezik: {}", ut.display()));
                continue;
            }
            if let Err(hiba) = kulon_fajlok(&megtartando, &ut) {
                hibak.push(hiba);
                continue;
            }
            let eredmeny = if kukaba {
                let kuldo_kerdes = kuldo.clone();
                match kep_kukaba_kerdezzel(&ut, teszt_kuka.as_deref(), |_| {
                    let (valasz_ki, valasz_be) = std::sync::mpsc::channel();
                    if kuldo_kerdes
                        .send(HatterUzenet::VeglegesTorlesKerdes { valasz: valasz_ki })
                        .is_err()
                    {
                        return false;
                    }
                    valasz_be.recv().unwrap_or(false)
                }) {
                    Ok(Some(kukazott)) => Some(Ok({
                        hibak.extend(kukazott.utolagos_hiba);
                        None
                    })),
                    Ok(None) => None,
                    Err(hiba) => Some(Err(hiba)),
                }
            } else {
                Some(athelyezes_duplikatumok_mappaba(&ut).map(Some))
            };
            let Some(eredmeny) = eredmeny else {
                continue;
            };
            match eredmeny {
                Ok(cel) => {
                    let mappak = [Some(ut.as_path()), cel.as_deref()];
                    erintett.extend(
                        mappak
                            .into_iter()
                            .flatten()
                            .filter_map(Path::parent)
                            .map(Path::to_path_buf),
                    );
                    feloldott.insert(ut);
                }
                Err(hiba) => {
                    // félig sikerült áthelyezés: a kép már átkerült, csak az adatai nem;
                    // bizonyíték nélkül a kép a listában marad
                    if igazoltan_atkerult(&ut, kukaba) {
                        if let Some(mappa) = ut.parent() {
                            erintett.insert(mappa.to_path_buf());
                            erintett.insert(mappa.join(DUPLIKATUMOK_ALMAPPA));
                        }
                        feloldott.insert(ut);
                    }
                    hibak.push(hiba);
                }
            }
        }
    } else {
        hibak.push(format!(
            "A megtartandó fájl nem található, a csoport változatlan maradt: {}",
            megtartando.display()
        ));
    }

    let kizart: Vec<PathBuf> = gyorstar
        .as_deref()
        .map(|g| {
            let kizart = crate::beallitas_tar::scanlista_beolvas(g).excluded;
            figyelt_gyokerek::kizart_a_sajat_adatmappaval(&kizart, g)
                .into_iter()
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default();
    let frissek = mappak_ujraolvasasa(&erintett, &kizart);
    if let Some(g) = gyorstar.as_deref().filter(|_| !frissek.is_empty()) {
        if let Err(hiba) = indexet_frissit(g, &frissek) {
            crate::naplo(&format!("index-frissítési hiba: {hiba}"));
        }
    }

    let _ = kuldo.send(HatterUzenet::MuveletKesz {
        feloldott,
        hibak,
        frissek,
    });
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use std::process::Command;

    const GYEREK_JEL: &str = "PICARUST_779_MENTES_NAPLO_GYEREK";
    const GYEREK_MAPPA: &str = "PICARUST_779_MENTES_NAPLO_MAPPA";
    const GYEREK_TESZT: &str =
        "duplikatum_felulet::hatter::tesztek::a_mentesi_hiba_naplosort_ad_gyerek";

    struct IdeiglenesMappa(PathBuf);

    impl IdeiglenesMappa {
        fn uj() -> Result<Self, String> {
            let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(2)
                .ok_or("nem található a munkafa gyökere")?;
            let ut = gyoker
                .join(".tmp")
                .join(format!("pr-779-mentes-{}", std::process::id()));
            if ut.exists() {
                std::fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
            }
            std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
            Ok(Self(ut))
        }
    }

    impl Drop for IdeiglenesMappa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_mentesi_hiba_naplosort_ad_gyerek() -> Result<(), String> {
        if std::env::var_os(GYEREK_JEL).is_none() {
            return Ok(());
        }
        let mappa = std::env::var_os(GYEREK_MAPPA)
            .map(PathBuf::from)
            .ok_or("hiányzik a gyermekmappa útvonala")?;
        let index = Index::megnyit(&mappa.join("index.db")).map_err(|h| h.to_string())?;
        let mut folyamat = GyorstarFolyamat {
            index: Some(index),
            kulcsok: HashMap::new(),
            elozetes_dhash: HashMap::new(),
            elozetes_gyorskulcs: HashMap::new(),
            uj_dhash: vec![((PathBuf::from("kep.jpg"), i128::MAX, 1), 7)],
            uj_gyorskulcs: vec![((PathBuf::from("kep.jpg"), i128::MAX, 1), 9)],
        };
        folyamat.urit_naplozva();
        Ok(())
    }

    #[test]
    fn a_mentesi_hiba_naplosort_ad() -> Result<(), String> {
        let mappa = IdeiglenesMappa::uj()?;
        let mappa_ut = mappa.0.clone();
        let exe = std::env::current_exe().map_err(|h| h.to_string())?;
        let kimenet = Command::new(exe)
            .arg(GYEREK_TESZT)
            .arg("--exact")
            .arg("--nocapture")
            .env(GYEREK_JEL, "1")
            .env(GYEREK_MAPPA, &mappa_ut)
            .output()
            .map_err(|h| h.to_string())?;
        let stdout = String::from_utf8_lossy(&kimenet.stdout);
        let stderr = String::from_utf8_lossy(&kimenet.stderr);
        assert!(
            kimenet.status.success() && stdout.contains("1 passed"),
            "a mentési hiba gyerektesztje elbukott:\n{stdout}\n{stderr}"
        );
        let van_naplosor = |minta: &str| {
            stderr.lines().any(|sor| {
                sor.trim_start()
                    .split_once(' ')
                    .is_some_and(|(ido, szoveg)| {
                        ido.parse::<f64>().is_ok() && szoveg.starts_with(minta)
                    })
            })
        };
        assert!(
            van_naplosor("a lenyomatok mentése sikertelen:"),
            "hiányzik a lenyomat-mentési naplósor: {stderr}"
        );
        assert!(
            van_naplosor("a gyorskulcsok mentése sikertelen:"),
            "hiányzik a gyorskulcs-mentési naplósor: {stderr}"
        );
        drop(mappa);
        assert!(!mappa_ut.exists(), "az ideiglenes mappa megmaradt");
        Ok(())
    }
}

#[cfg(test)]
#[path = "duplikatum_hatter_774_tesztek.rs"]
mod tesztek_774;
