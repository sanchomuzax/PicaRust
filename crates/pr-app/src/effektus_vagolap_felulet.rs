//! Az összes effektus másolása és beillesztése (#943), a PicasaPy Szerkesztés
//! menüjének három tételével. A másolás a teljes láncot veszi át, több
//! kijelölt képnél tájékoztató ablak nyílik. A beillesztés minden célkép
//! láncát lecseréli a vágás tükör kulcsával, üres láncnál a kulcsok
//! törlődnek, egy lépésben visszavonható. A lemezművelet háttérszálon fut.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

use super::racs_felulet::FeluletiEsemeny;
use super::Kezelo;
use crate::felulet_generalt::EffektusVagolapAllapot;
use crate::racsmodell::Allapot;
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
    korabbi: Option<Vec<Korabbi>>,
}

thread_local! {
    static TAROLT: RefCell<Tarolt> = RefCell::new(Tarolt::default());
}

#[cfg(test)]
pub(crate) fn allapot_nullazasa() {
    TAROLT.with(|tarolt| *tarolt.borrow_mut() = Tarolt::default());
}

pub(crate) fn van_masolat() -> bool {
    TAROLT.with(|tarolt| tarolt.borrow().lanc.is_some())
}

pub(crate) fn van_visszavonas() -> bool {
    TAROLT.with(|tarolt| tarolt.borrow().korabbi.is_some())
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
    Masolat(Result<String, Option<String>>),
    /// A kiírt képek és a művelet eredménye: részleges hibánál mindkettő számít.
    Beillesztve(Vec<PathBuf>, Result<Vec<Korabbi>, String>),
    Visszavonva(Vec<PathBuf>, Result<(), String>),
}

/// Egy kattintáskor rögzített kérés: a célképet a kattintás rögzíti, a
/// tárolt állapotot (lánc, korabbi) csak az induláskor olvassa, így a sor a
/// kattintások sorrendjét tartja, ahogy a PicasaPyban.
enum Keres {
    Masolas(PathBuf),
    Beillesztes(Vec<PathBuf>),
    Visszavonas,
}

/// A munkák háttere: a szerkesztés-napló gyorstára és a szerkesztő mentési sora.
#[derive(Clone)]
struct Hatter {
    gyorstar: Option<PathBuf>,
    szerkeszto: Option<crate::szerkeszto_munkas::SzerkesztoMunkas>,
}

/// Egy induláskor összeállított munka, háttérszálon fut.
type Munka = Box<dyn FnOnce() -> Eredmeny + Send>;

/// A futás közben érkező kérések sora.
type VarakozoSor = Rc<RefCell<VecDeque<Keres>>>;

/// A kérés munkája az induláskor tárolt állapottal: a beillesztés
/// a mostani láncot veszi, a visszavonás a mostani korábbit veszi el, ezért
/// mindig a legutóbbi beillesztést vonja vissza.
fn munka_keszitese(keres: Keres, gyorstar: Option<PathBuf>) -> Munka {
    match keres {
        Keres::Masolas(ut) => Box::new(move || Eredmeny::Masolat(lanc_olvasasa(&ut))),
        Keres::Beillesztes(utak) => {
            let lanc = TAROLT.with(|t| t.borrow().lanc.clone());
            Box::new(move || match lanc {
                Some(lanc) => {
                    let (kiirt, eredmeny) =
                        naplozva(gyorstar.as_deref(), |irva| beillesztes(&utak, &lanc, irva));
                    Eredmeny::Beillesztve(kiirt, eredmeny)
                }
                None => Eredmeny::Masolat(Err(None)),
            })
        }
        Keres::Visszavonas => {
            // a PicasaPy a visszavonási állapotot már az írás előtt törli,
            // ezért írási hibánál sem él tovább a tétel
            let korabbi = TAROLT.with(|t| t.borrow_mut().korabbi.take());
            Box::new(move || match korabbi {
                Some(korabbi) => {
                    let (kiirt, eredmeny) =
                        naplozva(gyorstar.as_deref(), |irva| visszavonas(&korabbi, irva));
                    Eredmeny::Visszavonva(kiirt, eredmeny)
                }
                None => Eredmeny::Masolat(Err(None)),
            })
        }
    }
}

