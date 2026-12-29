//! Az Időrend albumkártyáinak rögzített dátuma a PicasaPy szerint (#404).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use pr_ini::mezok::{albums, photo_fields};
use rusqlite::{Connection, Transaction};

use crate::mappa_lista::{self, MappaIni};
use crate::{kepek::KepAdat, lekerdezesi_hiba, ut_betoltes, Hiba};

/// A PicasaPy-kifejezés: kézi dátum, EXIF-idő, majd a rögzített első látáskori helyi fájlidő.
const KEP_IDEJE: &str = "SELECT COALESCE(
        NULLIF(substr(COALESCE(taken_at_override, taken_at), 1, 19), ''),
        strftime('%Y-%m-%dT%H:%M:%S',
                 COALESCE(first_seen_mtime_ns, mtime_ns) / 1000000000,
                 'unixepoch', 'localtime'))
     FROM kepek WHERE ut = ?1";

/// Egy tárolt albumtagság: a kép útvonalának bájtjai, a token és az album neve.
type TagsagSor = (Vec<u8>, String, Option<String>);

/// A bejárt mappák albumdefiníciói.
#[derive(Default)]
pub(crate) struct AlbumDefiniciok {
    tokenek: BTreeSet<String>,
    nevek: BTreeMap<String, String>,
    mappak: usize,
    olvashatatlan: usize,
}

impl AlbumDefiniciok {
    /// Egy mappa definícióinak felvétele.
    pub(crate) fn mappa(&mut self, ut: &Path, ini: &MappaIni) {
        self.mappak += 1;
        self.olvashatatlan += usize::from(!ut.is_dir() || !ini.olvashato());
        if let Some(dokumentum) = ini.dokumentum.as_ref() {
            for album in albums(dokumentum) {
                self.tokenek.insert(album.token.to_owned());
                if let Some(nev) = album.name {
                    // a PicasaPy tokenenként a legnagyobb nevet veszi
                    let tarolt = self.nevek.entry(album.token.to_owned()).or_default();
                    if nev > &**tarolt {
                        *tarolt = nev.to_owned();
                    }
                }
            }
        }
    }

    /// Elérhetetlen mappa korábbi albumtagsága és albumnevei élnek tovább, és a
    /// hiányzó definíció ilyenkor nem jelent törlést (#1021).
    pub(crate) fn megtartott(&mut self, albumok: &[(String, Option<String>)]) {
        self.olvashatatlan += 1;
        for (token, nev) in albumok {
            self.tokenek.insert(token.clone());
            if let Some(nev) = nev {
                let tarolt = self.nevek.entry(token.clone()).or_default();
                if nev.as_str() > tarolt.as_str() {
                    *tarolt = nev.clone();
                }
            }
        }
    }

    /// A tárolt albumtagság és albumnevek képenként, elérhetetlen mappához (#1021).
    /// Olvasási hiba nem nyelődik el: üres listával a következő rögzítés csendben
    /// törölné a tagságot, ezért a hiba a hívóhoz megy vissza.
    pub(crate) fn tarolt_tagsag(kapcsolat: &Connection) -> Result<Vec<TagsagSor>, Hiba> {
        let mut statement = kapcsolat
            .prepare(
                "SELECT ka.ut, ka.token, ak.nev FROM kep_albumok AS ka
         LEFT JOIN albumok_kereses AS ak ON ak.token = ka.token",
            )
            .map_err(lekerdezesi_hiba)?;
        let sorok = statement
            .query_map([], |sor| {
                Ok((
                    sor.get::<_, Vec<u8>>(0)?,
                    sor.get::<_, String>(1)?,
                    sor.get::<_, Option<String>>(2)?,
                ))
            })
            .map_err(lekerdezesi_hiba)?;
        sorok.map(|sor| sor.map_err(lekerdezesi_hiba)).collect()
    }

    /// Hiányzó definíció csak teljes bejárásnál jelent törlést.
    fn torolheto(&self) -> bool {
        self.mappak > 0 && self.olvashatatlan == 0
    }
}

