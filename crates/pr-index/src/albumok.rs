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
#[derive(Debug, Clone, PartialEq, Eq)]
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
    if !indexelt {
        return Ok(false);
    }
    tx.execute(
        "INSERT INTO local_empty_albums
         (token, folder_path, name, date, location, description, use_music, music_file)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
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
                    k.hidden
             FROM kepek AS k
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
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    let mut mappankent: HashMap<PathBuf, Vec<IndexKepSor>> = HashMap::new();
    let mut index_sorrend = Vec::new();
    for sor in sorok {
        let (ut_b, mappa_b, mtime_ns, felvetel_mp, kezi_datum_mp, star, hidden) =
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
    let mut eredmeny = Vec::new();
    for mappa in mappak {
        let ini = ini_beolvas(&mappa.ut);
        let doc = ini.dokumentum.as_ref();
        let mut albumok = ini_album_definiciok(doc);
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
                let (_, _, album_tokenek, albumorder) = ini_kep_albumok(doc, &kep.ut);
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
}
