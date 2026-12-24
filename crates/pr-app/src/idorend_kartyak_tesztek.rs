//! Az Időrend kártyajelöltjei a PicasaPy kimenetével összevetve (#380).
//!
//! Az elvárt értékeket a `tests/idorend_kartyak_meres.py` a valódi PicasaPy futtatásával írta a
//! mellette álló táblába; itt ugyanaz a képtár épül fel, és a PicaRust teljes útja olvassa be.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::{datum, helyi_most, tartalom, IdorendTartalom};
use crate::albumlista::AlbumLista;
use crate::albumok_olvasas::AlbumForras;
use crate::idorend::{IdorendDatum, IdorendKartya, IdorendModell, Szupercsoportok};

const MERES: &str = include_str!("../tests/idorend_kartyak_meres.tsv");

/// A mérő `KEPEK` listája: útvonal és a fájlidő (Unix-másodperc, déli UTC).
const KEPEK: [(&str, u64); 8] = [
    ("a_nyaralas/n1.jpg", 1_749_902_400),
    ("a_nyaralas/n2.jpg", 1_751_371_200),
    ("b_kert/k1.jpg", 1_709_380_800),
    ("b_kert/k2.jpg", 1_547_121_600),
    ("b_kert/k3.jpg", 1_770_724_800),
    ("c_tel/exif.jpg", 1_777_982_400),
    ("d_azonos/d1.jpg", 1_709_380_800),
    ("e_friss/f1.jpg", 4_072_161_600),
];

/// A mérő `INIK` táblája.
const INIK: [(&str, &str); 3] = [
    (
        "a_nyaralas",
        "[Picasa]\ndate=36892.500000\n\
         [.album:nyar]\nname=Nyári album\ntoken=nyar\n\
         [.album:ures]\nname=Üres album\ntoken=ures\n\
         [n1.jpg]\nalbums=nyar\nstar=yes\n",
    ),
    ("b_kert", "[k2.jpg]\nhidden=yes\nalbums=nyar\n"),
    (
        "d_azonos",
        "[.album:egyez]\nname=Aaa album\ntoken=egyez\n[d1.jpg]\nalbums=egyez\n",
    ),
];

/// A mért tábla adott nevű sorai, mezőkre bontva (a név nélkül).
pub(crate) fn mert(nev: &str) -> Vec<Vec<&'static str>> {
    MERES
        .lines()
        .filter_map(|sor| sor.split_once('\t'))
        .filter(|(elso, _)| *elso == nev)
        .map(|(_, tobbi)| tobbi.split('\t').collect())
        .collect()
}

/// A mért `kartya` sor mezői.
pub(crate) struct MertKartya {
    pub azonosito: &'static str,
    pub nev: &'static str,
    pub nap: &'static str,
    pub felirat: &'static str,
    pub darab: usize,
    pub pozicio: f64,
    pub elso_kep: &'static str,
}

pub(crate) fn mert_kartyak() -> Result<Vec<MertKartya>, String> {
    mert("kartya")
        .into_iter()
        .map(|mezok| match mezok[..] {
            [azonosito, nev, nap, felirat, darab, pozicio, elso_kep] => Ok(MertKartya {
                azonosito,
                nev,
                nap,
                felirat,
                darab: darab.parse().map_err(|_| "hibás darabszám")?,
                pozicio: pozicio.parse().map_err(|_| "hibás pozíció")?,
                elso_kep,
            }),
            _ => Err("hibás kártyasor a mért táblában".to_string()),
        })
        .collect()
}

fn hexabol(szoveg: &str) -> Result<Vec<u8>, String> {
    (0..szoveg.len() / 2)
        .map(|i| u8::from_str_radix(&szoveg[2 * i..2 * i + 2], 16).map_err(|h| h.to_string()))
        .collect()
}

/// Példányonként más mappa: két próba azonos névvel se törölje egymás alól az indexet (#772).
static SORSZAM: AtomicU64 = AtomicU64::new(0);

/// A lemezre épített mintaképtár; eldobáskor törlődik.
pub(crate) struct Mintakeptar {
    pub alap: PathBuf,
    pub gyoker: PathBuf,
    pub sorok: Vec<MappaRendezesiSor>,
    pub albumok: AlbumLista,
}

/// A sorok, ahogy az oldalsáv kikapcsolt Rejtett képek mellett az Időrendnek adja.
pub(crate) fn oldalsav_sorai(
    sorok: &[pr_index::mappa_rendezes::MappaRendezesiSor],
    albumok: &AlbumLista,
) -> Vec<pr_index::mappa_rendezes::MappaRendezesiSor> {
    let (mappak, kepek) = (albumok.rejtett_mappak(), albumok.rejtettek());
    crate::felulet::oldalsav_felulet::rejtett_szerint(sorok.iter(), mappak, kepek, false).0
}

