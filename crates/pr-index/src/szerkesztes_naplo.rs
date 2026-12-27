//! A szerkesztés-napló (PicasaPy `edit/edit_journal.py`, #644): a saját `filters=` írásaink a
//! gyorstárban, az index mellett, hogy egy külső program felülírását észrevegyük és
//! visszaállíthassuk. A fájl formátuma a PicasaPy-é; minden művelete lemezt ér, ezért a hívó
//! háttérszálon futtatja. A `.picasa.ini`-t itt is csak a `pr-ini` írja.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde_json::{json, Value};

/// A napló fájlneve a gyorstárban.
pub const NAPLO_FAJL: &str = "edit-journal.json";

/// A kép útja és az utoljára általunk kiírt lánc.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bejegyzes {
    pub foto: PathBuf,
    pub lanc: String,
}

/// Képút → (lánc, a mentés ideje).
type Naplo = BTreeMap<String, (String, String)>;

/// Hiányzó vagy sérült fájlnál üres napló: a védelem veszik el, a képek nem.
fn betolt(ut: &Path) -> Naplo {
    let Ok(szoveg) = std::fs::read_to_string(ut) else {
        return Naplo::new();
    };
    let Ok(Value::Object(nyers)) = serde_json::from_str::<Value>(&szoveg) else {
        return Naplo::new();
    };
    nyers
        .into_iter()
        .filter_map(|(kulcs, ertek)| {
            let lanc = ertek.get("chain")?.as_str()?.to_owned();
            let mentve = ertek.get("saved_at")?.as_str()?.to_owned();
            Some((kulcs, (lanc, mentve)))
        })
        .collect()
}

/// Atomikus kiírás egy ideiglenes fájlon át, a PicasaPy `indent=1` alakjában.
fn kiir(ut: &Path, naplo: &Naplo) -> io::Result<()> {
    let ertek: serde_json::Map<String, Value> = naplo
        .iter()
        .map(|(kulcs, (lanc, mentve))| (kulcs.clone(), json!({"chain": lanc, "saved_at": mentve})))
        .collect();
    // a szövegekben nincs nyers sortörés, ezért a behúzás soronként felezhető
    let szoveg: Vec<String> = serde_json::to_string_pretty(&Value::Object(ertek))?
        .lines()
        .map(|sor| {
            let tartalom = sor.trim_start_matches(' ');
            format!("{}{tartalom}", " ".repeat((sor.len() - tartalom.len()) / 2))
        })
        .collect();
    if let Some(mappa) = ut.parent() {
        std::fs::create_dir_all(mappa)?;
    }
    let ideiglenes = ut.with_extension("json.tmp");
    std::fs::write(&ideiglenes, szoveg.join("\n"))?;
    std::fs::rename(&ideiglenes, ut)
}

/// A kép ini-fájlja és szakasza.
fn ini_es_szakasz(foto: &Path) -> Option<(PathBuf, String)> {
    let ini = foto.parent()?.join(".picasa.ini");
    let szakasz = foto.file_name()?.to_string_lossy().into_owned();
    Some((ini, szakasz))
}

/// A `filters=` érték a mappa ini-jéből; hiányzó fájlnál üres, olvashatatlannál hiba.
fn lanc_olvasasa(ini: &Path, szakasz: &str) -> io::Result<String> {
    if ini.exists() && !ini.is_file() {
        std::fs::read(ini)?;
    }
    let dokumentum = pr_ini::iras::betolt_vagy_ures(ini)?;
    Ok(dokumentum
        .section(szakasz)
        .and_then(|szakasz| szakasz.get("filters"))
        .unwrap_or_default()
        .to_owned())
}

/// Több szál is naplóz: a zár a teljes olvasás, módosítás, írás kört fedi.
static ZAR: Mutex<()> = Mutex::new(());

/// A kép most kiírt láncának felvétele; üres láncnál a bejegyzés törlődik (a felhasználó maga
/// vonta vissza, nincs mit védeni). A mentés idejét a hívó adja.
pub fn rogzit(naplo_ut: &Path, foto: &Path, lanc: &str, mentve: &str) -> io::Result<()> {
    let _zar = ZAR.lock().unwrap_or_else(PoisonError::into_inner);
    let mut naplo = betolt(naplo_ut);
    let kulcs = foto.to_string_lossy().into_owned();
    if lanc.trim().is_empty() {
        if naplo.remove(&kulcs).is_none() {
            return Ok(());
        }
    } else {
        naplo.insert(kulcs, (lanc.to_owned(), mentve.to_owned()));
    }
    kiir(naplo_ut, &naplo)
}

