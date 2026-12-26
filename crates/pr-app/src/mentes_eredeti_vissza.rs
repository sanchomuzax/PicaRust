//! A mentés-visszavonás és az eredeti kép visszaállítása (#873). Mérce a PicasaPy
//! `edit/save_operations.py` (`undo_save`, `revert`), `edit/save_storage.py` és
//! `edit/saved_fingerprint.py` modulja.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pr_ini::iras::{betolt_vagy_ures, forras_utvonal};
use pr_ini::IniDocument;

use super::{
    atmeneti_ut, lecserel, mappa_es_nev, uj_fajlba, Hiba, Pont, EREDETIK, PILLANATKEPEK,
    REGI_EREDETIK,
};

#[path = "mentes_eredeti_allapot.rs"]
mod allapot;
#[path = "mentes_eredeti_ininyom.rs"]
mod ininyom;
#[path = "mentes_eredeti_ujjlenyomat.rs"]
mod ujjlenyomat;

pub(crate) use allapot::{allapotfajl, allapottal};
use ininyom::{szakasz_ertek, IniNyom};
use ujjlenyomat::tartalom_alairas;

/// Az eredeti-mappák a PicasaPy `ORIGINALS_DIR_NAMES` sorrendjében.
const EREDETI_MAPPAK: [&str; 2] = [REGI_EREDETIK, EREDETIK];
/// A PicaRust mentése által a mappa ini-jéből kivett kulcsok.
const FORGATAS: [&str; 2] = ["rotate", "flipped"];
/// A Visszaállítás által a mappa ini-jéből törölt kulcsok (PicasaPy `_EDIT_BOOKKEEPING_KEYS`);
/// a `crop`, a `text`, a `moddate` és a `backuphash` megmarad.
const VISSZA_KULCSOK: [&str; 5] = ["filters", "redo", "rotate", "flipped", "textactive"];
/// Az eredetik ini-jéből a lánc kerül ki, és a PicaRust saját, összesített forgatása és
/// tükrözése: a visszaállított képre már nem érvényes.
const EREDETI_TORLENDO: [&str; 3] = ["filters", "rotate", "flipped"];
/// A mentés könyvelése az eredetik ini-jében, amit a visszavonás elhasznál.
const MENTES_KONYVELES: [&str; 4] = ["filters", "moddate", "text", "textactive"];

/// A kép a művelet előtt, a hibaági visszaíráshoz.
struct Kep {
    bajtok: Vec<u8>,
    adatok: fs::Metadata,
}

impl Kep {
    fn olvas(ut: &Path) -> io::Result<Option<Self>> {
        match fs::read(ut) {
            Ok(bajtok) => Ok(Some(Self {
                bajtok,
                adatok: fs::metadata(ut)?,
            })),
            Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(hiba) => Err(hiba),
        }
    }
}

