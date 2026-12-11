use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{fs, process::Command};

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

struct TesztMappa(PathBuf);

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn mappa() -> Result<TesztMappa, String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
        .join(".tmp");
    fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
    let cel = gyoker.join(format!("pmp-import-{}-{sorszam}", std::process::id()));
    fs::create_dir(&cel).map_err(|hiba| hiba.to_string())?;
    Ok(TesztMappa(cel))
}

fn oszlop(tipus: u16, ertekek: &[&[u8]]) -> Result<Vec<u8>, String> {
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x3fcccccd_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&2_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    let darab = u32::try_from(ertekek.len()).map_err(|hiba| hiba.to_string())?;
    adat.extend_from_slice(&darab.to_le_bytes());
    for ertek in ertekek {
        adat.extend_from_slice(ertek);
        if matches!(tipus, 0x00 | 0x06) {
            adat.push(0);
        }
    }
    Ok(adat)
}

fn szovegek(ertekek: &[&str]) -> Vec<Vec<u8>> {
    ertekek
        .iter()
        .map(|ertek| ertek.as_bytes().to_vec())
        .collect()
}

fn thumbindex() -> Vec<u8> {
    thumbindex_gyokerrel("C:\\kepek")
}

fn thumbindex_gyokerrel(gyoker: &str) -> Vec<u8> {
    let bejegyzesek = [
        (gyoker, u32::MAX, 1_u32, 1_u8, 0_u64, 0_u64),
        (
            "a.jpg",
            0,
            2,
            1,
            132_537_600_000_000_000,
            132_537_700_000_000_000,
        ),
        (
            "b.jpg",
            0,
            2,
            1,
            132_537_600_000_000_010,
            132_537_700_000_000_010,
        ),
        ("D:\\masik\\c.jpg", u32::MAX, 2, 1, 0, 0),
    ];
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x4046_6666_u32.to_le_bytes());
    adat.extend_from_slice(&(bejegyzesek.len() as u32).to_le_bytes());
    for (nev, parent, kind, valid, creation, modified) in bejegyzesek {
        adat.extend_from_slice(nev.as_bytes());
        adat.push(0);
        adat.extend_from_slice(&creation.to_le_bytes());
        adat.extend_from_slice(&modified.to_le_bytes());
        adat.extend_from_slice(&0_u32.to_le_bytes());
        adat.extend_from_slice(&kind.to_le_bytes());
        adat.push(0);
        adat.push(valid);
        adat.extend_from_slice(&parent.to_le_bytes());
    }
    adat
}

