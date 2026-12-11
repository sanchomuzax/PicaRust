//! A PicaRust saját SQLite indexe.
//!
//! Az SQLite sémát kizárólag ez a csomag hozza létre és módosítja; a többi csomag csak a nyilvános
//! lekérdezéseit hívja. Az index bármikor újraépíthető a képtárból, a képtárba nem ír.
//! Az útvonalak tárolása és összehasonlítása bájtra pontos; a hívónak ugyanazt az alakot kell
//! átadnia, amelyet a bejárás adott.
#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pr_scan::Mappa;
use rusqlite::{params, Connection, TransactionBehavior};

mod albumdatum;
pub mod albumok;
mod allapot_adat;
mod arc;
mod casefold;
mod felretetes;
pub mod idorend;
mod kepek;
pub mod kepsorrend;
mod keresesi_szoveg;
pub mod kor_szuro;
mod mappa_lista;
pub mod mappa_rendezes;
#[cfg(test)]
#[path = "../tests/data/pmp_408_picasapy_meres.rs"]
mod picasapy_meres;
pub mod pmp_arc_atvetel;
pub mod pmp_atvetel;
pub mod pmp_column;
#[cfg(test)]
mod pmp_column_tesztek;
mod pmp_contacts;
mod pmp_idozona;
pub mod pmp_importer;
#[cfg(test)]
mod pmp_importer_tesztek;
pub mod pmp_table;
#[cfg(test)]
mod pmp_table_tesztek;
pub mod pmp_thumbindex;
#[cfg(test)]
mod pmp_thumbindex_tesztek;
mod pmp_wordhash;
mod schema;
mod szin_gyorsitar;
#[cfg(test)]
mod szintokenek_tesztek;

pub use albumok::{
    album_mappa_adatok_mappakbol, IndexAlbumDefinicio, IndexAlbumFotoAdat, IndexAlbumMappaAdat,
};
pub use casefold::casefold;
use felretetes::{felretett_regiek_torol, felretett_regiek_torol_szukseg_eseten, regi_felretesz};
pub use schema::SHEMA_VERZIO;
use schema::{
    schema_allapot, schema_letrehoz, schema_migral, sqlite_szerint_serult, SchemaAllapot,
};

pub use allapot_adat::AllapotAdat;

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
    /// A fájl módosítási ideje a Unix-korszakhoz mérve, nanoszekundumban; 1970 előtt negatív.
    pub mtime_ns: i128,
}

/// A böngészéshez szükséges, indexelt képadatok sora.
#[derive(Debug, Clone, PartialEq)]
pub struct KepBongeszesiSor {
    /// A kép fájlútvonala.
    pub ut: PathBuf,
    /// A kép mappájának útvonala.
    pub mappa: PathBuf,
    /// A média fajtája: `photo`, `raw` vagy `video`.
    pub kind: String,
    /// A fájl mérete bájtban.
    pub meret: u64,
    /// A fájl módosítási ideje a Unix-korszakhoz mérve, nanoszekundumban; 1970 előtt negatív.
    pub mtime_ns: i128,
    /// A csillagjelölés állapota.
    pub csillag: bool,
    /// A rejtettség állapota.
    pub rejtett: bool,
    /// A `.picasa.ini` felirata.
    pub felirat_ini: Option<String>,
    /// A `.picasa.ini` kulcsszavai.
    pub kulcsszavak_ini: Option<String>,
    /// A forgatás negyedfordulatainak száma.
    pub rotate_steps: u32,
    /// A tükrözési jelzők bitmaszkja.
    pub flip_flags: u8,
    /// A `.picasa.ini` effektlánca.
    pub filters: Option<String>,
    /// A képkészítés EXIF-időpontja.
    pub taken_at: Option<String>,
    /// Az EXIF-tájolás.
    pub orientation: u8,
    /// A fájlban tárolt szélesség pixelben.
    pub width: Option<u32>,
    /// A fájlban tárolt magasság pixelben.
    pub height: Option<u32>,
    /// A `.picasa.ini` geocímkéje.
    pub geotag_ini: Option<String>,
    /// Az EXIF szélességi foka.
    pub exif_lat: Option<f64>,
    /// Az EXIF hosszúsági foka.
    pub exif_lon: Option<f64>,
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

    /// A megnyitás, újraépítés vagy legutóbbi frissítés közben kihagyott hibákat adja vissza.
    pub fn figyelmeztetesek(&self) -> &[String] {
        &self.figyelmeztetesek
    }

