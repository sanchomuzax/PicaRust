//! A beolvasott db3-rekordok átvétele a PicasaPy `db3_atvetel.py` szerint: a kulcsszó, a hely, az
//! arc és a sorrend a `.picasa.ini`-be megy (a `pr-ini` ír), a videódátum az indexbe.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use pr_ini::db3_atvetel::{AtvetelJelentes, Db3Arc, Db3Foto};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use crate::pmp_importer::PhotoRecord;
use crate::pmp_utvonal_kulcs::path_key;
use crate::Hiba;

/// A `thumbindex` rekord JPEG típusa: ott az eredeti Picasa az EXIF-et írja át, nem a FILETIME-ot.
const JPEG_TIPUS: u32 = 2;
/// A 0001-01-01 és a 9999-12-31 közti Unix-másodpercek (a Python `datetime` tartománya).
const MAX_UNIX_MASODPERC: i64 = 253_402_300_799;
const FILETIME_UNIX_ELTOLAS_MASODPERC: i64 = 11_644_473_600;

/// A videódátum-átvétel eredménye.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct VideodatumJelentes {
    pub videodatum: u64,
    pub videodatum_hiba: u64,
}

fn db3_foto(rekord: &PhotoRecord) -> Db3Foto {
    Db3Foto {
        nev: Path::new(&rekord.local_path)
            .file_name()
            .map(|nev| nev.to_string_lossy().into_owned())
            .unwrap_or_default(),
        kulcsszavak: rekord.tags.clone(),
        szelesseg: rekord.latitude,
        hosszusag: rekord.longitude,
        arcok: rekord
            .faces
            .iter()
            .map(|arc| Db3Arc {
                rect: arc.rect.clone(),
                nev: arc.name.clone(),
            })
            .collect(),
        kezi_prioritas: rekord.manual_priority,
        album_helyek: rekord.manual_album_places.clone(),
    }
}

/// A rekordok mappánként, a beolvasási sorrendet megtartva.
fn mappankent(rekordok: &[PhotoRecord]) -> Vec<(PathBuf, Vec<Db3Foto>)> {
    let mut csoportok: Vec<(PathBuf, Vec<Db3Foto>)> = Vec::new();
    for rekord in rekordok {
        let mappa = Path::new(&rekord.local_path)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        match csoportok.iter().position(|(van, _)| *van == mappa) {
            Some(index) => csoportok[index].1.push(db3_foto(rekord)),
            None => csoportok.push((mappa, vec![db3_foto(rekord)])),
        }
    }
    csoportok
}

/// A kulcsszavak, helyek, arcok és sorrendek kiírása a mappák `.picasa.ini`-jébe.
pub fn ini_atvetel(rekordok: &[PhotoRecord]) -> io::Result<AtvetelJelentes> {
    ini_atvetel_kepekkel(rekordok, &mut HashSet::new())
}

/// Mint az [`ini_atvetel`], és az `irt_kepek` halmazba teszi azoknak a képeknek az útját,
/// amelyekhez legalább egy mező a `.picasa.ini`-be került (#1206).
pub fn ini_atvetel_kepekkel(
    rekordok: &[PhotoRecord],
    irt_kepek: &mut HashSet<PathBuf>,
) -> io::Result<AtvetelJelentes> {
    pr_ini::db3_futtato::mappakat_atvesz_kepekkel(&mappankent(rekordok), irt_kepek)
}

