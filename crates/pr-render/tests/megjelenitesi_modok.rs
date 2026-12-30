use image::RgbImage;
use pr_render::megjelenitesi_modok::{alkalmaz, MegjelenitesiMod};
use std::error::Error;

fn hex_bajtok(hex: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    if !hex.len().is_multiple_of(2) {
        return Err("páratlan hex hossz".into());
    }
    let mut bajtok = Vec::with_capacity(hex.len() / 2);
    let mut hely = 0;
    while hely < hex.len() {
        bajtok.push(u8::from_str_radix(&hex[hely..hely + 2], 16)?);
        hely += 2;
    }
    Ok(bajtok)
}

#[test]
fn minden_mod_a_picasapy_kimenetet_adja() -> Result<(), Box<dyn Error>> {
    let adatok = include_str!("megjelenitesi_modok_elvaras.csv");
    let mut szelesseg = 0u32;
    let mut magassag = 0u32;
    let mut latott = Vec::new();
    for sor in adatok.lines() {
        if let Some(meret) = sor.strip_prefix("# meret,") {
            let mut reszek = meret.split(',');
            szelesseg = reszek.next().ok_or("nincs szélesség")?.parse()?;
            magassag = reszek.next().ok_or("nincs magasság")?.parse()?;
            continue;
        }
        if sor.starts_with('#') || sor.starts_with("mod,") {
            continue;
        }
        let mut mezok = sor.split(',');
        let azonosito = mezok.next().ok_or("nincs mód")?;
        let bemenet = hex_bajtok(mezok.next().ok_or("nincs bemenet")?)?;
        let vart = hex_bajtok(mezok.next().ok_or("nincs kimenet")?)?;
        let mod_ = MegjelenitesiMod::azonositobol(azonosito).ok_or("ismeretlen mód")?;
        latott.push(mod_);
        let kep =
            RgbImage::from_raw(szelesseg, magassag, bemenet.clone()).ok_or("hibás bemeneti kép")?;
        let kimenet = alkalmaz(&kep, mod_);
        assert_eq!(kimenet.as_raw(), &vart, "eltérés a {azonosito} módban");
        assert_eq!(kep.as_raw(), &bemenet, "a bemenet megváltozott");
        // a szórás zaja képenként elölről indul: ugyanaz a kép újrarajzolva sem vibrál
        assert_eq!(alkalmaz(&kep, mod_), kimenet, "{azonosito} másodszorra");
    }
    assert_eq!(latott, MegjelenitesiMod::OSSZES);
    Ok(())
}

#[test]
fn csak_a_normal_es_az_automatikus_nem_modosit_keppontot() {
    for mod_ in MegjelenitesiMod::OSSZES {
        let vart = !matches!(
            mod_,
            MegjelenitesiMod::Normal | MegjelenitesiMod::Automatikus
        );
        assert_eq!(mod_.keppontot_modosit(), vart);
    }
}

#[test]
fn ismeretlen_azonositora_nincs_mod_es_az_ures_kep_ures_marad() {
    for azonosito in ["rdesk", "", "Sepia"] {
        assert_eq!(
            MegjelenitesiMod::azonositobol(azonosito),
            None,
            "{azonosito}"
        );
    }
    for mod_ in MegjelenitesiMod::OSSZES {
        assert_eq!(alkalmaz(&RgbImage::new(0, 0), mod_).dimensions(), (0, 0));
    }
}
