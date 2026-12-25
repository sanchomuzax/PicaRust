//! Előnézet nélküli RAW fájlok kezelése a duplikátum-keresőben (#774).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

use super::super::belso_tesztek::MunkaMappa;
use super::{keres_hatterszalon, HatokorCel, HatterUzenet, KepAdat};

const GYERMEK_ENV: &str = "PICARUST_774_RAW_HATOKOR_CHILD";

fn tiff_fejlec_elonezet_nelkul(tartalom: &[u8]) -> Vec<u8> {
    let mut bajtok = b"II*\x00\x08\x00\x00\x00".to_vec();
    bajtok.extend_from_slice(tartalom);
    bajtok
}

fn kepadat(ut: &Path) -> Result<KepAdat, String> {
    let adat = fs::metadata(ut).map_err(|h| h.to_string())?;
    Ok(KepAdat {
        ut: ut.to_path_buf(),
        mtime_ns: pr_scan::modositasi_ido_ns(&adat),
        meret: adat.len(),
    })
}

#[test]
fn duplikatum_774_elonezet_nelkuli_nyers_fajl_gyermek() -> Result<(), String> {
    let Ok(mappa) = std::env::var(GYERMEK_ENV) else {
        return Ok(());
    };
    let alap = PathBuf::from(mappa);
    let nyers_a = alap.join("elonezet_nelkul_a.dng");
    let nyers_b = alap.join("elonezet_nelkul_b.raw");
    let elonezetes = alap.join("elonezetes.cr2");
    let par_jpg = alap.join("par.jpg");
    let azonos_1 = alap.join("azonos_1.cr2");
    let azonos_2 = alap.join("azonos_2.cr2");
    let video = alap.join("klip.mp4");
    let hianyzo = alap.join("hianyzo.nef");

    let mut kepek = Vec::new();
    for ut in [
        &nyers_a,
        &nyers_b,
        &elonezetes,
        &par_jpg,
        &azonos_1,
        &azonos_2,
        &video,
    ] {
        kepek.push(kepadat(ut)?);
    }
    kepek.push(KepAdat {
        ut: hianyzo,
        mtime_ns: 1,
        meret: 16,
    });

    let (ki, be) = mpsc::channel();
    keres_hatterszalon(
        1,
        HatokorCel::Kijeloles(kepek),
        true,
        None,
        Arc::new(AtomicBool::new(false)),
        ki,
    );

    let (pontos, hasonlo, hiba, megszakitva) = be
        .try_iter()
        .find_map(|uzenet| match uzenet {
            HatterUzenet::KeresesKesz {
                pontos,
                hasonlo,
                hiba,
                megszakitva,
                ..
            } => Some((pontos, hasonlo, hiba, megszakitva)),
            _ => None,
        })
        .ok_or("nem érkezett keresési eredmény")?;

    assert!(!megszakitva);
    assert_eq!(hiba, None, "hibaüzenet jelent meg: {hiba:?}");
    assert_eq!(pontos.len(), 1, "pontos csoportok: {pontos:?}");
    assert_eq!(pontos[0].utak, vec![azonos_1, azonos_2]);
    assert_eq!(
        hasonlo.len(),
        1,
        "csak a használható előnézetes RAW és párja lehet hasonló csoportban: {hasonlo:?}"
    );
    assert_eq!(hasonlo[0].utak, vec![elonezetes, par_jpg]);
    assert_eq!(hasonlo[0].max_tavolsag, 0);
    Ok(())
}

#[test]
fn tdd774_elonezet_nelkuli_raw_hiba_nelkul_kimarad_es_naplozodik() -> Result<(), String> {
    let munka = MunkaMappa::uj("raw-774")?;
    let a1 = Path::new(env!("CARGO_MANIFEST_DIR")).join("referencia/picasapy-dedup/minta/a1.jpg");
    let a1_bajtok = fs::read(&a1).map_err(|h| h.to_string())?;

    let nyers_a = munka.0.join("elonezet_nelkul_a.dng");
    let nyers_b = munka.0.join("elonezet_nelkul_b.raw");
    let elonezetes = munka.0.join("elonezetes.cr2");
    let par_jpg = munka.0.join("par.jpg");
    let azonos_1 = munka.0.join("azonos_1.cr2");
    let azonos_2 = munka.0.join("azonos_2.cr2");
    let video = munka.0.join("klip.mp4");

    fs::write(&nyers_a, tiff_fejlec_elonezet_nelkul(b"elso nyers")).map_err(|h| h.to_string())?;
    fs::write(&nyers_b, tiff_fejlec_elonezet_nelkul(b"masodik nyers"))
        .map_err(|h| h.to_string())?;
    fs::write(&elonezetes, tiff_fejlec_elonezet_nelkul(&a1_bajtok)).map_err(|h| h.to_string())?;
    fs::write(&par_jpg, &a1_bajtok).map_err(|h| h.to_string())?;
    let azonos_tartalom = tiff_fejlec_elonezet_nelkul(b"azonos elonezet nelkuli raw");
    fs::write(&azonos_1, &azonos_tartalom).map_err(|h| h.to_string())?;
    fs::write(&azonos_2, &azonos_tartalom).map_err(|h| h.to_string())?;
    fs::write(&video, b"nem dekodolhato video").map_err(|h| h.to_string())?;

    let kimenet = Command::new(std::env::current_exe().map_err(|h| h.to_string())?)
        .arg("duplikatum_774_elonezet_nelkuli_nyers_fajl_gyermek")
        .arg("--nocapture")
        .env(GYERMEK_ENV, &munka.0)
        .output()
        .map_err(|h| h.to_string())?;
    let stderr = String::from_utf8_lossy(&kimenet.stderr);
    if !kimenet.status.success() {
        return Err(format!("a gyermekteszt elbukott: {stderr}"));
    }

    for nev in [
        "elonezet_nelkul_a.dng",
        "elonezet_nelkul_b.raw",
        "azonos_1.cr2",
        "azonos_2.cr2",
    ] {
        let sorok = stderr
            .lines()
            .filter(|sor| sor.contains(nev) && sor.contains("nem olvasható belőle előnézet"))
            .count();
        assert_eq!(sorok, 1, "fájlonként egy naplósor kell ({nev}): {stderr}");
    }
    assert!(
        !stderr.contains("elonezetes.cr2"),
        "az előnézetes RAW is kihagyásként naplózódott: {stderr}"
    );
    assert!(
        !stderr.contains("klip.mp4"),
        "videó is nyers naplósort kapott: {stderr}"
    );
    assert!(
        !stderr.contains("hianyzo.nef"),
        "hiányzó fájl is előnézet-hiány naplósort kapott: {stderr}"
    );
    Ok(())
}
