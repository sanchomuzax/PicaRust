//! A program asztali fájlja és képei a felhasználó adatmappájában Linuxon (#1147).
//!
//! Wayland alatt az ablakkezelő a program azonosítójához tartozó asztali fájlból veszi az
//! ikont, ezért induláskor, háttérszálon a helyére tesszük az asztali fájlt és a képeket,
//! de csak ha hiányoznak vagy eltérnek. Írási hiba csak naplóba kerül, a program tovább
//! indul. Minta: PicasaPy application_platform.py:176-202.

use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Az asztali fájl alapja; az `Exec` sor a futó program teljes útját kapja.
const ASZTALI_ALAP: &str = include_str!("../../../packaging/linux/picarust.desktop");

/// A kész képek mérete és tartalma; a 16 képpontos kézzel igazított kép is éles marad.
const KEPEK: [(u32, &[u8]); 5] = [
    (
        16,
        include_bytes!("../../../assets/logo/picarust-ikon-16.png"),
    ),
    (
        24,
        include_bytes!("../../../assets/logo/picarust-ikon-24.png"),
    ),
    (
        32,
        include_bytes!("../../../assets/logo/picarust-ikon-32.png"),
    ),
    (
        48,
        include_bytes!("../../../assets/logo/picarust-ikon-48.png"),
    ),
    (
        256,
        include_bytes!("../../../assets/logo/picarust-ikon-256.png"),
    ),
];

/// A kész asztali fájl jelzése a felületnek; az ablak veszi át.
static KESZ_JEL: OnceLock<Mutex<Option<mpsc::Receiver<()>>>> = OnceLock::new();

/// A jelzés átvétele; másodszor már üres.
pub(crate) fn kesz_jel_vevo() -> Option<mpsc::Receiver<()>> {
    KESZ_JEL
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|mut vevo| vevo.take())
}

/// Induláskor háttérszálon telepít; a felület szála nem nyúl a lemezhez, és nem
/// vár a lemezre. A kész asztali fájlról jelzést kap, hogy az ablak azonosítója
/// újra beálljon, ha az ablak előbb jött létre, mint ahogy a fájl elkészült.
pub(crate) fn indits_hatterben() {
    let (jel_ki, jel_be) = mpsc::channel();
    if let Ok(mut vevo) = KESZ_JEL.get_or_init(|| Mutex::new(None)).lock() {
        *vevo = Some(jel_be);
    }
    let _ = indits(adatmappa(), std::env::current_exe().ok(), Some(jel_ki));
}

/// A telepítés háttérszála; hiba esetén is csendben véget ér, csak naplóz.
fn indits(
    mappa: Option<PathBuf>,
    program: Option<PathBuf>,
    kesz: Option<mpsc::Sender<()>>,
) -> Option<std::thread::JoinHandle<()>> {
    let indult = std::thread::Builder::new()
        .name("asztali-fajl".to_string())
        .spawn(move || {
            let eredmeny = match (mappa, program) {
                (Some(mappa), Some(program)) => {
                    telepit_belso(&mappa, &program, kesz.as_ref(), &gyorstar_frissit)
                }
                _ => Err("nem található felhasználói adatmappa vagy a program útja".to_string()),
            };
            if let Err(hiba) = eredmeny {
                crate::naplo(&format!("az asztali fájl telepítése nem sikerült: {hiba}"));
            }
        });
    match indult {
        Ok(szal) => Some(szal),
        Err(hiba) => {
            crate::naplo(&format!("az asztali fájl telepítése nem indult el: {hiba}"));
            None
        }
    }
}

/// A felhasználó adatmappája: `XDG_DATA_HOME`, különben a saját mappa `.local/share` része.
/// A viszonylagos `XDG_DATA_HOME` értéket a szabvány szerint figyelmen kívül hagyjuk.
fn adatmappa() -> Option<PathBuf> {
    adatmappa_ertekekbol(
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
    )
}

fn adatmappa_ertekekbol(xdg: Option<PathBuf>, sajat: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(mappa) = xdg.filter(|mappa| mappa.is_absolute()) {
        return Some(mappa);
    }
    sajat
        .filter(|mappa| mappa.is_absolute())
        .map(|mappa| mappa.join(".local").join("share"))
}

/// Az asztali fájl szövege a futó program teljes útjával az `Exec` sorban.
/// Hiba, ha az út nem írható le szövegként, vagy újsor van benne.
fn asztali_szoveg(program: &Path) -> Result<String, String> {
    let exec = format!("Exec={}", idezett_ut(program)?);
    let mut sorok: Vec<String> = ASZTALI_ALAP
        .lines()
        .map(|sor| {
            if sor.starts_with("Exec=") {
                exec.clone()
            } else {
                sor.to_string()
            }
        })
        .collect();
    sorok.push(String::new());
    Ok(sorok.join("\n"))
}

/// Az út idézett alakban, az asztali fájl szabályai szerint, két szinten:
/// előbb az idézett érték jelei kapnak védelmet, azután a szöveg feloldása is,
/// ezért a fordított perjel helyett négy, az idézőjel helyett három perjeles alak lesz,
/// a `$` és a visszafelé dőlt idézőjel elé két perjel kerül, a százalékjel kettőzött.
fn idezett_ut(program: &Path) -> Result<String, String> {
    let ut = program
        .to_str()
        .ok_or_else(|| "a program útja nem szöveg".to_string())?;
    if ut.contains('\n') || ut.contains('\r') {
        return Err("a program útjában újsor van".to_string());
    }
    let mut ki = String::from("\"");
    for jel in ut.chars() {
        match jel {
            '%' => ki.push_str("%%"),
            '\\' => ki.push_str("\\\\\\\\"),
            '"' => ki.push_str("\\\\\\\""),
            '$' => ki.push_str("\\\\$"),
            '`' => ki.push_str("\\\\`"),
            _ => ki.push(jel),
        }
    }
    ki.push('"');
    Ok(ki)
}

