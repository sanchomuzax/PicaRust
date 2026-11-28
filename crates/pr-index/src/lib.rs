//! A PicaRust saját SQLite indexe.
//!
//! Az SQLite sémát kizárólag ez a csomag hozza létre és módosítja; a többi csomag csak a nyilvános
//! lekérdezéseit hívja. Az index bármikor újraépíthető a képtárból, a képtárba nem ír.
//! Az útvonalak tárolása és összehasonlítása bájtra pontos; a hívónak ugyanazt az alakot kell
//! átadnia, amelyet a bejárás adott.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pr_scan::Mappa;
use rusqlite::{params, Connection, Transaction, TransactionBehavior};

mod felretetes;
mod schema;

use felretetes::{felretett_regiek_torol, felretett_regiek_torol_szukseg_eseten, regi_felretesz};
use schema::{schema_allapot, schema_letrehoz, sqlite_szerint_serult, SchemaAllapot, SHEMA_VERZIO};

/// Egy indexelt mappa összefoglaló sora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappaSor {
    pub ut: PathBuf,
    pub nev: String,
    pub kep_db: u64,
}

/// Egy indexelt kép adatai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KepSor {
    pub ut: PathBuf,
    pub mappa: PathBuf,
    pub meret: u64,
    pub mtime_ns: u128,
}

/// A legutóbbi teljes frissítés eredménye.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Osszesites {
    pub mappak: u64,
    pub kepek: u64,
    pub uj: u64,
    pub modosult: u64,
    pub torolt: u64,
}

/// Az index megnyitásának és lekérdezésének hibái.
#[derive(Debug)]
#[non_exhaustive]
pub enum Hiba {
    Megnyitas(String),
    Schema(String),
    Lekerdezes(String),
    Serult(String),
}

impl fmt::Display for Hiba {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Megnyitas(reszlet) => write!(formatter, "Az index nem nyitható meg: {reszlet}"),
            Self::Schema(reszlet) => write!(formatter, "Az index sémája hibás: {reszlet}"),
            Self::Lekerdezes(reszlet) => {
                write!(formatter, "Az index lekérdezése sikertelen: {reszlet}")
            }
            Self::Serult(reszlet) => write!(formatter, "Az index adatbázisa sérült: {reszlet}"),
        }
    }
}

impl Error for Hiba {}

/// Az index nyitott adatbázisát birtokló objektum.
pub struct Index {
    kapcsolat: Connection,
    fajl: PathBuf,
    application_id: i64,
    figyelmeztetesek: Vec<String>,
}

#[derive(Clone)]
struct KepAdat {
    mappa: PathBuf,
    nev_keres: String,
    meret: u64,
    mtime_ns: u128,
}

impl Index {
    /// Megnyitja vagy létrehozza az adatbázist. Sérült vagy korábbi ismeretlen sémájú fájlt
    /// félretesz. A későbbi sémaverziót nem módosítja.
    pub fn megnyit(fajl: &Path) -> Result<Self, Hiba> {
        if let Some(szulo) = fajl.parent().filter(|ut| !ut.as_os_str().is_empty()) {
            std::fs::create_dir_all(szulo).map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
        }

        let (kapcsolat, allapot) = kapcsolat_ellenorzes(fajl)?;
        let mut figyelmeztetesek = Vec::new();
        let kapcsolat = match allapot {
            SchemaAllapot::Ervenyes => {
                let (kapcsolat, takaritasi_figyelmeztetesek) = takaritas_kapcsolat_elengedese_utan(
                    kapcsolat,
                    || felretett_regiek_torol_szukseg_eseten(fajl),
                    || {
                        let (kapcsolat, allapot) = kapcsolat_ellenorzes(fajl)?;
                        match allapot {
                            SchemaAllapot::Ervenyes => Ok((
                                kapcsolat.ok_or_else(|| {
                                    Hiba::Megnyitas("az index nem nyitható meg".to_string())
                                })?,
                                Vec::new(),
                            )),
                            SchemaAllapot::Jovobeli(verzio) => Err(ujabb_schema_hiba(verzio)),
                            SchemaAllapot::Ures
                            | SchemaAllapot::Ismeretlen
                            | SchemaAllapot::AdatbazisSerult => {
                                drop(kapcsolat);
                                helyreallit(fajl, None)
                            }
                        }
                    },
                )?;
                figyelmeztetesek.extend(takaritasi_figyelmeztetesek);
                kapcsolat
            }
            SchemaAllapot::Jovobeli(verzio) => return Err(ujabb_schema_hiba(verzio)),
            SchemaAllapot::Ures | SchemaAllapot::Ismeretlen | SchemaAllapot::AdatbazisSerult => {
                drop(kapcsolat);
                let (kapcsolat, helyreallitasi_figyelmeztetesek) = helyreallit(fajl, None)?;
                figyelmeztetesek.extend(helyreallitasi_figyelmeztetesek);
                kapcsolat
            }
        };
        index_letrehozasa(kapcsolat, fajl, figyelmeztetesek)
    }