/// Új írás a kép helyére, átnevezéssel; `ido` nélkül a fájlidő a mostani.
fn kep_irasa(
    ut: &Path,
    bajtok: &[u8],
    jogok: Option<fs::Permissions>,
    ido: Option<SystemTime>,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> io::Result<()> {
    let atmeneti = atmeneti_ut(ut);
    let eredmeny =
        uj_fajlba(&atmeneti, bajtok, jogok, ido).and_then(|()| lecserel(&atmeneti, ut, pont));
    if eredmeny.is_err() {
        drop(fs::remove_file(&atmeneti));
    }
    eredmeny
}

/// A hibaág: előbb az ini-k kulcsai (fordított sorrendben), utána a kép. A visszaállítás
/// hibája fontosabb az eredetinél.
fn visszagorget(hiba: io::Error, inik: [&IniNyom; 2], ut: &Path, elotte: Option<&Kep>) -> Hiba {
    let mut vissza = None;
    for ini in inik {
        vissza = vissza.or(ini.visszaallit().err());
    }
    if let Some(kep) = elotte {
        let irva = kep_irasa(
            ut,
            &kep.bajtok,
            Some(kep.adatok.permissions()),
            kep.adatok.modified().ok(),
            &|_| Ok(()),
        );
        vissza = vissza.or(irva.err());
    }
    Hiba::from(vissza.unwrap_or(hiba))
}

fn eredeti_ut(ut: &Path) -> Option<PathBuf> {
    let (mappa, nev) = mappa_es_nev(ut)?;
    EREDETI_MAPPAK
        .iter()
        .map(|dir| mappa.join(dir).join(nev))
        .find(|cel| cel.is_file())
}

/// Az eredetik ini-je (PicasaPy `_original_ini_path`): a másolat mappájáé, ennek híján a
/// meglévő eredeti-mappa ini-je, végül az új `.picasaoriginals`.
fn eredeti_ini_ut(mappa: &Path, masolat: Option<&Path>) -> PathBuf {
    if let Some(masolat) = masolat {
        return masolat.with_file_name(".picasa.ini");
    }
    EREDETI_MAPPAK
        .iter()
        .map(|dir| mappa.join(dir).join(".picasa.ini"))
        .find(|ini| forras_utvonal(ini).is_some())
        .unwrap_or_else(|| mappa.join(EREDETIK).join(".picasa.ini"))
}

fn pillanatkep_szama(ut: &Path, foto_nev: &str) -> Option<u32> {
    let foto = Path::new(foto_nev);
    let to = foto.file_stem()?.to_str()?;
    let kit = foto
        .extension()
        .map(|kit| format!(".{}", kit.to_string_lossy()))?;
    let nev = ut.file_name()?.to_str()?;
    let szam = nev.strip_prefix(&format!("{to}."))?.strip_suffix(&kit)?;
    if !szam.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    szam.parse().ok()
}

/// A kép pillanatképei sorszám szerint (PicasaPy `_existing_snapshots`): csak a
/// `.picasaoriginals` és az alkönyvtára. A közös helyen a képmappában is meglévő név egy
/// másik kép eredetije, azt békén hagyjuk.
fn pillanatkepek(ut: &Path) -> io::Result<Vec<(u32, PathBuf)>> {
    let Some((mappa, nev)) = mappa_es_nev(ut) else {
        return Ok(Vec::new());
    };
    let kozos = mappa.join(EREDETIK);
    let mut kepek = Vec::new();
    for (hely, gazdas_szures) in [(kozos.join(PILLANATKEPEK), false), (kozos, true)] {
        let bejaras = match fs::read_dir(&hely) {
            Ok(bejaras) => bejaras,
            Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => continue,
            Err(hiba) => return Err(hiba),
        };
        for bejegyzes in bejaras {
            let bejegyzes = bejegyzes?;
            let jelolt = bejegyzes.path();
            if !jelolt.is_file() || (gazdas_szures && mappa.join(bejegyzes.file_name()).exists()) {
                continue;
            }
            if let Some(szam) = pillanatkep_szama(&jelolt, nev) {
                kepek.push((szam, jelolt));
            }
        }
    }
    kepek.sort();
    Ok(kepek)
}

fn mappa_nevei(mappa: &Path) -> Vec<String> {
    EREDETI_MAPPAK
        .iter()
        .filter_map(|dir| fs::read_dir(mappa.join(dir)).ok())
        .flatten()
        .filter_map(Result::ok)
        .map(|bejegyzes| bejegyzes.file_name().to_string_lossy().into_owned())
        .collect()
}

/// Van-e a célok közt már mentett kép, ettől aktív a Visszaállítás menüpont (PicasaPy
/// `hasSavedBackup`): valamelyik eredeti-mappában a kép tőnevével kezdődő fájl. Mappánként
/// egyszer listáz.
pub(crate) fn van_mentett_masolat(utak: &[PathBuf]) -> bool {
    let mut mappak: HashMap<&Path, Vec<String>> = HashMap::new();
    utak.iter().any(|ut| {
        let (Some((mappa, _)), Some(to)) = (mappa_es_nev(ut), ut.file_stem()) else {
            return false;
        };
        let to = to.to_string_lossy();
        mappak
            .entry(mappa)
            .or_insert_with(|| mappa_nevei(mappa))
            .iter()
            .any(|nev| nev.starts_with(to.as_ref()))
    })
}

fn masolat_merete(ut: &Path) -> Option<u64> {
    fs::metadata(eredeti_ut(ut)?).ok().map(|adat| adat.len())
}

/// Igaz, ha a kép a mentés óta a programon kívül módosult. Adat nélkül (sérült, gazdátlan
/// vagy elfelejtett állapot) nincs figyelmeztetés.
pub(crate) fn kulso_valtozas(ut: &Path) -> bool {
    let Some((_, pillanatkep)) = pillanatkepek(ut).ok().and_then(|mut kepek| kepek.pop()) else {
        return false;
    };
    let Some(mentes) = allapot::betolt(&pillanatkep) else {
        return false;
    };
    if mentes.elfelejtve || masolat_merete(ut) != Some(mentes.masolat_meret) {
        return false;
    }
    fs::read(ut).is_ok_and(|bajtok| tartalom_alairas(&bajtok) != mentes.mentett)
}

/// A Visszaállítás és a visszavonás után a legutóbbi mentés ujjlenyomata elavult.
fn ujjlenyomat_elfelejtese(ut: &Path) -> io::Result<()> {
    let Some((_, pillanatkep)) = pillanatkepek(ut)?.pop() else {
        return Ok(());
    };
    let Some(mentes) = allapot::betolt(&pillanatkep) else {
        return Ok(());
    };
    let elfelejtett = allapot::Allapot {
        elfelejtve: true,
        ..mentes
    };
    allapot::kiir(&pillanatkep, &elfelejtett).map(drop)
}

/// A mentés előtti forgatást és a kiírt kép ujjlenyomatát a pillanatkép mellé menti.
pub(super) fn mentes_meta_mentese(
    pillanatkep: &Path,
    foto_nev: &str,
    fo_dok: &IniDocument,
    eredeti_ini: &Path,
    kiirt_kep: &[u8],
) -> io::Result<PathBuf> {
    let regi_dok = betolt_vagy_ures(eredeti_ini)?;
    let mentes = allapot::Allapot {
        fo_forgatas: FORGATAS.map(|kulcs| szakasz_ertek(fo_dok, foto_nev, kulcs)),
        eredeti_forgatas: FORGATAS.map(|kulcs| szakasz_ertek(&regi_dok, foto_nev, kulcs)),
        mentett: tartalom_alairas(kiirt_kep),
        masolat_meret: fs::metadata(eredeti_ini.with_file_name(foto_nev))?.len(),
        elfelejtve: false,
    };
    allapot::kiir(pillanatkep, &mentes)
}

fn torolve(
    dok: &IniDocument,
    nev: &str,
    kulcsok: &[&str],
) -> Result<IniDocument, pr_ini::IniError> {
    kulcsok
        .iter()
        .try_fold(dok.clone(), |dok, kulcs| dok.kulcs_torolve(nev, kulcs))
}

fn visszaallitas_pontokkal(ut: &Path, pont: &dyn Fn(Pont) -> io::Result<()>) -> Result<(), Hiba> {
    let (mappa, nev) = mappa_es_nev(ut).ok_or(Hiba::Lemez(2))?;
    let masolat = eredeti_ut(ut).ok_or(Hiba::NincsEredeti)?;
    let mut fo = IniNyom::olvas(mappa.join(".picasa.ini"), nev)?;
    let mut eredetik = IniNyom::olvas(masolat.with_file_name(".picasa.ini"), nev)?;
    let elotte = Kep::olvas(ut)?;
    let eredeti = fs::read(&masolat)?;
    let jogok = match &elotte {
        Some(kep) => kep.adatok.permissions(),
        None => fs::metadata(&masolat)?.permissions(),
    };
    // a PicasaPy új írást végez: a fájlidő a mostani
    kep_irasa(ut, &eredeti, Some(jogok), None, pont)?;
    let inik = (|| -> io::Result<()> {
        pont(Pont::Csere)?;
        fo.frissit(|dok| torolve(dok, nev, &VISSZA_KULCSOK))?;
        pont(Pont::Ini)?;
        if EREDETI_TORLENDO
            .iter()
            .any(|kulcs| eredetik.ertek(kulcs).is_some())
        {
            eredetik.frissit(|dok| torolve(dok, nev, &EREDETI_TORLENDO))?;
        }
        Ok(())
    })();
    if let Err(hiba) = inik {
        return Err(visszagorget(hiba, [&eredetik, &fo], ut, elotte.as_ref()));
    }
    // ha nem sikerül, a következő Visszaállítás legfeljebb fölöslegesen kérdez rá
    drop(ujjlenyomat_elfelejtese(ut));
    Ok(())
}

pub(crate) fn eredeti_visszaallitasa(ut: &Path) -> Result<(), Hiba> {
    visszaallitas_pontokkal(ut, &|_pont| {
        #[cfg(test)]
        super::kapu::hiba(ut, _pont)?;
        Ok(())
    })
}

fn visszavonas_pontokkal(ut: &Path, pont: &dyn Fn(Pont) -> io::Result<()>) -> Result<(), Hiba> {
    let (mappa, nev) = mappa_es_nev(ut).ok_or(Hiba::Lemez(2))?;
    let (_, pillanatkep) = pillanatkepek(ut)?.pop().ok_or(Hiba::NincsMentes)?;
    let masolat = eredeti_ut(ut);
    let mut fo = IniNyom::olvas(mappa.join(".picasa.ini"), nev)?;
    let mut eredetik = IniNyom::olvas(eredeti_ini_ut(mappa, masolat.as_deref()), nev)?;
    let lanc = eredetik
        .ertek("filters")
        .filter(|lanc| !lanc.is_empty())
        .or_else(|| fo.ertek("redo").filter(|lanc| !lanc.is_empty()));
    let mentett_ido = eredetik.ertek("moddate");
    let feliratok = ["text", "textactive"].map(|kulcs| (kulcs, eredetik.ertek(kulcs)));
    let elozo_bajtok = fs::read(&pillanatkep)?;
    let elotte = Kep::olvas(ut)?;
    let masolat_ido = masolat
        .as_deref()
        .map(|masolat| fs::metadata(masolat).and_then(|adat| adat.modified()))
        .transpose()?;
    let elso_mentes = masolat
        .as_deref()
        .map(fs::read)
        .transpose()?
        .is_some_and(|bajtok| bajtok == elozo_bajtok);
    // az állapot csak akkor ehhez a képhez tartozik, ha a mostani kép a mentett
    let mentes = allapot::betolt(&pillanatkep).filter(|mentes| {
        elotte
            .as_ref()
            .is_some_and(|kep| tartalom_alairas(&kep.bajtok) == mentes.mentett)
    });
    let jogok = match &elotte {
        Some(kep) => kep.adatok.permissions(),
        None => fs::metadata(&pillanatkep)?.permissions(),
    };
    kep_irasa(ut, &elozo_bajtok, Some(jogok), None, pont)?;
    let inik = (|| -> io::Result<()> {
        pont(Pont::Csere)?;
        let hash = crate::szerkeszto::aktualis_backuphash()?;
        fo.frissit(|dok| {
            // a backuphash előbb: a szakasz így nem ürül ki, és a helyén marad
            let mut uj = dok.ertek_beallitva(nev, "backuphash", &hash)?;
            uj = match &lanc {
                Some(lanc) => uj.ertek_beallitva(nev, "filters", lanc)?,
                None => uj.kulcs_torolve(nev, "filters")?,
            };
            uj = uj.kulcs_torolve(nev, "redo")?;
            if let Some(ido) = &mentett_ido {
                uj = uj.ertek_beallitva(nev, "moddate", ido)?;
            }
            for (kulcs, ertek) in &feliratok {
                if let Some(ertek) = ertek {
                    uj = uj.ertek_beallitva(nev, kulcs, ertek)?;
                }
            }
            // a PicaRust mentése vette ki: csak akkor jön vissza, ha azóta nem keletkezett új
            let forgatas = mentes
                .iter()
                .flat_map(|m| FORGATAS.iter().zip(&m.fo_forgatas));
            for (kulcs, ertek) in forgatas {
                if let (Some(ertek), None) = (ertek, szakasz_ertek(dok, nev, kulcs)) {
                    uj = uj.ertek_beallitva(nev, kulcs, ertek)?;
                }
            }
            Ok(uj)
        })?;
        pont(Pont::Ini)?;
        eredetik.frissit(|dok| {
            let mut uj = torolve(dok, nev, &MENTES_KONYVELES)?;
            let Some(mentes) = &mentes else {
                return Ok(uj);
            };
            for (kulcs, ertek) in FORGATAS.iter().zip(&mentes.eredeti_forgatas) {
                uj = match ertek.as_deref().filter(|_| !elso_mentes) {
                    Some(ertek) => uj.ertek_beallitva(nev, kulcs, ertek)?,
                    None => uj.kulcs_torolve(nev, kulcs)?,
                };
            }
            Ok(uj)
        })
    })();
    if let Err(hiba) = inik {
        return Err(visszagorget(hiba, [&eredetik, &fo], ut, elotte.as_ref()));
    }
    // a PicasaPy az eredeti másolat idejét adja a képnek
    if let Some(ido) = masolat_ido {
        drop(
            fs::OpenOptions::new()
                .write(true)
                .open(ut)
                .and_then(|fajl| fajl.set_modified(ido)),
        );
    }
    drop(fs::remove_file(&pillanatkep));
    drop(fs::remove_file(allapotfajl(&pillanatkep)));
    if let Some(masolat) = masolat.filter(|_| elso_mentes) {
        drop(fs::remove_file(masolat));
    }
    drop(ujjlenyomat_elfelejtese(ut));
    Ok(())
}

pub(crate) fn utolso_mentes_visszavonasa(ut: &Path) -> Result<(), Hiba> {
    visszavonas_pontokkal(ut, &|_pont| {
        #[cfg(test)]
        super::kapu::hiba(ut, _pont)?;
        Ok(())
    })
}

#[cfg(test)]
#[path = "mentes_eredeti_vissza_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "mentes_eredeti_vissza_vegallapot_tesztek.rs"]
mod vegallapot_tesztek;
