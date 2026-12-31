//! Az Albumok szakaszhoz szükséges adatok kiolvasása az indexből és a `.picasa.ini`-ből.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use pr_ini::mezok::{albums as ini_albumok, photo_fields};
use pr_ini::IniDocument;
use pr_scan::Mappa;
use rusqlite::{params, Connection, TransactionBehavior};

use crate::mappa_lista::ini_beolvas;
use crate::{lekerdezesi_hiba, ut_betoltes, Hiba};

/// Egy `.picasa.ini` `[.album:<token>]` szakaszából kiolvasott definíció.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexAlbumDefinicio {
    pub token: String,
    pub nev: Option<String>,
}

/// A PicasaPy módjára, tagság előtt az indexben tárolt üres album mezői.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IndexUresAlbum {
    pub token: String,
    pub mappa: PathBuf,
    pub nev: Option<String>,
    pub datum: String,
    pub hely: String,
    pub leiras: String,
    pub zene_be: bool,
    pub zene: String,
}

/// Egy kép albumlista-építéshez szükséges, indexből és `.picasa.ini`-ből kiolvasott adatai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexAlbumFotoAdat {
    pub ut: PathBuf,
    pub modositva_ns: u128,
    pub felvetel_mp: Option<i64>,
    pub kezi_datum_mp: Option<i64>,
    pub csillagos: bool,
    /// Rejtett kép: az albumnak tagja és beleszámít a képszámába, de a rácsban nem látszik.
    pub rejtett: bool,
    pub album_tokenek: Vec<String>,
    pub albumorder: Option<String>,
}

/// Egy mappa albumdefiníciói és képei, a rejtett mappák és az egyenként rejtett képek adataival együtt.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IndexAlbumMappaAdat {
    pub albumok: Vec<IndexAlbumDefinicio>,
    pub fotok: Vec<IndexAlbumFotoAdat>,
}

struct IndexKepSor {
    ut: PathBuf,
    mtime_ns: i128,
    felvetel_mp: Option<i64>,
    kezi_datum_mp: Option<i64>,
    csillagos: bool,
    rejtett: bool,
    albumorder: Option<String>,
}

type MappankentOlvasottKepek = HashMap<PathBuf, Vec<IndexKepSor>>;
type IndexKepekSorrendben = (MappankentOlvasottKepek, Vec<PathBuf>);

fn ini_album_definiciok(dokumentum: Option<&IniDocument>) -> Vec<IndexAlbumDefinicio> {
    let Some(dokumentum) = dokumentum else {
        return Vec::new();
    };
    ini_albumok(dokumentum)
        .map(|album| IndexAlbumDefinicio {
            token: album.token.to_owned(),
            nev: album.name.map(str::to_owned),
        })
        .collect()
}

pub(crate) fn ures_albumot_ment(
    kapcsolat: &mut Connection,
    album: &IndexUresAlbum,
) -> Result<bool, Hiba> {
    // A már meglévő üres album frissítése a PicasaPy `_update_empty_album`
    // módjára csak a sorát írja: akkor is sikerül, ha a mappája nincs az
    // indexben vagy a lemezen (#1038). Új albumra a régi őr áll.
    let letezik = kapcsolat
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM local_empty_albums WHERE token = ?1)",
            [&album.token],
            |sor| sor.get::<_, bool>(0),
        )
        .map_err(lekerdezesi_hiba)?;
    // A lemezről már törölt mappába nem mentünk albumot, akkor sem, ha az
    // indexben még szerepel (PicasaPy `is_dir` vizsgálat, #687).
    if !letezik && !album.mappa.is_dir() {
        return Ok(false);
    }
    let mappa_szal = album.mappa.to_string_lossy();
    let tx = kapcsolat
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(lekerdezesi_hiba)?;
    let indexelt = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM mappak WHERE ut = ?1)",
            [crate::ut_bajtok(&album.mappa)],
            |sor| sor.get::<_, bool>(0),
        )
        .map_err(lekerdezesi_hiba)?;
    if !letezik && !indexelt {
        return Ok(false);
    }
    // a meglévő sor helyben frissül, törlés nélkül: nem veszhet el (#1038)
    tx.execute(
        "INSERT INTO local_empty_albums
         (token, folder_path, name, date, location, description, use_music, music_file)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT(token) DO UPDATE SET
             folder_path=excluded.folder_path, name=excluded.name, date=excluded.date,
             location=excluded.location, description=excluded.description,
             use_music=excluded.use_music, music_file=excluded.music_file",
        params![
            album.token,
            mappa_szal.as_ref(),
            album.nev,
            album.datum,
            album.hely,
            album.leiras,
            album.zene_be,
            album.zene,
        ],
    )
    .map_err(lekerdezesi_hiba)?;
    tx.commit().map_err(lekerdezesi_hiba)?;
    Ok(true)
}

