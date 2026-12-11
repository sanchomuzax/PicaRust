use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::picasapy_meres_439 as meres;
use crate::pmp_contacts_tar::{
    central_contacts_path, merge_contacts_xml, merge_contacts_xml_az_idovel, parse_contacts_xml,
    serialize_contacts_xml, ContactXmlEntry,
};

static TESZT_SORSZAM: AtomicUsize = AtomicUsize::new(0);

struct IdeiglenesMappa(PathBuf);

impl IdeiglenesMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let sorszam = TESZT_SORSZAM.fetch_add(1, Ordering::SeqCst);
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nincs meg a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-439-xml-{nev}-{}-{sorszam}", std::process::id()));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for IdeiglenesMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_kozponti_nevtar_utja_a_picasapy_szerint_jon_ki() {
    let kapott = central_contacts_path(Path::new("gyorstar/index.sqlite"));
    assert_eq!(
        kapott,
        Path::new("gyorstar").join(meres::PICASAPY_KOZPONTI_RELATIV_UT)
    );
}

#[test]
fn a_klasszikus_contacts_xml_egyesites_es_kimenet_picasapy_azonos() -> Result<(), String> {
    let mappa = IdeiglenesMappa::uj("klasszikus")?;
    let forras = mappa.0.join("forras.xml");
    let kozponti = mappa.0.join("gyorstar/contacts/contacts.xml");
    fs::write(&forras, meres::PICASAPY_KLASSZIKUS_FORRAS).map_err(|h| h.to_string())?;

    let valtozas = merge_contacts_xml(&forras, &kozponti)?;

    assert_eq!(valtozas, meres::PICASAPY_KLASSZIKUS_VALTOZAS);
    let kimenet = fs::read_to_string(&kozponti).map_err(|h| h.to_string())?;
    assert_eq!(kimenet, meres::PICASAPY_KLASSZIKUS_KIMENET);
    Ok(())
}

#[test]
fn az_atom_feed_egyesites_frissiti_a_nevet_megorzi_a_tobbi_nevjegyet_es_idempotens(
) -> Result<(), String> {
    let mappa = IdeiglenesMappa::uj("atom")?;
    let forras = mappa.0.join("forras.xml");
    let kozponti = mappa.0.join("contacts.xml");
    fs::write(&forras, meres::PICASAPY_ATOM_FORRAS).map_err(|h| h.to_string())?;
    fs::write(&kozponti, meres::PICASAPY_ATOM_KEZDO).map_err(|h| h.to_string())?;

    let elso = merge_contacts_xml_az_idovel(&forras, &kozponti, || {
        meres::PICASAPY_ATOM_MERES_IDO.to_string()
    })?;
    assert_eq!(elso, meres::PICASAPY_ATOM_ELSO_VALTOZAS);

    let bejegyzesek =
        parse_contacts_xml(&fs::read_to_string(&kozponti).map_err(|h| h.to_string())?)?;
    assert_eq!(bejegyzesek.len(), 3);
    assert_eq!(bejegyzesek[0].person_id, "0000000000000001");
    assert_eq!(bejegyzesek[0].name, "Marad");
    assert_eq!(bejegyzesek[0].modified_time, "2024-05-06T07:08:09+02:00");
    assert_eq!(bejegyzesek[0].local_contact, "1");

    assert_eq!(bejegyzesek[1].person_id, "00000000000000ab");
    assert_eq!(bejegyzesek[1].name, "Uj Nev");
    assert_eq!(bejegyzesek[1].local_contact, "1");
    assert_eq!(
        bejegyzesek[1].modified_time,
        meres::PICASAPY_ATOM_MERES_IDO,
        "a meglevő név átírásakor a PicasaPy a futáskori helyi időt írja ki"
    );

    assert_eq!(bejegyzesek[2].person_id, "00000000000000cd");
    assert_eq!(bejegyzesek[2].name, "Kiss Eva");
    assert_eq!(bejegyzesek[2].local_contact, "1");

    let masodik = merge_contacts_xml(&forras, &kozponti)?;
    assert_eq!(masodik, meres::PICASAPY_ATOM_MASODIK_VALTOZAS);
    Ok(())
}

#[test]
fn a_hianyzo_es_az_azonos_utvonalu_contacts_xml_nem_modosit() -> Result<(), String> {
    let mappa = IdeiglenesMappa::uj("noop")?;
    let hianyzo = mappa.0.join("nincs.xml");
    let kozponti = mappa.0.join("kozponti/contacts.xml");

    assert_eq!(merge_contacts_xml(&hianyzo, &kozponti)?, 0);
    assert!(!kozponti.exists());

    fs::create_dir_all(kozponti.parent().ok_or("nincs szülő")?).map_err(|h| h.to_string())?;
    fs::write(&kozponti, meres::PICASAPY_ATOM_KEZDO).map_err(|h| h.to_string())?;
    assert_eq!(merge_contacts_xml(&kozponti, &kozponti)?, 0);
    Ok(())
}

