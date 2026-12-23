//! Az importált kép kísérői (#629): a megőrzött eredeti, a pillanatképek és a `.picasa.ini`
//! szakaszok a másolattal mennek, a forrás törlésekor pedig a forrásból is eltűnnek (PicasaPy
//! `fileops/copy.py`, `originals_copy.py`, `import_source_controller_import.py`). Az ini-t a
//! `pr-ini` írja. Csak háttérszálról hívható.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use pr_ini::iras::{betolt_vagy_ures, dokumentum_frissit};

use crate::athelyezes::kisero::{kisero_cel, kiserok};
use crate::fajlmuveletek::KiseroFajl;

const INI: &str = ".picasa.ini";
/// A megőrzött eredeti két mappaneve (PicasaPy `ORIGINALS_DIR_NAMES`).
const EREDETI_MAPPAK: [&str; 2] = ["Originals", ".picasaoriginals"];
const PILLANATKEP_MAPPA: &str = ".picasapy-snapshots";

/// Egy kísérőfájl a jelenlegi útjával.
pub(super) type Kisero = (KiseroFajl, PathBuf);

/// Egy általunk kiírt ini-szakasz: az ini útja és a szakasz neve.
type Szakasz = (PathBuf, String);

/// A nem olvasható kísérőmappánál a kép sem másolódik: a kísérője különben lemaradna.
pub(super) fn forras_kiseroi(forras: &Path) -> Result<Vec<Kisero>, String> {
    kiserok(forras).map_err(|e| format!("a megőrzött eredeti mappája nem olvasható: {e}"))
}

/// A jelölt név akkor jó, ha a kísérők helye is szabad mellette; kísérő nélkül akkor, ha a
/// célmappában nem áll ilyen nevű árva eredeti, amit a másolat örökbe fogadna.
pub(super) fn kisero_hely_szabad(jelolt: &Path, kiserok: &[Kisero]) -> bool {
    let szabad = |ut: &Path| ut.symlink_metadata().is_err();
    if !kiserok.is_empty() {
        return kiserok
            .iter()
            .all(|(fajta, _)| szabad(&kisero_cel(jelolt, fajta)));
    }
    let (Some(mappa), Some(nev)) = (jelolt.parent(), jelolt.file_name()) else {
        return true;
    };
    EREDETI_MAPPAK
        .iter()
        .all(|eredeti| szabad(&mappa.join(eredeti).join(nev)))
}

/// A kísérőfájlok és az ini-szakaszok másolása a kész másolat mellé. Hiba esetén amit ez a hívás
/// létrehozott, azt vissza is veszi; a forráshoz nem nyúl.
pub(super) fn masolat_melle_visz(
    forras: &Path,
    cel: &Path,
    kiserok: &[Kisero],
) -> Result<(), String> {
    let mut fajlok = Vec::new();
    let mut szakaszok = Vec::new();
    let eredmeny = visz(forras, cel, kiserok, &mut fajlok, &mut szakaszok);
    if eredmeny.is_err() {
        for (ini, nev) in szakaszok.iter().rev() {
            let _ = dokumentum_frissit(ini, true, |doc| doc.szakasz_torolve(nev));
        }
        for ut in fajlok.iter().rev() {
            let _ = fs::remove_file(ut);
            ures_mappat_torol(ut.parent());
        }
    }
    eredmeny
}

fn visz(
    forras: &Path,
    cel: &Path,
    kiserok: &[Kisero],
    fajlok: &mut Vec<PathBuf>,
    szakaszok: &mut Vec<Szakasz>,
) -> Result<(), String> {
    for (fajta, honnan) in kiserok {
        let hova = kisero_cel(cel, fajta);
        if let Err(hiba) = fajlt_masol(honnan, &hova) {
            ures_mappat_torol(hova.parent());
            return Err(format!(
                "A képhez megőrzött eredeti változatot nem sikerült ide másolni: {} ({hiba})",
                hova.display()
            ));
        }
        fajlok.push(hova.clone());
        // az eredeti-mappában a célnéven álló szakasz egy korábbi költözés árvája: felülírható
        szakaszok.extend(szakaszt_masol(honnan, &hova, true)?);
    }
    // a kép saját szakasza: a célban más forrásból már foglalt nevet nem írja felül
    szakaszok.extend(szakaszt_masol(forras, cel, false)?);
    Ok(())
}

