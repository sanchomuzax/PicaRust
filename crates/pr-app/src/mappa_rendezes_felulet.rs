//! A Mappa rendezése pontjai (#935): egyszeri parancs, a teljes mappa az
//! indexből rendeződik, a sorrend az ini `priority=` értékei között marad meg.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::mpsc::Sender;
use std::thread::JoinHandle;

use pr_index::kepsorrend::{sort_folder_blocks, sorted_album, szin_adat_hiany, KepSorrendRekord};
use pr_scan::Valtozasok;
use slint::{ComponentHandle, Model};

use super::oldalsav_felulet::OldalsavKezelo;
use super::racs_felulet::FeluletiEsemeny;
use crate::munkasok::{Foto, Mappa};
use crate::{elrendezes, naplo, AppWindow, HelyiMenuAllapot, HibasavAllapot, MenuAllapot};

pub fn tetel_modja(azonosito: &str) -> Option<(&'static str, bool)> {
    Some(match azonosito {
        "folderMenuSortByName" => ("name", true),
        "folderMenuSortByDate" => ("date", true),
        "folderMenuSortBySize" => ("size", true),
        "folderMenuSortByColor" => ("color", true),
        "folderMenuSortByPriority" => ("priority", true),
        "folderMenuSortReverse" => ("reverse", true),
        "menuFolderSortByDate" => ("date", false),
        "menuFolderSortByName" => ("name", false),
        "menuFolderSortBySize" => ("size", false),
        "menuFolderSortReverse" => ("reverse", false),
        _ => return None,
    })
}

struct Bekotes {
    ki: Sender<FeluletiEsemeny>,
    gyorstar: PathBuf,
    oldalsav: Option<Rc<RefCell<OldalsavKezelo>>>,
    szalak: Weak<RefCell<Vec<JoinHandle<()>>>>,
}

/// A mappát rendező munkások kilépéskori bevárója.
pub(crate) struct Orzo {
    szalak: Rc<RefCell<Vec<JoinHandle<()>>>>,
}

impl Drop for Orzo {
    fn drop(&mut self) {
        for szal in std::mem::take(&mut *self.szalak.borrow_mut()) {
            if szal.join().is_err() {
                naplo("a mappa rendező szála váratlanul leállt");
            }
        }
    }
}

thread_local! {
    static BEKOTES: RefCell<Option<Bekotes>> = const { RefCell::new(None) };
}

pub fn bekot(
    ki: Sender<FeluletiEsemeny>,
    gyorstar: PathBuf,
    oldalsav: Option<Rc<RefCell<OldalsavKezelo>>>,
) -> Orzo {
    let szalak = Rc::new(RefCell::new(Vec::new()));
    BEKOTES.with(|b| {
        *b.borrow_mut() = Some(Bekotes {
            ki,
            gyorstar,
            oldalsav,
            szalak: Rc::downgrade(&szalak),
        })
    });
    Orzo { szalak }
}

pub fn indit(app: &AppWindow, mod_ertek: &str, helyi: bool) {
    let Some(mappa) = cel_mappa(app, helyi) else {
        return;
    };
    let mod_ertek = mod_ertek.to_owned();
    szal_indit(mappa, Vec::new(), move |m, s| {
        rendezes_es_iras(m, &mod_ertek, s)
    });
}