/// Az eredmény tárolt állapota; a felületi részét a hívó végzi.
fn tarolt_frissitese(eredmeny: &Eredmeny) {
    match eredmeny {
        Eredmeny::Masolat(Ok(lanc)) => TAROLT.with(|t| t.borrow_mut().lanc = Some(lanc.clone())),
        Eredmeny::Beillesztve(_, Ok(korabbi)) => {
            TAROLT.with(|t| t.borrow_mut().korabbi = Some(korabbi.clone()))
        }
        _ => {}
    }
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

/// Kilépéskor ennyit várunk a szerkesztések sorában futó írásra.
const KILEPESI_HATARIDO: Duration = Duration::from_secs(30);

/// A bekötés őrzője: az időzítőt és a fájlíró szálat tartja. Kilépéskor
/// bevárja a futó szálat, alkalmazza az eredményét, majd a sorban álló
/// kéréseket is lefuttatja sorrendben, hogy egyik se maradjon félbe.
pub(crate) struct Orzo {
    _idozito: Timer,
    szal: Rc<RefCell<Option<std::thread::JoinHandle<()>>>>,
    varakozo: VarakozoSor,
    eredmeny_be: Rc<RefCell<mpsc::Receiver<Eredmeny>>>,
    fut: Rc<Cell<bool>>,
    hatter: Hatter,
}

impl Drop for Orzo {
    fn drop(&mut self) {
        if let Some(szal) = self.szal.borrow_mut().take() {
            let _ = szal.join();
        } else if self.fut.get() {
            // a szerkesztések sorában futó írásnak nincs saját szála: az eredményét várjuk meg
            let eredmeny = self.eredmeny_be.borrow().recv_timeout(KILEPESI_HATARIDO);
            if let Ok(eredmeny) = eredmeny {
                tarolt_frissitese(&eredmeny);
            }
        }
        while let Ok(eredmeny) = self.eredmeny_be.borrow().try_recv() {
            tarolt_frissitese(&eredmeny);
        }
        while let Some(keres) = self.varakozo.borrow_mut().pop_front() {
            let munka = munka_keszitese(keres, self.hatter.gyorstar.clone());
            let eredmeny = std::panic::catch_unwind(std::panic::AssertUnwindSafe(munka));
            if let Ok(eredmeny) = eredmeny {
                tarolt_frissitese(&eredmeny);
            }
        }
    }
}

/// Egy rögzített munka háttérszálon; a futás jelzőjét állítja. A szerkesztő mellett a mentések
/// sorában fut: a PicasaPy azonnal kiírja a szerkesztéseket, ezért a kattintások sorrendje dönt.
fn indit(
    munka: Munka,
    hatter: &Hatter,
    ki: &Sender<Eredmeny>,
    szal: &Rc<RefCell<Option<std::thread::JoinHandle<()>>>>,
    fut: &Rc<Cell<bool>>,
) -> Result<(), String> {
    let ki = ki.clone();
    let iras = move || {
        let eredmeny = std::panic::catch_unwind(std::panic::AssertUnwindSafe(munka))
            .unwrap_or_else(|_| {
                Eredmeny::Masolat(Err(Some("a művelet váratlanul megállt".into())))
            });
        let _ = ki.send(eredmeny);
    };
    if let Some(szerkeszto) = &hatter.szerkeszto {
        if !szerkeszto.iras_a_sorban(Box::new(iras)) {
            return Err("a szerkesztések mentő szála leállt".into());
        }
        fut.set(true);
        return Ok(());
    }
    let foganty = std::thread::Builder::new()
        .name("effektus-vagolap".into())
        .spawn(iras)
        .map_err(|hiba| hiba.to_string())?;
    *szal.borrow_mut() = Some(foganty);
    fut.set(true);
    Ok(())
}

/// A sor elején álló kérés indítása; ha a szál nem indul, a következő kérés
/// indul tovább, a sor nem áll meg. A hibák üzenetét adja vissza.
fn kovetkezo_inditasa(
    varakozo: &VarakozoSor,
    hatter: &Hatter,
    mut indit_munka: impl FnMut(Munka) -> Result<(), String>,
) -> Vec<String> {
    let mut hibak = Vec::new();
    while let Some(keres) = varakozo.borrow_mut().pop_front() {
        match indit_munka(munka_keszitese(keres, hatter.gyorstar.clone())) {
            Ok(()) => break,
            Err(uzenet) => hibak.push(uzenet),
        }
    }
    hibak
}

/// A három menütétel bekötése; a visszaadott értéket a hívó tartja életben.
pub(crate) fn bekot(app: &AppWindow, kezelo: &Kezelo) -> Orzo {
    let (allapot, felulet_ki) = (&kezelo.allapot, kezelo.felulet_ki.clone());
    let hatter = Hatter {
        gyorstar: kezelo.gyorstar.clone(),
        szerkeszto: kezelo.szerkeszto_munkas.clone(),
    };
    let (eredmeny_ki, eredmeny_be) = mpsc::channel::<Eredmeny>();
    let eredmeny_be = Rc::new(RefCell::new(eredmeny_be));
    let fut = Rc::new(Cell::new(false));
    let szal: Rc<RefCell<Option<std::thread::JoinHandle<()>>>> = Rc::new(RefCell::new(None));
    // futás közben érkező kattintás nem vész el: a kérés sorba áll, és a
    // futó munka után indul, a célképet a kattintás rögzíti
    let varakozo: VarakozoSor = Rc::new(RefCell::new(VecDeque::new()));
    let (gyenge, allapot_keres, fut_keres) = (app.as_weak(), Rc::clone(allapot), Rc::clone(&fut));
    let (szal_keres, varakozo_keres) = (Rc::clone(&szal), Rc::clone(&varakozo));
    let hatter_keres = hatter.clone();
    let eredmeny_ki_keres = eredmeny_ki.clone();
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
            varakozo_keres.borrow_mut().push_back(keres);
            if !fut_keres.get() {
                let hibak = kovetkezo_inditasa(&varakozo_keres, &hatter_keres, |munka| {
                    indit(
                        munka,
                        &hatter_keres,
                        &eredmeny_ki_keres,
                        &szal_keres,
                        &fut_keres,
                    )
                });
                for uzenet in &hibak {
                    hiba_mutatasa(&app, uzenet);
                }
            }
        });
    let gyenge = app.as_weak();
    let allapot = Rc::clone(allapot);
    let eredmeny_be_idozito = Rc::clone(&eredmeny_be);
    let varakozo_idozito = Rc::clone(&varakozo);
    let szal_idozito = Rc::clone(&szal);
    let hatter_idozito = hatter.clone();
    let fut_orzo = Rc::clone(&fut);
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(30), move || {
        let Some(app) = gyenge.upgrade() else { return };
        loop {
            let eredmeny = eredmeny_be_idozito.borrow().try_recv();
            let Ok(eredmeny) = eredmeny else { break };
            fut.set(false);
            tarolt_frissitese(&eredmeny);
            match &eredmeny {
                // hibánál a már kiírt mappák képei is azonnal frissülnek
                Eredmeny::Beillesztve(kiirt, eredmeny) => {
                    if let Err(uzenet) = eredmeny {
                        hiba_mutatasa(&app, uzenet);
                    }
                    sorok_frissitese(&allapot, &felulet_ki, kiirt);
                }
                Eredmeny::Visszavonva(kiirt, eredmeny) => {
                    if let Err(uzenet) = eredmeny {
                        hiba_mutatasa(&app, uzenet);
                    }
                    sorok_frissitese(&allapot, &felulet_ki, kiirt);
                }
                Eredmeny::Masolat(Err(Some(uzenet))) => hiba_mutatasa(&app, uzenet),
                // hibás lánc: felületi jelzés nélkül, ahogy a PicasaPyban
                Eredmeny::Masolat(_) => {}
            }
            let hibak = kovetkezo_inditasa(&varakozo_idozito, &hatter_idozito, |munka| {
                indit(munka, &hatter_idozito, &eredmeny_ki, &szal_idozito, &fut)
            });
            for uzenet in &hibak {
                hiba_mutatasa(&app, uzenet);
            }
        }
    });
    Orzo {
        _idozito: idozito,
        szal: Rc::clone(&szal),
        varakozo,
        eredmeny_be,
        fut: fut_orzo,
        hatter,
    }
}

#[cfg(test)]
#[path = "effektus_vagolap_tesztek.rs"]
mod tesztek;
