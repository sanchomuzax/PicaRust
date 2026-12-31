//! Az export fájljainak atomikus írása ideiglenes fájlon át (#738).
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
/// Egy futás saját leállítási jelzője (#1007): az e-mail előkészítése nem
/// osztozik rajta, és a szál indulása előtt kért leállítás sem vész el.
pub(crate) struct LeallitasJelzo(pub(crate) AtomicBool, pub(crate) AtomicBool);
static JELZO: Mutex<Option<Weak<LeallitasJelzo>>> = Mutex::new(None);
impl LeallitasJelzo {
    pub(crate) fn sajat() -> Arc<Self> {
        Arc::new(Self(false.into(), true.into()))
    }
    pub(crate) fn leallitva(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}
fn aktiv() -> Option<Arc<LeallitasJelzo>> {
    JELZO
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()?
        .upgrade()
}
/// A kilépési kérdésre tartozó jelző: a haladási lap első pillanatától él.
pub(crate) fn uj_leallitas_jelzo() -> Arc<LeallitasJelzo> {
    let jelzo = LeallitasJelzo::sajat();
    *JELZO.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::downgrade(&jelzo));
    jelzo
}
pub(crate) fn leallitas_kerese() {
    if let Some(jelzo) = aktiv() {
        jelzo.0.store(true, Ordering::Relaxed);
    }
}
pub(crate) fn export_fut() -> bool {
    aktiv().is_some_and(|j| j.1.load(Ordering::Relaxed))
}
pub(super) struct FutOrzo(pub(super) Arc<LeallitasJelzo>);
impl Drop for FutOrzo {
    fn drop(&mut self) {
        self.0 .1.store(false, Ordering::Relaxed);
    }
}
pub(super) fn atomikusan(
    cel: &Path,
    f: impl FnOnce(&mut File) -> Result<(), String>,
) -> Result<(), String> {
    static N: AtomicUsize = AtomicUsize::new(0);
    let mappa = cel.parent().unwrap_or_else(|| Path::new("."));
    let (ideiglenes, mut fajl) = loop {
        let nev = format!(".pr-export-{}.tmp", N.fetch_add(1, Ordering::Relaxed));
        match File::create_new(mappa.join(&nev)) {
            Ok(fajl) => break (mappa.join(nev), fajl),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    };
    let eredmeny = f(&mut fajl).and_then(|()| {
        drop(fajl);
        std::fs::hard_link(&ideiglenes, cel).map_err(|e| e.to_string())
    });
    let _ = std::fs::remove_file(&ideiglenes);
    eredmeny
}
pub(super) fn masol(forras: &Path, cel: &Path) -> Result<(), String> {
    let mut olvaso = File::open(forras).map_err(|e| e.to_string())?;
    let ido = olvaso.metadata().and_then(|a| a.modified()).ok();
    atomikusan(cel, |fajl| {
        std::io::copy(&mut olvaso, fajl).map_err(|e| e.to_string())?;
        let _ = ido.map(|ido| fajl.set_modified(ido));
        Ok(())
    })
}
pub(super) fn regi_tartalom_rendezese(
    regi: Vec<(PathBuf, PathBuf)>,
    visszaall: bool,
    kesz: &[PathBuf],
) -> Vec<String> {
    let mut hibak = Vec::new();
    for (ut, felretett) in regi {
        let nev = ut.file_name().and_then(|n| n.to_str());
        let ini_e = nev == Some(".picasa.ini") || nev == Some("Picasa.ini");
        if visszaall && ini_e {
            // a régi Picasa.ini is a .picasa.ini-be vonódik össze (#1007)
            match ini_osszevonas(&ut.with_file_name(".picasa.ini"), &felretett, kesz) {
                Ok(()) => {
                    let _ = std::fs::remove_file(&felretett);
                }
                Err(hiba) => {
                    // hibánál a félretett régi ini megmarad, nem törlődik (#1007)
                    let uzenet = format!("régi ini összevonása sikertelen, megmaradt: {hiba}");
                    crate::naplo(&uzenet);
                    hibak.push(uzenet);
                }
            }
        } else if visszaall && !ut.exists() {
            let _ = std::fs::rename(&felretett, &ut);
        } else if felretett.is_dir() {
            let _ = std::fs::remove_dir_all(&felretett);
        } else {
            let _ = std::fs::remove_file(&felretett);
        }
    }
    hibak
}
/// Megszakadt exportnál a régi ini egybe kerül az új sorokkal (#1007): a nem
/// UTF-8 régi ini és az ő, ű betűs új felirat együtt is helyes marad.
fn ini_osszevonas(ut: &Path, felretett: &Path, kesz: &[PathBuf]) -> Result<(), String> {
    let bajtok = std::fs::read(felretett).map_err(|e| e.to_string())?;
    let mut regi = pr_ini::IniDocument::parse(&bajtok).map_err(|e| e.to_string())?;
    // az elkészült kép régi szakasza teljesen törlődik: a szerkesztés már a képen van,
    // a régi felirat, kulcsszó, csillag és arc sem ragadhat az új képre (#1007)
    for nev in kesz.iter().filter_map(|ut| ut.file_name()?.to_str()) {
        if regi.section(nev).is_some() {
            regi = regi.szakasz_torolve(nev).map_err(|e| e.to_string())?;
        }
    }
    pr_ini::iras::dokumentum_frissit(ut, false, |uj| {
        let mut eredmeny = regi.clone();
        for szakasz in uj.sections() {
            for (kulcs, ertek) in szakasz.items() {
                eredmeny = eredmeny.ertek_beallitva(szakasz.name(), kulcs, ertek)?;
            }
        }
        Ok(eredmeny)
    })
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// A futó export félretett régi fájljai jelző szerint: a kilépés határideje
/// lejárt, ebből áll vissza minden, amelynek eredeti neve szabad (#1007).
struct AktivRegi {
    jelzo: Weak<LeallitasJelzo>,
    regi: Vec<(PathBuf, PathBuf)>,
    kesz: Vec<PathBuf>,
}
static AKTIV_REGI: Mutex<Vec<AktivRegi>> = Mutex::new(Vec::new());
fn aktiv_regi() -> std::sync::MutexGuard<'static, Vec<AktivRegi>> {
    AKTIV_REGI.lock().unwrap_or_else(|e| e.into_inner())
}
pub(super) fn regi_jel(jelzo: &Arc<LeallitasJelzo>, regi: Vec<(PathBuf, PathBuf)>) {
    if !regi.is_empty() {
        aktiv_regi().push(AktivRegi {
            jelzo: Arc::downgrade(jelzo),
            regi,
            kesz: Vec::new(),
        });
    }
}
pub(super) fn kesz_jel(jelzo: &Arc<LeallitasJelzo>, ut: &Path) {
    let gyenge = Arc::downgrade(jelzo);
    if let Some(be) = aktiv_regi().iter_mut().find(|b| b.jelzo.ptr_eq(&gyenge)) {
        be.kesz.push(ut.to_path_buf());
    }
}
/// A félretett régi fájlok párjai és az elkészült képek útjai (#1007).
type RegiEsKesz = (Vec<(PathBuf, PathBuf)>, Vec<PathBuf>);
pub(super) fn regi_ki(jelzo: &Arc<LeallitasJelzo>) -> Option<RegiEsKesz> {
    let gyenge = Arc::downgrade(jelzo);
    let mut lista = aktiv_regi();
    let hely = lista.iter().position(|b| b.jelzo.ptr_eq(&gyenge))?;
    let be = lista.remove(hely);
    Some((be.regi, be.kesz))
}
/// A bevárás határideje lejárt: a félretett régi fájlok visszaállnak szabad
/// eredeti névre, a régi ini összevonva kerül vissza, kilépés előtt (#1007).
pub(crate) fn hatarido_rendezes() {
    if let Some((regi, kesz)) = aktiv().and_then(|j| regi_ki(&j)) {
        let _ = regi_tartalom_rendezese(regi, true, &kesz);
    }
}

/// A futás végén a félretett régi rendezés, az összevonás hibája hibás párral
/// kerül a jelentésbe, így a felhasználó látja (#1007). Ha a kilépés
/// határideje már rendezte, itt nincs teendő.
pub(super) fn rendez(
    jelzo: &Arc<LeallitasJelzo>,
    megszakadt: bool,
    cel: &Path,
    jelentes: &mut super::Jelentes,
) {
    let hibak = regi_ki(jelzo)
        .map(|(regi, _)| regi_tartalom_rendezese(regi, megszakadt, &jelentes.kesz))
        .unwrap_or_default();
    for hiba in hibak {
        jelentes.hibas.push(cel.join(".picasa.ini"));
        jelentes.hiba_fajta = "write";
        jelentes.okok.push(hiba);
    }
}

/// Export a kilépési kérdés jelzőjével: a felület háttérszála ezt hívja (#1007).
pub(crate) fn exportal_jelzo(
    utak: Vec<PathBuf>,
    gyorstar: Option<&Path>,
    cel: &Path,
    b: &super::Beallitasok,
    urites: bool,
    haladas: &mut dyn FnMut(usize, usize),
    jelzo: Arc<LeallitasJelzo>,
) -> super::Jelentes {
    let elemek = super::index_elemek(utak, gyorstar, crate::naplo);
    super::exportal_belso(&elemek, cel, b, urites, haladas, super::idozona, jelzo)
}
