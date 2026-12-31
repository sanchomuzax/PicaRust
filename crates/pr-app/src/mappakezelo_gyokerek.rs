//! A Mappakezelő fagyökerei és a figyelt mappák megjelenített alakja (#662,
//! picasa-mappakezelo.md 4.1 és 8). Tiszta logika: lemezhez nem nyúl.

use std::path::{Path, PathBuf};

use crate::mappakezelo_utvonalak::{windows_alatt, windows_azonos, windows_melyseg};
use crate::mappalista_nezet::RendszerMappak;
use crate::MappakezeloFigyelt;

/// A fa sorának ikonja a felületen; az üres érték a közönséges mappa.
pub(super) const IKON_ASZTAL: &str = "asztal";
pub(super) const IKON_KEPEK: &str = "kepek";
pub(super) const IKON_DOKUMENTUMOK: &str = "dokumentumok";
pub(super) const IKON_MEGHAJTO: &str = "meghajto";
pub(super) const IKON_HALOZAT: &str = "halozat";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MeghajtoGyoker {
    pub(super) ut: PathBuf,
    pub(super) halozati: bool,
    pub(super) megosztas: Option<String>,
}

/// A fa egy gyökere. A rendszermappa magyar nevet és saját ikont kap, a helyi és hálózati
/// meghajtó külön ikont kap; a többi gyökér közönséges mappa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FaGyoker {
    pub(super) ut: PathBuf,
    pub(super) nev: Option<&'static str>,
    pub(super) felirat: Option<String>,
    pub(super) ikon: &'static str,
}

impl FaGyoker {
    pub(super) fn mappa(ut: PathBuf) -> Self {
        Self {
            ut,
            nev: None,
            felirat: None,
            ikon: "",
        }
    }
}

fn halozati_felirat(ut: &Path, megosztas: Option<&str>) -> Option<String> {
    let megosztas = megosztas.map(str::trim).filter(|s| !s.is_empty())?;
    let betu = ut
        .to_string_lossy()
        .chars()
        .next()
        .filter(char::is_ascii_alphabetic)?;
    Some(format!("{}: ({megosztas})", betu.to_ascii_uppercase()))
}

/// A gyökerek az eredeti sorrendjében: Asztal, Képek, Dokumentumok, majd a meghajtók.
pub(super) fn rendszer_gyokerek(
    rendszer: &RendszerMappak,
    meghajtok: Vec<MeghajtoGyoker>,
) -> Vec<FaGyoker> {
    let nevesitett = [
        (&rendszer.desktop, "Asztal", IKON_ASZTAL),
        (&rendszer.mypics, "Képek", IKON_KEPEK),
        (&rendszer.mydocs, "Dokumentumok", IKON_DOKUMENTUMOK),
    ];
    nevesitett
        .into_iter()
        .filter_map(|(ut, nev, ikon)| {
            ut.as_ref().map(|ut| FaGyoker {
                ut: PathBuf::from(ut),
                nev: Some(nev),
                felirat: None,
                ikon,
            })
        })
        .chain(meghajtok.into_iter().map(|meghajto| {
            let felirat = meghajto
                .halozati
                .then(|| halozati_felirat(&meghajto.ut, meghajto.megosztas.as_deref()))
                .flatten();
            FaGyoker {
                ut: meghajto.ut,
                nev: None,
                felirat,
                ikon: if meghajto.halozati {
                    IKON_HALOZAT
                } else {
                    IKON_MEGHAJTO
                },
            }
        }))
        .collect()
}

/// A Windows útvonal előtagja kis- és nagybetűtől, valamint perjel irányától független.
pub(super) fn utvonal_alatt(ut: &str, gyoker: &str) -> bool {
    windows_alatt(ut, gyoker).unwrap_or_else(|| Path::new(ut).starts_with(gyoker))
}

pub(super) fn utvonal_melyseg(ut: &str) -> usize {
    windows_melyseg(ut).unwrap_or_else(|| Path::new(ut).components().count())
}

