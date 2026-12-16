//! Képek áthelyezése a lemezen (#548): a `fajlmuveletek` modell tervének végrehajtása.
//!
//! A kép a megőrzött eredetijével, a pillanatképeivel és a `.picasa.ini` szakaszával együtt megy
//! (PicasaPy `fileops/move.py`, `originals_move.py`). Sorrend: kísérők, kép, cél-ini,
//! forrás-ini. Az ini-t a `pr-ini` írja. A felület szálán egyik függvény sem hívható.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use pr_ini::iras::{szakasz_atvitel, van_szakasz};

use crate::fajlmuveletek::{
    FajlTeendo, FajlmuveletBemenet, KotegEredmeny, MuveletFajta, VegrehajtasiTerv,
};

#[path = "athelyezes_fajl.rs"]
mod fajl;
#[path = "athelyezes_kiserok.rs"]
mod kisero;
#[path = "athelyezes_uj_mappa.rs"]
pub mod uj_mappa;

use fajl::biztos_athelyezes;
pub use fajl::Muveletek;

const INI: &str = ".picasa.ini";

/// A modell lemezről tudható bemenete: a célmappa és a forrásmappák nevei és kísérői.
pub fn bemenet_beolvas(utak: Vec<PathBuf>, cel: &Path) -> io::Result<FajlmuveletBemenet> {
    let cel_nevek = std::fs::read_dir(cel)?
        .map(|elem| elem.map(|elem| elem.file_name().to_string_lossy().into_owned()))
        .collect::<io::Result<Vec<_>>>()?;
    let mut forras_nevek = HashMap::new();
    let mut forras_eredetik = HashMap::new();
    let mut forras_kiserok = HashMap::new();
    for ut in &utak {
        if let Some(szulo) = ut.parent() {
            if !forras_nevek.contains_key(szulo) {
                let nevek = std::fs::read_dir(szulo)?
                    .filter_map(Result::ok)
                    .map(|elem| elem.file_name().to_string_lossy().into_owned())
                    .collect();
                forras_nevek.insert(szulo.to_path_buf(), nevek);
                forras_eredetik.insert(szulo.to_path_buf(), kisero::mappa_allapota(szulo));
            }
        }
        let kiserok = kisero::kiserok(ut)
            .into_iter()
            .map(|(fajta, _)| fajta)
            .collect();
        forras_kiserok.insert(ut.clone(), kiserok);
    }
    Ok(FajlmuveletBemenet::uj(utak, cel, cel_nevek, forras_nevek)
        .with_cel_eredetik(kisero::mappa_allapota(cel))
        .with_forras_eredetik(forras_eredetik)
        .with_forras_kiserok(forras_kiserok))
}

/// A saját mappájára ejtett kép nem mozog (különben a köteg `név-1` néven átnevezné).
pub fn mas_mappaban_levok(utak: Vec<PathBuf>, cel: &Path) -> Vec<PathBuf> {
    let feloldott = |ut: &Path| ut.canonicalize().unwrap_or_else(|_| ut.to_path_buf());
    let cel = feloldott(cel);
    utak.into_iter()
        .filter(|ut| ut.parent().map(feloldott).as_ref() != Some(&cel))
        .collect()
}

/// A terv végrehajtása fájlonként. Egy hibás kép nem állítja meg a köteget (PicasaPy
/// `batch.py`); a `halad` minden kép után megkapja a kész és az összes darabot.
pub fn vegrehajt(
    terv: &VegrehajtasiTerv,
    muveletek: &Muveletek,
    halad: &mut dyn FnMut(usize, usize),
) -> KotegEredmeny {
    let mut eredmeny = KotegEredmeny::default();
    let osszes = terv.lepesek.len();
    for (sorszam, lepes) in terv.lepesek.iter().enumerate() {
        match (&lepes.teendo, &lepes.cel_ut) {
            (FajlTeendo::Athelyezes, Some(cel)) if terv.muvelet == MuveletFajta::Athelyezes => {
                match kep_athelyezese(&lepes.forras, cel, muveletek) {
                    Ok(()) => eredmeny.kesz.push((lepes.forras.clone(), cel.clone())),
                    Err(hiba) => eredmeny.hibas.push((lepes.forras.clone(), hiba)),
                }
            }
            (FajlTeendo::Kihagyas, _) => eredmeny.kihagyott.push(lepes.forras.clone()),
            _ => eredmeny.hibas.push((
                lepes.forras.clone(),
                "ez a művelet még nem támogatott".to_owned(),
            )),
        }
        halad(sorszam + 1, osszes);
        if terv.megall_hibanal && !eredmeny.hibas.is_empty() {
            eredmeny.meg_sem_probalva = terv.lepesek[sorszam + 1..]
                .iter()
                .map(|lepes| lepes.forras.clone())
                .collect();
            break;
        }
    }
    eredmeny
}

/// A felhasználónak szóló ok.
fn ok_szoveg(hiba: &io::Error) -> String {
    match hiba.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            format!("nincs írási jog (írásvédett mappa vagy zárolt fájl): {hiba}")
        }
        io::ErrorKind::AlreadyExists => "a célban már van ilyen nevű fájl".to_owned(),
        io::ErrorKind::NotFound => "a fájl vagy a mappa már nincs meg".to_owned(),
        _ => hiba.to_string(),
    }
}