    /// A Picasában módosított videódátumokat a `taken_at_override` oszlopba írja, ahol még nincs
    /// kézi dátum, és a metaadat-dátumtól is eltér. A beírt sorok számát adja vissza; az indexben
    /// nem szereplő kép kimarad.
    pub fn videodatumokat_beir(&mut self, tetelek: &[(PathBuf, String)]) -> Result<u64, Hiba> {
        pmp_atvetel::videodatumokat_beir(&mut self.kapcsolat, tetelek)
    }

    /// A fájlok és a `.picasa.ini` olvasása az írási tranzakción kívül történik. A tranzakció előtt
    /// ellenőrzi a korábbi indexpillanatot. A méret és az idő a bejáráskori érték marad; a kép
    /// metaadata a frissítés közbeni fájlolvasásból származik. Ha a fájl ezután változik vagy
    /// eltűnik, a következő frissítés átveszi az új állapotot. JPEG-nél legfeljebb 16 MiB-nyi, SOS
    /// előtti metaadatot tart meg; ha a szegmensek átlépik a határt, a kép metaadata üres lesz. A
    /// nyers kép és a videó tartalmát nem olvassa. Azonos képútvonal többszöri előfordulásakor az
    /// utolsó érvényes bejegyzés marad az indexben.
    pub fn frissit(&mut self, mappak: &[Mappa]) -> Result<Osszesites, Hiba> {
        for _ in 0..3 {
            let regi_kepek = kepek::regi_kepek(&self.kapcsolat)?;
            let kepek::CelAdatok {
                cel_mappak,
                cel_kepek,
                albumok,
                figyelmeztetesek,
            } = kepek::cel_adatok(mappak, &regi_kepek)?;
            let tx = self
                .kapcsolat
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(lekerdezesi_hiba)?;
            if kepek::regi_kepek(&tx)? != regi_kepek {
                drop(tx);
                continue;
            }
            let korabban_rejtettek = mappa_lista::rejtett_mappak(&tx)?;
            let mut uj = 0_u64;
            let mut modosult = 0_u64;
            for (kulcs, adat) in &cel_kepek {
                match regi_kepek.get(kulcs) {
                    None => uj += 1,
                    Some(regi)
                        if regi.mappa != ut_bajtok(&adat.mappa)
                            || regi.meret != adat.meret
                            || regi.mtime_ns != adat.mtime_ns =>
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

            arc::felretesz(&tx)?;
            tx.execute("DELETE FROM kepek_keresesi_fts", [])
                .map_err(lekerdezesi_hiba)?;
            tx.execute("DELETE FROM mappak", [])
                .map_err(lekerdezesi_hiba)?;
            mappa_lista::mappak_beszur(&tx, &cel_mappak, &korabban_rejtettek)?;
            kepek::kepek_beszur(&tx, &cel_kepek)?;
            arc::visszair(&tx)?;
            mappa_lista::szamitott_datumok_kitoltese(&tx)?;
            albumdatum::rogzit(&tx, &albumok, &cel_kepek)?;
            tx.execute(
                "INSERT INTO kepek_keresesi_fts (rowid, nev) \
                 SELECT id, nev_keres FROM kepek",
                [],
            )
            .map_err(lekerdezesi_hiba)?;
            tx.commit().map_err(lekerdezesi_hiba)?;

            self.figyelmeztetesek
                .retain(|figyelmeztetes| !figyelmeztetes.starts_with(kepek::FIGYELMEZTETES_ELOTAG));
            self.figyelmeztetesek.extend(figyelmeztetesek);
            return Ok(Osszesites {
                mappak: cel_mappak.len() as u64,
                kepek: cel_kepek.len() as u64,
                uj,
                modosult,
                torolt,
            });
        }
        Err(Hiba::Lekerdezes(
            "Az index tartalma ismételten megváltozott a frissítés alatt".to_string(),
        ))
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

    /// A mappalista rendezéséhez szükséges sorokat útvonal szerint rendezi.
    /// Rejtett képek és mappák az `include_hidden` kapcsolóval kérhetők.
    pub fn mappa_rendezesi_sorok(
        &self,
        include_hidden: bool,
    ) -> Result<Vec<mappa_rendezes::MappaRendezesiSor>, Hiba> {
        mappa_lista::rendezesi_sorok(&self.kapcsolat, include_hidden)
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

    /// Egy mappa képeit az új böngészési adatokkal, útvonal szerint rendezi.
    pub fn kepek_bongeszeshez(&self, mappa: &Path) -> Result<Vec<KepBongeszesiSor>, Hiba> {
        kepek::mappaban(&self.kapcsolat, mappa)
    }

    /// A színkereséshez hiányzó, feldolgozható képek. Színtoken nélküli keresésnél nem olvas indexet.
    pub fn szinre_varo_kepek(&mut self, kereses: &str) -> Result<Vec<KepSor>, Hiba> {
        if !keresesi_szoveg::szin_token_van(kereses) {
            return Ok(Vec::new());
        }
        szin_gyorsitar::feldolgozatlan(&self.kapcsolat)
    }

    /// A dekódolt képek Picasa-színtokenjeit tárolja, ha a fájl azonossága az indexfrissítés óta
    /// nem változott. A nem besorolható képet üres tokenlista jelöli.
    pub fn szintokeneket_tarol(&mut self, tokenek: &[(KepSor, Vec<String>)]) -> Result<(), Hiba> {
        szin_gyorsitar::tarol(&mut self.kapcsolat, tokenek)
    }

    /// A csillaggal jelölt képek útvonalát adja vissza.
    pub fn csillagos_kepek(&self) -> Result<Vec<PathBuf>, Hiba> {
        kepek::csillagos_kepek(&self.kapcsolat)
    }

    /// A látható mappák képei (a rejtett képek megjelölve) és az albumdefiníciók az Albumok
    /// szakaszhoz.
    pub fn album_mappa_adatok(&self, mappak: &[Mappa]) -> Result<Vec<IndexAlbumMappaAdat>, Hiba> {
        albumok::album_mappa_adatok(&self.kapcsolat, mappak)
    }

    /// A látható mappák képeinek ideje az Időrendhez.
    pub fn idorend_idok(&self) -> Result<idorend::IndexIdorendIdok, Hiba> {
        idorend::idok(&self.kapcsolat)
    }

    /// A felhasználói albumok rögzített Időrend-dátuma token szerint rendezve.
    pub fn idorend_albumdatumok(&self) -> Result<Vec<(String, String)>, Hiba> {
        albumdatum::olvas(&self.kapcsolat)
    }

    /// Az Albumok adatai mellett visszaadja a képek katalógusrekordjainak sorrendjét is.
    pub fn album_mappa_adatok_es_index_sorrend(
        &self,
        mappak: &[Mappa],
    ) -> Result<(Vec<IndexAlbumMappaAdat>, Vec<PathBuf>), Hiba> {
        albumok::album_mappa_adatok_es_index_sorrend(&self.kapcsolat, mappak)
    }

    /// Szavanként keres a fájlnévben és a mappa nevében, előtaggal és kizárással.
    pub fn keres(&self, kereses: &str) -> Result<Vec<KepSor>, Hiba> {
        keresesi_szoveg::keres(&self.kapcsolat, kereses)
    }
}

pub(crate) fn lekerdezesi_hiba(hiba: rusqlite::Error) -> Hiba {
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
    let mut kapcsolat = match Connection::open(fajl) {
        Ok(kapcsolat) => kapcsolat,
        Err(hiba) if sqlite_szerint_serult(&hiba) => {
            return Ok((None, SchemaAllapot::AdatbazisSerult));
        }
        Err(hiba) => return Err(Hiba::Megnyitas(hiba.to_string())),
    };
    kapcsolat
        .busy_timeout(Duration::from_secs(3))
        .map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    if let Err(hiba) = schema_migral(&mut kapcsolat) {
        return Err(Hiba::Megnyitas(hiba.to_string()));
    }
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

pub(crate) fn kep_lista<P: rusqlite::Params>(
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
                sor.get::<_, i64>(2)?,
                sor.get::<_, i64>(3)?,
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    let mut kepek = Vec::new();
    for sor in sorok {
        let (ut, mappa, meret, mtime_ns) = sor.map_err(lekerdezesi_hiba)?;
        let meret = u64::try_from(meret).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
        kepek.push(KepSor {
            ut: ut_betoltes(&ut)?,
            mappa: ut_betoltes(&mappa)?,
            meret,
            mtime_ns: i128::from(mtime_ns),
        });
    }
    kepek.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    Ok(kepek)
}

pub(crate) fn ut_bajtok(ut: &Path) -> Vec<u8> {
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

pub(crate) fn ut_betoltes(bajtok: &[u8]) -> Result<PathBuf, Hiba> {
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

#[cfg(test)]
mod valtozo_fajlok_tesztek;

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

    fn mappa(ut: &Path, foto_nev: &str, meret: u64, mtime_ns: i128) -> Mappa {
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
