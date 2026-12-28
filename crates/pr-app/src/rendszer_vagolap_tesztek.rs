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

#[test]
fn az_url_lista_jelzes_nelkul_masolas() {
    let (utak, vagas) = fajllista("# megjegyzés\r\nfile:///k%C3%A9p.jpg\r\nhttp://x/y\r\n");
    assert_eq!(utak, [PathBuf::from("/kép.jpg")]);
    assert!(!vagas);
}

#[cfg(target_os = "linux")]
#[test]
fn linuxon_a_fajlvagolap_segedek_mindket_tipust_kinalnak() {
    let rendszer = rendszer_programjai();
    assert!(rendszer.fajl_iras.len() >= 3);
    let elso = &rendszer.fajl_iras[0];
    assert!(elso
        .argumentumok
        .iter()
        .any(|a| a.contains("x-special/gnome-copied-files") && a.contains("text/uri-list")));
}

#[cfg(target_os = "linux")]
#[test]
fn linuxon_kijelzo_nelkul_a_ket_tipusu_seged_atadja_a_sort() -> Result<(), String> {
    let mappa = probamappa("vagolap-fallback")?;
    let cel = mappa.join("kapott");
    let programok = [
        Program::uj(
            "env",
            &[
                "-u",
                "DISPLAY",
                "-u",
                "WAYLAND_DISPLAY",
                "python3",
                "-c",
                LINUX_VAGOLAP_SZKRIPT,
            ],
        ),
        sh(format!("cat > '{}'", cel.display())),
    ];
    sorban(&programok, b"copy\nfile:///a.jpg").map_err(|hiba| hiba.to_string())?;
    let kapott = std::fs::read_to_string(&cel).map_err(|hiba| hiba.to_string())?;
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    assert_eq!(kapott, "copy\nfile:///a.jpg");
    Ok(())
}