/// A fájlt csak akkor írja, ha hiányzik vagy a tartalma eltér. Igaz, ha írt.
/// Az írás ideiglenes fájlon át történik, a helyére kerül.
fn ir_ha_elter(ut: &Path, tartalom: &[u8]) -> Result<bool, String> {
    if std::fs::read(ut).is_ok_and(|meglevo| meglevo == tartalom) {
        return Ok(false);
    }
    let mappa = ut
        .parent()
        .ok_or_else(|| format!("{}: nincs szülőmappa", ut.display()))?;
    std::fs::create_dir_all(mappa).map_err(|hiba| format!("{}: {hiba}", mappa.display()))?;
    let nev = ut
        .file_name()
        .map(|nev| nev.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ideiglenes = mappa.join(format!(".{nev}.tmp-{}", std::process::id()));
    let eredmeny = std::fs::write(&ideiglenes, tartalom)
        .and_then(|()| std::fs::rename(&ideiglenes, ut))
        .map_err(|hiba| format!("{}: {hiba}", ut.display()));
    if eredmeny.is_err() {
        let _ = std::fs::remove_file(&ideiglenes);
    }
    eredmeny.map(|()| true)
}

/// A gyorstár frissítő parancsa, ha kép íródott.
fn gyorstar_parancs(hicolor: &Path) -> (&'static str, Vec<String>) {
    (
        "gtk-update-icon-cache",
        vec![
            "-f".to_string(),
            "-t".to_string(),
            hicolor.to_string_lossy().into_owned(),
        ],
    )
}

/// A gyorstár frissítése legfeljebb ennyi ideig várhat.
const GYORSTAR_HATARIDO: Duration = Duration::from_secs(10);

/// A gyorstár frissítése; ha a parancs nincs a gépen, az nem hiba.
fn gyorstar_frissit(hicolor: &Path) -> Result<(), String> {
    let (parancs, ertekek) = gyorstar_parancs(hicolor);
    parancs_futtat(parancs, &ertekek, GYORSTAR_HATARIDO)
}

/// A parancs futtatása határidővel: a határidő után a folyamat leáll, hiba jön
/// vissza. A hívó nem vár tovább a határidőnél.
fn parancs_futtat(parancs: &str, ertekek: &[String], hatarido: Duration) -> Result<(), String> {
    let mut folyamat = match std::process::Command::new(parancs)
        .args(ertekek)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(folyamat) => folyamat,
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(hiba) => return Err(format!("a gyorstár frissítése nem indult el: {hiba}")),
    };
    let kezdet = Instant::now();
    loop {
        match folyamat.try_wait() {
            Ok(Some(allapot)) if allapot.success() => return Ok(()),
            Ok(Some(allapot)) => {
                return Err(format!("a gyorstár frissítése nem sikerült: {allapot}"));
            }
            Ok(None) if kezdet.elapsed() >= hatarido => {
                let _ = folyamat.kill();
                let _ = folyamat.wait();
                return Err("a gyorstár frissítése túl sokáig tartott".to_string());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(hiba) => return Err(format!("a gyorstár frissítése nem sikerült: {hiba}")),
        }
    }
}

/// A képek és az asztali fájl a helyükre kerülnek az adatmappa alatt, ebben a
/// sorrendben, a gyorstár frissítése utoljára jön, az asztali fájl után. A kész asztali fájl után jelzés megy a felületnek,
/// a gyorstár frissítése után újra. A gyorstár hibája csak naplóba kerül.
/// Egy fájl hibája nem állítja meg a többit; a visszaadott szám a ténylegesen
/// írt fájlok száma, hiba esetén az első hiba jön vissza.
#[cfg(test)]
fn telepit(adatmappa: &Path, program: &Path) -> Result<usize, String> {
    telepit_belso(adatmappa, program, None, &gyorstar_frissit)
}

fn telepit_belso(
    adatmappa: &Path,
    program: &Path,
    kesz: Option<&mpsc::Sender<()>>,
    gyorstar: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<usize, String> {
    let mut irt = 0;
    let mut elso_hiba: Option<String> = None;
    let mut kep_irt = false;
    for (meret, kep) in KEPEK {
        let ut = adatmappa
            .join("icons")
            .join("hicolor")
            .join(format!("{meret}x{meret}"))
            .join("apps")
            .join("picarust.png");
        match ir_ha_elter(&ut, kep) {
            Ok(true) => {
                irt += 1;
                kep_irt = true;
            }
            Ok(false) => {}
            Err(hiba) => {
                elso_hiba.get_or_insert(hiba);
            }
        }
    }
    let asztali = adatmappa.join("applications").join("picarust.desktop");
    match asztali_szoveg(program).and_then(|szoveg| ir_ha_elter(&asztali, szoveg.as_bytes())) {
        Ok(true) => {
            irt += 1;
            if let Some(jel) = kesz {
                let _ = jel.send(());
            }
        }
        Ok(false) => {
            if let Some(jel) = kesz {
                let _ = jel.send(());
            }
        }
        Err(hiba) => {
            elso_hiba.get_or_insert(hiba);
        }
    }
    if kep_irt {
        let hicolor = adatmappa.join("icons").join("hicolor");
        if let Err(hiba) = gyorstar(&hicolor) {
            crate::naplo(&hiba);
        }
        if let Some(jel) = kesz {
            let _ = jel.send(());
        }
    }
    match elso_hiba {
        Some(hiba) => Err(hiba),
        None => Ok(irt),
    }
}

#[cfg(test)]
#[path = "linux_asztali_tesztek.rs"]
mod tesztek;