/// Egy névvel megjelenő gyökér: a figyelt mappák listája az alatta lévő mappát rövid úton
/// mutatja.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct IsmertGyoker {
    pub(super) nev: String,
    pub(super) ut: String,
}

fn elvalaszto_e(jel: char, elvalaszto: char) -> bool {
    jel == elvalaszto || (elvalaszto == '\\' && jel == '/')
}

fn reszek(ut: &str, elvalaszto: char) -> Vec<&str> {
    ut.split(|jel| elvalaszto_e(jel, elvalaszto))
        .filter(|resz| !resz.is_empty())
        .collect()
}

/// Windowson a mappanevek kis- és nagybetűje nem különböztet meg.
fn azonos_resz(bal: &str, jobb: &str, elvalaszto: char) -> bool {
    if elvalaszto == '\\' {
        bal.to_lowercase() == jobb.to_lowercase()
    } else {
        bal == jobb
    }
}

/// Az útvonal hány eleme esik a Windows-gyökérre. A gyökér `\\?\`, `.` és `..` eleme miatt ez
/// eltérhet a gyökér nyers elemeinek számától, ezért az útvonal elejeit vetjük össze vele.
fn fedett_reszek(ut: &str, ut_reszei: &[&str], gyoker: &str) -> Option<usize> {
    let mut eddig = 0;
    ut_reszei
        .iter()
        .map(|resz| {
            let kezdet = eddig + ut[eddig..].find(resz).unwrap_or(0);
            eddig = kezdet + resz.len();
            kezdet
        })
        .chain(std::iter::once(ut.len()))
        .position(|veg| windows_azonos(&ut[..veg], gyoker) == Some(true))
}

/// A figyelt mappa felirata két részben: az eleje rövidíthető, a vége (a megkülönböztető utolsó
/// mappanév) mindig látszik. Ismert gyökér alatt a gyökér nevével kezdődő rövid út
/// (`Képek\AI\`), máshol a teljes út; mindkettő záró elválasztóval, mint az eredetiben.
pub(super) fn figyelt_felirat(
    ut: &str,
    ismert: &[IsmertGyoker],
    elvalaszto: char,
) -> (String, String) {
    let ut_reszei = reszek(ut, elvalaszto);
    let rovid = ismert
        .iter()
        .filter_map(|gyoker| {
            let gyoker_reszei = reszek(&gyoker.ut, elvalaszto);
            let hossz = match windows_alatt(ut, &gyoker.ut) {
                Some(true) => fedett_reszek(ut, &ut_reszei, &gyoker.ut),
                Some(false) => None,
                None => (!gyoker_reszei.is_empty()
                    && gyoker_reszei.len() <= ut_reszei.len()
                    && gyoker_reszei
                        .iter()
                        .zip(&ut_reszei)
                        .all(|(bal, jobb)| azonos_resz(bal, jobb, elvalaszto)))
                .then_some(gyoker_reszei.len()),
            };
            hossz.map(|hossz| (hossz, gyoker.nev.as_str()))
        })
        .max_by_key(|(hossz, _)| *hossz);
    let (elotag, tagok): (String, Vec<&str>) = match rovid {
        Some((hossz, nev)) => (
            String::new(),
            std::iter::once(nev)
                .chain(ut_reszei[hossz..].iter().copied())
                .collect(),
        ),
        None => (
            ut.chars()
                .take_while(|jel| elvalaszto_e(*jel, elvalaszto))
                .map(|_| elvalaszto)
                .collect(),
            ut_reszei,
        ),
    };
    let Some((utolso, eleje)) = tagok.split_last() else {
        return (String::new(), elotag);
    };
    let eleje = eleje
        .iter()
        .fold(elotag, |szoveg, tag| format!("{szoveg}{tag}{elvalaszto}"));
    (eleje, format!("{utolso}{elvalaszto}"))
}

