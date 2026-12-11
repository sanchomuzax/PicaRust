//! A központi `contacts/contacts.xml` névjegytár olvasása, írása és egyesítése (`contacts_xml.py`).

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

use crate::casefold::casefold;
use crate::pmp_contacts::parse_contact_entries;
use crate::pmp_idozona::helyi_eltolas;
use crate::pmp_iso_ido::ervenyes_tz_iso8601;

static ATMENETI_SZAMLALO: AtomicU64 = AtomicU64::new(0);

/// Egy központi névjegy a mért vagy az Atom-alakú `contacts.xml`-ből.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ContactXmlEntry {
    pub person_id: String,
    pub name: String,
    pub gaia_id: String,
    pub modified_time: String,
    pub local_contact: String,
}

/// A központi `contacts/contacts.xml` fájl útja az index útvonalából.
pub fn central_contacts_path(index_path: &Path) -> PathBuf {
    index_path
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join("contacts")
        .join("contacts.xml")
}

/// A mért `contacts/contact` vagy az Atom `feed/entry` alak feldolgozása.
pub fn parse_contacts_xml(xml_text: &str) -> Result<Vec<ContactXmlEntry>, String> {
    let nyers =
        parse_contact_entries(xml_text).map_err(|()| "Érvénytelen contacts.xml".to_string())?;
    Ok(nyers
        .into_iter()
        .map(|elem| ContactXmlEntry {
            person_id: elem.person_id,
            name: elem.name,
            gaia_id: elem.gaia_id,
            modified_time: elem.modified_time,
            local_contact: elem.local_contact,
        })
        .collect())
}

/// Beolvassa a `contacts.xml`-t, vagy üres listát ad, ha a fájl nem létezik.
pub fn load_contacts_xml(path: &Path) -> Result<Vec<ContactXmlEntry>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let tartalom = fs::read_to_string(path).map_err(|hiba| hiba.to_string())?;
    parse_contacts_xml(&tartalom)
}

/// A központi XML-alak sorosítása (`serialize_contacts_xml`).
pub fn serialize_contacts_xml(entries: &[ContactXmlEntry]) -> Result<String, String> {
    let mut kimenet = String::from("<?xml version='1.0' encoding='utf-8'?>\n<contacts");
    if entries.is_empty() {
        kimenet.push_str(" />\n");
        return Ok(kimenet);
    }
    kimenet.push_str(">\n");
    for entry in entries {
        if !ervenyes_contact_id(&entry.person_id) {
            return Err("A contacts.xml azonosítója 1-16 hex jegy legyen.".to_string());
        }
        if !ervenyes_tz_iso8601(&entry.modified_time) {
            return Err(
                "A contacts.xml módosítási ideje legyen időzónával ellátott ISO-8601.".to_string(),
            );
        }
        if entry.local_contact != "1" {
            return Err("A helyi névjegynél local_contact=1 kell.".to_string());
        }
        kimenet.push_str(" <contact id=\"");
        xml_attrib_ir(&mut kimenet, &entry.person_id.to_ascii_lowercase());
        kimenet.push_str("\" name=\"");
        xml_attrib_ir(&mut kimenet, &entry.name);
        kimenet.push_str("\" modified_time=\"");
        xml_attrib_ir(&mut kimenet, &entry.modified_time);
        kimenet.push_str("\" local_contact=\"");
        xml_attrib_ir(&mut kimenet, &entry.local_contact);
        kimenet.push_str("\" />\n");
    }
    kimenet.push_str("</contacts>\n");
    Ok(kimenet)
}

/// A központi tár atomikus mentése a specifikált XML-alakban.
pub fn save_contacts_xml(path: &Path, entries: &[ContactXmlEntry]) -> Result<(), String> {
    let tartalom = serialize_contacts_xml(entries)?;
    atomikus_iras(path, tartalom.as_bytes()).map_err(|hiba| hiba.to_string())
}