/// A FILETIME helyi idejű ISO szöveggé alakítva (`yyyy-MM-ddTHH:mm:ss`), a helyi időzónával.
pub fn filetime_helyi_iso(filetime: u64) -> Option<String> {
    let masodperc = i64::try_from(filetime / 10_000_000).ok()? - FILETIME_UNIX_ELTOLAS_MASODPERC;
    if masodperc > MAX_UNIX_MASODPERC {
        return None;
    }
    let kapcsolat = Connection::open_in_memory().ok()?;
    let helyi_masodperc = crate::pmp_idozona::helyi_eltolas(masodperc)
        .and_then(|eltolas| masodperc.checked_add(i64::from(eltolas)));
    let eredmeny = if let Some(helyi_masodperc) = helyi_masodperc {
        kapcsolat.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%S', ?1, 'unixepoch')",
            [helyi_masodperc],
            |sor| sor.get::<_, Option<String>>(0),
        )
    } else {
        kapcsolat.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%S', ?1, 'unixepoch', 'localtime')",
            [masodperc],
            |sor| sor.get::<_, Option<String>>(0),
        )
    };
    eredmeny.ok().flatten()
}

/// A rekord átveendő (módosított) dátuma: nem JPEG, eltérő FILETIME-ú, értelmezhető 1. FILETIME.
fn atveendo_datum(rekord: &PhotoRecord) -> Option<String> {
    if rekord.entry_kind == JPEG_TIPUS
        || rekord.creation_filetime == rekord.modified_filetime
        || rekord.creation_filetime == 0
    {
        return None;
    }
    filetime_helyi_iso(rekord.creation_filetime)
}

pub(crate) fn videodatumokat_beir(
    kapcsolat: &mut Connection,
    tetelek: &[(PathBuf, String)],
) -> Result<u64, Hiba> {
    videodatumokat_beir_kulccsal(kapcsolat, tetelek, path_key)
}

fn videodatumokat_beir_kulccsal(
    kapcsolat: &mut Connection,
    tetelek: &[(PathBuf, String)],
    kulcs: impl Fn(&Path) -> PathBuf,
) -> Result<u64, Hiba> {
    videodatumokat_beir_kepekkel(kapcsolat, tetelek, kulcs, &mut HashSet::new())
}

/// A dátumok beírása; az `irt_kepek` halmazba a ténylegesen módosított képek útja kerül (#1206).
fn videodatumokat_beir_kepekkel(
    kapcsolat: &mut Connection,
    tetelek: &[(PathBuf, String)],
    kulcs: impl Fn(&Path) -> PathBuf,
    irt_kepek: &mut HashSet<PathBuf>,
) -> Result<u64, Hiba> {
    // a fájlrendszeri és hálózati lekérdezés az írási tranzakció előtt fut le, nem a zár alatt
    let mappak = mappak_megfeleltetese(kapcsolat, tetelek, kulcs)?;
    let tx = kapcsolat
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(crate::lekerdezesi_hiba)?;
    let mut beirt = 0_u64;
    let mut irtak = Vec::new();
    for (kep, datum) in tetelek {
        let Some(tarolt_mappa) = mappak.get(tetel_mappaja(kep)) else {
            continue;
        };
        let Some(nev) = kep.file_name() else {
            continue;
        };
        let nev = nev.to_string_lossy();
        let db = tx
            .execute(
                "UPDATE kepek SET taken_at_override = ?1 \
                 WHERE mappa = ?2 AND nev_keres = ?3 AND taken_at_override IS NULL \
                 AND (taken_at IS NULL OR taken_at <> ?1)",
                params![datum, tarolt_mappa, nev.as_ref()],
            )
            .map_err(crate::lekerdezesi_hiba)?;
        beirt = beirt.saturating_add(u64::try_from(db).unwrap_or(0));
        if db > 0 {
            irtak.push(kep.clone());
        }
    }
    tx.commit().map_err(crate::lekerdezesi_hiba)?;
    irt_kepek.extend(irtak);
    Ok(beirt)
}

fn tetel_mappaja(kep: &Path) -> &Path {
    kep.parent().unwrap_or_else(|| Path::new(""))
}