    /// Félreteszi ezt az indexet, és üres indexet nyit újraépítéshez a képtárból. Ha másik
    /// példány már helyreállította, azt az új indexet nyitja meg.
    pub fn ujraepit(self) -> Result<Self, Hiba> {
        let fajl = self.fajl.clone();
        let application_id = self.application_id;
        drop(self);
        let (kapcsolat, figyelmeztetesek) = helyreallit(&fajl, Some(application_id))?;
        index_letrehozasa(kapcsolat, &fajl, figyelmeztetesek)
    }

    /// A megnyitás vagy újraépítés közben kihagyott takarítási hibákat adja vissza.
    pub fn figyelmeztetesek(&self) -> &[String] {
        &self.figyelmeztetesek
    }

    /// A kapott bejárást egy tranzakcióban az index teljes tartalmává teszi. Azonos képútvonal
    /// többszöri előfordulásakor az utolsó érvényes bejegyzés marad az indexben.
    pub fn frissit(&mut self, mappak: &[Mappa]) -> Result<Osszesites, Hiba> {
        let mut cel_mappak = BTreeMap::<Vec<u8>, String>::new();
        let mut cel_kepek = BTreeMap::<Vec<u8>, KepAdat>::new();
        for mappa in mappak {
            cel_mappak.insert(ut_bajtok(&mappa.ut), mappa.nev.clone());
            for foto in &mappa.fotok {
                cel_kepek.insert(
                    ut_bajtok(&foto.ut),
                    KepAdat {
                        mappa: mappa.ut.clone(),
                        nev_keres: ekezet_nelkul(
                            foto.ut
                                .file_name()
                                .unwrap_or(foto.ut.as_os_str())
                                .to_string_lossy()
                                .as_ref(),
                        ),
                        meret: foto.meret,
                        mtime_ns: foto.mtime_ns,
                    },
                );
            }
        }

        let tx = self
            .kapcsolat
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(lekerdezesi_hiba)?;
        let regi_kepek = regi_kepek(&tx)?;
        let mut uj = 0_u64;
        let mut modosult = 0_u64;
        for (kulcs, adat) in &cel_kepek {
            match regi_kepek.get(kulcs) {
                None => uj += 1,
                Some(regi)
                    if regi.mappa != ut_bajtok(&adat.mappa)
                        || regi.meret != adat.meret.to_string()
                        || regi.mtime_ns != adat.mtime_ns.to_string() =>
                {
                    modosult += 1;
                }
                Some(_) => {}
            }
        }
        let torolt = regi_kepek
            .keys()
            .filter(|kulcs| !cel_kepek.contains_key(*kulcs))
            .count() as u64;

        tx.execute("DELETE FROM mappak", [])
            .map_err(lekerdezesi_hiba)?;
        mappak_beszur(&tx, &cel_mappak)?;
        kepek_beszur(&tx, &cel_kepek)?;
        tx.commit().map_err(lekerdezesi_hiba)?;

        Ok(Osszesites {
            mappak: cel_mappak.len() as u64,
            kepek: cel_kepek.len() as u64,
            uj,
            modosult,
            torolt,
        })
    }

