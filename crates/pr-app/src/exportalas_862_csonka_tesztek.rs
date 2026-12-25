//! A vágott export csonka vagy érvénytelen helyű IFD1 táblánál (#862): a régi bélyegkép kikerül,
//! az EXIF többi mezője megmarad.

use super::*;

const BELYEG: &[u8] = b"CSONKA_IFD1_BELYEG_862";

/// IFD0 (gyártó) @ 8, a gyártó @ 26, a bélyegkép @ 34, utána három tagot ígérő, két tagos IFD1.
fn csonka_ifd1() -> Vec<u8> {
    let ifd1 = tabla(
        &[(0x0201, 4, 1, 34), (0x0202, 4, 1, BELYEG.len() as u32)],
        0,
    );
    [
        b"II*\0\x08\0\0\0".as_slice(),
        &tabla(&[(0x010F, 2, 7, 26)], 34 + BELYEG.len() as u32),
        b"Kamera\0\0",
        BELYEG,
        &3u16.to_le_bytes(),
        &ifd1[2..26],
    ]
    .concat()
}

/// Az IFD1 mutatója a TIFF-fejlécbe esik: nincs mögötte bélyegkép.
fn fejlecbe_mutato() -> Vec<u8> {
    [
        b"II*\0\x08\0\0\0".as_slice(),
        &tabla(&[(0x010F, 2, 7, 26)], 4),
        b"Kamera\0\0",
    ]
    .concat()
}

#[test]
fn tdd862_2_vagott_kepnel_csonka_ifd1_mellett_az_exif_megmarad() -> Result<(), String> {
    let tar = Tar::uj("csonka-ifd1")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    fs::write(
        tar.f(".picasa.ini"),
        "[csonka.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n\
         [fejlec.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n",
    )
    .map_err(|e| e.to_string())?;
    for (nev, tiff) in [
        ("csonka.jpg", csonka_ifd1()),
        ("fejlec.jpg", fejlecbe_mutato()),
    ] {
        let seg = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat());
        let forras = szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, &[seg]);
        fs::write(tar.f(nev), forras).map_err(|e| e.to_string())?;
        let j = exportal(
            &[Elem {
                forras: tar.f(nev),
                taken_at_override: None,
            }],
            &tar.cel(),
            &merettel(200),
        );
        assert!(j.hibas.is_empty(), "{:?}", j.okok);
        let ki = bajtok(&tar.cel().join(nev))?;
        let van = |minta: &[u8]| ki.windows(minta.len()).any(|w| w == minta);
        assert!(!van(BELYEG), "{nev}: a régi bélyegkép bent maradt");
        assert!(van(b"Kamera"), "{nev}: a gyártó elveszett");
    }
    Ok(())
}
