//! Az összes effektus másolása és beillesztése (#943), a PicasaPy Szerkesztés
//! menüjének három tételével. A másolás a teljes láncot veszi át, több
//! kijelölt képnél tájékoztató ablak nyílik. A beillesztés minden célkép
//! láncát lecseréli a vágás tükör kulcsával, üres láncnál a kulcsok
//! törlődnek, egy lépésben visszavonható. A lemezművelet háttérszálon fut, és
//! a mappamozgatás kapuja mögött az új útra ír (#1135).

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

use super::racs_felulet::FeluletiEsemeny;
use super::Kezelo;
use crate::felulet_generalt::EffektusVagolapAllapot;
use crate::racsmodell::Allapot;
use crate::szerkeszto_munkas::{AtirtLancok, MentesKapu, SzerkesztoMunkas};
use crate::{AppWindow, HibasavAllapot, MenuAllapot};

/// A több kijelölt képnél nyíló tájékoztató ablak szövege.
const EGY_KEPET_KELL: [&str; 2] = [
    "Válasszon ki egy képet, amelyről az effektusokat másolni",
    "szeretné.",
];

/// A PicasaPy közös tájékoztató ablaka (`operationInfoDialog`); a sorok a Qt tördelése szerint.
pub(crate) fn tajekoztato_nyitasa(app: &AppWindow, sorok: [&str; 2]) {
    let ablak = app.global::<EffektusVagolapAllapot>();
    let sorok = sorok.map(slint::SharedString::from).to_vec();
    ablak.set_sorok(slint::ModelRc::new(slint::VecModel::from(sorok)));
    ablak.set_nyitva(true);
}

/// Egy célkép beillesztés előtti állapota a visszavonáshoz.
type Korabbi = (PathBuf, Option<String>, Option<String>);

#[derive(Default)]
struct Tarolt {
    lanc: Option<String>,
    /// A visszavonható beillesztés, és hogy az útjai hány mappamozgatás utániak.
    korabbi: Option<(usize, Vec<Korabbi>)>,
}

/// A vágólapot és a visszavonható beillesztést az írások a saját sorukban olvassák és írják.
type KozosTarolt = Arc<Mutex<Tarolt>>;

thread_local! {
    static TAROLT: KozosTarolt = KozosTarolt::default();
}

/// Pánik után is használható zár: a tárolt két érték mindig egyben cserélődik.
fn zarolva(tarolt: &KozosTarolt) -> MutexGuard<'_, Tarolt> {
    tarolt.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
pub(crate) fn allapot_nullazasa() {
    TAROLT.with(|tarolt| *zarolva(tarolt) = Tarolt::default());
}

pub(crate) fn van_masolat() -> bool {
    TAROLT.with(|tarolt| zarolva(tarolt).lanc.is_some())
}

pub(crate) fn van_visszavonas() -> bool {
    TAROLT.with(|tarolt| zarolva(tarolt).korabbi.is_some())
}

fn regi_szin(ertek: &str) -> bool {
    let ertek = ertek.trim();
    ertek.parse::<f64>().is_err()
        && matches!(ertek.len(), 6 | 8)
        && ertek.bytes().all(|bajt| bajt.is_ascii_hexdigit())
}

/// A másolt lánc alakja a PicasaPy olvasása és írása szerint: az üres tag
/// kimarad, a záró pontosvessző pótlódik, a régi szín alak sorrendje a
/// natív sorrendre áll, az egyenlőségjel nélküli tag pedig hiba.
pub(crate) fn lanc_masolata(ertek: Option<&str>) -> Result<String, String> {
    let mut lanc = String::new();
    for tag in ertek.unwrap_or_default().split(';') {
        if tag.is_empty() {
            continue;
        }
        let Some((nev, parameterek)) = tag.split_once('=') else {
            return Err(format!("a lánc hibás tagja: {tag}"));
        };
        if nev.is_empty() {
            return Err(format!("a lánc hibás tagja: {tag}"));
        }
        let mut parameterek: Vec<&str> = if parameterek.is_empty() {
            Vec::new()
        } else {
            parameterek.split(',').collect()
        };
        if nev == "colorfix" && parameterek.len() >= 2 && regi_szin(parameterek[1]) {
            if parameterek.len() == 2 {
                parameterek = vec![parameterek[0], "0.000000", parameterek[1]];
            } else {
                parameterek.swap(1, 2);
            }
        }
        lanc.push_str(nev);
        lanc.push('=');
        lanc.push_str(&parameterek.join(","));
        lanc.push(';');
    }
    Ok(lanc)
}

