//! Képek áthelyezése a lemezen (#548): a `fajlmuveletek` modell tervének végrehajtása.
//!
//! A kép a megőrzött eredetijével, a pillanatképeivel és a `.picasa.ini` szakaszával együtt megy
//! (PicasaPy `fileops/move.py`, `originals_move.py`). Sorrend: kísérők, kép, cél-ini,
//! forrás-ini. Az ini-t a `pr-ini` írja. A felület szálán egyik függvény sem hívható.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pr_ini::iras::{
    forras_utvonal, szakasz_atvitel, szakasz_atvitel_vagy_semmi, szakasz_masol, van_szakasz,
    SzakaszHiba,
};

use crate::fajlmuveletek::{
    FajlTeendo, FajlmuveletBemenet, KotegEredmeny, MuveletFajta, VegrehajtasiTerv,
};
use crate::mentes_masolat::eredeti::allapotfajl;

#[path = "athelyezes_fajl.rs"]
mod fajl;
#[path = "athelyezes_kiserok.rs"]
pub(crate) mod kisero;
#[path = "athelyezes_mappa.rs"]
pub(crate) mod mappa;
#[path = "athelyezes_naptar.rs"]
pub mod naptar;
#[path = "athelyezes_uj_mappa.rs"]
pub mod uj_mappa;