/// A Picasa-profil névjegyeinek egyesítése a központi névtárba (`merge_contacts_xml`).
///
/// Azonosító szerint egyesít: a profil neve nyer az azonos azonosítójú központi bejegyzéssel
/// szemben, a többi meglévő névjegy megmarad.
pub fn merge_contacts_xml(source_path: &Path, central_path: &Path) -> Result<usize, String> {
    merge_contacts_xml_az_idovel(source_path, central_path, aktualis_helyi_iso)
}

/// A PicasaPy-időbélyeggel egyesíti a névjegyeket; a hívó adja meg a helyi időbélyeg-forrást.
pub(crate) fn merge_contacts_xml_az_idovel(
    source_path: &Path,
    central_path: &Path,
    most: impl FnOnce() -> String,
) -> Result<usize, String> {
    if feloldott_ut(source_path) == feloldott_ut(central_path) {
        return Ok(0);
    }
    let incoming = load_contacts_xml(source_path)?;
    if incoming.is_empty() {
        return Ok(0);
    }

    let mut entries = load_contacts_xml(central_path)?;
    let mut positions = HashMap::<String, usize>::new();
    for (index, contact) in entries.iter().enumerate() {
        positions.insert(casefold(&contact.person_id), index);
    }

    let now = most();
    let mut changed = 0_usize;
    for contact in incoming {
        if !ervenyes_contact_id(&contact.person_id) {
            continue;
        }
        let key = casefold(&contact.person_id);
        let modified_time = if ervenyes_tz_iso8601(&contact.modified_time) {
            contact.modified_time
        } else {
            now.clone()
        };
        match positions.get(&key).copied() {
            None => {
                positions.insert(key, entries.len());
                entries.push(ContactXmlEntry {
                    person_id: contact.person_id,
                    name: contact.name,
                    gaia_id: String::new(),
                    modified_time,
                    local_contact: "1".to_string(),
                });
                changed += 1;
            }
            Some(pos) => {
                if entries[pos].name != contact.name {
                    entries[pos].name = contact.name;
                    entries[pos].modified_time = now.clone();
                    entries[pos].local_contact = "1".to_string();
                    changed += 1;
                }
            }
        }
    }

    if changed > 0 {
        save_contacts_xml(central_path, &entries)?;
    }
    Ok(changed)
}

fn ervenyes_contact_id(id: &str) -> bool {
    (1..=16).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_hexdigit())
}

fn xml_attrib_ir(cel: &mut String, ertek: &str) {
    for ch in ertek.chars() {
        match ch {
            '&' => cel.push_str("&amp;"),
            '<' => cel.push_str("&lt;"),
            '>' => cel.push_str("&gt;"),
            '"' => cel.push_str("&quot;"),
            '\n' => cel.push_str("&#10;"),
            '\r' => cel.push_str("&#13;"),
            '\t' => cel.push_str("&#09;"),
            _ => cel.push(ch),
        }
    }
}

fn aktualis_helyi_iso() -> String {
    let masodperc = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |ido| i64::try_from(ido.as_secs()).unwrap_or(0));
    let eltolas = helyi_eltolas(masodperc)
        .or_else(|| sqlite_helyi_eltolas(masodperc))
        .unwrap_or(0);
    let helyi = masodperc.saturating_add(i64::from(eltolas));
    let (ev, ho, nap, ora, perc, mp) = bontas_masodpercbol(helyi);
    let elojel = if eltolas >= 0 { '+' } else { '-' };
    let abs_eltolas = eltolas.unsigned_abs();
    let z_ora = abs_eltolas / 3600;
    let z_perc = (abs_eltolas % 3600) / 60;
    format!("{ev:04}-{ho:02}-{nap:02}T{ora:02}:{perc:02}:{mp:02}{elojel}{z_ora:02}:{z_perc:02}")
}

