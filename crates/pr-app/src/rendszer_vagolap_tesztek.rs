use std::path::Path;

use super::*;

fn sh(parancs: String) -> Program {
    Program::uj("sh", &["-c", &parancs])
}

/// Fájlba író és fájlból olvasó hamis vágólap: ugyanazt a programsort használja, mint a
/// valódi, a rendszer vágólapja nélkül.
pub(crate) fn hamis_vagolap(fajl: &Path) -> RendszerVagolap {
    let fajl = fajl.display();
    RendszerVagolap {
        szoveg: vec![sh(format!("cat > '{fajl}'"))],
        kep: vec![sh(format!("cat > '{fajl}'"))],
        fajl_iras: vec![sh(format!("cat > '{fajl}'"))],
        fajl_olvasas: vec![Olvaso {
            tipusok: Some(sh(format!(
                "test -s '{fajl}' && echo {FAJL_TIPUS} || {{ printf 'Nothing is copied\\n' >&2; exit 1; }}"
            ))),
            tartalom: sh(format!("cat '{fajl}'")),
        }],
        urites: vec![sh(format!(": > '{fajl}'"))],
        url_lista: true,
    }
}

fn probamappa(nev: &str) -> Result<PathBuf, String> {
    let mappa = std::env::temp_dir().join(format!("picarust-{nev}-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    Ok(mappa)
}

#[test]
fn a_hibakodos_program_utan_a_kovetkezo_jon() -> Result<(), String> {
    let mappa = probamappa("vagolap-hibakod")?;
    let cel = mappa.join("kapott");
    let programok = [
        Program::uj("picarust-nincs-ilyen-program", &[]),
        sh("cat > /dev/null; exit 3".to_owned()),
        sh(format!("cat > '{}'", cel.display())),
    ];
    sorban(&programok, "Őszi kép".as_bytes()).map_err(|hiba| hiba.to_string())?;
    let kapott = std::fs::read_to_string(&cel).map_err(|hiba| hiba.to_string())?;
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    assert_eq!(kapott, "Őszi kép");
    Ok(())
}

#[test]
fn ha_minden_program_hibazik_a_hivo_megtudja() {
    let programok = [sh("exit 1".to_owned())];
    let hiba = sorban(&programok, b"x").map_err(|hiba| hiba.to_string());
    assert!(
        hiba.as_ref().is_err_and(|hiba| hiba.contains("hibakóddal")),
        "{hiba:?}"
    );
}

#[test]
fn az_ures_vagolap_hibakodos_olvasasa_ures_listat_ad() {
    for hibaszoveg in [
        "Nothing is copied",
        "No selection",
        "Error: target TARGETS not available",
    ] {
        let vagolap = RendszerVagolap {
            fajl_olvasas: vec![Olvaso {
                tipusok: Some(sh(format!("printf '%s\\n' '{hibaszoveg}' >&2; exit 1"))),
                tartalom: sh("exit 9".to_owned()),
            }],
            ..RendszerVagolap::default()
        };

        assert_eq!(vagolap.fajlok_olvas(), Some((Vec::new(), false)));
    }
}

/// Hibás olvasás után a másolt lista nem veszhet el: a hiba nem üres vágólap.
#[test]
fn a_hibas_olvasas_nem_ures_vagolap_es_a_kovetkezo_olvaso_jon() {
    let hibas = || Olvaso {
        tipusok: Some(sh("echo 'nincs kijelző' >&2; exit 1".to_owned())),
        tartalom: sh("exit 9".to_owned()),
    };
    let jo = Olvaso {
        tipusok: None,
        tartalom: sh("printf 'copy\nfile:///a.jpg'".to_owned()),
    };
    let olvasott = |fajl_olvasas| {
        RendszerVagolap {
            fajl_olvasas,
            ..RendszerVagolap::default()
        }
        .fajlok_olvas()
    };
    assert_eq!(olvasott(vec![hibas()]), None);
    assert_eq!(
        olvasott(vec![hibas(), jo]),
        Some((vec![PathBuf::from("/a.jpg")], false))
    );
}

#[test]
fn az_olvaso_segedprogram_c_teruleti_beallitast_kap() -> Result<(), String> {
    let program = sh("printf '%s' \"$LC_ALL\"".to_owned());
    let kapott = kimenet(&program, "").map_err(|hiba| hiba.to_string())?;

    assert_eq!(String::from_utf8_lossy(&kapott), "C");
    Ok(())
}

#[test]
fn a_fajllista_ekezetes_uttal_is_oda_vissza_ugyanaz() -> Result<(), String> {
    let mappa = probamappa("vagolap-lista")?;
    let kep = mappa.join("Nyári kép #1.jpg");
    std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    let vagolap = hamis_vagolap(&mappa.join("vagolap"));
    vagolap
        .fajlok_ir(&[kep.clone(), mappa.join("nincs.jpg")], true)
        .map_err(|hiba| hiba.to_string())?;
    let nyers = std::fs::read_to_string(mappa.join("vagolap")).map_err(|hiba| hiba.to_string())?;
    let olvasott = vagolap.fajlok_olvas();
    vagolap.urit().map_err(|hiba| hiba.to_string())?;
    let urites_utan = vagolap.fajlok_olvas();
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    assert!(nyers.starts_with("cut\nfile://"), "{nyers}");
    // a PicasaPy `QUrl.toString()` alakja: a `#` kódolt, a szóköz és az ékezet marad
    assert!(nyers.ends_with("/Nyári kép %231.jpg"), "{nyers}");
    assert_eq!(olvasott, Some((vec![kep], true)));
    assert_eq!(urites_utan, Some((Vec::new(), false)));
    Ok(())
}

/// Az el nem érhető fájl másolása után a beillesztés nem nyúlhat a korábban kivágott fájlokhoz.
#[test]
fn az_elerhetetlen_fajl_masolasa_a_regi_kivagast_nem_hagyja_fent() -> Result<(), String> {
    let mappa = probamappa("vagolap-elerhetetlen")?;
    let regi = mappa.join("regi.jpg");
    std::fs::write(&regi, b"kep").map_err(|hiba| hiba.to_string())?;
    let vagolap = hamis_vagolap(&mappa.join("vagolap"));
    vagolap
        .fajlok_ir(&[regi], true)
        .map_err(|hiba| hiba.to_string())?;
    let irt = vagolap.fajlok_ir(&[mappa.join("nincs.jpg")], false);
    let olvasott = vagolap.fajlok_olvas();
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    assert_eq!(irt.map_err(|hiba| hiba.kind()), Err(ErrorKind::NotFound));
    assert_eq!(olvasott, Some((Vec::new(), false)));
    Ok(())
}

#[test]
fn az_url_lista_jelzes_nelkul_masolas() {
    let (utak, vagas) = fajllista("# megjegyzés\r\nfile:///k%C3%A9p.jpg\r\nhttp://x/y\r\n");
    assert_eq!(utak, [PathBuf::from("/kép.jpg")]);
    assert!(!vagas);
}

#[cfg(target_os = "linux")]
#[test]
fn linuxon_a_fajlvagolap_segedek_egy_tipust_kinalnak() {
    let rendszer = rendszer_programjai();
    assert_eq!(rendszer.fajl_iras.len(), 2);
    assert!(rendszer.fajl_iras.iter().all(|program| {
        program
            .argumentumok
            .iter()
            .any(|argumentum| argumentum == "x-special/gnome-copied-files")
    }));
}

/// A macOS-út is ezt a kódolt listát adja és olvassa: a név szélén álló szóköz, a sortörés és a
/// százalékjel sem veszhet el.
#[test]
fn a_szokozos_es_sortoreses_nevek_oda_vissza_ugyanazok() -> Result<(), String> {
    let mappa = probamappa("vagolap-nevek")?;
    let kepek = [" elol.jpg", "hatul ", "sor\ntores.jpg", "100%25?.jpg"].map(|nev| mappa.join(nev));
    for kep in &kepek {
        std::fs::write(kep, b"kep").map_err(|hiba| hiba.to_string())?;
    }
    let vagolap = hamis_vagolap(&mappa.join("vagolap"));
    let irt = vagolap.fajlok_ir(&kepek, true);
    let olvasott = vagolap.fajlok_olvas();
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    irt.map_err(|hiba| hiba.to_string())?;
    assert_eq!(olvasott, Some((kepek.to_vec(), true)));
    Ok(())
}

/// A két program közös jele: a Qt macOS-en ezen a néven teszi fel az `x-special/gnome-copied-files`
/// típust (`QMacMimeAny::utiForMime`). A szkript futását ez a próba nem méri.
#[test]
fn macos_en_a_kivagas_jele_a_qt_neven_megy_es_jon() {
    let qt_nev = format!("com.trolltech.anymime.{}", FAJL_TIPUS.replace('/', "--"));
    for szkript in [MACOS_FAJL_IRAS, MACOS_FAJL_OLVASAS] {
        assert!(szkript.contains(&format!("'{qt_nev}'")), "{szkript}");
        assert!(szkript.contains("'org.picasapy.file-op'"), "{szkript}");
    }
}

/// A menü gyors újranyitása: a futó lekérdezés alatt kért újabb nem veszhet el, különben a
/// Beillesztés a régi mappa szerint maradna szürke vagy élő.
#[test]
fn a_futo_menulekerdezes_alatt_kert_ujabb_is_lefut() {
    let mut allapot = RendszerAllapot::default();
    let (elso, masodik) = (PathBuf::from("/egy/a.jpg"), PathBuf::from("/ketto/b.jpg"));
    allapot.menu_olvasast_indit(Some(PathBuf::from("/egy")), vec![elso.clone()]);
    allapot.menu_olvasast_indit(Some(PathBuf::from("/ketto")), vec![masodik.clone()]);
    let hatarido = Instant::now() + Duration::from_secs(10);
    let mut kapott = Vec::new();
    while kapott.len() < 2 && Instant::now() < hatarido {
        match allapot.menu_olvasast_felvesz() {
            Some(eredmeny) => kapott.push((eredmeny.cel_ut, eredmeny.vizsgalt_utak)),
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    assert_eq!(
        kapott,
        [
            (Some(PathBuf::from("/egy")), vec![elso]),
            (Some(PathBuf::from("/ketto")), vec![masodik]),
        ]
    );
}

/// Ha a vágólap mindkét típust kínálja, a kivágást is vivő típus olvasása jön előbb,
/// mert a sima URL-listában nincs kivágás jelzés.
#[test]
fn mindket_tipusnal_a_kivagast_vivo_tipus_olvasodik() {
    let vagolap = RendszerVagolap {
        fajl_olvasas: vec![Olvaso {
            tipusok: Some(sh(format!(
                "printf '%s\\n%s\\n' '{URL_TIPUS}' '{FAJL_TIPUS}'"
            ))),
            tartalom: Program::uj(
                "sh",
                &[
                    "-c",
                    "if [ \"$0\" = 'x-special/gnome-copied-files' ]; then printf 'cut\\nfile:///a.jpg'; else printf 'copy\\nfile:///a.jpg'; fi",
                    TIPUS_JEL,
                ],
            ),
        }],
        ..RendszerVagolap::default()
    };
    assert_eq!(
        vagolap.fajlok_olvas(),
        Some((vec![PathBuf::from("/a.jpg")], true))
    );
}

/// Ha a sikeres beillesztés utáni ürítés hibázik, a rendszer vágólapján még a kivágott
/// lista áll, de a következő beillesztés nem használhatja újra.
#[test]
fn hibazo_urites_utan_a_regi_kivagas_nem_illesztodik_be_ujra() -> Result<(), String> {
    let mappa = probamappa("vagolap-hibazo-urites")?;
    let kep = mappa.join("kivagott.jpg");
    std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    let mut vagolap = hamis_vagolap(&mappa.join("vagolap"));
    // program nélkül az ürítés hibát ad, a lista fent marad
    vagolap.urites = Vec::new();
    let mut allapot = RendszerAllapot {
        program: Some(Arc::new(vagolap)),
        ..RendszerAllapot::default()
    };

    allapot.fajlok_vagolapra(vec![kep.clone()], true);
    let olvasott = allapot
        .olvas()
        .ok_or_else(|| "nincs olvasó".to_owned())?
        .recv()
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(olvasott, Some((vec![kep.clone()], true)));

    allapot.urites_ha_sajat(std::slice::from_ref(&kep));
    // előbb a menü kérdez, utána a Ctrl+V kétszer: a régi kivágás egyiknél sem érvényes
    allapot.menu_olvasast_indit(None, Vec::new());
    let menu = loop {
        if let Some(eredmeny) = allapot.menu_olvasast_felvesz() {
            break eredmeny.olvasott;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(menu, Some((Vec::new(), false)), "a menü lekérdezése");
    let mut olvas = || {
        allapot
            .olvas()
            .ok_or_else(|| "nincs olvasó".to_owned())?
            .recv()
            .map_err(|hiba| hiba.to_string())
    };
    for sorszam in 1..=2 {
        assert_eq!(
            olvas()?,
            Some((Vec::new(), false)),
            "a hibázó ürítés után a régi kivágás él, {sorszam}. olvasás"
        );
    }
    // más program új listája már érvényes
    let masik = mappa.join("masik.jpg");
    std::fs::write(&masik, b"kep").map_err(|hiba| hiba.to_string())?;
    hamis_vagolap(&mappa.join("vagolap"))
        .fajlok_ir(std::slice::from_ref(&masik), false)
        .map_err(|hiba| hiba.to_string())?;
    let kulso = olvas()?;
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    assert_eq!(kulso, Some((vec![masik], false)), "a külső lista elveszett");
    Ok(())
}

/// Ha a hiba pillanatában a vágólap sem olvasható, a később előkerülő régi lista akkor sem
/// érvényes; az azután feltett más lista igen.
#[test]
fn olvashatatlan_vagolap_utan_a_regi_lista_nem_ervenyes() {
    let lista = |nev: &str, vagas| Some((vec![PathBuf::from(nev)], vagas));
    let hiba = Mutex::new(Some(IrasHiba { maradt: None }));
    let ures = Some((Vec::new(), false));
    assert_eq!(ervenyes_lista(None, None, &hiba), ures);
    assert_eq!(ervenyes_lista(lista("/regi.jpg", true), None, &hiba), ures);
    assert_eq!(ervenyes_lista(lista("/regi.jpg", true), None, &hiba), ures);
    let uj = lista("/uj.jpg", false);
    assert_eq!(ervenyes_lista(uj.clone(), None, &hiba), uj);
}
