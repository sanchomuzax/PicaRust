//! A célmappa védelme (#991): a weboldal előbb egy átmeneti mappába készül a célmappán belül,
//! és csak akkor kerül a helyére, ha ezzel egyetlen idegen fájlt sem írna felül. Idegen az,
//! amit nem a PicaRust írt oda, vagy azóta megváltozott; ezt a célmappában lévő jegyzék
//! dönti el. A PicasaPy kérdés nélkül felülír, ez szándékos eltérés.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::webexport_kepek::WebExportHiba;

/// A PicaRust által a célmappába írt fájlok jegyzéke.
const JEGYZEK: &str = ".picarust-export";
const FEJLEC: &str = "picarust-webexport 1";

/// Egy fájl mérete és ujjlenyomata (64 bites FNV-1a).
type Jegy = (u64, u64);

/// Az átmeneti mappa; eldobáskor a tartalmával együtt törlődik.
pub(crate) struct Atmeneti(PathBuf);

impl Atmeneti {
    fn uj(cel: &Path) -> Result<Self, WebExportHiba> {
        Self::letrehoz(cel, &std::fs::DirBuilder::new())
    }

    /// A közös átmeneti mappában csak a felhasználó láthatja a közzétételre váró képeket.
    pub(crate) fn zart() -> Result<Self, WebExportHiba> {
        #[cfg(unix)]
        let epito = {
            use std::os::unix::fs::DirBuilderExt;
            let mut epito = std::fs::DirBuilder::new();
            epito.mode(0o700);
            epito
        };
        #[cfg(not(unix))]
        let epito = std::fs::DirBuilder::new();
        Self::letrehoz(&std::env::temp_dir(), &epito)
    }

    /// Meglévő mappát nem vesz át: a foglalt név hiba.
    fn letrehoz(szulo: &Path, epito: &std::fs::DirBuilder) -> Result<Self, WebExportHiba> {
        let ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let ut = szulo.join(format!(".picarust-keszul-{}-{ns}", std::process::id()));
        epito.create(&ut).map_err(lemezhiba)?;
        Ok(Self(ut))
    }

    pub(crate) fn ut(&self) -> &Path {
        &self.0
    }
}

