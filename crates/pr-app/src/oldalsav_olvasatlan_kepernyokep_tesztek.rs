use std::io::Write;
use std::path::Path;

use image::RgbImage;

use super::racs_tesztek::{keptar_ir, TesztMappa};
use super::{KepElteres, KepernyokepCel};

const OLDALSAV_TETEJE_PICASAPY: u32 = 64;
const OLDALSAV_TETEJE_PICARUST: u32 = 51;
const TERULET_Y: u32 = 133;
const TERULET_SZELESSEG: u32 = 230;
const TERULET_MAGASSAG: u32 = 44;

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
        "FELULETHUSEG: unread-folder terulet=0,{TERULET_Y},{TERULET_SZELESSEG}x{TERULET_MAGASSAG} kuszob=64 eltero={}/{}",
        elteres.eltero_pixel, elteres.osszes_pixel
    )
    .map_err(|hiba| format!("{kep} mérési sor nem írható: {hiba}"))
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
    let Some(picasapy) = super::picasapy_referenciak(
        "PICARUST_PICASAPY_OLVASATLAN_DIR",
        "picasapy-racs-unread",
    )?
    else {
        return Ok(());
    };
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
        aktiv_mappa: Some(1),
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 128,
        felirat_mod: "none".to_owned(),
    };
    std::thread::spawn(move || {
        super::keszit_olvasatlannal(&cel, &keptar.join("megse-mappa"))
    })
    .join()
    .map_err(|_| "az olvasatlan oldalsáv képernyőkép-futtatója pánikolt".to_owned())??;

    kiadaskep_kiir(&rust_kep)?;
    let picasapy_kep = picasapy.join("picasapy-none.png");
    let rust_crop = munka.0.join("picarust-oldalsav.png");
    let picasapy_crop = munka.0.join("picasapy-oldalsav.png");
    kivag(
        &rust_kep,
        &rust_crop,
        OLDALSAV_TETEJE_PICARUST + TERULET_Y,
    )?;
    kivag(
        &picasapy_kep,
        &picasapy_crop,
        OLDALSAV_TETEJE_PICASAPY + TERULET_Y,
    )?;
    let elteres = super::png_osszevetese(&rust_crop, &picasapy_crop, 64)?;
    meresi_sor("olvasatlan mappa", elteres)?;
    assert!(
        elteres.egyezik(0.05),
        "az olvasatlan mappasor eltérése meghaladja az 5%-ot: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}
