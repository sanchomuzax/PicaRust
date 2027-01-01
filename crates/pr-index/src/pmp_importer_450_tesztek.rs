use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{normalize_local_path, parse_deferred_face, parse_deferred_region, DeferredFace};
use crate::pmp_thumbindex::PathRemapper;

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
    let cel = gyoker.join(format!("pmp-450-db3-{}-{sorszam}", std::process::id()));
    fs::create_dir(&cel).map_err(|hiba| hiba.to_string())?;
    Ok(TesztMappa(cel))
}

fn pmp_oszlop(tipus: u16, ertekek: &[&[u8]]) -> Vec<u8> {
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x3fcccccd_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&2_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&(ertekek.len() as u32).to_le_bytes());
    for ertek in ertekek {
        adat.extend_from_slice(ertek);
        if tipus == 0x00 {
            adat.push(0);
        }
    }
    adat
}

fn u32_oszlop(ertekek: &[u32]) -> Vec<u8> {
    let bajtok = ertekek
        .iter()
        .map(|ertek| ertek.to_le_bytes())
        .collect::<Vec<_>>();
    let szeletek = bajtok.iter().map(<[u8; 4]>::as_slice).collect::<Vec<_>>();
    pmp_oszlop(0x01, &szeletek)
}

fn ures_filename_db3(mappa: &TesztMappa) -> Result<(), String> {
    db3_minta(
        mappa,
        &[
            (r"C:\kepek", u32::MAX, 1),
            ("a.jpg", 0, 2),
            ("b.jpg", 0, 2),
            (r"D:\masik\c.jpg", u32::MAX, 2),
        ],
        &[
            Album {
                kategoria: 2,
                token: "]album:folder",
                filename: "",
                sorok: &[1, 2],
            },
            Album {
                kategoria: 0,
                token: "]album:summer",
                filename: "",
                sorok: &[2, 1],
            },
        ],
    )
}