impl Drop for Atmeneti {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn lemezhiba(hiba: std::io::Error) -> WebExportHiba {
    WebExportHiba::Hiba(hiba.to_string())
}

/// A `keszit` egy átmeneti mappába ír, az eredmény onnan kerül a `cel` mappába. A készítés
/// hibája, megszakítás vagy ütközés esetén a célmappa tartalma változatlan, és a most létrehozott
/// üres célmappa is eltűnik.
pub(crate) fn vedetten<T>(
    cel: &Path,
    keszit: impl FnOnce(&Path) -> Result<T, WebExportHiba>,
) -> Result<T, WebExportHiba> {
    let uj_cel = !cel.exists();
    std::fs::create_dir_all(cel).map_err(lemezhiba)?;
    let eredmeny = Atmeneti::uj(cel).and_then(|atmeneti| {
        let kesz = keszit(&atmeneti.0)?;
        athelyez(&atmeneti.0, cel)?;
        Ok(kesz)
    });
    if eredmeny.is_err() && uj_cel {
        // csak üres mappát töröl
        let _ = std::fs::remove_dir(cel);
    }
    eredmeny
}

/// A kész fájlok áthelyezése; előbb minden célt ellenőriz, és csak azután ír.
fn athelyez(forras: &Path, cel: &Path) -> Result<(), WebExportHiba> {
    let mut fajlok = Vec::new();
    fajlokat_gyujt(forras, Path::new(""), &mut fajlok)?;
    fajlok.sort();
    let mut jegyzek = jegyzek_olvas(cel)?;

    let mut allapotok = Vec::with_capacity(fajlok.len());
    let mut idegenek = Vec::new();
    for rel in &fajlok {
        let allapot = cel_allapota(forras, cel, rel, &jegyzek);
        if matches!(allapot, CelAllapot::IdegenKulonbozik) {
            idegenek.push(kulcs(rel));
        }
        allapotok.push(allapot);
    }
    if !idegenek.is_empty() {
        return Err(utkozes(&idegenek));
    }

    let mut eredmeny = Ok(());
    for (rel, allapot) in fajlok.iter().zip(allapotok) {
        if matches!(allapot, CelAllapot::IdegenAzonos) {
            // az azonos tartalmú idegen fájl érintetlen marad, és nem lesz az export része
            continue;
        }
        match egyet_athelyez(&forras.join(rel), &cel.join(rel)) {
            Ok(jegy) => {
                jegyzek.insert(kulcs(rel), jegy);
            }
            Err(hiba) => {
                eredmeny = Err(lemezhiba(hiba));
                break;
            }
        }
    }
    // félbemaradt áthelyezés után is saját marad, ami már a helyén van
    jegyzek_ir(cel, &jegyzek).and(eredmeny)
}

enum CelAllapot {
    Irhato,
    IdegenAzonos,
    IdegenKulonbozik,
}

fn egyet_athelyez(innen: &Path, ide: &Path) -> std::io::Result<Jegy> {
    if let Some(szulo) = ide.parent() {
        std::fs::create_dir_all(szulo)?;
    }
    let jegy = ujjlenyomat(innen)?;
    std::fs::rename(innen, ide).or_else(|_| std::fs::copy(innen, ide).map(|_| ()))?;
    Ok(jegy)
}

fn fajlokat_gyujt(gyoker: &Path, rel: &Path, ki: &mut Vec<PathBuf>) -> Result<(), WebExportHiba> {
    for bejegyzes in std::fs::read_dir(gyoker.join(rel)).map_err(lemezhiba)? {
        let bejegyzes = bejegyzes.map_err(lemezhiba)?;
        let ut = rel.join(bejegyzes.file_name());
        if bejegyzes.file_type().map_err(lemezhiba)?.is_dir() {
            fajlokat_gyujt(gyoker, &ut, ki)?;
        } else {
            ki.push(ut);
        }
    }
    Ok(())
}

/// A jegyzék kulcsa: a relatív út `/` elválasztóval, minden rendszeren egyformán.
fn kulcs(rel: &Path) -> String {
    rel.components()
        .map(|resz| resz.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn cel_allapota(
    forras: &Path,
    cel: &Path,
    rel: &Path,
    jegyzek: &BTreeMap<String, Jegy>,
) -> CelAllapot {
    // egy fájl áll ott, ahová mappa kellene
    let utban_all = rel
        .ancestors()
        .skip(1)
        .filter(|szulo| !szulo.as_os_str().is_empty())
        .map(|szulo| cel.join(szulo))
        .any(|ut| ut.symlink_metadata().is_ok() && !ut.is_dir());
    if utban_all {
        return CelAllapot::IdegenKulonbozik;
    }
    let ide = cel.join(rel);
    match ide.symlink_metadata() {
        Err(hiba) if hiba.kind() == ErrorKind::NotFound => CelAllapot::Irhato,
        Err(_) => CelAllapot::IdegenKulonbozik,
        Ok(adat) if !adat.is_file() => CelAllapot::IdegenKulonbozik,
        Ok(_) => {
            let Ok(regi) = ujjlenyomat(&ide) else {
                return CelAllapot::IdegenKulonbozik;
            };
            if jegyzek.get(&kulcs(rel)) == Some(&regi) {
                return CelAllapot::Irhato;
            }
            if fajlok_egyeznek(&forras.join(rel), &ide).unwrap_or(false) {
                CelAllapot::IdegenAzonos
            } else {
                CelAllapot::IdegenKulonbozik
            }
        }
    }
}

fn fajlok_egyeznek(elso: &Path, masodik: &Path) -> std::io::Result<bool> {
    let meta1 = std::fs::symlink_metadata(elso)?;
    let meta2 = std::fs::symlink_metadata(masodik)?;
    if meta1.len() != meta2.len() {
        return Ok(false);
    }
    let f1 = std::fs::File::open(elso)?;
    let f2 = std::fs::File::open(masodik)?;
    olvasok_egyeznek(f1, f2)
}

fn olvasok_egyeznek(mut f1: impl Read, mut f2: impl Read) -> std::io::Result<bool> {
    let mut p1 = vec![0_u8; 64 * 1024];
    let mut p2 = vec![0_u8; 64 * 1024];
    loop {
        let n1 = f1.read(&mut p1)?;
        if n1 == 0 {
            return Ok(f2.read(&mut p2[..1])? == 0);
        }
        let n2 = f2.read(&mut p2[..n1])?;
        if n2 == 0 || p1[..n2] != p2[..n2] {
            return Ok(false);
        }
        if n2 < n1 {
            let mut hatra = n2;
            while hatra < n1 {
                let d = f2.read(&mut p2[hatra..n1])?;
                if d == 0 || p1[hatra..hatra + d] != p2[hatra..hatra + d] {
                    return Ok(false);
                }
                hatra += d;
            }
        }
    }
}

/// Darabokban olvas: egy teljes film sem kerül egyben a memóriába.
fn ujjlenyomat(ut: &Path) -> std::io::Result<Jegy> {
    let mut fajl = std::fs::File::open(ut)?;
    let mut puffer = vec![0_u8; 64 * 1024];
    let (mut meret, mut lenyomat) = (0_u64, 0xcbf2_9ce4_8422_2325_u64);
    loop {
        let db = fajl.read(&mut puffer)?;
        if db == 0 {
            return Ok((meret, lenyomat));
        }
        meret = meret.saturating_add(u64::try_from(db).unwrap_or(u64::MAX));
        lenyomat = puffer.iter().take(db).fold(lenyomat, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    }
}

fn utkozes(nevek: &[String]) -> WebExportHiba {
    let mintak: Vec<&str> = nevek.iter().take(3).map(String::as_str).collect();
    WebExportHiba::Hiba(format!(
        "A célmappában {} olyan fájl van, amelyet az export felülírna, pedig nem a PicaRust \
         készítette ({}). Semmi nem íródott felül: válasszon üres vagy új mappát.",
        nevek.len(),
        mintak.join(", ")
    ))
}

/// A jegyzék tartalma; ha a nevén idegen vagy olvashatatlan fájl áll, az is ütközés.
fn jegyzek_olvas(cel: &Path) -> Result<BTreeMap<String, Jegy>, WebExportHiba> {
    let szoveg = match std::fs::read_to_string(cel.join(JEGYZEK)) {
        Ok(szoveg) => szoveg,
        Err(hiba) if hiba.kind() == ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(_) => return Err(utkozes(&[JEGYZEK.to_owned()])),
    };
    let mut sorok = szoveg.lines();
    if sorok.next() != Some(FEJLEC) {
        return Err(utkozes(&[JEGYZEK.to_owned()]));
    }
    Ok(sorok.filter_map(jegyzek_sora).collect())
}

fn jegyzek_sora(sor: &str) -> Option<(String, Jegy)> {
    let (meret, maradek) = sor.split_once(' ')?;
    let (lenyomat, nev) = maradek.split_once(' ')?;
    Some((
        nev.to_owned(),
        (meret.parse().ok()?, u64::from_str_radix(lenyomat, 16).ok()?),
    ))
}

fn jegyzek_ir(cel: &Path, jegyzek: &BTreeMap<String, Jegy>) -> Result<(), WebExportHiba> {
    let sorok: String = jegyzek
        .iter()
        .map(|(nev, (meret, lenyomat))| format!("{meret} {lenyomat:x} {nev}\n"))
        .collect();
    std::fs::write(cel.join(JEGYZEK), format!("{FEJLEC}\n{sorok}")).map_err(lemezhiba)
}

#[cfg(all(test, unix))]
mod tesztek {
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_kozzetetelre_varo_kepek_mappaja_masnak_nem_olvashato_991() -> Result<(), String> {
        let ut = {
            let mappa = super::Atmeneti::zart().map_err(|_| "nem jött létre".to_owned())?;
            let jogok = std::fs::metadata(mappa.ut())
                .map_err(|h| h.to_string())?
                .permissions();
            assert_eq!(jogok.mode() & 0o777, 0o700);
            mappa.ut().to_path_buf()
        };
        assert!(!ut.exists(), "az átmeneti mappa megmaradt");
        Ok(())
    }
}

#[cfg(test)]
mod rovid_olvasas_tesztek {
    use std::io::{self, Read};

    struct DaraboltOlvaso<'a> {
        adat: &'a [u8],
        poz: usize,
        max_darab: usize,
    }

    impl Read for DaraboltOlvaso<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.poz >= self.adat.len() || buf.is_empty() {
                return Ok(0);
            }
            let n = buf
                .len()
                .min(self.max_darab)
                .min(self.adat.len() - self.poz);
            buf[..n].copy_from_slice(&self.adat[self.poz..self.poz + n]);
            self.poz += n;
            Ok(n)
        }
    }

    #[test]
    fn azonos_tartalom_darabolt_olvasassal_is_egyezik_991() -> Result<(), String> {
        let minta: Vec<u8> = (0..1000).map(|i| (i % 251) as u8).collect();
        let egyezik = super::olvasok_egyeznek(
            DaraboltOlvaso {
                adat: &minta,
                poz: 0,
                max_darab: 13,
            },
            DaraboltOlvaso {
                adat: &minta,
                poz: 0,
                max_darab: 5,
            },
        )
        .map_err(|h| h.to_string())?;
        assert!(
            egyezik,
            "a rövid olvasás miatt az azonos tartalmat eltérőnek látta"
        );

        let mut mas = minta.clone();
        mas[999] ^= 1;
        let kulonbozik = super::olvasok_egyeznek(
            DaraboltOlvaso {
                adat: &minta,
                poz: 0,
                max_darab: 13,
            },
            DaraboltOlvaso {
                adat: &mas,
                poz: 0,
                max_darab: 5,
            },
        )
        .map_err(|h| h.to_string())?;
        assert!(!kulonbozik);
        Ok(())
    }
}
