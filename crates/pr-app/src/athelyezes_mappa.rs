//! Egy mappa áthelyezése a képekkel együtt (#937), a PicasaPy `fileops/move_folder.py` ellenőrzési
//! sorrendjével és hibaszövegeivel. A felület szálán egyik függvény sem hívható.
//!
//! A forrás csak átnevezéssel, vagy más fájlrendszerre bájtra egyeztetett teljes másolat után
//! tűnik el. A PicasaPy bármilyen átnevezési hiba után másol és töröl, ezért írásvédett forrás-
//! szülőnél minden kép elveszik nála: mi csak a másik fájlrendszer hibájára másolunk.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::fajl::{egyezest_koveteli, kizarolagos_masolat, mappa_lemezre};
use crate::munkasok::figyelt_gyokerek::feloldott_utvonal;
use crate::munkasok::Mappa;
use crate::naplo;
use vedett::Vedett;

#[path = "athelyezes_mappa_hiba.rs"]
mod oka;
#[path = "athelyezes_mappa_vedett.rs"]
pub(crate) mod vedett;

/// A lemezműveletek; a próbák hibásra cserélik.
pub(crate) struct MappaMuveletek<'a> {
    pub atnevez: &'a dyn Fn(&Path, &Path) -> io::Result<()>,
    /// Egy fájl másolata még nem létező célba.
    pub masol: &'a dyn Fn(&Path, &Path) -> io::Result<()>,
    pub torol_fa: &'a dyn Fn(&Path) -> io::Result<()>,
    /// Várakozás két átnevezési kísérlet között; a próbák rögzítik, nem várnak.
    pub varakozas: &'a dyn Fn(Duration),
    /// A Windows-ág zárolási kódjai és üteme érvényes-e; a próbák Linuxon is mérik.
    pub windows_ag: bool,
}

fn atnevez(forras: &Path, cel: &Path) -> io::Result<()> {
    fs::rename(forras, cel)
}

fn varakozas(ido: Duration) {
    std::thread::sleep(ido);
}

/// Zárolás-e a hiba, amelynél az átnevezés újrapróbálható. Windowson a hozzáférés megtagadása (5)
/// nyitott képfájl esetén, a megosztási és a zárolási hiba (32 és 33) a PicasaPy szerint átmeneti.
/// Linuxon csak a foglaltság kódjai azok: az írásvédett mappa hibája (13 és 30) nem zárolás, ott
/// az első kísérlet hibája azonnal megjelenik. Kód nélküli hibát a fajtája szerint nézzük.
fn zarolas(windows_ag: bool, hiba: &io::Error) -> bool {
    match hiba.raw_os_error() {
        Some(kod) if windows_ag => matches!(kod, 5 | 32 | 33),
        Some(kod) => matches!(kod, 11 | 16 | 26),
        None => matches!(
            hiba.kind(),
            io::ErrorKind::PermissionDenied | io::ErrorKind::WouldBlock
        ),
    }
}

/// A Windows nem nevezi át a mappát, amíg bármelyik fájlja nyitva van. A PicasaPy szerint fél
/// másodpercenként, legfeljebb öt másodpercig próbáljuk újra (az első kísérlet és tíz újrapróba);
/// máshol a rövid foglaltságot várjuk ki. A forrás eltűnésekor nincs újrapróba, ismeretlen kódnál
/// pedig az eredeti zárolás marad a megállás oka, nem az ismeretlen hiba.
fn turelmes_atnevezes(forras: &Path, cel: &Path, muveletek: &MappaMuveletek) -> io::Result<()> {
    let (varas, ujraprobak) = if muveletek.windows_ag {
        (Duration::from_millis(500), 10)
    } else {
        (Duration::from_millis(100), 9)
    };
    let mut eredeti: Option<io::Error> = None;
    let mut utolso: Option<io::Error> = None;
    let mut kiserlet = 0;
    loop {
        match (muveletek.atnevez)(forras, cel) {
            Ok(()) => return Ok(()),
            Err(hiba) => {
                if eredeti.is_none() {
                    if !zarolas(muveletek.windows_ag, &hiba) || !forras.exists() {
                        return Err(hiba);
                    }
                    eredeti = Some(hiba);
                } else if zarolas(muveletek.windows_ag, &hiba) {
                    utolso = Some(hiba);
                } else {
                    // ismeretlen kód: az eredeti zárolás az ok, azt adjuk vissza
                    return Err(eredeti.take().unwrap_or(hiba));
                }
                if kiserlet == ujraprobak {
                    return Err(utolso.or(eredeti).unwrap_or(hiba));
                }
                kiserlet += 1;
                (muveletek.varakozas)(varas);
            }
        }
    }
}

