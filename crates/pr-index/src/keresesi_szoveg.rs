use std::collections::HashSet;

use rusqlite::{params, params_from_iter, Connection};

use crate::{kep_lista, lekerdezesi_hiba, szin_gyorsitar, ut_bajtok, ut_betoltes, Hiba, KepSor};

mod kep_szovege;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct KeresesiSzo {
    pub(super) szoveg: String,
    pub(super) kizart: bool,
}

pub(super) fn normalizal_keresest(kereses: &str) -> Vec<KeresesiSzo> {
    let mut tisztitott = kereses.to_lowercase();
    tisztitott = tisztitott.trim_matches(szeli_elvalaszto).to_string();
    for elotag in ["tag:", "címke:"] {
        if tisztitott.starts_with(elotag) {
            tisztitott = tisztitott[elotag.len()..]
                .trim_matches(szeli_elvalaszto)
                .to_string();
            break;
        }
    }

    let karakterek = tisztitott.chars().collect::<Vec<_>>();
    let mut szavak = Vec::new();
    let mut aktualis = String::new();
    let mut kizart = false;
    for (index, karakter) in karakterek.iter().copied().enumerate() {
        if keresesi_szo_karakter(karakter) {
            aktualis.push(karakter);
            continue;
        }
        if !aktualis.is_empty() {
            szavak.push(KeresesiSzo {
                szoveg: std::mem::take(&mut aktualis),
                kizart,
            });
        }
        kizart = karakter == '-'
            && karakterek
                .get(index + 1)
                .is_some_and(|kovetkezo| keresesi_szo_karakter(*kovetkezo));
    }
    if !aktualis.is_empty() {
        szavak.push(KeresesiSzo {
            szoveg: aktualis,
            kizart,
        });
    }
    szavak
}

pub(super) fn cimke_csak(kereses: &str) -> bool {
    kereses
        .trim_matches(szeli_elvalaszto)
        .to_lowercase()
        .starts_with("tag:")
}

pub(super) fn ismert_szintoken(szo: &str) -> bool {
    kanonikus_szintoken(szo).is_some()
}

fn kanonikus_szintoken(szo: &str) -> Option<&'static str> {
    let szin = ["color:", "szín:", "szin:"]
        .iter()
        .find_map(|elotag| szo.strip_prefix(*elotag))?;
    Some(match szin {
        "red" | "piros" | "vörös" => "red",
        "orange" | "narancs" | "narancssárga" => "orange",
        "yellow" | "sárga" => "yellow",
        "green" | "zöld" => "green",
        "blue" | "kék" => "blue",
        "purple" | "lila" | "bíbor" => "purple",
        "pink" | "rózsaszín" => "pink",
        "black" | "fekete" => "black",
        "white" | "fehér" => "white",
        "gray" | "szürke" => "gray",
        _ => return None,
    })
}

pub(super) fn szin_token_van(kereses: &str) -> bool {
    normalizal_keresest(kereses)
        .iter()
        .any(|szo| !szo.kizart && ismert_szintoken(&szo.szoveg))
}

/// A kizárt (`-color:...`) szó a PicasaPy szerint szöveges kizárás marad.
fn szinek_kivalasztasa(szavak: Vec<KeresesiSzo>) -> (Vec<String>, Vec<KeresesiSzo>) {
    let mut szinek = Vec::new();
    let mut szoveges = Vec::new();
    for szo in szavak {
        let szin = if szo.kizart {
            None
        } else {
            kanonikus_szintoken(&szo.szoveg)
        };
        let Some(szin) = szin else {
            szoveges.push(szo);
            continue;
        };
        if !szinek.iter().any(|regi| regi == szin) {
            szinek.push(szin.to_string());
        }
    }
    (szinek, szoveges)
}

fn keresesi_szo_karakter(karakter: char) -> bool {
    karakter == ':' || !karakter.is_ascii() || karakter.is_ascii_alphanumeric()
}

fn szeli_elvalaszto(karakter: char) -> bool {
    matches!(karakter, ' ' | ',' | '.' | '/' | '\\')
}