    /// Az indexelt mappákat útvonal szerint rendezve adja vissza.
    pub fn mappak(&self) -> Result<Vec<MappaSor>, Hiba> {
        let mut statement = self
            .kapcsolat
            .prepare(
                "SELECT m.ut, m.nev, COUNT(k.ut) \
                 FROM mappak AS m LEFT JOIN kepek AS k ON k.mappa = m.ut \
                 GROUP BY m.ut, m.nev",
            )
            .map_err(lekerdezesi_hiba)?;
        let sorok = statement
            .query_map([], |sor| {
                Ok((
                    sor.get::<_, Vec<u8>>(0)?,
                    sor.get::<_, String>(1)?,
                    sor.get::<_, i64>(2)?,
                ))
            })
            .map_err(lekerdezesi_hiba)?;
        let mut mappak = Vec::new();
        for sor in sorok {
            let (ut, nev, kep_db) = sor.map_err(lekerdezesi_hiba)?;
            let kep_db = u64::try_from(kep_db).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
            mappak.push(MappaSor {
                ut: ut_betoltes(&ut)?,
                nev,
                kep_db,
            });
        }
        mappak.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
        Ok(mappak)
    }

    /// Egy mappa képeit útvonal szerint rendezve adja vissza.
    pub fn kepek(&self, mappa: &Path) -> Result<Vec<KepSor>, Hiba> {
        let bajtok = ut_bajtok(mappa);
        let mut kepek = kep_lista(
            &self.kapcsolat,
            "SELECT ut, mappa, meret, mtime_ns FROM kepek WHERE mappa = ?1",
            params![bajtok],
        )?;
        kepek.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
        Ok(kepek)
    }

    /// Fájlnévben keres, kis- és nagybetűre, valamint ékezetre érzéketlenül.
    pub fn keres(&self, szo: &str) -> Result<Vec<KepSor>, Hiba> {
        let szo = szo.trim();
        if szo.is_empty() {
            return Ok(Vec::new());
        }
        kep_lista(
            &self.kapcsolat,
            "SELECT ut, mappa, meret, mtime_ns FROM kepek \
             WHERE instr(nev_keres, ?1) > 0",
            params![ekezet_nelkul(szo)],
        )
    }
}

fn lekerdezesi_hiba(hiba: rusqlite::Error) -> Hiba {
    let reszlet = hiba.to_string();
    if sqlite_szerint_serult(&hiba) {
        Hiba::Serult(reszlet)
    } else {
        Hiba::Lekerdezes(reszlet)
    }
}

fn kapcsolat_ellenorzes(fajl: &Path) -> Result<(Option<Connection>, SchemaAllapot), Hiba> {
    if !sqlite_fejlece_ervenyes(fajl)? {
        return Ok((None, SchemaAllapot::AdatbazisSerult));
    }
    let kapcsolat = match Connection::open(fajl) {
        Ok(kapcsolat) => kapcsolat,
        Err(hiba) if sqlite_szerint_serult(&hiba) => {
            return Ok((None, SchemaAllapot::AdatbazisSerult));
        }
        Err(hiba) => return Err(Hiba::Megnyitas(hiba.to_string())),
    };
    kapcsolat
        .busy_timeout(Duration::from_secs(3))
        .map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    let allapot = match schema_allapot(&kapcsolat) {
        Ok(allapot) => allapot,
        Err(hiba) if sqlite_szerint_serult(&hiba) => SchemaAllapot::AdatbazisSerult,
        Err(hiba) => return Err(Hiba::Megnyitas(hiba.to_string())),
    };
    Ok((Some(kapcsolat), allapot))
}

fn sqlite_fejlece_ervenyes(fajl: &Path) -> Result<bool, Hiba> {
    let meta = match std::fs::metadata(fajl) {
        Ok(meta) => meta,
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => return Ok(true),
        Err(hiba) => return Err(Hiba::Megnyitas(hiba.to_string())),
    };
    if meta.len() == 0 {
        return Ok(true);
    }
    let mut fajl = std::fs::File::open(fajl).map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    let mut fejlec = [0_u8; 16];
    match fajl.read_exact(&mut fejlec) {
        Ok(()) => Ok(&fejlec == b"SQLite format 3\0"),
        Err(hiba) if hiba.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(hiba) => Err(Hiba::Megnyitas(hiba.to_string())),
    }
}