/// A lánchoz tartozó vágás tükör kulcsa a PicasaPy `EditSession.crop()`
/// szabályával: hátulról az első, legalább két paraméteres `crop64` dönt, ha
/// annak értéke hibás, nincs kulcs. A két paraméter nélküli lépést átlépi.
pub(crate) fn vagas_tukre(lanc: &str) -> Option<String> {
    let ertek = lanc
        .split(';')
        .rev()
        .filter_map(|tag| tag.strip_prefix("crop64="))
        .find_map(|parameterek| parameterek.split(',').nth(1))?;
    tukor_kulcs(ertek)
}

/// A PicasaPy `decode_rect64` alakja: 1-16 jegyű hexa (a Picasa elhagyja a
/// vezető nullákat), `rect64(...)` burokban is; kisbetűs, 16 jegyű kulcs lesz.
fn tukor_kulcs(ertek: &str) -> Option<String> {
    let belso = ertek.trim();
    let belso = belso
        .strip_prefix("rect64(")
        .and_then(|burkolt| burkolt.strip_suffix(')'))
        .unwrap_or(belso);
    ((1..=16).contains(&belso.len()) && belso.bytes().all(|bajt| bajt.is_ascii_hexdigit()))
        .then(|| format!("rect64({:0>16})", belso.to_ascii_lowercase()))
}

fn nev(ut: &Path) -> io::Result<String> {
    ut.file_name()
        .map(|nev| nev.to_string_lossy().into_owned())
        .ok_or_else(|| io::Error::other("a kép neve nem állapítható meg"))
}

fn mappa(ut: &Path) -> io::Result<PathBuf> {
    ut.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| io::Error::other("a kép mappája nem állapítható meg"))
}

/// A hiba üzenete, ha felületen is jelezni kell: a hibás lánc a PicasaPyban
/// felületi jelzés nélkül áll meg, ezért annak nincs üzenete.
fn lanc_olvasasa(ut: &Path) -> Result<String, Option<String>> {
    let ini = mappa(ut)
        .map_err(|hiba| Some(hiba.to_string()))?
        .join(".picasa.ini");
    let dokumentum = pr_ini::iras::betolt_vagy_ures(&ini)
        .map_err(|hiba| Some(format!("{}: {hiba}", ini.display())))?;
    let nev = nev(ut).map_err(|hiba| Some(hiba.to_string()))?;
    let ertek = dokumentum
        .section(&nev)
        .and_then(|s| s.get("filters"))
        .map(str::to_owned);
    lanc_masolata(ertek.as_deref()).map_err(|_| None)
}

fn kulcsok(
    dokumentum: &pr_ini::IniDocument,
    nev: &str,
    lanc: Option<&str>,
    vagas: Option<&str>,
) -> Result<pr_ini::IniDocument, pr_ini::IniError> {
    // a Some üres érték is visszaírandó sor, csak a None töröl: a
    // visszavonás így az üres filters sort is visszaadja
    let dokumentum = match lanc {
        Some(ertek) => dokumentum.ertek_beallitva(nev, "filters", ertek)?,
        None => dokumentum.kulcs_torolve(nev, "filters")?,
    };
    match vagas {
        Some(ertek) => dokumentum.ertek_beallitva(nev, "crop", ertek),
        None => dokumentum.kulcs_torolve(nev, "crop"),
    }
}

pub(super) fn csoportok(utak: &[PathBuf]) -> io::Result<Vec<(PathBuf, Vec<PathBuf>)>> {
    let mut csoportok: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for ut in utak {
        let mappa = mappa(ut)?;
        match csoportok.iter_mut().find(|(jelolt, _)| *jelolt == mappa) {
            Some((_, kepek)) => kepek.push(ut.clone()),
            None => csoportok.push((mappa, vec![ut.clone()])),
        }
    }
    Ok(csoportok)
}