/// Másolat még nem létező célba, a módosítási idővel együtt.
fn fajlt_masol(honnan: &Path, hova: &Path) -> io::Result<()> {
    if let Some(szulo) = hova.parent() {
        fs::create_dir_all(szulo)?;
    }
    let mut be = fs::File::open(honnan)?;
    let mut ki = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(hova)?;
    let eredmeny = io::copy(&mut be, &mut ki)
        .and_then(|_| be.metadata()?.modified())
        .and_then(|ido| ki.set_modified(ido));
    if eredmeny.is_err() {
        drop(ki);
        let _ = fs::remove_file(hova);
    }
    eredmeny
}

fn fajlnev(ut: &Path) -> Option<String> {
    ut.file_name().map(|nev| nev.to_string_lossy().into_owned())
}

/// A `honnan` fájl ini-szakaszát a `hova` fájl mappájának ini-jébe másolja, a cél nevén. A válasz
/// a kiírt szakasz; `None`, ha a forrásban nincs szakasz, vagy a célnév foglalt és nem írható felül.
fn szakaszt_masol(honnan: &Path, hova: &Path, felulir: bool) -> Result<Option<Szakasz>, String> {
    let (Some(honnan_nev), Some(hova_nev)) = (fajlnev(honnan), fajlnev(hova)) else {
        return Ok(None);
    };
    let forras_ini = honnan.with_file_name(INI);
    let cel_ini = hova.with_file_name(INI);
    let forras_doc = betolt_vagy_ures(&forras_ini)
        .map_err(|e| format!("{} nem olvasható: {e}", forras_ini.display()))?;
    let Some(szakasz) = forras_doc.section(&honnan_nev) else {
        return Ok(None);
    };
    let mut irt = false;
    dokumentum_frissit(&cel_ini, true, |doc| {
        irt = felulir || doc.section(&hova_nev).is_none();
        if irt {
            doc.szakasz_beillesztve(szakasz, &hova_nev)
        } else {
            Ok(doc.clone())
        }
    })
    .map_err(|e| format!("{} írási hiba: {e}", cel_ini.display()))?;
    Ok(irt.then_some((cel_ini, hova_nev)))
}

/// Az általunk létrehozott, üresen maradt eredeti-mappát törli (az `rmdir` csak üreset töröl).
fn ures_mappat_torol(mappa: Option<&Path>) {
    let Some(mappa) = mappa else { return };
    if fs::remove_dir(mappa).is_ok() && mappa.file_name() == Some(PILLANATKEP_MAPPA.as_ref()) {
        ures_mappat_torol(mappa.parent());
    }
}

fn torol_ha_van(ut: &Path) -> Result<(), String> {
    match fs::remove_file(ut) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", ut.display())),
    }
}

/// A fájl szakaszának törlése a mappája ini-jéből. A nem olvasható ini miatt a törlés nem hiba
/// (PicasaPy `_remove_source_file`), az írási hiba igen.
fn szakaszt_torol(fajl: &Path) -> Result<(), String> {
    let Some(nev) = fajlnev(fajl) else {
        return Ok(());
    };
    let ini = fajl.with_file_name(INI);
    let Ok(dokumentum) = betolt_vagy_ures(&ini) else {
        return Ok(());
    };
    if dokumentum.section(&nev).is_none() {
        return Ok(());
    }
    dokumentum_frissit(&ini, true, |doc| doc.szakasz_torolve(&nev))
        .map(|_| ())
        .map_err(|e| format!("{} írási hiba: {e}", ini.display()))
}

/// Egy forrásfájl eltávolítása a másolás után: a kép, a kísérői és a szakaszaik is mennek, különben
/// a forrásban árván gyűlnének, és a következő azonos nevű kép idegen eredetit örökölne.
pub(super) fn forrast_torol(forras: &Path) -> Result<(), String> {
    let kiserok = forras_kiseroi(forras)?;
    torol_ha_van(forras)?;
    for (_, ut) in &kiserok {
        torol_ha_van(ut)?;
    }
    for (_, ut) in &kiserok {
        // a kísérő fájlja már nincs meg: a szakasza legfeljebb árván marad az eredeti-mappában
        let _ = szakaszt_torol(ut);
        ures_mappat_torol(ut.parent());
    }
    szakaszt_torol(forras)
}