/// A szerző és a szerzői jog kereső szavai, ahogy a PicasaPy: elválasztó jelek mentén
/// szavakra bontva, kisbetűsen, az egy jegyű tizedes számot elhagyva.
pub(crate) fn keresesi_szavak(ertek: Option<&str>) -> Option<String> {
    let szavak = ertek?
        .split(|jel: char| !jel.is_alphanumeric())
        .filter(|szo| !szo.is_empty())
        .filter(|szo| !(szo.chars().count() == 1 && szo.chars().all(tizedes_jegy)))
        .map(pr_scan::casefold)
        .collect::<Vec<_>>()
        .join(" ");
    (!szavak.is_empty()).then_some(szavak)
}

/// A tizedes számjegyek blokkjai alsó és felső határral, ahogy a PicasaPy számjegyei:
/// a ² és a ½ nem tizedes számjegy, ezért keresőszó marad.
fn tizedes_jegy(jel: char) -> bool {
    const BLOKKOK: &str = "09\u{660}\u{669}\u{6f0}\u{6f9}\u{7c0}\u{7c9}\u{966}\u{96f}\u{9e6}\u{9ef}\u{a66}\u{a6f}\u{ae6}\u{aef}\u{b66}\u{b6f}\u{be6}\u{bef}\u{c66}\u{c6f}\u{ce6}\u{cef}\u{d66}\u{d6f}\u{de6}\u{def}\u{e50}\u{e59}\u{ed0}\u{ed9}\u{f20}\u{f29}\u{1040}\u{1049}\u{1090}\u{1099}\u{17e0}\u{17e9}\u{1810}\u{1819}\u{1946}\u{194f}\u{19d0}\u{19d9}\u{1a80}\u{1a89}\u{1a90}\u{1a99}\u{1b50}\u{1b59}\u{1bb0}\u{1bb9}\u{1c40}\u{1c49}\u{1c50}\u{1c59}\u{a620}\u{a629}\u{a8d0}\u{a8d9}\u{a900}\u{a909}\u{a9d0}\u{a9d9}\u{a9f0}\u{a9f9}\u{aa50}\u{aa59}\u{abf0}\u{abf9}\u{ff10}\u{ff19}";
    let jelek: Vec<char> = BLOKKOK.chars().collect();
    jelek.chunks(2).any(|par| (par[0]..=par[1]).contains(&jel))
}

