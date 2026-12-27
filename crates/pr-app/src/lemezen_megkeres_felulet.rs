//! A lemezen keresés bekötése: a menüpontok és a Ctrl+Enter célpontjai, a fájlkezelő
//! indítása háttérszálon, és a hiba a Társítás hibaablakában.
use crate::felulet::athelyezes_felulet::mappa_felulet::torlest_elutasit;
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::lemezen_megkeres::{
    futtat, mappankent_az_elso, Argumentumok, Celpont, Indito, Parancssor, Platform, Varakozas,
};
use crate::megnyitas_ezzel::HIBAABLAK_CIM;
use crate::racsmodell::Allapot;
use crate::{
    AppWindow, AthelyezesAllapot, AthelyezesLap, HelyiMenuAllapot, MenuAllapot, TarsitasAllapot,
};
use slint::{ComponentHandle, Model, SharedString, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
/// Milyen sűrűn nézzük meg, jött-e hiba a háttérszálról.
const UTEM: Duration = Duration::from_millis(30);
/// Amire a menüpont vagy a billentyű vonatkozik.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cel {
    /// A kijelölt képek (a nézőben a mutatott kép).
    Kepek,
    /// Ugyanaz a kép helyi menüjéből: kijelölés híján a jobb kattintott kép.
    HelyiKepek,
    /// A megnyitott mappa.
    Mappa,
    /// A jobb kattintott mappa.
    HelyiMappa,
}
impl Cel {
    const MIND: [Self; 4] = [Self::Kepek, Self::HelyiKepek, Self::Mappa, Self::HelyiMappa];
    /// A `MenuAllapot.lemezen-kerve` visszahívás paramétere.
    pub fn azonosito(self) -> &'static str {
        match self {
            Self::Kepek => "kepek",
            Self::HelyiKepek => "helyi-kepek",
            Self::Mappa => "mappa",
            Self::HelyiMappa => "helyi-mappa",
        }
    }
}
/// A rendszer fájlkezelőjét elindító indító.
pub(crate) struct ValodiIndito;
impl Indito for ValodiIndito {
    fn indit(&self, parancs: &Parancssor) -> io::Result<Varakozas> {
        let mut folyamat = Command::new(parancs.program);
        match &parancs.argumentumok {
            Argumentumok::Nyers(sor) => nyersen(&mut folyamat, sor),
            Argumentumok::Lista(lista) => {
                folyamat.args(lista);
            }
        }
        let mut gyerek = folyamat
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Box::new(move || gyerek.wait().map(kilepesi_kod)))
    }
}
/// Idézés nélkül adja át a sort: a szabványos idézéssel az Intéző rossz mappát nyit.
#[cfg(windows)]
fn nyersen(folyamat: &mut Command, sor: &OsStr) {
    use std::os::windows::process::CommandExt;
    folyamat.raw_arg(sor);
}
#[cfg(not(windows))]
fn nyersen(folyamat: &mut Command, sor: &OsStr) {
    folyamat.arg(sor);
}
/// Jelzéssel megölt folyamatnál a jelzés ellentettje, mint a PicasaPy-ban.
#[cfg(unix)]
fn kilepesi_kod(allapot: ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    allapot
        .code()
        .or_else(|| allapot.signal().map(|jelzes| -jelzes))
        .unwrap_or(-1)
}
#[cfg(not(unix))]
fn kilepesi_kod(allapot: ExitStatus) -> i32 {
    allapot.code().unwrap_or(-1)
}
/// A bekötés élettartamát tartó érték: a hibákat átvevő időzítő.
pub struct Orzo {
    _idozito: Timer,
}
pub fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    felulet_ki: mpsc::Sender<FeluletiEsemeny>,
    gyorstar: PathBuf,
    iro: Option<Rc<crate::beallitas_tar::BeallitasIro>>,
) -> Orzo {
    bekot_inditoval(
        app,
        allapot,
        Platform::futo(),
        Arc::new(ValodiIndito),
        felulet_ki,
        None,
        (Some(gyorstar), iro),
    )
}
pub type LomtarHivas = dyn Fn(&Path, Option<&Path>) -> Result<PathBuf, TorlesHiba> + Send + Sync;
pub type LomtarFuggveny = Arc<LomtarHivas>;
type Tarolas = (
    Option<PathBuf>,
    Option<Rc<crate::beallitas_tar::BeallitasIro>>,
);
pub fn bekot_inditoval(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    platform: Platform,
    indito: Arc<dyn Indito>,
    felulet_ki: mpsc::Sender<FeluletiEsemeny>,
    mero_lomtar: Option<PathBuf>,
    tarolas: Tarolas,
) -> Orzo {
    bekot_lomtarral(
        app,
        allapot,
        platform,
        indito,
        felulet_ki,
        (mero_lomtar, Arc::new(lomtarba)),
        tarolas,
    )
}
pub fn bekot_lomtarral(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    platform: Platform,
    indito: Arc<dyn Indito>,
    felulet_ki: mpsc::Sender<FeluletiEsemeny>,
    (mero_lomtar, lomtar_fuggveny): (Option<PathBuf>, LomtarFuggveny),
    tarolas: Tarolas,
) -> Orzo {
    let (gyorstar, iro) = tarolas;
    let (hiba_ki, hiba_be) = mpsc::channel::<String>();
    let gyenge = app.as_weak();
    let allapot_lemezen = Rc::clone(allapot);
    app.global::<MenuAllapot>()
        .on_lemezen_kerve(move |azonosito| {
            let Some(app) = gyenge.upgrade() else { return };
            let Some(cel) = Cel::MIND
                .into_iter()
                .find(|cel| cel.azonosito() == azonosito.as_str())
            else {
                return;
            };
            let celok = celpontok(&app, &allapot_lemezen, cel);
            if celok.is_empty() {
                return;
            }
            let indito = Arc::clone(&indito);
            let hiba_ki = hiba_ki.clone();
            let szal = std::thread::Builder::new()
                .name("lemezen-megkeres".to_string())
                .spawn(move || {
                    futtat(platform, &celok, indito.as_ref(), &|uzenet| {
                        // bezárt programnál nincs, akinek jelenteni
                        drop(hiba_ki.send(uzenet));
                    });
                });
            if let Err(hiba) = szal {
                mutasd_a_hibat(&app, &hiba.to_string());
            }
        });
    // az ablak gombja; az éles programban a Társítás ugyanezt köti be
    let gyenge = app.as_weak();
    app.global::<TarsitasAllapot>().on_hiba_bezar(move || {
        if let Some(app) = gyenge.upgrade() {
            app.global::<TarsitasAllapot>()
                .set_hiba(SharedString::default());
        }
    });
    let (torles_ki, torles_be) = mpsc::channel::<TorlesJel>();
    let fuggoben = Rc::new(RefCell::new(None::<TorlesCsoportok>));
    let folyamatban = Rc::new(Cell::new(false));
    let futo_vegleges = Rc::new(Cell::new(0usize));
    let azonnali_sor = Rc::new(RefCell::new((
        Vec::<PathBuf>::new(),
        None::<Instant>,
        None::<Instant>,
    )));
    let mero_lomtar = Rc::new(mero_lomtar);
    let (gyenge, allapot_torles, ki) = (app.as_weak(), Rc::clone(allapot), torles_ki.clone());
    let mero_lomtar_kert = Rc::clone(&mero_lomtar);
    let gyorstar = Rc::new(gyorstar);
    let gyorstar_kert = Rc::clone(&gyorstar);
    let folyamatban_kert = Rc::clone(&folyamatban);
    let azonnali_kert = Rc::clone(&azonnali_sor);
    let lomtar_kert = Arc::clone(&lomtar_fuggveny);
    app.global::<AthelyezesAllapot>().on_torles_kert(move || {
        let Some(app) = gyenge.upgrade() else { return };
        if folyamatban_kert.get()
            || app.global::<AthelyezesAllapot>().get_lap() != AthelyezesLap::Nincs
            || torlest_elutasit(&app)
        {
            return;
        }
        let Ok(allapot) = allapot_torles.try_borrow() else {
            return;
        };
        app.global::<AthelyezesAllapot>().set_torles_azonnali(false);
        *azonnali_kert.borrow_mut() = (Vec::new(), None, None);
        let mut utak = allapot.kijelolt_utak();
        if app.get_nezo_nyitva() {
            utak = allapot.nezo_celkep_ut().into_iter().collect();
        }
        let ki = ki.clone();
        let mero_lomtar = (*mero_lomtar_kert).clone();
        let gyorstar = (*gyorstar_kert).clone();
        let lomtar_fuggveny = Arc::clone(&lomtar_kert);
        if !utak.is_empty() {
            folyamatban_kert.set(true);
            std::thread::spawn(move || {
                let csoportok = torles_windows::torles_csoportok(utak, |ut| {
                    lomtarba_kerulhet(ut, mero_lomtar.is_some())
                });
                let (mut kerdesek, mut jovahagyott) = (Vec::new(), Vec::new());
                for csoport in csoportok {
                    let elnyomva = gyorstar.as_deref().is_some_and(|gyorstar| {
                        crate::beallitas_tar::ertek(
                            gyorstar,
                            torles_windows::torles_kulcs(csoport.1),
                        )
                        .as_deref()
                            == Some("true")
                    });
                    if elnyomva {
                        jovahagyott.push(csoport)
                    } else {
                        kerdesek.push(csoport)
                    }
                }
                if kerdesek.is_empty() {
                    torles_windows::torlest_indit(jovahagyott, mero_lomtar, ki, &lomtar_fuggveny);
                } else {
                    drop(ki.send(TorlesJel::Kerdes((kerdesek, jovahagyott))));
                }
            });
        }
    });
    let (gyenge, fuggoben_valasz, ki) = (app.as_weak(), Rc::clone(&fuggoben), torles_ki.clone());
    let mero_lomtar_valasz = Rc::clone(&mero_lomtar);
    let (folyamatban_valasz, futo_valasz) = (Rc::clone(&folyamatban), Rc::clone(&futo_vegleges));
    let azonnali_valasz = Rc::clone(&azonnali_sor);
    let lomtar_valasz = Arc::clone(&lomtar_fuggveny);
    let felulet = app.global::<AthelyezesAllapot>();
    felulet.on_torles_valasz(move |kod| {
        let Some(app) = gyenge.upgrade() else { return };
        let felulet = app.global::<AthelyezesAllapot>();
        if felulet.get_torles_azonnali() {
            let mut allapot = azonnali_valasz.borrow_mut();
            if torles_windows::vegleges_torles_dupla_valasz(kod, allapot.1, allapot.2) {
                return;
            }
            if !allapot.0.is_empty() {
                let ut = allapot.0.remove(0);
                if kod == 1 {
                    futo_valasz.set(futo_valasz.get() + 1);
                    torles_windows::azonnali_torlest_indit(ut, ki.clone());
                    allapot.2 = None;
                }
                if allapot.0.is_empty() {
                    allapot.2 = None;
                    felulet.set_torles_azonnali(false);
                    felulet.set_torles_jelolo(false);
                    felulet.set_lap(AthelyezesLap::Nincs);
                    folyamatban_valasz.set(futo_valasz.get() > 0);
                } else {
                    torles_windows::azonnali_kerdes_mutat(&felulet);
                    allapot.1 = Some(Instant::now());
                    allapot.2 = (kod == 0).then(Instant::now);
                }
            }
            return;
        }
        let fuggoben = fuggoben_valasz.borrow_mut().take();
        if let Some((mut kerdesek, mut jovahagyott)) = fuggoben {
            let (utak, lomtar) = kerdesek.remove(0);
            if kod == 1 {
                if felulet.get_torles_ne_kerdezzen() {
                    if let Some(iro) = &iro {
                        iro.ment(vec![(
                            torles_windows::torles_kulcs(lomtar),
                            crate::mappalista_nezet::TaroltErtek::Logikai(true),
                        )]);
                    }
                }
                jovahagyott.push((utak, lomtar));
            }
            felulet.set_torles_ne_kerdezzen(false);
            if let Some((utak, lomtar)) = kerdesek.first() {
                torles_windows::kerdes_mutat(&felulet, utak.len(), *lomtar);
                *fuggoben_valasz.borrow_mut() = Some((kerdesek, jovahagyott));
                return;
            }
            felulet.set_torles_azonnali(false);
            felulet.set_torles_jelolo(false);
            felulet.set_lap(AthelyezesLap::Nincs);
            if jovahagyott.is_empty() {
                folyamatban_valasz.set(false);
            } else {
                torles_windows::torlest_indit(
                    jovahagyott,
                    (*mero_lomtar_valasz).clone(),
                    ki.clone(),
                    &lomtar_valasz,
                );
            }
        }
    });
    let gyenge = app.as_weak();
    let (folyamatban_idozito, futo_idozito) = (Rc::clone(&folyamatban), Rc::clone(&futo_vegleges));
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, UTEM, move || {
        let Some(app) = gyenge.upgrade() else { return };
        while let Ok(uzenet) = hiba_be.try_recv() {
            mutasd_a_hibat(&app, &uzenet);
        }
        while let Ok(jel) = torles_be.try_recv() {
            match jel {
                TorlesJel::Kesz(toroltek, uzenet, azonnali) => {
                    if !toroltek.is_empty() {
                        drop(felulet_ki.send(FeluletiEsemeny::TorlesKesz(toroltek)));
                    }
                    uzenet.iter().for_each(|u| mutasd_a_hibat(&app, u));
                    // amíg kép vár kérdésre vagy jóváhagyott törlés fut, nem kérhető újra
                    if futo_idozito.get() > 0 && azonnali.is_empty() {
                        futo_idozito.set(futo_idozito.get() - 1);
                    }
                    let sor = &mut azonnali_sor.borrow_mut().0;
                    sor.extend(azonnali);
                    folyamatban_idozito.set(!sor.is_empty() || futo_idozito.get() > 0);
                }
                TorlesJel::Kerdes(csoportok) => {
                    let (utak, lomtar) = &csoportok.0[0];
                    let f = app.global::<AthelyezesAllapot>();
                    if f.get_lap() != AthelyezesLap::Nincs {
                        f.set_torles_azonnali(false);
                        f.set_torles_jelolo(false);
                        folyamatban_idozito.set(false);
                        continue;
                    }
                    torles_windows::kerdes_mutat(&f, utak.len(), *lomtar);
                    *fuggoben.borrow_mut() = Some(csoportok);
                }
            }
        }
        if torles_windows::azonnali_kerdes_nyilhat(&app) && !azonnali_sor.borrow().0.is_empty() {
            torles_windows::azonnali_kerdes_mutat(&app.global::<AthelyezesAllapot>());
            // az előző ablakra szánt dupla kattintás ne törölhessen véglegesen
            azonnali_sor.borrow_mut().1 = Some(Instant::now());
        }
    });
    Orzo { _idozito: idozito }
}
fn mutasd_a_hibat(app: &AppWindow, uzenet: &str) {
    let ablak = app.global::<TarsitasAllapot>();
    ablak.set_hiba_cim(HIBAABLAK_CIM.magyar.into());
    ablak.set_hiba(uzenet.into());
}
fn celpontok(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>, cel: Cel) -> Vec<Celpont> {
    let Ok(allapot) = allapot.try_borrow() else {
        return Vec::new();
    };
    let mappa = match cel {
        Cel::Kepek => return kepek(app, &allapot, None),
        Cel::HelyiKepek => {
            let kattintott = app.global::<HelyiMenuAllapot>().get_kattintott();
            return kepek(app, &allapot, usize::try_from(kattintott).ok());
        }
        Cel::Mappa => megnyitott_mappa(app).or_else(|| allapot.mappa_ut(0)),
        Cel::HelyiMappa => Some(app.global::<HelyiMenuAllapot>().get_mappa_ut())
            .filter(|ut| !ut.is_empty())
            .map(|ut| PathBuf::from(ut.as_str())),
    };
    mappa.into_iter().map(Celpont::Mappa).collect()
}
/// A nézőben a parancsok célképe, különben a kijelöltek; mappánként az első.
fn kepek(app: &AppWindow, allapot: &Allapot, kattintott: Option<usize>) -> Vec<Celpont> {
    let ut = |id: usize| allapot.fotok.get(id).map(|foto| foto.ut.clone());
    let mut utak: Vec<PathBuf> = match crate::keptalca::felulet::lemez_celok() {
        Some(celok) => celok,
        None if app.get_nezo_nyitva() => allapot.nezo_celkep_ut().into_iter().collect(),
        None => allapot.kijelolt_utak(),
    };
    if utak.is_empty() {
        utak.extend(kattintott.and_then(ut));
    }
    mappankent_az_elso(&utak)
        .into_iter()
        .map(Celpont::Kep)
        .collect()
}
/// Az oldalsáv aktív mappasora.
pub(crate) fn megnyitott_mappa(app: &AppWindow) -> Option<PathBuf> {
    let sor = usize::try_from(app.get_aktiv_mappa()).ok()?;
    app.get_mappak()
        .row_data(sor)
        .filter(|elem| elem.fajta == "folder")
        .map(|elem| PathBuf::from(elem.ut.as_str()))
}
type TorlesCsoportok = (Vec<(Vec<PathBuf>, bool)>, Vec<(Vec<PathBuf>, bool)>);
enum TorlesJel {
    Kerdes(TorlesCsoportok),
    Kesz(Vec<PathBuf>, Option<String>, Vec<PathBuf>),
}
#[cfg(unix)]
fn nev_bajtok(nev: &OsStr) -> Vec<u8> {
    std::os::unix::ffi::OsStrExt::as_bytes(nev).to_vec()
}
#[cfg(not(unix))]
fn nev_bajtok(nev: &OsStr) -> Vec<u8> {
    nev.to_string_lossy().into_owned().into_bytes()
}
fn kiserok(ut: &Path) -> Vec<PathBuf> {
    let Some(szulo) = ut.parent() else {
        return Vec::new();
    };
    let Some(nev) = ut.file_name() else {
        return Vec::new();
    };
    let nev_b = nev_bajtok(nev);
    let pont = nev_b.iter().rposition(|&b| b == b'.');
    let (torzs, kit): (&[u8], &[u8]) = match pont {
        Some(p) => (&nev_b[..p], &nev_b[p + 1..]),
        None => (&nev_b[..], &[]),
    };
    let mut talalt = Vec::new();
    for mappa_nev in ["Originals", ".picasaoriginals"] {
        let mappa = szulo.join(mappa_nev);
        if !mappa.is_dir() {
            continue;
        }
        let eredeti = mappa.join(nev);
        if eredeti.is_file() {
            talalt.push(eredeti);
        }
        for hely in [mappa.join(".picasapy-snapshots"), mappa] {
            let regi_hely = !hely.ends_with(".picasapy-snapshots");
            let Ok(bejegyzesek) = fs::read_dir(&hely) else {
                continue;
            };
            let mut pillanatok: Vec<(u64, PathBuf)> = bejegyzesek
                .filter_map(|bejegyzes| bejegyzes.ok())
                .filter_map(|bejegyzes| {
                    let bej_nev = bejegyzes.file_name();
                    let b = nev_bajtok(&bej_nev);
                    let kozep = b
                        .strip_prefix(torzs)?
                        .strip_prefix(b".".as_slice())?
                        .strip_suffix(kit)?
                        .strip_suffix(b".".as_slice())?;
                    if kozep.is_empty() || !kozep.iter().all(u8::is_ascii_digit) {
                        return None;
                    }
                    let szam: u64 = std::str::from_utf8(kozep).ok()?.parse().ok()?;
                    (bejegyzes.path().is_file() && !(regi_hely && szulo.join(&bej_nev).exists()))
                        .then_some((szam, bejegyzes.path()))
                })
                .collect();
            pillanatok.sort();
            let pillanatok = pillanatok.into_iter().map(|(_, ut)| ut);
            talalt.extend(pillanatok.flat_map(crate::mentes_masolat::eredeti::allapottal));
        }
    }
    talalt
}
fn ini_szakaszok_torlese(fajlok: &[PathBuf]) {
    for kisero in fajlok {
        let (Some(szulo), Some(nev)) =
            (kisero.parent(), kisero.file_name().and_then(|n| n.to_str()))
        else {
            continue;
        };
        let ini = szulo.join(".picasa.ini");
        if pr_ini::iras::van_szakasz(&ini, nev).unwrap_or(false) {
            let nev = nev.to_string();
            drop(pr_ini::iras::dokumentum_frissit(&ini, true, |dok| {
                dok.szakasz_torolve(&nev)
            }));
        }
    }
}
fn ures_mappak_takaritasa(kiserok: &[PathBuf]) {
    let mut mappak: Vec<PathBuf> = kiserok
        .iter()
        .filter_map(|kisero| kisero.parent().map(Path::to_path_buf))
        .collect();
    mappak.sort_by_key(|m| std::cmp::Reverse(m.components().count()));
    mappak.dedup();
    let torolheto = |m: &Path| {
        matches!(
            m.file_name().and_then(|n| n.to_str()),
            Some("Originals" | ".picasaoriginals" | ".picasapy-snapshots")
        )
    };
    for mappa in mappak {
        if torolheto(&mappa) {
            drop(fs::remove_dir(&mappa));
        }
        if let Some(szulo) = mappa.parent().filter(|sz| torolheto(sz)) {
            drop(fs::remove_dir(szulo));
        }
    }
}
fn mozgat(honnan: &Path, hova: &Path) -> io::Result<()> {
    if fs::rename(honnan, hova).is_ok() {
        return Ok(());
    }
    let ido = fs::metadata(honnan).and_then(|a| a.modified()).ok();
    fs::copy(honnan, hova)?;
    if let Some(ido) = ido {
        if let Ok(fajl) = fs::OpenOptions::new().write(true).open(hova) {
            drop(fajl.set_modified(ido));
        }
    }
    fs::remove_file(honnan)
}
fn ott_maradt_uzenet(maradtak: &[PathBuf]) -> String {
    let helyek: Vec<String> = maradtak.iter().map(|u| u.display().to_string()).collect();
    format!("A kép törlődött, de a hozzá tartozó megőrzött változatot nem sikerült eltávolítani: {}. Amíg ott van, helyet foglal, és ha ugyanezen a néven új kép kerül a mappába, a visszaállítás egy IDEGEN fénykép változatát adná vissza - érdemes kézzel törölni.", helyek.join(", "))
}
/// A kép a Lomtárba kerülhet. Windowson mindig: `false` esetén a program végleges törlést kérne.
fn lomtarba_kerulhet(ut: &Path, mero_lomtar: bool) -> bool {
    mero_lomtar || cfg!(windows) || lomtar_gyoker(ut).is_some()
}
/// A kép saját `.picasa.ini` szakasza megmarad (PicasaPy): visszaállításkor a csillag is visszatér.
fn kep_torlese(
    ut: &Path,
    lomtar: bool,
    gyoker: Option<&Path>,
    lomtar_fuggveny: &LomtarHivas,
) -> Result<Option<String>, TorlesHiba> {
    let kiserok = kiserok(ut);
    if lomtar && gyoker.is_none() && cfg!(windows) {
        // a rendszer lomtárból nincs visszaút: előbb a kép, utána a kísérők
        lomtar_fuggveny(ut, None)?;
        let (maradtak, elmentek): (Vec<PathBuf>, Vec<PathBuf>) = kiserok
            .into_iter()
            .partition(|k| lomtar_fuggveny(k, None).is_err());
        ini_szakaszok_torlese(&elmentek);
        ures_mappak_takaritasa(&[maradtak.clone(), elmentek].concat());
        return Ok((!maradtak.is_empty()).then(|| ott_maradt_uzenet(&maradtak)));
    }
    if lomtar {
        let mut elvittek: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut eredmeny = Ok(());
        for kisero in &kiserok {
            match lomtar_fuggveny(kisero, gyoker) {
                Ok(cel) => elvittek.push((kisero.clone(), cel)),
                Err(hiba) => {
                    eredmeny = Err(hiba);
                    break;
                }
            }
        }
        if eredmeny.is_ok() {
            eredmeny = lomtar_fuggveny(ut, gyoker).map(|_| ());
        }
        if let Err(hiba) = eredmeny {
            let mut maradtak = Vec::new();
            for (eredeti, lomtarban) in elvittek.iter().rev() {
                let vissza = eredeti
                    .parent()
                    .map(fs::create_dir_all)
                    .transpose()
                    .and_then(|_| mozgat(lomtarban, eredeti));
                if vissza.is_err() {
                    maradtak.push((eredeti.clone(), lomtarban.clone()));
                } else if let Some(info_mappa) = lomtarban.parent().and_then(|f| f.parent()) {
                    let nev = lomtarban.file_name().unwrap_or_default();
                    let mut info_nev = nev.to_os_string();
                    info_nev.push(".trashinfo");
                    drop(fs::remove_file(info_mappa.join("info").join(info_nev)));
                }
            }
            if maradtak.is_empty() {
                return Err(hiba);
            }
            let hol: Vec<String> = maradtak
                .iter()
                .map(|(_, l)| l.display().to_string())
                .collect();
            let honnan: Vec<String> = maradtak
                .iter()
                .map(|(e, _)| e.display().to_string())
                .collect();
            return Err(TorlesHiba::Uzenet(format!(
                "{hiba} FIGYELEM: a kép nem került a lomtárba, a hozzá tartozó megőrzött változatot viszont már nem sikerült onnan visszahozni. A lomtárban maradt: {}. Amíg nincs a kép mellett, a „Vissza az eredetihez” nem talál semmit, és ha ÚJRA MENTI a képet, a program a mostani, szerkesztett állapotot fogja eredetinek tekinteni - az érintetlen változat véglegesen elveszne. Ne mentse újra a képet, amíg ezt a fájlt a lomtárból vissza nem állította ide: {}.",
                hol.join(", "),
                honnan.join(", ")
            )));
        }
        ini_szakaszok_torlese(&kiserok);
        ures_mappak_takaritasa(&kiserok);
        return Ok(None);
    }
    fs::remove_file(ut).map_err(|hiba| TorlesHiba::Uzenet(format!("{}: {hiba}", ut.display())))?;
    let maradtak: Vec<PathBuf> = kiserok
        .iter()
        .filter(|kisero| fs::remove_file(kisero).is_err())
        .cloned()
        .collect();
    let elmentek: Vec<PathBuf> = kiserok
        .iter()
        .filter(|kisero| !maradtak.contains(kisero))
        .cloned()
        .collect();
    ini_szakaszok_torlese(&elmentek);
    ures_mappak_takaritasa(&kiserok);
    Ok((!maradtak.is_empty()).then(|| ott_maradt_uzenet(&maradtak)))
}
#[cfg(unix)]
fn eszkoz(ut: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    let mut aktualis = ut;
    while fs::metadata(aktualis).is_err() {
        aktualis = aktualis.parent()?
    }
    fs::metadata(aktualis).ok().map(|adat| adat.dev())
}
#[cfg(not(unix))]
fn eszkoz(_ut: &Path) -> Option<u64> {
    None
}
#[cfg(target_os = "linux")]
fn azonositok() -> Option<(u32, Vec<u32>)> {
    let allapot = fs::read_to_string("/proc/self/status").ok()?;
    let szam = |nev: &str| -> Option<u32> {
        let sor = allapot.lines().find(|s| s.starts_with(nev))?;
        sor.split_whitespace().nth(1)?.parse().ok()
    };
    let mut csoportok = vec![szam("Gid:")?];
    if let Some(sor) = allapot.lines().find(|s| s.starts_with("Groups:")) {
        csoportok.extend(
            sor.split_whitespace()
                .skip(1)
                .filter_map(|sz| sz.parse::<u32>().ok()),
        );
    }
    Some((szam("Uid:")?, csoportok))
}
#[cfg(all(unix, not(target_os = "linux")))]
fn azonositok() -> Option<(u32, Vec<u32>)> {
    None
}
#[cfg(unix)]
fn irhato(ut: &Path, u: u32, cs: &[u32]) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(adat) = fs::metadata(ut) else {
        return false;
    };
    let bit = if adat.uid() == u {
        0o200
    } else if cs.contains(&adat.gid()) {
        0o020
    } else {
        0o002
    };
    adat.mode() & bit != 0
}
fn lomtar_gyoker(ut: &Path) -> Option<PathBuf> {
    let alap = std::env::var_os("XDG_DATA_HOME")
        .filter(|u| !u.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    let home = alap.join("Trash");
    if eszkoz(ut).is_some() && eszkoz(ut) == eszkoz(&home) {
        return Some(home);
    }
    #[cfg(not(unix))]
    return None;
    #[cfg(unix)]
    {
        let (uid, csoportok) = azonositok()?;
        let mut pont = ut.parent()?.to_path_buf();
        while pont
            .parent()
            .is_some_and(|szulo| eszkoz(szulo) == eszkoz(&pont))
        {
            pont = pont.parent()?.to_path_buf();
        }
        let megosztott = pont.join(".Trash");
        if !megosztott.is_symlink() && megosztott.is_dir() {
            use std::os::unix::fs::MetadataExt;
            if fs::metadata(&megosztott).is_ok_and(|a| a.mode() & 0o1000 != 0) {
                return Some(megosztott.join(uid.to_string()));
            }
        }
        let sajat = pont.join(format!(".Trash-{uid}"));
        (sajat.is_dir() || irhato(&pont, uid, &csoportok)).then_some(sajat)
    }
}
fn szazalek_kodolas(bajtok: &[u8]) -> String {
    bajtok
        .iter()
        .map(|&b| {
            if b.is_ascii_alphanumeric() || b"_.-~/".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn torles_datuma() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let eltelt = SystemTime::now().duration_since(UNIX_EPOCH);
    let utc_mp = eltelt.map_or(0, |i| i64::try_from(i.as_secs()).unwrap_or(0));
    let mp = utc_mp + i64::from(pr_index::helyi_eltolas(utc_mp).unwrap_or(0));
    let (ev, honap, nap) = crate::oldalsav::naptar_datum(mp).unwrap_or((1970, 1, 1));
    let n = mp.rem_euclid(86_400);
    let (ora, perc, masodperc) = (n / 3600, (n % 3600) / 60, n % 60);
    format!("{ev:04}-{honap:02}-{nap:02}T{ora:02}:{perc:02}:{masodperc:02}")
}
pub fn lomtarba(ut: &Path, gyoker: Option<&Path>) -> Result<PathBuf, TorlesHiba> {
    if !ut.exists() {
        return Err(io::Error::from(io::ErrorKind::NotFound).into());
    }
    #[cfg(windows)]
    if gyoker.is_none() {
        return torles_windows::rendszer_lomtarba(ut);
    }
    let lomtar = match gyoker {
        Some(gyoker) => gyoker.to_path_buf(),
        None => lomtar_gyoker(ut).ok_or_else(|| {
            TorlesHiba::Uzenet(format!("Nincs elérhető lomtár: {}", ut.display()))
        })?,
    };
    let (fajlok, info_mappa) = (lomtar.join("files"), lomtar.join("info"));
    fs::create_dir_all(&fajlok).map_err(TorlesHiba::from)?;
    fs::create_dir_all(&info_mappa).map_err(TorlesHiba::from)?;
    let nev_os = ut.file_name().unwrap_or_default();
    let nev = nev_os.to_string_lossy().into_owned();
    let abszolut = ut.canonicalize().unwrap_or_else(|_| ut.to_path_buf());
    #[cfg(unix)]
    let ut_bajtok = std::os::unix::ffi::OsStrExt::as_bytes(abszolut.as_os_str()).to_vec();
    #[cfg(not(unix))]
    let ut_bajtok = abszolut.to_string_lossy().into_owned().into_bytes();
    let (kodolt, datum) = (szazalek_kodolas(&ut_bajtok), torles_datuma());
    let tartalom = format!("[Trash Info]\nPath={kodolt}\nDeletionDate={datum}\n");
    let mut sorszam = 0_u32;
    let (cel, info) = loop {
        let jelolt = match (sorszam, nev.split_once('.')) {
            (0, _) => nev.clone(),
            (_, Some((torzs, kit))) => format!("{torzs}_{sorszam}.{kit}"),
            _ => format!("{nev}_{sorszam}"),
        };
        let cel = fajlok.join(&jelolt);
        let info = info_mappa.join(format!("{jelolt}.trashinfo"));
        if cel.exists() {
            sorszam += 1;
            continue;
        }
        let mut beallitas = fs::OpenOptions::new();
        beallitas.write(true).create_new(true);
        let letrehozas = beallitas
            .open(&info)
            .and_then(|mut f| std::io::Write::write_all(&mut f, tartalom.as_bytes()));
        match letrehozas {
            Ok(()) => break (cel, info),
            Err(hiba) if hiba.kind() == io::ErrorKind::AlreadyExists => sorszam += 1,
            Err(hiba) => return Err(hiba.into()),
        }
    };
    let mozgatas = mozgat(ut, &cel);
    if mozgatas.is_err() {
        let _ = fs::remove_file(&cel);
    }
    if let Err(hiba) = mozgatas {
        let _ = fs::remove_file(&info);
        return Err(hiba.into());
    }
    Ok(cel)
}

#[cfg(test)]
#[path = "lemezen_torles_tesztek.rs"]
mod torles_tesztek;
#[path = "lemezen_torles_windows.rs"]
pub(crate) mod torles_windows;
use torles_windows::TorlesHiba;
#[cfg(test)]
use torles_windows::{
    torles_csoportok, torles_szovege, torles_vegrehajt, torles_vegrehajt_azonnalival,
};