/// Az indexben tárolt üres albumok minden mezője, a mentés sorrendjében.
pub(crate) fn ures_albumok(kapcsolat: &Connection) -> Result<Vec<IndexUresAlbum>, Hiba> {
    let mut statement = kapcsolat
        .prepare(
            "SELECT token, folder_path, name, date, location, description, use_music, music_file
             FROM local_empty_albums ORDER BY rowid",
        )
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| {
            Ok(IndexUresAlbum {
                token: sor.get(0)?,
                mappa: PathBuf::from(sor.get::<_, String>(1)?),
                nev: sor.get(2)?,
                datum: sor.get(3)?,
                hely: sor.get(4)?,
                leiras: sor.get(5)?,
                zene_be: sor.get(6)?,
                zene: sor.get(7)?,
            })
        })
        .map_err(lekerdezesi_hiba)?;
    sorok
        .collect::<Result<Vec<_>, _>>()
        .map_err(lekerdezesi_hiba)
}

/// A tagot kapott, eddig üres album indexbeli rekordjának törlése.
pub(crate) fn ures_albumot_torol(kapcsolat: &Connection, token: &str) -> Result<(), Hiba> {
    kapcsolat
        .execute("DELETE FROM local_empty_albums WHERE token = ?1", [token])
        .map_err(lekerdezesi_hiba)?;
    Ok(())
}

/// A félretett index üres albumai, ha olvashatók: ezek máshol
/// nincsenek meg, ezért az új indexbe átkerülnek (#687).
/// Olvashatatlan régi indexnél üres lista jön vissza, hiba nélkül.
pub(crate) fn atvett_ures_albumok(
    fajl: &Path,
    kapcsolat: Option<&Connection>,
) -> Vec<IndexUresAlbum> {
    if let Some(kapcsolat) = kapcsolat {
        return ures_albumok(kapcsolat).unwrap_or_default();
    }
    let nyitott = Connection::open_with_flags(
        fajl,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    );
    nyitott
        .ok()
        .and_then(|kapcsolat| ures_albumok(&kapcsolat).ok())
        .unwrap_or_default()
}

/// Az átvett üres albumok beírása az új indexbe. A már meglévő token
/// sora marad, hiba mellett is megnyílik az index.
pub(crate) fn ures_albumokat_atvesz(kapcsolat: &Connection, albumok: &[IndexUresAlbum]) {
    for album in albumok {
        let _ = kapcsolat.execute(
            "INSERT OR IGNORE INTO local_empty_albums
             (token, folder_path, name, date, location, description, use_music, music_file)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                album.token,
                album.mappa.to_string_lossy().as_ref(),
                album.nev,
                album.datum,
                album.hely,
                album.leiras,
                album.zene_be,
                album.zene,
            ],
        );
    }
}

