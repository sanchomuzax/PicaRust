//! A mentés-visszavonás és az eredeti kép visszaállítása (#873). Mérce a PicasaPy
//! `edit/save_operations.py` (`undo_save`, `revert`), `edit/save_storage.py` és
//! `edit/saved_fingerprint.py` modulja.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pr_ini::iras::forras_utvonal;
use pr_ini::IniDocument;

use super::{
    atmeneti_ut, lecserel, mappa_es_nev, uj_fajlba, Hiba, Pont, EREDETIK, PILLANATKEPEK,
    REGI_EREDETIK,
};

#[path = "mentes_eredeti_allapot.rs"]
mod allapot;
#[path = "mentes_eredeti_ininyom.rs"]
mod ininyom;
#[path = "mentes_eredeti_meta.rs"]
mod meta;
#[path = "mentes_eredeti_tartalek.rs"]
mod tartalek;
#[path = "mentes_eredeti_ujjlenyomat.rs"]
mod ujjlenyomat;

pub(crate) use allapot::{allapotfajl, allapottal};
use ininyom::{szakasz_ertek, IniNyom};
pub(super) use meta::{mentes_meta_mentese, MentesAdatai};
use meta::{
    mentesek_elfelejtese, pillanatkep_allapota, ujjlenyomat_elfelejtese, visszaadando_felirat,
};
pub(crate) use tartalek::{kulso_valtozas_tartalekkal, tartalek_elfelejtese, tartalek_rogzitese};
use ujjlenyomat::tartalom_alairas;

/// Az eredeti-mappák a PicasaPy `ORIGINALS_DIR_NAMES` sorrendjében.
const EREDETI_MAPPAK: [&str; 2] = [REGI_EREDETIK, EREDETIK];
/// A PicaRust mentése által a mappa ini-jéből kivett kulcsok.
const FORGATAS: [&str; 2] = ["rotate", "flipped"];
/// A Visszaállítás által a mappa ini-jéből törölt kulcsok (PicasaPy `_EDIT_BOOKKEEPING_KEYS`);
/// a `crop`, a `text`, a `moddate` és a `backuphash` megmarad.
const VISSZA_KULCSOK: [&str; 5] = ["filters", "redo", "rotate", "flipped", "textactive"];
/// A Visszaállítás által az eredetik ini-jéből törölt kulcsok: a PicasaPy a `filters`-t veszi
/// ki, a PicaRust a saját összesített forgatását és tükrözését is (#928). A visszaadott, ráégetett
/// feliratnál a `FELIRAT` sorai is kimennek: a PicasaPy mért végállapotában csak a `moddate` marad.
const EREDETI_TORLENDO: [&str; 3] = ["filters", "rotate", "flipped"];
/// A mentés könyvelése az eredetik ini-jében, amit a visszavonás elhasznál.
const MENTES_KONYVELES: [&str; 4] = ["filters", "moddate", "text", "textactive"];
/// A ráégetett felirat sorai: a mentés az eredetik ini-jébe költözteti őket.
const FELIRAT: [&str; 2] = ["text", "textactive"];

/// A Visszaállítás és a Mentés visszavonása hibája az eredeti OS-hibaüzenettel együtt (#928).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VisszaHiba {
    pub(crate) hiba: Hiba,
    pub(crate) lemez_szoveg: Option<String>,
    pub(crate) lemez_kod: Option<i32>,
    /// A ténylegesen hibázó fájl.
    pub(crate) lemez_ut: Option<PathBuf>,
}

impl VisszaHiba {
    pub(crate) fn helyen(hiba: io::Error, ut: &Path) -> Self {
        Self {
            lemez_ut: Some(ut.to_path_buf()),
            ..Self::from(hiba)
        }
    }
}

/// A művelet eredménye; hibánál a hibázó fájl útjával.
fn itt<T>(eredmeny: io::Result<T>, ut: &Path) -> Result<T, VisszaHiba> {
    eredmeny.map_err(|hiba| VisszaHiba::helyen(hiba, ut))
}

