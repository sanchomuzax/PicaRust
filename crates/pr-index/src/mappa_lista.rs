//! A mappák ini-ből és képekből származó indexadatai, valamint a mappalista sorai.

#[path = "mappa_athelyezes.rs"]
mod athelyezes;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use pr_ini::IniDocument;
use rusqlite::{params, Connection, Transaction, TransactionBehavior};

use crate::kepek::{KepAdat, RegiKep};
use crate::{
    casefold::casefold, lekerdezesi_hiba, mappa_rendezes::MappaRendezesiSor,
    olvasatlan::olvasatlan_utak, ut_betoltes, Hiba, Index,
};

/// A mappa ini-fájljai elsőbbségi sorrendben: a régi nevű csak a modern hiányában forrás.
const INI_NEVEK: [&str; 2] = [".picasa.ini", "Picasa.ini"];
const REJTETT_BESOROLAS: &str = "hidden folders";

/// A mappa ini-forrása a PicasaPy szabálya szerint.
pub(crate) struct MappaIni {
    /// Van-e ini-fájl a mappában (akkor is, ha nem olvasható).
    van: bool,
    /// A beolvasott tartalom; ini nélkül vagy olvasási hibánál `None`.
    pub(crate) dokumentum: Option<IniDocument>,
}

impl MappaIni {
    /// Hamis, ha van ini-fájl, de nem sikerült beolvasni vagy feldolgozni.
    pub(crate) fn olvashato(&self) -> bool {
        !self.van || self.dokumentum.is_some()
    }
}

pub(crate) fn ini_beolvas(mappa: &Path) -> MappaIni {
    let forras = INI_NEVEK
        .iter()
        .map(|nev| mappa.join(nev))
        .find(|ut| ut.is_file());
    MappaIni {
        van: forras.is_some(),
        dokumentum: forras
            .and_then(|ut| fs::read(ut).ok())
            .and_then(|bajtok| IniDocument::parse(&bajtok).ok()),
    }
}

/// A `mappak` tábla egy sorának a bejárásból és az ini-ből származó mezői.
pub(crate) struct MappaAdat {
    nev: String,
    /// Az ini kézi dátuma; ennek híján a képekből számolt dátum kerül a helyére.
    datum: Option<String>,
    has_ini: bool,
    /// Az ini szerinti rejtettség; `None`, ha nincs olvasható ini, ilyenkor a korábbi állapot él.
    rejtett: Option<bool>,
    /// Az ini mappa leírása és gyűjtemény-besorolása, az indexben megőrizve (#1021).
    leiras: Option<String>,
    kategoria: Option<String>,
    /// Igaz, ha az ini elérhetetlen mappa miatt nem olvasható: a korábbi sor
    /// dátuma, ini-jelzése, leírása és besorolása él tovább, nem nullázódik.
    megorzendo: bool,
}

impl MappaAdat {
    pub(crate) fn uj(nev: &str, ini: &MappaIni, megorzendo: bool) -> Self {
        let dokumentum = ini.dokumentum.as_ref();
        Self {
            nev: nev.to_string(),
            datum: dokumentum.and_then(datum_feluliras),
            has_ini: ini.van,
            rejtett: dokumentum.map(rejtett_besorolas),
            leiras: dokumentum
                .and_then(|doc| doc.section("Picasa"))
                .and_then(|szakasz| szakasz.get("description"))
                .filter(|szoveg| !szoveg.is_empty())
                .map(str::to_owned),
            kategoria: dokumentum.and_then(pr_ini::folder_category::read_folder_category),
            megorzendo,
        }
    }
}

/// Egy korábbi mappasor megőrzendő mezői elérhetetlen ini esetén (#1021).
struct KorabbiMappa {
    datum: Option<String>,
    has_ini: bool,
    leiras: Option<String>,
    kategoria: Option<String>,
}