impl Mintakeptar {
    pub(crate) fn uj(nev: &str) -> Result<Self, String> {
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let alap = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-380-{nev}-{}-{sorszam}", std::process::id()));
        if alap.exists() {
            std::fs::remove_dir_all(&alap).map_err(|h| h.to_string())?;
        }
        let gyoker = alap.join("keptar");
        let gyorstar = alap.join("gyorstar");
        std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        let exif = hexabol(mert("exif").first().and_then(|s| s.first()).ok_or("exif")?)?;
        for (ut, ido) in KEPEK {
            let fajl = gyoker.join(ut);
            let mappa = fajl.parent().ok_or("mappa nélküli kép")?;
            std::fs::create_dir_all(mappa).map_err(|h| h.to_string())?;
            let bajtok: &[u8] = if ut.ends_with("exif.jpg") {
                &exif
            } else {
                b"ures-kep"
            };
            std::fs::write(&fajl, bajtok).map_err(|h| h.to_string())?;
            std::fs::File::options()
                .write(true)
                .open(&fajl)
                .and_then(|f| f.set_modified(UNIX_EPOCH + Duration::from_secs(ido)))
                .map_err(|h| h.to_string())?;
        }
        for (mappa, ini) in INIK {
            std::fs::write(gyoker.join(mappa).join(".picasa.ini"), ini)
                .map_err(|h| h.to_string())?;
        }
        let mappak = pr_scan::fa_beolvas(&gyoker);
        let (sorok, albumok, _) = AlbumForras::uj(&gyorstar).olvas(&mappak);
        let sorok = oldalsav_sorai(&sorok, &albumok);
        Ok(Self {
            alap,
            gyoker,
            sorok,
            albumok,
        })
    }

    /// A mért tábla azonosítójának és útvonalának alakja.
    /// A mintaképtár gyökere nélküli, perjeles út (Windowson is, ahol az elválasztó a fordított perjel).
    pub(crate) fn viszonylagos(&self, szoveg: &str) -> String {
        let gyoker = format!(
            "{}{}",
            self.gyoker.to_string_lossy(),
            std::path::MAIN_SEPARATOR
        );
        match szoveg.find(&gyoker) {
            Some(hely) => {
                let (eleje, vege) = szoveg.split_at(hely);
                format!("{eleje}{}", vege[gyoker.len()..].replace('\\', "/"))
            }
            None => szoveg.to_string(),
        }
    }

    pub(crate) fn nyitas() -> Result<Option<IdorendDatum>, String> {
        let sor = mert("nyitas");
        let szoveg = sor.first().and_then(|s| s.first()).ok_or("nyitas")?;
        Ok(datum(szoveg))
    }

    fn tartalom(&self) -> Result<IdorendTartalom, String> {
        Ok(tartalom(&self.sorok, &self.albumok, Self::nyitas()?))
    }
}

impl Drop for Mintakeptar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.alap);
    }
}

fn nap_szovege(datum: Option<IdorendDatum>) -> String {
    datum.map_or_else(String::new, |d| {
        format!("{:04}-{:02}-{:02}", d.ev(), d.ho(), d.nap())
    })
}

#[test]
fn a_kartyak_sorrendje_datuma_es_pozicioja_a_picasapye() -> Result<(), String> {
    let minta = Mintakeptar::uj("kartyak")?;
    let tartalom = minta.tartalom()?;
    let modell = IdorendModell::uj(
        1,
        tartalom.forrasok.clone(),
        &Szupercsoportok::repository_bol([]),
    )
    .map_err(|hiba| hiba.to_string())?;
    let kapott: Vec<(String, String, String)> = modell
        .kartyak()
        .iter()
        .map(|k| {
            (
                minta.viszonylagos(k.azonosito()),
                k.nev().to_string(),
                nap_szovege(k.datum()),
            )
        })
        .collect();
    let mertek = mert_kartyak()?;
    let vart: Vec<(String, String, String)> = mertek
        .iter()
        .map(|k| (k.azonosito.into(), k.nev.into(), k.nap.into()))
        .collect();
    assert_eq!(kapott, vart);
    for (kartya, mert) in modell.kartyak().iter().zip(&mertek) {
        assert!(
            (kartya.sav_pont() - mert.pozicio).abs() < 1e-8,
            "{}: {} != {}",
            mert.nev,
            kartya.sav_pont(),
            mert.pozicio
        );
    }
    Ok(())
}