fn meres_db3(mappa: &TesztMappa) -> Result<(), String> {
    fs::write(mappa.0.join("thumbindex.db"), thumbindex()).map_err(|hiba| hiba.to_string())?;
    let string_columns = [
        ("caption", vec!["", "Tópart", "", "kívül"], 0x00),
        ("rotate", vec!["", "rotate(1)", "", ""], 0x00),
        ("filters", vec!["", "enhance=1;", "", ""], 0x00),
        ("tags", vec!["", "tópart, nyaralás", "", ""], 0x06),
        ("geoview", vec!["", "x", "", ""], 0x00),
        (
            "deferredregion",
            vec!["", "rect64(1234567890abcdef),Kiss Anna;", "", ""],
            0x00,
        ),
    ];
    for (name, values, field_type) in string_columns {
        let raw: Vec<Vec<u8>> = szovegek(&values);
        let refs: Vec<&[u8]> = raw.iter().map(Vec::as_slice).collect();
        fs::write(
            mappa.0.join(format!("imagedata_{name}.pmp")),
            oszlop(field_type, &refs)?,
        )
        .map_err(|hiba| hiba.to_string())?;
    }
    let star: Vec<_> = [0_i8, 1, 0, 0]
        .iter()
        .map(|value| value.to_le_bytes().to_vec())
        .collect();
    fs::write(
        mappa.0.join("imagedata_star.pmp"),
        oszlop(0x03, &star.iter().map(Vec::as_slice).collect::<Vec<_>>())?,
    )
    .map_err(|hiba| hiba.to_string())?;
    let crop: Vec<_> = [0_u64, 0x1999_3333_6666_8000]
        .iter()
        .map(|value| value.to_le_bytes().to_vec())
        .collect();
    fs::write(
        mappa.0.join("imagedata_crop64.pmp"),
        oszlop(0x04, &crop.iter().map(Vec::as_slice).collect::<Vec<_>>())?,
    )
    .map_err(|hiba| hiba.to_string())?;
    for (name, values) in [
        ("lat", [0.0_f64, 47.4979, 0.0, 0.0]),
        ("long", [0.0_f64, 19.0402, 0.0, 0.0]),
    ] {
        let raw: Vec<_> = values
            .iter()
            .map(|value| value.to_le_bytes().to_vec())
            .collect();
        fs::write(
            mappa.0.join(format!("imagedata_{name}.pmp")),
            oszlop(0x02, &raw.iter().map(Vec::as_slice).collect::<Vec<_>>())?,
        )
        .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

fn wordhash_sorrend_minta(mappa: &TesztMappa) -> Result<(), String> {
    meres_db3(mappa)?;
    let szavak: [&[u8]; 3] = [b"\xff", b"]album:folder", b"]album:summer"];
    let mut pool = Vec::new();
    let mut eltolások = Vec::new();
    for szo in szavak {
        eltolások.push(u32::try_from(pool.len()).map_err(|hiba| hiba.to_string())?);
        pool.extend_from_slice(szo);
        pool.push(0);
    }
    let hasznalt = u32::try_from(pool.len()).map_err(|hiba| hiba.to_string())?;
    pool.resize(0x10000, 0);
    let mut wordhash = Vec::new();
    wordhash.extend_from_slice(&1.6_f32.to_le_bytes());
    wordhash.extend_from_slice(&0_u32.to_le_bytes());
    wordhash.extend_from_slice(&1_u32.to_le_bytes());
    wordhash.extend_from_slice(&0x10000_u32.to_le_bytes());
    wordhash.extend_from_slice(&hasznalt.to_le_bytes());
    wordhash.extend_from_slice(&pool);
    wordhash.extend_from_slice(&3_u32.to_le_bytes());
    for (offset, rows) in eltolások
        .into_iter()
        .zip([vec![1_u32], vec![1, 2], vec![2, 1]])
    {
        wordhash.extend_from_slice(&offset.to_le_bytes());
        wordhash.extend_from_slice(&(rows.len() as u32).to_le_bytes());
        for row in rows {
            wordhash.extend_from_slice(&row.to_le_bytes());
        }
    }
    fs::write(mappa.0.join("wordhash.dat"), wordhash).map_err(|hiba| hiba.to_string())?;

    let kategoriak = [2_u32, 0].map(u32::to_le_bytes).map(|ertek| ertek.to_vec());
    fs::write(
        mappa.0.join("albumdata_category.pmp"),
        oszlop(
            0x01,
            &kategoriak.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        )?,
    )
    .map_err(|hiba| hiba.to_string())?;
    for (oszlopnev, ertekek) in [
        ("token", vec!["]album:folder", "]album:summer"]),
        ("filename", vec!["C:\\kepek", ""]),
    ] {
        let nyers = szovegek(&ertekek);
        fs::write(
            mappa.0.join(format!("albumdata_{oszlopnev}.pmp")),
            oszlop(0x00, &nyers.iter().map(Vec::as_slice).collect::<Vec<_>>())?,
        )
        .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

#[test]
fn a_fotoadatok_egyesitese_a_picasapy_merest_adja() -> Result<(), String> {
    let mappa = mappa()?;
    meres_db3(&mappa)?;
    let remapper = crate::pmp_thumbindex::PathRemapper::from_mappings([(
        "C:\\kepek".to_string(),
        "/photos".to_string(),
    )]);

    let rekordok = crate::pmp_importer::iter_photo_records(&mappa.0, &remapper)
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(rekordok.len(), 2);
    let elso = &rekordok[0];
    assert_eq!(elso.row, 1);
    assert_eq!(elso.local_path, "/photos/a.jpg");
    assert_eq!(elso.caption.as_deref(), Some("Tópart"));
    assert_eq!(elso.rotate.as_deref(), Some("rotate(1)"));
    assert!(elso.star);
    assert_eq!(elso.filters.as_deref(), Some("enhance=1;"));
    assert_eq!(elso.crop64, Some(0x1999_3333_6666_8000));
    assert_eq!(elso.tags, ["tópart", "nyaralás"]);
    assert_eq!(elso.latitude, Some(47.4979));
    assert_eq!(elso.longitude, Some(19.0402));
    assert_eq!(elso.faces[0].name, "Kiss Anna");
    let masodik = &rekordok[1];
    assert_eq!(masodik.row, 2);
    assert_eq!(masodik.local_path, "/photos/b.jpg");
    assert_eq!(masodik.caption, None);
    assert_eq!(masodik.crop64, None);
    assert_eq!(masodik.latitude, None);
    assert!(!masodik.star);
    Ok(())
}

#[test]
fn a_kontakt_nev_xml_szamszeru_entitasait_feloldja() -> Result<(), String> {
    let mappa = mappa()?;
    meres_db3(&mappa)?;
    let nyers: Vec<Vec<u8>> = szovegek(&["", "rect64(1234567890abcdef),abc;", "", ""]);
    fs::write(
        mappa.0.join("imagedata_deferredface.pmp"),
        oszlop(0x00, &nyers.iter().map(Vec::as_slice).collect::<Vec<_>>())?,
    )
    .map_err(|hiba| hiba.to_string())?;
    let contacts = mappa.0.join("contacts");
    fs::create_dir(&contacts).map_err(|hiba| hiba.to_string())?;
    fs::write(
        contacts.join("contacts.xml"),
        "<contacts><contact id=\"0000000000000ABC\" name=\"&#xC1;gnes &amp; J&#225;nos\"/></contacts>",
    )
    .map_err(|hiba| hiba.to_string())?;
    let remapper = crate::pmp_thumbindex::PathRemapper::from_mappings([(
        "C:\\kepek".to_string(),
        "/photos".to_string(),
    )]);

    let rekordok = crate::pmp_importer::iter_photo_records(&mappa.0, &remapper)
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(rekordok[0].faces[0].name, "Ágnes & János");
    assert_eq!(
        rekordok[0].faces[0].contact_id.as_deref(),
        Some("0000000000000abc")
    );
    Ok(())
}

#[test]
fn a_kontakt_xml_atom_alakot_trimel_es_a_nagyobbjelet_megtartja() -> Result<(), String> {
    let mappa = mappa()?;
    meres_db3(&mappa)?;
    let nyers: Vec<Vec<u8>> = szovegek(&["", "rect64(1234567890abcdef),0000000000000def;", "", ""]);
    fs::write(
        mappa.0.join("imagedata_deferredface.pmp"),
        oszlop(0x00, &nyers.iter().map(Vec::as_slice).collect::<Vec<_>>())?,
    )
    .map_err(|hiba| hiba.to_string())?;
    let reginev: Vec<Vec<u8>> = szovegek(&["", "rect64(1234567890abcdef),Korábbi név;", "", ""]);
    fs::write(
        mappa.0.join("imagedata_deferredregion.pmp"),
        oszlop(0x00, &reginev.iter().map(Vec::as_slice).collect::<Vec<_>>())?,
    )
    .map_err(|hiba| hiba.to_string())?;
    let contacts = mappa.0.join("contacts");
    fs::create_dir(&contacts).map_err(|hiba| hiba.to_string())?;
    fs::write(
        contacts.join("contacts.xml"),
        "<feed xmlns:gphoto=\"urn:gphoto\"><entry><gphoto:personid2>\n0000000000000def\n</gphoto:personid2><gphoto:fullname> Kiss Anna </gphoto:fullname></entry></feed>",
    )
    .map_err(|hiba| hiba.to_string())?;
    let remapper = crate::pmp_thumbindex::PathRemapper::from_mappings([(
        "C:\\kepek".to_string(),
        "/photos".to_string(),
    )]);

    let rekordok = crate::pmp_importer::iter_photo_records(&mappa.0, &remapper)
        .map_err(|hiba| hiba.to_string())?;
    let vart = crate::picasapy_meres::PICASAPY_CONTACT_ATOM
        .split_once('|')
        .ok_or("hibás PicasaPy kontaktmérés")?
        .1;

    assert_eq!(rekordok[0].faces[0].name, vart);
    Ok(())
}

#[test]
fn a_kontakt_xml_klasszikus_alakja_stripel_es_sortorest_tur() -> Result<(), String> {
    let mappa = mappa()?;
    meres_db3(&mappa)?;
    let nyers: Vec<Vec<u8>> = szovegek(&["", "rect64(1234567890abcdef),0000000000000abc;", "", ""]);
    fs::write(
        mappa.0.join("imagedata_deferredface.pmp"),
        oszlop(0x00, &nyers.iter().map(Vec::as_slice).collect::<Vec<_>>())?,
    )
    .map_err(|hiba| hiba.to_string())?;
    let contacts = mappa.0.join("contacts");
    fs::create_dir(&contacts).map_err(|hiba| hiba.to_string())?;
    fs::write(
        contacts.join("contacts.xml"),
        "<contacts><contact\nid=\" 0000000000000abc \"\nname=\" Anna > Smith \"/></contacts>",
    )
    .map_err(|hiba| hiba.to_string())?;

    let remapper = crate::pmp_thumbindex::PathRemapper::from_mappings([(
        "C:\\kepek".to_string(),
        "/photos".to_string(),
    )]);
    let rekordok = crate::pmp_importer::iter_photo_records(&mappa.0, &remapper)
        .map_err(|hiba| hiba.to_string())?;
    let vart = crate::picasapy_meres::PICASAPY_CONTACT_KLASSZIKUS
        .split_once('|')
        .ok_or("hibás PicasaPy kontaktmérés")?
        .1;

    assert_eq!(rekordok[0].faces[0].name, vart);
    Ok(())
}

#[test]
fn a_hibas_contacts_xml_bol_egyetlen_kontakt_sem_kerul_at() -> Result<(), String> {
    let mappa = mappa()?;
    meres_db3(&mappa)?;
    let nyers: Vec<Vec<u8>> = szovegek(&["", "rect64(1234567890abcdef),000000000000000a;", "", ""]);
    fs::write(
        mappa.0.join("imagedata_deferredface.pmp"),
        oszlop(0x00, &nyers.iter().map(Vec::as_slice).collect::<Vec<_>>())?,
    )
    .map_err(|hiba| hiba.to_string())?;
    let reginev: Vec<Vec<u8>> = szovegek(&["", "rect64(1234567890abcdef),Korábbi név;", "", ""]);
    fs::write(
        mappa.0.join("imagedata_deferredregion.pmp"),
        oszlop(0x00, &reginev.iter().map(Vec::as_slice).collect::<Vec<_>>())?,
    )
    .map_err(|hiba| hiba.to_string())?;
    let contacts = mappa.0.join("contacts");
    fs::create_dir(&contacts).map_err(|hiba| hiba.to_string())?;
    fs::write(
        contacts.join("contacts.xml"),
        "<contacts><contact id=\"000000000000000a\" name=\"Rossz\"/><contact id=\"b\" name=\"Törött\"></contacts>",
    )
    .map_err(|hiba| hiba.to_string())?;

    let remapper = crate::pmp_thumbindex::PathRemapper::from_mappings([(
        "C:\\kepek".to_string(),
        "/photos".to_string(),
    )]);
    let rekordok = crate::pmp_importer::iter_photo_records(&mappa.0, &remapper)
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(rekordok[0].faces[0].name, "Korábbi név");
    assert_eq!(crate::picasapy_meres::PICASAPY_CONTACT_HIBAS, "ELVETVE");
    Ok(())
}

#[test]
fn a_nem_utf8_wordhash_szo_mellett_is_atveszi_a_kezi_sorrendeket() -> Result<(), String> {
    let mappa = mappa()?;
    wordhash_sorrend_minta(&mappa)?;
    let remapper = crate::pmp_thumbindex::PathRemapper::from_mappings([(
        "C:\\kepek".to_string(),
        "/photos".to_string(),
    )]);

    let rekordok = crate::pmp_importer::iter_photo_records(&mappa.0, &remapper)
        .map_err(|hiba| hiba.to_string())?;
    let aktualis = rekordok
        .iter()
        .map(|rekord| {
            let albumok = rekord
                .manual_album_places
                .iter()
                .map(|(token, hely)| format!("{token}={hely:.1}"))
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{}:{:.1}:{}",
                rekord.row,
                rekord.manual_priority.unwrap_or(-1.0),
                albumok
            )
        })
        .collect::<Vec<_>>()
        .join(";");

    assert_eq!(aktualis, crate::picasapy_meres::PICASAPY_WORDHASH_REKORDOK);
    Ok(())
}

#[test]
fn a_unc_fotorekord_azonos_windows_lekepezessel_is_beolvasodik() -> Result<(), String> {
    let mappa = mappa()?;
    meres_db3(&mappa)?;
    fs::write(
        mappa.0.join("thumbindex.db"),
        thumbindex_gyokerrel(r"\\NAS\foto"),
    )
    .map_err(|hiba| hiba.to_string())?;
    let remapper = crate::pmp_thumbindex::PathRemapper::azonos_lekepezes();

    let rekordok = crate::pmp_importer::iter_photo_records(&mappa.0, &remapper)
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(rekordok.len(), 2);
    assert_eq!(
        rekordok[0].local_path,
        crate::picasapy_meres::PICASAPY_UNC_UTVONAL
    );
    assert_eq!(rekordok[0].windows_path, r"\\NAS\foto\a.jpg");
    Ok(())
}

#[test]
fn az_ini_atvetel_a_db3_rekordokat_a_picasa_ini_be_irja_az_indexhez_nem_nyul() -> Result<(), String>
{
    let mappa = mappa()?;
    meres_db3(&mappa)?;
    let fotok = mappa.0.join("fotok");
    fs::create_dir(&fotok).map_err(|hiba| hiba.to_string())?;
    let remapper = crate::pmp_thumbindex::PathRemapper::from_mappings([(
        "C:\\kepek".to_string(),
        fotok.to_string_lossy().into_owned(),
    )]);
    let (rekordok, jelentes) =
        crate::pmp_importer::beolvas_db3(&mappa.0, &remapper).map_err(|hiba| hiba.to_string())?;
    assert_eq!(jelentes.fotok, 2);

    let atvett = crate::pmp_atvetel::ini_atvetel(&rekordok).map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        (
            atvett.mappak,
            atvett.kulcsszo,
            atvett.hely,
            atvett.arc,
            atvett.kihagyott
        ),
        (1, 1, 1, 1, 0)
    );
    let ini = fs::read_to_string(fotok.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    assert!(ini.contains("keywords=tópart,nyaralás"), "{ini}");
    assert!(ini.contains("geotag=47.497900,19.040200"), "{ini}");
    assert!(ini.contains("frversion=1.5"), "{ini}");
    assert!(!mappa.0.join("index.sqlite").exists());
    Ok(())
}

fn index_kep_beszur(index_fajl: &Path, kep: &Path, taken_at: Option<&str>) -> Result<(), String> {
    let kapcsolat = rusqlite::Connection::open(index_fajl).map_err(|hiba| hiba.to_string())?;
    let mappa = kep.parent().ok_or("nincs szülő")?;
    let nev = kep
        .file_name()
        .ok_or("nincs fájlnév")?
        .to_string_lossy()
        .into_owned();
    let bajtok = |ut: &Path| crate::ut_bajtok(ut);
    kapcsolat
        .execute(
            "INSERT OR IGNORE INTO mappak (ut, nev) VALUES (?1, 'm')",
            [bajtok(mappa)],
        )
        .map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute(
            "INSERT INTO kepek (ut, mappa, nev_keres, kind, meret, mtime_ns, taken_at) \
             VALUES (?1, ?2, ?3, 'video', 1, 1, ?4)",
            rusqlite::params![bajtok(kep), bajtok(mappa), nev, taken_at],
        )
        .map_err(|hiba| hiba.to_string())?;
    Ok(())
}

fn index_override(index_fajl: &Path, kep: &Path) -> Result<Option<String>, String> {
    let kapcsolat = rusqlite::Connection::open(index_fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .query_row(
            "SELECT taken_at_override FROM kepek WHERE ut = ?1",
            [crate::ut_bajtok(kep)],
            |sor| sor.get(0),
        )
        .map_err(|hiba| hiba.to_string())
}

fn videorekord(
    kep: &Path,
    fajtipus: u32,
    elso: u64,
    masodik: u64,
) -> crate::pmp_importer::PhotoRecord {
    crate::pmp_importer::PhotoRecord {
        local_path: kep.to_string_lossy().into_owned(),
        windows_path: String::new(),
        row: 1,
        caption: None,
        rotate: None,
        star: false,
        filters: None,
        crop64: None,
        tags: Vec::new(),
        latitude: None,
        longitude: None,
        faces: Vec::new(),
        entry_kind: fajtipus,
        creation_filetime: elso,
        modified_filetime: masodik,
        manual_priority: None,
        manual_album_places: Vec::new(),
    }
}

#[test]
fn a_videodatum_a_picasapy_szerint_kerul_az_indexbe() -> Result<(), String> {
    if cfg!(windows) {
        return Ok(()); // Windowson nincs IANA-zónaadatbázis a budapesti méréshez
    }
    const ZONA_BERENDEZETT: &str = "PICARUST_408_PICASAPY_ZONA_BERENDEZETT";
    if std::env::var_os(ZONA_BERENDEZETT).is_none() {
        let exe = std::env::current_exe().map_err(|hiba| hiba.to_string())?;
        let eredmeny = Command::new(exe)
            .args([
                "--exact",
                "pmp_importer_tesztek::a_videodatum_a_picasapy_szerint_kerul_az_indexbe",
                "--nocapture",
            ])
            .env("TZ", "Europe/Budapest")
            .env(ZONA_BERENDEZETT, "1")
            .output()
            .map_err(|hiba| hiba.to_string())?;
        return if eredmeny.status.success() {
            Ok(())
        } else {
            Err(format!(
                "a PicasaPy időzónás mérésével egyező tesztbukás: {}{}",
                String::from_utf8_lossy(&eredmeny.stdout),
                String::from_utf8_lossy(&eredmeny.stderr)
            ))
        };
    }
    let mappa = mappa()?;
    let index_fajl = mappa.0.join("index.sqlite");
    drop(crate::Index::megnyit(&index_fajl).map_err(|hiba| hiba.to_string())?);
    let mut rekordok = Vec::new();
    for (sorszam, (filetime, _)) in crate::picasapy_meres::PICASAPY_DATUMOK.iter().enumerate() {
        let kep = mappa.0.join(format!("v{sorszam}.mp4"));
        index_kep_beszur(&index_fajl, &kep, None)?;
        rekordok.push(videorekord(&kep, 1, *filetime, filetime + 1));
    }
    let jpeg = mappa.0.join("j.jpg");
    index_kep_beszur(&index_fajl, &jpeg, None)?;
    rekordok.push(videorekord(
        &jpeg,
        2,
        crate::picasapy_meres::PICASAPY_DATUMOK[0].0,
        1,
    ));
    let valtozatlan = mappa.0.join("u.mp4");
    index_kep_beszur(&index_fajl, &valtozatlan, None)?;
    rekordok.push(videorekord(
        &valtozatlan,
        1,
        crate::picasapy_meres::PICASAPY_DATUMOK[0].0,
        crate::picasapy_meres::PICASAPY_DATUMOK[0].0,
    ));
    let nincs_az_indexben = mappa.0.join("nincs.mp4");
    rekordok.push(videorekord(
        &nincs_az_indexben,
        1,
        crate::picasapy_meres::PICASAPY_DATUMOK[0].0,
        1,
    ));
    let kezi = mappa.0.join("kezi.mp4");
    index_kep_beszur(&index_fajl, &kezi, None)?;
    rusqlite::Connection::open(&index_fajl)
        .and_then(|k| {
            k.execute(
                "UPDATE kepek SET taken_at_override = 'kezi' WHERE nev_keres = 'kezi.mp4' AND ut = ?1",
                [crate::ut_bajtok(&kezi)],
            )
        })
        .map_err(|hiba| hiba.to_string())?;
    rekordok.push(videorekord(
        &kezi,
        1,
        crate::picasapy_meres::PICASAPY_DATUMOK[0].0,
        1,
    ));
    let azonos = mappa.0.join("azonos.mp4");
    index_kep_beszur(
        &index_fajl,
        &azonos,
        Some(crate::picasapy_meres::PICASAPY_DATUMOK[0].1),
    )?;
    rekordok.push(videorekord(
        &azonos,
        1,
        crate::picasapy_meres::PICASAPY_DATUMOK[0].0,
        1,
    ));

    let jelentes = crate::pmp_atvetel::videodatumok_atvetele(&rekordok, &index_fajl);

    assert_eq!(jelentes.videodatum_hiba, 0);
    for (sorszam, (_, vart)) in crate::picasapy_meres::PICASAPY_DATUMOK.iter().enumerate() {
        assert_eq!(
            index_override(&index_fajl, &mappa.0.join(format!("v{sorszam}.mp4")))?,
            Some((*vart).to_string()),
            "{vart}"
        );
    }
    assert_eq!(index_override(&index_fajl, &jpeg)?, None);
    assert_eq!(index_override(&index_fajl, &valtozatlan)?, None);
    assert_eq!(index_override(&index_fajl, &kezi)?.as_deref(), Some("kezi"));
    assert_eq!(index_override(&index_fajl, &azonos)?, None);
    assert_eq!(
        jelentes.videodatum,
        crate::picasapy_meres::PICASAPY_VIDEODATUM_DB as u64
    );
    Ok(())
}

#[test]
fn a_videodatum_path_kulcs_alapjan_az_alias_utvonalon_is_megtalalja_a_mappat() -> Result<(), String>
{
    const ZONA_BERENDEZETT: &str = "PICARUST_408_PICASAPY_ALIAS_ZONA_BERENDEZETT";
    if std::env::var_os(ZONA_BERENDEZETT).is_none() {
        let exe = std::env::current_exe().map_err(|hiba| hiba.to_string())?;
        let eredmeny = Command::new(exe)
            .args([
                "--exact",
                "pmp_importer_tesztek::a_videodatum_path_kulcs_alapjan_az_alias_utvonalon_is_megtalalja_a_mappat",
                "--nocapture",
            ])
            .env("TZ", "Europe/Budapest")
            .env(ZONA_BERENDEZETT, "1")
            .output()
            .map_err(|hiba| hiba.to_string())?;
        return if eredmeny.status.success() {
            Ok(())
        } else {
            Err(format!(
                "a PicasaPy időzónás mérésével egyező alias-próbabukás: {}{}",
                String::from_utf8_lossy(&eredmeny.stdout),
                String::from_utf8_lossy(&eredmeny.stderr)
            ))
        };
    }
    let mappa = mappa()?;
    let index_fajl = mappa.0.join("index.sqlite");
    drop(crate::Index::megnyit(&index_fajl).map_err(|hiba| hiba.to_string())?);
    let foto_mappa = mappa.0.join("kepek");
    fs::create_dir(&foto_mappa).map_err(|hiba| hiba.to_string())?;
    let kep = foto_mappa.join("v.mp4");
    index_kep_beszur(&index_fajl, &kep, None)?;
    let alias = foto_mappa.join("..").join("kepek").join("v.mp4");
    let (filetime, vart) = crate::picasapy_meres::PICASAPY_DATUMOK[4];
    let rekordok = [videorekord(&alias, 1, filetime, filetime + 1)];

    let jelentes = crate::pmp_atvetel::videodatumok_atvetele(&rekordok, &index_fajl);

    assert_eq!(jelentes.videodatum, 1);
    assert_eq!(index_override(&index_fajl, &kep)?, Some(vart.to_string()));
    Ok(())
}

#[test]
fn a_hibas_index_a_videodatum_hibat_noveli_es_nincs_atveendo_datumnal_nem_nyilik(
) -> Result<(), String> {
    let mappa = mappa()?;
    let kep = mappa.0.join("v.mp4");
    let rekordok = [videorekord(&kep, 1, 132_537_600_000_000_000, 1)];
    let hibas_index = mappa.0.join("konyvtar-index");
    fs::create_dir(&hibas_index).map_err(|hiba| hiba.to_string())?;

    let jelentes = crate::pmp_atvetel::videodatumok_atvetele(&rekordok, &hibas_index);

    assert_eq!((jelentes.videodatum, jelentes.videodatum_hiba), (0, 1));
    let semmi = [videorekord(&kep, 2, 132_537_600_000_000_000, 1)];
    let nyitatlan = mappa.0.join("nincs.sqlite");
    let jelentes = crate::pmp_atvetel::videodatumok_atvetele(&semmi, &nyitatlan);
    assert_eq!((jelentes.videodatum, jelentes.videodatum_hiba), (0, 0));
    assert!(!nyitatlan.exists());
    Ok(())
}

#[test]
fn a_beolvasas_a_thumbindex_sorrendjet_orzi() -> Result<(), String> {
    let mappa = mappa()?;
    meres_db3(&mappa)?;
    let mut index_adat = thumbindex();
    let elso_nev = 8 + "C:\\kepek".len() + 1 + 30;
    let masodik_nev = elso_nev + "a.jpg".len() + 1 + 30;
    index_adat[elso_nev..elso_nev + 5].copy_from_slice(b"z.jpg");
    index_adat[masodik_nev..masodik_nev + 5].copy_from_slice(b"a.jpg");
    fs::write(mappa.0.join("thumbindex.db"), index_adat).map_err(|hiba| hiba.to_string())?;
    let remapper = crate::pmp_thumbindex::PathRemapper::from_mappings([(
        "C:\\kepek".to_string(),
        "/photos".to_string(),
    )]);

    let rekordok = crate::pmp_importer::iter_photo_records(&mappa.0, &remapper)
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        rekordok.iter().map(|record| record.row).collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(rekordok[0].local_path, "/photos/z.jpg");
    assert_eq!(rekordok[1].local_path, "/photos/a.jpg");
    Ok(())
}

const HIANYZO_THUMBINDEX_UTOLSO_RESZ: &str =
    "Ellenőrizze, hogy a teljes Picasa adatbázis-mappát (db3) \
átmásolta-e; ha a fájl valóban hiányzik, indítsa el az eredeti Picasát azon a gépen, hogy \
újraépítse az adatbázist, majd próbálja meg újra az importot.";

fn beolvasas_hibaja(mappa: &Path) -> Result<String, String> {
    let remapper = crate::pmp_thumbindex::PathRemapper::from_mappings([(
        "C:\\kepek".to_string(),
        "/photos".to_string(),
    )]);
    match crate::pmp_importer::beolvas_db3(mappa, &remapper) {
        Ok(_) => Err("a beolvasásnak hibával kellett volna végződnie".to_string()),
        Err(hiba) => Ok(hiba.to_string()),
    }
}

#[test]
fn a_hianyzo_thumbindex_hibaszovege_a_picasapy_szovege() -> Result<(), String> {
    let mappa = mappa()?;

    assert_eq!(
        beolvasas_hibaja(&mappa.0)?,
        format!(
            "Nem található thumbindex.db névindex a db3 könyvtárban: {}. {}",
            mappa.0.display(),
            HIANYZO_THUMBINDEX_UTOLSO_RESZ
        )
    );
    Ok(())
}

#[test]
fn a_thumbs_index_db_jelenleteben_a_hiba_megnevezi_a_gyorstar_indexet() -> Result<(), String> {
    let mappa = mappa()?;
    fs::write(mappa.0.join("thumbs_index.db"), b"gyorstar").map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        beolvasas_hibaja(&mappa.0)?,
        format!(
            "Nem található thumbindex.db névindex a db3 könyvtárban: {}. A mappában van egy \
thumbs_index.db nevű fájl, de az a bélyegkép-gyorstár indexe, nem a névindex \
- ez nem helyettesíti a hiányzó thumbindex.db-t. {}",
            mappa.0.display(),
            HIANYZO_THUMBINDEX_UTOLSO_RESZ
        )
    );
    Ok(())
}

#[test]
fn a_nem_letezo_mappa_hibaszovege_a_picasapy_szovege() -> Result<(), String> {
    let mappa = mappa()?;
    let nincs = mappa.0.join("nincs-ilyen");
    let nincs_repr = nincs.to_string_lossy().replace('\\', "\\\\");
    assert_eq!(
        beolvasas_hibaja(&nincs)?,
        format!("[Errno 2] No such file or directory: '{nincs_repr}'")
    );
    Ok(())
}