/// A tételek mappáihoz tartozó tárolt útvonalak: előbb pontos egyezés, aztán `path_key` szerint.
/// A kulcstábla csak az első pontos tévesztés után épül fel (fájlrendszer-hívások).
fn mappak_megfeleltetese<'a>(
    kapcsolat: &Connection,
    tetelek: &'a [(PathBuf, String)],
    kulcs: impl Fn(&Path) -> PathBuf,
) -> Result<HashMap<&'a Path, Vec<u8>>, Hiba> {
    let mut talalatok = HashMap::new();
    let mut hianyzok = HashSet::new();
    for (kep, _) in tetelek {
        let mappa = tetel_mappaja(kep);
        if talalatok.contains_key(mappa) || hianyzok.contains(mappa) {
            continue;
        }
        let pontos: Option<Vec<u8>> = kapcsolat
            .query_row(
                "SELECT ut FROM mappak WHERE ut = ?1",
                [crate::ut_bajtok(mappa)],
                |sor| sor.get(0),
            )
            .optional()
            .map_err(crate::lekerdezesi_hiba)?;
        match pontos {
            Some(pontos) => {
                talalatok.insert(mappa, pontos);
            }
            None => {
                hianyzok.insert(mappa);
            }
        }
    }
    if hianyzok.is_empty() {
        return Ok(talalatok);
    }
    // előbb minden sor beolvasása, hogy a kulcsképzés alatt ne éljen olvasási zár sem
    let taroltak = kapcsolat
        .prepare("SELECT ut FROM mappak ORDER BY rowid")
        .and_then(|mut lekerdezes| {
            lekerdezes
                .query_map([], |sor| sor.get::<_, Vec<u8>>(0))?
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(crate::lekerdezesi_hiba)?;
    let mut kulcsok = HashMap::<PathBuf, Vec<u8>>::new();
    for bajtok in taroltak {
        let ut = crate::ut_betoltes(&bajtok)?;
        kulcsok.entry(kulcs(&ut)).or_insert(bajtok);
    }
    for mappa in hianyzok {
        if let Some(tarolt) = kulcsok.get(&kulcs(mappa)) {
            talalatok.insert(mappa, tarolt.clone());
        }
    }
    Ok(talalatok)
}

/// A Picasában módosított videódátumok átvétele az indexbe. Az index hibája nem dobódik tovább:
/// a `videodatum_hiba` számolja, hogy az ini-átvétel ne vesszen el miatta. Ha nincs átveendő
/// dátum, az indexet meg sem nyitja.
pub fn videodatumok_atvetele(rekordok: &[PhotoRecord], index_fajl: &Path) -> VideodatumJelentes {
    videodatumok_atvetele_kepekkel(rekordok, index_fajl, &mut HashSet::new())
}

/// Mint a [`videodatumok_atvetele`], és az `irt_kepek` halmazba teszi a módosított videók
/// útját (#1206).
pub fn videodatumok_atvetele_kepekkel(
    rekordok: &[PhotoRecord],
    index_fajl: &Path,
    irt_kepek: &mut HashSet<PathBuf>,
) -> VideodatumJelentes {
    let tetelek: Vec<(PathBuf, String)> = rekordok
        .iter()
        .filter_map(|rekord| Some((PathBuf::from(&rekord.local_path), atveendo_datum(rekord)?)))
        .collect();
    if tetelek.is_empty() {
        return VideodatumJelentes::default();
    }
    let eredmeny = crate::Index::megnyit(index_fajl).and_then(|mut index| {
        videodatumokat_beir_kepekkel(&mut index.kapcsolat, &tetelek, path_key, irt_kepek)
    });
    match eredmeny {
        Ok(db) => VideodatumJelentes {
            videodatum: db,
            videodatum_hiba: 0,
        },
        Err(_) => VideodatumJelentes {
            videodatum: 0,
            videodatum_hiba: u64::try_from(tetelek.len()).unwrap_or(u64::MAX),
        },
    }
}

#[cfg(test)]
#[path = "pmp_atvetel_450_tesztek.rs"]
mod pmp_atvetel_450_tesztek;
