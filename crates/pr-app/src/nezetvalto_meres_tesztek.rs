//! A fő eszköztár nézetváltójának mért képi összevetése (#478).

use std::io::Write;
use std::path::Path;

use super::{kepek_osszevetese, kepernyokep_moddal, keptar_ir, TesztMappa};

const NEZETVALTO_X: u32 = 160;
const NEZETVALTO_Y: u32 = 38;
const NEZETVALTO_SZELESSEG: u32 = 60;
const NEZETVALTO_MAGASSAG: u32 = 22;
const KUSZOB: u8 = 64;

#[test]
fn a_nezetvalto_kepe_megegyezik_a_picasapyval_mindket_nezetben() -> Result<(), String> {
    let mappa = TesztMappa::uj("nezetvalto")?;
    let keptar = mappa.0.join("keptar");
    let gyorstar = mappa.0.join("gyorstar");
    keptar_ir(&keptar, &gyorstar)?;
    let py_mappa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
        .join(".meres/picasapy-toolbar");
    // a `.meres` gitből kizárt: a CI-n nincs PicasaPy-referencia, ott az összevetés kimarad
    if !py_mappa.is_dir() {
        println!("FELULETHUSEG: kimarad, nincs PicasaPy-referencia (.meres)");
        return Ok(());
    }

    for (fa_nezet, nev, py_nev) in [(false, "lapos", "flat"), (true, "fa", "tree")] {
        crate::beallitas_tar::kiir(
            &gyorstar,
            &[(
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(fa_nezet),
            )],
        )?;
        let rust_kep = mappa.0.join(format!("picarust-{nev}.png"));
        kepernyokep_moddal(&keptar, &gyorstar, &rust_kep, "none")?;

        let py_kep = py_mappa.join(format!("picasapy-{py_nev}.png"));
        let rust = image::open(&rust_kep)
            .map_err(|hiba| format!("{} nem olvasható: {hiba}", rust_kep.display()))?
            .into_rgb8();
        let py = image::open(&py_kep)
            .map_err(|hiba| format!("{} nem olvasható: {hiba}", py_kep.display()))?
            .into_rgb8();
        let rust_nezet = image::imageops::crop_imm(
            &rust,
            NEZETVALTO_X,
            NEZETVALTO_Y,
            NEZETVALTO_SZELESSEG,
            NEZETVALTO_MAGASSAG,
        )
        .to_image();
        let py_nezet = image::imageops::crop_imm(
            &py,
            NEZETVALTO_X,
            NEZETVALTO_Y,
            NEZETVALTO_SZELESSEG,
            NEZETVALTO_MAGASSAG,
        )
        .to_image();
        let elteres = kepek_osszevetese(&rust_nezet, &py_nezet, KUSZOB)?;
        writeln!(
            std::io::stdout().lock(),
            "FELULETHUSEG: eszkoz-sor-nezetvalto-{nev} kuszob={KUSZOB} eltero={}/{}",
            elteres.eltero_pixel,
            elteres.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
        assert!(
            elteres.eltero_arany() < 0.05,
            "a {nev} nézetváltó képe több mint 5%-ban tér el a PicasaPy-tól: {}/{}",
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
    }
    Ok(())
}
