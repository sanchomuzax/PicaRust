use std::io::Write;
use std::path::Path;

use super::racs_tesztek::{keptar_ir, TesztMappa};
use super::{KepElteres, KepernyokepCel};

const PICARUST_OLVASATLAN_SOR_Y: u32 = 152;
const PICASAPY_OLVASATLAN_SOR_Y: u32 = 236;
const TERULET_SZELESSEG: u32 = 230;
const TERULET_MAGASSAG: u32 = 22;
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

fn kivag(forras: &Path, cel: &Path, y: u32) -> Result<(), String> {
    let kep = image::open(forras)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", forras.display()))?
        .into_rgb8();
    image::imageops::crop_imm(&kep, 0, y, TERULET_SZELESSEG, TERULET_MAGASSAG)
        .to_image()
        .save(cel)
        .map_err(|hiba| format!("{} nem menthető: {hiba}", cel.display()))
}

fn meresi_sor(kep: &str, elteres: KepElteres) -> Result<(), String> {
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: oldalsav-olvasatlan terulet=0,{PICARUST_OLVASATLAN_SOR_Y},{TERULET_SZELESSEG}x{TERULET_MAGASSAG} kuszob={CSATORNA_KUSZOB} eltero={}/{}",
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
        "FELULETHUSEG: oldalsav-olvasatlan 3x3 (±1 px környezet) terulet=0,{PICARUST_OLVASATLAN_SOR_Y},{TERULET_SZELESSEG}x{TERULET_MAGASSAG} kuszob={CSATORNA_KUSZOB} eltero={eltero}/{osszes}"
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
    let picasapy = super::picasapy_referencia_fajl("picasapy-racs-unread", "picasapy-none.png")?;
    let munka = TesztMappa::uj("olvasatlan-mappa")?;
    let keptar = munka.0.join("keptar");
    let gyorstar = munka.0.join("gyorstar");
    keptar_ir(&keptar, &gyorstar)?;
    rogzits_egykepes_mappakat(&keptar)?;

    let rust_kep = munka.0.join("picarust.png");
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
    std::thread::spawn(move || super::keszit_olvasatlannal(&cel, &keptar.join("megse-mappa")))
        .join()
        .map_err(|_| "az olvasatlan oldalsáv képernyőkép-futtatója pánikolt".to_owned())??;

    kiadaskep_kiir(&rust_kep)?;
    let picasapy_kep = picasapy;
    let rust_crop = munka.0.join("picarust-oldalsav.png");
    let picasapy_crop = munka.0.join("picasapy-oldalsav.png");
    kivag(&rust_kep, &rust_crop, PICARUST_OLVASATLAN_SOR_Y)?;
    kivag(&picasapy_kep, &picasapy_crop, PICASAPY_OLVASATLAN_SOR_Y)?;
    let elteres = super::png_osszevetese(&rust_crop, &picasapy_crop, CSATORNA_KUSZOB)?;
    meresi_sor("olvasatlan mappa", elteres)?;
    let (eltero_3x3, osszes_3x3) = elteres_3x3(&rust_crop, &picasapy_crop)?;
    meresi_sor_3x3(eltero_3x3, osszes_3x3)?;
    assert!(
        eltero_3x3 * 100 <= osszes_3x3 * 5,
        "az olvasatlan mappasor ±1 px-es eltérése meghaladja az 5%-ot: {eltero_3x3}/{osszes_3x3}"
    );
    Ok(())
}