fn sqlite_helyi_eltolas(masodperc: i64) -> Option<i32> {
    let kapcsolat = Connection::open_in_memory().ok()?;
    let eltolas: i64 = kapcsolat
        .query_row(
            "SELECT CAST(strftime('%s', strftime('%Y-%m-%d %H:%M:%S', ?1, 'unixepoch', 'localtime')) AS INTEGER) - ?1",
            [masodperc],
            |sor| sor.get(0),
        )
        .ok()?;
    i32::try_from(eltolas).ok()
}

fn bontas_masodpercbol(masodperc: i64) -> (i64, u32, u32, u32, u32, u32) {
    let napok = masodperc.div_euclid(86_400);
    let napi_mp = u32::try_from(masodperc.rem_euclid(86_400)).unwrap_or(0);
    let ora = napi_mp / 3600;
    let perc = (napi_mp % 3600) / 60;
    let mp = napi_mp % 60;
    // Howard Hinnant polgári naptári átváltója (1970-01-01 = 0).
    let z = napok + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp_honap = (5 * doy + 2) / 153;
    let d = doy - (153 * mp_honap + 2) / 5 + 1;
    let m = if mp_honap < 10 {
        mp_honap + 3
    } else {
        mp_honap - 9
    };
    let ev = y + i64::from(m <= 2);
    (
        ev,
        u32::try_from(m).unwrap_or(1),
        u32::try_from(d).unwrap_or(1),
        ora,
        perc,
        mp,
    )
}

fn feloldott_ut(ut: &Path) -> PathBuf {
    let abszolut = if ut.is_absolute() {
        ut.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(ut))
            .unwrap_or_else(|_| ut.to_path_buf())
    };
    let mut maradek: Vec<OsString> = Vec::new();
    let mut kurzor = abszolut.as_path();
    loop {
        if kurzor.exists() {
            let alap = fs::canonicalize(kurzor).unwrap_or_else(|_| kurzor.to_path_buf());
            let mut eredmeny = alap;
            for resz in maradek.iter().rev() {
                eredmeny.push(resz);
            }
            return eredmeny;
        }
        match (kurzor.parent(), kurzor.file_name()) {
            (Some(szulo), Some(nev)) if !szulo.as_os_str().is_empty() => {
                maradek.push(nev.to_os_string());
                kurzor = szulo;
            }
            _ => break,
        }
    }
    let mut normalizalt = PathBuf::new();
    for komponens in abszolut.components() {
        match komponens {
            Component::CurDir => {}
            Component::ParentDir => {
                normalizalt.pop();
            }
            egyeb => normalizalt.push(egyeb.as_os_str()),
        }
    }
    normalizalt
}

fn atomikus_iras(cel: &Path, tartalom: &[u8]) -> std::io::Result<()> {
    let szulo = cel
        .parent()
        .filter(|mappa| !mappa.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(szulo)?;
    let sorszam = ATMENETI_SZAMLALO.fetch_add(1, Ordering::Relaxed);
    let ideiglenes = szulo.join(format!(
        ".contacts-xml-tmp-{}-{sorszam}",
        std::process::id()
    ));
    // A PicasaPy `write_atomic` a meglévő fájl jogait átviszi az új fájlra (`preserve_mode`).
    let jogok = fs::metadata(cel).ok().map(|adat| adat.permissions());
    let mut fajl = File::create(&ideiglenes)?;
    let iras = fajl
        .write_all(tartalom)
        .and_then(|()| fajl.sync_all())
        .and_then(|()| jogok.map_or(Ok(()), |jogok| fajl.set_permissions(jogok)));
    drop(fajl);
    if let Err(hiba) = iras {
        let _ = fs::remove_file(&ideiglenes);
        return Err(hiba);
    }
    if let Err(hiba) = fs::rename(&ideiglenes, cel) {
        let _ = fs::remove_file(&ideiglenes);
        return Err(hiba);
    }
    Ok(())
}
