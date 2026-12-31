//! A Fehéregyensúly tulajdonságsora nyers EXIF/TIFF bájtokból olvasva: hiányzó mezőnél
//! elmarad, és az ismeretlen kódot számként írja ki (#3558, #1115).

use super::{tulajdonsag_sorok, AllapotAdat, TulajdonsagForras};

fn exif_tiff_wb(white_balance: Option<u16>) -> Vec<u8> {
    let mut tiff = vec![0_u8; 64];
    tiff[..4].copy_from_slice(b"II*\0");
    tiff[4..8].copy_from_slice(&8_u32.to_le_bytes());
    // IFD0 a 8. bájtnál: 1 bejegyzés (ExifIFD = 0x8769, LONG, 1, offset 26)
    tiff[8..10].copy_from_slice(&1_u16.to_le_bytes());
    tiff[10..12].copy_from_slice(&0x8769_u16.to_le_bytes());
    tiff[12..14].copy_from_slice(&4_u16.to_le_bytes());
    tiff[14..18].copy_from_slice(&1_u32.to_le_bytes());
    tiff[18..22].copy_from_slice(&26_u32.to_le_bytes());
    tiff[22..26].copy_from_slice(&0_u32.to_le_bytes());

    // ExifIFD a 26. bájtnál: 0 vagy 1 bejegyzés (WhiteBalance = 0xA403, SHORT, 1)
    if let Some(kod) = white_balance {
        tiff[26..28].copy_from_slice(&1_u16.to_le_bytes());
        tiff[28..30].copy_from_slice(&0xa403_u16.to_le_bytes());
        tiff[30..32].copy_from_slice(&3_u16.to_le_bytes());
        tiff[32..36].copy_from_slice(&1_u32.to_le_bytes());
        tiff[36..38].copy_from_slice(&kod.to_le_bytes());
    }
    tiff
}

fn forras(white_balance: Option<u16>) -> TulajdonsagForras {
    let meta = pr_meta::tulajdonsag::olvas(&exif_tiff_wb(white_balance));
    TulajdonsagForras {
        ut: "album/kep.jpg".to_owned(),
        meret: 2048,
        fajl_elerheto: true,
        allapot: Some(AllapotAdat::default()),
        fajl_ido_tartalek: None,
        video: None,
        meta: Some(meta),
        szemelyek_ini: Vec::new(),
    }
}

#[test]
fn a_feheregyensuly_hianyzo_mezonel_kimarad_ismeretlen_kodnal_szam_lesz_3558_1115() {
    let sorok = tulajdonsag_sorok(&forras(None));
    assert!(
        !sorok.iter().any(|(cim, _)| cim == "Fehéregyensúly"),
        "hiányzó mezőnél nem szabad Fehéregyensúly sort kiírni"
    );

    assert!(tulajdonsag_sorok(&forras(Some(0)))
        .contains(&("Fehéregyensúly".to_owned(), "Automatikus".to_owned())));
    assert!(tulajdonsag_sorok(&forras(Some(1)))
        .contains(&("Fehéregyensúly".to_owned(), "Kézi".to_owned())));
    assert!(tulajdonsag_sorok(&forras(Some(42)))
        .contains(&("Fehéregyensúly".to_owned(), "42".to_owned())));
}