fn betuzott_mappa_db3(mappa: &TesztMappa) -> Result<(), String> {
    db3_minta(
        mappa,
        &[
            (r"C:\Kepek\", u32::MAX, 1),
            ("a.jpg", 0, 2),
            ("b.jpg", 0, 2),
        ],
        &[Album {
            kategoria: 2,
            token: "]album:folder",
            filename: r"c:\KEPEK\",
            sorok: &[2, 1],
        }],
    )
}

struct Album {
    kategoria: u32,
    token: &'static str,
    filename: &'static str,
    sorok: &'static [u32],
}

/// `thumbindex.db`, `albumdata` és `wordhash.dat` a megadott bejegyzésekkel és albumokkal.
fn db3_minta(
    mappa: &TesztMappa,
    bejegyzesek: &[(&str, u32, u32)],
    albumok: &[Album],
) -> Result<(), String> {
    let mut thumbindex = Vec::new();
    thumbindex.extend_from_slice(&0x4046_6666_u32.to_le_bytes());
    thumbindex.extend_from_slice(&(bejegyzesek.len() as u32).to_le_bytes());
    for &(nev, parent, fajta) in bejegyzesek {
        thumbindex.extend_from_slice(nev.as_bytes());
        thumbindex.push(0);
        let mut farok = [0_u8; 30];
        farok[20..24].copy_from_slice(&fajta.to_le_bytes());
        farok[25] = 1;
        farok[26..30].copy_from_slice(&parent.to_le_bytes());
        thumbindex.extend_from_slice(&farok);
    }
    fs::write(mappa.0.join("thumbindex.db"), thumbindex).map_err(|hiba| hiba.to_string())?;
    fs::write(
        mappa.0.join("imagedata_caption.pmp"),
        pmp_oszlop(0x00, &[b""]),
    )
    .map_err(|hiba| hiba.to_string())?;
    let kategoriak = albumok
        .iter()
        .map(|album| album.kategoria)
        .collect::<Vec<_>>();
    fs::write(
        mappa.0.join("albumdata_category.pmp"),
        u32_oszlop(&kategoriak),
    )
    .map_err(|hiba| hiba.to_string())?;
    let tokenek = albumok
        .iter()
        .map(|album| album.token.as_bytes())
        .collect::<Vec<_>>();
    fs::write(
        mappa.0.join("albumdata_token.pmp"),
        pmp_oszlop(0x00, &tokenek),
    )
    .map_err(|hiba| hiba.to_string())?;
    let fajlnevek = albumok
        .iter()
        .map(|album| album.filename.as_bytes())
        .collect::<Vec<_>>();
    fs::write(
        mappa.0.join("albumdata_filename.pmp"),
        pmp_oszlop(0x00, &fajlnevek),
    )
    .map_err(|hiba| hiba.to_string())?;

    let mut pool = Vec::new();
    let mut eltolasi = Vec::new();
    for token in &tokenek {
        eltolasi.push(pool.len() as u32);
        pool.extend_from_slice(token);
        pool.push(0);
    }
    let hasznalt = pool.len() as u32;
    pool.resize(0x10000, 0);
    let mut wordhash = Vec::new();
    wordhash.extend_from_slice(&1.6_f32.to_le_bytes());
    wordhash.extend_from_slice(&0_u32.to_le_bytes());
    wordhash.extend_from_slice(&1_u32.to_le_bytes());
    wordhash.extend_from_slice(&0x10000_u32.to_le_bytes());
    wordhash.extend_from_slice(&hasznalt.to_le_bytes());
    wordhash.extend_from_slice(&pool);
    wordhash.extend_from_slice(&(albumok.len() as u32).to_le_bytes());
    for (eltolas, album) in eltolasi.into_iter().zip(albumok) {
        wordhash.extend_from_slice(&eltolas.to_le_bytes());
        wordhash.extend_from_slice(&(album.sorok.len() as u32).to_le_bytes());
        for sor in album.sorok {
            wordhash.extend_from_slice(&sor.to_le_bytes());
        }
    }
    fs::write(mappa.0.join("wordhash.dat"), wordhash).map_err(|hiba| hiba.to_string())
}

#[test]
fn pmp_450_az_azonos_lekepezes_ures_bemenete_pont() {
    let remapper = PathRemapper::azonos_lekepezes();
    assert_eq!(remapper.remap(""), Some(".".to_string()));
    assert_eq!(remapper.remap("."), Some(".".to_string()));
    assert_eq!(remapper.remap("./"), Some(".".to_string()));
}

#[test]
fn pmp_450_az_utvonal_lekepezes_a_picasapy_forras_hossza_szerint_dont() {
    let (hosszabb, melyebb) = (r"C:\Kepek".to_string() + &"\\".repeat(3), r"C:\Kepek\a");
    let lekepzo = PathRemapper::from_mappings([
        (hosszabb, "/hosszabb".to_string()),
        (melyebb.to_string(), "/melyebb".to_string()),
    ]);

    assert_eq!(
        lekepzo.remap(r"C:\Kepek\a\kep.jpg"),
        Some("/hosszabb/a/kep.jpg".to_string())
    );
}

#[test]
fn pmp_450_a_windows_wordhash_mappak_betu_nelkuli_azonossaggal_egyeznek() {
    assert_eq!(
        normalize_local_path(r"C:\KEPEK\", true),
        normalize_local_path("c:/kepek", true)
    );
    assert_ne!(
        normalize_local_path("/Photos", false),
        normalize_local_path("/photos", false)
    );
    assert_ne!(
        normalize_local_path(r"C:\Straße", true),
        normalize_local_path(r"C:\STRASSE", true)
    );
}

#[test]
fn pmp_450_az_ures_mappa_filename_atugrik_es_nem_novel_kihagyast() -> Result<(), String> {
    let mappa = mappa()?;
    ures_filename_db3(&mappa)?;

    let (rekordok, jelent) = super::beolvas_db3(&mappa.0, &PathRemapper::azonos_lekepezes())
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(jelent.wordhash_kihagyott, 0);
    // a PicasaPy 3.12 ugyanezen a mintán: nincs mappaprioritás, az album sorrendje megmarad
    assert_eq!(
        kezi_sorrend(&rekordok),
        [
            (1, None, vec![("summer".to_string(), 2.0)]),
            (2, None, vec![("summer".to_string(), 1.0)]),
        ]
    );
    Ok(())
}

type KeziSorrend = (usize, Option<f64>, Vec<(String, f64)>);

fn kezi_sorrend(rekordok: &[super::PhotoRecord]) -> Vec<KeziSorrend> {
    rekordok
        .iter()
        .map(|rekord| {
            (
                rekord.row,
                rekord.manual_priority,
                rekord.manual_album_places.clone(),
            )
        })
        .collect()
}

/// A mappa-album neve eltérő betűzéssel: Windows útvonal-egyezéssel ugyanaz a mappa
/// (PicasaPy `PureWindowsPath`), POSIX szerint nem. A beolvasás teljes útján.
#[test]
fn pmp_450_a_mappa_album_betuzese_a_platform_szerint_egyezik() -> Result<(), String> {
    let mappa = mappa()?;
    betuzott_mappa_db3(&mappa)?;
    let lekepzo = PathRemapper::azonos_lekepezes();

    let (rekordok, jelent) =
        super::beolvas_db3_platformon(&mappa.0, &lekepzo, true).map_err(|hiba| hiba.to_string())?;
    assert_eq!(jelent.wordhash_kihagyott, 0);
    assert_eq!(
        kezi_sorrend(&rekordok),
        [(1, Some(1.0), Vec::new()), (2, Some(0.0), Vec::new())]
    );

    let (rekordok, jelent) = super::beolvas_db3_platformon(&mappa.0, &lekepzo, false)
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(jelent.wordhash_kihagyott, 2);
    assert_eq!(
        kezi_sorrend(&rekordok),
        [(1, None, Vec::new()), (2, None, Vec::new())]
    );
    Ok(())
}

#[test]
fn pmp_450_contacts_attrib_es_komment() -> Result<(), String> {
    let attrib = crate::pmp_contacts::contact_names(
        "<contacts><contact id=\"abc\" name=\"Anna\n\tMaria\"/></contacts>",
    )
    .map_err(|_| "a PicasaPy-val mért attribútum-XML nem olvasható".to_string())?;
    let komment = crate::pmp_contacts::contact_names(
        "<feed><entry><personid2>abc</personid2><fullname>Anna<!-- c --> Maria</fullname></entry></feed>",
    )
    .map_err(|_| "a PicasaPy-val mért kommentes XML nem olvasható".to_string())?;

    assert_eq!(attrib.get("abc").map(String::as_str), Some("Anna  Maria"));
    assert_eq!(komment.get("abc").map(String::as_str), Some("Anna Maria"));
    Ok(())
}

/// A várt nevek a PicasaPy `load_contacts_xml` futtatásából valók: a gyerekelem utáni szöveg
/// nem az elem szövege, a sortörés `\n`-re egységesül, a karakterhivatkozás megmarad.
#[test]
fn pmp_450_contacts_elemszoveg_a_picasapy_szerint() -> Result<(), String> {
    for (belso, vart) in [
        ("Anna<b/> Maria", Some("Anna")),
        ("Anna<b>x</b> Maria", Some("Anna")),
        ("<b/>Anna", None),
        ("Anna<b/><![CDATA[ Maria]]>", Some("Anna")),
        ("<![CDATA[An]]>na<b/>", Some("Anna")),
        ("Anna\r\nMaria", Some("Anna\nMaria")),
        ("Anna\rMaria", Some("Anna\nMaria")),
        ("Anna&#13;&#10;Maria", Some("Anna\r\nMaria")),
        ("<![CDATA[Anna\r\nMaria]]>", Some("Anna\nMaria")),
    ] {
        let xml = format!(
            "<feed><entry><personid2>abc</personid2><fullname>{belso}</fullname></entry></feed>"
        );
        let nevek = crate::pmp_contacts::contact_names(&xml)
            .map_err(|_| format!("a PicasaPy-val mért XML nem olvasható: {belso:?}"))?;
        assert_eq!(nevek.get("abc").map(String::as_str), vart, "{belso:?}");
    }
    Ok(())
}

#[test]
fn pmp_450_a_rect64_vegi_szokozet_a_picasapy_levagja() -> Result<(), String> {
    let arcok = parse_deferred_region("rect64(ABC) ,Anna")
        .map_err(|_| "a szóközös rect64-sort a PicasaPy elfogadja".to_string())?;

    assert_eq!(
        arcok,
        [DeferredFace {
            rect: "0000000000000abc".to_string(),
            name: "Anna".to_string(),
            contact_id: None,
        }]
    );

    Ok(())
}

#[test]
fn pmp_450_a_rect64_vegi_szokozet_a_deferredface_agban_is_levagja() -> Result<(), String> {
    let arcazonosito = parse_deferred_face("rect64(ABC) ,000000000000000a")
        .map_err(|_| "a szóközös deferredface-sort a PicasaPy elfogadja".to_string())?;

    assert_eq!(arcazonosito.len(), 1);
    assert_eq!(arcazonosito[0].rect, "0000000000000abc");
    assert_eq!(
        arcazonosito[0].contact_id.as_deref(),
        Some("000000000000000a")
    );
    Ok(())
}

/// A db3-mappa olvasási hibaszövege a beolvasás hívási útján.
fn db3_hiba(db3_dir: &Path) -> Result<String, String> {
    match super::beolvas_db3(db3_dir, &PathRemapper::azonos_lekepezes()) {
        Err(hiba) => Ok(hiba.to_string()),
        Ok(_) => Err(format!("{db3_dir:?}: nem db3 mappa, el kell utasítani")),
    }
}

/// A várt végződés a PicasaPy Python 3.12 futtatásából való (a próbamappa útja előtte áll).
#[test]
fn pmp_450_a_hibaszoveg_a_python_repr_alakjaban_nevezi_meg_az_utat() -> Result<(), String> {
    let mappa = mappa()?;
    let fajl = mappa.0.join("Anna's\u{a0}db3");
    fs::write(&fajl, b"nem db3 konyvtar").map_err(|hiba| hiba.to_string())?;
    let nem_konyvtar = if cfg!(windows) {
        "[WinError 267] The directory name is invalid: \""
    } else {
        "[Errno 20] Not a directory: \""
    };

    let hiba = db3_hiba(&fajl)?;
    assert!(hiba.starts_with(nem_konyvtar), "{hiba}");
    assert!(hiba.ends_with(r#"Anna's\xa0db3""#), "{hiba}");

    let hiba = db3_hiba(&mappa.0.join("nincs-Anna's\u{a0}db3"))?;
    // Windowson a PicasaPy szövege más (WinError), azt itt nem rögzítjük elvárásnak
    if !cfg!(windows) {
        assert!(
            hiba.starts_with("[Errno 2] No such file or directory: \""),
            "{hiba}"
        );
    }
    assert!(hiba.ends_with(r#"nincs-Anna's\xa0db3""#), "{hiba}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn pmp_450_a_hibaszoveg_a_nem_utf8_nevet_a_python_szerint_irja() -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let mappa = mappa()?;
    let hiba = db3_hiba(&mappa.0.join(OsStr::from_bytes(b"nem\xffutf8")))?;

    assert!(hiba.ends_with(r"nem\udcffutf8'"), "{hiba}");
    Ok(())
}

/// A PicasaPy `test_importer_5945.py` mintája: két rekord ugyanarra a
/// helyi képre íródik át, a később módosult nyer, az átvétel ismételhető.
fn oszlop_5945(tipus: u16, ertekek: &[&[u8]]) -> Vec<u8> {
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x3fcccccd_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&2_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&(ertekek.len() as u32).to_le_bytes());
    for ertek in ertekek {
        adat.extend_from_slice(ertek);
        if matches!(tipus, 0x00 | 0x06) {
            adat.push(0);
        }
    }
    adat
}

/// A `(név, szülő, fajta, készült, módosult)` sorokból álló thumbindex.
fn thumbindex_5945(bejegyzesek: &[(&str, u32, u32, u64, u64)]) -> Vec<u8> {
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x4046_6666_u32.to_le_bytes());
    adat.extend_from_slice(&(bejegyzesek.len() as u32).to_le_bytes());
    for (nev, szulo, fajta, keszult, modosult) in bejegyzesek {
        adat.extend_from_slice(nev.as_bytes());
        adat.push(0);
        adat.extend_from_slice(&keszult.to_le_bytes());
        adat.extend_from_slice(&modosult.to_le_bytes());
        adat.extend_from_slice(&0_u32.to_le_bytes());
        adat.extend_from_slice(&fajta.to_le_bytes());
        adat.push(0);
        adat.push(1);
        adat.extend_from_slice(&szulo.to_le_bytes());
    }
    adat
}

/// Két forrásrekord ugyanarra a helyi képre; `modositasok` a korábbi és a
/// későbbi sor módosítási ideje. A győztes rekordot adja vissza.
fn utkozes_gyoztese(modositasok: [u64; 2]) -> Result<crate::pmp_importer::PhotoRecord, String> {
    let gyoker = mappa()?;
    let db3 = gyoker.0.join("db3");
    let fotok = gyoker.0.join("fotok");
    fs::create_dir(&db3).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(&fotok).map_err(|hiba| hiba.to_string())?;
    let bejegyzesek: [(&str, u32, u32, u64, u64); 4] = [
        (r"C:\archivum", u32::MAX, 1, 0, 0),
        ("kozos.jpg", 0, 2, 100, modositasok[0]),
        (r"D:\friss", u32::MAX, 1, 0, 0),
        ("kozos.jpg", 2, 2, 200, modositasok[1]),
    ];
    fs::write(db3.join("thumbindex.db"), thumbindex_5945(&bejegyzesek))
        .map_err(|hiba| hiba.to_string())?;
    let feliratok: [&[u8]; 4] = [b"", b"korabbi sor", b"", b"kesobbi sor"];
    fs::write(
        db3.join("imagedata_caption.pmp"),
        oszlop_5945(0x00, &feliratok),
    )
    .map_err(|hiba| hiba.to_string())?;
    let lekepzo = PathRemapper::from_mappings([
        (
            r"C:\archivum".to_string(),
            fotok.to_string_lossy().into_owned(),
        ),
        (
            r"D:\friss".to_string(),
            fotok.to_string_lossy().into_owned(),
        ),
    ]);
    let mut rekordok =
        crate::pmp_importer::iter_photo_records(&db3, &lekepzo).map_err(|hiba| hiba.to_string())?;
    assert_eq!(rekordok.len(), 1, "az ütköző rekordok közül egy marad");
    rekordok
        .pop()
        .ok_or_else(|| "nincs győztes rekord".to_string())
}

/// A korábbi sor az újabb: a sorrend nem dönt, a módosítási idő igen.
#[test]
fn utkozeskor_a_korabbi_de_ujabb_sor_nyer_5945() -> Result<(), String> {
    let gyoztes = utkozes_gyoztese([3_000, 2_000])?;

    assert_eq!(gyoztes.row, 1);
    assert_eq!(gyoztes.modified_filetime, 3_000);
    assert_eq!(gyoztes.caption.as_deref(), Some("korabbi sor"));
    Ok(())
}

/// Holtversenyben az első sor marad, ahogy a PicasaPy `>` összevetése.
#[test]
fn egyenlo_idonel_az_elso_sor_nyer_5945() -> Result<(), String> {
    let gyoztes = utkozes_gyoztese([2_000, 2_000])?;

    assert_eq!(gyoztes.row, 1);
    assert_eq!(gyoztes.caption.as_deref(), Some("korabbi sor"));
    Ok(())
}

#[test]
fn utkozeskor_az_ujabb_rekord_nyer_es_az_atvetel_nem_duplaz_5945() -> Result<(), String> {
    let gyoker = mappa()?;
    let db3 = gyoker.0.join("db3");
    let fotok = gyoker.0.join("fotok");
    fs::create_dir(&db3).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(&fotok).map_err(|hiba| hiba.to_string())?;
    fs::write(fotok.join("kozos.jpg"), []).map_err(|hiba| hiba.to_string())?;

    let bejegyzesek: [(&str, u32, u32, u64, u64); 4] = [
        (r"C:\archivum", u32::MAX, 1, 0, 0),
        ("kozos.jpg", 0, 2, 100, 1_000),
        (r"D:\friss", u32::MAX, 1, 0, 0),
        ("kozos.jpg", 2, 2, 200, 2_000),
    ];
    fs::write(db3.join("thumbindex.db"), thumbindex_5945(&bejegyzesek))
        .map_err(|hiba| hiba.to_string())?;
    for (nev, tipus, ertekek) in [
        (
            "caption",
            0x00_u16,
            vec!["", "régi felirat", "", "friss felirat"],
        ),
        ("tags", 0x06, vec!["", "régi", "", "friss"]),
        ("geoview", 0x00, vec!["", "régi", "", "friss"]),
    ] {
        let nyers: Vec<&[u8]> = ertekek.iter().map(|ertek| ertek.as_bytes()).collect();
        fs::write(
            db3.join(format!("imagedata_{nev}.pmp")),
            oszlop_5945(tipus, &nyers),
        )
        .map_err(|hiba| hiba.to_string())?;
    }
    for (nev, ertekek) in [
        ("lat", [0.0_f64, 47.0, 0.0, 48.0]),
        ("long", [0.0, 19.0, 0.0, 20.0]),
    ] {
        let nyers: Vec<[u8; 8]> = ertekek.iter().map(|ertek| ertek.to_le_bytes()).collect();
        let szeletek: Vec<&[u8]> = nyers.iter().map(<[u8; 8]>::as_slice).collect();
        fs::write(
            db3.join(format!("imagedata_{nev}.pmp")),
            oszlop_5945(0x02, &szeletek),
        )
        .map_err(|hiba| hiba.to_string())?;
    }

    let lekepzo = PathRemapper::from_mappings([
        (
            r"C:\archivum".to_string(),
            fotok.to_string_lossy().into_owned(),
        ),
        (
            r"D:\friss".to_string(),
            fotok.to_string_lossy().into_owned(),
        ),
    ]);
    let rekordok =
        crate::pmp_importer::iter_photo_records(&db3, &lekepzo).map_err(|hiba| hiba.to_string())?;

    assert_eq!(rekordok.len(), 1, "az ütköző rekordok közül egy marad");
    assert_eq!(rekordok[0].row, 3);
    assert_eq!(rekordok[0].modified_filetime, 2_000);
    assert_eq!(rekordok[0].caption.as_deref(), Some("friss felirat"));
    assert_eq!(rekordok[0].tags, ["friss"]);
    assert_eq!(rekordok[0].latitude, Some(48.0));
    assert_eq!(rekordok[0].longitude, Some(20.0));

    crate::pmp_atvetel::ini_atvetel(&rekordok).map_err(|hiba| hiba.to_string())?;
    let ini_ut = fotok.join(".picasa.ini");
    let elso_iras = fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?;
    let elso_szoveg = String::from_utf8_lossy(&elso_iras);
    assert!(elso_szoveg.contains("keywords=friss"), "{elso_szoveg}");
    assert!(
        elso_szoveg.contains("geotag=48.000000,20.000000"),
        "{elso_szoveg}"
    );

    let masodik_rekordok =
        crate::pmp_importer::iter_photo_records(&db3, &lekepzo).map_err(|hiba| hiba.to_string())?;
    let masodik_jelentes =
        crate::pmp_atvetel::ini_atvetel(&masodik_rekordok).map_err(|hiba| hiba.to_string())?;
    assert_eq!(masodik_rekordok, rekordok);
    assert_eq!(masodik_jelentes.mappak, 0, "másodszor nincs mit írni");
    assert_eq!(
        fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?,
        elso_iras
    );
    assert_eq!(
        elso_szoveg
            .lines()
            .filter(|sor| sor.starts_with("keywords="))
            .count(),
        1
    );
    Ok(())
}