/// A `mappak` tábla újraírása előtt kiolvasott jelzők, amelyeket a bejárás nem tud pótolni.
pub(crate) struct KorabbiJelzok {
    /// A rejtett mappák: ini híján ez az állapot él tovább.
    rejtett: HashSet<Vec<u8>>,
    /// Az olvasatlan mappák: a meglevő jelölés megmarad, az új képpel érintett mappa is jelölődik.
    olvasatlan: HashSet<Vec<u8>>,
    /// A korábbi mappasorok megőrzendő mezői elérhetetlen ini esetén (#1021).
    korabbi: HashMap<Vec<u8>, KorabbiMappa>,
}

pub(crate) fn korabbi_jelzok(
    kapcsolat: &Connection,
    regi_kepek: &HashMap<Vec<u8>, RegiKep>,
    cel_kepek: &BTreeMap<Vec<u8>, KepAdat>,
) -> Result<KorabbiJelzok, Hiba> {
    let mut olvasatlan = olvasatlan_utak(kapcsolat)?;
    for (ut, kep) in cel_kepek {
        if !regi_kepek.contains_key(ut) {
            olvasatlan.insert(crate::ut_bajtok(&kep.mappa));
        }
    }
    let mut statement = kapcsolat
        .prepare(
            "SELECT m.ut, m.datum, m.has_ini, f.leiras, f.kategoria \
             FROM mappak AS m LEFT JOIN mappa_fejlecek AS f ON f.ut = m.ut",
        )
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| {
            Ok((
                sor.get::<_, Vec<u8>>(0)?,
                KorabbiMappa {
                    datum: sor.get(1)?,
                    has_ini: sor.get(2)?,
                    leiras: sor.get(3)?,
                    kategoria: sor.get(4)?,
                },
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    let korabbi = sorok
        .map(|sor| sor.map_err(lekerdezesi_hiba))
        .collect::<Result<HashMap<_, _>, _>>()?;
    Ok(KorabbiJelzok {
        rejtett: rejtett_mappak(kapcsolat)?,
        olvasatlan,
        korabbi,
    })
}

fn rejtett_mappak(kapcsolat: &Connection) -> Result<HashSet<Vec<u8>>, Hiba> {
    let mut statement = kapcsolat
        .prepare("SELECT ut FROM mappak WHERE hidden")
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| sor.get::<_, Vec<u8>>(0))
        .map_err(lekerdezesi_hiba)?;
    sorok.map(|sor| sor.map_err(lekerdezesi_hiba)).collect()
}

/// A teljes frissítés előtt kiüríti a mappasorokat és a mellettük tárolt mezőket.
pub(crate) fn sorokat_torol(tx: &Transaction<'_>) -> Result<(), Hiba> {
    tx.execute_batch(
        "DELETE FROM mappak; DELETE FROM mappa_fejlecek; DELETE FROM kep_albumsorrend;",
    )
    .map_err(lekerdezesi_hiba)
}

pub(crate) fn mappak_beszur(
    tx: &Transaction<'_>,
    mappak: &BTreeMap<Vec<u8>, MappaAdat>,
    korabban: &KorabbiJelzok,
) -> Result<(), Hiba> {
    let mut statement = tx
        .prepare(
            "INSERT INTO mappak (ut, nev, datum, has_ini, hidden, unread) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .map_err(lekerdezesi_hiba)?;
    let mut fejlec = tx
        .prepare(
            "INSERT OR REPLACE INTO mappa_fejlecek (ut, leiras, kategoria) VALUES (?1, ?2, ?3)",
        )
        .map_err(lekerdezesi_hiba)?;
    for (ut, adat) in mappak {
        let rejtett = adat
            .rejtett
            .unwrap_or_else(|| korabban.rejtett.contains(ut));
        let olvasatlan = korabban.olvasatlan.contains(ut);
        // elérhetetlen ini esetén a korábbi sor mezői élnek tovább (#1021)
        let korabbi = adat.megorzendo.then(|| korabban.korabbi.get(ut)).flatten();
        statement
            .execute(params![
                ut,
                adat.nev,
                adat.datum
                    .as_ref()
                    .or(korabbi.and_then(|k| k.datum.as_ref())),
                korabbi.map_or(adat.has_ini, |k| k.has_ini),
                rejtett,
                olvasatlan
            ])
            .map_err(lekerdezesi_hiba)?;
        let leiras = adat
            .leiras
            .as_ref()
            .or(korabbi.and_then(|k| k.leiras.as_ref()));
        let kategoria = adat
            .kategoria
            .as_ref()
            .or(korabbi.and_then(|k| k.kategoria.as_ref()));
        if leiras.is_some() || kategoria.is_some() {
            fejlec
                .execute(params![ut, leiras, kategoria])
                .map_err(lekerdezesi_hiba)?;
        }
    }
    Ok(())
}

/// Az ini-ben dátum nélküli mappa dátuma a legrégebbi kép ideje: a kézi képdátum
/// (`taken_at_override`), ennek híján az EXIF-felvételi idő (`taken_at`), különben az első
/// látáskor befagyasztott fájlidő (`first_seen_mtime_ns`) vagy annak híján az élő fájlidő
/// helyi időben.
pub(crate) fn szamitott_datumok_kitoltese(tx: &Transaction<'_>) -> Result<(), Hiba> {
    tx.execute(
        "UPDATE mappak SET datum = (
            SELECT MIN(COALESCE(
                COALESCE(k.taken_at_override, k.taken_at),
                strftime('%Y-%m-%dT%H:%M:%S',
                         COALESCE(k.first_seen_mtime_ns, k.mtime_ns) / 1000000000,
                         'unixepoch', 'localtime')
            ))
            FROM kepek AS k WHERE k.mappa = mappak.ut
         ) WHERE datum IS NULL",
        [],
    )
    .map_err(lekerdezesi_hiba)?;
    Ok(())
}

pub(crate) fn rendezesi_sorok(
    kapcsolat: &Connection,
    include_hidden: bool,
) -> Result<Vec<MappaRendezesiSor>, Hiba> {
    let mut statement = kapcsolat
        .prepare(
            "SELECT m.ut, m.datum,
                    COUNT(CASE WHEN ?1 OR k.hidden = 0 THEN k.ut END),
                    COALESCE(SUM(k.meret), 0), COALESCE(MAX(k.mtime_ns), 0)
             FROM mappak AS m LEFT JOIN kepek AS k ON k.mappa = m.ut
             WHERE ?1 OR m.hidden = 0
             GROUP BY m.ut, m.datum
             HAVING m.has_ini = 0 OR COUNT(k.ut) > 0
             ORDER BY m.ut",
        )
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([include_hidden], |sor| {
            Ok((
                sor.get::<_, Vec<u8>>(0)?,
                sor.get::<_, Option<String>>(1)?,
                sor.get::<_, i64>(2)?,
                sor.get::<_, i64>(3)?,
                sor.get::<_, i64>(4)?,
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    let sorok = sorok
        .map(|sor| {
            let (ut, datum, kep_db, osszmeret, utolso_valtozas) = sor.map_err(lekerdezesi_hiba)?;
            let ut = ut_betoltes(&ut)?;
            Ok(MappaRendezesiSor {
                nev: mappa_nev(&ut),
                ut: ut.to_string_lossy().into_owned(),
                kategoria: ini_beolvas(&ut)
                    .dokumentum
                    .as_ref()
                    .and_then(pr_ini::folder_category::read_folder_category),
                kep_db: u64::try_from(kep_db).map_err(|hiba| Hiba::Schema(hiba.to_string()))?,
                datum,
                osszmeret: u64::try_from(osszmeret)
                    .map_err(|hiba| Hiba::Schema(hiba.to_string()))?,
                utolso_valtozas: i128::from(utolso_valtozas),
            })
        })
        .collect::<Result<Vec<_>, Hiba>>()?;
    Ok(utvonal_szerint(sorok))
}

/// A sorok a PicasaPy `ORDER BY f.path` sorrendjében, az útvonal UTF-8 bájtjai szerint. A tárolt
/// bájtsor Windowson UTF-16LE, annak a sorrendje ettől eltér.
fn utvonal_szerint(mut sorok: Vec<MappaRendezesiSor>) -> Vec<MappaRendezesiSor> {
    sorok.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    sorok
}

/// A `[Picasa]` `P2category` (ennek híján a régi `category`) értéke `Hidden Folders`-e, a PicasaPy
/// `read_folder_category` és `is_hidden_folders_category` szabálya szerint.
pub(crate) fn rejtett_besorolas(dokumentum: &IniDocument) -> bool {
    let Some(szakasz) = dokumentum.section("Picasa") else {
        return false;
    };
    ["P2category", "category"]
        .into_iter()
        .filter_map(|kulcs| szakasz.get(kulcs))
        .map(str::trim)
        .find(|ertek| !ertek.is_empty())
        .is_some_and(|ertek| casefold(ertek) == REJTETT_BESOROLAS)
}

/// Egy mappa tárolt fejléce: a leírás és a besorolás.
type MappaFejlec = (Option<String>, Option<String>);

impl Index {
    /// Csak olvasásra nyitja a meglevő indexet, 5 másodperces várakozással (#996).
    pub fn megnyit_olvasasra(fajl: &Path) -> Result<Self, Hiba> {
        let flags =
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let kapcsolat =
            Connection::open_with_flags(fajl, flags).map_err(|h| Hiba::Megnyitas(h.to_string()))?;
        kapcsolat
            .busy_timeout(std::time::Duration::from_secs(5))
            .map_err(|h| Hiba::Megnyitas(h.to_string()))?;
        let verzio: i64 = kapcsolat
            .query_row("PRAGMA user_version", [], |sor| sor.get(0))
            .map_err(|h| Hiba::Megnyitas(h.to_string()))?;
        if verzio != crate::SHEMA_VERZIO {
            return Err(Hiba::Megnyitas(format!(
                "az index sémaverziója {verzio}, az elvárt {}",
                crate::SHEMA_VERZIO
            )));
        }
        crate::index_letrehozasa(kapcsolat, fajl, Vec::new())
    }
    /// A mappák indexben megőrzött leírása és besorolása útvonal szerint (#1021):
    /// elérhetetlen mappa induláskor ebből kapja vissza a fejlécét.
    pub fn mappa_leirasok(&self) -> Result<HashMap<PathBuf, MappaFejlec>, Hiba> {
        let mut statement = self
            .kapcsolat
            .prepare(
                "SELECT m.ut, f.leiras, f.kategoria \
                 FROM mappak AS m LEFT JOIN mappa_fejlecek AS f ON f.ut = m.ut",
            )
            .map_err(lekerdezesi_hiba)?;
        let sorok = statement
            .query_map([], |sor| {
                Ok((
                    sor.get::<_, Vec<u8>>(0)?,
                    sor.get::<_, Option<String>>(1)?,
                    sor.get::<_, Option<String>>(2)?,
                ))
            })
            .map_err(lekerdezesi_hiba)?;
        let mut eredmeny = HashMap::new();
        for sor in sorok {
            let (ut, leiras, kategoria) = sor.map_err(lekerdezesi_hiba)?;
            eredmeny.insert(ut_betoltes(&ut)?, (leiras, kategoria));
        }
        Ok(eredmeny)
    }

    /// A `.picasa.ini` kézi mappadátuma ISO napként (a PicasaPy `read_folder_date_override`-ja).
    pub fn ini_mappadatum(dokumentum: &IniDocument) -> Option<String> {
        datum_feluliras(dokumentum)
    }

    /// Egy mappa dátumát a mentett `.picasa.ini` kézi dátumából, annak híján a képekből
    /// számolja újra (#968). A bejárás nélkül is érvényes; az ismeretlen mappa nem hiba.
    pub fn mappa_datumot_frissit(&mut self, mappa: &Path) -> Result<(), Hiba> {
        let kezi = ini_beolvas(mappa)
            .dokumentum
            .as_ref()
            .and_then(datum_feluliras);
        let tx = self
            .kapcsolat
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(lekerdezesi_hiba)?;
        tx.execute(
            "UPDATE mappak SET datum = ?1 WHERE ut = ?2",
            params![kezi, crate::ut_bajtok(mappa)],
        )
        .map_err(lekerdezesi_hiba)?;
        szamitott_datumok_kitoltese(&tx)?;
        tx.commit().map_err(lekerdezesi_hiba)
    }
}

pub(crate) fn datum_feluliras(dokumentum: &IniDocument) -> Option<String> {
    let ertek = dokumentum.section("Picasa")?.get("date")?.trim();
    if ervenyes_iso_datum(ertek) {
        return Some(ertek.to_string());
    }
    variant_datum(ertek)
}

/// A Picasa OLE Variant-ideje (napok 1899-12-30 óta) ISO napként: a PicasaPy `^\d+(\.\d+)?$`
/// alakja, 1 és 73500 közötti értékkel.
fn variant_datum(ertek: &str) -> Option<String> {
    let szamjegyek = match ertek.split_once('.') {
        Some((egesz, tort)) => csak_szamjegy(egesz) && csak_szamjegy(tort),
        None => csak_szamjegy(ertek),
    };
    if !szamjegyek {
        return None;
    }
    let napok = ertek.parse::<f64>().ok()?;
    (1.0..=73_500.0)
        .contains(&napok)
        .then(|| nap_datum(napok.floor() as i64 - 25_569))
}

fn csak_szamjegy(resz: &str) -> bool {
    !resz.is_empty() && resz.bytes().all(|bajt| bajt.is_ascii_digit())
}

fn ervenyes_iso_datum(ertek: &str) -> bool {
    let bajtok = ertek.as_bytes();
    if bajtok.len() != 10
        || bajtok[4] != b'-'
        || bajtok[7] != b'-'
        || bajtok
            .iter()
            .enumerate()
            .any(|(index, bajt)| index != 4 && index != 7 && !bajt.is_ascii_digit())
    {
        return false;
    }
    let ev = ertek[0..4].parse::<i64>().unwrap_or_default();
    let honap = ertek[5..7].parse::<i64>().unwrap_or_default();
    let nap = ertek[8..10].parse::<i64>().unwrap_or_default();
    let napok = match honap {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if szokoev(ev) => 29,
        2 => 28,
        _ => return false,
    };
    // a Python `datetime` legkisebb éve 1
    ev >= 1 && (1..=napok).contains(&nap)
}

fn szokoev(ev: i64) -> bool {
    ev % 4 == 0 && (ev % 100 != 0 || ev % 400 == 0)
}

fn nap_datum(napok: i64) -> String {
    let napok = napok + 719_468;
    let era = if napok >= 0 {
        napok / 146_097
    } else {
        (napok - 146_096) / 146_097
    };
    let nap_era = napok - era * 146_097;
    let ev_era = (nap_era - nap_era / 1_460 + nap_era / 36_524 - nap_era / 146_096) / 365;
    let mut ev = ev_era + era * 400;
    let ev_napja = nap_era - (365 * ev_era + ev_era / 4 - ev_era / 100);
    let honap_kezdet = (5 * ev_napja + 2) / 153;
    let nap = ev_napja - (153 * honap_kezdet + 2) / 5 + 1;
    let honap = honap_kezdet + if honap_kezdet < 10 { 3 } else { -9 };
    ev += i64::from(honap <= 2);
    format!("{ev:04}-{honap:02}-{nap:02}")
}

/// A PicasaPy `split(r"[/\\]")[-1]` szabálya: záró elválasztónál (gyökérnél) üres.
fn mappa_nev(ut: &Path) -> String {
    ut.to_string_lossy()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tesztek {
    use super::{datum_feluliras, ervenyes_iso_datum, mappa_nev, utvonal_szerint};
    use crate::mappa_rendezes::MappaRendezesiSor;
    use pr_ini::IniDocument;
    use std::path::Path;

    fn datum(ertek: &str) -> Result<Option<String>, String> {
        IniDocument::parse(format!("[Picasa]\ndate={ertek}\n").as_bytes())
            .map(|dokumentum| datum_feluliras(&dokumentum))
            .map_err(|hiba| hiba.to_string())
    }

    #[test]
    fn a_picasapy_altal_elutasitott_datumot_nem_fogadja_el() -> Result<(), String> {
        for ertek in [
            "2023-02-29",
            "0000-01-01",
            "46269.",
            ".5",
            "46269.3.1",
            "0.5",
            "73500.1",
            "46269,5",
            "4.6e4",
            "+46269",
            "inf",
            "nan",
        ] {
            assert_eq!(datum(ertek)?, None, "bemenet: {ertek}");
        }
        Ok(())
    }

    #[test]
    fn a_picasapy_altal_elfogadott_hatarerteket_atveszi() -> Result<(), String> {
        for (ertek, vart) in [
            ("0001-01-01", "0001-01-01"),
            ("46269", "2026-09-04"),
            ("1", "1899-12-31"),
            ("73500", "2101-03-26"),
            ("  46269  ", "2026-09-04"),
        ] {
            assert_eq!(datum(ertek)?.as_deref(), Some(vart), "bemenet: {ertek}");
        }
        Ok(())
    }

    #[test]
    fn a_sorok_utf8_utvonal_szerint_allnak_a_tarolt_bajtsorrendtol_fuggetlenul() {
        let sor = |ut: &str| MappaRendezesiSor {
            nev: mappa_nev(Path::new(ut)),
            ut: ut.to_string(),
            kep_db: 1,
            datum: None,
            osszmeret: 0,
            utolso_valtozas: 0,
            kategoria: None,
        };
        // a Windowson tárolt UTF-16LE bájtsorrend az `Ő`-t a `Pa` elé tenné
        let rendezett = utvonal_szerint(vec![sor("k/Ő"), sor("k/Za"), sor("k/Pa")]);

        assert_eq!(
            rendezett.iter().map(|sor| &sor.ut).collect::<Vec<_>>(),
            ["k/Pa", "k/Za", "k/Ő"]
        );
    }

    #[test]
    fn a_mappanev_a_picasapy_szerint_az_utolso_utvonaltag() {
        for (ut, vart) in [("/a/b", "b"), ("a\\b", "b"), ("/", ""), ("/a/", "")] {
            assert_eq!(mappa_nev(Path::new(ut)), vart, "útvonal: {ut}");
        }
    }

    #[test]
    fn a_mappa_datuma_a_mentett_ini_szerint_frissul() -> Result<(), Box<dyn std::error::Error>> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!("pr-index-datum-{}", std::process::id()));
        let mappa = gyoker.join("nyar");
        std::fs::create_dir_all(&mappa)?;
        let mut index = crate::Index::megnyit(&gyoker.join("index.sqlite"))?;
        index.frissit(&[pr_scan::Mappa {
            ut: mappa.clone(),
            nev: "nyar".into(),
            fotok: vec![pr_scan::Foto {
                ut: mappa.join("a.jpg"),
                meret: 12,
                mtime_ns: 34,
            }],
        }])?;
        let datum = |index: &crate::Index| -> Result<Option<String>, crate::Hiba> {
            Ok(index
                .mappa_rendezesi_sorok(false)?
                .into_iter()
                .find_map(|sor| sor.datum))
        };

        std::fs::write(mappa.join(".picasa.ini"), "[Picasa]\ndate=45488.000000\n")?;
        index.mappa_datumot_frissit(&mappa)?;
        let kezi = datum(&index)?;
        std::fs::write(mappa.join(".picasa.ini"), "[Picasa]\n")?;
        index.mappa_datumot_frissit(&mappa)?;
        let szamolt = datum(&index)?;

        // Windowson a nyitott adatbázisfájl nem törölhető
        drop(index);
        std::fs::remove_dir_all(&gyoker)?;
        assert_eq!(kezi.as_deref(), Some("2024-07-15"));
        assert!(
            szamolt.is_some_and(|d| d.starts_with("1970-01-01")),
            "a törölt kézi dátum helyén a képekből számolt áll"
        );
        Ok(())
    }

    /// Lecsatolt mappa kézi dátuma, leírása, besorolása és a kép ini-mezői az
    /// indexből élnek tovább, nem tűnnek el (#1021).
    #[test]
    fn a_lecsatolt_mappa_szerkesztesei_megmaradnak() -> Result<(), Box<dyn std::error::Error>> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!("pr-index-lecsatolt-{}", std::process::id()));
        let mappa = gyoker.join("kulso");
        std::fs::create_dir_all(&mappa)?;
        std::fs::write(mappa.join("a.jpg"), b"ures-kep")?;
        std::fs::write(
            mappa.join(".picasa.ini"),
            "[Picasa]\ndate=2020-01-02\ndescription=Nyári leírás\nP2category=Projektek\n\
             [a.jpg]\nstar=yes\nhidden=yes\ncaption=Parti\nkeywords=nyár,part\n\
             rotate=rotate(1)\nflipped=flipped(1)\nfilters=szepia\ngeotag=47.5,19.0\n\
             albums=nyar\nalbumorder=nyar:1.5\n",
        )?;
        let mappak = vec![pr_scan::Mappa {
            ut: mappa.clone(),
            nev: "kulso".into(),
            fotok: vec![pr_scan::Foto {
                ut: mappa.join("a.jpg"),
                meret: 8,
                mtime_ns: 1_700_000_000_000_000_000,
            }],
        }];
        let mut index = crate::Index::megnyit(&gyoker.join("index.sqlite"))?;
        index.frissit(&mappak)?;
        // lecsatolás: üres csatolási pont marad, a megtartott lista frissül újra
        std::fs::rename(&mappa, gyoker.join("kulso-el"))?;
        std::fs::create_dir(&mappa)?;
        index.frissit(&mappak)?;
        let mappasor: (Option<String>, i64, Option<String>, Option<String>) =
            index.kapcsolat.query_row(
                "SELECT m.datum, m.has_ini, f.leiras, f.kategoria \
                 FROM mappak AS m LEFT JOIN mappa_fejlecek AS f ON f.ut = m.ut",
                [],
                |sor| Ok((sor.get(0)?, sor.get(1)?, sor.get(2)?, sor.get(3)?)),
            )?;
        let kepsor: (
            i64,
            i64,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        ) = index.kapcsolat.query_row(
            "SELECT rotate_steps, flip_flags, filters, caption_ini, keywords_ini, \
                 geotag_ini FROM kepek",
            [],
            |sor| {
                Ok((
                    sor.get(0)?,
                    sor.get(1)?,
                    sor.get(2)?,
                    sor.get(3)?,
                    sor.get(4)?,
                    sor.get(5)?,
                ))
            },
        )?;
        let leirasok = index.mappa_leirasok()?;
        drop(index);
        std::fs::remove_dir_all(&gyoker)?;
        assert_eq!(
            mappasor,
            (
                Some("2020-01-02".into()),
                1,
                Some("Nyári leírás".into()),
                Some("Projektek".into())
            ),
            "a kézi dátum, a leírás vagy a besorolás elveszett"
        );
        assert_eq!(
            kepsor,
            (
                1,
                1,
                Some("szepia".into()),
                Some("Parti".into()),
                Some("nyár,part".into()),
                Some("47.5,19.0".into())
            ),
            "a kép ini-mezői elvesztek vagy nem a helyükön állnak"
        );
        assert_eq!(
            leirasok.get(&mappa),
            Some(&(Some("Nyári leírás".into()), Some("Projektek".into()))),
            "a leírás induláskor nem olvasható vissza az indexből"
        );
        Ok(())
    }

    #[test]
    fn a_mappa_datumat_iso_es_variant_alakban_is_beolvassa() -> Result<(), String> {
        assert_eq!(datum("2024-02-29")?.as_deref(), Some("2024-02-29"));
        assert_eq!(datum("46269.390486")?.as_deref(), Some("2026-09-04"));
        assert!(!ervenyes_iso_datum("2024-02-30"));
        Ok(())
    }
}