fn helyreallit(
    fajl: &Path,
    ujraepites_azonosito: Option<i64>,
) -> Result<(Connection, Vec<String>), Hiba> {
    felretetes::zaras_alatt(fajl, || {
        let (kapcsolat, allapot) = kapcsolat_ellenorzes(fajl)?;
        if let SchemaAllapot::Jovobeli(verzio) = allapot {
            return Err(ujabb_schema_hiba(verzio));
        }
        match allapot {
            SchemaAllapot::Ervenyes if ujraepites_azonosito.is_some() => {
                let kapcsolat = kapcsolat
                    .ok_or_else(|| Hiba::Megnyitas("az index nem nyitható meg".to_string()))?;
                let application_id = alkalmazas_azonosito(&kapcsolat)?;
                if ujraepites_azonosito == Some(application_id) {
                    drop(kapcsolat);
                    regi_felretesz(fajl)?;
                    uj_indexet_letrehoz(fajl)
                } else {
                    Ok((kapcsolat, Vec::new()))
                }
            }
            SchemaAllapot::Ervenyes => kapcsolat
                .map(|kapcsolat| (kapcsolat, Vec::new()))
                .ok_or_else(|| Hiba::Megnyitas("az index nem nyitható meg".to_string())),
            SchemaAllapot::Jovobeli(verzio) => Err(ujabb_schema_hiba(verzio)),
            SchemaAllapot::Ures => {
                drop(kapcsolat);
                if ujraepites_azonosito.is_some() {
                    regi_felretesz(fajl)?;
                    uj_indexet_letrehoz(fajl)
                } else {
                    let mut kapcsolat =
                        Connection::open(fajl).map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
                    kapcsolat
                        .busy_timeout(Duration::from_secs(3))
                        .map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
                    schema_letrehoz(&mut kapcsolat)?;
                    let figyelmeztetesek = takaritas_figyelmeztetes(felretett_regiek_torol(fajl));
                    Ok((kapcsolat, figyelmeztetesek))
                }
            }
            SchemaAllapot::Ismeretlen | SchemaAllapot::AdatbazisSerult => {
                drop(kapcsolat);
                regi_felretesz(fajl)?;
                uj_indexet_letrehoz(fajl)
            }
        }
    })
}

fn uj_indexet_letrehoz(fajl: &Path) -> Result<(Connection, Vec<String>), Hiba> {
    let mut kapcsolat = Connection::open(fajl).map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    kapcsolat
        .busy_timeout(Duration::from_secs(3))
        .map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    schema_letrehoz(&mut kapcsolat)?;
    let figyelmeztetesek = takaritas_figyelmeztetes(felretett_regiek_torol(fajl));
    Ok((kapcsolat, figyelmeztetesek))
}

fn index_letrehozasa(
    kapcsolat: Connection,
    fajl: &Path,
    figyelmeztetesek: Vec<String>,
) -> Result<Index, Hiba> {
    kapcsolat
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    let application_id = alkalmazas_azonosito(&kapcsolat)?;
    Ok(Index {
        kapcsolat,
        fajl: fajl.to_path_buf(),
        application_id,
        figyelmeztetesek,
    })
}

fn takaritas_figyelmeztetes(eredmeny: Result<(), Hiba>) -> Vec<String> {
    match eredmeny {
        Ok(()) => Vec::new(),
        Err(hiba) => vec![format!("A régi indexek takarítása hibázott: {hiba}")],
    }
}

fn takaritas_kapcsolat_elengedese_utan<T, R>(
    kapcsolat: T,
    takaritas: impl FnOnce() -> Result<(), Hiba>,
    ujranyitas: impl FnOnce() -> Result<(R, Vec<String>), Hiba>,
) -> Result<(R, Vec<String>), Hiba> {
    drop(kapcsolat);
    let mut figyelmeztetesek = takaritas_figyelmeztetes(takaritas());
    let (eredmeny, ujranyitasi_figyelmeztetesek) = ujranyitas()?;
    figyelmeztetesek.extend(ujranyitasi_figyelmeztetesek);
    Ok((eredmeny, figyelmeztetesek))
}

fn alkalmazas_azonosito(kapcsolat: &Connection) -> Result<i64, Hiba> {
    kapcsolat
        .query_row("PRAGMA application_id", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))
}

fn ujabb_schema_hiba(verzio: i64) -> Hiba {
    Hiba::Megnyitas(format!(
        "az index {verzio} sémaverziója újabb a támogatott {SHEMA_VERZIO} verziónál"
    ))
}