/// Az írásvédett almappa tartalma csak írhatóvá tett mappából törölhető; ide csak a másolat
/// bájtos egyeztetése után jutunk.
fn torol_fa(ut: &Path) -> io::Result<()> {
    fs::remove_dir_all(ut).or_else(|_| {
        irhatova_tesz(ut);
        fs::remove_dir_all(ut)
    })
}

#[cfg(unix)]
fn irhatova_tesz(mappa: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let Ok(adat) = fs::symlink_metadata(mappa) else {
        return;
    };
    if !adat.is_dir() {
        return;
    }
    let jogok = fs::Permissions::from_mode(adat.permissions().mode() | 0o700);
    let _ = fs::set_permissions(mappa, jogok);
    for elem in fs::read_dir(mappa).into_iter().flatten().flatten() {
        irhatova_tesz(&elem.path());
    }
}

#[cfg(not(unix))]
fn irhatova_tesz(_mappa: &Path) {}

impl MappaMuveletek<'static> {
    pub(crate) fn valodi() -> Self {
        Self {
            atnevez: &atnevez,
            masol: &kizarolagos_masolat,
            torol_fa: &torol_fa,
            varakozas: &varakozas,
            windows_ag: cfg!(windows),
        }
    }
}

/// Az útvonal az áthelyezés után; `None`, ha nem a `regi` mappa vagy annak része.
pub(crate) fn atirt_ut(ut: &Path, regi: &Path, uj: &Path) -> Option<PathBuf> {
    let relativ = ut.strip_prefix(regi).ok()?;
    // üres maradéknál a `join` elválasztót fűzne a végére
    Some(if relativ.as_os_str().is_empty() {
        uj.to_path_buf()
    } else {
        uj.join(relativ)
    })
}

/// A mappafigyelő a következő lépése előtt a saját emlékében is átvezeti az áthelyezést, így nem
/// látja törlésnek és új mappának (#937).
pub(crate) fn figyelo_atirasa(
    athelyezesek: &mut Vec<(PathBuf, PathBuf)>,
    gyoker: &mut PathBuf,
    elozo: &mut [Mappa],
    ismert: &mut HashSet<PathBuf>,
) {
    for (regi, uj) in athelyezesek.drain(..) {
        if let Some(cel) = atirt_ut(gyoker, &regi, &uj) {
            *gyoker = cel;
        }
        for mappa in elozo.iter_mut() {
            if let Some(cel) = atirt_ut(&mappa.ut, &regi, &uj) {
                mappa.ut = cel;
            }
            for foto in &mut mappa.fotok {
                if let Some(cel) = atirt_ut(&foto.ut, &regi, &uj) {
                    foto.ut = cel;
                }
            }
        }
        *ismert = std::mem::take(ismert)
            .into_iter()
            .map(|ut| atirt_ut(&ut, &regi, &uj).unwrap_or(ut))
            .collect();
    }
    // az összehasonlítás útvonal szerint rendezett listát vár
    elozo.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
}

/// A sikeres áthelyezés.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Athelyezett {
    pub uj: PathBuf,
    /// A régi hely mellett maradt, törölni nem sikerült rejtett mappa (a tartalom az `uj`-ban
    /// teljes).
    pub maradek: Option<PathBuf>,
}