/// Az `irva` minden kiírt mappa képeivel meghívódik: hiba esetén is tudható, mi változott.
fn beillesztes(
    utak: &[PathBuf],
    lanc: &str,
    irva: &dyn Fn(&[PathBuf]),
) -> io::Result<Vec<Korabbi>> {
    let vagas = vagas_tukre(lanc);
    let mut korabbi = Vec::new();
    for (mappa, kepek) in csoportok(utak)? {
        let ini = mappa.join(".picasa.ini");
        let _sajat = crate::sajat_iras::SajatIras::kezd(&ini);
        let rogzitett: RefCell<Vec<Korabbi>> = RefCell::new(Vec::new());
        pr_ini::iras::dokumentum_frissit(&ini, true, |dokumentum| {
            let mut uj = dokumentum.clone();
            let mut sorok = Vec::new();
            for ut in &kepek {
                let nev = nev(ut).unwrap_or_default();
                let szakasz = dokumentum.section(&nev);
                sorok.push((
                    ut.clone(),
                    szakasz.and_then(|s| s.get("filters")).map(str::to_owned),
                    szakasz.and_then(|s| s.get("crop")).map(str::to_owned),
                ));
                uj = kulcsok(
                    &uj,
                    &nev,
                    (!lanc.is_empty()).then_some(lanc),
                    vagas.as_deref(),
                )?;
            }
            *rogzitett.borrow_mut() = sorok;
            Ok(uj)
        })
        .map_err(|hiba| io::Error::other(format!("{}: {hiba}", ini.display())))?;
        irva(&kepek);
        korabbi.extend(rogzitett.into_inner());
    }
    Ok(korabbi)
}

fn visszavonas(korabbi: &[Korabbi], irva: &dyn Fn(&[PathBuf])) -> io::Result<()> {
    let utak: Vec<PathBuf> = korabbi.iter().map(|(ut, _, _)| ut.clone()).collect();
    for (mappa, kepek) in csoportok(&utak)? {
        let ini = mappa.join(".picasa.ini");
        let _sajat = crate::sajat_iras::SajatIras::kezd(&ini);
        pr_ini::iras::dokumentum_frissit(&ini, true, |dokumentum| {
            let mut uj = dokumentum.clone();
            for ut in &kepek {
                if let Some((_, lanc, vagas)) = korabbi.iter().find(|(jelolt, _, _)| jelolt == ut) {
                    uj = kulcsok(
                        &uj,
                        &nev(ut).unwrap_or_default(),
                        lanc.as_deref(),
                        vagas.as_deref(),
                    )?;
                }
            }
            Ok(uj)
        })
        .map_err(|hiba| io::Error::other(format!("{}: {hiba}", ini.display())))?;
        irva(&kepek);
    }
    Ok(())
}

enum Eredmeny {
    Masolat(Result<(), Option<String>>),
    /// A kiírt képek, a művelet eredménye (részleges hibánál mindkettő számít), és hogy a
    /// képek útja hány mappamozgatás utáni.
    Kiirva(Vec<PathBuf>, Result<(), String>, usize),
}

/// Egy kattintáskor rögzített kérés: a célképet a kattintás rögzíti, a vágólapot és a
/// visszavonható beillesztést az írás a sorra kerülésekor olvassa, ahogy a PicasaPy-ban.
enum Keres {
    Masolas(PathBuf),
    Beillesztes(Vec<PathBuf>),
    Visszavonas,
}

/// A mappamozgatás kapuja és a kattintáskor átvett mozgatások száma.
struct Kapuzott {
    kapu: MentesKapu,
    ettol: usize,
}