fn regi_kepek(tx: &Transaction<'_>) -> Result<HashMap<Vec<u8>, RegiKep>, Hiba> {
    let mut statement = tx
        .prepare("SELECT ut, mappa, meret, mtime_ns FROM kepek")
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| {
            Ok((
                sor.get::<_, Vec<u8>>(0)?,
                sor.get::<_, Vec<u8>>(1)?,
                sor.get::<_, String>(2)?,
                sor.get::<_, String>(3)?,
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    let mut kepek = HashMap::new();
    for sor in sorok {
        let (ut, mappa, meret, mtime_ns) = sor.map_err(lekerdezesi_hiba)?;
        kepek.insert(
            ut,
            RegiKep {
                mappa,
                meret,
                mtime_ns,
            },
        );
    }
    Ok(kepek)
}

struct RegiKep {
    mappa: Vec<u8>,
    meret: String,
    mtime_ns: String,
}

fn mappak_beszur(tx: &Transaction<'_>, mappak: &BTreeMap<Vec<u8>, String>) -> Result<(), Hiba> {
    let mut statement = tx
        .prepare("INSERT INTO mappak (ut, nev) VALUES (?1, ?2)")
        .map_err(lekerdezesi_hiba)?;
    for (ut, nev) in mappak {
        statement
            .execute(params![ut, nev])
            .map_err(lekerdezesi_hiba)?;
    }
    Ok(())
}

fn kepek_beszur(tx: &Transaction<'_>, kepek: &BTreeMap<Vec<u8>, KepAdat>) -> Result<(), Hiba> {
    let mut statement = tx
        .prepare(
            "INSERT INTO kepek (ut, mappa, nev_keres, meret, mtime_ns) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .map_err(lekerdezesi_hiba)?;
    for (ut, adat) in kepek {
        statement
            .execute(params![
                ut,
                ut_bajtok(&adat.mappa),
                adat.nev_keres,
                adat.meret.to_string(),
                adat.mtime_ns.to_string()
            ])
            .map_err(lekerdezesi_hiba)?;
    }
    Ok(())
}

fn kep_lista<P: rusqlite::Params>(
    kapcsolat: &Connection,
    lekerdezes: &str,
    parameterek: P,
) -> Result<Vec<KepSor>, Hiba> {
    let mut statement = kapcsolat.prepare(lekerdezes).map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map(parameterek, |sor| {
            Ok((
                sor.get::<_, Vec<u8>>(0)?,
                sor.get::<_, Vec<u8>>(1)?,
                sor.get::<_, String>(2)?,
                sor.get::<_, String>(3)?,
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    let mut kepek = Vec::new();
    for sor in sorok {
        let (ut, mappa, meret, mtime_ns) = sor.map_err(lekerdezesi_hiba)?;
        let meret = meret
            .parse::<u64>()
            .map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
        let mtime_ns = mtime_ns
            .parse::<u128>()
            .map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
        kepek.push(KepSor {
            ut: ut_betoltes(&ut)?,
            mappa: ut_betoltes(&mappa)?,
            meret,
            mtime_ns,
        });
    }
    kepek.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    Ok(kepek)
}

fn ut_bajtok(ut: &Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        ut.as_os_str().as_bytes().to_vec()
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        ut.as_os_str()
            .encode_wide()
            .flat_map(u16::to_le_bytes)
            .collect()
    }
    #[cfg(not(any(unix, windows)))]
    {
        ut.to_string_lossy().as_bytes().to_vec()
    }
}

fn ut_betoltes(bajtok: &[u8]) -> Result<PathBuf, Hiba> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Ok(PathBuf::from(std::ffi::OsString::from_vec(bajtok.to_vec())))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        let (parok, maradek) = bajtok.as_chunks::<2>();
        if !maradek.is_empty() {
            return Err(Hiba::Schema("hibás útvonaladat".to_string()));
        }
        let szavak = parok
            .iter()
            .map(|par| u16::from_le_bytes(*par))
            .collect::<Vec<_>>();
        Ok(PathBuf::from(std::ffi::OsString::from_wide(&szavak)))
    }
    #[cfg(not(any(unix, windows)))]
    {
        let szoveg =
            String::from_utf8(bajtok.to_vec()).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
        Ok(PathBuf::from(szoveg))
    }
}

fn ekezet_nelkul(szoveg: &str) -> String {
    let mut eredmeny = String::new();
    for karakter in szoveg.chars().flat_map(char::to_lowercase) {
        let alap = match karakter {
            'á' => "a",
            'é' => "e",
            'í' => "i",
            'ó' | 'ö' | 'ő' => "o",
            'ú' | 'ü' | 'ű' => "u",
            _ => {
                eredmeny.push(karakter);
                continue;
            }
        };
        eredmeny.push_str(alap);
    }
    eredmeny
}

#[cfg(test)]
mod tranzakcio_tesztek {
    use std::fs;
    use std::ops::Deref;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use super::{takaritas_kapcsolat_elengedese_utan, Hiba, Index, Mappa};
    use pr_scan::Foto;
    use rusqlite::Connection;

    struct TesztMappa(PathBuf);

    impl TesztMappa {
        fn uj() -> Result<Self, String> {
            let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(2)
                .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
            let ido = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|hiba| hiba.to_string())?
                .as_nanos();
            let ut = munkafa
                .join(".tmp")
                .join(format!("pr-index-tranzakcio-{}-{ido}", std::process::id()));
            fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
            Ok(Self(ut))
        }
    }

    impl Deref for TesztMappa {
        type Target = Path;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl Drop for TesztMappa {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct EldobasJelzo(Arc<AtomicBool>);

    impl Drop for EldobasJelzo {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    fn mappa(ut: &Path, foto_nev: &str, meret: u64, mtime_ns: u128) -> Mappa {
        Mappa {
            ut: ut.to_path_buf(),
            nev: "album".to_string(),
            fotok: vec![Foto {
                ut: ut.join(foto_nev),
                meret,
                mtime_ns,
            }],
        }
    }

    #[test]
    fn frissites_azonnali_tranzakcio_a_zar_feloldasara_var() -> Result<(), String> {
        let gy = TesztMappa::uj()?;
        let fajl = gy.join("index.sqlite");
        let album = gy.join("album");
        let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
        index
            .frissit(&[mappa(&album, "eredeti.jpg", 12, 34)])
            .map_err(|hiba| hiba.to_string())?;

        let zar = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
        zar.execute_batch("BEGIN IMMEDIATE; UPDATE mappak SET nev = 'zárolt'")
            .map_err(|hiba| hiba.to_string())?;
        let (busy_kuldo, busy_fogado) = mpsc::channel();
        index
            .kapcsolat
            .busy_handler(Some(move |ujraproba| {
                if ujraproba == 0 {
                    let _ = busy_kuldo.send(());
                }
                true
            }))
            .map_err(|hiba| hiba.to_string())?;

        let album_frissiteshez = album.clone();
        let munkas = std::thread::spawn(move || -> Result<Index, String> {
            index
                .frissit(&[mappa(&album_frissiteshez, "uj.jpg", 56, 78)])
                .map_err(|hiba| hiba.to_string())?;
            Ok(index)
        });
        let busy_esemeny = busy_fogado.recv_timeout(Duration::from_secs(2));
        let zar_feloldasa = zar.execute_batch("ROLLBACK");
        let index = munkas
            .join()
            .map_err(|_| "a frissítő munkaszál összeomlott".to_string())?;

        assert!(
            busy_esemeny.is_ok(),
            "a frissítés nem jelzett zárra várást a tranzakció megkezdésekor"
        );
        zar_feloldasa.map_err(|hiba| hiba.to_string())?;
        let index = index?;
        let kepek = index.kepek(&album).map_err(|hiba| hiba.to_string())?;
        assert_eq!(kepek.len(), 1);
        assert_eq!(kepek[0].ut, album.join("uj.jpg"));
        assert_eq!((kepek[0].meret, kepek[0].mtime_ns), (56, 78));
        Ok(())
    }

    #[test]
    fn az_ervenyes_index_kapcsolata_takaritas_elott_elengedodik() -> Result<(), String> {
        let elengedve = Arc::new(AtomicBool::new(false));
        let takaritas_ellenorzese = Arc::clone(&elengedve);
        let (ujranyitas_eredmenye, figyelmeztetesek) = takaritas_kapcsolat_elengedese_utan(
            EldobasJelzo(elengedve),
            || {
                if !takaritas_ellenorzese.load(Ordering::SeqCst) {
                    return Err(Hiba::Megnyitas(
                        "a kapcsolat a takarítás alatt még él".to_string(),
                    ));
                }
                Ok(())
            },
            || Ok((true, Vec::new())),
        )
        .map_err(|hiba| hiba.to_string())?;

        assert!(ujranyitas_eredmenye);
        assert!(figyelmeztetesek.is_empty());
        Ok(())
    }
}