#[cfg(test)]
pub(crate) use fajl::csak_betut_valt;
pub use fajl::Muveletek;
pub(crate) use fajl::{biztos_athelyezes, sajat_nev};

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
                // tervezéshez a nem olvasható mappa üres; a hibát a képenkénti lépés mondja ki
                forras_eredetik.insert(
                    szulo.to_path_buf(),
                    kisero::mappa_allapota(szulo).unwrap_or_default(),
                );
            }
        }
        let kiserok = kisero::kiserok(ut)
            .unwrap_or_default()
            .into_iter()
            .map(|(fajta, _)| fajta)
            .collect();
        forras_kiserok.insert(ut.clone(), kiserok);
    }
    Ok(FajlmuveletBemenet::uj(utak, cel, cel_nevek, forras_nevek)
        .with_cel_eredetik(kisero::mappa_allapota(cel).unwrap_or_default())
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
            (FajlTeendo::Masolas, Some(cel)) if terv.muvelet == MuveletFajta::Masolas => {
                match kep_masolasa(&lepes.forras, cel, muveletek) {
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

/// A Windows megosztási és zárolási hibája, máshol `EAGAIN`, `EBUSY`, `ETXTBSY`.
#[cfg(windows)]
const ATMENETI_KODOK: [i32; 2] = [32, 33];
#[cfg(not(windows))]
const ATMENETI_KODOK: [i32; 3] = [11, 16, 26];

/// Víruskereső vagy szinkronprogram rövid zárolása (PicasaPy `_is_transient_lock_error`).
pub(crate) fn atmeneti_hiba(hiba: &io::Error) -> bool {
    matches!(
        hiba.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::WouldBlock
    ) || hiba
        .raw_os_error()
        .is_some_and(|kod| ATMENETI_KODOK.contains(&kod))
}

fn atmeneti_szakaszhiba(hiba: &SzakaszHiba) -> bool {
    let (SzakaszHiba::CelIras(hiba) | SzakaszHiba::ForrasTorles(hiba)) = hiba;
    atmeneti_hiba(hiba)
}

/// Átmeneti zárolásnál a lépés 100 ms múlva még egyszer lefut (PicasaPy `batch.py`).
fn ujraprobalva<T, E>(
    mut lepes: impl FnMut() -> Result<T, E>,
    atmeneti: fn(&E) -> bool,
) -> Result<T, E> {
    match lepes() {
        Err(hiba) if atmeneti(&hiba) => {
            std::thread::sleep(Duration::from_millis(100));
            lepes()
        }
        eredmeny => eredmeny,
    }
}

fn athelyez_ujraprobalva(forras: &Path, cel: &Path, muveletek: &Muveletek) -> io::Result<()> {
    ujraprobalva(|| biztos_athelyezes(forras, cel, muveletek), atmeneti_hiba)
}

type Atvitel = fn(&Path, &Path, &str, &str) -> Result<bool, SzakaszHiba>;

/// Az ini-szakasz átvitele egy fájl mellől a másik mellé; hamis, ha nem volt szakasz.
fn szakaszt_visz(honnan: &Path, hova: &Path, atvitel: Atvitel) -> Result<bool, SzakaszHiba> {
    let (Some(honnan_nev), Some(hova_nev)) = (honnan.file_name(), hova.file_name()) else {
        return Ok(false);
    };
    ujraprobalva(
        || {
            atvitel(
                &honnan.with_file_name(INI),
                &hova.with_file_name(INI),
                &honnan_nev.to_string_lossy(),
                &hova_nev.to_string_lossy(),
            )
        },
        atmeneti_szakaszhiba,
    )
}

/// Visszateszi a kísérőket és a szakaszaikat; a válasz a felhasználónak szóló figyelmeztetés.
fn visszavesz(fajlok: &[Mozgas], szakaszok: &[Mozgas], muveletek: &Muveletek) -> String {
    let mut ott_maradt = Vec::new();
    // előbb a szakaszok: utána a célmappa eredeti-mappája már eltűnhet
    for (honnan, hova) in szakaszok.iter().rev() {
        if szakaszt_visz(hova, honnan, szakasz_atvitel).is_err() {
            ott_maradt.push(hova.with_file_name(INI));
        }
    }
    for (honnan, hova) in fajlok.iter().rev() {
        if athelyez_ujraprobalva(hova, honnan, muveletek).is_err() {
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

/// A pillanatképek melletti PicaRust-állapotfájlok is a képpel mennek (#873). A célban
/// gazdátlanul maradt állapotfájl érvénytelen, ezért az útból elkerül.
fn allapotfajlokkal(terv: Vec<Mozgas>) -> Vec<Mozgas> {
    let allapotok: Vec<Mozgas> = terv
        .iter()
        .map(|(honnan, hova)| (allapotfajl(honnan), allapotfajl(hova)))
        .filter(|(honnan, _)| honnan.is_file())
        .collect();
    for (honnan, hova) in &allapotok {
        if !sajat_nev(honnan, hova) {
            drop(std::fs::remove_file(hova));
        }
    }
    terv.into_iter().chain(allapotok).collect()
}

/// A kísérők és a szakaszaik átvitele a kép előtt; bukásnál minden visszakerül. A válasz a
/// visszavételhez szükséges két lista.
fn kiserok_atvitele(
    terv: Vec<Mozgas>,
    muveletek: &Muveletek,
) -> Result<(Vec<Mozgas>, Vec<Mozgas>), String> {
    let mut fajlok = Vec::new();
    let mut szakaszok = Vec::new();
    for (honnan, hova) in terv {
        let lepes = hova
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| athelyez_ujraprobalva(&honnan, &hova, muveletek));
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
        match szakaszt_visz(honnan, hova, szakasz_atvitel_vagy_semmi) {
            Ok(true) => szakaszok.push((honnan.clone(), hova.clone())),
            Ok(false) => {}
            Err(hiba) => {
                let maradek = visszavesz(&fajlok, &szakaszok, muveletek);
                return Err(format!("{hiba}{maradek}"));
            }
        }
    }
    Ok((fajlok, szakaszok))
}

/// A kép már átment, a beállításai nem teljesen: hol a kép, és hol maradtak a beállítások
/// (PicasaPy `move.py`).
fn felbemaradt_uzenet(forras: &Path, cel: &Path, hiba: &SzakaszHiba) -> String {
    let forras_ini = forras.with_file_name(INI);
    // a ténylegesen létező fájl: régi mappában ez a `Picasa.ini`
    let forras_ini = forras_utvonal(&forras_ini).unwrap_or(forras_ini);
    let nev = forras
        .file_name()
        .map(|nev| nev.to_string_lossy().into_owned())
        .unwrap_or_default();
    match hiba {
        SzakaszHiba::CelIras(ok) => format!(
            "a fájl átkerült ide: {}, de a hozzá tartozó .picasa.ini bejegyzést nem sikerült a \
             célmappába írni ({}): {ok}. A kép beállításai (csillag, felirat, szerkesztések) \
             egyelőre itt maradtak: {}",
            cel.display(),
            cel.with_file_name(INI).display(),
            forras_ini.display()
        ),
        SzakaszHiba::ForrasTorles(ok) => format!(
            "a fájl átkerült ide: {}, és a .picasa.ini bejegyzése is, de a régi bejegyzést nem \
             sikerült törölni innen: {} ({ok}). A kép beállításai most mindkét mappa \
             ini-fájljában szerepelnek; a forrásmappából a(z) [{nev}] szakasz kézzel törölhető.",
            cel.display(),
            forras_ini.display()
        ),
    }
}

/// Igaz, ha a cél nevén a forrásétól különböző szakasz áll a mappa ini-jében.
pub(crate) fn mas_szakasz_all(forras: &Path, cel: &Path) -> std::io::Result<bool> {
    let nev = |ut: &Path| {
        ut.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    pr_ini::iras::kulon_szakaszok(&cel.with_file_name(INI), &nev(forras), &nev(cel))
}

/// Egy kép áthelyezése a kísérőivel és az ini-szakaszával. A hibaszöveg a felhasználóé.
fn kep_athelyezese(forras: &Path, cel: &Path, muveletek: &Muveletek) -> Result<(), String> {
    if !forras.is_file() {
        return Err("a fájl már nincs meg".to_owned());
    }
    if cel.symlink_metadata().is_ok() && !sajat_nev(forras, cel) {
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
    // csak betűt váltó átnevezésnél a célnéven talált szakasz lehet a kép sajátja
    let foglalt = if sajat_nev(forras, cel) {
        van && mas_szakasz_all(forras, cel)
            .map_err(|hiba| format!("a .picasa.ini nem olvasható: {hiba}"))?
    } else {
        van && szakasz_van(cel)?
    };
    if foglalt {
        return Err("a célmappa .picasa.ini fájljában már van ilyen nevű szakasz".to_owned());
    }
    // a nem olvasható kísérőmappánál a kép sem mozdul: a kísérője különben lemaradna
    let terv: Vec<Mozgas> = kisero::kiserok(forras)
        .map_err(|hiba| format!("a megőrzött eredeti mappája nem olvasható: {hiba}"))?
        .into_iter()
        .map(|(fajta, ut)| (ut, kisero::kisero_cel(cel, &fajta)))
        .collect();
    if let Some((_, foglalt)) = terv
        .iter()
        .find(|(honnan, hova)| hova.exists() && !sajat_nev(honnan, hova))
    {
        return Err(format!(
            "a megőrzött eredeti helye foglalt: {}",
            foglalt.display()
        ));
    }

    let (fajlok, szakaszok) = kiserok_atvitele(allapotfajlokkal(terv), muveletek)?;
    if let Err(hiba) = athelyez_ujraprobalva(forras, cel, muveletek) {
        let maradek = visszavesz(&fajlok, &szakaszok, muveletek);
        return Err(format!("{}{maradek}", ok_szoveg(&hiba)));
    }
    if van {
        szakaszt_visz(forras, cel, szakasz_atvitel)
            .map_err(|hiba| felbemaradt_uzenet(forras, cel, &hiba))?;
    }
    Ok(())
}

/// A kép, a megőrzött eredetijei és a Picasa-beállításai másolása; a forrás érintetlen marad.
fn kep_masolasa(forras: &Path, cel: &Path, muveletek: &Muveletek) -> Result<(), String> {
    if !forras.is_file() {
        return Err("a fájl már nincs meg".to_owned());
    }
    if cel.symlink_metadata().is_ok() {
        return Err("a célban már van ilyen nevű fájl".to_owned());
    }
    let kiserok = kisero::kiserok(forras)
        .map_err(|hiba| format!("a megőrzött eredeti mappája nem olvasható: {hiba}"))?;
    let kiserok: Vec<Mozgas> = kiserok
        .into_iter()
        .map(|(fajta, ut)| (ut, kisero::kisero_cel(cel, &fajta)))
        .collect();
    if let Some((_, foglalt)) = kiserok
        .iter()
        .find(|(_, cel)| cel.symlink_metadata().is_ok())
    {
        return Err(format!(
            "a megőrzött eredeti helye foglalt: {}",
            foglalt.display()
        ));
    }

    let mut kesz: Vec<Mozgas> = Vec::new();
    let mut fajlok: Vec<Mozgas> = vec![(forras.to_path_buf(), cel.to_path_buf())];
    fajlok.extend(kiserok);
    for (honnan, hova) in &fajlok {
        let lepes = hova
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| (muveletek.masol)(honnan, hova));
        if let Err(hiba) = lepes {
            for (_, kesz_cel) in kesz.iter().rev() {
                let _ = (muveletek.torol)(kesz_cel);
                ures_mappat_torol(kesz_cel.parent());
            }
            return Err(ok_szoveg(&hiba));
        }
        kesz.push((honnan.clone(), hova.clone()));
    }

    for (honnan, hova) in &fajlok {
        let (Some(honnan_nev), Some(hova_nev)) = (honnan.file_name(), hova.file_name()) else {
            continue;
        };
        if let Err(hiba) = szakasz_masol(
            &honnan.with_file_name(INI),
            &hova.with_file_name(INI),
            &honnan_nev.to_string_lossy(),
            &hova_nev.to_string_lossy(),
        ) {
            for (_, kesz_cel) in kesz.iter().rev() {
                let _ = (muveletek.torol)(kesz_cel);
                ures_mappat_torol(kesz_cel.parent());
            }
            return Err(format!(
                "a .picasa.ini beállításokat nem sikerült másolni: {hiba}"
            ));
        }
    }
    Ok(())
}

/// Egy kép áthelyezése a kísérőivel és az ini-szakaszával, valódi lemezműveletekkel.
pub(crate) fn kep_athelyezese_fajl(forras: &Path, cel: &Path) -> Result<(), String> {
    kep_athelyezese(forras, cel, &Muveletek::valodi())
}

#[cfg(test)]
#[path = "athelyezes_tesztek.rs"]
pub(crate) mod tesztek;