/// A mappa a `cel_szulo` alá, a PicasaPy sorrendjében ellenőrizve.
pub(crate) fn mappat_athelyez(
    forras: &Path,
    cel_szulo: &Path,
    vedettek: &Vedett,
    muveletek: &MappaMuveletek,
) -> Result<Athelyezett, String> {
    if !forras.is_dir() {
        return Err(format!("A mappa nem található: {}", forras.display()));
    }
    let feloldott_forras = feloldott_utvonal(forras);
    if vedettek.vedett(forras) || vedettek.vedett(&feloldott_forras) {
        return Err("Rendszermappa nem helyezhető át.".into());
    }
    if !cel_szulo.is_dir() {
        return Err(format!("A célmappa nem található: {}", cel_szulo.display()));
    }
    let feloldott_cel = feloldott_utvonal(cel_szulo);
    if feloldott_forras.parent() == Some(feloldott_cel.as_path()) {
        return Err("A mappa már ebben a célmappában van.".into());
    }
    if feloldott_cel.starts_with(&feloldott_forras) {
        return Err("A mappa nem helyezhető át önmagába.".into());
    }
    if rejtett(cel_szulo) {
        return Err("Rejtett mappába nem lehet áthelyezni.".into());
    }
    let Some(nev) = forras.file_name() else {
        return Err("Rendszermappa nem helyezhető át.".into());
    };
    let cel = cel_szulo.join(nev);
    if cel.symlink_metadata().is_ok() {
        return Err("Ilyen nevű mappa már létezik a célmappában.".into());
    }
    match turelmes_atnevezes(forras, &cel, muveletek) {
        Ok(()) => Ok(Athelyezett {
            uj: cel,
            maradek: None,
        }),
        Err(hiba) if hiba.kind() == io::ErrorKind::CrossesDevices => {
            masolassal(forras, cel, muveletek)
        }
        Err(hiba) => {
            // a PicasaPy a cél írhatatlanságát az ott készülő másolat útjával jelzi, a forrásét a
            // forrás útjával; az üres próbamappa rögtön eltűnik
            let masolat = ideiglenes_nev(&cel, "athelyezes");
            let cel_irhato = fs::create_dir(&masolat).is_ok();
            if cel_irhato {
                let _ = fs::remove_dir(&masolat);
            }
            let ut = if cel_irhato { forras } else { &masolat };
            Err(sikertelen(&hiba, ut))
        }
    }
}

/// A mappa átnevezése a szülőjén belül (#968, PicasaPy `rename_folder`). A csak kis- és
/// nagybetűben eltérő nevet két lépésben, egy köztes néven át adja, mert a Windows a kettőt
/// ugyanannak látja; a második lépés hibájánál a régi név áll vissza.
pub(crate) fn mappat_atnevez(
    forras: &Path,
    cel: &Path,
    muveletek: &MappaMuveletek,
) -> Result<(), String> {
    let sikertelen = |hiba: &io::Error| format!("A mappa átnevezése nem sikerült: {hiba}");
    let kisbetus = |ut: &Path| {
        ut.file_name()
            .map(|nev| nev.to_string_lossy().to_lowercase())
    };
    if kisbetus(forras) != kisbetus(cel) {
        return turelmes_atnevezes(forras, cel, muveletek).map_err(|hiba| sikertelen(&hiba));
    }
    let koztes = ideiglenes_nev(forras, "atnevezes");
    turelmes_atnevezes(forras, &koztes, muveletek).map_err(|hiba| sikertelen(&hiba))?;
    let masodik = match cel.symlink_metadata() {
        Ok(_) => Err("Ilyen nevű mappa már létezik.".to_owned()),
        Err(_) => turelmes_atnevezes(&koztes, cel, muveletek).map_err(|hiba| sikertelen(&hiba)),
    };
    let Err(uzenet) = masodik else {
        return Ok(());
    };
    match turelmes_atnevezes(&koztes, forras, muveletek) {
        Ok(()) => Err(uzenet),
        Err(hiba) => Err(format!(
            "A mappa átnevezése nem sikerült, és az eredeti név visszaállítása is hibázott: \
             {hiba}. Részlet: {uzenet}"
        )),
    }
}

/// A Windows rejtett mappája; máshol nincs ilyen attribútum.
#[cfg(windows)]
fn rejtett(mappa: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    fs::metadata(mappa).is_ok_and(|adat| adat.file_attributes() & 0x2 != 0)
}

#[cfg(not(windows))]
fn rejtett(_mappa: &Path) -> bool {
    false
}

/// A PicasaPy szövege; az ok a Python `OSError` alakjában (`[Errno N] ok: 'útvonal'`).
fn sikertelen(hiba: &io::Error, ut: &Path) -> String {
    let ok = oka::ok_magyarul(hiba);
    let jel = if cfg!(windows) { "WinError" } else { "Errno" };
    let kod = hiba
        .raw_os_error()
        .map(|kod| format!("[{jel} {kod}] "))
        .unwrap_or_default();
    format!(
        "A mappa áthelyezése egy hiba miatt nem sikerült: {kod}{ok}: '{}'. A mappa a régi \
         helyén maradt, a célban nem keletkezett semmi.",
        ut.display()
    )
}