/// A kérés végrehajtása a mentések sorában; a visszavonás mindig a legutóbbi beillesztésé. A
/// kérés útjait a kapu írja át, ha közben a mappájukat mozgatták.
fn vegrehajt(
    keres: Keres,
    tarolt: &KozosTarolt,
    gyorstar: Option<&Path>,
    kapuzott: &Kapuzott,
) -> (Eredmeny, AtirtLancok) {
    let Kapuzott { kapu, ettol } = kapuzott;
    match keres {
        Keres::Masolas(ut) => {
            let jog = kapu.iras_kezd(&ut, *ettol);
            let eredmeny = lanc_olvasasa(jog.ut()).map(|lanc| {
                zarolva(tarolt).lanc = Some(lanc);
            });
            (Eredmeny::Masolat(eredmeny), Vec::new())
        }
        Keres::Beillesztes(utak) => {
            let Some(lanc) = zarolva(tarolt).lanc.clone() else {
                return (Eredmeny::Masolat(Err(None)), Vec::new());
            };
            let jog = kapu.iras_kezd_tobb(&utak, *ettol);
            let n = jog.mozgatasok();
            let elotte = lancok(jog.utak());
            let (kiirt, eredmeny) = naplozva(gyorstar, |irva| beillesztes(jog.utak(), &lanc, irva));
            let eredmeny = eredmeny.map(|korabbi| zarolva(tarolt).korabbi = Some((n, korabbi)));
            kiirva(kiirt, eredmeny, n, &elotte)
        }
        Keres::Visszavonas => {
            // a PicasaPy a visszavonási állapotot már az írás előtt törli,
            // ezért írási hibánál sem él tovább a tétel
            let Some((akkor, korabbi)) = zarolva(tarolt).korabbi.take() else {
                return (Eredmeny::Masolat(Err(None)), Vec::new());
            };
            let utak: Vec<PathBuf> = korabbi.iter().map(|(ut, _, _)| ut.clone()).collect();
            let jog = kapu.iras_kezd_tobb(&utak, akkor);
            let maiak = jog.utak().iter().cloned();
            let korabbi: Vec<Korabbi> = maiak
                .zip(korabbi)
                .map(|(ut, (_, lanc, vagas))| (ut, lanc, vagas))
                .collect();
            let elotte = lancok(jog.utak());
            let (kiirt, eredmeny) = naplozva(gyorstar, |irva| visszavonas(&korabbi, irva));
            kiirva(kiirt, eredmeny, jog.mozgatasok(), &elotte)
        }
    }
}

/// A képek `filters=` lánca az átírás előtt, mappánként egy olvasással. Az olvashatatlan mappa
/// kimarad: annak az írása is elbukik.
fn lancok(utak: &[PathBuf]) -> HashMap<PathBuf, String> {
    let mappak = csoportok(utak).unwrap_or_default();
    let olvasott = mappak.into_iter().filter_map(|(mappa, kepek)| {
        let ini = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")).ok()?;
        Some(kepek.into_iter().map(move |ut| {
            let szakasz = ini.section(&nev(&ut).unwrap_or_default());
            let lanc = szakasz.and_then(|s| s.get("filters")).unwrap_or_default();
            let lanc = lanc.to_owned();
            (ut, lanc)
        }))
    });
    olvasott.flatten().collect()
}

/// A kiírt képek előző láncát a sor mögöttük álló szerkesztői mentéseinek is jelezzük.
fn kiirva(
    kiirt: Vec<PathBuf>,
    eredmeny: Result<(), String>,
    mozgatasok: usize,
    elotte: &HashMap<PathBuf, String>,
) -> (Eredmeny, AtirtLancok) {
    let atirtak = kiirt
        .iter()
        .filter_map(|ut| Some((ut.clone(), mozgatasok, elotte.get(ut)?.clone())))
        .collect();
    (Eredmeny::Kiirva(kiirt, eredmeny, mozgatasok), atirtak)
}

/// Lefuttatja az írást, és összegyűjti a kiírt képeket. A szerkesztés-naplóba is bekerülnek:
/// enélkül a saját írásunk külső felülírásnak látszana (#931).
pub(super) fn naplozva<T>(
    gyorstar: Option<&Path>,
    munka: impl FnOnce(&dyn Fn(&[PathBuf])) -> io::Result<T>,
) -> (Vec<PathBuf>, Result<T, String>) {
    let kiirt = RefCell::new(Vec::new());
    let eredmeny = munka(&|kepek| {
        if let Some(gyorstar) = gyorstar {
            crate::figyelmezteto_felulet::koteg_naplozasa(gyorstar, kepek);
        }
        kiirt.borrow_mut().extend_from_slice(kepek);
    });
    (
        kiirt.into_inner(),
        eredmeny.map_err(|hiba| hiba.to_string()),
    )
}