/// Egy már elmozdított kísérő: honnan hová került.
type Mozgas = (PathBuf, PathBuf);

/// Az ini-szakasz átvitele egy fájl mellől a másik mellé; hamis, ha nem volt szakasz.
fn szakaszt_visz(honnan: &Path, hova: &Path) -> Result<bool, String> {
    let (Some(honnan_nev), Some(hova_nev)) = (honnan.file_name(), hova.file_name()) else {
        return Ok(false);
    };
    szakasz_atvitel(
        &honnan.with_file_name(INI),
        &hova.with_file_name(INI),
        &honnan_nev.to_string_lossy(),
        &hova_nev.to_string_lossy(),
    )
    .map_err(|hiba| hiba.to_string())
}

/// Visszateszi a kísérőket és a szakaszaikat; a válasz a felhasználónak szóló figyelmeztetés.
fn visszavesz(fajlok: &[Mozgas], szakaszok: &[Mozgas], muveletek: &Muveletek) -> String {
    let mut ott_maradt = Vec::new();
    // előbb a szakaszok: utána a célmappa eredeti-mappája már eltűnhet
    for (honnan, hova) in szakaszok.iter().rev() {
        if szakaszt_visz(hova, honnan).is_err() {
            ott_maradt.push(hova.with_file_name(INI));
        }
    }
    for (honnan, hova) in fajlok.iter().rev() {
        if biztos_athelyezes(hova, honnan, muveletek).is_err() {
            ott_maradt.push(hova.clone());
            continue;
        }
        ures_mappat_torol(hova.parent());
    }
    if ott_maradt.is_empty() {
        return String::new();
    }
    let lista = ott_maradt
        .iter()
        .map(|ut| ut.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!(" Ezeket nem sikerült visszatenni, a helyükön maradtak: {lista}")
}

/// Az általunk létrehozott, üresen maradt eredeti-mappát törli (az `rmdir` csak üreset töröl).
fn ures_mappat_torol(mappa: Option<&Path>) {
    let Some(mappa) = mappa else { return };
    let szulo = mappa.parent();
    if std::fs::remove_dir(mappa).is_ok()
        && mappa.file_name() == Some(".picasapy-snapshots".as_ref())
    {
        ures_mappat_torol(szulo);
    }
}

/// Egy kép áthelyezése a kísérőivel és az ini-szakaszával. A hibaszöveg a felhasználóé.
fn kep_athelyezese(forras: &Path, cel: &Path, muveletek: &Muveletek) -> Result<(), String> {
    if !forras.is_file() {
        return Err("a fájl már nincs meg".to_owned());
    }
    if cel.symlink_metadata().is_ok() {
        return Err("a célban már van ilyen nevű fájl".to_owned());
    }
    let szakasz_van = |fajl: &Path| -> Result<bool, String> {
        let nev = fajl.file_name().map(|nev| nev.to_string_lossy());
        nev.map_or(Ok(false), |nev| {
            van_szakasz(&fajl.with_file_name(INI), &nev)
                .map_err(|hiba| format!("a .picasa.ini nem olvasható: {hiba}"))
        })
    };
    let van = szakasz_van(forras)?;
    if van && szakasz_van(cel)? {
        return Err("a célmappa .picasa.ini fájljában már van ilyen nevű szakasz".to_owned());
    }
    let terv: Vec<Mozgas> = kisero::kiserok(forras)
        .into_iter()
        .map(|(fajta, ut)| (ut, kisero::kisero_cel(cel, &fajta)))
        .collect();
    if let Some((_, foglalt)) = terv.iter().find(|(_, hova)| hova.exists()) {
        return Err(format!(
            "a megőrzött eredeti helye foglalt: {}",
            foglalt.display()
        ));
    }

    let mut fajlok = Vec::new();
    let mut szakaszok = Vec::new();
    for (honnan, hova) in terv {
        let lepes = hova
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| biztos_athelyezes(&honnan, &hova, muveletek));
        if let Err(hiba) = lepes {
            ures_mappat_torol(hova.parent());
            let maradek = visszavesz(&fajlok, &szakaszok, muveletek);
            return Err(format!(
                "a megőrzött eredetit nem sikerült átvinni: {}{maradek}",
                ok_szoveg(&hiba)
            ));
        }
        fajlok.push((honnan, hova));
    }
    for (honnan, hova) in &fajlok {
        match szakaszt_visz(honnan, hova) {
            Ok(true) => szakaszok.push((honnan.clone(), hova.clone())),
            Ok(false) => {}
            Err(hiba) => {
                let maradek = visszavesz(&fajlok, &szakaszok, muveletek);
                return Err(format!("{hiba}{maradek}"));
            }
        }
    }
    if let Err(hiba) = biztos_athelyezes(forras, cel, muveletek) {
        let maradek = visszavesz(&fajlok, &szakaszok, muveletek);
        return Err(format!("{}{maradek}", ok_szoveg(&hiba)));
    }
    if van {
        szakaszt_visz(forras, cel).map_err(|hiba| {
            format!(
                "a fájl átkerült ide: {}, de a beállításait nem sikerült teljesen átvinni ({hiba})",
                cel.display()
            )
        })?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "athelyezes_tesztek.rs"]
pub(crate) mod tesztek;