/// Egy köteg képeinek felvétele a mappáik ini-jében álló lánccal: a napló egyszer íródik,
/// ezért sok képnél sem lassítja a köteget.
pub fn rogzit_sok_lemezrol(naplo_ut: &Path, fotok: &[PathBuf], mentve: &str) -> io::Result<()> {
    let mut mappak: HashMap<PathBuf, pr_ini::IniDocument> = HashMap::new();
    let mut lancok = Vec::with_capacity(fotok.len());
    for foto in fotok {
        let Some((ini, szakasz)) = ini_es_szakasz(foto) else {
            continue;
        };
        if !mappak.contains_key(&ini) {
            let dokumentum = pr_ini::iras::betolt_vagy_ures(&ini)?;
            mappak.insert(ini.clone(), dokumentum);
        }
        let lanc = mappak
            .get(&ini)
            .and_then(|dokumentum| dokumentum.section(&szakasz))
            .and_then(|szakasz| szakasz.get("filters"))
            .unwrap_or_default()
            .to_owned();
        lancok.push((foto.to_string_lossy().into_owned(), lanc));
    }
    let _zar = ZAR.lock().unwrap_or_else(PoisonError::into_inner);
    let mut naplo = betolt(naplo_ut);
    for (kulcs, lanc) in lancok {
        if lanc.trim().is_empty() {
            naplo.remove(&kulcs);
        } else {
            naplo.insert(kulcs, (lanc, mentve.to_owned()));
        }
    }
    kiir(naplo_ut, &naplo)
}

/// Mint a `rogzit`, a mappa ini-jében álló lánccal: ahol a művelet maga alakítja a láncot.
pub fn rogzit_lemezrol(naplo_ut: &Path, foto: &Path, mentve: &str) -> io::Result<()> {
    let Some((ini, szakasz)) = ini_es_szakasz(foto) else {
        return Ok(());
    };
    rogzit(naplo_ut, foto, &lanc_olvasasa(&ini, &szakasz)?, mentve)
}

/// A kép naplózott bejegyzése a napló mostani állapotában.
pub fn bejegyzes(naplo_ut: &Path, foto: &Path) -> Option<Bejegyzes> {
    let (lanc, _) = betolt(naplo_ut).remove(foto.to_string_lossy().as_ref())?;
    (!lanc.trim().is_empty()).then(|| Bejegyzes {
        foto: foto.to_path_buf(),
        lanc,
    })
}

/// A mappák, amelyeknek van naplózott képe.
pub fn naplozott_mappak(naplo_ut: &Path) -> HashSet<PathBuf> {
    betolt(naplo_ut)
        .into_keys()
        .filter_map(|kulcs| PathBuf::from(kulcs).parent().map(Path::to_path_buf))
        .collect()
}

/// A lánc műveletei halmazként: a Picasa más sorrendben is kiírhatja.
fn muveletek(lanc: &str) -> BTreeSet<(String, &str)> {
    lanc.split(';')
        .filter(|tag| !tag.is_empty())
        .map(|tag| {
            let (nev, mezok) = tag.split_once('=').unwrap_or((tag, ""));
            (nev.to_lowercase(), mezok)
        })
        .collect()
}

/// Elveszett-e a saját lánc bármelyik művelete. A hozzáfűzés nem veszteség.
fn elveszett(sajat: &str, mostani: &str) -> bool {
    !muveletek(sajat).is_subset(&muveletek(mostani))
}

/// A megadott mappák naplózott képei közül azok, amelyek lánca eltűnt, útvonal szerint.
pub fn elveszettek(naplo_ut: &Path, mappak: &HashSet<PathBuf>) -> Vec<Bejegyzes> {
    betolt(naplo_ut)
        .into_iter()
        .filter_map(|(kulcs, (lanc, _))| {
            let foto = PathBuf::from(kulcs);
            if !mappak.contains(foto.parent()?) || !foto.is_file() {
                return None;
            }
            let (ini, szakasz) = ini_es_szakasz(&foto)?;
            let mostani = lanc_olvasasa(&ini, &szakasz).ok()?;
            elveszett(&lanc, &mostani).then_some(Bejegyzes { foto, lanc })
        })
        .collect()
}

/// A naplózott lánc visszaírása; csak a `filters=` kulcs változik.
pub fn visszaallit(bejegyzes: &Bejegyzes) -> io::Result<()> {
    let Some((ini, szakasz)) = ini_es_szakasz(&bejegyzes.foto) else {
        return Ok(());
    };
    let ini = pr_ini::iras::forras_utvonal(&ini).unwrap_or(ini);
    pr_ini::iras::dokumentum_frissit(&ini, true, |dokumentum| {
        dokumentum.ertek_beallitva(&szakasz, "filters", &bejegyzes.lanc)
    })?;
    Ok(())
}

#[cfg(test)]
#[path = "szerkesztes_naplo_tesztek.rs"]
mod tesztek;
