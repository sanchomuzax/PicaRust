//! Az ikon beépítésének és méreteinek próbái (#1147).

use super::{ikonmeret, CIMSOR_IKON, TALCA_IKON};

#[path = "../ikon_eroforras.rs"]
mod ikon_eroforras;
use ikon_eroforras::{ikonkepek, res_fajl, IKONCSOPORT};

const ICO: &[u8] = include_bytes!("../../../assets/logo/picarust.ico");

fn u16_itt(adat: &[u8], hely: usize) -> u16 {
    u16::from_le_bytes([adat[hely], adat[hely + 1]])
}

fn u32_itt(adat: &[u8], hely: usize) -> usize {
    let bajtok = [adat[hely], adat[hely + 1], adat[hely + 2], adat[hely + 3]];
    u32::from_le_bytes(bajtok) as usize
}

/// A `.res` tételei: típus, azonosító, adat.
fn tetelek(res: &[u8]) -> Vec<(u16, u16, &[u8])> {
    let mut ki = Vec::new();
    let mut hely = 0;
    while hely < res.len() {
        let (hossz, fejlec) = (u32_itt(res, hely), u32_itt(res, hely + 4));
        let adat = &res[hely + fejlec..hely + fejlec + hossz];
        ki.push((u16_itt(res, hely + 10), u16_itt(res, hely + 14), adat));
        hely = (hely + fejlec + hossz).next_multiple_of(4);
    }
    ki
}

#[test]
fn az_eroforras_kepei_bajtra_a_forras_ikonjai_1147() -> Result<(), String> {
    let kepek = ikonkepek(ICO)?;
    let oldalak: Vec<u8> = kepek.iter().map(|kep| kep.fejlec[0]).collect();
    // a 256 képpontos oldal az .ico alakjában 0
    assert_eq!(oldalak, [16, 24, 32, 48, 0]);

    let res = res_fajl(ICO)?;
    let tetelek = tetelek(&res);
    assert_eq!(tetelek.len(), 7, "üres első tétel, öt kép, egy csoport");
    assert_eq!(tetelek[0], (0, 0, &[][..]));
    for (i, kep) in kepek.iter().enumerate() {
        assert_eq!(tetelek[i + 1], (3, i as u16 + 1, kep.kep));
    }
    let (tipus, azonosito, csoport) = tetelek[6];
    assert_eq!((tipus, azonosito), (14, IKONCSOPORT));
    assert_eq!(csoport.len(), 6 + 5 * 14);
    assert_eq!(u16_itt(csoport, 4), 5);
    for (i, kep) in kepek.iter().enumerate() {
        let bejegyzes = &csoport[6 + 14 * i..20 + 14 * i];
        assert_eq!(&bejegyzes[..12], kep.fejlec);
        assert_eq!(u16_itt(bejegyzes, 12), i as u16 + 1);
    }
    Ok(())
}

#[test]
fn a_csonka_vagy_idegen_ico_hiba_1147() {
    for rossz in [
        &[][..],
        &ICO[..5],
        &ICO[..80],
        &ICO[..ICO.len() - 1],
        b"PNG...",
    ] {
        assert!(res_fajl(rossz).is_err(), "{} bájt", rossz.len());
    }
}

#[test]
fn az_ikon_merete_a_kijelzo_meretaranyat_koveti_1147() {
    for (arany, kicsi, nagy) in [(1.0, 16, 32), (1.25, 20, 40), (1.5, 24, 48), (2.0, 32, 64)] {
        assert_eq!(ikonmeret(CIMSOR_IKON, arany), kicsi);
        assert_eq!(ikonmeret(TALCA_IKON, arany), nagy);
    }
}

#[cfg(not(windows))]
#[test]
fn a_linuxos_ablak_kepe_a_logo_1147() -> Result<(), String> {
    let (rgba, szel, mag) = super::ikonkep()?;
    assert_eq!((szel, mag, rgba.len()), (48, 48, 48 * 48 * 4));
    let szinek: std::collections::HashSet<[u8; 3]> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|keppont| keppont[3] == 255)
        .map(|keppont| [keppont[0], keppont[1], keppont[2]])
        .collect();
    // az öt zárlapát színe az assets/logo/README.md szerint
    for szin in [
        [0xEF, 0x3E, 0x3A],
        [0xF8, 0xB8, 0x13],
        [0x13, 0xA6, 0x5A],
        [0x34, 0x78, 0xDB],
        [0x93, 0x48, 0xB8],
    ] {
        assert!(szinek.contains(&szin), "hiányzó szín: {szin:02X?}");
    }
    assert_eq!(rgba[(24 * 48 + 24) * 4 + 3], 0, "a nyílás átlátszó");
    Ok(())
}