pub(super) fn keres(kapcsolat: &Connection, kereses: &str) -> Result<Vec<KepSor>, Hiba> {
    let szavak = normalizal_keresest(kereses);
    if szavak.is_empty() {
        return Ok(Vec::new());
    }
    let (szinek, szavak) = szinek_kivalasztasa(szavak);

    let csak_cimke = cimke_csak(kereses);
    let mut pozitiv_szavak = HashSet::new();
    let pozitiv = szavak
        .iter()
        .filter(|szo| !szo.kizart)
        .filter(|szo| pozitiv_szavak.insert(szo.szoveg.clone()))
        .cloned()
        .collect::<Vec<_>>();
    let mut kizart_szavak = HashSet::new();
    let kizart = szavak
        .iter()
        .filter(|szo| szo.kizart)
        .filter(|szo| kizart_szavak.insert(szo.szoveg.clone()))
        .cloned()
        .collect::<Vec<_>>();
    let mut kepek = Vec::new();
    let mut szerepelt = HashSet::new();

    if pozitiv.is_empty() {
        kep_lista(
            kapcsolat,
            "SELECT ut, mappa, meret, mtime_ns FROM kepek",
            [],
        )?
        .into_iter()
        .for_each(|kep| kep_egyedive_fuz(&mut kepek, &mut szerepelt, kep));
    } else if csak_cimke {
        // a tag: előtag csak a címke mezőkre szűkít, ahogy a PicasaPy
        fts_kep_lista(kapcsolat, &kulcsszo_fts_kereses(&pozitiv))?
            .into_iter()
            .for_each(|kep| kep_egyedive_fuz(&mut kepek, &mut szerepelt, kep));
    } else {
        let fts_kereses = fts_prefix_kereses(&pozitiv);
        fts_kep_lista(kapcsolat, &fts_kereses)?
            .into_iter()
            .for_each(|kep| kep_egyedive_fuz(&mut kepek, &mut szerepelt, kep));

        let mappak = mappak_keresese(kapcsolat, &pozitiv, true)?;
        for mappa in mappak {
            kep_lista(
                kapcsolat,
                "SELECT ut, mappa, meret, mtime_ns FROM kepek WHERE mappa = ?1",
                params![mappa],
            )?
            .into_iter()
            .for_each(|kep| kep_egyedive_fuz(&mut kepek, &mut szerepelt, kep));
        }

        let albumok = albumok_keresese(kapcsolat, &pozitiv, true)?;
        album_kepek(kapcsolat, &albumok)?
            .into_iter()
            .for_each(|kep| kep_egyedive_fuz(&mut kepek, &mut szerepelt, kep));

        datum_kepek(kapcsolat, &pozitiv)?
            .into_iter()
            .for_each(|kep| kep_egyedive_fuz(&mut kepek, &mut szerepelt, kep));
    }

    if !kizart.is_empty() {
        let mut kizart_kepek = HashSet::new();
        for szo in &kizart {
            let egy = std::slice::from_ref(szo);
            let fts_kereses = if csak_cimke {
                kulcsszo_fts_kereses(egy)
            } else {
                fts_prefix_kereses(egy)
            };
            kizart_kepek.extend(fts_kep_utak(kapcsolat, &fts_kereses)?);
        }
        let mut kizart_mappak = HashSet::new();
        if !csak_cimke {
            kizart_mappak = mappak_keresese(kapcsolat, &kizart, false)?;
            let albumok = albumok_keresese(kapcsolat, &kizart, false)?;
            kizart_kepek.extend(album_kep_utak(kapcsolat, &albumok)?);
            kizart_kepek.extend(datum_kep_utak(kapcsolat, &kizart)?);
        }
        kepek.retain(|kep| {
            !kizart_kepek.contains(&ut_bajtok(&kep.ut))
                && !kizart_mappak.contains(&ut_bajtok(&kep.mappa))
        });
    }

    if !szinek.is_empty() {
        let szin_talalatok = szin_gyorsitar::talalatok(kapcsolat, &szinek)?
            .into_iter()
            .map(|kep| ut_bajtok(&kep.ut))
            .collect::<HashSet<_>>();
        kepek.retain(|kep| szin_talalatok.contains(&ut_bajtok(&kep.ut)));
    }

    kepek.sort_by(|bal, jobb| {
        bal.mappa
            .to_string_lossy()
            .cmp(&jobb.mappa.to_string_lossy())
            .then_with(|| {
                bal.ut
                    .file_name()
                    .unwrap_or(bal.ut.as_os_str())
                    .to_string_lossy()
                    .cmp(
                        &jobb
                            .ut
                            .file_name()
                            .unwrap_or(jobb.ut.as_os_str())
                            .to_string_lossy(),
                    )
            })
    });
    Ok(kepek)
}

fn kep_egyedive_fuz(cel: &mut Vec<KepSor>, szerepelt: &mut HashSet<Vec<u8>>, kep: KepSor) {
    if szerepelt.insert(ut_bajtok(&kep.ut)) {
        cel.push(kep);
    }
}

