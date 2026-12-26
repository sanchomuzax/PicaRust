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
/// A Visszaállítás által az eredetik ini-jéből törölt kulcsok: a PicasaPy csak a `filters`-t
/// veszi ki, a PicaRust pedig a saját összesített forgatását és tükrözését is (#928). A
/// `text`, `textactive` és `moddate` sorok a PicasaPy szerint megmaradnak.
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
}

impl From<io::Error> for VisszaHiba {
    fn from(hiba: io::Error) -> Self {
        let lemez_szoveg = Some(hiba.to_string());
        let lemez_kod = hiba.raw_os_error();
        Self {
            hiba: Hiba::from(hiba),
            lemez_szoveg,
            lemez_kod,
        }
    }
}

impl From<Hiba> for VisszaHiba {
    fn from(hiba: Hiba) -> Self {
        Self {
            hiba,
            lemez_szoveg: None,
            lemez_kod: None,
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
    hiba: io::Error,
    hatter: &Hatter,
    elotte: Option<&Kep>,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> VisszaHiba {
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
                "A kép elmentődött ({}), de a .picasa.ini nyilvántartása nem frissült ({hiba}), \
                 és a kép mentés előtti állapotát sem sikerült visszaállítani ({kep_hiba}). A kép \
                 a következő megnyitáskor kétszer szerkesztettnek látszhat; az érintetlen eredeti \
                 itt található: {} (a(z) .picasaoriginals mappában).",
                hatter.ut.display(),
                hatter.eredeti.display()
            ));
        }
    }
    if reszletek.is_empty() {
        return VisszaHiba::from(hiba);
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

/// A PicaRust állapot csak azzal a pillanatképpel használható, amely mellé készült. A PicasaPy
/// a saját undo/save körében ugyanazt a sorszámot újraírhatja, miközben a PicaRust oldalsó fájlja
/// megmarad; a frissebb pillanatkép ezért érvényteleníti a régi metaadatot.
fn pillanatkep_allapota(pillanatkep: &Path, bajtok: &[u8]) -> Option<allapot::Allapot> {
    let mentes_ideje = fs::metadata(allapot::allapotfajl(pillanatkep))
        .ok()?
        .modified()
        .ok()?;
    let pillanatkep_ideje = fs::metadata(pillanatkep).ok()?.modified().ok()?;
    if pillanatkep_ideje > mentes_ideje {
        return None;
    }
    allapot::betolt(pillanatkep).filter(|mentes| mentes.elozo == tartalom_alairas(bajtok))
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
    allapot::kiir(&pillanatkep, &elfelejtett, &|_| Ok(())).map(drop)
}

/// A Visszaállítás a mentések láncával együtt a forgatásukat is eldobja: a későbbi Mentés
/// visszavonása a PicasaPy szerint egyiket sem hozza vissza. A mappa ini-jének feliratát sem
/// őrzik tovább: a sort a Visszaállítás visszatette, a törlése utána végleges.
fn mentesek_forgatasanak_es_feliratanak_elfelejtese(
    ut: &Path,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> io::Result<()> {
    for (_, pillanatkep) in pillanatkepek(ut)? {
        if let Some(mentes) = allapot::betolt(&pillanatkep) {
            let elfelejtve = allapot::Allapot {
                fo_forgatas: [None, None],
                fo_felirat: [None, None],
                ..mentes
            };
            if let Err(hiba) = allapot::kiir(&pillanatkep, &elfelejtve, pont) {
                drop(fs::remove_file(allapot::allapotfajl(&pillanatkep)));
                return Err(hiba);
            }
        }
    }
    Ok(())
}

/// Ami egy mentésről az állapotfájlba kerül.
pub(super) struct MentesAdatai<'a> {
    pub(super) elotte: &'a [u8],
    pub(super) kiirt: &'a [u8],
    pub(super) feliratos: bool,
    pub(super) uj_masolat: bool,
}

/// A mentés előtti forgatást, feliratsorokat és a két kép ujjlenyomatát a pillanatkép mellé
/// menti. Ha az állapotfájl nem írható, a mentés hibával leáll, nehogy a korábbi felirat elvesszen (#928).
pub(super) fn mentes_meta_mentese(
    pillanatkep: &Path,
    foto_nev: &str,
    fo_dok: &IniDocument,
    eredeti_ini: &Path,
    adatai: &MentesAdatai,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> io::Result<Option<PathBuf>> {
    // a sorszám újra kiosztható: az ott maradt állapot egy másik mentésé
    drop(fs::remove_file(allapotfajl(pillanatkep)));
    let regi_dok = betolt_vagy_ures(eredeti_ini)?;
    let regi = |kulcs: &str| szakasz_ertek(&regi_dok, foto_nev, kulcs);
    let mentes = allapot::Allapot {
        fo_forgatas: FORGATAS.map(|kulcs| szakasz_ertek(fo_dok, foto_nev, kulcs)),
        eredeti_forgatas: FORGATAS.map(regi),
        mentett: tartalom_alairas(adatai.kiirt),
        masolat_meret: fs::metadata(eredeti_ini.with_file_name(foto_nev))?.len(),
        elfelejtve: false,
        elozo: tartalom_alairas(adatai.elotte),
        felirat_egett: adatai.feliratos,
        // friss másolatnál nincs előzmény
        elozo_felirat: FELIRAT.map(|kulcs| regi(kulcs).filter(|_| !adatai.uj_masolat)),
        fo_felirat: FELIRAT.map(|kulcs| szakasz_ertek(fo_dok, foto_nev, kulcs)),
    };
    match allapot::kiir(pillanatkep, &mentes, pont) {
        Ok(allapot) => Ok(Some(allapot)),
        Err(hiba)
            if adatai.feliratos
                || mentes.elozo_felirat.iter().any(Option::is_some)
                || mentes.fo_felirat.iter().any(Option::is_some) =>
        {
            Err(hiba)
        }
        Err(_) => {
            // Felirat nélküli képnél a kép mentése biztonságos állapotfájl nélkül is.
            drop(fs::remove_file(allapotfajl(pillanatkep)));
            Ok(None)
        }
    }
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
    let mut fo = IniNyom::olvas(mappa.join(".picasa.ini"), nev)?;
    let mut eredetik = IniNyom::olvas(masolat.with_file_name(".picasa.ini"), nev)?;
    let elotte = Kep::olvas(ut)?;
    let eredeti = fs::read(&masolat)?;
    // a feliratot a legutóbbi olyan mentés vitte el a mappa ini-jéből, amelyik még látta: a
    // későbbi mentés már nem, a PicasaPy-ben viszont a sor végig ott marad
    let elvitt_felirat = pillanatkepek(ut)?
        .iter()
        .rev()
        .find_map(|(_, pillanatkep)| {
            let bajtok = fs::read(pillanatkep).ok()?;
            let [szoveg, _] = pillanatkep_allapota(pillanatkep, &bajtok)?.fo_felirat;
            szoveg
        });
    let jogok = match &elotte {
        Some(kep) => kep.adatok.permissions(),
        None => fs::metadata(&masolat)?.permissions(),
    };
    // a PicasaPy új írást végez: a fájlidő a mostani
    kep_irasa(ut, &eredeti, Some(jogok), None, pont)?;
    let inik = (|| -> io::Result<()> {
        pont(Pont::Csere)?;
        fo.frissit(|dok| {
            let mut uj = torolve(dok, nev, &VISSZA_KULCSOK)?;
            // a mentés óta beírt felirat megmarad
            if let (Some(text), None) = (&elvitt_felirat, szakasz_ertek(dok, nev, "text")) {
                uj = uj.ertek_beallitva(nev, "text", text)?;
            }
            Ok(uj)
        })?;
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
        let hatter = Hatter {
            muvelet: "A visszaállítás",
            ut,
            eredeti: &masolat,
            inik: [&eredetik, &fo],
        };
        return Err(visszagorget(hiba, &hatter, elotte.as_ref(), pont));
    }
    if let Err(hiba) = mentesek_forgatasanak_es_feliratanak_elfelejtese(ut, pont) {
        crate::naplo(&format!("a mentések állapotfájlja nem frissült: {hiba}"));
    }
    // ha nem sikerül, a következő Visszaállítás legfeljebb fölöslegesen kérdez rá
    drop(ujjlenyomat_elfelejtese(ut));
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
    FORGATAS.iter().enumerate().any(|(i, kulcs)| {
        let vart = sajat.and_then(|mentes| {
            mentes.eredeti_forgatas[i]
                .as_deref()
                .filter(|_| !elso_mentes)
        });
        eredetik.ertek(kulcs).as_deref() != vart
    })
}

fn visszavonas_reszlettel(
    ut: &Path,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> Result<(), VisszaHiba> {
    let (mappa, nev) = mappa_es_nev(ut).ok_or(Hiba::Lemez(2))?;
    let Some((_, pillanatkep)) = pillanatkepek(ut)?.pop() else {
        return Err(ketertelmu(ut).unwrap_or(Hiba::NincsMentes).into());
    };
    let masolat = eredeti_ut(ut);
    let mut fo = IniNyom::olvas(mappa.join(".picasa.ini"), nev)?;
    let mut eredetik = IniNyom::olvas(eredeti_ini_ut(mappa, masolat.as_deref()), nev)?;
    let lanc = eredetik
        .ertek("filters")
        .filter(|lanc| !lanc.is_empty())
        .or_else(|| fo.ertek("redo").filter(|lanc| !lanc.is_empty()));
    let mentett_ido = eredetik.ertek("moddate");
    let elozo_bajtok = fs::read(&pillanatkep)?;
    // az állapot csak akkor ehhez a pillanatképhez tartozik, ha a mentés előtti kép egyezik
    let sajat = pillanatkep_allapota(&pillanatkep, &elozo_bajtok);
    // ha ez a mentés nem égetett feliratot, a sorok egy korábbié: a képen már rajta vannak
    let feliratok = FELIRAT.map(|kulcs| {
        let egett = sajat.as_ref().is_none_or(|mentes| mentes.felirat_egett);
        (kulcs, eredetik.ertek(kulcs).filter(|_| egett))
    });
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
    let jogok = match &elotte {
        Some(kep) => kep.adatok.permissions(),
        None => fs::metadata(&pillanatkep)?.permissions(),
    };
    // a PicasaPy az eredeti másolat idejét adja a képnek; a jogok előtt, hogy írásvédett
    // képnél is beálljon
    kep_irasa(ut, &elozo_bajtok, Some(jogok), masolat_ido, pont)?;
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
            Ok(uj)
        })?;
        pont(Pont::Ini)?;
        if eredeti_valtozik_visszavonaskor(&eredetik, sajat.as_ref(), elso_mentes) {
            eredetik.frissit(|dok| {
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
                } else {
                    uj = torolve(&uj, nev, &FORGATAS)?;
                }
                Ok(uj)
            })?;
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
