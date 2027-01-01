//! A program asztali fájlja és képei a felhasználó adatmappájában Linuxon (#1147).
//!
//! Wayland alatt az ablakkezelő a program azonosítójához tartozó asztali fájlból veszi az
//! ikont, ezért az asztali fájl és a képek az ablak létrehozása előtt a helyükre kerülnek,
//! legfeljebb 300 ezredmásodperc várakozással, de csak ha hiányoznak vagy eltérnek. A
//! gyorstár frissítése háttérszálon marad. Írási hiba csak naplóba kerül, a program tovább
//! indul. Minta: PicasaPy application_platform.py:176-202.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Az asztali fájl alapja; az `Exec` sorban a program neve helyére a futó program teljes útja
/// kerül.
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

/// Az ablak létrehozása előtti várakozás felső határa.
const ABLAK_ELOTTI_VARAS: Duration = Duration::from_millis(300);

/// Az asztali fájl és a képek az ablak létrehozása előtt elkészülnek, legfeljebb
/// 300 ezredmásodperc várakozással; a gyorstár frissítése háttérszálon marad.
/// Hiba esetén a program tovább indul, lassú lemeznél legfeljebb 300 ezredmásodperc
/// a várakozás.
pub(crate) fn indits_ablak_elott() {
    let _ = indits_belso(adatmappa(), std::env::current_exe().ok(), gyorstar_frissit);
}

/// A telepítés szála: a fájlok után jelez, a hívó erre vár legfeljebb a határig,
/// azután a gyorstár frissítése ugyanezen a szálon, háttérben folytatódik.
fn indits_belso<G>(
    mappa: Option<PathBuf>,
    program: Option<PathBuf>,
    gyorstar: G,
) -> Option<std::thread::JoinHandle<()>>
where
    G: Fn(&Path) -> Result<(), String> + Send + 'static,
{
    let (jel_ki, jel_be) = mpsc::channel::<()>();
    let indult = std::thread::Builder::new()
        .name("asztali-fajl".to_string())
        .spawn(move || {
            let eredmeny =
                telepit_es_gyorstar(mappa.as_deref(), program.as_deref(), &gyorstar, || {
                    let _ = jel_ki.send(());
                });
            if let Err(hiba) = eredmeny {
                crate::naplo(&format!("az asztali fájl telepítése nem sikerült: {hiba}"));
            }
        });
    match indult {
        Ok(szal) => {
            // a fájlok kész jelzésére várunk, de legfeljebb a határig
            let _ = jel_be.recv_timeout(ABLAK_ELOTTI_VARAS);
            Some(szal)
        }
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

/// Az asztali fájl szövege a futó program teljes útjával az `Exec` sorban; a program utáni
/// mezőkód (a megnyitott fájlok, `%F`) megmarad.
/// Hiba, ha az út nem írható le szövegként, vagy újsor van benne.
fn asztali_szoveg(program: &Path) -> Result<String, String> {
    let ut = idezett_ut(program)?;
    let mut sorok: Vec<String> = ASZTALI_ALAP
        .lines()
        .map(|sor| match sor.strip_prefix("Exec=") {
            Some(parancs) => match parancs.split_once(' ') {
                Some((_, mezokodok)) => format!("Exec={ut} {mezokodok}"),
                None => format!("Exec={ut}"),
            },
            None => sor.to_string(),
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
/// sorrendben. Egy fájl hibája nem állítja meg a többit; a visszaadott szám a
/// ténylegesen írt fájlok száma, a második érték azt jelzi, íródott-e kép,
/// hiba esetén az első hiba jön vissza.
fn telepit_fajlok(adatmappa: &Path, program: &Path) -> Result<(usize, bool), (bool, String)> {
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
        Ok(true) => irt += 1,
        Ok(false) => {}
        Err(hiba) => {
            elso_hiba.get_or_insert(hiba);
        }
    }
    match elso_hiba {
        Some(hiba) => Err((kep_irt, hiba)),
        None => Ok((irt, kep_irt)),
    }
}

/// A gyorstár frissítését jelző fájl neve a program saját adatmappájában.
/// A jelző nem a hicolor mappa alatt van: a törlése ott a mappa a friss
/// gyorstár után is újabbnak látszana, és a rendszer figyelmen kívül hagyhatja azt.
const GYORSTAR_JEL: &str = "gyorstar-var";

/// A gyorstár frissítése, ha kép íródott, vagy a korábbi frissítés hibázott.
/// A jelző fájl a frissítés előtt elkészül, siker után törlődik, ezért hiba
/// után a következő indítás újra megpróbálja. A régi helyen, a hicolor mappa
/// alatt maradt jelző egyszer törlődik, és függő frissítésnek számít.
/// A hiba csak naplóba kerül.
fn gyorstar_ha_kell(
    adatmappa: &Path,
    kep_irt: bool,
    gyorstar: &dyn Fn(&Path) -> Result<(), String>,
) {
    let hicolor = adatmappa.join("icons").join("hicolor");
    let regi_jel = hicolor.join(".picarust-gyorstar-var");
    let regi_var = regi_jel.is_file();
    if regi_var {
        let _ = std::fs::remove_file(&regi_jel);
    }
    let sajat = adatmappa.join("picarust");
    let jel = sajat.join(GYORSTAR_JEL);
    if !kep_irt && !regi_var && !jel.is_file() {
        return;
    }
    if let Err(hiba) = std::fs::create_dir_all(&sajat).and_then(|()| std::fs::write(&jel, b"")) {
        crate::naplo(&format!("a gyorstár jelzése nem sikerült: {hiba}"));
    }
    match gyorstar(&hicolor) {
        Ok(()) => {
            let _ = std::fs::remove_file(&jel);
        }
        Err(hiba) => crate::naplo(&hiba),
    }
}

/// A fájlok telepítése és a gyorstár frissítése egy sorrendben: a fájlok
/// kész jelzése a gyorstár előtt megy ki, így a hívó azt nem várja meg.
/// A próba és az éles indítás ugyanezt a kódot futtatja.
fn telepit_es_gyorstar(
    mappa: Option<&Path>,
    program: Option<&Path>,
    gyorstar: &dyn Fn(&Path) -> Result<(), String>,
    fajlok_kesz: impl FnOnce(),
) -> Result<usize, String> {
    let eredmeny = match (mappa, program) {
        (Some(mappa), Some(program)) => telepit_fajlok(mappa, program),
        _ => Err((
            false,
            "nem található felhasználói adatmappa vagy a program útja".to_string(),
        )),
    };
    fajlok_kesz();
    let (irt, kep_irt, hiba) = match eredmeny {
        Ok((irt, kep_irt)) => (irt, kep_irt, None),
        Err((kep_irt, hiba)) => (0, kep_irt, Some(hiba)),
    };
    if let Some(mappa) = mappa {
        gyorstar_ha_kell(mappa, kep_irt, gyorstar);
    }
    match hiba {
        Some(hiba) => Err(hiba),
        None => Ok(irt),
    }
}

#[cfg(test)]
fn telepit(adatmappa: &Path, program: &Path) -> Result<usize, String> {
    telepit_belso(adatmappa, program, &gyorstar_frissit)
}

#[cfg(test)]
fn telepit_belso(
    adatmappa: &Path,
    program: &Path,
    gyorstar: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<usize, String> {
    telepit_es_gyorstar(Some(adatmappa), Some(program), gyorstar, || {})
}

#[cfg(test)]
#[path = "linux_asztali_tesztek.rs"]
mod tesztek;