fn fts_prefix_kereses(szavak: &[KeresesiSzo]) -> String {
    szavak
        .iter()
        .map(|szo| format!("\"{}\"*", szo.szoveg.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" AND ")
}

fn fts_kep_lista(kapcsolat: &Connection, kereses: &str) -> Result<Vec<KepSor>, Hiba> {
    kep_lista(
        kapcsolat,
        "SELECT ut, mappa, meret, mtime_ns FROM kepek \
         WHERE id IN (SELECT rowid FROM kepek_keresesi_fts \
         WHERE kepek_keresesi_fts MATCH ?1)",
        params![kereses],
    )
}

fn fts_kep_utak(kapcsolat: &Connection, kereses: &str) -> Result<HashSet<Vec<u8>>, Hiba> {
    let mut statement = kapcsolat
        .prepare(
            "SELECT ut FROM kepek WHERE id IN \
             (SELECT rowid FROM kepek_keresesi_fts \
             WHERE kepek_keresesi_fts MATCH ?1)",
        )
        .map_err(lekerdezesi_hiba)?;
    let utak = statement
        .query_map(params![kereses], |sor| sor.get::<_, Vec<u8>>(0))
        .map_err(lekerdezesi_hiba)?
        .collect::<Result<HashSet<_>, _>>()
        .map_err(lekerdezesi_hiba)?;
    Ok(utak)
}

fn kulcsszo_fts_kereses(szavak: &[KeresesiSzo]) -> String {
    szavak
        .iter()
        .map(|szo| {
            let elotag = format!("\"{}\"*", szo.szoveg.replace('"', "\"\""));
            format!("(keywords_ini : {elotag} OR keywords_iptc : {elotag})")
        })
        .collect::<Vec<_>>()
        .join(" AND ")
}

/// A felvételi dátum előtagja: év, év:hónap vagy év:hónap:nap alak, ahogy a PicasaPy.
fn datum_szo(szo: &str) -> bool {
    let reszek = szo.split(':').collect::<Vec<_>>();
    (1..=3).contains(&reszek.len())
        && reszek.iter().enumerate().all(|(index, resz)| {
            let hatar = if index == 0 { 4 } else { 2 };
            !resz.is_empty()
                && resz.len() <= hatar
                && resz.bytes().all(|bajt| bajt.is_ascii_digit())
        })
}

fn datum_kepek(kapcsolat: &Connection, pozitiv: &[KeresesiSzo]) -> Result<Vec<KepSor>, Hiba> {
    let mut kepek = Vec::new();
    for (index, szo) in pozitiv.iter().enumerate() {
        if !datum_szo(&szo.szoveg) {
            continue;
        }
        let tobbi = pozitiv
            .iter()
            .enumerate()
            .filter(|(masik, _)| *masik != index)
            .map(|(_, szo)| szo.clone())
            .collect::<Vec<_>>();
        let minta = format!("{}%", szo.szoveg);
        let alap = "SELECT ut, mappa, meret, mtime_ns FROM kepek \
                    WHERE replace(substr(taken_at, 1, 10), '-', ':') LIKE ?1";
        let talalatok = if tobbi.is_empty() {
            kep_lista(kapcsolat, alap, params![minta])?
        } else {
            kep_lista(
                kapcsolat,
                &format!(
                    "{alap} AND id IN (SELECT rowid FROM kepek_keresesi_fts \
                     WHERE kepek_keresesi_fts MATCH ?2)"
                ),
                params![minta, fts_prefix_kereses(&tobbi)],
            )?
        };
        kepek.extend(talalatok);
    }
    Ok(kepek)
}

fn datum_kep_utak(
    kapcsolat: &Connection,
    kizart: &[KeresesiSzo],
) -> Result<HashSet<Vec<u8>>, Hiba> {
    let mut utak = HashSet::new();
    for szo in kizart.iter().filter(|szo| datum_szo(&szo.szoveg)) {
        let mut statement = kapcsolat
            .prepare(
                "SELECT ut FROM kepek \
                 WHERE replace(substr(taken_at, 1, 10), '-', ':') LIKE ?1",
            )
            .map_err(lekerdezesi_hiba)?;
        let sorok = statement
            .query_map(params![format!("{}%", szo.szoveg)], |sor| {
                sor.get::<_, Vec<u8>>(0)
            })
            .map_err(lekerdezesi_hiba)?;
        for sor in sorok {
            utak.insert(sor.map_err(lekerdezesi_hiba)?);
        }
    }
    Ok(utak)
}

fn albumok_keresese(
    kapcsolat: &Connection,
    keresesi_szavak: &[KeresesiSzo],
    minden_szo_egyezzen: bool,
) -> Result<HashSet<String>, Hiba> {
    let mut statement = kapcsolat
        .prepare("SELECT token, nev FROM albumok_kereses WHERE nev IS NOT NULL")
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| {
            Ok((sor.get::<_, String>(0)?, sor.get::<_, String>(1)?))
        })
        .map_err(lekerdezesi_hiba)?;
    let mut talalatok = HashSet::new();
    for sor in sorok {
        let (token, nev) = sor.map_err(lekerdezesi_hiba)?;
        let szavak = normalizal_keresest(&nev)
            .into_iter()
            .map(|szo| szo.szoveg)
            .collect::<Vec<_>>();
        let illeszkedik = |keresesi_szo: &KeresesiSzo| {
            szavak
                .iter()
                .any(|szo| szo.starts_with(&keresesi_szo.szoveg))
        };
        let talalat = if minden_szo_egyezzen {
            !keresesi_szavak.is_empty() && keresesi_szavak.iter().all(illeszkedik)
        } else {
            keresesi_szavak.iter().any(illeszkedik)
        };
        if talalat {
            talalatok.insert(token);
        }
    }
    Ok(talalatok)
}