/// Az ejtés célja geometriából (#970): célkép, vagy `None` a vége, ahogy a
/// PicasaPy -1 célja. A modell sorait nem kérjük el, az bélyegképet kérne.
pub(crate) fn racs_cel(
    app: &AppWindow,
    allapot: &crate::racsmodell::Allapot,
    x: f32,
    y: f32,
) -> Option<Option<usize>> {
    let ablak = app.window().size().to_logical(app.window().scale_factor());
    let hasab = app
        .get_oldalsav_szelesseg()
        .clamp(240.0, (ablak.width - 240.0).max(240.0));
    let (bal, teto) = (
        hasab + 32.0,
        app.global::<MenuAllapot>().get_magassag() + 61.0,
    );
    let (szel, mag) = (app.get_racs_szelesseg(), app.get_racs_magassag());
    if x < bal || x >= bal + szel || y < teto || y >= teto + mag {
        return None;
    }
    let oszlopok = (szel / (app.get_cella_meret() + 18.0)).floor().max(1.0) as usize;
    let cella_szel = (szel / oszlopok as f32).floor().max(1.0);
    let oszlop = (((x - bal) / cella_szel).floor().max(0.0) as usize).min(oszlopok - 1);
    let ty = y - teto - app.get_gorgetes();
    let kepsor = app.get_racs_sor_magassag();
    let fejlec = allapot.fejlec_magassag();
    let mut teteje = 0.0;
    for (index, sor) in allapot.sorok.iter().enumerate() {
        let sor_mag = elrendezes::sor_magassag_tipus_fejleccel(sor, kepsor, fejlec);
        if ty < teteje {
            // a csoportok közötti üres sáv: a PicasaPy ejtési területe csak a képfolyam
            return None;
        }
        if ty < teteje + sor_mag {
            return match sor {
                elrendezes::SorTipus::Fejlec { .. } => None,
                elrendezes::SorTipus::Kepek { elso, db } => {
                    if oszlop >= *db {
                        Some(None)
                    } else {
                        allapot.foto_a_helyen(elso + oszlop).map(Some)
                    }
                }
            };
        }
        teteje += sor_mag;
        if elrendezes::koz_utana(&allapot.sorok, index) {
            teteje += elrendezes::csoport_koz(fejlec);
        }
    }
    None
}

/// A látható képek útja sorrendben, és közülük a húzottak helye.
pub(crate) fn huzott_helyek(
    allapot: &crate::racsmodell::Allapot,
    huzott: &[PathBuf],
) -> (Vec<PathBuf>, Vec<usize>) {
    let huzott: HashSet<&Path> = huzott.iter().map(PathBuf::as_path).collect();
    let lathato: Vec<PathBuf> = (0..allapot.lathato_db())
        .filter_map(|hely| allapot.foto_a_helyen(hely))
        .filter_map(|id| allapot.fotok.get(id).map(|foto| foto.ut.clone()))
        .collect();
    let helyek = lathato
        .iter()
        .enumerate()
        .filter(|(_, ut)| huzott.contains(ut.as_path()))
        .map(|(hely, _)| hely)
        .collect();
    (lathato, helyek)
}

/// A húzott képre, vagy az összefüggő blokk mögé ejtve a sorrend nem változik, és nem is
/// íródik semmi (PicasaPy `sajatHelyereEjtes`, #5105). A csoport vége (`None`) nem ilyen.
pub(crate) fn sajat_helyere_ejtes(helyek: &[usize], cel: Option<usize>) -> bool {
    let (Some(elso), Some(utolso), Some(cel)) = (helyek.first(), helyek.last(), cel) else {
        return false;
    };
    helyek.contains(&cel) || (utolso - elso + 1 == helyek.len() && cel == utolso + 1)
}

/// Kézi sorrend húzással (#970): a kijelölt blokk a célkép elé, vagy a mappa végére.
pub fn kezi_indit(
    mappa: PathBuf,
    mozgatott: Vec<String>,
    cel: Option<String>,
    lathato: Vec<String>,
) {
    szal_indit(mappa, lathato.clone(), move |m, s| {
        atrendezes_es_iras(m, &mozgatott, cel.as_deref(), &lathato, s)
    });
}

