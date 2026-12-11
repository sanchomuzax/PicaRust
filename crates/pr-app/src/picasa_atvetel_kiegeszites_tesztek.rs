//! A Picasa-adatátvétel kiegészítő lépéseinek (#439) integrációs próbái.

use std::fs;
use std::path::Path;
use std::rc::Rc;

use crate::beallitas_tar::{self, BeallitasIro};
use crate::gyujtemeny_jelszo::{Cel, JelszoParbeszed};
use crate::picasa_atvetel::UtvonalLekepzes;
use crate::picasa_atvetel_felulet::segedek::{kattint, rajz, varj_feltetel, TesztPicasa};
use crate::picasa_atvetel_felulet::teszthez_bekot;
use crate::ures_allapot::tesztek::probaablak;

// A PicasaPy `pmp_439_picasapy_meres.py` által mért minták.
const KLASSZIKUS_FORRAS: &str = "<contacts><contact id=\"00000000000000AB\" name=\"Anna &amp; &quot;Bob&quot; &lt;C&gt;\" modified_time=\"2025-01-01T10:00:00+01:00\" local_contact=\"0\"/><contact id=\"bad_id\" name=\"Kihagyando\"/></contacts>";
const KLASSZIKUS_KIMENET: &str = "<?xml version='1.0' encoding='utf-8'?>\n<contacts>\n <contact id=\"00000000000000ab\" name=\"Anna &amp; &quot;Bob&quot; &lt;C&gt;\" modified_time=\"2025-01-01T10:00:00+01:00\" local_contact=\"1\" />\n</contacts>\n";
const ATOM_KEZDO: &str = "<?xml version='1.0' encoding='utf-8'?>\n<contacts>\n <contact id=\"0000000000000001\" name=\"Marad\" modified_time=\"2024-05-06T07:08:09+02:00\" local_contact=\"1\" />\n <contact id=\"00000000000000ab\" name=\"Regi Nev\" modified_time=\"2024-01-01T00:00:00+00:00\" local_contact=\"1\" />\n</contacts>\n";
const ATOM_FORRAS: &str = "<feed xmlns=\"http://www.w3.org/2005/Atom\" xmlns:gphoto=\"http://schemas.google.com/photos/2007\"><entry><gphoto:personid2>00000000000000ab</gphoto:personid2><gphoto:fullname>Uj Nev</gphoto:fullname></entry><entry><gphoto:personid2>00000000000000cd</gphoto:personid2><gphoto:fullname>Kiss Eva</gphoto:fullname></entry></feed>";

pub(super) fn pmp_szoveg_oszlop(tipus: u16, ertekek: &[&str]) -> Result<Vec<u8>, String> {
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x3fcccccd_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&2_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(
        &u32::try_from(ertekek.len())
            .map_err(|hiba| hiba.to_string())?
            .to_le_bytes(),
    );
    for ertek in ertekek {
        adat.extend_from_slice(ertek.as_bytes());
        adat.push(0);
    }
    Ok(adat)
}

pub(super) fn minimal_db3_ir(db3: &Path, fotogyoker: &Path) -> Result<(), String> {
    let fotogyoker_str = fotogyoker.to_string_lossy();
    let windows_gyoker = if cfg!(windows) {
        fotogyoker_str.into_owned()
    } else {
        format!(
            "Z:\\{}",
            fotogyoker_str.trim_start_matches('/').replace('/', "\\")
        )
    };
    let bejegyzesek = [
        (windows_gyoker.as_str(), u32::MAX, 1_u32),
        ("a.jpg", 0_u32, 2_u32),
    ];
    let mut thumb = Vec::new();
    thumb.extend_from_slice(&0x4046_6666_u32.to_le_bytes());
    thumb.extend_from_slice(
        &u32::try_from(bejegyzesek.len())
            .map_err(|h| h.to_string())?
            .to_le_bytes(),
    );
    for (nev, szulo, fajta) in bejegyzesek {
        thumb.extend_from_slice(nev.as_bytes());
        thumb.push(0);
        thumb.extend_from_slice(&132_537_600_000_000_000_u64.to_le_bytes());
        thumb.extend_from_slice(&132_537_700_000_000_000_u64.to_le_bytes());
        thumb.extend_from_slice(&0_u32.to_le_bytes());
        thumb.extend_from_slice(&fajta.to_le_bytes());
        thumb.push(0);
        thumb.push(1);
        thumb.extend_from_slice(&szulo.to_le_bytes());
    }
    fs::write(db3.join("thumbindex.db"), thumb).map_err(|h| h.to_string())?;
    fs::write(
        db3.join("imagedata_tags.pmp"),
        pmp_szoveg_oszlop(0x06, &["", "nyaralas"])?,
    )
    .map_err(|h| h.to_string())?;
    Ok(())
}