#[test]
fn a_hibas_contacts_xml_hibat_ad_es_a_kozponti_nem_valtozik() -> Result<(), String> {
    let mappa = IdeiglenesMappa::uj("hibas")?;
    let hibas = mappa.0.join("hibas.xml");
    let kozponti = mappa.0.join("contacts.xml");
    fs::write(
        &hibas,
        "<contacts><contact id=\"a\" name=\"Rossz\"/></contacts><tail>",
    )
    .map_err(|h| h.to_string())?;
    fs::write(&kozponti, meres::PICASAPY_ATOM_KEZDO).map_err(|h| h.to_string())?;

    assert!(merge_contacts_xml(&hibas, &kozponti).is_err());
    assert_eq!(
        fs::read_to_string(&kozponti).map_err(|h| h.to_string())?,
        meres::PICASAPY_ATOM_KEZDO
    );
    Ok(())
}

#[test]
fn a_sorositas_elutasitja_a_hibas_id_t_es_idobelyeget() {
    let rossz_id = ContactXmlEntry {
        person_id: "nemhex".to_string(),
        name: "Anna".to_string(),
        gaia_id: String::new(),
        modified_time: "2025-01-01T10:00:00Z".to_string(),
        local_contact: "1".to_string(),
    };
    assert!(serialize_contacts_xml(&[rossz_id]).is_err());

    let naiv_ido = ContactXmlEntry {
        person_id: "0123".to_string(),
        name: "Anna".to_string(),
        gaia_id: String::new(),
        modified_time: "2025-01-01T10:00:00".to_string(),
        local_contact: "1".to_string(),
    };
    assert!(serialize_contacts_xml(&[naiv_ido]).is_err());

    let nem_helyi = ContactXmlEntry {
        person_id: "0123".to_string(),
        name: "Anna".to_string(),
        gaia_id: String::new(),
        modified_time: "2025-01-01T10:00:00+01:00".to_string(),
        local_contact: "0".to_string(),
    };
    assert!(serialize_contacts_xml(&[nem_helyi]).is_err());

    let jo = ContactXmlEntry {
        person_id: "0123".to_string(),
        name: "Anna".to_string(),
        gaia_id: String::new(),
        modified_time: "2025-01-01T10:00:00Z".to_string(),
        local_contact: "1".to_string(),
    };
    assert!(serialize_contacts_xml(&[jo]).is_ok());
}

fn hexbol(hex: &str) -> Result<Vec<u8>, String> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|hiba| hiba.to_string()))
        .collect()
}

#[test]
fn az_idobelyeg_elfogadasa_a_picasapy_fromisoformat_szerint_egyezik() {
    let elfogadja = |ido: &str| {
        serialize_contacts_xml(&[ContactXmlEntry {
            person_id: "0123".to_string(),
            name: "Anna".to_string(),
            gaia_id: String::new(),
            modified_time: ido.to_string(),
            local_contact: "1".to_string(),
        }])
        .is_ok()
    };
    let tevesen_elutasitott: Vec<&str> = meres::PICASAPY_IDO_ELFOGADOTT
        .iter()
        .copied()
        .filter(|ido| !elfogadja(ido))
        .collect();
    let tevesen_elfogadott: Vec<&str> = meres::PICASAPY_IDO_ELUTASITOTT
        .iter()
        .copied()
        .filter(|ido| elfogadja(ido))
        .collect();
    assert!(
        tevesen_elutasitott.is_empty() && tevesen_elfogadott.is_empty(),
        "tévesen elutasított: {tevesen_elutasitott:?}\ntévesen elfogadott: {tevesen_elfogadott:?}"
    );
}

#[test]
fn a_bom_os_es_a_nem_szabvanyos_ideju_egyesites_picasapy_azonos() -> Result<(), String> {
    let mappa = IdeiglenesMappa::uj("hatar")?;
    let mut elteresek = Vec::new();
    for minta in meres::PICASAPY_EGYESITES_MINTAK {
        let al = mappa.0.join(minta.nev);
        fs::create_dir_all(&al).map_err(|h| h.to_string())?;
        let forras = al.join("forras.xml");
        let kozponti = al.join("contacts.xml");
        fs::write(&forras, hexbol(minta.forras_hex)?).map_err(|h| h.to_string())?;
        if let Some(hex) = minta.kozponti_hex {
            fs::write(&kozponti, hexbol(hex)?).map_err(|h| h.to_string())?;
        }

        let valtozas = merge_contacts_xml_az_idovel(&forras, &kozponti, || {
            meres::PICASAPY_ATOM_MERES_IDO.to_string()
        })
        .ok();
        let utana = fs::read_to_string(&kozponti).unwrap_or_default();

        if valtozas != minta.valtozas || utana != minta.utana {
            elteresek.push(format!("{}: {valtozas:?} {utana:?}", minta.nev));
        }
    }
    assert!(elteresek.is_empty(), "{elteresek:#?}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn az_egyesites_megorzi_a_meglevo_kozponti_fajl_jogait() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let mappa = IdeiglenesMappa::uj("jogok")?;
    let forras = mappa.0.join("forras.xml");
    let kozponti = mappa.0.join("contacts.xml");
    fs::write(&forras, meres::PICASAPY_ATOM_FORRAS).map_err(|h| h.to_string())?;
    fs::write(&kozponti, meres::PICASAPY_ATOM_KEZDO).map_err(|h| h.to_string())?;
    fs::set_permissions(&kozponti, fs::Permissions::from_mode(0o604)).map_err(|h| h.to_string())?;

    merge_contacts_xml(&forras, &kozponti)?;

    let jogok = fs::metadata(&kozponti)
        .map_err(|h| h.to_string())?
        .permissions()
        .mode();
    assert_eq!(jogok & 0o777, meres::PICASAPY_JOG_UTANA);
    Ok(())
}
