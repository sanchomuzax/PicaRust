//! Az export fájljainak atomikus írása ideiglenes fájlon át (#738).
use std::cell::RefCell;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
pub(crate) struct LeallitasJelzo(pub(crate) AtomicBool, pub(crate) AtomicBool);
thread_local! {
    /// A felület szálán indított exportok jelzői. Az indítás, a leállítás kérése és a bevárás is a
    /// felület szálán fut, így a próbák egyidejű ablakai nem állítják le egymás exportját.
    static JELZO: RefCell<Vec<Weak<LeallitasJelzo>>> = const { RefCell::new(Vec::new()) };
}
impl LeallitasJelzo {
    pub(crate) fn sajat() -> Arc<Self> {
        Arc::new(Self(false.into(), true.into()))
    }
}
fn aktivok() -> Vec<Arc<LeallitasJelzo>> {
    JELZO.with_borrow_mut(|lista| {
        lista.retain(|gyenge| gyenge.strong_count() > 0);
        lista.iter().filter_map(Weak::upgrade).collect()
    })
}
type Hiba = Result<(), String>;
pub(super) type Par = (PathBuf, PathBuf);
pub(crate) fn uj_leallitas_jelzo() -> Arc<LeallitasJelzo> {
    let jelzo = LeallitasJelzo::sajat();
    JELZO.with_borrow_mut(|lista| lista.push(Arc::downgrade(&jelzo)));
    jelzo
}
pub(crate) fn leallitas_kerese() {
    for jelzo in aktivok() {
        jelzo.0.store(true, Ordering::Relaxed);
    }
}
pub(crate) fn export_fut() -> bool {
    aktivok().iter().any(|j| j.1.load(Ordering::Relaxed))
}
pub(super) struct FutOrzo(pub(super) Arc<LeallitasJelzo>);
impl Drop for FutOrzo {
    fn drop(&mut self) {
        self.0 .1.store(false, Ordering::Relaxed);
    }
}
pub(super) fn atomikusan(cel: &Path, f: impl FnOnce(&mut File) -> Hiba) -> Hiba {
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
pub(super) fn masol(forras: &Path, cel: &Path) -> Hiba {
    let mut olvaso = File::open(forras).map_err(|e| e.to_string())?;
    let ido = olvaso.metadata().and_then(|a| a.modified()).ok();
    atomikusan(cel, |fajl| {
        std::io::copy(&mut olvaso, fajl).map_err(|e| e.to_string())?;
        let _ = ido.map(|ido| fajl.set_modified(ido));
        Ok(())
    })
}
pub(crate) fn regi_tartalom_rendezese(
    regi: Vec<Par>,
    visszaall: bool,
    kesz: &[PathBuf],
) -> Vec<String> {
    let mut hibak = Vec::new();
    // rögzített elsőbbség: új sorok, .picasa.ini, Picasa.ini
    let mut regi = regi;
    regi.sort_by_key(|(ut, _)| ut.file_name().is_some_and(|n| n == "Picasa.ini"));
    for (ut, felretett) in regi {
        let nev = ut.file_name().and_then(|n| n.to_str());
        if visszaall && (nev == Some(".picasa.ini") || nev == Some("Picasa.ini")) {
            match ini_osszevonas(&ut.with_file_name(".picasa.ini"), &felretett, kesz) {
                Ok(()) => {
                    if let Err(e) = std::fs::remove_file(&felretett) {
                        hibak.push(format!(
                            "félretett régi ini törlése sikertelen ({}): {e}",
                            felretett.display()
                        ));
                    }
                }
                Err(hiba) => {
                    let uzenet = format!(
                        "régi ini összevonása sikertelen, megmaradt ({}): {hiba}",
                        felretett.display()
                    );
                    crate::naplo(&uzenet);
                    hibak.push(uzenet);
                }
            }
        } else {
            // az átnevezés és a törlés hibája sem nyelődik el (#1007)
            let eredmeny = if visszaall && !ut.exists() {
                std::fs::rename(&felretett, &ut)
            } else if visszaall && !kesz_kepe(&ut, kesz) {
                // idegen tartalom áll a helyén: a régi fájl egyetlen példánya nem törölhető (#1007)
                Err(std::io::Error::other("az eredeti helye foglalt, megmaradt"))
            } else if felretett.is_dir() {
                std::fs::remove_dir_all(&felretett)
            } else {
                std::fs::remove_file(&felretett)
            };
            if let Err(e) = eredmeny {
                let uzenet = format!(
                    "régi fájl rendezése sikertelen ({}): {e}",
                    felretett.display()
                );
                crate::naplo(&uzenet);
                hibak.push(uzenet);
            }
        }
    }
    hibak
}
/// Az export saját kész képe áll-e ezen az úton (a Windows a kis- és nagybetűt nem különbözteti meg).
fn kesz_kepe(ut: &Path, kesz: &[PathBuf]) -> bool {
    kesz.iter().any(|k| {
        k.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&ut.as_os_str().to_string_lossy())
    })
}
fn ini_osszevonas(ut: &Path, felretett: &Path, kesz: &[PathBuf]) -> Hiba {
    let bajtok = std::fs::read(felretett).map_err(|e| e.to_string())?;
    let mut regi = pr_ini::IniDocument::parse(&bajtok).map_err(|e| e.to_string())?;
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
/// A futó export célja, jelzője, félretett régi fájljai és kész képei (#1007).
struct AktivRegi(
    PathBuf,
    Weak<LeallitasJelzo>,
    Vec<Par>,
    Vec<PathBuf>,
    Vec<super::ini::Sor>,
);
static AKTIV_REGI: Mutex<Vec<AktivRegi>> = Mutex::new(Vec::new());
fn regik() -> std::sync::MutexGuard<'static, Vec<AktivRegi>> {
    AKTIV_REGI.lock().unwrap_or_else(|e| e.into_inner())
}
pub(super) fn regi_jel(jelzo: &Arc<LeallitasJelzo>, cel: &Path, regi: Vec<Par>) {
    let be = AktivRegi(
        cel.to_path_buf(),
        Arc::downgrade(jelzo),
        regi,
        Vec::new(),
        Vec::new(),
    );
    regik().push(be);
}
pub(super) fn kesz_jel(jelzo: &Arc<LeallitasJelzo>, ut: &Path, sorok: &[super::ini::Sor]) {
    let g = Arc::downgrade(jelzo);
    if let Some(be) = regik().iter_mut().find(|b| b.1.ptr_eq(&g)) {
        be.3.push(ut.to_path_buf());
        be.4.extend_from_slice(sorok);
    }
}
type RegiEsKesz = (PathBuf, Vec<Par>, Vec<PathBuf>, Vec<super::ini::Sor>);
pub(super) fn regi_ki(jelzo: &Arc<LeallitasJelzo>) -> Option<RegiEsKesz> {
    let g = Arc::downgrade(jelzo);
    let mut lista = regik();
    let hely = lista.iter().position(|b| b.1.ptr_eq(&g))?;
    let be = lista.remove(hely);
    Some((be.0, be.2, be.3, be.4))
}
pub(crate) fn hatarido_rendezes() {
    for (cel, regi, kesz, sorok) in aktivok().iter().filter_map(regi_ki) {
        for be in std::fs::read_dir(&cel).into_iter().flatten().flatten() {
            let nev = be.file_name().to_string_lossy().into_owned();
            if nev.starts_with(".pr-export-") && nev.ends_with(".tmp") {
                let _ = std::fs::remove_file(be.path());
            }
        }
        // határidő után is az addig kész képek adatai íródnak ki, egyszer (#1007)
        super::ini::ir(&cel, &sorok);
        let _ = std::fs::remove_file(cel.join(".picasa.ini.bak"));
        regi_tartalom_rendezese(regi, true, &kesz)
            .iter()
            .for_each(|h| crate::naplo(h));
    }
}
pub(super) fn rendez(
    jelzo: &Arc<LeallitasJelzo>,
    megszakadt: bool,
    cel: &Path,
    j: &mut super::Jelentes,
) {
    let hibak = regi_ki(jelzo)
        .map(|(_, regi, _, _)| regi_tartalom_rendezese(regi, megszakadt, &j.kesz))
        .unwrap_or_default();
    for hiba in hibak {
        j.hibas.push(cel.join(".picasa.ini"));
        j.hiba_fajta = "write";
        j.okok.push(hiba);
    }
}
pub(crate) fn exportal_jelzo(
    utak: Vec<PathBuf>,
    gy: Option<&Path>,
    cel: &Path,
    b: &super::Beallitasok,
    urites: bool,
    h: &mut dyn FnMut(usize, usize),
    jelzo: Arc<LeallitasJelzo>,
) -> super::Jelentes {
    let elemek = super::index_elemek(utak, gy, crate::naplo);
    super::exportal_belso(&elemek, cel, b, urites, h, super::idozona, jelzo)
}