/// A `racs` a rácson látszó képek neve: a még nem indexelt kép is az új helyére kerül.
fn szal_indit(
    mappa: PathBuf,
    racs: Vec<String>,
    munka: impl FnOnce(&Path, &[IndexeltAdat]) -> Result<bool, String> + Send + 'static,
) {
    hatterben("mappa-rendezes", move |ki, gyorstar| {
        // az index, a sorrend és a felület értesítése is a közös sor zárja alatt készül:
        // két gyors rendezésnél a rács így az utoljára kiírt sorrendet kapja (#935)
        let eredmeny = index_sorok(&gyorstar, &mappa).and_then(|sorok| {
            let irt = munka(&mappa, &sorok)?;
            Ok(irt.then(|| ini_sorrendben(&mappa, &racsbeliekkel(&mappa, sorok, &racs))))
        });
        match eredmeny {
            Ok(Some(rendezett)) => drop(ki.send(FeluletiEsemeny::MappaRendezesKesz(rendezett))),
            Ok(None) => {}
            Err(hiba) => {
                let uzenet = hiba_uzenet(&mappa, &hiba);
                naplo(&uzenet);
                let _ = ki.send(FeluletiEsemeny::MappaRendezesHiba(uzenet));
            }
        }
    });
}

/// Az index sorai és a rácson látszó, még nem indexelt képek. Az utóbbinak csak a neve kell:
/// a rács a saját rekordját teszi az új helyre.
fn racsbeliekkel(mappa: &Path, sorok: Vec<IndexeltAdat>, racs: &[String]) -> Vec<IndexeltAdat> {
    let ismert: HashSet<PathBuf> = sorok.iter().map(|sor| sor.ut.clone()).collect();
    let hianyzok = racs
        .iter()
        .map(|nev| mappa.join(nev))
        .filter(|ut| !ismert.contains(ut))
        .map(|ut| IndexeltAdat {
            ut,
            felveteli_datum: None,
            befagyasztott_ido_ns: 0,
            atlagos_szin: None,
            meret: 0,
            mtime_ns: 0,
        });
    sorok.into_iter().chain(hianyzok).collect()
}

/// A rendezés háttérszála a közös indexsor zárja alatt, kilépéskor bevárva.
fn hatterben(nev: &str, munka: impl FnOnce(Sender<FeluletiEsemeny>, PathBuf) + Send + 'static) {
    BEKOTES.with(|bekotes| {
        let bekotes = bekotes.borrow();
        let Some(bekotes) = &*bekotes else { return };
        let (ki, gyorstar, szalak_tarolo) = (
            bekotes.ki.clone(),
            bekotes.gyorstar.clone(),
            bekotes.szalak.clone(),
        );
        let inditas = std::thread::Builder::new()
            .name(nev.to_owned())
            .spawn(move || {
                let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
                let _sor = crate::index_sor::sorra_var(&index_ut);
                munka(ki, gyorstar);
            });
        match inditas {
            Ok(szal) => {
                if let Some(szalak) = szalak_tarolo.upgrade() {
                    szalak.borrow_mut().push(szal);
                } else if szal.join().is_err() {
                    naplo("a rendező szál váratlanul leállt");
                }
            }
            Err(hiba) => naplo(&format!("a rendezés nem indult el: {hiba}")),
        }
    });
}

/// A meghiúsult rendezés szövege a főablak hibasávjába (#935).
pub(crate) fn hiba(app: &AppWindow, uzenet: String) {
    app.global::<HibasavAllapot>().set_szoveg(uzenet.into());
}

/// A rendezés kész (#935): a mappa meglévő rekordjai kapják az új sorrendet, így semmi
/// nem számít újnak, és a betöltés sora is megmarad. Albumban csak a félretett képtár
/// változik, a rács az albumé marad.
pub fn rendezes_kesz(kezelo: &mut super::Kezelo, app: &AppWindow, rendezett: Mappa) {
    let album_nezet = kezelo
        .oldalsav_kezelo
        .borrow()
        .albumok
        .felretett()
        .is_some();
    let mut betoltott = kezelo.teljes_konyvtar();
    if !atrendez(&mut betoltott, &mut kezelo.mappa_sor, &rendezett) {
        return;
    }
    let teljes = kezelo.sorban_allokkal(betoltott.clone());
    if album_nezet {
        kezelo
            .oldalsav_kezelo
            .borrow_mut()
            .albumok
            .konyvtar_valtozott(&betoltott);
        kezelo.kuldd_borito_munkakat();
        kezelo.kereses.borrow_mut().mappak_valtoztak(teljes);
        return;
    }
    let szerkeszto_ut = kezelo.szerkeszto.borrow().kep_id().and_then(|id| {
        kezelo
            .allapot
            .borrow()
            .fotok
            .get(id)
            .map(|foto| foto.ut.clone())
    });
    // a kijelölést a változási út viszi át; lista nem írja felül a horgonyt
    kezelo.konyvtarat_cserel(app, &Valtozasok::default(), teljes, Some(&betoltott));
    kezelo.kijeloles_frissites(app);
    let uj_hely = kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .position(|f| Some(&f.ut) == szerkeszto_ut.as_ref());
    if let Some(uj_id) = uj_hely {
        kezelo
            .szerkeszto
            .borrow_mut()
            .kep_id_frissitese(Some(uj_id));
    }
}