#[test]
fn a_valodi_import_atveszi_a_rejtett_jelszot_es_a_kozponti_nevjegyzeket() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let fotok = minta.gyoker.join("fotok");
    fs::create_dir_all(&fotok).map_err(|h| h.to_string())?;
    fs::write(fotok.join("a.jpg"), b"jpg").map_err(|h| h.to_string())?;

    let db3 = Path::new(&minta.adatmappa);
    minimal_db3_ir(db3, &fotok)?;
    fs::write(
        db3.join("catdata_name.pmp"),
        pmp_szoveg_oszlop(0x00, &["Egyeb", "  hidden folders  "])?,
    )
    .map_err(|h| h.to_string())?;
    fs::write(
        db3.join("catdata_info.pmp"),
        pmp_szoveg_oszlop(0x00, &["x", "0123456789ABCDEF0123456789abcdef"])?,
    )
    .map_err(|h| h.to_string())?;
    let contacts_dir = db3.join("contacts");
    fs::create_dir_all(&contacts_dir).map_err(|h| h.to_string())?;
    fs::write(contacts_dir.join("contacts.xml"), KLASSZIKUS_FORRAS).map_err(|h| h.to_string())?;

    let (ablak, app) = probaablak()?;
    let iro = Rc::new(BeallitasIro::indit(minta.gyorstar.clone()));
    let picasa = teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        Some(Rc::clone(&iro)),
        minta.kornyezet(),
        UtvonalLekepzes::Alapertelmezett,
    );
    app.set_picasa_source_folder(minta.adatmappa.clone().into());
    app.invoke_picasa_import_requested();
    rajz(&ablak);
    kattint(
        &app,
        app.get_picasa_import_gomb_x(),
        app.get_picasa_import_gomb_y(),
    );

    assert!(
        varj_feltetel(&ablak, || app.get_picasa_import_headline().as_str()
            == "Kész."),
        "az import nem fejeződött be: {:?}",
        app.get_picasa_import_headline()
    );
    iro.kivar();
    let jelszoallapot = picasa.rejtett_jelszo_allapot();
    assert_eq!(jelszoallapot.cel, Cel::RejtettMappak);
    assert!(
        jelszoallapot.jelszo_kell(),
        "az import után a gyűjtemény nyitva maradt"
    );
    assert!(
        !jelszoallapot.rejtettek_latszanak(true),
        "az import után a rejtett nézet nyitva maradt"
    );
    assert!(
        JelszoParbeszed::kapu(jelszoallapot).is_some(),
        "a rejtett nézet nem kéri a jelszót"
    );
    assert_eq!(
        beallitas_tar::ertek(&minta.gyorstar, "view/hiddenPasswordHash").as_deref(),
        Some("0123456789abcdef0123456789abcdef")
    );
    assert_eq!(
        beallitas_tar::ertek(&minta.gyorstar, "discovery/startupOfferDone").as_deref(),
        Some("true")
    );
    let kozponti_xml = fs::read_to_string(minta.gyorstar.join("contacts").join("contacts.xml"))
        .map_err(|h| h.to_string())?;
    assert_eq!(kozponti_xml, KLASSZIKUS_KIMENET);
    let ini = fs::read_to_string(fotok.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(ini.contains("keywords=nyaralas"), "{ini}");
    Ok(())
}