fn album_kepek(kapcsolat: &Connection, tokenek: &HashSet<String>) -> Result<Vec<KepSor>, Hiba> {
    if tokenek.is_empty() {
        return Ok(Vec::new());
    }
    let helyek = vec!["?"; tokenek.len()].join(",");
    kep_lista(
        kapcsolat,
        &format!(
            "SELECT ut, mappa, meret, mtime_ns FROM kepek \
             WHERE ut IN (SELECT ut FROM kep_albumok WHERE token IN ({helyek}))"
        ),
        params_from_iter(tokenek.iter()),
    )
}

fn album_kep_utak(
    kapcsolat: &Connection,
    tokenek: &HashSet<String>,
) -> Result<HashSet<Vec<u8>>, Hiba> {
    Ok(album_kepek(kapcsolat, tokenek)?
        .into_iter()
        .map(|kep| ut_bajtok(&kep.ut))
        .collect())
}

fn mappak_keresese(
    kapcsolat: &Connection,
    keresesi_szavak: &[KeresesiSzo],
    minden_szo_egyezzen: bool,
) -> Result<HashSet<Vec<u8>>, Hiba> {
    let mut statement = kapcsolat
        .prepare("SELECT ut FROM mappak")
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| sor.get::<_, Vec<u8>>(0))
        .map_err(lekerdezesi_hiba)?;
    let mut talalatok = HashSet::new();
    for sor in sorok {
        let bajtok = sor.map_err(lekerdezesi_hiba)?;
        let mappa = ut_betoltes(&bajtok)?;
        let nev = mappa
            .file_name()
            .unwrap_or(mappa.as_os_str())
            .to_string_lossy();
        let szavak = normalizal_keresest(&nev)
            .into_iter()
            .map(|szo| szo.szoveg)
            .collect::<Vec<_>>();
        let illeszkedik = |keresesi_szo: &KeresesiSzo| {
            szavak
                .iter()
                .any(|szo| szo.starts_with(&keresesi_szo.szoveg))
        };
        let talalat = if minden_szo_egyezzen {
            !keresesi_szavak.is_empty() && keresesi_szavak.iter().all(illeszkedik)
        } else {
            keresesi_szavak.iter().any(illeszkedik)
        };
        if talalat {
            talalatok.insert(bajtok);
        }
    }
    Ok(talalatok)
}

#[cfg(test)]
mod tesztek {
    use super::{
        cimke_csak, ismert_szintoken, normalizal_keresest, szinek_kivalasztasa, KeresesiSzo,
    };

    #[test]
    fn normalizalas_szavakra_bont_es_kizarast_jelol() {
        assert_eq!(
            normalizal_keresest("river -lights blue-green"),
            vec![
                KeresesiSzo {
                    szoveg: "river".to_string(),
                    kizart: false,
                },
                KeresesiSzo {
                    szoveg: "lights".to_string(),
                    kizart: true,
                },
                KeresesiSzo {
                    szoveg: "blue".to_string(),
                    kizart: false,
                },
                KeresesiSzo {
                    szoveg: "green".to_string(),
                    kizart: true,
                },
            ]
        );
    }

    #[test]
    fn a_szerzo_szavai_hajtogatva_az_egy_jegyu_szam_nelkul() {
        let kapott = super::keresesi_szavak(Some("Weiß SLUSARCZYK ² ½ 4"));
        assert_eq!(kapott.as_deref(), Some("weiss slusarczyk ² ½"));
    }

    #[test]
    fn normalizalas_levagja_a_cimke_elotagokat_es_lekezel() {
        for kereses in ["  TAG: ÁRVÍZ, ", "  CÍMKE: ÁRVÍZ, "] {
            assert_eq!(
                normalizal_keresest(kereses),
                vec![KeresesiSzo {
                    szoveg: "árvíz".to_string(),
                    kizart: false,
                }]
            );
        }
    }

    #[test]
    fn normalizalas_ascii_elvalasztokat_es_unicode_szavakat_kezel() {
        assert_eq!(
            normalizal_keresest(" ,./\\ ÁRVÍZ.foo_bar-baz "),
            vec![
                KeresesiSzo {
                    szoveg: "árvíz".to_string(),
                    kizart: false,
                },
                KeresesiSzo {
                    szoveg: "foo".to_string(),
                    kizart: false,
                },
                KeresesiSzo {
                    szoveg: "bar".to_string(),
                    kizart: false,
                },
                KeresesiSzo {
                    szoveg: "baz".to_string(),
                    kizart: true,
                },
            ]
        );
    }

