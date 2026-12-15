use std::io::Write;
use std::path::Path;

use super::racs_tesztek::{keptar_ir, TesztMappa};
use super::{KepElteres, KepernyokepCel};

const PICARUST_MERES_Y: u32 = 133;
const PICASAPY_MERES_Y: u32 = 217;
const TERULET_SZELESSEG: u32 = 230;
const MERES_MAGASSAG: u32 = 44;
const FELIRAT_X: u32 = 25;
const PICARUST_FELIRAT_Y: u32 = 156;
const PICASAPY_FELIRAT_Y: u32 = 240;
const FELIRAT_SZELESSEG: u32 = 120;
const FELIRAT_MAGASSAG: u32 = 14;
const CSATORNA_KUSZOB: u8 = 64;

fn rogzits_egykepes_mappakat(keptar: &Path) -> Result<(), String> {
    let nyar = keptar.join("2024-nyar");
    let tel = keptar.join("2025-tel");
    let megse = keptar.join("megse-mappa");
    let masik = keptar.join("masik-mappa");
    std::fs::rename(&nyar, &megse).map_err(|hiba| hiba.to_string())?;
    std::fs::rename(&tel, &masik).map_err(|hiba| hiba.to_string())?;
    for (mappa, megtart) in [(&megse, "kep-0.jpg"), (&masik, "tel-0.jpg")] {
        for eredmeny in std::fs::read_dir(mappa).map_err(|hiba| hiba.to_string())? {
            let ut = eredmeny.map_err(|hiba| hiba.to_string())?.path();
            if ut.file_name().is_some_and(|nev| nev != megtart) {
                std::fs::remove_file(ut).map_err(|hiba| hiba.to_string())?;
            }
        }
    }
    Ok(())
}

fn kivag_terulet(
    forras: &Path,
    cel: &Path,
    x: u32,
    y: u32,
    szelesseg: u32,
    magassag: u32,
) -> Result<(), String> {
    let kep = image::open(forras)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", forras.display()))?
        .into_rgb8();
    image::imageops::crop_imm(&kep, x, y, szelesseg, magassag)
        .to_image()
        .save(cel)
        .map_err(|hiba| format!("{} nem menthető: {hiba}", cel.display()))
}

fn meresi_sor_nyers(kep: &str, elteres: KepElteres) -> Result<(), String> {
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG-NYERS: oldalsav-olvasatlan terulet=0,{PICARUST_MERES_Y},{TERULET_SZELESSEG}x{MERES_MAGASSAG} kuszob={CSATORNA_KUSZOB} eltero={}/{}",
        elteres.eltero_pixel, elteres.osszes_pixel
    )
    .map_err(|hiba| format!("{kep} mérési sor nem írható: {hiba}"))
}