/// A mappa rekordjait a rendezett sorrendbe teszi a betöltött részen és a sorban álló
/// darabokon át. A darabok mérete marad, a sorrendből hiányzó kép a végére kerül.
/// Hamis, ha a mappa egyik helyen sincs.
fn atrendez(
    betoltott: &mut [Mappa],
    sor: &mut VecDeque<super::UtemezettMappa>,
    rendezett: &Mappa,
) -> bool {
    let helyek: HashMap<&Path, usize> = rendezett
        .fotok
        .iter()
        .enumerate()
        .map(|(hely, foto)| (foto.ut.as_path(), hely))
        .collect();
    let mut darabok: Vec<&mut Vec<Foto>> = betoltott
        .iter_mut()
        .chain(sor.iter_mut().map(|utemezett| &mut utemezett.mappa))
        .filter(|mappa| mappa.ut == rendezett.ut)
        .map(|mappa| &mut mappa.fotok)
        .collect();
    let mut fotok: Vec<Foto> = darabok.iter().flat_map(|d| d.iter().cloned()).collect();
    fotok.sort_by_key(|foto| helyek.get(foto.ut.as_path()).copied().unwrap_or(usize::MAX));
    let mut fotok = fotok.into_iter();
    for darab in &mut darabok {
        let db = darab.len();
        **darab = fotok.by_ref().take(db).collect();
    }
    !darabok.is_empty()
}

/// A mappa képei az imént írt ini sorrendjében (#935). A listát az index sorai adják,
/// így a linkelt és a pillanatnyilag olvashatatlan kép is a helyén marad, ahogy a
/// PicasaPy-ban.
fn ini_sorrendben(mappa: &Path, sorok: &[IndexeltAdat]) -> Mappa {
    let mut fotok: Vec<Foto> = sorok
        .iter()
        .map(|sor| Foto {
            ut: sor.ut.clone(),
            meret: sor.meret,
            mtime_ns: sor.mtime_ns,
        })
        .collect();
    pr_scan::kezi_sorrend_ujraolvasva(mappa, &mut fotok);
    Mappa {
        ut: mappa.to_path_buf(),
        nev: mappa
            .file_name()
            .map(|nev| nev.to_string_lossy().into_owned())
            .unwrap_or_default(),
        fotok,
    }
}

pub(crate) fn cel_mappa(app: &AppWindow, helyi: bool) -> Option<PathBuf> {
    if helyi {
        let ut = app.global::<HelyiMenuAllapot>().get_mappa_ut();
        return (!ut.is_empty()).then(|| PathBuf::from(ut.as_str()));
    }
    let aktiv_sor = usize::try_from(app.get_aktiv_mappa())
        .ok()
        .and_then(|sor| app.get_mappak().row_data(sor))
        .map(|elem| (elem.fajta.to_string(), elem.ut.to_string()));
    // album választásakor az oldalsáv kezelője kölcsön alatt áll, ilyenkor a
    // megőrzött mappa nem olvasható, a menü a választás után újra frissül (#1001)
    let megorzott = BEKOTES.with(|bekotes| {
        let bekotes = bekotes.try_borrow().ok()?;
        let oldalsav = bekotes.as_ref().and_then(|b| b.oldalsav.as_ref());
        oldalsav.and_then(|o| {
            o.try_borrow()
                .ok()
                .and_then(|o| o.modell.aktiv_ut().map(str::to_owned))
        })
    });
    cel_valasztas(aktiv_sor, megorzott.as_deref().unwrap_or_default())
}