    #[test]
    fn normalizalas_a_kettospontot_megtartja_es_az_ures_kizarast_elhagyja() {
        assert_eq!(
            normalizal_keresest("ÉH'Ő:ű42 -"),
            vec![
                KeresesiSzo {
                    szoveg: "éh".to_string(),
                    kizart: false,
                },
                KeresesiSzo {
                    szoveg: "ő:ű42".to_string(),
                    kizart: false,
                },
            ]
        );
    }

    #[test]
    fn normalizalas_ismert_szintokeneket_felismer() {
        assert!(ismert_szintoken("color:red"));
        assert!(ismert_szintoken("szín:piros"));
        assert!(ismert_szintoken("szin:kék"));
        assert!(!ismert_szintoken("color:unknown"));
        assert!(!ismert_szintoken("-color:red"));
    }

    #[test]
    fn negativ_szintoken_a_picasapy_szerint_szoveges_kizaras_marad() {
        let (szinek, szavak) = szinek_kivalasztasa(normalizal_keresest("-color:red"));

        assert!(super::szin_token_van("color:red"));
        assert!(!super::szin_token_van("-color:red"));
        assert!(szinek.is_empty());
        assert_eq!(
            szavak,
            [KeresesiSzo {
                szoveg: "color:red".to_string(),
                kizart: true,
            }]
        );
    }

    #[test]
    fn cimke_csak_a_tag_elotagot_allitja_be() {
        assert!(cimke_csak("  TAG:ávíz"));
        assert!(!cimke_csak("címke:ávíz"));
    }

    #[test]
    fn datum_szo_alakot_ellenoriz() {
        assert!(super::datum_szo("2024"));
        assert!(super::datum_szo("2024:7"));
        assert!(super::datum_szo("2024:07:15"));
        assert!(!super::datum_szo("20245"));
        assert!(!super::datum_szo("2024:123"));
        assert!(!super::datum_szo("river"));
        assert!(!super::datum_szo("2024:"));
    }