/// A `.{név}.{jel}` rejtett név a `ut` mellett; foglalt névnél sorszámozva, mert a korábbi
/// maradék lehet az egyetlen példány.
fn ideiglenes_nev(ut: &Path, jel: &str) -> PathBuf {
    let nev = ut
        .file_name()
        .map(|nev| nev.to_string_lossy().into_owned())
        .unwrap_or_default();
    let alap = ut.with_file_name(format!(".{nev}.{jel}"));
    if alap.symlink_metadata().is_err() {
        return alap;
    }
    (2..)
        .map(|sorszam| ut.with_file_name(format!(".{nev}.{jel}.{sorszam}")))
        .find(|jelolt| jelolt.symlink_metadata().is_err())
        .unwrap_or(alap)
}

/// Más fájlrendszerre: másolat ideiglenes névre, bájtos egyeztetés, végleges név, és csak ezután
/// kerül félre, majd törlődik a forrás. A tartalom így minden pillanatban látható néven is
/// megvan: áramszünet vagy kilőtt program után legfeljebb két példány marad. A törlés előtti
/// bukásnál a forrás a helyén marad, a saját másolat eltűnik.
fn masolassal(
    forras: &Path,
    cel: PathBuf,
    muveletek: &MappaMuveletek,
) -> Result<Athelyezett, String> {
    let atmeneti = ideiglenes_nev(&cel, "athelyezes");
    fs::create_dir(&atmeneti).map_err(|hiba| sikertelen(&hiba, &atmeneti))?;
    let elvetes = |masolat: &Path, hiba: io::Error, ut: &Path| {
        let _ = fs::remove_dir_all(masolat);
        sikertelen(&hiba, ut)
    };
    let indulo = lenyomat(forras).map_err(|hiba| elvetes(&atmeneti, hiba, forras))?;
    fat_masol(forras, &atmeneti, muveletek)
        .and_then(|()| fat_egyeztet(forras, &atmeneti))
        .map_err(|hiba| elvetes(&atmeneti, hiba, &atmeneti))?;
    turelmes_atnevezes(&atmeneti, &cel, muveletek)
        .map_err(|hiba| elvetes(&atmeneti, hiba, &cel))?;
    if let Some(szulo) = cel.parent() {
        mappa_lemezre(szulo);
    }
    // a félretett forrásba a régi úton át már senki nem ír: ami eddig változott, az itt kiderül
    let felretett = ideiglenes_nev(forras, "athelyezes-torles");
    turelmes_atnevezes(forras, &felretett, muveletek)
        .map_err(|hiba| elvetes(&cel, hiba, forras))?;
    if let Err(hiba) = valtozatlan(&felretett, &indulo) {
        if turelmes_atnevezes(&felretett, forras, muveletek).is_err() {
            return Err(format!(
                "A mappa áthelyezése egy hiba miatt nem sikerült ({hiba}). A tartalom itt van: {}",
                felretett.display()
            ));
        }
        return Err(elvetes(&cel, hiba, forras));
    }
    mappak_jellemzoi(&felretett, &cel);
    let maradek = (muveletek.torol_fa)(&felretett)
        .is_err()
        .then_some(felretett);
    Ok(Athelyezett { uj: cel, maradek })
}

/// Egy fa elemei: relatív út, méret és módosítási idő (mappánál csak az út).
type Lenyomat = Vec<(PathBuf, Option<(u64, SystemTime)>)>;

fn lenyomat(gyoker: &Path) -> io::Result<Lenyomat> {
    let mut elemek = Vec::new();
    let mut sor = vec![PathBuf::new()];
    while let Some(mappa) = sor.pop() {
        for elem in fs::read_dir(gyoker.join(&mappa))? {
            let elem = elem?;
            let relativ = mappa.join(elem.file_name());
            let adat = fs::symlink_metadata(elem.path())?;
            if adat.is_dir() {
                sor.push(relativ.clone());
                elemek.push((relativ, None));
            } else {
                elemek.push((relativ, Some((adat.len(), adat.modified()?))));
            }
        }
    }
    elemek.sort();
    Ok(elemek)
}

/// Hiba, ha a félretett forrás a másolás kezdete óta megváltozott.
fn valtozatlan(felretett: &Path, indulo: &Lenyomat) -> io::Result<()> {
    if lenyomat(felretett)? == *indulo {
        Ok(())
    } else {
        Err(io::Error::other("a mappa a másolás közben megváltozott"))
    }
}

