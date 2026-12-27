//! A fő eszköztár nézetváltójának mért képi összevetése (#478).

use super::{kepek_osszevetese, kepernyokep_moddal, keptar_ir, TesztMappa};
use std::io::Write;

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
    let py_mappa = crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-toolbar",
        "mappalista_kep_picasapy.py",
        None,
    )?;

    for (fa_nezet, nev) in [(false, "lapos"), (true, "fa")] {
        crate::beallitas_tar::kiir(
            &gyorstar,
            &[(
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(fa_nezet),
            )],
        )?;
        let rust_kep = mappa.0.join(format!("picarust-{nev}.png"));
        kepernyokep_moddal(&keptar, &gyorstar, &rust_kep, "none")?;

        let py_kep = crate::kepernyokep::referencia_mappabol(
            &py_mappa,
            "picasapy-toolbar",
            &format!("picasapy-{nev}.png"),
            "mappalista_kep_picasapy.py",
        )?;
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

/// A mappafejléc működő Lejátszás gombja (#972) a PicasaPy képe szerint: a gomb teljes területe,
/// mindkét mappacsoportból az elsőé. A `racs_fejlec_kep_picasapy.py` képe a mérce.
#[test]
fn a_mappafejlec_lejatszas_gombja_a_picasapy_szerint_972() -> Result<(), String> {
    const GOMB: [u32; 4] = [super::PY_RACS_X + 28, super::PY_RACS_Y + 80, 26, 22];
    let alap = super::TesztMappa::uj("lejatszas-972")?;
    let (keptar, gyorstar) = (alap.0.join("keptar"), alap.0.join("gyorstar"));
    super::keptar_ir(&keptar, &gyorstar)?;
    let kimenet = alap.0.join("racs.png");
    super::kepernyokep_moddal(&keptar, &gyorstar, &kimenet, "none")?;
    let mappa = super::picasapy_referenciak("PICARUST_PICASAPY_FEJLEC_DIR", "picasapy-fejlec")?;
    let merce = crate::kepernyokep::referencia_mappabol(
        &mappa,
        "picasapy-fejlec",
        "picasapy-fejlec.png",
        "racs_fejlec_kep_picasapy.py",
    )?;
    let gomb = |ut: &std::path::Path| -> Result<image::RgbImage, String> {
        let kep = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
        let [x, y, szeles, magas] = GOMB;
        Ok(image::imageops::crop_imm(&kep, x, y, szeles, magas).to_image())
    };
    let (kapott, vart) = (gomb(&kimenet)?, gomb(&merce)?);
    let e = kepek_osszevetese(&kapott, &vart, KUSZOB)?;
    let [x, y, szeles, magas] = GOMB;
    writeln!(
        std::io::stdout().lock(),
        "FELULETHUSEG: fejlec-lejatszas-gomb terulet={x},{y},{szeles}x{magas} kuszob={KUSZOB} eltero={}/{}",
        e.eltero_pixel,
        e.osszes_pixel
    )
    .map_err(|hiba| hiba.to_string())?;
    assert!(e.egyezik(0.05), "a gomb képe eltér: {}", e.eltero_pixel);
    // a jel maga is látszik mindkét képen: üres gomb nem lehet egyező
    for (nev, kep) in [("PicaRust", &kapott), ("PicasaPy", &vart)] {
        let jel = kep.pixels().filter(|p| p.0[0] < 150).count();
        assert!(jel >= 8, "{nev}: a Lejátszás jele nem látszik ({jel})");
    }
    Ok(())
}