fn elteres_3x3(elso_ut: &Path, masodik_ut: &Path) -> Result<(usize, usize), String> {
    let rust = image::open(elso_ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", elso_ut.display()))?
        .into_rgb8();
    let picasapy = image::open(masodik_ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", masodik_ut.display()))?
        .into_rgb8();
    let (szelesseg, magassag) = rust.dimensions();
    if picasapy.dimensions() != (szelesseg, magassag) {
        return Err(format!(
            "eltérő képméret a 3x3-as mérésben: {}x{} != {}x{}",
            szelesseg,
            magassag,
            picasapy.width(),
            picasapy.height()
        ));
    }

    let mut eltero = 0usize;
    for y in 0..magassag {
        for x in 0..szelesseg {
            let minta = picasapy.get_pixel(x, y).0;
            let egyezik =
                (y.saturating_sub(1)..=y.saturating_add(1).min(magassag - 1)).any(|helyi_y| {
                    (x.saturating_sub(1)..=x.saturating_add(1).min(szelesseg - 1)).any(|helyi_x| {
                        rust.get_pixel(helyi_x, helyi_y)
                            .0
                            .iter()
                            .zip(minta)
                            .all(|(a, b)| a.abs_diff(b) <= CSATORNA_KUSZOB)
                    })
                });
            if !egyezik {
                eltero += 1;
            }
        }
    }

    Ok((eltero, (szelesseg as usize) * (magassag as usize)))
}

fn meresi_sor_3x3(eltero: usize, osszes: usize) -> Result<(), String> {
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: oldalsav-olvasatlan terulet=0,{PICARUST_MERES_Y},{TERULET_SZELESSEG}x{MERES_MAGASSAG} kuszob={CSATORNA_KUSZOB} eltero={eltero}/{osszes}"
    )
    .map_err(|hiba| format!("3x3-as mérési sor nem írható: {hiba}"))
}

fn kiadaskep_kiir(ut: &Path) -> Result<(), String> {
    let bajtok = std::fs::read(ut).map_err(|hiba| hiba.to_string())?;
    let mut stdout = std::io::stdout();
    for (sorszam, darab) in bajtok.chunks(1800).enumerate() {
        let hexa: String = darab.iter().map(|bajt| format!("{bajt:02x}")).collect();
        let sor = format!("KIADASKEP olvasatlan-mappa {sorszam} {hexa}\n");
        stdout
            .write_all(sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

#[test]
fn az_olvasatlan_mappasor_a_picasapyhez_merheto() -> Result<(), String> {
    let picasapy = super::picasapy_referencia_fajl("picasapy-racs-unread/picasapy-none.png")?;
    let munka = TesztMappa::uj("olvasatlan-mappa")?;
    let keptar = munka.0.join("keptar");
    let gyorstar = munka.0.join("gyorstar");
    keptar_ir(&keptar, &gyorstar)?;
    rogzits_egykepes_mappakat(&keptar)?;

    let rust_kep = munka.0.join("picarust.png");
    let normal_kep = munka.0.join("picarust-normal.png");
    let cel = KepernyokepCel {
        gyoker: keptar.clone(),
        gyorstar,
        kimenet: rust_kep.clone(),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: Some(0),
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 128,
        felirat_mod: "none".to_owned(),
    };
    let normal_cel = KepernyokepCel {
        kimenet: normal_kep.clone(),
        ..cel.clone()
    };
    std::thread::spawn(move || super::keszit_olvasatlannal(&cel, &keptar.join("megse-mappa")))
        .join()
        .map_err(|_| "az olvasatlan oldalsáv képernyőkép-futtatója pánikolt".to_owned())??;
    std::thread::spawn(move || super::keszit(&normal_cel))
        .join()
        .map_err(|_| "a normál oldalsáv képernyőkép-futtatója pánikolt".to_owned())??;

    kiadaskep_kiir(&rust_kep)?;
    let picasapy_kep = picasapy;
    let rust_crop = munka.0.join("picarust-oldalsav.png");
    let picasapy_crop = munka.0.join("picasapy-oldalsav.png");
    kivag_terulet(
        &rust_kep,
        &rust_crop,
        0,
        PICARUST_MERES_Y,
        TERULET_SZELESSEG,
        MERES_MAGASSAG,
    )?;
    kivag_terulet(
        &picasapy_kep,
        &picasapy_crop,
        0,
        PICASAPY_MERES_Y,
        TERULET_SZELESSEG,
        MERES_MAGASSAG,
    )?;
    let elteres = super::png_osszevetese(&rust_crop, &picasapy_crop, CSATORNA_KUSZOB)?;
    meresi_sor_nyers("olvasatlan mappa", elteres)?;
    let (eltero_3x3, osszes_3x3) = elteres_3x3(&rust_crop, &picasapy_crop)?;
    meresi_sor_3x3(eltero_3x3, osszes_3x3)?;
    assert!(
        eltero_3x3 * 100 <= osszes_3x3 * 5,
        "az olvasatlan mappasor ±1 px-es eltérése meghaladja az 5%-ot: {eltero_3x3}/{osszes_3x3}"
    );

    let normal_crop = munka.0.join("picarust-normal-oldalsav.png");
    kivag_terulet(
        &normal_kep,
        &normal_crop,
        0,
        PICARUST_MERES_Y,
        TERULET_SZELESSEG,
        MERES_MAGASSAG,
    )?;
    let (normal_eltero, normal_osszes) = elteres_3x3(&normal_crop, &picasapy_crop)?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG-ELLENPROBA: oldalsav-olvasatlan-nelkul terulet=0,{PICARUST_MERES_Y},{TERULET_SZELESSEG}x{MERES_MAGASSAG} kuszob={CSATORNA_KUSZOB} eltero={normal_eltero}/{normal_osszes}"
    )
    .map_err(|hiba| format!("az ellenpróba mérési sora nem írható: {hiba}"))?;

    let rust_felirat = munka.0.join("picarust-felirat.png");
    let picasapy_felirat = munka.0.join("picasapy-felirat.png");
    let normal_felirat = munka.0.join("picarust-normal-felirat.png");
    kivag_terulet(
        &rust_kep,
        &rust_felirat,
        FELIRAT_X,
        PICARUST_FELIRAT_Y,
        FELIRAT_SZELESSEG,
        FELIRAT_MAGASSAG,
    )?;
    kivag_terulet(
        &normal_kep,
        &normal_felirat,
        FELIRAT_X,
        PICARUST_FELIRAT_Y,
        FELIRAT_SZELESSEG,
        FELIRAT_MAGASSAG,
    )?;
    kivag_terulet(
        &picasapy_kep,
        &picasapy_felirat,
        FELIRAT_X,
        PICASAPY_FELIRAT_Y,
        FELIRAT_SZELESSEG,
        FELIRAT_MAGASSAG,
    )?;
    let (felirat_eltero, felirat_osszes) = elteres_3x3(&rust_felirat, &picasapy_felirat)?;
    let (normal_felirat_eltero, normal_felirat_osszes) =
        elteres_3x3(&normal_felirat, &picasapy_felirat)?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG-FELIRAT: terulet={FELIRAT_X},{PICARUST_FELIRAT_Y},{FELIRAT_SZELESSEG}x{FELIRAT_MAGASSAG} kuszob={CSATORNA_KUSZOB} olvasatlan={felirat_eltero}/{felirat_osszes} normal={normal_felirat_eltero}/{normal_felirat_osszes}"
    )
    .map_err(|hiba| format!("a feliratmérés sora nem írható: {hiba}"))?;
    assert!(
        felirat_eltero * 100 <= felirat_osszes * 5,
        "az olvasatlan mappanév feliratmérése meghaladja az 5%-ot: {felirat_eltero}/{felirat_osszes}"
    );
    assert!(
        normal_felirat_eltero * 100 > normal_felirat_osszes * 5,
        "az olvasatlan nélküli felirat-ellenpróba nem haladja meg az 5%-ot: {normal_felirat_eltero}/{normal_felirat_osszes}"
    );
    Ok(())
}