fn helyi_ures_album_definiciok(
    kapcsolat: &Connection,
) -> Result<HashMap<String, Vec<IndexAlbumDefinicio>>, Hiba> {
    let mut statement = kapcsolat
        .prepare("SELECT folder_path, token, name FROM local_empty_albums ORDER BY rowid")
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| {
            Ok((
                sor.get::<_, String>(0)?,
                IndexAlbumDefinicio {
                    token: sor.get(1)?,
                    nev: sor.get(2)?,
                },
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    let mut albumok = HashMap::new();
    for sor in sorok {
        let (mappa, album) = sor.map_err(lekerdezesi_hiba)?;
        albumok.entry(mappa).or_insert_with(Vec::new).push(album);
    }
    Ok(albumok)
}

fn ini_kep_albumok(
    dokumentum: Option<&IniDocument>,
    kep_ut: &Path,
) -> (Option<bool>, Option<bool>, Vec<String>, Option<String>) {
    let Some(dokumentum) = dokumentum else {
        return (None, None, Vec::new(), None);
    };
    let nev = kep_ut
        .file_name()
        .unwrap_or(kep_ut.as_os_str())
        .to_string_lossy();
    let mezok = photo_fields(dokumentum, &nev);
    let albumorder = dokumentum
        .section(&nev)
        .and_then(|szakasz| szakasz.get("albumorder"))
        .map(str::to_owned);
    let tokenek = mezok.album_refs.into_iter().map(str::to_owned).collect();
    (Some(mezok.hidden), Some(mezok.star), tokenek, albumorder)
}

/// Az összes indexelt mappa képei, a rejtett mappák és az egyenként rejtett képekkel együtt.
fn mappak_kepei(kapcsolat: &Connection) -> Result<IndexKepekSorrendben, Hiba> {
    let mut statement = kapcsolat
        .prepare(
            "SELECT k.ut, k.mappa, k.mtime_ns,
                    CAST(strftime('%s', k.taken_at, 'utc') AS INTEGER),
                    CAST(strftime('%s', k.taken_at_override, 'utc') AS INTEGER),
                    k.star,
                    k.hidden,
                    s.albumorder
             FROM kepek AS k
             LEFT JOIN kep_albumsorrend AS s ON s.ut = k.ut
             ORDER BY k.id",
        )
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| {
            Ok((
                sor.get::<_, Vec<u8>>(0)?,
                sor.get::<_, Vec<u8>>(1)?,
                sor.get::<_, i64>(2)?,
                sor.get::<_, Option<i64>>(3)?,
                sor.get::<_, Option<i64>>(4)?,
                sor.get::<_, i64>(5)?,
                sor.get::<_, i64>(6)?,
                sor.get::<_, Option<String>>(7)?,
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    let mut mappankent: HashMap<PathBuf, Vec<IndexKepSor>> = HashMap::new();
    let mut index_sorrend = Vec::new();
    for sor in sorok {
        let (ut_b, mappa_b, mtime_ns, felvetel_mp, kezi_datum_mp, star, hidden, albumorder) =
            sor.map_err(lekerdezesi_hiba)?;
        let mappa = ut_betoltes(&mappa_b)?;
        let ut = ut_betoltes(&ut_b)?;
        index_sorrend.push(ut.clone());
        mappankent.entry(mappa).or_default().push(IndexKepSor {
            ut,
            mtime_ns: i128::from(mtime_ns),
            felvetel_mp,
            kezi_datum_mp,
            csillagos: star != 0,
            rejtett: hidden != 0,
            albumorder,
        });
    }
    Ok((mappankent, index_sorrend))
}

pub(crate) fn album_mappa_adatok(
    kapcsolat: &Connection,
    mappak: &[Mappa],
) -> Result<Vec<IndexAlbumMappaAdat>, Hiba> {
    album_mappa_adatok_es_index_sorrend(kapcsolat, mappak).map(|(adatok, _)| adatok)
}

pub(crate) fn album_mappa_adatok_es_index_sorrend(
    kapcsolat: &Connection,
    mappak: &[Mappa],
) -> Result<(Vec<IndexAlbumMappaAdat>, Vec<PathBuf>), Hiba> {
    let (mut kepek, index_sorrend) = mappak_kepei(kapcsolat)?;
    let mut helyi_albumok = helyi_ures_album_definiciok(kapcsolat)?;
    // a korábbi albumtagság és albumnevek az indexből, elérhetetlen mappához (#1021)
    let mut tarolt_tokenek: HashMap<PathBuf, Vec<String>> = HashMap::new();
    let mut tarolt_nevek: HashMap<String, Option<String>> = HashMap::new();
    for (ut_bajtok, token, nev) in crate::albumdatum::AlbumDefiniciok::tarolt_tagsag(kapcsolat)? {
        if let Ok(ut) = ut_betoltes(&ut_bajtok) {
            tarolt_tokenek.entry(ut).or_default().push(token.clone());
            tarolt_nevek.insert(token, nev);
        }
    }
    let mut eredmeny = Vec::new();
    for mappa in mappak {
        let ini = ini_beolvas(&mappa.ut);
        let doc = ini.dokumentum.as_ref();
        // elérhetetlen mappa albumai nem lesznek üresek: a definíció és a tagság az
        // indexből jön, amíg az ini újra olvasható nem lesz (#1021)
        let ini_elerhetetlen =
            doc.is_none() && (!mappa.ut.is_dir() || pr_scan::ures_vagy_olvashatatlan(&mappa.ut));
        let mut albumok = ini_album_definiciok(doc);
        if ini_elerhetetlen {
            let mut tokenek: Vec<String> = mappa
                .fotok
                .iter()
                .filter_map(|foto| tarolt_tokenek.get(&foto.ut))
                .flatten()
                .cloned()
                .collect();
            tokenek.sort();
            tokenek.dedup();
            albumok.extend(tokenek.into_iter().map(|token| IndexAlbumDefinicio {
                nev: tarolt_nevek.get(&token).cloned().flatten(),
                token,
            }));
        }
        albumok.extend(
            helyi_albumok
                .remove(mappa.ut.to_string_lossy().as_ref())
                .unwrap_or_default(),
        );
        let fotok = kepek
            .remove(&mappa.ut)
            .unwrap_or_default()
            .into_iter()
            .map(|kep| {
                let (_, _, ini_tokenek, ini_albumorder) = ini_kep_albumok(doc, &kep.ut);
                let album_tokenek = if ini_elerhetetlen {
                    tarolt_tokenek.get(&kep.ut).cloned().unwrap_or_default()
                } else {
                    ini_tokenek
                };
                // a kézi albumsorrend is az indexből él tovább elérhetetlen ini esetén
                let albumorder = if ini_elerhetetlen {
                    kep.albumorder.clone()
                } else {
                    ini_albumorder
                };
                IndexAlbumFotoAdat {
                    ut: kep.ut,
                    modositva_ns: u128::try_from(kep.mtime_ns).unwrap_or(0),
                    felvetel_mp: kep.felvetel_mp,
                    kezi_datum_mp: kep.kezi_datum_mp,
                    csillagos: kep.csillagos,
                    rejtett: kep.rejtett,
                    album_tokenek,
                    albumorder,
                }
            })
            .collect();
        eredmeny.push(IndexAlbumMappaAdat { albumok, fotok });
    }
    // A helyi üres album mappától függetlenül megjelenik: a mappa
    // átnevezése vagy áthelyezése után, a könyvtárból kikerült mappával is
    // marad a bal hasábban (PicasaPy `index/albums.py` `albums_in_index`,
    // #687). A maradék sorok külön, kép nélküli csoportban mennek ki.
    let mut maradek: Vec<IndexAlbumDefinicio> = helyi_albumok.into_values().flatten().collect();
    if !maradek.is_empty() {
        maradek.sort_by(|bal, jobb| bal.token.cmp(&jobb.token));
        eredmeny.push(IndexAlbumMappaAdat {
            albumok: maradek,
            fotok: Vec::new(),
        });
    }
    Ok((eredmeny, index_sorrend))
}

/// Tartalék beolvasás index nélkül, közvetlenül a bejárási mappákból és `.picasa.ini`-kből.
pub fn album_mappa_adatok_mappakbol(mappak: &[Mappa]) -> Vec<IndexAlbumMappaAdat> {
    let mut eredmeny = Vec::new();
    for mappa in mappak {
        let ini = ini_beolvas(&mappa.ut);
        let doc = ini.dokumentum.as_ref();
        let albumok = ini_album_definiciok(doc);
        let fotok = mappa
            .fotok
            .iter()
            .filter(|foto| foto.fajta().is_some())
            .map(|foto| {
                let (rejtett, csillag, album_tokenek, albumorder) = ini_kep_albumok(doc, &foto.ut);
                IndexAlbumFotoAdat {
                    ut: foto.ut.clone(),
                    modositva_ns: u128::try_from(foto.mtime_ns).unwrap_or(0),
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: csillag.unwrap_or(false),
                    rejtett: rejtett.unwrap_or(false),
                    album_tokenek,
                    albumorder,
                }
            })
            .collect();
        eredmeny.push(IndexAlbumMappaAdat { albumok, fotok });
    }
    eredmeny
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::Index;
    use pr_scan::Foto;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TESZT_SZAMLALO: AtomicU64 = AtomicU64::new(0);

    struct TesztGyoker(PathBuf);

    impl TesztGyoker {
        fn uj() -> Result<Self, String> {
            let az = TESZT_SZAMLALO.fetch_add(1, Ordering::Relaxed);
            let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(2)
                .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
                .join(".tmp")
                .join(format!("pr-index-albumok-{}-{az}", std::process::id()));
            if gyoker.exists() {
                fs::remove_dir_all(&gyoker).map_err(|h| h.to_string())?;
            }
            fs::create_dir_all(&gyoker).map_err(|h| h.to_string())?;
            Ok(Self(gyoker))
        }
    }

    impl Drop for TesztGyoker {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_ket_olvasas_a_rejtett_mappat_kihagyja_a_rejtett_kepet_megjeloli() -> Result<(), String> {
        let gyoker = TesztGyoker::uj()?;
        let alfa = gyoker.0.join("01-Alfa");
        let rejtett = gyoker.0.join("02-Rejtett");
        fs::create_dir_all(&alfa).map_err(|h| h.to_string())?;
        fs::create_dir_all(&rejtett).map_err(|h| h.to_string())?;

        let a1 = alfa.join("a1.jpg");
        let a2 = alfa.join("a2.jpg");
        let r1 = rejtett.join("r1.jpg");
        for fajl in [&a1, &a2, &r1] {
            fs::write(fajl, b"ures-kep").map_err(|h| h.to_string())?;
        }
        let a2_ut = a2.clone();
        let r1_ut = r1.clone();
        fs::write(
            alfa.join(".picasa.ini"),
            "[.album:nyar]\nname=Nyár\ntoken=nyar\n\
             [a1.jpg]\nstar=yes\nalbums=nyar\nalbumorder=nyar:1.5\n\
             [a2.jpg]\nhidden=yes\nalbums=nyar\n",
        )
        .map_err(|h| h.to_string())?;
        fs::write(
            rejtett.join(".picasa.ini"),
            "[Picasa]\nP2category=Hidden Folders\n\
             [.album:titkos]\nname=Titkos\ntoken=titkos\n\
             [r1.jpg]\nstar=yes\nalbums=titkos\n",
        )
        .map_err(|h| h.to_string())?;

        let mappak = vec![
            Mappa {
                ut: alfa,
                nev: "01-Alfa".to_string(),
                fotok: vec![
                    Foto {
                        ut: a1.clone(),
                        meret: 8,
                        mtime_ns: 1_700_000_000_000_000_000,
                    },
                    Foto {
                        ut: a2,
                        meret: 8,
                        mtime_ns: 1_700_000_000_000_000_000,
                    },
                ],
            },
            Mappa {
                ut: rejtett,
                nev: "02-Rejtett".to_string(),
                fotok: vec![Foto {
                    ut: r1,
                    meret: 8,
                    mtime_ns: 1_700_000_000_000_000_000,
                }],
            },
        ];

        let mut index =
            Index::megnyit(&gyoker.0.join("index.sqlite")).map_err(|h| h.to_string())?;
        index.frissit(&mappak).map_err(|h| h.to_string())?;

        let indexelt = index
            .album_mappa_adatok(&mappak)
            .map_err(|h| h.to_string())?;
        let tartalek = album_mappa_adatok_mappakbol(&mappak);

        assert_eq!(indexelt.len(), 2);
        assert_eq!(indexelt, tartalek);
        assert_eq!(
            indexelt[1].albumok,
            vec![IndexAlbumDefinicio {
                token: "titkos".to_string(),
                nev: Some("Titkos".to_string()),
            }]
        );
        let titkos = ["titkos".to_string()];
        let rejtett_kepek: Vec<_> = indexelt[1]
            .fotok
            .iter()
            .map(|foto| {
                (
                    &foto.ut,
                    foto.rejtett,
                    foto.csillagos,
                    foto.album_tokenek.as_slice(),
                )
            })
            .collect();
        assert_eq!(
            rejtett_kepek,
            [(&r1_ut, false, true, &titkos[..])],
            "a rejtett mappa képe is bekerül az albumadatba"
        );
        assert_eq!(
            indexelt[0].albumok,
            vec![IndexAlbumDefinicio {
                token: "nyar".to_string(),
                nev: Some("Nyár".to_string()),
            }]
        );
        let jelolesek: Vec<_> = indexelt[0]
            .fotok
            .iter()
            .map(|foto| (&foto.ut, foto.rejtett, foto.album_tokenek.as_slice()))
            .collect();
        let nyar = ["nyar".to_string()];
        assert_eq!(
            jelolesek,
            [(&a1, false, &nyar[..]), (&a2_ut, true, &nyar[..])],
            "a rejtett kép is tag, megjelölve"
        );
        assert!(indexelt[0].fotok[0].csillagos);
        assert_eq!(indexelt[0].fotok[0].album_tokenek, vec!["nyar".to_string()]);
        assert_eq!(indexelt[0].fotok[0].albumorder.as_deref(), Some("nyar:1.5"));
        Ok(())
    }

    fn ures_album(token: &str, mappa: PathBuf) -> IndexUresAlbum {
        IndexUresAlbum {
            token: token.to_string(),
            mappa,
            nev: Some("Üres".to_string()),
            datum: "2024-07-05".to_string(),
            hely: "Budapest".to_string(),
            leiras: "Leírás".to_string(),
            zene_be: true,
            zene: "zene/dal.mp3".to_string(),
        }
    }

    fn index_mappaval(gyoker: &Path) -> Result<(Index, PathBuf), String> {
        let mappa = gyoker.join("01-Alfa");
        fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
        let mut index = Index::megnyit(&gyoker.join("index.sqlite")).map_err(|h| h.to_string())?;
        index
            .frissit(&[Mappa {
                ut: mappa.clone(),
                nev: "01-Alfa".to_string(),
                fotok: Vec::new(),
            }])
            .map_err(|h| h.to_string())?;
        Ok((index, mappa))
    }

    #[test]
    fn az_ures_album_mappa_nelkul_is_listazodik_ujrainditas_utan_is() -> Result<(), String> {
        let gyoker = TesztGyoker::uj()?;
        let (mut index, mappa) = index_mappaval(&gyoker.0)?;
        assert!(index
            .ures_albumot_ment(&ures_album("ures1", mappa.clone()))
            .map_err(|h| h.to_string())?);
        // A mappa átnevezve és a könyvtárból kivéve: a bejárás már nem
        // hozza, az album sora mégis megmarad (#687).
        let atnevezett = gyoker.0.join("02-Atnevezett");
        fs::rename(&mappa, &atnevezett).map_err(|h| h.to_string())?;
        let tokenek = |index: &Index, mappak: &[Mappa]| -> Result<Vec<String>, String> {
            Ok(index
                .album_mappa_adatok(mappak)
                .map_err(|h| h.to_string())?
                .iter()
                .flat_map(|adat| &adat.albumok)
                .map(|album| album.token.clone())
                .collect())
        };
        assert_eq!(tokenek(&index, &[])?, ["ures1"]);
        // Áthelyezés után másik gyökér alatt, majd onnan törölve is megmarad,
        // akkor is, ha a könyvtár teljesen kiürült (#687).
        let masik = gyoker.0.join("masik");
        fs::create_dir_all(&masik).map_err(|h| h.to_string())?;
        let athelyezett = masik.join("02-Atnevezett");
        fs::rename(&atnevezett, &athelyezett).map_err(|h| h.to_string())?;
        let masik_mappa = Mappa {
            ut: masik,
            nev: "masik".to_string(),
            fotok: Vec::new(),
        };
        assert_eq!(tokenek(&index, &[masik_mappa])?, ["ures1"]);
        fs::remove_dir_all(&athelyezett).map_err(|h| h.to_string())?;
        assert_eq!(tokenek(&index, &[])?, ["ures1"]);
        // Újraindítás után, kattintás nélkül is megvan a hasábban.
        drop(index);
        let index = Index::megnyit(&gyoker.0.join("index.sqlite")).map_err(|h| h.to_string())?;
        let adatok = index.album_mappa_adatok(&[]).map_err(|h| h.to_string())?;
        let nevek: Vec<Option<&str>> = adatok
            .iter()
            .flat_map(|adat| &adat.albumok)
            .map(|album| album.nev.as_deref())
            .collect();
        assert_eq!(nevek, [Some("Üres")]);
        Ok(())
    }

    #[test]
    fn a_tagot_kapott_ures_album_torolheto_az_indexbol() -> Result<(), String> {
        let gyoker = TesztGyoker::uj()?;
        let (mut index, mappa) = index_mappaval(&gyoker.0)?;
        for token in ["ures1", "ures2"] {
            assert!(index
                .ures_albumot_ment(&ures_album(token, mappa.clone()))
                .map_err(|h| h.to_string())?);
        }
        index
            .ures_albumot_torol("ures1")
            .map_err(|h| h.to_string())?;
        assert_eq!(
            index.ures_albumok().map_err(|h| h.to_string())?,
            [ures_album("ures2", mappa)]
        );
        Ok(())
    }

    #[test]
    fn a_lemezen_mar_nem_letezo_mappaba_nem_mentunk_albumot() -> Result<(), String> {
        let gyoker = TesztGyoker::uj()?;
        let (mut index, mappa) = index_mappaval(&gyoker.0)?;
        // A mappa az indexben még szerepel, a lemezről viszont eltűnt.
        fs::remove_dir_all(&mappa).map_err(|h| h.to_string())?;
        assert!(!index
            .ures_albumot_ment(&ures_album("ures1", mappa))
            .map_err(|h| h.to_string())?);
        assert!(index.ures_albumok().map_err(|h| h.to_string())?.is_empty());
        Ok(())
    }

    #[test]
    fn ismeretlen_sema_cserejekor_az_ures_album_atkerul_az_uj_indexbe() -> Result<(), String> {
        let gyoker = TesztGyoker::uj()?;
        let (mut index, mappa) = index_mappaval(&gyoker.0)?;
        assert!(index
            .ures_albumot_ment(&ures_album("ures1", mappa.clone()))
            .map_err(|h| h.to_string())?);
        drop(index);
        // Ismeretlen séma: az index félreteszi magát, az üres album
        // viszont máshol nincs meg, ezért átkerül az új indexbe (#687).
        let kapcsolat =
            Connection::open(gyoker.0.join("index.sqlite")).map_err(|h| h.to_string())?;
        kapcsolat
            .pragma_update(None, "user_version", 3)
            .map_err(|h| h.to_string())?;
        drop(kapcsolat);
        let index = Index::megnyit(&gyoker.0.join("index.sqlite")).map_err(|h| h.to_string())?;
        // a dátum, a hely, a leírás és a zene is megmarad (#687)
        let albumok = index.ures_albumok().map_err(|h| h.to_string())?;
        assert_eq!(albumok, [ures_album("ures1", mappa)]);
        Ok(())
    }

    #[test]
    fn serult_szerkezet_cserejekor_az_ures_album_atkerul_az_uj_indexbe() -> Result<(), String> {
        let gyoker = TesztGyoker::uj()?;
        let (mut index, mappa) = index_mappaval(&gyoker.0)?;
        assert!(index
            .ures_albumot_ment(&ures_album("ures1", mappa.clone()))
            .map_err(|h| h.to_string())?);
        drop(index);
        // Sérült szerkezet: egy kötelező tábla hiányzik, az index félreteszi magát,
        // az üres album táblája viszont olvasható, ezért az album átkerül (#687).
        let kapcsolat =
            Connection::open(gyoker.0.join("index.sqlite")).map_err(|h| h.to_string())?;
        kapcsolat
            .execute_batch("DROP TABLE mappak")
            .map_err(|h| h.to_string())?;
        drop(kapcsolat);
        let index = Index::megnyit(&gyoker.0.join("index.sqlite")).map_err(|h| h.to_string())?;
        // a dátum, a hely, a leírás és a zene is megmarad (#687)
        let albumok = index.ures_albumok().map_err(|h| h.to_string())?;
        assert_eq!(albumok, [ures_album("ures1", mappa)]);
        Ok(())
    }

    /// Lecsatolt mappa ini-adatai és albumtagsága nem nullázódik (#1021).
    #[test]
    fn a_lecsatolt_mappa_ini_adatai_es_albumtagsaga_megmarad() -> Result<(), String> {
        let gyoker = TesztGyoker::uj()?;
        let mappa = gyoker.0.join("kulso");
        fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
        let kep = mappa.join("a1.jpg");
        fs::write(&kep, b"ures-kep").map_err(|h| h.to_string())?;
        fs::write(
            mappa.join(".picasa.ini"),
            "[.album:nyar]\nname=Nyár\n[a1.jpg]\nstar=yes\nhidden=yes\nalbums=nyar\nalbumorder=nyar:1.5\n",
        )
        .map_err(|h| h.to_string())?;
        let mappak = vec![Mappa {
            ut: mappa.clone(),
            nev: "kulso".to_string(),
            fotok: vec![Foto {
                ut: kep.clone(),
                meret: 8,
                mtime_ns: 1_700_000_000_000_000_000,
            }],
        }];
        let index_ut = gyoker.0.join("index.sqlite");
        let mut index = Index::megnyit(&index_ut).map_err(|h| h.to_string())?;
        index.frissit(&mappak).map_err(|h| h.to_string())?;
        // lecsatolás: üres csatolási pont marad, a megtartott lista frissül újra
        fs::rename(&mappa, gyoker.0.join("kulso-el")).map_err(|h| h.to_string())?;
        fs::create_dir(&mappa).map_err(|h| h.to_string())?;
        index.frissit(&mappak).map_err(|h| h.to_string())?;
        let csillagos = index.csillagos_kepek().map_err(|h| h.to_string())?;
        assert_eq!(csillagos, [kep], "a csillag elveszett");
        let adatok = index
            .album_mappa_adatok(&mappak)
            .map_err(|h| h.to_string())?;
        assert_eq!(
            adatok[0].albumok,
            vec![IndexAlbumDefinicio {
                token: "nyar".into(),
                nev: Some("Nyár".into()),
            }],
            "az albumdefiníció elveszett"
        );
        assert!(adatok[0].fotok[0].csillagos, "a csillag jelölése elveszett");
        assert!(adatok[0].fotok[0].rejtett, "a rejtettség elveszett");
        assert_eq!(
            adatok[0].fotok[0].album_tokenek,
            ["nyar".to_string()],
            "az albumtagság elveszett"
        );
        assert_eq!(
            adatok[0].fotok[0].albumorder.as_deref(),
            Some("nyar:1.5"),
            "a kézi albumsorrend elveszett"
        );
        Ok(())
    }
}