/// A figyelt mappák listájának sorai. A `hianyzo` a betöltéskor nem létező vagy épp nem
/// elérhető mappák útja.
pub(super) fn figyelt_sorok(
    figyelt: &[String],
    ismert: &[IsmertGyoker],
    hianyzo: &[String],
) -> Vec<MappakezeloFigyelt> {
    figyelt
        .iter()
        .map(|ut| {
            let (eleje, vege) = figyelt_felirat(ut, ismert, std::path::MAIN_SEPARATOR);
            MappakezeloFigyelt {
                ut: ut.as_str().into(),
                eleje: eleje.into(),
                vege: vege.into(),
                hianyzik: hianyzo.contains(ut),
            }
        })
        .collect()
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn ismert() -> Vec<IsmertGyoker> {
        vec![
            IsmertGyoker {
                nev: "Asztal".to_owned(),
                ut: r"C:\Users\user\OneDrive\Asztal".to_owned(),
            },
            IsmertGyoker {
                nev: "Képek".to_owned(),
                ut: r"C:\Users\user\OneDrive\Képek".to_owned(),
            },
        ]
    }

    #[test]
    fn a_gyokerek_magyar_neven_sajat_ikonnal_a_meghajtok_meghajtoikonnal_allnak_662() {
        let rendszer = RendszerMappak {
            desktop: Some("/minta/Desktop".to_owned()),
            mydocs: Some("/minta/Documents".to_owned()),
            mypics: Some("/minta/Pictures".to_owned()),
        };
        let gyokerek = rendszer_gyokerek(
            &rendszer,
            vec![MeghajtoGyoker {
                ut: PathBuf::from("/"),
                halozati: false,
                megosztas: None,
            }],
        );
        let kapott: Vec<(Option<&str>, &str, &str)> = gyokerek
            .iter()
            .map(|gyoker| (gyoker.nev, gyoker.ikon, gyoker.ut.to_str().unwrap_or("")))
            .collect();
        assert_eq!(
            kapott,
            vec![
                (Some("Asztal"), IKON_ASZTAL, "/minta/Desktop"),
                (Some("Képek"), IKON_KEPEK, "/minta/Pictures"),
                (Some("Dokumentumok"), IKON_DOKUMENTUMOK, "/minta/Documents"),
                (None, IKON_MEGHAJTO, "/"),
            ]
        );
    }

    #[test]
    fn a_hianyzo_rendszermappa_nem_kap_gyokeret_662() {
        let rendszer = RendszerMappak {
            desktop: None,
            mydocs: None,
            mypics: Some("/minta/Pictures".to_owned()),
        };
        let gyokerek = rendszer_gyokerek(&rendszer, Vec::new());
        assert_eq!(gyokerek.len(), 1);
        assert_eq!(gyokerek[0].nev, Some("Képek"));
    }

    #[test]
    fn a_tavoli_meghajto_halozati_ikont_kap() {
        let gyokerek = rendszer_gyokerek(
            &RendszerMappak::default(),
            vec![MeghajtoGyoker {
                ut: PathBuf::from("P:\\"),
                halozati: true,
                megosztas: None,
            }],
        );
        assert_eq!(gyokerek[0].ikon, IKON_HALOZAT);
    }

    #[test]
    fn a_tavoli_meghajto_halozati_ikont_es_megosztasnevet_kap_1115() {
        let gyokerek = rendszer_gyokerek(
            &RendszerMappak::default(),
            vec![MeghajtoGyoker {
                ut: PathBuf::from("P:\\"),
                halozati: true,
                megosztas: Some(r"\\szerver\fotok".to_owned()),
            }],
        );
        assert_eq!(gyokerek[0].ikon, IKON_HALOZAT);
        assert_eq!(
            gyokerek[0].felirat.as_deref(),
            Some(r"P: (\\szerver\fotok)")
        );
    }

    #[test]
    fn ismert_gyoker_alatt_rovid_ut_mashol_teljes_ut_all_662() {
        let ismert = ismert();
        let felirat = |ut: &str| {
            let (eleje, vege) = figyelt_felirat(ut, &ismert, '\\');
            format!("{eleje}|{vege}")
        };
        assert_eq!(felirat(r"C:\Users\user\OneDrive\Képek\AI"), r"Képek\|AI\");
        assert_eq!(
            felirat(r"C:\Users\user\OneDrive\Képek\Utak\2024\"),
            r"Képek\Utak\|2024\"
        );
        // a gyökér maga is rövid alakban áll
        assert_eq!(felirat(r"C:\Users\user\OneDrive\Képek"), r"|Képek\");
        // a kis- és nagybetű Windowson nem számít
        assert_eq!(
            felirat(r"c:\users\user\onedrive\képek\lake"),
            r"Képek\|lake\"
        );
        // ismert gyökéren kívül a teljes út marad
        assert_eq!(
            felirat(r"C:\Users\user\Pictures"),
            r"C:\Users\user\|Pictures\"
        );
        assert_eq!(felirat(r"D:\"), r"|D:\");
        assert_eq!(
            felirat(r"\\gep\megosztas\Fotok"),
            r"\\gep\megosztas\|Fotok\"
        );
        // a hasonló nevű szomszéd nem a gyökér alatt van
        assert_eq!(
            felirat(r"C:\Users\user\OneDrive\Képek2\AI"),
            r"C:\Users\user\OneDrive\Képek2\|AI\"
        );
    }

    /// Az ismert gyökér `\\?\`, `.` és `..` elemmel is ugyanaz a hely, mint a puszta alakja.
    #[test]
    fn a_ponttal_vagy_elotaggal_irt_ismert_gyoker_nem_omlaszt_ossze_695() {
        for gyoker in [
            r"\\?\C:\Users\user\Képek",
            r"C:\Users\user\.\Képek",
            r"C:\Users\user\masik\..\Képek",
        ] {
            let ismert = vec![IsmertGyoker {
                nev: "Képek".to_owned(),
                ut: gyoker.to_owned(),
            }];
            let felirat = |ut: &str| {
                let (eleje, vege) = figyelt_felirat(ut, &ismert, '\\');
                format!("{eleje}|{vege}")
            };
            assert_eq!(felirat(r"C:\Users\user\Képek"), r"|Képek\", "{gyoker}");
            assert_eq!(
                felirat(r"C:\Users\user\Képek\AI"),
                r"Képek\|AI\",
                "{gyoker}"
            );
        }
    }

    #[test]
    fn unixon_a_perjel_az_elvalaszto_es_a_betumeret_szamit_662() {
        let ismert = vec![IsmertGyoker {
            nev: "Képek".to_owned(),
            ut: "/minta/Képek".to_owned(),
        }];
        let felirat = |ut: &str| {
            let (eleje, vege) = figyelt_felirat(ut, &ismert, '/');
            format!("{eleje}|{vege}")
        };
        assert_eq!(felirat("/minta/Képek/AI"), "Képek/|AI/");
        assert_eq!(felirat("/minta/képek/AI"), "/minta/képek/|AI/");
        assert_eq!(felirat("/masik/hely"), "/masik/|hely/");
        assert_eq!(felirat("/"), "|/");
    }

    #[test]
    fn a_nem_elerheto_figyelt_mappa_jelzest_kap_662() {
        let figyelt = vec!["/minta/megvan".to_owned(), "/minta/eltunt".to_owned()];
        let sorok = figyelt_sorok(&figyelt, &[], &["/minta/eltunt".to_owned()]);
        let jelzett: Vec<(&str, bool)> = sorok
            .iter()
            .map(|sor| (sor.ut.as_str(), sor.hianyzik))
            .collect();
        assert_eq!(
            jelzett,
            vec![("/minta/megvan", false), ("/minta/eltunt", true)]
        );
    }
}