#[test]
fn az_atom_contacts_xml_egyesul_a_meglevo_kozponti_nevjegyekkel() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let fotok = minta.gyoker.join("fotok");
    fs::create_dir_all(&fotok).map_err(|h| h.to_string())?;
    fs::write(fotok.join("a.jpg"), b"jpg").map_err(|h| h.to_string())?;

    let kozponti_dir = minta.gyorstar.join("contacts");
    fs::create_dir_all(&kozponti_dir).map_err(|h| h.to_string())?;
    let kozponti = kozponti_dir.join("contacts.xml");
    fs::write(&kozponti, ATOM_KEZDO).map_err(|h| h.to_string())?;

    let db3 = Path::new(&minta.adatmappa);
    minimal_db3_ir(db3, &fotok)?;
    let contacts_dir = db3.join("contacts");
    fs::create_dir_all(&contacts_dir).map_err(|h| h.to_string())?;
    fs::write(contacts_dir.join("contacts.xml"), ATOM_FORRAS).map_err(|h| h.to_string())?;

    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Alapertelmezett,
    );
    app.set_picasa_source_folder(minta.adatmappa.clone().into());
    app.invoke_picasa_import_requested();
    rajz(&ablak);
    kattint(
        &app,
        app.get_picasa_import_gomb_x(),
        app.get_picasa_import_gomb_y(),
    );

    assert!(varj_feltetel(&ablak, || {
        app.get_picasa_import_headline().as_str() == "Kész."
    }));
    let bejegyzesek = pr_index::pmp_contacts_tar::parse_contacts_xml(
        &fs::read_to_string(&kozponti).map_err(|h| h.to_string())?,
    )?;
    assert_eq!(bejegyzesek.len(), 3);
    assert_eq!(bejegyzesek[0].name, "Marad");
    assert_eq!(bejegyzesek[1].name, "Uj Nev");
    assert_eq!(bejegyzesek[2].name, "Kiss Eva");
    Ok(())
}

#[test]
fn a_hibas_contacts_xml_es_serult_catdata_nem_allitja_le_az_importot() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let fotok = minta.gyoker.join("fotok");
    fs::create_dir_all(&fotok).map_err(|h| h.to_string())?;
    fs::write(fotok.join("a.jpg"), b"jpg").map_err(|h| h.to_string())?;

    let kozponti_dir = minta.gyorstar.join("contacts");
    fs::create_dir_all(&kozponti_dir).map_err(|h| h.to_string())?;
    let kozponti = kozponti_dir.join("contacts.xml");
    fs::write(&kozponti, ATOM_KEZDO).map_err(|h| h.to_string())?;

    let db3 = Path::new(&minta.adatmappa);
    minimal_db3_ir(db3, &fotok)?;
    fs::write(db3.join("catdata_name.pmp"), b"HIBAS").map_err(|h| h.to_string())?;
    let contacts_dir = db3.join("contacts");
    fs::create_dir_all(&contacts_dir).map_err(|h| h.to_string())?;
    fs::write(
        contacts_dir.join("contacts.xml"),
        "<contacts><contact id=\"a\" name=\"Rossz\"/></contacts><tail>",
    )
    .map_err(|h| h.to_string())?;

    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Alapertelmezett,
    );
    app.set_picasa_source_folder(minta.adatmappa.clone().into());
    app.invoke_picasa_import_requested();
    rajz(&ablak);
    kattint(
        &app,
        app.get_picasa_import_gomb_x(),
        app.get_picasa_import_gomb_y(),
    );

    assert!(varj_feltetel(&ablak, || {
        app.get_picasa_import_headline().as_str() == "Kész."
    }));
    assert_eq!(
        fs::read_to_string(&kozponti).map_err(|h| h.to_string())?,
        ATOM_KEZDO
    );
    assert_eq!(
        beallitas_tar::ertek(&minta.gyorstar, "view/hiddenPasswordHash"),
        None
    );
    let ini = fs::read_to_string(fotok.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(ini.contains("keywords=nyaralas"), "{ini}");
    Ok(())
}