#[test]
fn az_albumkartya_darabszama_es_elso_kepe_a_picasapye() -> Result<(), String> {
    let minta = Mintakeptar::uj("albumok")?;
    let tartalom = minta.tartalom()?;
    let albumok: Vec<MertKartya> = mert_kartyak()?
        .into_iter()
        .filter(|k| k.azonosito.starts_with("album:"))
        .collect();
    assert_eq!(tartalom.album_kepek.len(), albumok.len());
    for mert in albumok {
        let kepek = tartalom
            .album_kepek
            .get(mert.azonosito)
            .ok_or_else(|| format!("nincs albumkártya: {}", mert.azonosito))?;
        assert_eq!(kepek.len(), mert.darab, "{}", mert.nev);
        let elso = kepek.first().ok_or("üres album")?;
        assert_eq!(minta.viszonylagos(&elso.to_string_lossy()), mert.elso_kep);
    }
    for mappa in mert_kartyak()? {
        let Some(nev) = mappa.azonosito.strip_prefix("folder:") else {
            continue;
        };
        let sor = minta.sorok.iter().find(|s| s.nev == nev).ok_or("mappa")?;
        assert_eq!(usize::try_from(sor.kep_db), Ok(mappa.darab), "{nev}");
    }
    Ok(())
}

#[test]
fn az_index_datuma_a_kartyakbol_az_ini_datumot_es_a_rejtett_kepet_kihagyja() -> Result<(), String> {
    let minta = Mintakeptar::uj("forras")?;
    // a mappalista rendezési dátuma ettől még az ini kézi dátuma
    let sor = minta
        .sorok
        .iter()
        .find(|s| s.nev == "a_nyaralas")
        .ok_or("nincs mappa")?;
    assert_eq!(sor.datum.as_deref(), Some("2001-01-01"));
    let modell = IdorendModell::uj(
        1,
        minta.tartalom()?.forrasok,
        &Szupercsoportok::repository_bol([]),
    )
    .map_err(|hiba| hiba.to_string())?;
    let napja = |nev: &str| {
        modell
            .kartyak()
            .iter()
            .find(|k| k.nev() == nev)
            .map(IdorendKartya::datum)
            .map(nap_szovege)
    };
    assert_eq!(napja("a_nyaralas").as_deref(), Some("2025-06-14"));
    assert_eq!(napja("b_kert").as_deref(), Some("2024-03-02"));
    assert_eq!(napja("Nyári album").as_deref(), Some("2019-01-10"));
    Ok(())
}

#[test]
fn az_azonos_nevu_mintakeptarak_nem_osztoznak_a_mappan_772() -> Result<(), String> {
    let elso = Mintakeptar::uj("egyutt")?;
    let masodik = Mintakeptar::uj("egyutt")?;
    assert_ne!(elso.alap, masodik.alap, "közös ideiglenes mappa");
    drop(masodik);
    assert!(
        elso.gyoker.join("a_nyaralas").join("n1.jpg").is_file(),
        "a másik próba takarítása elvitte a képtárat"
    );
    Ok(())
}

/// A jegy hibáját kiváltó helyzet: két szál egyszerre építi és törli az azonos nevű
/// mintaképtárat. Közös mappánál az egyik törlése a másik indexmegnyitása alá esik
/// (`disk I/O error`), és a lista az album rögzített dátuma nélkül jön (#772).
#[test]
fn parhuzamos_azonos_nevu_mintakeptarak_albumdatuma_megmarad_772() -> Result<(), String> {
    let szalak: Vec<_> = (0..2)
        .map(|szal| {
            std::thread::spawn(move || -> Result<(), String> {
                for kor in 0..50 {
                    let minta = Mintakeptar::uj("parhuzamos")
                        .map_err(|hiba| format!("{szal}. szál, {kor}. kör: {hiba}"))?;
                    if minta.albumok.albumdatum("nyar").is_none() {
                        return Err(format!("{szal}. szál, {kor}. kör: nincs albumdátum"));
                    }
                }
                Ok(())
            })
        })
        .collect();
    for szal in szalak {
        szal.join().map_err(|_| "a próbaszál pánikolt")??;
    }
    Ok(())
}

#[test]
fn a_datum_a_tortmasodpercet_megtartja_az_idozonat_elhagyja() {
    let ido = |mikro| IdorendDatum::uj_idovel(2025, 1, 20, 10, 30, 5, mikro);
    assert_eq!(datum("2025-01-20T10:30:05.25"), ido(250_000));
    assert_eq!(datum("2025-01-20T10:30:05.000007"), ido(7));
    assert_eq!(datum("2025-01-20T10:30:05+02:00"), ido(0));
    assert_eq!(datum("2025-01-20 10:30:05Z"), ido(0));
    assert_eq!(datum("2025-01-20"), IdorendDatum::uj(2025, 1, 20));
    assert_eq!(datum("nem dátum"), None);
}

#[test]
fn a_megnyitas_ideje_helyi_ido() {
    // 2026-11-30 23:30:15 UTC, kétórás eltéréssel már december
    let most = UNIX_EPOCH + Duration::from_secs(1_796_081_415);
    assert_eq!(
        helyi_most(most, 7_200),
        IdorendDatum::uj_idovel(2026, 12, 1, 1, 30, 15, 0)
    );
    assert_eq!(
        helyi_most(most, 0),
        IdorendDatum::uj_idovel(2026, 11, 30, 23, 30, 15, 0)
    );
}