/// A v4 index tagságaiból visszaállítja a dátumokat. A lemezolvasás a tranzakció előtt történik.
pub(crate) fn migracios_visszatoltes(
    kapcsolat: &Connection,
) -> Result<Vec<(String, String)>, rusqlite::Error> {
    let tagok = if tabla_letezik(kapcsolat, "photo_albums")? {
        let mut statement = kapcsolat.prepare(
            "SELECT k.ut, pa.token FROM photo_albums AS pa
             JOIN kepek AS k ON k.id = pa.photo_id ORDER BY pa.token, k.ut",
        )?;
        let rows = statement
            .query_map([], |sor| {
                Ok((sor.get::<_, Vec<u8>>(0)?, sor.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    } else {
        jelenlegi_ini_tagsagok(kapcsolat)?
    };

    let mut datum_statement = kapcsolat.prepare(KEP_IDEJE)?;
    let mut legkorabbiak = BTreeMap::<String, String>::new();
    for (kep_ut, token) in tagok {
        let ido = datum_statement.query_row([&kep_ut], |sor| sor.get::<_, Option<String>>(0))?;
        let Some(ido) = ido else {
            continue;
        };
        let eddigi = legkorabbiak.entry(token).or_insert_with(|| ido.clone());
        if ido < *eddigi {
            *eddigi = ido;
        }
    }

    Ok(legkorabbiak.into_iter().collect())
}

/// Az előzetesen kiszámított albumdátumokat a sémamódosító tranzakcióba írja.
pub(crate) fn migracios_rogzites(
    tx: &Transaction<'_>,
    datumok: &[(String, String)],
) -> Result<(), rusqlite::Error> {
    let mut statement =
        tx.prepare("INSERT OR IGNORE INTO album_timeline_dates (token, date) VALUES (?1, ?2)")?;
    for (token, datum) in datumok {
        statement.execute([token, datum])?;
    }
    Ok(())
}

fn tabla_letezik(kapcsolat: &Connection, tabla: &str) -> Result<bool, rusqlite::Error> {
    kapcsolat.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        [tabla],
        |sor| sor.get(0),
    )
}

/// A PicaRust v4-es séma nem tárol tagságot, ezért a szokásos migráció az ini-kből olvas.
fn jelenlegi_ini_tagsagok(
    kapcsolat: &Connection,
) -> Result<Vec<(Vec<u8>, String)>, rusqlite::Error> {
    let kep_sorok = {
        let mut statement =
            kapcsolat.prepare("SELECT ut, mappa, nev_keres FROM kepek ORDER BY ut")?;
        let rows = statement
            .query_map([], |sor| {
                Ok((
                    sor.get::<_, Vec<u8>>(0)?,
                    sor.get::<_, Vec<u8>>(1)?,
                    sor.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let mut mappank = BTreeMap::<Vec<u8>, Vec<(Vec<u8>, String)>>::new();
    for (kep_ut, mappa_ut, nev) in kep_sorok {
        mappank.entry(mappa_ut).or_default().push((kep_ut, nev));
    }

    let mut tagok = Vec::new();
    for (mappa_bajtok, kepek) in mappank {
        let Ok(mappa) = ut_betoltes(&mappa_bajtok) else {
            continue;
        };
        let ini = mappa_lista::ini_beolvas(&mappa);
        let Some(dokumentum) = ini.dokumentum else {
            continue;
        };
        for (kep_ut, nev) in kepek {
            tagok.extend(
                photo_fields(&dokumentum, &nev)
                    .album_refs
                    .into_iter()
                    .map(|token| (kep_ut.clone(), token.to_owned())),
            );
        }
    }
    Ok(tagok)
}

/// A rögzített (token, dátum) párok.
pub(crate) fn olvas(kapcsolat: &Connection) -> Result<Vec<(String, String)>, Hiba> {
    let mut statement = kapcsolat
        .prepare("SELECT token, date FROM album_timeline_dates ORDER BY token")
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| Ok((sor.get(0)?, sor.get(1)?)))
        .map_err(lekerdezesi_hiba)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(lekerdezesi_hiba);
    sorok
}

/// Az albumok neve és a képek tagsága kerül be a keresőbe; a meglévő sorokat nem törli,
/// ezért a dátum miatt beszúrt kép tagsága is bekerül (#1024).
pub(crate) fn tagsagot_rogzit(
    tx: &Transaction<'_>,
    definiciok: &AlbumDefiniciok,
    kepek: &BTreeMap<Vec<u8>, KepAdat>,
) -> Result<(), Hiba> {
    for (token, nev) in &definiciok.nevek {
        tx.execute(
            "INSERT INTO albumok_kereses (token, nev) VALUES (?1, ?2) \
             ON CONFLICT(token) DO UPDATE SET nev = excluded.nev",
            [token, nev],
        )
        .map_err(lekerdezesi_hiba)?;
    }
    for (ut, kep) in kepek {
        for token in kep.album_tokenek() {
            if definiciok.tokenek.contains(token) {
                tx.execute(
                    "INSERT OR IGNORE INTO kep_albumok (ut, token) VALUES (?1, ?2)",
                    rusqlite::params![ut, token],
                )
                .map_err(lekerdezesi_hiba)?;
            }
        }
    }
    Ok(())
}

/// A 10-es index album kereső adatai az ini-fájlokból, a migrációs tranzakció előtt olvasva:
/// albumok neve és a képek tagsága, hogy az első indításkor se legyen üres az album keresése.
type AlbumKeresoAdatok = (Vec<(String, String)>, Vec<(Vec<u8>, String)>);

pub(crate) fn migracios_kereso_adatok(
    kapcsolat: &Connection,
) -> Result<AlbumKeresoAdatok, rusqlite::Error> {
    let kep_sorok = {
        let mut statement =
            kapcsolat.prepare("SELECT ut, mappa, nev_keres FROM kepek ORDER BY ut")?;
        let rows = statement
            .query_map([], |sor| {
                Ok((
                    sor.get::<_, Vec<u8>>(0)?,
                    sor.get::<_, Vec<u8>>(1)?,
                    sor.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let mut mappank = BTreeMap::<Vec<u8>, Vec<(Vec<u8>, String)>>::new();
    for (kep_ut, mappa_ut, nev) in kep_sorok {
        mappank.entry(mappa_ut).or_default().push((kep_ut, nev));
    }
    let mut definiciok = AlbumDefiniciok::default();
    let mut tagok = Vec::new();
    for (mappa_bajtok, kepek) in mappank {
        let Ok(mappa) = ut_betoltes(&mappa_bajtok) else {
            continue;
        };
        let ini = mappa_lista::ini_beolvas(&mappa);
        definiciok.mappa(&mappa, &ini);
        let Some(dokumentum) = ini.dokumentum.as_ref() else {
            continue;
        };
        for (kep_ut, nev) in kepek {
            tagok.extend(
                photo_fields(dokumentum, &nev)
                    .album_refs
                    .into_iter()
                    .map(|token| (kep_ut.clone(), token.to_owned())),
            );
        }
    }
    // a kép egy később olvasott mappában definiált albumra is hivatkozhat, ezért a szűrés a végén van
    tagok.retain(|(_, token): &(Vec<u8>, String)| definiciok.tokenek.contains(token));
    Ok((definiciok.nevek.into_iter().collect(), tagok))
}

/// A migráció előtt olvasott album kereső adatok beírása a sémamódosító tranzakcióba.
pub(crate) fn migracios_kereso_rogzites(
    tx: &Transaction<'_>,
    nevek: &[(String, String)],
    tagok: &[(Vec<u8>, String)],
) -> Result<(), rusqlite::Error> {
    for (token, nev) in nevek {
        tx.execute(
            "INSERT OR IGNORE INTO albumok_kereses (token, nev) VALUES (?1, ?2)",
            [token, nev],
        )?;
    }
    for (ut, token) in tagok {
        tx.execute(
            "INSERT OR IGNORE INTO kep_albumok (ut, token) VALUES (?1, ?2)",
            rusqlite::params![ut, token],
        )?;
    }
    Ok(())
}

/// A szinkron végén, a képsorok beírása után rögzíti az új albumok dátumát.
pub(crate) fn rogzit(
    tx: &Transaction<'_>,
    definiciok: &AlbumDefiniciok,
    kepek: &BTreeMap<Vec<u8>, KepAdat>,
) -> Result<(), Hiba> {
    // a kereső az album nevét is találja (#1024): nevek és tagságok frissítése
    tx.execute("DELETE FROM kep_albumok", [])
        .map_err(lekerdezesi_hiba)?;
    tx.execute("DELETE FROM albumok_kereses", [])
        .map_err(lekerdezesi_hiba)?;
    tagsagot_rogzit(tx, definiciok, kepek)?;
    let rogzitettek: BTreeSet<String> = olvas(tx)?.into_iter().map(|(token, _)| token).collect();
    if definiciok.torolheto() {
        for token in rogzitettek.difference(&definiciok.tokenek) {
            tx.execute("DELETE FROM album_timeline_dates WHERE token = ?1", [token])
                .map_err(lekerdezesi_hiba)?;
        }
    }

    let mut kep_ideje = tx.prepare(KEP_IDEJE).map_err(lekerdezesi_hiba)?;
    let mut legkorabbiak = BTreeMap::<&str, String>::new();
    for (ut, kep) in kepek {
        let ujak = kep
            .album_tokenek()
            .iter()
            .filter(|token| definiciok.tokenek.contains(*token) && !rogzitettek.contains(*token));
        for token in ujak {
            let ido: Option<String> = kep_ideje
                .query_row([ut], |sor| sor.get(0))
                .map_err(lekerdezesi_hiba)?;
            let Some(ido) = ido else {
                continue;
            };
            let eddigi = legkorabbiak.entry(token).or_insert_with(|| ido.clone());
            if ido < *eddigi {
                *eddigi = ido;
            }
        }
    }
    for (token, datum) in legkorabbiak {
        tx.execute(
            "INSERT OR IGNORE INTO album_timeline_dates (token, date) VALUES (?1, ?2)",
            [token, datum.as_str()],
        )
        .map_err(lekerdezesi_hiba)?;
    }
    Ok(())
}