impl Kezelo {
    /// A beillesztés vagy visszavonás után a rács sorai és a nézett kép azonnal frissülnek.
    pub(super) fn effektus_sorok_valtoztak(
        &self,
        app: &AppWindow,
        sorok: Vec<usize>,
        utak: &[PathBuf],
    ) {
        sorok
            .into_iter()
            .for_each(|sor| self.modell.sor_valtozott(sor));
        if !app.get_nezo_nyitva() {
            return;
        }
        let ujratoltendo = {
            let allapot = self.allapot.borrow();
            allapot
                .nezo_horgony()
                .filter(|id| allapot.fotok.get(*id).is_some_and(|f| utak.contains(&f.ut)))
        };
        match ujratoltendo {
            Some(id) => self.nezo_ujratoltese(app, id),
            None => super::nezo_felulet::filmszalag_frissites(app, &self.allapot),
        }
    }
}

fn celkepek(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>) -> Vec<PathBuf> {
    let Ok(allapot) = allapot.try_borrow() else {
        return Vec::new();
    };
    if app.get_nezo_nyitva() {
        allapot.nezo_celkep_ut().into_iter().collect()
    } else {
        allapot.kijelolt_utak_valasztas_szerint()
    }
}

pub(super) fn sorok_frissitese(
    allapot: &Rc<RefCell<Allapot>>,
    ki: &Sender<FeluletiEsemeny>,
    utak: &[PathBuf],
) {
    // a bélyegkép azonnal újra kérjük, nem az ini figyelőre várva; az
    // esemény a képek útját is viszi, hogy a néző csak a saját képére
    // töltődjön újra, szűrt rácsnál is
    let mut sorok: Vec<usize> = Vec::new();
    if let Ok(mut allapot) = allapot.try_borrow_mut() {
        for ut in utak {
            if let Some(sor) = allapot.belyeg_ujrakerese(ut) {
                if !sorok.contains(&sor) {
                    sorok.push(sor);
                }
            }
        }
    }
    let _ = ki.send(FeluletiEsemeny::EffektusSorokValtoztak(
        sorok,
        utak.to_vec(),
    ));
}

fn hiba_mutatasa(app: &AppWindow, uzenet: &str) {
    // a hiba a felső hibasávban jelenik meg, ahogy a PicasaPyban
    app.global::<HibasavAllapot>().set_szoveg(uzenet.into());
}

/// Kilépéskor ennyit várunk a szerkesztések sorában álló írásokra.
const KILEPESI_HATARIDO: Duration = Duration::from_secs(30);

/// A bekötés őrzője: az időzítőt tartja, és kilépéskor bevárja a mentések sorát, hogy a kért
/// másolás, beillesztés és visszavonás ne maradjon félbe.
pub(crate) struct Orzo {
    _idozito: Timer,
    szerkeszto: SzerkesztoMunkas,
    fuggo: Arc<AtomicUsize>,
}

impl Drop for Orzo {
    fn drop(&mut self) {
        // csak a saját kérésekre várunk, a szerkesztések mentésének megvan a maga kilépési kerete
        if self.fuggo.load(Ordering::Acquire) > 0
            && self.szerkeszto.varj_kilepeskor(KILEPESI_HATARIDO) == Some(false)
        {
            crate::naplo("kilépéskor nem készült el az effektusok sorban álló írása");
        }
    }
}

/// A kérés a szerkesztések mentési sorába áll: a PicasaPy azonnal kiírja a szerkesztéseket,
/// ezért a kattintások sorrendje dönt.
fn sorba(
    keres: Keres,
    szerkeszto: &SzerkesztoMunkas,
    gyorstar: Option<PathBuf>,
    ki: Sender<Eredmeny>,
    fuggo: &Arc<AtomicUsize>,
) -> bool {
    let tarolt = TAROLT.with(Arc::clone);
    let kapu = szerkeszto.kapu();
    let kapuzott = Kapuzott {
        ettol: kapu.atvett(),
        kapu,
    };
    fuggo.fetch_add(1, Ordering::AcqRel);
    let kesz = Arc::clone(fuggo);
    szerkeszto.iras_a_sorban(Box::new(move || {
        let munka = std::panic::AssertUnwindSafe(|| {
            vegrehajt(keres, &tarolt, gyorstar.as_deref(), &kapuzott)
        });
        let (eredmeny, atirtak) = std::panic::catch_unwind(munka).unwrap_or_else(|_| {
            let hiba = Some("a művelet váratlanul megállt".into());
            (Eredmeny::Masolat(Err(hiba)), Vec::new())
        });
        let _ = ki.send(eredmeny);
        kesz.fetch_sub(1, Ordering::AcqRel);
        atirtak
    }))
}

