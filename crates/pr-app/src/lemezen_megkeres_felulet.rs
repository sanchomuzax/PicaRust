//! A lemezen keresés bekötése: a menüpontok és a Ctrl+Enter célpontjai, a fájlkezelő
//! indítása háttérszálon, és a hiba a Társítás hibaablakában.

use crate::lemezen_megkeres::{
    futtat, mappankent_az_elso, Argumentumok, Celpont, Indito, Parancssor, Platform, Varakozas,
};
use crate::megnyitas_ezzel::HIBAABLAK_CIM;
use crate::racsmodell::Allapot;
use crate::{
    AppWindow, AthelyezesAllapot, AthelyezesLap, HelyiMenuAllapot, MenuAllapot, TarsitasAllapot,
};
use slint::{ComponentHandle, Model, SharedString, Timer, TimerMode};
use std::cell::RefCell;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::Duration;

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
struct ValodiIndito;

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

pub fn bekot(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>) -> Orzo {
    bekot_inditoval(app, allapot, Platform::futo(), Arc::new(ValodiIndito))
}

pub fn bekot_inditoval(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    platform: Platform,
    indito: Arc<dyn Indito>,
) -> Orzo {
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
    let fuggoben = Rc::new(RefCell::new(None::<(Vec<PathBuf>, bool)>));
    let (gyenge, allapot_torles, ki) = (app.as_weak(), Rc::clone(allapot), torles_ki.clone());
    app.global::<AthelyezesAllapot>().on_torles_kert(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let Ok(allapot) = allapot_torles.try_borrow() else {
            return;
        };
        let mut utak = allapot.kijelolt_utak();
        if app.get_nezo_nyitva() {
            let nezett = allapot.nezett.and_then(|id| allapot.fotok.get(id));
            utak = nezett.map(|f| f.ut.clone()).into_iter().collect();
        }
        let ki = ki.clone();
        if !utak.is_empty() {
            std::thread::spawn(move || {
                let lomtar = utak.iter().all(|ut| lomtar_gyoker(ut).is_some());
                drop(ki.send(TorlesJel::Kerdes(utak, lomtar)));
            });
        }
    });
    let (gyenge, fuggoben_valasz, ki) = (app.as_weak(), Rc::clone(&fuggoben), torles_ki.clone());
    let felulet = app.global::<AthelyezesAllapot>();
    felulet.on_torles_valasz(move |kod| {
        let Some(app) = gyenge.upgrade() else { return };
        let felulet = app.global::<AthelyezesAllapot>();
        felulet.set_torles_jelolo(false);
        felulet.set_lap(AthelyezesLap::Nincs);
        if let (1, Some((utak, lomtar))) = (kod, fuggoben_valasz.borrow_mut().take()) {
            torlest_indit(utak, lomtar, ki.clone());
        }
    });

    let gyenge = app.as_weak();
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, UTEM, move || {
        let Some(app) = gyenge.upgrade() else { return };
        while let Ok(uzenet) = hiba_be.try_recv() {
            mutasd_a_hibat(&app, &uzenet);
        }
        while let Ok(jel) = torles_be.try_recv() {
            match jel {
                TorlesJel::Kesz(uzenet) => uzenet.iter().for_each(|u| mutasd_a_hibat(&app, u)),
                TorlesJel::Kerdes(utak, lomtar) => {
                    let (cim, uzenet, gomb) = torles_szovege(utak.len(), lomtar);
                    let f = app.global::<AthelyezesAllapot>();
                    f.set_cim(cim.into());
                    f.set_szoveg(uzenet.into());
                    f.set_gomb(gomb.into());
                    f.set_torles_jelolo(true);
                    f.set_lap(AthelyezesLap::Megerosites);
                    *fuggoben.borrow_mut() = Some((utak, lomtar));
                }
            }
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

/// A nézőben a mutatott kép, különben a kijelöltek; mappánként az első.
fn kepek(app: &AppWindow, allapot: &Allapot, kattintott: Option<usize>) -> Vec<Celpont> {
    let ut = |id: usize| allapot.fotok.get(id).map(|foto| foto.ut.clone());
    let mut utak: Vec<PathBuf> = if app.get_nezo_nyitva() {
        allapot.nezett.and_then(ut).into_iter().collect()
    } else {
        allapot.kijelolt_utak()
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
fn megnyitott_mappa(app: &AppWindow) -> Option<PathBuf> {
    let sor = usize::try_from(app.get_aktiv_mappa()).ok()?;
    app.get_mappak()
        .row_data(sor)
        .filter(|elem| elem.fajta == "folder")
        .map(|elem| PathBuf::from(elem.ut.as_str()))
}

// ---- Törlés lemezről (#600): háttérszálon, a PicasaPy szövegeivel ----

pub fn torles_szovege(db: usize, lomtar: bool) -> (&'static str, String, &'static str) {
    let (uzenet, gomb) = match (lomtar, db <= 1) {
        (true, true) => ("Biztosan a Kukába szeretné küldeni a kijelölt fájlt? (Így az összes olyan albumból is el fog tűnni, amelyben eddig látható volt.)".into(), "Kép törlése"),
        (true, false) => (format!("Biztosan a Kukába szeretné küldeni a(z) {db} kijelölt elemet?\n(Így az összes olyan albumból is el fognak tűnni, amelyben eddig láthatók voltak.)"), "Elemek törlése"),
        (false, true) => ("Biztosan végleg törli a kijelölt fájlt? (A művelet nem vonható vissza.)".into(), "Fájl törlése"),
        (false, false) => (format!("Biztosan törli a kijelölt {db} fájlt? (A művelet nem vonható vissza.)"), "Fájlok törlése"),
    };
    ("Elemek törlése", uzenet, gomb)
}

enum TorlesJel {
    Kerdes(Vec<PathBuf>, bool),
    Kesz(Option<String>),
}

fn torlest_indit(utak: Vec<PathBuf>, lomtar: bool, ki: mpsc::Sender<TorlesJel>) {
    std::thread::spawn(move || {
        let hibak = torles_vegrehajt(utak, lomtar, None);
        let uzenet = (!hibak.is_empty()).then(|| hibak.join("\n"));
        drop(ki.send(TorlesJel::Kesz(uzenet)));
    });
}

/// A törlés képenként; a kísérők a következő szeletben jönnek (#600 bontás).
pub fn torles_vegrehajt(utak: Vec<PathBuf>, lomtar: bool, gyoker: Option<PathBuf>) -> Vec<String> {
    let mut hibak = Vec::new();
    for ut in &utak {
        let eredmeny = if lomtar {
            lomtarba(ut, gyoker.as_deref()).map(|_| ())
        } else {
            fs::remove_file(ut)
        };
        if let Err(hiba) = eredmeny {
            hibak.push(if hiba.kind() == io::ErrorKind::NotFound {
                format!("A fájl nem létezik: {}", ut.display())
            } else {
                format!("{}: {hiba}", ut.display())
            });
        }
    }
    hibak
}

#[cfg(unix)]
fn eszkoz(ut: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    let mut aktualis = ut;
    while fs::metadata(aktualis).is_err() {
        aktualis = aktualis.parent()?;
    }
    fs::metadata(aktualis).ok().map(|adat| adat.dev())
}
#[cfg(not(unix))]
fn eszkoz(_ut: &Path) -> Option<u64> {
    None
}

fn azonositok() -> Option<(u32, Vec<u32>)> {
    let allapot = fs::read_to_string("/proc/self/status").ok()?;
    let szam = |nev: &str| -> Option<u32> {
        let sor = allapot.lines().find(|s| s.starts_with(nev))?;
        sor.split_whitespace().nth(1)?.parse().ok()
    };
    Some((szam("Uid:")?, vec![szam("Gid:")?]))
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
#[cfg(not(unix))]
fn irhato(_ut: &Path, _u: u32, _cs: &[u32]) -> bool {
    false
}

/// Lomtár-gyökér a szabvány szerint (saját, megosztott vagy felhasználónkénti).
fn lomtar_gyoker(ut: &Path) -> Option<PathBuf> {
    let alap = std::env::var_os("XDG_DATA_HOME")
        .filter(|u| !u.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    let home = alap.join("Trash");
    if eszkoz(ut).is_some() && eszkoz(ut) == eszkoz(&home) {
        return Some(home);
    }
    let (uid, csoportok) = azonositok()?;
    let mut pont = ut.parent()?.to_path_buf();
    while pont
        .parent()
        .is_some_and(|szulo| eszkoz(szulo) == eszkoz(&pont))
    {
        pont = pont.parent()?.to_path_buf();
    }
    let megosztott = pont.join(".Trash");
    #[cfg(unix)]
    if !megosztott.is_symlink() && megosztott.is_dir() {
        use std::os::unix::fs::MetadataExt;
        if fs::metadata(&megosztott).is_ok_and(|a| a.mode() & 0o1000 != 0) {
            return Some(megosztott.join(uid.to_string()));
        }
    }
    let sajat = pont.join(format!(".Trash-{uid}"));
    (sajat.is_dir() || irhato(&pont, uid, &csoportok)).then_some(sajat)
}

fn szazalek_kodolas(bajtok: &[u8]) -> String {
    let mut ki = String::new();
    for &b in bajtok {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'~' | b'/') {
            ki.push(b as char);
        } else {
            ki.push_str(&format!("%{b:02X}"));
        }
    }
    ki
}

fn torles_datuma() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let eltelt = SystemTime::now().duration_since(UNIX_EPOCH);
    let mp = eltelt.map_or(0, |i| i64::try_from(i.as_secs()).unwrap_or(0));
    let (ev, honap, nap) = crate::oldalsav::naptar_datum(mp).unwrap_or((1970, 1, 1));
    let n = mp.rem_euclid(86_400);
    let (ora, perc, masodperc) = (n / 3600, (n % 3600) / 60, n % 60);
    format!("{ev:04}-{honap:02}-{nap:02}T{ora:02}:{perc:02}:{masodperc:02}")
}

pub fn lomtarba(ut: &Path, gyoker: Option<&Path>) -> io::Result<PathBuf> {
    if !ut.exists() {
        return Err(io::ErrorKind::NotFound.into());
    }
    let lomtar = match gyoker {
        Some(gyoker) => gyoker.to_path_buf(),
        None => lomtar_gyoker(ut)
            .ok_or_else(|| io::Error::other(format!("Nincs elérhető lomtár: {}", ut.display())))?,
    };
    let (fajlok, info_mappa) = (lomtar.join("files"), lomtar.join("info"));
    fs::create_dir_all(&fajlok)?;
    fs::create_dir_all(&info_mappa)?;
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
            Err(hiba) => return Err(hiba),
        }
    };
    let mozgatas = fs::rename(ut, &cel).or_else(|_| {
        let masolas = fs::copy(ut, &cel).and_then(|_| fs::remove_file(ut));
        if masolas.is_err() {
            let _ = fs::remove_file(&cel);
        }
        masolas
    });
    if let Err(hiba) = mozgatas {
        let _ = fs::remove_file(&info);
        return Err(hiba);
    }
    Ok(cel)
}

#[cfg(test)]
mod torles_tesztek {
    use super::{bekot, fs, irhato, lomtarba, torles_szovege, torles_vegrehajt};
    use crate::feladat::Sorban;
    use crate::munkasok::Foto;
    use crate::racsmodell::Allapot;
    use crate::{AthelyezesAllapot, AthelyezesLap};
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::{ComponentHandle, LogicalPosition, PhysicalSize};
    use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

    fn proba_mappa(nev: &str) -> Result<PathBuf, String> {
        let gyoker = std::env::temp_dir().join(format!("pr-torles-{nev}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&gyoker);
        fs::create_dir_all(&gyoker).map_err(|e| e.to_string())?;
        Ok(gyoker)
    }
    fn ir(ut: &PathBuf, tartalom: &[u8]) -> Result<(), String> {
        fs::write(ut, tartalom).map_err(|e| e.to_string())
    }
    fn olvas(ut: &PathBuf) -> Result<Vec<u8>, String> {
        fs::read(ut).map_err(|e| e.to_string())
    }

    #[test]
    fn a_kep_a_lomtarba_kerul_infofajl_parral() -> Result<(), String> {
        let gyoker = proba_mappa("lomtar")?;
        let (kep, lomtar) = (gyoker.join("Nyaralás 100%.jpg"), gyoker.join("Trash"));
        ir(&kep, b"jpeg")?;
        assert!(torles_vegrehajt(vec![kep.clone()], true, Some(lomtar.clone())).is_empty());
        assert!(!kep.exists(), "a kép a helyén maradt");
        let cel = lomtar.join("files/Nyaralás 100%.jpg");
        assert_eq!(olvas(&cel)?, b"jpeg");
        let info =
            String::from_utf8_lossy(&olvas(&lomtar.join("info/Nyaralás 100%.jpg.trashinfo"))?)
                .into_owned();
        assert!(info.contains("Nyaral%C3%A1s%20100%25.jpg"), "{info}");
        let datum = info.split("DeletionDate=").nth(1).unwrap_or("").trim();
        assert!(datum.len() == 19 && &datum[10..11] == "T", "{datum}");
        ir(&kep, b"masik")?;
        let cel2 = lomtarba(&kep, Some(&lomtar)).map_err(|e| e.to_string())?;
        assert_eq!(cel2, lomtar.join("files/Nyaralás 100%_1.jpg"));
        assert!(lomtar.join("info/Nyaralás 100%_1.jpg.trashinfo").exists());
        assert_eq!(olvas(&cel)?, b"jpeg");
        ir(&kep, b"jpeg")?;
        assert!(torles_vegrehajt(vec![kep.clone()], false, None).is_empty() && !kep.exists());
        assert_eq!(torles_vegrehajt(vec![kep], false, None).len(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let (uid, csoportok) = super::azonositok().ok_or("nincs azonosító")?;
            let allit = |m| {
                fs::set_permissions(&gyoker, fs::Permissions::from_mode(m))
                    .map_err(|e| e.to_string())
            };
            allit(0o555)?;
            assert!(!irhato(&gyoker, uid, &csoportok) && !irhato(&gyoker, uid + 1, &[]));
            allit(0o755)?;
            assert!(irhato(&gyoker, uid, &csoportok));
        }
        let _ = fs::remove_dir_all(&gyoker);
        Ok(())
    }

    #[test]
    fn a_megse_gomb_valodi_kattintassal_semmit_sem_torol() -> Result<(), String> {
        let gyoker = proba_mappa("megse")?;
        let kep = gyoker.join("a.jpg");
        ir(&kep, b"jpeg")?;
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::new(Sorban::uj()))));
        allapot.borrow_mut().fotok.push(Foto {
            ut: kep.clone(),
            meret: 4,
            mtime_ns: 0,
        });
        allapot.borrow_mut().kijeloles_frissit(&[0]);
        let _orzo = bekot(&app, &allapot);
        app.global::<AthelyezesAllapot>().invoke_torles_kert();
        let mut varakozas = 0;
        while app.global::<AthelyezesAllapot>().get_lap() != AthelyezesLap::Megerosites
            && varakozas < 100
        {
            slint::platform::update_timers_and_animations();
            std::thread::sleep(std::time::Duration::from_millis(20));
            varakozas += 1;
        }
        let felulet = app.global::<AthelyezesAllapot>();
        assert_eq!(felulet.get_lap(), AthelyezesLap::Megerosites);
        assert_eq!(felulet.get_cim().as_str(), "Elemek törlése");
        assert_eq!(felulet.get_gomb().as_str(), "Kép törlése");
        let hely = LogicalPosition::new(650.0, 366.0);
        let gomb = PointerEventButton::Left;
        for esemeny in [
            WindowEvent::PointerMoved { position: hely },
            WindowEvent::PointerPressed {
                position: hely,
                button: gomb,
            },
            WindowEvent::PointerReleased {
                position: hely,
                button: gomb,
            },
        ] {
            app.window().dispatch_event(esemeny);
        }
        assert_eq!(felulet.get_lap(), AthelyezesLap::Nincs);
        assert!(!felulet.get_torles_jelolo(), "a törlésjelölő beragadt");
        std::thread::sleep(std::time::Duration::from_millis(300));
        slint::platform::update_timers_and_animations();
        assert!(kep.exists(), "Mégse után a fájl eltűnt");
        let _ = fs::remove_dir_all(&gyoker);
        Ok(())
    }

    #[test]
    fn a_megerosites_szovege_a_picasapy_negy_aga_szo_szerint() {
        let esetek = [
            (1, true, "Kép törlése", "Biztosan a Kukába szeretné küldeni a kijelölt fájlt? (Így az összes olyan albumból is el fog tűnni, amelyben eddig látható volt.)"),
            (3, true, "Elemek törlése", "Biztosan a Kukába szeretné küldeni a(z) 3 kijelölt elemet?\n(Így az összes olyan albumból is el fognak tűnni, amelyben eddig láthatók voltak.)"),
            (1, false, "Fájl törlése", "Biztosan végleg törli a kijelölt fájlt? (A művelet nem vonható vissza.)"),
            (2, false, "Fájlok törlése", "Biztosan törli a kijelölt 2 fájlt? (A művelet nem vonható vissza.)"),
        ];
        for (db, l, g, u) in esetek {
            assert_eq!(torles_szovege(db, l), ("Elemek törlése", u.into(), g));
        }
    }
}