impl From<io::Error> for VisszaHiba {
    fn from(hiba: io::Error) -> Self {
        let lemez_szoveg = Some(hiba.to_string());
        let lemez_kod = hiba.raw_os_error();
        Self {
            hiba: Hiba::from(hiba),
            lemez_szoveg,
            lemez_kod,
            lemez_ut: None,
        }
    }
}

impl From<Hiba> for VisszaHiba {
    fn from(hiba: Hiba) -> Self {
        Self {
            hiba,
            lemez_szoveg: None,
            lemez_kod: None,
            lemez_ut: None,
        }
    }
}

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
    if cfg!(windows) && fs::metadata(ut).is_ok_and(|adatok| adatok.permissions().readonly()) {
        return vedett_kep_irasa(ut, bajtok, jogok, ido, pont);
    }
    let atmeneti = atmeneti_ut(ut);
    let eredmeny =
        uj_fajlba(&atmeneti, bajtok, jogok, ido).and_then(|()| lecserel(&atmeneti, ut, pont));
    if eredmeny.is_err() {
        drop(fs::remove_file(&atmeneti));
    }
    eredmeny
}

/// Írásvédett kép cseréje. A Windows az írásvédett célt átnevezéssel sem írja felül, ezért a
/// védelem a csere idejére lekerül a képről, utána pedig hibánál is visszakerül.
fn vedett_kep_irasa(
    ut: &Path,
    bajtok: &[u8],
    jogok: Option<fs::Permissions>,
    ido: Option<SystemTime>,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> io::Result<()> {
    let vedett = fs::metadata(ut)?.permissions();
    let atmeneti = atmeneti_ut(ut);
    let eredmeny = uj_fajlba(&atmeneti, bajtok, None, ido)
        .and_then(|()| fs::metadata(&atmeneti))
        .and_then(|irhato| fs::set_permissions(ut, irhato.permissions()))
        .and_then(|()| lecserel(&atmeneti, ut, pont));
    if eredmeny.is_ok() {
        drop(fs::set_permissions(ut, jogok.unwrap_or(vedett)));
    } else {
        drop(fs::set_permissions(ut, vedett));
        drop(fs::remove_file(&atmeneti));
    }
    eredmeny
}

/// A hibaág: előbb az ini-k kulcsai (fordított sorrendben), utána a kép. Ha a visszaírás is
/// elbukik, a PicasaPy `_revert_after_image_locked` és `_undo_after_image_locked` üzenete
/// mondja meg, hogy az állapot eltér, és hol az eredeti.
fn visszagorget(
    hiba: VisszaHiba,
    hatter: &Hatter,
    elotte: Option<&Kep>,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> VisszaHiba {
    let ok = hiba.lemez_szoveg.clone().unwrap_or_default();
    let mut reszletek: Vec<String> = hatter
        .inik
        .iter()
        .filter_map(|ini| ini.visszaallit().err())
        .map(|hiba| hiba.to_string())
        .collect();
    if let Some(kep) = elotte {
        let irva = kep_irasa(
            hatter.ut,
            &kep.bajtok,
            Some(kep.adatok.permissions()),
            kep.adatok.modified().ok(),
            pont,
        );
        if let Err(kep_hiba) = irva {
            reszletek.push(format!(
                "A kép elmentődött ({}), de a .picasa.ini nyilvántartása nem frissült ({ok}), \
                 és a kép mentés előtti állapotát sem sikerült visszaállítani ({kep_hiba}). A kép \
                 a következő megnyitáskor kétszer szerkesztettnek látszhat; az érintetlen eredeti \
                 itt található: {} (a(z) .picasaoriginals mappában).",
                hatter.ut.display(),
                hatter.eredeti.display()
            ));
        }
    }
    if reszletek.is_empty() {
        return hiba;
    }
    VisszaHiba::from(Hiba::Elter(format!(
        "{} meghiúsult, és a korábbi fájlállapot teljes visszaállítása sem sikerült: {}",
        hatter.muvelet,
        reszletek.join("; ")
    )))
}

/// Amiből a hibaág dolgozik.
struct Hatter<'a> {
    muvelet: &'static str,
    ut: &'a Path,
    /// Az eredeti, amely a hibaüzenetben a mentőöv.
    eredeti: &'a Path,
    inik: [&'a IniNyom; 2],
}

/// A PicasaPy `ambiguous_snapshot_names` üzenete: a régi helyű pillanatkép neve önálló képé
/// is lehet, ezért nem nyúlunk hozzá.
fn ketertelmu(ut: &Path) -> Option<Hiba> {
    let (mappa, nev) = mappa_es_nev(ut)?;
    let mut nevek: Vec<String> = fs::read_dir(mappa.join(EREDETIK))
        .ok()?
        .filter_map(Result::ok)
        .map(|bejegyzes| bejegyzes.path())
        .filter(|jelolt| jelolt.is_file() && pillanatkep_szama(jelolt, nev).is_some())
        .filter_map(|jelolt| Some(jelolt.file_name()?.to_string_lossy().into_owned()))
        .filter(|fajl| mappa.join(fajl).exists())
        .collect();
    if nevek.is_empty() {
        return None;
    }
    nevek.sort();
    let nevek = nevek.join(", ");
    Some(Hiba::Ketertelmu(format!(
        "A legutóbbi mentést nem tudjuk visszavonni ennél a képnél: {nev}. A(z) \
         „.picasaoriginals” mappában van hozzá illő fájl ({nevek}), de a képmappában UGYANEZEN \
         a néven önálló kép is áll - így nem dönthető el, hogy az a kép mentés előtti állapota-e, \
         vagy a másik kép megőrzött eredetije. Biztonságból békén hagyjuk: a visszavonás azt a \
         fájlt törölné, és ha a másik képhez tartozik, annak a visszaútja veszne el. Ha vissza \
         szeretné kapni a visszavonás lehetőségét, adjon a(z) {nevek} nevű képnek másik nevet."
    )))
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

/// Hálózati (UNC) útvonal; a `\\?\` előtagú helyi útvonal nem az.
fn halozati(ut: &Path) -> bool {
    let szoveg = ut.to_string_lossy();
    match szoveg.strip_prefix(r"\\?\") {
        Some(maradek) => maradek.starts_with(r"UNC\"),
        None => szoveg.starts_with(r"\\") || szoveg.starts_with("//"),
    }
}

/// Igaz, ha a kép a mentés óta a programon kívül módosult. Hálózati mappán a PicasaPy
/// `save_external_change.py` nem vizsgál ujjlenyomatot, és mi sem. Adat nélkül (sérült, gazdátlan
/// vagy elfelejtett állapot) nincs figyelmeztetés.
pub(crate) fn kulso_valtozas(ut: &Path) -> bool {
    if halozati(ut) {
        return false;
    }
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

fn torolve(
    dok: &IniDocument,
    nev: &str,
    kulcsok: &[&str],
) -> Result<IniDocument, pr_ini::IniError> {
    kulcsok
        .iter()
        .try_fold(dok.clone(), |dok, kulcs| dok.kulcs_torolve(nev, kulcs))
}

fn visszaallitas_reszlettel(
    ut: &Path,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> Result<(), VisszaHiba> {
    let (mappa, nev) = mappa_es_nev(ut).ok_or(Hiba::Lemez(2))?;
    let masolat = eredeti_ut(ut).ok_or(Hiba::NincsEredeti)?;
    let fo_ini = mappa.join(".picasa.ini");
    let eredeti_ini = masolat.with_file_name(".picasa.ini");
    let mut fo = itt(IniNyom::olvas(fo_ini.clone(), nev), &fo_ini)?;
    let mut eredetik = itt(IniNyom::olvas(eredeti_ini.clone(), nev), &eredeti_ini)?;
    let elotte = itt(Kep::olvas(ut), ut)?;
    let eredeti = itt(fs::read(&masolat), &masolat)?;
    // csak a legutóbbi mentés szerint ráégetett felirat jön vissza: a rejtett a mappa ini-jében
    // maradt, a törölt pedig nem tér vissza
    let utolso = itt(pillanatkepek(ut), &mappa.join(EREDETIK))?.pop();
    let felirat = visszaadando_felirat(
        utolso
            .as_ref()
            .map(|(_, pillanatkep)| pillanatkep.as_path()),
        &FELIRAT.map(|kulcs| eredetik.ertek(kulcs)),
    );
    let torlendo: Vec<&str> = EREDETI_TORLENDO
        .iter()
        .chain(FELIRAT.iter().filter(|_| felirat.torlendo))
        .copied()
        .collect();
    let jogok = match &elotte {
        Some(kep) => kep.adatok.permissions(),
        None => itt(fs::metadata(&masolat), &masolat)?.permissions(),
    };
    // a PicasaPy új írást végez: a fájlidő a mostani
    itt(kep_irasa(ut, &eredeti, Some(jogok), None, pont), ut)?;
    let inik = (|| -> Result<(), VisszaHiba> {
        itt(pont(Pont::Csere), &fo_ini)?;
        let irva = fo.frissit(|dok| {
            let mut uj = torolve(dok, nev, &VISSZA_KULCSOK)?;
            // a mentés óta beírt felirat megmarad
            if let (Some(text), None) = (&felirat.szoveg, szakasz_ertek(dok, nev, "text")) {
                uj = uj.ertek_beallitva(nev, "text", text)?;
            }
            Ok(uj)
        });
        itt(irva, &fo_ini)?;
        itt(pont(Pont::Ini), &eredeti_ini)?;
        if torlendo.iter().any(|kulcs| eredetik.ertek(kulcs).is_some()) {
            let irva = eredetik.frissit(|dok| torolve(dok, nev, &torlendo));
            itt(irva, &eredeti_ini)?;
        }
        // utoljára, hogy hibánál a képpel és az ini-kkel együtt visszaállhasson
        mentesek_elfelejtese(ut, pont).map_err(|(fajl, hiba)| VisszaHiba::helyen(hiba, &fajl))
    })();
    if let Err(hiba) = inik {
        let hatter = Hatter {
            muvelet: "A visszaállítás",
            ut,
            eredeti: &masolat,
            inik: [&eredetik, &fo],
        };
        return Err(visszagorget(hiba, &hatter, elotte.as_ref(), pont));
    }
    Ok(())
}

#[cfg(test)]
fn visszaallitas_pontokkal(ut: &Path, pont: &dyn Fn(Pont) -> io::Result<()>) -> Result<(), Hiba> {
    visszaallitas_reszlettel(ut, pont).map_err(|e| e.hiba)
}

pub(crate) fn eredeti_visszaallitasa_reszlettel(ut: &Path) -> Result<(), VisszaHiba> {
    visszaallitas_reszlettel(ut, &|_pont| {
        #[cfg(test)]
        super::kapu::varj(ut, _pont);
        #[cfg(test)]
        super::kapu::hiba(ut, _pont)?;
        Ok(())
    })
}

#[cfg(test)]
pub(crate) fn eredeti_visszaallitasa(ut: &Path) -> Result<(), Hiba> {
    eredeti_visszaallitasa_reszlettel(ut).map_err(|e| e.hiba)
}

/// Igaz, ha a visszavonás ténylegesen változtatna az eredetik ini-jén; így elkerülhető a
/// felesleges írás vagy írásvédett ini miatti hiba (#928).
fn eredeti_valtozik_visszavonaskor(
    eredetik: &IniNyom,
    sajat: Option<&allapot::Allapot>,
    elso_mentes: bool,
) -> bool {
    if ["filters", "moddate"]
        .iter()
        .any(|kulcs| eredetik.ertek(kulcs).is_some())
    {
        return true;
    }
    if FELIRAT.iter().enumerate().any(|(i, kulcs)| {
        let vart = sajat.and_then(|m| m.elozo_felirat[i].as_deref());
        eredetik.ertek(kulcs).as_deref() != vart
    }) {
        return true;
    }
    // állapot nélkül a forgatás és tükrözés sorai maradnak (PicasaPy `undo_save`)
    sajat.is_some_and(|mentes| {
        FORGATAS.iter().enumerate().any(|(i, kulcs)| {
            let vart = mentes.eredeti_forgatas[i]
                .as_deref()
                .filter(|_| !elso_mentes);
            eredetik.ertek(kulcs).as_deref() != vart
        })
    })
}

fn visszavonas_reszlettel(
    ut: &Path,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> Result<(), VisszaHiba> {
    let (mappa, nev) = mappa_es_nev(ut).ok_or(Hiba::Lemez(2))?;
    let talalt = itt(pillanatkepek(ut), &mappa.join(EREDETIK))?.pop();
    let Some((_, pillanatkep)) = talalt else {
        return Err(ketertelmu(ut).unwrap_or(Hiba::NincsMentes).into());
    };
    let masolat = eredeti_ut(ut);
    let fo_ini = mappa.join(".picasa.ini");
    let eredeti_ini = eredeti_ini_ut(mappa, masolat.as_deref());
    let mut fo = itt(IniNyom::olvas(fo_ini.clone(), nev), &fo_ini)?;
    let mut eredetik = itt(IniNyom::olvas(eredeti_ini.clone(), nev), &eredeti_ini)?;
    let lanc = eredetik
        .ertek("filters")
        .filter(|lanc| !lanc.is_empty())
        .or_else(|| fo.ertek("redo").filter(|lanc| !lanc.is_empty()));
    let mentett_ido = eredetik.ertek("moddate");
    let elozo_bajtok = itt(fs::read(&pillanatkep), &pillanatkep)?;
    // az állapot csak akkor ehhez a pillanatképhez tartozik, ha a mentés előtti kép egyezik
    let sajat = pillanatkep_allapota(&pillanatkep, &elozo_bajtok);
    // ha ez a mentés nem égetett feliratot, a sorok egy korábbié: a képen már rajta vannak
    let feliratok = FELIRAT.map(|kulcs| {
        let egett = sajat.as_ref().is_none_or(|mentes| mentes.felirat_egett);
        (kulcs, eredetik.ertek(kulcs).filter(|_| egett))
    });
    let elotte = itt(Kep::olvas(ut), ut)?;
    let (masolat_ido, masolat_bajtok) = match masolat.as_deref() {
        Some(masolat) => (
            Some(itt(
                fs::metadata(masolat).and_then(|adat| adat.modified()),
                masolat,
            )?),
            Some(itt(fs::read(masolat), masolat)?),
        ),
        None => (None, None),
    };
    let elso_mentes = masolat_bajtok.as_ref() == Some(&elozo_bajtok);
    // Visszaállítás után a kép helyén az eredeti áll, a mappa ini-je pedig visszakapta a
    // feliratot: a visszaadott képen az már rajta van, ezért a sor kikerül
    let visszaallitas_utan = !elso_mentes
        && elotte
            .as_ref()
            .is_some_and(|kep| Some(&kep.bajtok) == masolat_bajtok.as_ref());
    let raegett = sajat
        .as_ref()
        .filter(|mentes| visszaallitas_utan && !mentes.felirat_egett)
        .and_then(|mentes| mentes.elozo_felirat[0].clone());
    let jogok = match &elotte {
        Some(kep) => kep.adatok.permissions(),
        None => itt(fs::metadata(&pillanatkep), &pillanatkep)?.permissions(),
    };
    // a PicasaPy az eredeti másolat idejét adja a képnek; a jogok előtt, hogy írásvédett
    // képnél is beálljon
    itt(
        kep_irasa(ut, &elozo_bajtok, Some(jogok), masolat_ido, pont),
        ut,
    )?;
    let inik = (|| -> Result<(), VisszaHiba> {
        itt(pont(Pont::Csere), &fo_ini)?;
        let hash = itt(crate::szerkeszto::aktualis_backuphash(), &fo_ini)?;
        let irva = fo.frissit(|dok| {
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
            // a PicaRust mentése vette ki: akkor is visszajön, ha a képet közben más írta át,
            // kivéve ha azóta új forgatás/tükrözés került a szakaszba
            let forgatas = sajat
                .iter()
                .flat_map(|m| FORGATAS.iter().zip(&m.fo_forgatas));
            for (kulcs, ertek) in forgatas {
                if let (Some(ertek), None) = (ertek, szakasz_ertek(dok, nev, kulcs)) {
                    uj = uj.ertek_beallitva(nev, kulcs, ertek)?;
                }
            }
            if raegett.is_some() && szakasz_ertek(&uj, nev, "text") == raegett {
                uj = torolve(&uj, nev, &FELIRAT)?;
            }
            Ok(uj)
        });
        itt(irva, &fo_ini)?;
        itt(pont(Pont::Ini), &eredeti_ini)?;
        if eredeti_valtozik_visszavonaskor(&eredetik, sajat.as_ref(), elso_mentes) {
            let irva = eredetik.frissit(|dok| {
                let mut uj = torolve(dok, nev, &MENTES_KONYVELES)?;
                // a korábbi mentés feliratsorai visszakerülnek
                let elozo = sajat
                    .iter()
                    .flat_map(|m| FELIRAT.iter().zip(&m.elozo_felirat));
                for (kulcs, ertek) in elozo {
                    if let Some(ertek) = ertek {
                        uj = uj.ertek_beallitva(nev, kulcs, ertek)?;
                    }
                }
                if let Some(mentes) = &sajat {
                    for (kulcs, ertek) in FORGATAS.iter().zip(&mentes.eredeti_forgatas) {
                        uj = match ertek.as_deref().filter(|_| !elso_mentes) {
                            Some(ertek) => uj.ertek_beallitva(nev, kulcs, ertek)?,
                            None => uj.kulcs_torolve(nev, kulcs)?,
                        };
                    }
                }
                Ok(uj)
            });
            itt(irva, &eredeti_ini)?;
        }
        Ok(())
    })();
    if let Err(hiba) = inik {
        let hatter = Hatter {
            muvelet: "A visszavonás",
            ut,
            eredeti: &pillanatkep,
            inik: [&eredetik, &fo],
        };
        return Err(visszagorget(hiba, &hatter, elotte.as_ref(), pont));
    }
    drop(fs::remove_file(&pillanatkep));
    drop(fs::remove_file(allapotfajl(&pillanatkep)));
    if let Some(masolat) = masolat.filter(|_| elso_mentes) {
        drop(fs::remove_file(masolat));
    }
    drop(ujjlenyomat_elfelejtese(ut));
    Ok(())
}

#[cfg(test)]
fn visszavonas_pontokkal(ut: &Path, pont: &dyn Fn(Pont) -> io::Result<()>) -> Result<(), Hiba> {
    visszavonas_reszlettel(ut, pont).map_err(|e| e.hiba)
}

pub(crate) fn utolso_mentes_visszavonasa_reszlettel(ut: &Path) -> Result<(), VisszaHiba> {
    visszavonas_reszlettel(ut, &|_pont| {
        #[cfg(test)]
        super::kapu::hiba(ut, _pont)?;
        Ok(())
    })
}

#[cfg(test)]
pub(crate) fn utolso_mentes_visszavonasa(ut: &Path) -> Result<(), Hiba> {
    utolso_mentes_visszavonasa_reszlettel(ut).map_err(|e| e.hiba)
}

#[cfg(test)]
#[path = "mentes_eredeti_vissza_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "mentes_eredeti_vissza_vegallapot_tesztek.rs"]
mod vegallapot_tesztek;