/// A három menütétel bekötése; a visszaadott értéket a hívó tartja életben.
pub(crate) fn bekot(app: &AppWindow, kezelo: &Kezelo) -> Orzo {
    let (allapot, felulet_ki) = (&kezelo.allapot, kezelo.felulet_ki.clone());
    let gyorstar = kezelo.gyorstar.clone();
    // a programban a szerkesztő mindig megvan; nélküle saját mentési sor készül
    let szerkeszto = kezelo
        .szerkeszto_munkas
        .clone()
        .unwrap_or_else(|| SzerkesztoMunkas::indit(kezelo.eredmeny_kuldo().clone()));
    let (eredmeny_ki, eredmeny_be) = mpsc::channel::<Eredmeny>();
    let (gyenge, allapot_keres) = (app.as_weak(), Rc::clone(allapot));
    let szerkeszto_keres = szerkeszto.clone();
    let fuggo = Arc::new(AtomicUsize::new(0));
    let fuggo_keres = Arc::clone(&fuggo);
    app.global::<MenuAllapot>()
        .on_effektus_kerve(move |azonosito| {
            let Some(app) = gyenge.upgrade() else { return };
            let keres = match azonosito.as_str() {
                "menuEditCopyEffects" => {
                    let utak = celkepek(&app, &allapot_keres);
                    if utak.len() > 1 {
                        tajekoztato_nyitasa(&app, EGY_KEPET_KELL);
                        return;
                    }
                    let Some(ut) = utak.into_iter().next() else {
                        return;
                    };
                    Keres::Masolas(ut)
                }
                "menuEditPasteEffects" => {
                    let utak = celkepek(&app, &allapot_keres);
                    if utak.is_empty() {
                        return;
                    }
                    Keres::Beillesztes(utak)
                }
                "menuEditUndoPasteAllEffects" => Keres::Visszavonas,
                _ => return,
            };
            let ki = eredmeny_ki.clone();
            if !sorba(keres, &szerkeszto_keres, gyorstar.clone(), ki, &fuggo_keres) {
                hiba_mutatasa(&app, "a szerkesztések mentő szála leállt");
            }
        });
    let gyenge = app.as_weak();
    let allapot = Rc::clone(allapot);
    let kapu = szerkeszto.kapu();
    let mut varakozok = VecDeque::new();
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(30), move || {
        let Some(app) = gyenge.upgrade() else { return };
        varakozok.extend(std::iter::from_fn(|| eredmeny_be.try_recv().ok()));
        // az új útra írt képek eredménye a mozgatás átvétele után hat: addig a felület a
        // képeket még a régi úton ismeri
        while let Some(eredmeny) = varakozok.pop_front() {
            match eredmeny {
                Eredmeny::Kiirva(_, _, n) if !kapu.atvette(n) => {
                    varakozok.push_front(eredmeny);
                    break;
                }
                // hibánál a már kiírt mappák képei is azonnal frissülnek
                Eredmeny::Kiirva(kiirt, eredmeny, _) => {
                    if let Err(uzenet) = eredmeny {
                        hiba_mutatasa(&app, &uzenet);
                    }
                    sorok_frissitese(&allapot, &felulet_ki, &kiirt);
                }
                Eredmeny::Masolat(Err(Some(uzenet))) => hiba_mutatasa(&app, &uzenet),
                // hibás lánc: felületi jelzés nélkül, ahogy a PicasaPyban
                Eredmeny::Masolat(_) => {}
            }
        }
    });
    Orzo {
        _idozito: idozito,
        szerkeszto,
        fuggo,
    }
}

#[cfg(test)]
#[path = "effektus_vagolap_tesztek.rs"]
mod tesztek;
