use super::*;

const MERES_TAR: &str = include_str!("../../../tests/data/formatumok_fixtures.rs");

#[test]
fn ismeretlen_rawmode_picasapy_elutasitott_merese_nem_kap_korlatlan_eltolast() {
    let minta = MERES_TAR
        .lines()
        .find(|sor| sor.contains("tiff_planar2_photo1_bps32_fill2_ii_offsets5"));
    assert!(minta.is_some(), "hiányzó PicasaPy-minta");
    let Some(minta) = minta else {
        return;
    };
    assert!(minta.contains("szelesseg: None, magassag: None"));
    let hex = minta
        .split_once("hex: \"")
        .and_then(|(_, maradek)| maradek.split_once('\"').map(|(hex, _)| hex));
    assert!(hex.is_some(), "hiányzó mintaadat");
    let Some(hex) = hex else {
        return;
    };
    let (parok, _) = hex.as_bytes().as_chunks::<2>();
    let bajtok = parok
        .iter()
        .map(|par| {
            let szamjegyek = std::str::from_utf8(par).ok()?;
            u8::from_str_radix(szamjegyek, 16).ok()
        })
        .collect::<Option<Vec<_>>>();
    assert!(bajtok.is_some(), "hibás mintaadat");
    let Some(bajtok) = bajtok else {
        return;
    };
    let tiff = Tiff::uj_kep(&bajtok);
    assert!(tiff.is_some(), "érvénytelen TIFF-minta");
    let Some(tiff) = tiff else {
        return;
    };
    let ifd0 = ifd0_beolvas(&tiff);
    let bps = [32];

    assert_eq!(
        super::super::tiff_planar2::planar2_rawmode_hossz(tiff.sorrend, 1, 1, 2, &bps,),
        None
    );
    assert!(planar2_extra_sik_kifutas(
        &tiff,
        &ifd0,
        (5, 3),
        1,
        1,
        2,
        &bps,
    ));
}
