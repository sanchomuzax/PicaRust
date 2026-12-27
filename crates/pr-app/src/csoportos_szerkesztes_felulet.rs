//! A Kép menü Csoportos szerkesztés almenüje (#944): a tételek a kijelölt
//! képekre, nézőben a nézett képre hatnak, mappánként egy írással,
//! háttérszálon, panellel és egy lépéses visszavonással. A tükrözés és a csillag (#987) ugyanezen
//! a kötegen megy (`csoportos_jelek.rs`).
use super::racs_felulet::FeluletiEsemeny;
use crate::effekt_katalogus::{ful_csempei, ELSO_FUL};
use crate::felulet_generalt::CsoportosSzerkesztesAllapot;
use crate::racsmodell::Allapot;
use crate::{AppWindow, EffektAllapot, HibasavAllapot, MenuAllapot, TarsitasAllapot};
use pr_ini::{IniDocument, IniError};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
#[path = "csoportos_jelek.rs"]
pub(crate) mod jelek;
use jelek::Csillagozas;
const VIDEO_SZOVEG: &str = "Néhány képet nem sikerült módosítani a fájltípusa miatt. \
    Megjegyzendő, hogy mozgóképekre nem lehet effektusokat alkalmazni.";
const FORGATAS_SZOVEG: &str = "Egy vagy több képet nem lehetett elforgatni a fájltípus miatt.";
#[cfg(test)]
thread_local! {
    static TESZT_KESZ_JELZES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
#[cfg(test)]
pub(super) fn teszt_kesz_sorszam() -> u64 {
    TESZT_KESZ_JELZES.with(std::cell::Cell::get)
}
#[cfg(test)]
fn teszt_kesz_jelzes_novelese() {
    TESZT_KESZ_JELZES.with(|sorszam| sorszam.set(sorszam.get().saturating_add(1)));
}
/// A panel mappanevének mezője képpontban.
const PANEL_NEV_HELY: f32 = 230.0;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CsoportosParancs {
    Effekt(&'static str),
    Forgatas(i32),
    Szoveg(bool),
    /// A `flipped=` váltandó bitje.
    Tukrozes(u8),
    Csillag(Csillagozas),
    Visszavonas,
}
use CsoportosParancs::*;
const TETELEK: &[(&str, CsoportosParancs)] = &[
    ("menuBatchRotateRight", Forgatas(1)),
    ("menuBatchRotateLeft", Forgatas(-1)),
    ("menuBatchAutoContrast", Effekt("autolight")),
    ("menuBatchAutoColor", Effekt("autocolor")),
    ("menuBatchEnhance", Effekt("enhance")),
    ("menuBatchSepia", Effekt("sepia")),
    ("menuBatchSharpen", Effekt("unsharp")),
    ("menuBatchWarmify", Effekt("warm")),
    ("menuBatchFilmGrain", Effekt("grain2")),
    ("menuBatchBlackWhite", Effekt("bw")),
    ("menuPictureShowText", Szoveg(true)),
    ("menuPictureHideText", Szoveg(false)),
    ("menuEditUndoBatchEdit", Visszavonas),
    // billentyűről és helyi menüből jönnek (`jelek`), menüsorbeli tételük nincs
    ("jelTukrozesVizszintes", Tukrozes(1)),
    ("jelTukrozesFuggoleges", Tukrozes(2)),
    ("jelCsillagValtas", Csillag(Csillagozas::Valt)),
    ("jelCsillagozas", Csillag(Csillagozas::Hozzaad)),
    // a néző egyképes forgatása menüből: az írási hibája a hibasávba kerül
    (jelek::NEZO_FORGATAS_JOBBRA, Forgatas(1)),
    (jelek::NEZO_FORGATAS_BALRA, Forgatas(-1)),
];
impl CsoportosParancs {
    pub(crate) fn azonosito(&self) -> &'static str {
        TETELEK
            .iter()
            .find(|(_, p)| p == self)
            .map(|(a, _)| *a)
            .unwrap_or_default()
    }
}
pub(crate) fn parancs(azonosito: &str) -> Option<CsoportosParancs> {
    TETELEK
        .iter()
        .find(|(a, _)| *a == azonosito)
        .map(|(_, p)| *p)
}
/// Egy kép előző értékei a visszavonáshoz, a KULCSOK sorrendjében. Csak az effekt vonható
/// vissza, ezért a közben átállított forgatás és szöveg a visszavonás után is megmarad.
type Korabbi = (PathBuf, [Option<String>; 2]);
const KULCSOK: [&str; 2] = ["filters", "crop"];
fn korabbi(regi: &IniDocument, ut: &Path) -> Korabbi {
    let szakasz = regi.section(&nev(ut));
    (
        ut.to_path_buf(),
        KULCSOK.map(|k| szakasz.and_then(|s| s.get(k)).map(str::to_owned)),
    )
}
thread_local! {
    static VISSZAVONAS: RefCell<Option<Vec<Korabbi>>> = const { RefCell::new(None) };
}
#[cfg(test)]
pub(crate) fn allapot_nullazasa() {
    VISSZAVONAS.with(|tarolt| *tarolt.borrow_mut() = None);
}
pub(crate) fn van_visszavonas() -> bool {
    VISSZAVONAS.with(|t| t.borrow().as_ref().is_some_and(|k| !k.is_empty()))
}
/// A lánc bővítése: az effekt a végére fűződik. A módosított lánc a
/// PicasaPy sorosítása szerint üres tag nélkül, tagonként pontosvesszővel íródik ki.
pub(crate) fn lanc_bovitese(lanc: &str, nev: &str) -> String {
    let tagok: Vec<&str> = lanc.split(';').filter(|tag| !tag.is_empty()).collect();
    let osszefuz = |tagok: Vec<&str>| tagok.iter().map(|tag| format!("{tag};")).collect();
    let uj = match nev {
        "unsharp" => "unsharp2=1,0.600000".to_owned(),
        _ => format!("{nev}=1"),
    };
    osszefuz(tagok.into_iter().chain([uj.as_str()]).collect())
}
fn nev(ut: &Path) -> String {
    ut.file_name()
        .map(|nev| nev.to_string_lossy().into_owned())
        .unwrap_or_default()
}
fn video_e(ut: &Path) -> bool {
    pr_scan::fajltipusok::media_fajta(ut) == Some(pr_scan::fajltipusok::Fajta::Video)
}
fn csoportok(utak: &[PathBuf]) -> io::Result<Vec<(PathBuf, Vec<PathBuf>)>> {
    let mut csoportok: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for ut in utak {
        let mappa = ut
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| io::Error::other("a kép mappája nem állapítható meg"))?;
        match csoportok.iter_mut().find(|(jelolt, _)| *jelolt == mappa) {
            Some((_, kepek)) => kepek.push(ut.clone()),
            None => csoportok.push((mappa, vec![ut.clone()])),
        }
    }
    Ok(csoportok)
}
struct Kesz {
    korabbi: Vec<Korabbi>,
    utak: Vec<PathBuf>,
    figyelmeztetes: Option<&'static str>,
    hiba: Option<String>,
    /// A forgatás új lépésszáma képenként, a néző frissítéséhez.
    forgatasok: HashMap<PathBuf, i32>,
    /// A csillag új állapota képenként, a rács azonnali frissítéséhez.
    csillagok: HashMap<PathBuf, bool>,
}
type IniEredmeny<T> = Result<T, IniError>;
/// Egy mappa elkészült: az írt képei, a neve, a kész és az összes mappa száma.
type Haladas<'a> = dyn Fn(&[PathBuf], String, usize, usize) + 'a;
type Muvelet<'a> = &'a dyn Fn(
    &IniDocument,
    IniDocument,
    &Path,
) -> IniEredmeny<(IniDocument, bool, Option<Korabbi>)>;
// A közös köteg: mappánként egy írás, képenként külön időbélyeg-hívás,
// ahol a PicasaPy is ír ilyet; a videó a hívó kérésére kimarad.
fn koteg(
    utak: &[PathBuf],
    video_kimarad: bool,
    video_szoveg: Option<&'static str>,
    idobelyeg: bool,
    folyamat: (&AtomicBool, &Haladas<'_>),
    muvelet: Muvelet<'_>,
) -> Kesz {
    let kepek: Vec<PathBuf> = utak
        .iter()
        .filter(|ut| !video_kimarad || !video_e(ut))
        .cloned()
        .collect();
    let kihagyott = utak.len() - kepek.len();
    let (mut korabbi, mut erintett) = (Vec::new(), Vec::new());
    let figyelmeztetes = (kihagyott > 0).then_some(video_szoveg).flatten();
    // írási hiba mellett is szól a kihagyott videókról, mint a PicasaPy
    let reszleges = move |korabbi, utak, hiba: String| Kesz {
        korabbi,
        utak,
        figyelmeztetes,
        hiba: Some(hiba),
        forgatasok: HashMap::new(),
        csillagok: HashMap::new(),
    };
    let csoportok = match csoportok(&kepek) {
        Ok(csoportok) => csoportok,
        Err(hiba) => return reszleges(korabbi, erintett, hiba.to_string()),
    };
    let osszes = csoportok.len();
    for (sorszam, (mappa, kepek)) in csoportok.into_iter().enumerate() {
        if folyamat.0.load(Ordering::Relaxed) {
            break;
        }
        let belyegek: Vec<String> = if idobelyeg {
            match kepek
                .iter()
                .map(|_| crate::szerkeszto::aktualis_backuphash())
                .collect::<io::Result<Vec<_>>>()
            {
                Ok(belyegek) => belyegek,
                Err(hiba) => return reszleges(korabbi, erintett, hiba.to_string()),
            }
        } else {
            Vec::new()
        };
        let rogzitett: RefCell<(Vec<PathBuf>, Vec<Korabbi>)> = RefCell::default();
        let ini = mappa.join(".picasa.ini");
        // a kiírás és a naplózás között a saját írás ne látsszon külső felülírásnak
        let _sajat = crate::sajat_iras::SajatIras::kezd(&ini);
        let iras = pr_ini::iras::dokumentum_frissit(&ini, true, |regi| {
            let mut uj = regi.clone();
            let mut sorok = (Vec::new(), Vec::new());
            for (hely, ut) in kepek.iter().enumerate() {
                let (mut kesz, erintett_e, korabbi) = muvelet(regi, uj, ut)?;
                if erintett_e {
                    if idobelyeg {
                        kesz = kesz.ertek_beallitva(&nev(ut), "backuphash", &belyegek[hely])?;
                    }
                    sorok.0.push(ut.clone());
                    sorok.1.extend(korabbi);
                }
                uj = kesz;
            }
            *rogzitett.borrow_mut() = sorok;
            Ok(uj)
        });
        if let Err(hiba) = iras {
            let szoveg = hiba.to_string();
            let szoveg = hiba.raw_os_error().map_or(szoveg.clone(), |kod| {
                crate::mentes_eredeti_felulet::os_reszlet(kod, &szoveg, &ini, cfg!(windows))
            });
            return reszleges(korabbi, erintett, szoveg);
        }
        let (utak, regi) = rogzitett.into_inner();
        folyamat.1(&utak, nev(&mappa), sorszam + 1, osszes);
        erintett.extend(utak);
        korabbi.extend(regi);
    }
    Kesz {
        korabbi,
        utak: erintett,
        figyelmeztetes,
        hiba: None,
        forgatasok: HashMap::new(),
        csillagok: HashMap::new(),
    }
}
fn alkalmaz(utak: &[PathBuf], effekt: &str, jel: &AtomicBool, haladas: &Haladas<'_>) -> Kesz {
    koteg(
        utak,
        true,
        Some(VIDEO_SZOVEG),
        true,
        (jel, haladas),
        &|regi, uj, ut| {
            let regi_lanc = regi.section(&nev(ut)).and_then(|s| s.get("filters"));
            let lanc = lanc_bovitese(regi_lanc.unwrap_or_default(), effekt);
            let uj = if lanc.is_empty() {
                uj.kulcs_torolve(&nev(ut), "filters")?
            } else {
                uj.ertek_beallitva(&nev(ut), "filters", &lanc)?
            };
            Ok((uj, true, Some(korabbi(regi, ut))))
        },
    )
}
// A forgatás a PicasaPy megőrző szabályával: nulla lépésnél a meglévő
// sor marad, új sor nem keletkezik.
fn forgatas_mutacio(
    regi: &IniDocument,
    uj: IniDocument,
    nev: &str,
    lepes: u32,
) -> IniEredmeny<IniDocument> {
    if lepes != 0 {
        uj.ertek_beallitva(nev, "rotate", &format!("rotate({lepes})"))
    } else if regi.section(nev).is_some_and(|s| s.get("rotate").is_some()) {
        uj.ertek_beallitva(nev, "rotate", "rotate(0)")
    } else {
        uj.kulcs_torolve(nev, "rotate")
    }
}
fn forgat(utak: &[PathBuf], delta: i32, jel: &AtomicBool, haladas: &Haladas<'_>) -> Kesz {
    let forgatasok: RefCell<HashMap<PathBuf, i32>> = RefCell::default();
    let kesz = koteg(utak, true, None, true, (jel, haladas), &|regi, uj, ut| {
        // a lépésszám a meglévő olvasó útról jön, nem saját értelmezés
        let most = pr_ini::mezok::photo_fields(regi, &nev(ut)).rotate_steps as i32;
        let lepes = (most + delta).rem_euclid(4);
        forgatasok.borrow_mut().insert(ut.to_path_buf(), lepes);
        let uj = forgatas_mutacio(regi, uj, &nev(ut), lepes.unsigned_abs())?;
        Ok((uj, true, None))
    });
    Kesz {
        forgatasok: forgatasok.into_inner(),
        ..kesz
    }
}
fn szoveg_atallitando(ini: &IniDocument, ut: &Path, lathato: bool) -> bool {
    use pr_render::lanc::szoveg::{aktiv_ertelmezese, SzovegErtek};
    ini.section(&nev(ut)).is_some_and(|szakasz| {
        // a nulla blokkos `text=0;` is feliratnak számít, mint a PicasaPy `parse_text`-nél
        let szoveges = matches!(
            szakasz.get("text").map(SzovegErtek::ertelmez),
            Some(SzovegErtek::Blokkok(_))
        );
        szoveges && aktiv_ertelmezese(szakasz.get("textactive")) != lathato
    })
}
fn szoveg_lathatosag(
    utak: &[PathBuf],
    lathato: bool,
    jel: &AtomicBool,
    haladas: &Haladas<'_>,
) -> Kesz {
    // csak az átállítandó képek mappája íródik, az olvashatatlan fájlú mappa kimarad
    let atallitando: Vec<PathBuf> = csoportok(utak)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(mappa, kepek)| {
            let ini = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")).ok()?;
            Some(
                kepek
                    .into_iter()
                    .filter(|ut| szoveg_atallitando(&ini, ut, lathato))
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect();
    let ertek = if lathato { "1" } else { "0" };
    koteg(
        &atallitando,
        true,
        None,
        false,
        (jel, haladas),
        &|regi, uj, ut| {
            if szoveg_atallitando(regi, ut, lathato) {
                let uj = uj.ertek_beallitva(&nev(ut), "textactive", ertek)?;
                Ok((uj, true, None))
            } else {
                Ok((uj, false, None))
            }
        },
    )
}
fn visszavonas(korabbi: &[Korabbi], jel: &AtomicBool, haladas: &Haladas<'_>) -> Kesz {
    let utak: Vec<PathBuf> = korabbi.iter().map(|(ut, _)| ut.clone()).collect();
    // a visszaállítás is írás: a kép friss időbélyeget kap
    koteg(
        &utak,
        false,
        None,
        true,
        (jel, haladas),
        &|_, mut uj, ut| {
            if let Some((_, ertekek)) = korabbi.iter().find(|(jelolt, _)| jelolt == ut) {
                for (kulcs, ertek) in KULCSOK.iter().zip(ertekek) {
                    uj = match ertek {
                        Some(ertek) => uj.ertek_beallitva(&nev(ut), kulcs, ertek)?,
                        None => uj.kulcs_torolve(&nev(ut), kulcs)?,
                    };
                }
                Ok((uj, true, None))
            } else {
                Ok((uj, false, None))
            }
        },
    )
}
enum Uzenet {
    Haladas(String, usize, usize),
    /// Az eredmény és a parancsa (új visszavonási lépést csak az effekt ad).
    Kesz(Kesz, CsoportosParancs, bool),
}
fn celkepek(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>) -> Vec<PathBuf> {
    match allapot.try_borrow() {
        Ok(allapot) if app.get_nezo_nyitva() => allapot.nezo_celkep_ut().into_iter().collect(),
        Ok(allapot) => allapot.kijelolt_utak(),
        Err(_) => Vec::new(),
    }
}
/// A rács az írás után azonnal az új állapotot mutatja: a forgatott és tükrözött kép bélyegképe
/// újra elkészül, a csillag jele a kiírt állapotot követi.
fn sorok_frissitese(
    allapot: &Rc<RefCell<Allapot>>,
    ki: &Sender<FeluletiEsemeny>,
    parancs: CsoportosParancs,
    kesz: &Kesz,
) {
    let Ok(mut allapot) = allapot.try_borrow_mut() else {
        return;
    };
    let mut sorok: Vec<usize> = match parancs {
        Forgatas(_) | Tukrozes(_) => kesz
            .utak
            .iter()
            .filter_map(|ut| allapot.belyeg_ujrakerese(ut))
            .collect(),
        Csillag(_) => jelek::csillagok_atvezetese(&mut allapot, &kesz.csillagok),
        Effekt(_) | Szoveg(_) | Visszavonas => allapot
            .fotok
            .iter()
            .enumerate()
            .filter(|(_, f)| kesz.utak.contains(&f.ut))
            .filter_map(|(id, _)| {
                allapot
                    .foto_helye(id)
                    .and_then(|h| crate::elrendezes::foto_sora(&allapot.sorok, h))
            })
            .collect(),
    };
    sorok.sort_unstable();
    sorok.dedup();
    if !sorok.is_empty() {
        let _ = ki.send(FeluletiEsemeny::SorokValtoztak(sorok));
    }
    // a sorfrissítés után: a csillagra szűrt nézet újraépítése után a régi sorszámok már nem érvényesek
    if !kesz.csillagok.is_empty() {
        let _ = ki.send(FeluletiEsemeny::CsillagValtozott(kesz.csillagok.clone()));
    }
}
fn tajekoztatas(app: &AppWindow, uzenet: &str) {
    let ablak = app.global::<TarsitasAllapot>();
    ablak.set_hiba_cim("Info".into());
    ablak.set_hiba(uzenet.into());
}
/// Egy kattintás: a parancs, a kattintáskor kijelölt képek, a visszavonandó köteg, és hogy az
/// írási hiba a hibasávban látszik-e.
type Keres = (CsoportosParancs, Vec<PathBuf>, Vec<Korabbi>, bool);
/// A nézőben az effekt a szerkesztőn át hat, a fülére váltva: ott a szerkesztő
/// Visszavonása veszi vissza (a PicasaPy `selectMenuEffect` útja).
fn nezoben(app: &AppWindow, effekt: &str) {
    let fulek = app.global::<EffektAllapot>();
    if fulek.get_param_panel_nyitva() || !app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty() {
        return;
    }
    if matches!(effekt, "autolight" | "autocolor" | "enhance") {
        fulek.set_ful(0);
        app.invoke_szerkeszto_esemeny(effekt.into(), 0.0);
        return;
    }
    fulek.set_ful(ELSO_FUL);
    let kulcs = if effekt == "unsharp" {
        "unsharp2"
    } else {
        effekt
    };
    match ful_csempei(ELSO_FUL)
        .iter()
        .position(|csempe| csempe.alap.kulcs == kulcs)
    {
        Some(hely) => app.invoke_szerkeszto_esemeny("effekt".into(), hely as f32),
        None => app.invoke_szerkeszto_esemeny(format!("menu-{effekt}").into(), 0.0),
    }
}
/// A háttérszálon futó köteg.
struct Futo {
    szal: JoinHandle<()>,
    effekt: bool,
}
/// Bezáráskor a forgatás, a szöveg és a visszavonás minden mappára lefut, a várakozó is, mint a
/// PicasaPy szinkron műveletei. A percekig futó effekt megszakad, de az épp írt mappája elkészül.
pub(crate) struct Orzo {
    _idozito: Timer,
    megszakitva: Arc<AtomicBool>,
    futo: Rc<RefCell<Option<Futo>>>,
    sor: Rc<RefCell<VecDeque<Keres>>>,
    gyorstar: PathBuf,
}
impl Drop for Orzo {
    fn drop(&mut self) {
        // időkorlát nincs: a visszavonás lépése csak a memóriában él, ami félbemarad, elvész
        if let Some(futo) = self.futo.borrow_mut().take() {
            if futo.effekt {
                self.megszakitva.store(true, Ordering::Relaxed);
            }
            if futo.szal.join().is_err() {
                crate::naplo("a csoportos szerkesztés szála elszállt");
            }
        }
        let varakozok: Vec<Keres> = self.sor.borrow_mut().drain(..).collect();
        for keres in varakozok {
            if matches!(keres.0, Effekt(_)) {
                continue;
            }
            let (ki, _) = mpsc::channel();
            let kesz = futtat(munka(keres, &self.gyorstar, Arc::default(), ki));
            if let Some(hiba) = kesz.hiba {
                crate::naplo(&format!("csoportos szerkesztés kilépéskor: {hiba}"));
            }
        }
    }
}
type Munka = Box<dyn FnOnce() -> Kesz + Send>;
/// A parancs munkája; a haladás a `ki` csatornán megy.
fn munka(
    (parancs, utak, korabbi, _): Keres,
    gyorstar: &Path,
    megszakitva: Arc<AtomicBool>,
    ki: Sender<Uzenet>,
) -> Munka {
    // a szűrőláncot író kötegek a szerkesztés-naplóba is bekerülnek: enélkül a visszavonás
    // külső felülírásnak látszana
    let naplozando = matches!(parancs, Effekt(_) | Visszavonas).then(|| gyorstar.to_path_buf());
    let haladas = move |utak: &[PathBuf], mappa, kesz, osszes| {
        if let Some(gyorstar) = &naplozando {
            crate::figyelmezteto_felulet::koteg_naplozasa(gyorstar, utak);
        }
        let _ = ki.send(Uzenet::Haladas(mappa, kesz, osszes));
    };
    match parancs {
        Effekt(effekt) => Box::new(move || alkalmaz(&utak, effekt, &megszakitva, &haladas)),
        Forgatas(delta) => Box::new(move || forgat(&utak, delta, &megszakitva, &haladas)),
        Szoveg(lathato) => {
            Box::new(move || szoveg_lathatosag(&utak, lathato, &megszakitva, &haladas))
        }
        Tukrozes(bit) => Box::new(move || jelek::tukroz(&utak, bit, &megszakitva, &haladas)),
        Csillag(mod_ertek) => {
            Box::new(move || jelek::csillagoz(&utak, mod_ertek, &megszakitva, &haladas))
        }
        Visszavonas => Box::new(move || visszavonas(&korabbi, &megszakitva, &haladas)),
    }
}
fn futtat(munka: Munka) -> Kesz {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(munka)).unwrap_or_else(|_| Kesz {
        korabbi: Vec::new(),
        utak: Vec::new(),
        figyelmeztetes: None,
        hiba: Some("a művelet váratlanul megállt".into()),
        forgatasok: HashMap::new(),
        csillagok: HashMap::new(),
    })
}
/// A panel mappaneve középen rövidítve (`Text.ElideMiddle`); a szélességet a rejtett mérő adja.
fn mappa_kiirasa(app: &AppWindow, mappa: &str) {
    let rovid =
        crate::duplikatum_felulet::nev::nev_kozepen_roviditve(mappa, PANEL_NEV_HELY, |minta| {
            app.set_duplikatum_nev_minta(minta.into());
            // a mérő 10 képpontos betűre ad értéket, a panel 12 képpontos
            app.get_duplikatum_nev_szelesseg() * 1.2
        });
    app.global::<CsoportosSzerkesztesAllapot>()
        .set_mappa(rovid.into());
}
/// Elindítja a parancsot a háttérszálon.
fn indit(
    app: &AppWindow,
    keres: Keres,
    gyorstar: &Path,
    uzenet_ki: &Sender<Uzenet>,
    megszakitva: &Arc<AtomicBool>,
) -> Option<Futo> {
    megszakitva.store(false, Ordering::Relaxed);
    let (parancs, utak, _, hibasav_latszik) = &keres;
    let (parancs, hibasav_latszik) = (*parancs, *hibasav_latszik);
    if parancs != Visszavonas {
        // a csillag videóra is hat, a többi parancs kihagyja
        let videora_is = matches!(parancs, Csillag(_));
        let kepek: Vec<PathBuf> = utak
            .iter()
            .filter(|u| videora_is || !video_e(u))
            .cloned()
            .collect();
        // a forgatás és a tükrözés figyelmeztetése a PicasaPy szerint előre, az effekté a végén jön
        match parancs {
            Effekt(_) if kepek.is_empty() => tajekoztatas(app, VIDEO_SZOVEG),
            Forgatas(_) | Tukrozes(_) if kepek.len() < utak.len() => {
                tajekoztatas(app, FORGATAS_SZOVEG);
            }
            _ => {}
        }
        if kepek.is_empty() {
            return None;
        }
        // panel és Mégse gomb csak az effektnél jár
        if matches!(parancs, Effekt(_)) {
            let panel = app.global::<CsoportosSzerkesztesAllapot>();
            let elso = kepek.first().and_then(|u| u.parent()).map(nev);
            mappa_kiirasa(app, &elso.unwrap_or_default());
            panel.set_kesz(0);
            panel.set_osszes(csoportok(&kepek).map(|c| c.len() as i32).unwrap_or(0));
            panel.set_aktiv(true);
        }
    }
    let munka = munka(keres, gyorstar, Arc::clone(megszakitva), uzenet_ki.clone());
    let ki = uzenet_ki.clone();
    let szal = std::thread::Builder::new()
        .name("csoportos-szerkesztes".into())
        .spawn(move || {
            let _ = ki.send(Uzenet::Kesz(futtat(munka), parancs, hibasav_latszik));
        });
    match szal {
        Ok(szal) => Some(Futo {
            szal,
            effekt: matches!(parancs, Effekt(_)),
        }),
        Err(hiba) => {
            app.global::<CsoportosSzerkesztesAllapot>().set_aktiv(false);
            tajekoztatas(app, &hiba.to_string());
            None
        }
    }
}
/// A nézőben nyitott kép azonnal az új állapotot mutatja. A forgatás és a szöveg a szűrőláncot
/// nem érinti: a kép nem töltődik újra, így a szerkesztőben a visszavonás és az ismétlés lépései
/// megmaradnak, mint a PicasaPy-ban.
fn nezo_frissitese(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    parancs: CsoportosParancs,
    kesz: &Kesz,
) {
    let nezett = allapot.try_borrow().ok().and_then(|allapot| {
        let id = allapot.nezett?;
        let ut = allapot.fotok.get(id)?.ut.clone();
        kesz.utak.contains(&ut).then_some((id, ut))
    });
    let Some((id, ut)) = nezett else { return };
    match parancs {
        Forgatas(_) => {
            if let Some(lepes) = kesz.forgatasok.get(&ut) {
                app.set_nezo_forgatas(*lepes);
            }
        }
        Szoveg(lathato) => {
            super::nezo_felulet::szoveg_lathatosag_valtozott(app, &ut, lathato);
        }
        Effekt(_) | Visszavonas => {
            if let Ok(id) = i32::try_from(id) {
                app.invoke_kep_megnyitva(id);
            }
        }
        // a PicasaPy nézője a tükrözést nem rajzolja a nagy képre
        Tukrozes(_) => {}
        Csillag(_) => {
            if let Some(&csillagos) = kesz.csillagok.get(&ut) {
                app.global::<crate::GyorsNezoAllapot>()
                    .set_csillagos(csillagos);
            }
        }
    }
}
/// Igaz, ha a kérés szűrőláncot ír, tehát a végén új visszavonási lépést ad.
fn effektet_ir((parancs, utak, ..): &Keres) -> bool {
    matches!(parancs, Effekt(_)) && utak.iter().any(|ut| !video_e(ut))
}
/// A program bekötése a kezelő állapotával.
pub(super) fn bekot_kezelo(app: &AppWindow, kezelo: &super::Kezelo, gyorstar: &Path) -> Orzo {
    bekot(app, &kezelo.allapot, kezelo.felulet_ki.clone(), gyorstar)
}

pub(crate) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    felulet_ki: Sender<FeluletiEsemeny>,
    gyorstar: &Path,
) -> Orzo {
    let (uzenet_ki, uzenet_be) = mpsc::channel::<Uzenet>();
    let szal: Rc<RefCell<Option<Futo>>> = Rc::default();
    let megszakitva = Arc::new(AtomicBool::new(false));
    let megse = Arc::clone(&megszakitva);
    let sor: Rc<RefCell<VecDeque<Keres>>> = Rc::default();
    // a Mégse a még várakozó effekteket is elveti (a PicasaPy kötegei egy közös jelzőt néznek)
    let sor_megse = Rc::clone(&sor);
    app.global::<CsoportosSzerkesztesAllapot>()
        .on_megse(move || {
            megse.store(true, Ordering::Relaxed);
            sor_megse.borrow_mut().retain(|keres| !effektet_ir(keres));
        });
    let varakozik = Rc::clone(&sor);
    let (gyenge, futo, sor_be) = (app.as_weak(), Rc::clone(&szal), Rc::clone(&sor));
    let (jel, gyorstar) = (Arc::clone(&megszakitva), gyorstar.to_path_buf());
    let kilepeskor = (Rc::clone(&sor), gyorstar.clone());
    // a futó köteg alatt kért parancs a kattintás sorrendjében következik
    let kovetkezo = Rc::new(move || {
        let Some(app) = gyenge.upgrade() else { return };
        while futo.borrow().is_none() {
            let Some(keres) = sor_be.borrow_mut().pop_front() else {
                return;
            };
            let uj = indit(&app, keres, &gyorstar, &uzenet_ki, &jel);
            *futo.borrow_mut() = uj;
        }
    });
    let (gyenge, allapot_keres, kovetkezo_keres) =
        (app.as_weak(), Rc::clone(allapot), Rc::clone(&kovetkezo));
    app.global::<MenuAllapot>()
        .on_csoportos_kerve(move |azonosito| {
            let Some(app) = gyenge.upgrade() else { return };
            let Some(parancs) = parancs(&azonosito) else {
                return;
            };
            let (mut utak, mut korabbi) = (Vec::new(), Vec::new());
            match parancs {
                // futó vagy várakozó effekt alatt nincs mit visszavonni, lásd lentebb
                Visszavonas => {
                    korabbi = VISSZAVONAS.with(|t| t.borrow_mut().take().unwrap_or_default());
                }
                Effekt(effekt) if app.get_nezo_nyitva() => return nezoben(&app, effekt),
                _ => utak = celkepek(&app, &allapot_keres),
            }
            if !utak.is_empty() || !korabbi.is_empty() {
                let hibasav = jelek::hibasav_latszik(parancs, &azonosito, utak.len());
                let keres = (parancs, utak, korabbi, hibasav);
                // az új effekt felülírja az előző visszavonási lépést: a menüpont a köteg
                // végéig szürke, különben a régi lépés az új effektet is elvinné
                if effektet_ir(&keres) {
                    VISSZAVONAS.with(|t| *t.borrow_mut() = None);
                }
                sor.borrow_mut().push_back(keres);
                kovetkezo_keres();
            }
        });
    let gyenge = app.as_weak();
    let allapot = Rc::clone(allapot);
    let idozito = Timer::default();
    let futo_szal = Rc::clone(&szal);
    idozito.start(TimerMode::Repeated, Duration::from_millis(30), move || {
        let Some(app) = gyenge.upgrade() else { return };
        while let Ok(uzenet) = uzenet_be.try_recv() {
            match uzenet {
                Uzenet::Haladas(mappa, kesz, osszes) => {
                    mappa_kiirasa(&app, &mappa);
                    let panel = app.global::<CsoportosSzerkesztesAllapot>();
                    panel.set_kesz(i32::try_from(kesz).unwrap_or(i32::MAX));
                    panel.set_osszes(i32::try_from(osszes).unwrap_or(i32::MAX));
                }
                Uzenet::Kesz(mut kesz, parancs, hibasav_latszik) => {
                    // a szál az üzenettel végzett, a fogantyúja eldobható
                    drop(futo_szal.borrow_mut().take());
                    app.global::<CsoportosSzerkesztesAllapot>().set_aktiv(false);
                    // az effekt az előző visszavonási lépést üresen is felülírja
                    if matches!(parancs, Effekt(_)) {
                        let regi = std::mem::take(&mut kesz.korabbi);
                        let lepes = (!varakozik.borrow().iter().any(effektet_ir)).then_some(regi);
                        VISSZAVONAS.with(|t| *t.borrow_mut() = lepes);
                    }
                    sorok_frissitese(&allapot, &felulet_ki, parancs, &kesz);
                    if app.get_nezo_nyitva() {
                        nezo_frissitese(&app, &allapot, parancs, &kesz);
                    }
                    // a hiba a hibasávba, a kihagyott videó külön tájékoztatásba kerül; amit a
                    // PicasaPy némán hagy (`jelek::hibasav_latszik`), az a naplóba
                    match &kesz.hiba {
                        Some(hiba) if hibasav_latszik => {
                            app.global::<HibasavAllapot>().set_szoveg(hiba.into());
                        }
                        Some(hiba) => crate::naplo(&format!("csoportos szerkesztés: {hiba}")),
                        None => {}
                    }
                    if let Some(uzenet) = kesz.figyelmeztetes {
                        tajekoztatas(&app, uzenet);
                    }
                    #[cfg(test)]
                    teszt_kesz_jelzes_novelese();
                }
            }
        }
        kovetkezo();
    });
    let (sor, gyorstar) = kilepeskor;
    Orzo {
        _idozito: idozito,
        megszakitva,
        futo: szal,
        sor,
        gyorstar,
    }
}
#[cfg(test)]
#[path = "forgatas_csillag_987_tesztek.rs"]
mod forgatas_csillag_tesztek;
#[cfg(test)]
#[path = "csoportos_szerkesztes_tesztek.rs"]
mod tesztek;