/// A főmenü célja: az aktív sor, albumban a megőrzött előző mappa (#935).
fn cel_valasztas(aktiv_sor: Option<(String, String)>, megorzott: &str) -> Option<PathBuf> {
    if let Some((fajta, ut)) = aktiv_sor {
        if fajta == "folder" && !ut.is_empty() {
            return Some(PathBuf::from(ut));
        }
    }
    (!megorzott.is_empty()).then(|| PathBuf::from(megorzott))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexeltAdat {
    pub ut: PathBuf,
    pub felveteli_datum: Option<String>,
    pub befagyasztott_ido_ns: i128,
    pub atlagos_szin: Option<i64>,
    pub meret: u64,
    pub mtime_ns: i128,
}

pub(crate) fn index_sorok(gyorstar: &Path, mappa: &Path) -> Result<Vec<IndexeltAdat>, String> {
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    let index = pr_index::Index::megnyit(&index_ut).map_err(|h| h.to_string())?;
    let sorok = index
        .mappa_rendezesi_index(mappa)
        .map_err(|h| h.to_string())?;
    Ok(sorok
        .into_iter()
        .map(|sor| IndexeltAdat {
            ut: sor.ut,
            felveteli_datum: sor.felveteli_datum,
            befagyasztott_ido_ns: sor.befagyasztott_ido_ns,
            atlagos_szin: sor.atlagos_szin,
            meret: sor.meret,
            mtime_ns: sor.mtime_ns,
        })
        .collect())
}

pub fn hiba_uzenet(mappa: &Path, hiba: &str) -> String {
    format!(
        "A mappa sorrendje nem menthető ({}): {hiba}",
        mappa.display()
    )
}

/// A teljes mappa új sorrendje az ini fájlba; üres mappánál hamis.
pub fn rendezes_es_iras(
    mappa: &Path,
    mod_ertek: &str,
    index_sorok: &[IndexeltAdat],
) -> Result<bool, String> {
    let kapcsolo = std::env::var("PICASAPY_TOUCH_PHOTO_MTIME").ok();
    rendezes_es_iras_erintessel(
        mappa,
        mod_ertek,
        index_sorok,
        erintes::bekapcsolva(kapcsolo.as_deref()),
    )
}

/// A rendezés paraméterezett belső útja: a próba kapcsolóértéket ad, folyamatkörnyezetet nem ír.
fn rendezes_es_iras_erintessel(
    mappa: &Path,
    mod_ertek: &str,
    index_sorok: &[IndexeltAdat],
    erintse_a_kepeket: bool,
) -> Result<bool, String> {
    if index_sorok.is_empty() {
        return Ok(false);
    }
    let helyek = ini_helyek(mappa);
    let rekordok: Vec<KepSorrendRekord> = index_sorok
        .iter()
        .map(|sor| KepSorrendRekord {
            mappa: mappa.to_string_lossy().into_owned(),
            nev: sor
                .ut
                .file_name()
                .map(|nev| nev.to_string_lossy().into_owned())
                .unwrap_or_default(),
            meret: sor.meret,
            mtime_ns: sor.mtime_ns,
            datum_kulcs: datum_kulcs(sor),
        })
        .collect();
    let mut szinek = BTreeMap::new();
    if mod_ertek == "color" {
        for (sor, rekord) in index_sorok.iter().zip(&rekordok) {
            let Some(atlag) = sor.atlagos_szin else {
                return Ok(false);
            };
            szinek.insert(
                (
                    rekord.mappa.clone(),
                    rekord.nev.clone(),
                    rekord.mtime_ns,
                    rekord.meret,
                ),
                szinezet(atlag),
            );
        }
        if szin_adat_hiany(&rekordok, &szinek) {
            return Ok(false);
        }
    }
    let rendezett: Vec<String> = match mod_ertek {
        // a PicasaPy előbb kézi sorrendet készít, majd azt fordítja meg (#935)
        "reverse" => {
            let tarolt: Vec<KepSorrendRekord> =
                sort_folder_blocks(&rekordok, Some("priority"), false, &szinek, &helyek)
                    .into_iter()
                    .cloned()
                    .collect();
            sorted_album(&tarolt, "reverse", false)
                .map_err(|hiba| hiba.to_string())?
                .iter()
                .map(|rekord| rekord.nev.clone())
                .collect()
        }
        "date" | "name" | "size" => sorted_album(&rekordok, mod_ertek, false)
            .map_err(|hiba| hiba.to_string())?
            .iter()
            .map(|rekord| rekord.nev.clone())
            .collect(),
        _ => sort_folder_blocks(&rekordok, Some(mod_ertek), false, &szinek, &helyek)
            .iter()
            .map(|rekord| rekord.nev.clone())
            .collect(),
    };
    let ini = mappa.join(".picasa.ini");
    let mut valtozott = Vec::new();
    pr_ini::iras::dokumentum_frissit(&ini, true, |dokumentum| {
        // a módosítás ütközésnél újra lefut, a lista az utolsó futásé
        valtozott.clear();
        let mut uj = dokumentum.clone();
        for (hely, nev) in rendezett.iter().enumerate() {
            let ertek = format!("{}.0", hely + 1);
            let regi = dokumentum.section(nev).and_then(|s| s.get("priority"));
            if regi != Some(ertek.as_str()) {
                valtozott.push(nev.clone());
            }
            uj = uj.ertek_beallitva(nev, "priority", &ertek)?;
        }
        Ok(uj)
    })
    .map_err(|h| h.to_string())?;
    erintes::erint(mappa, &valtozott, erintse_a_kepeket);
    Ok(true)
}

/// A húzott kézi sorrend írása (#970), a PicasaPy `kezi_sorrend` szabályával. A rejtett vagy
/// kiszűrt kép nem számít bele, a sorrend viszont a lemezen most álló, nem a húzáskori.
pub fn atrendezes_es_iras(
    mappa: &Path,
    mozgatott: &[String],
    cel: Option<&str>,
    lathato: &[String],
    sorok: &[IndexeltAdat],
) -> Result<bool, String> {
    let latszik: HashSet<&str> = lathato.iter().map(String::as_str).collect();
    let mut jelenlegi: Vec<String> = ini_sorrendben(mappa, sorok)
        .fotok
        .iter()
        .filter_map(|f| f.ut.file_name().map(|n| n.to_string_lossy().into_owned()))
        .filter(|nev| latszik.contains(nev.as_str()))
        .collect();
    if jelenlegi.len() < latszik.len() {
        // még nem indexelt képnél a rács sorrendje az irányadó
        jelenlegi = lathato.to_vec();
    }
    let mozgatott: HashSet<&str> = mozgatott.iter().map(String::as_str).collect();
    if mozgatott.is_empty()
        || mozgatott
            .iter()
            .any(|nev| !jelenlegi.iter().any(|n| n == nev))
    {
        return Ok(false);
    }
    let helyek: Vec<usize> = jelenlegi
        .iter()
        .enumerate()
        .filter(|(_, n)| mozgatott.contains(n.as_str()))
        .map(|(h, _)| h)
        .collect();
    let cel_hely = cel.and_then(|cel| jelenlegi.iter().position(|nev| nev == cel));
    if sajat_helyere_ejtes(&helyek, cel_hely) {
        return Ok(false);
    }
    let (blokk, maradek): (Vec<_>, Vec<_>) = jelenlegi
        .iter()
        .cloned()
        .partition(|nev| mozgatott.contains(nev.as_str()));
    let beszuras = cel
        .and_then(|nev| maradek.iter().position(|n| n == nev))
        .unwrap_or(maradek.len());
    let uj_sorrend: Vec<_> = maradek[..beszuras]
        .iter()
        .chain(&blokk)
        .chain(&maradek[beszuras..])
        .cloned()
        .collect();
    let meglevo: HashMap<String, f64> = pr_scan::priority_helyek(mappa);
    let ertekek = kezi_ertekek(&uj_sorrend, &meglevo, &mozgatott);
    let ini = mappa.join(".picasa.ini");
    let mut valtozott = Vec::new();
    pr_ini::iras::dokumentum_frissit(&ini, true, |dokumentum| {
        valtozott.clear();
        let mut uj = dokumentum.clone();
        for (nev, ertek) in &ertekek {
            let szoveg = prioritas_szoveg(*ertek);
            if dokumentum.section(nev).and_then(|s| s.get("priority")) != Some(szoveg.as_str()) {
                valtozott.push(nev.clone());
            }
            uj = uj.ertek_beallitva(nev, "priority", &szoveg)?;
        }
        Ok(uj)
    })
    .map_err(|h| h.to_string())?;
    let kapcsolo = std::env::var("PICASAPY_TOUCH_PHOTO_MTIME").ok();
    erintes::erint(mappa, &valtozott, erintes::bekapcsolva(kapcsolo.as_deref()));
    Ok(true)
}

/// A kiírandó helyek a PicasaPy számításával.
pub(crate) fn kezi_ertekek(
    uj_sorrend: &[String],
    meglevo: &HashMap<String, f64>,
    mozgatott: &HashSet<&str>,
) -> BTreeMap<String, f64> {
    if meglevo.is_empty() {
        return uj_sorrend
            .iter()
            .enumerate()
            .map(|(h, n)| (n.clone(), h as f64))
            .collect();
    }
    let mut ertekek = BTreeMap::new();
    let mut i = 0;
    while i < uj_sorrend.len() {
        if !mozgatott.contains(uj_sorrend[i].as_str()) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < uj_sorrend.len() && mozgatott.contains(uj_sorrend[j].as_str()) {
            j += 1;
        }
        let horgony = |tartomany: &mut dyn Iterator<Item = usize>| {
            for k in tartomany {
                let ertek = ertekek.get(&uj_sorrend[k]);
                if let Some(ertek) = ertek.or_else(|| meglevo.get(&uj_sorrend[k])) {
                    return Some(*ertek);
                }
            }
            None
        };
        let elozo = horgony(&mut (0..i).rev());
        let kovetkezo = horgony(&mut (j..uj_sorrend.len()));
        let futam = &uj_sorrend[i..j];
        if futam.len() == 1 {
            let ertek = match (elozo, kovetkezo) {
                (None, None) => 0.0,
                (None, Some(kovetkezo)) => kovetkezo - 1.0,
                (Some(elozo), None) => elozo + 1.0,
                (Some(elozo), Some(kovetkezo)) => (elozo + kovetkezo) / 2.0,
            };
            ertekek.insert(futam[0].clone(), ertek);
        } else {
            let db = futam.len() as f64;
            let also = elozo.unwrap_or_else(|| kovetkezo.map_or(0.0, |ertek| ertek - db - 1.0));
            let felso = kovetkezo.unwrap_or(also + db + 1.0);
            let lepes = (felso - also) / (db + 1.0);
            for (eltolas, nev) in futam.iter().enumerate() {
                ertekek.insert(nev.clone(), also + lepes * (eltolas + 1) as f64);
            }
        }
        i = j;
    }
    ertekek
}

/// A `priority=` alakja a PicasaPy `prioritas_szoveg` szerint, hat jeggyel.
pub(crate) fn prioritas_szoveg(ertek: f64) -> String {
    let szoveg = hat_jegy(ertek);
    if szoveg.contains('.') || szoveg.contains('e') {
        szoveg
    } else {
        format!("{szoveg}.0")
    }
}

/// Hat értékes jegy a Python `.6g` alakjában.
fn hat_jegy(ertek: f64) -> String {
    if ertek.is_nan() {
        return "nan".to_owned();
    }
    if !ertek.is_finite() {
        return if ertek > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    if ertek == 0.0 {
        return format!("{ertek}");
    }
    let tudomanyos = format!("{ertek:.5e}");
    let (mantissza, kitevo) = tudomanyos.split_once('e').unwrap_or((&tudomanyos, "0"));
    let kitevo: i32 = kitevo.parse().unwrap_or(0);
    if (-4..6).contains(&kitevo) {
        let tizedes = (5 - kitevo).max(0) as usize;
        let mut szoveg = format!("{ertek:.tizedes$}");
        while szoveg.contains('.') && szoveg.ends_with('0') {
            szoveg.pop();
        }
        if szoveg.ends_with('.') {
            szoveg.pop();
        }
        szoveg
    } else {
        let mut mantissza = mantissza.to_owned();
        while mantissza.contains('.') && mantissza.ends_with('0') {
            mantissza.pop();
        }
        if mantissza.ends_with('.') {
            mantissza.pop();
        }
        format!("{mantissza}e{kitevo:+03}")
    }
}

pub(crate) fn ini_helyek(mappa: &Path) -> BTreeMap<(String, String), f64> {
    let mappa_szoveg = mappa.to_string_lossy().into_owned();
    pr_scan::priority_helyek(mappa)
        .into_iter()
        .map(|(nev, hely)| ((mappa_szoveg.clone(), nev), hely))
        .collect()
}

/// A PicasaPy dátumkulcsa: EXIF dátum, híján a befagyasztott fájlidő helyi
/// időben, a másodperc tört részére kerekítve. Romlott időnél a lista vége a helye.
pub(crate) fn datum_kulcs(sor: &IndexeltAdat) -> String {
    if let Some(datum) = &sor.felveteli_datum {
        return datum.clone();
    }
    let masodperc = sor.befagyasztott_ido_ns as f64 / 1_000_000_000.0;
    if !masodperc.is_finite() || masodperc.abs() > 253_402_300_799.0 {
        return "~".to_owned();
    }
    let mut egesz = masodperc.floor();
    let mut mikro = ((masodperc - egesz) * 1_000_000.0).round_ties_even() as i64;
    if mikro >= 1_000_000 {
        egesz += 1.0;
        mikro -= 1_000_000;
    }
    let Ok(mp) = i64::try_from(egesz as i128) else {
        return "~".to_owned();
    };
    let helyi_mp = mp + crate::exportalas::metaadat::helyi_eltolas(mp);
    let Some(alap) = crate::oldalsav::iso_datum_ns(i128::from(helyi_mp) * 1_000_000_000) else {
        return "~".to_owned();
    };
    if mikro == 0 {
        alap
    } else {
        format!("{alap}.{mikro:06}")
    }
}

/// Az indexelt átlagos szín folytonos színe a PicasaPy mért képletével.
fn szinezet(atlagos_szin: i64) -> Option<u8> {
    let (piros, zold, kek) = (
        ((atlagos_szin >> 16) & 0xff) as i32,
        ((atlagos_szin >> 8) & 0xff) as i32,
        (atlagos_szin & 0xff) as i32,
    );
    let maximum = piros.max(zold).max(kek);
    if maximum == 0 {
        return None;
    }
    let delta = maximum - piros.min(zold).min(kek);
    if delta * 255 / maximum <= 50 {
        return None;
    }
    let kor = if piros == maximum {
        (zold - kek) * 255 / delta
    } else if zold == maximum {
        (kek - piros) * 255 / delta + 510
    } else {
        (piros - zold) * 255 / delta + 1020
    };
    let kor = if kor < 0 { kor + 1530 } else { kor };
    u8::try_from(kor / 6).ok()
}

#[path = "mappa_rendezes_album.rs"]
mod album;
pub use album::{album_atrendezes_es_iras, album_kezi_indit, album_rendezes_kesz, friss_sorrend};

#[path = "mappa_rendezes_erintes.rs"]
mod erintes;

#[cfg(test)]
#[path = "mappa_rendezes_felulet_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "mappa_rendezes_menu_vegig_935_tesztek.rs"]
mod vegig;
