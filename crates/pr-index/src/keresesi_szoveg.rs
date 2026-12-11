use std::collections::HashSet;

use rusqlite::{params, Connection};

use crate::{kep_lista, lekerdezesi_hiba, szin_gyorsitar, ut_bajtok, ut_betoltes, Hiba, KepSor};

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
    } else if !csak_cimke {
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
    }

    if !csak_cimke && !kizart.is_empty() {
        let kizart_mappak = mappak_keresese(kapcsolat, &kizart, false)?;
        let mut kizart_kepek = HashSet::new();
        for szo in &kizart {
            let fts_kereses = fts_prefix_kereses(std::slice::from_ref(szo));
            kizart_kepek.extend(fts_kep_utak(kapcsolat, &fts_kereses)?);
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
}