    fn proba_adatbazis() -> Result<rusqlite::Connection, crate::Hiba> {
        let kapcsolat = rusqlite::Connection::open_in_memory().map_err(crate::lekerdezesi_hiba)?;
        kapcsolat
            .execute_batch(
                "CREATE TABLE mappak (ut BLOB PRIMARY KEY);
                 CREATE TABLE kepek (id INTEGER PRIMARY KEY, ut BLOB, mappa BLOB,
                     meret INTEGER, mtime_ns INTEGER, taken_at TEXT);
                 CREATE VIRTUAL TABLE kepek_keresesi_fts USING fts5(
                     nev, caption_ini, keywords_ini, caption_iptc, keywords_iptc,
                     artist_file, copyright_file);
                 CREATE TABLE albumok_kereses (token TEXT PRIMARY KEY, nev TEXT);
                 CREATE TABLE kep_albumok (ut BLOB, token TEXT,
                     PRIMARY KEY (ut, token));",
            )
            .map_err(crate::lekerdezesi_hiba)?;
        // a próbakép sorai: azonosító, út, felirat és címke ini-ből, felirat és címke
        // a képfájlból, felvételi idő
        type ProbaKep = (
            i64,
            &'static str,
            Option<&'static str>,
            Option<&'static str>,
            Option<&'static str>,
            Option<&'static str>,
            Option<&'static str>,
            Option<&'static str>,
            &'static str,
        );
        let kepek: [ProbaKep; 3] = [
            (
                1,
                "/m/a.jpg",
                Some("Balatoni naplemente"),
                Some("víz,part"),
                None,
                None,
                Some("diego delso"),
                Some("cc by sa"),
                "2024-07-15T10:00:00",
            ),
            (
                2,
                "/m/b.jpg",
                None,
                None,
                Some("Hegyi túra"),
                Some("[\"csúcs\"]"),
                None,
                None,
                "2023-01-02T10:00:00",
            ),
            (
                3,
                "/m/c.jpg",
                Some("Balatoni emlék"),
                None,
                None,
                None,
                None,
                None,
                "2022-05-01T10:00:00",
            ),
        ];
        for (
            id,
            ut,
            caption_ini,
            keywords_ini,
            caption_iptc,
            keywords_iptc,
            artist_file,
            copyright_file,
            taken_at,
        ) in kepek
        {
            kapcsolat
                .execute(
                    "INSERT INTO kepek VALUES (?1, ?2, ?3, 1, 1, ?4)",
                    rusqlite::params![
                        id,
                        crate::ut_bajtok(std::path::Path::new(ut)),
                        crate::ut_bajtok(std::path::Path::new("/m")),
                        taken_at
                    ],
                )
                .map_err(crate::lekerdezesi_hiba)?;
            kapcsolat
                .execute(
                    "INSERT INTO kepek_keresesi_fts (rowid, nev, caption_ini, keywords_ini, caption_iptc, keywords_iptc, artist_file, copyright_file) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    rusqlite::params![
                        id,
                        ut,
                        caption_ini,
                        keywords_ini,
                        caption_iptc,
                        keywords_iptc,
                        artist_file,
                        copyright_file
                    ],
                )
                .map_err(crate::lekerdezesi_hiba)?;
        }
        kapcsolat
            .execute(
                "INSERT INTO mappak VALUES (?1)",
                [crate::ut_bajtok(std::path::Path::new("/m"))],
            )
            .map_err(crate::lekerdezesi_hiba)?;
        kapcsolat
            .execute_batch("INSERT INTO albumok_kereses VALUES ('t1', 'Családi nyaralás')")
            .map_err(crate::lekerdezesi_hiba)?;
        kapcsolat
            .execute(
                "INSERT INTO kep_albumok VALUES (?1, 't1')",
                [crate::ut_bajtok(std::path::Path::new("/m/c.jpg"))],
            )
            .map_err(crate::lekerdezesi_hiba)?;
        Ok(kapcsolat)
    }

    fn talalat_nevek(kereses: &str) -> Result<Vec<String>, crate::Hiba> {
        let kapcsolat = proba_adatbazis()?;
        Ok(super::keres(&kapcsolat, kereses)?
            .into_iter()
            .map(|kep| kep.ut.to_string_lossy().into_owned())
            .collect())
    }

    #[test]
    fn keres_feliratban_cimkeben_albumban_es_datumban() -> Result<(), crate::Hiba> {
        assert_eq!(talalat_nevek("naplemente")?, ["/m/a.jpg"]);
        assert_eq!(talalat_nevek("túra")?, ["/m/b.jpg"]);
        assert_eq!(talalat_nevek("csúcs")?, ["/m/b.jpg"]);
        assert_eq!(talalat_nevek("tag:part")?, ["/m/a.jpg"]);
        assert!(talalat_nevek("tag:naplemente")?.is_empty());
        assert_eq!(talalat_nevek("2024")?, ["/m/a.jpg"]);
        assert_eq!(talalat_nevek("2024:07")?, ["/m/a.jpg"]);
        assert_eq!(talalat_nevek("2024:07:15")?, ["/m/a.jpg"]);
        assert_eq!(talalat_nevek("2024:07:1")?, ["/m/a.jpg"]);
        assert_eq!(talalat_nevek("delso")?, ["/m/a.jpg"]);
        assert_eq!(talalat_nevek("sa")?, ["/m/a.jpg"]);
        // a címke: előtag nem szűkít a címkékre, a tag: továbbra is szűkít
        assert_eq!(talalat_nevek("címke:naplemente")?, ["/m/a.jpg"]);
        assert_eq!(talalat_nevek("címke:delso")?, ["/m/a.jpg"]);
        assert_eq!(talalat_nevek("2024 naplemente")?, ["/m/a.jpg"]);
        assert_eq!(talalat_nevek("nyaralás")?, ["/m/c.jpg"]);
        assert!(talalat_nevek("víz -naplemente")?.is_empty());
        assert!(talalat_nevek("víz -2024")?.is_empty());
        // a kizárt albumban a szóra illő kép is kiesik, a másik illő kép marad
        assert_eq!(talalat_nevek("balatoni")?, ["/m/a.jpg", "/m/c.jpg"]);
        assert_eq!(talalat_nevek("balatoni -nyaralás")?, ["/m/a.jpg"]);
        // a dátum és a másik év felirat szava együtt üres eredményt ad
        assert!(talalat_nevek("2024 túra")?.is_empty());
        // a tag: a képfájl címkéjét is nézi, és a kizárás is csak címkét néz
        assert_eq!(talalat_nevek("tag:csúcs")?, ["/m/b.jpg"]);
        assert!(talalat_nevek("tag:part -víz")?.is_empty());
        Ok(())
    }
}