/// A mappák módosítási ideje és jogai a másolatra. Csak a kész másolaton: az írásvédetté tett
/// almappát hiba után nem lehetne eltakarítani. A képek már megvannak, itt a hiba nem állít meg.
fn mappak_jellemzoi(forras: &Path, cel: &Path) {
    for elem in fs::read_dir(forras).into_iter().flatten().flatten() {
        if elem.file_type().is_ok_and(|tipus| tipus.is_dir()) {
            mappak_jellemzoi(&elem.path(), &cel.join(elem.file_name()));
        }
    }
    let Ok(adat) = fs::metadata(forras) else {
        return;
    };
    if let Err(hiba) = adat.modified().and_then(|ido| mappa_idejet_allit(cel, ido)) {
        naplo(&format!(
            "a mappa ideje nem vihető át ({}): {hiba}",
            cel.display()
        ));
    }
    let _ = fs::set_permissions(cel, adat.permissions());
}

/// Windowson mappát csak a biztonsági mentés jelzőjével lehet megnyitni.
#[cfg(windows)]
fn mappa_idejet_allit(mappa: &Path, ido: SystemTime) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    fs::OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(mappa)?
        .set_times(fs::FileTimes::new().set_modified(ido))
}

#[cfg(not(windows))]
fn mappa_idejet_allit(mappa: &Path, ido: SystemTime) -> io::Result<()> {
    fs::File::open(mappa)?.set_times(fs::FileTimes::new().set_modified(ido))
}

/// A könyvtárfa másolata a már létező, üres `cel` mappába; a jelképes linkek linkek maradnak.
fn fat_masol(forras: &Path, cel: &Path, muveletek: &MappaMuveletek) -> io::Result<()> {
    for elem in fs::read_dir(forras)? {
        let elem = elem?;
        let (honnan, hova) = (elem.path(), cel.join(elem.file_name()));
        let tipus = elem.file_type()?;
        if tipus.is_symlink() {
            linket_masol(&honnan, &hova)?;
        } else if tipus.is_dir() {
            fs::create_dir(&hova)?;
            fat_masol(&honnan, &hova, muveletek)?;
        } else if tipus.is_file() {
            (muveletek.masol)(&honnan, &hova)?;
        } else {
            return Err(io::Error::other("különleges fájl nem másolható"));
        }
    }
    mappa_lemezre(cel);
    Ok(())
}

#[cfg(unix)]
fn linket_masol(honnan: &Path, hova: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(honnan)?, hova)
}

#[cfg(windows)]
fn linket_masol(honnan: &Path, hova: &Path) -> io::Result<()> {
    let celpont = fs::read_link(honnan)?;
    if fs::metadata(honnan).is_ok_and(|adat| adat.is_dir()) {
        std::os::windows::fs::symlink_dir(celpont, hova)
    } else {
        std::os::windows::fs::symlink_file(celpont, hova)
    }
}

/// Hiba, ha a két fa nem ugyanazokból az elemekből és ugyanabból a tartalomból áll.
fn fat_egyeztet(forras: &Path, masolat: &Path) -> io::Result<()> {
    let elter = || io::Error::other("a másolat nem egyezik a forrással");
    let elemek = |mappa: &Path| -> io::Result<Vec<_>> {
        let mut elemek = fs::read_dir(mappa)?
            .map(|elem| elem.map(|elem| elem.file_name()))
            .collect::<io::Result<Vec<_>>>()?;
        elemek.sort();
        Ok(elemek)
    };
    let nevek = elemek(forras)?;
    if nevek != elemek(masolat)? {
        return Err(elter());
    }
    for nev in nevek {
        let (egyik, masik) = (forras.join(&nev), masolat.join(&nev));
        let tipus = fs::symlink_metadata(&egyik)?.file_type();
        if tipus != fs::symlink_metadata(&masik)?.file_type() {
            return Err(elter());
        }
        if tipus.is_symlink() {
            if fs::read_link(&egyik)? != fs::read_link(&masik)? {
                return Err(elter());
            }
        } else if tipus.is_dir() {
            fat_egyeztet(&egyik, &masik)?;
        } else {
            egyezest_koveteli(&egyik, &masik)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "athelyezes_mappa_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "athelyezes_mappa_zarolas_tesztek.rs"]
mod zarolas_tesztek;
