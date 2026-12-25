//! A TrueType-olvasó és a szövegraszterező próbái (#751) memóriában épített
//! próbabetűvel: egy négyzet alakú `I` és ennek 90 fokkal elforgatott,
//! összetett glifás `J` párja.

use super::{ttf_betuk_adat, TtfForras};
use crate::szoveg_rajzolo::{szoveg_rendereles, SzovegRajzolasParam};

fn u16b(ki: &mut Vec<u8>, ertek: u16) {
    ki.extend_from_slice(&ertek.to_be_bytes());
}

fn i16b(ki: &mut Vec<u8>, ertek: i16) {
    ki.extend_from_slice(&ertek.to_be_bytes());
}

fn u32b(ki: &mut Vec<u8>, ertek: u32) {
    ki.extend_from_slice(&ertek.to_be_bytes());
}

fn be(tabla: &mut [u8], hely: usize, ertek: u16) {
    if let Some(cel) = tabla.get_mut(hely..hely + 2) {
        cel.copy_from_slice(&ertek.to_be_bytes());
    }
}

/// `(100,0)-(700,700)` négyzet, egy kontúrban.
fn negyzet_glifa() -> Vec<u8> {
    let mut g = Vec::new();
    i16b(&mut g, 1);
    for v in [100, 0, 700, 700] {
        i16b(&mut g, v);
    }
    u16b(&mut g, 3);
    u16b(&mut g, 0);
    g.extend_from_slice(&[1, 1, 1, 1]);
    for dx in [100, 0, 600, 0] {
        i16b(&mut g, dx);
    }
    for dy in [0, 700, 0, -700] {
        i16b(&mut g, dy);
    }
    g
}

/// Az 1. glifa 2x2 mátrixszal: xscale=0, scale01=1, scale10=-1, yscale=0,
/// azaz `(x, y) -> (-y, x)`.
fn forgatott_glifa() -> Vec<u8> {
    let mut g = Vec::new();
    i16b(&mut g, -1);
    for v in [-700, 100, 0, 700] {
        i16b(&mut g, v);
    }
    u16b(&mut g, 0x0001 | 0x0002 | 0x0080);
    u16b(&mut g, 1);
    i16b(&mut g, 0);
    i16b(&mut g, 0);
    for v in [0, 0x4000, -0x4000, 0] {
        i16b(&mut g, v);
    }
    g
}

fn nev_tabla(nevek: &[(u16, &str)]) -> Vec<u8> {
    let szovegek: Vec<Vec<u8>> = nevek
        .iter()
        .map(|(_, s)| s.encode_utf16().flat_map(u16::to_be_bytes).collect())
        .collect();
    let mut t = Vec::new();
    u16b(&mut t, 0);
    u16b(&mut t, nevek.len() as u16);
    u16b(&mut t, 6 + nevek.len() as u16 * 12);
    let mut eltolas = 0_u16;
    for ((id, _), szoveg) in nevek.iter().zip(&szovegek) {
        for v in [3, 1, 0x0409, *id, szoveg.len() as u16, eltolas] {
            u16b(&mut t, v);
        }
        eltolas += szoveg.len() as u16;
    }
    for szoveg in szovegek {
        t.extend_from_slice(&szoveg);
    }
    t
}

/// `I` az 1., `J` a 2. glifára (4-es formátumú `cmap`).
fn cmap_tabla() -> Vec<u8> {
    let mut al = Vec::new();
    for v in [4, 0, 0, 4, 4, 1, 0] {
        u16b(&mut al, v);
    }
    // endCode, reservedPad, startCode, idDelta, idRangeOffset
    for v in [u16::from(b'J'), 0xffff, 0] {
        u16b(&mut al, v);
    }
    for v in [u16::from(b'I'), 0xffff] {
        u16b(&mut al, v);
    }
    for v in [1_u16.wrapping_sub(u16::from(b'I')), 1] {
        u16b(&mut al, v);
    }
    for v in [0, 0] {
        u16b(&mut al, v);
    }
    let mut t = Vec::new();
    for v in [0, 1, 3, 1] {
        u16b(&mut t, v);
    }
    u32b(&mut t, 12);
    t.extend_from_slice(&al);
    t
}

/// Teljes TTF a megadott névvel és `OS/2` súlyosztállyal.
pub(crate) fn proba_betu(csalad: &str, alcsalad: &str, suly: u16) -> Vec<u8> {
    proba_betu_nevekkel(&[(1, csalad), (2, alcsalad)], suly)
}

fn proba_betu_nevekkel(nevek: &[(u16, &str)], suly: u16) -> Vec<u8> {
    let glifak = [Vec::new(), negyzet_glifa(), forgatott_glifa()];
    let mut glyf = Vec::new();
    let mut loca = Vec::new();
    u16b(&mut loca, 0);
    for g in &glifak {
        glyf.extend_from_slice(g);
        glyf.resize(glyf.len().next_multiple_of(2), 0);
        u16b(&mut loca, (glyf.len() / 2) as u16);
    }
    let mut head = vec![0_u8; 54];
    be(&mut head, 18, 1000);
    let mut maxp = vec![0_u8; 6];
    be(&mut maxp, 4, 3);
    let mut hhea = vec![0_u8; 36];
    be(&mut hhea, 4, 800);
    be(&mut hhea, 6, (-200_i16) as u16);
    be(&mut hhea, 34, 3);
    let mut hmtx = Vec::new();
    for _ in 0..3 {
        u16b(&mut hmtx, 800);
        i16b(&mut hmtx, 0);
    }
    let mut os2 = vec![0_u8; 78];
    be(&mut os2, 4, suly);
    be(&mut os2, 6, 5);
    let tablak: [(&[u8; 4], Vec<u8>); 9] = [
        (b"OS/2", os2),
        (b"cmap", cmap_tabla()),
        (b"glyf", glyf),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"loca", loca),
        (b"maxp", maxp),
        (b"name", nev_tabla(nevek)),
    ];
    let mut ki = Vec::new();
    u32b(&mut ki, 0x0001_0000);
    u16b(&mut ki, tablak.len() as u16);
    ki.extend_from_slice(&[0; 6]);
    let mut hely = 12 + tablak.len() * 16;
    for (cimke, adat) in &tablak {
        ki.extend_from_slice(*cimke);
        u32b(&mut ki, 0);
        u32b(&mut ki, hely as u32);
        u32b(&mut ki, adat.len() as u32);
        hely += adat.len().next_multiple_of(4);
    }
    for (_, adat) in &tablak {
        ki.extend_from_slice(adat);
        ki.resize(ki.len().next_multiple_of(4), 0);
    }
    ki
}

#[test]
fn tdd751_osszetett_glifa_2x2_matrixa_a_truetype_szerint_forgat() {
    let betu = proba_betu("Proba", "Regular", 400);
    let Some(ttf) = TtfForras::betolt(&betu, 0) else {
        unreachable!("a próbabetű betölthető");
    };
    let pontok: Vec<(f64, f64)> = ttf.konturok(2, 0, 1.0).into_iter().flatten().collect();
    assert!(!pontok.is_empty());
    for (x, y) in pontok {
        assert!(
            (-700.0..=0.0).contains(&x) && (100.0..=700.0).contains(&y),
            "({x}, {y})"
        );
    }
}

/// A próbabetű `I`-je 100 képpontos méretben: piros képpontok száma és a
/// nem átlátszó képpontok szélessége.
fn korvonalas_negyzet(vastagsag: f64) -> (usize, u32) {
    let betu = proba_betu("Proba", "Regular", 400);
    let kep = szoveg_rendereles(&SzovegRajzolasParam {
        tartalom: "I",
        betu_bajtok: &betu,
        subfont: 0,
        betu_px: 100.0,
        szintetikus_felkover: false,
        szintetikus_dolt: false,
        alahuzott: false,
        igazitas: 0,
        kitolto_rgb: 0xff_ffff,
        korvonal_rgb: 0xff_0000,
        korvonal_vastagsag: vastagsag,
        csak_korvonal: false,
        atlatszosag: 1.0,
        forgatas: 0.0,
        kurzor: None,
        kijeloles: None,
    })
    .kep;
    let Some(kep) = kep else {
        return (0, 0);
    };
    let piros = kep
        .pixels()
        .filter(|p| p.0[3] > 60 && p.0[0] > 180 && p.0[1] < 120)
        .count();
    let oszlopok: Vec<u32> = kep
        .enumerate_pixels()
        .filter(|(_, _, p)| p.0[3] > 127)
        .map(|(x, _, _)| x)
        .collect();
    let szel = match (oszlopok.iter().min(), oszlopok.iter().max()) {
        (Some(min), Some(max)) => max - min + 1,
        _ => 0,
    };
    (piros, szel)
}

#[test]
fn tdd751_korvonal_vastagsaga_a_kerekitett_nyolcszoros() {
    let (_, sima) = korvonalas_negyzet(0.0);
    assert_eq!(sima, 60);
    // round(0,05 * 8) = 0: nincs körvonal
    assert_eq!(korvonalas_negyzet(0.05), (0, sima));
    // round(0,2 * 8) = 2 képpontos toll: 1-1 képpont kifelé
    let (piros, szel) = korvonalas_negyzet(0.2);
    assert!(piros > 100, "{piros}");
    assert_eq!(szel, sima + 2);
    // teljes vastagság: 8 képpontos toll, 4-4 képpont kifelé
    assert_eq!(korvonalas_negyzet(1.0).1, sima + 8);
}

#[test]
fn tdd751_a_semibold_nem_felkover_valtozat() {
    for (alcsalad, suly, vart) in [
        ("Regular", 400, false),
        ("SemiBold", 600, false),
        ("Semi Bold", 600, false),
        ("Bold", 700, true),
    ] {
        let adat = ttf_betuk_adat(&proba_betu("Proba", alcsalad, suly));
        assert_eq!(
            adat.iter().map(|a| a.felkover).collect::<Vec<_>>(),
            vec![vart],
            "{alcsalad}"
        );
    }
}

/// Az `I` négyzet közepének képpontja, kitöltéssel vagy csak körvonallal.
fn negyzet_kozepe(csak_korvonal: bool) -> Option<[u8; 4]> {
    let betu = proba_betu("Proba", "Regular", 400);
    let kep = szoveg_rendereles(&SzovegRajzolasParam {
        tartalom: "I",
        betu_bajtok: &betu,
        subfont: 0,
        betu_px: 100.0,
        szintetikus_felkover: false,
        szintetikus_dolt: false,
        alahuzott: false,
        igazitas: 0,
        kitolto_rgb: 0xff_ffff,
        korvonal_rgb: 0xff_0000,
        korvonal_vastagsag: 1.0,
        csak_korvonal,
        atlatszosag: 1.0,
        forgatas: 0.0,
        kurzor: None,
        kijeloles: None,
    })
    .kep?;
    let lathato: Vec<(u32, u32)> = kep
        .enumerate_pixels()
        .filter(|(_, _, p)| p.0[3] > 127)
        .map(|(x, y, _)| (x, y))
        .collect();
    let (x0, x1) = (
        lathato.iter().map(|p| p.0).min()?,
        lathato.iter().map(|p| p.0).max()?,
    );
    let (y0, y1) = (
        lathato.iter().map(|p| p.1).min()?,
        lathato.iter().map(|p| p.1).max()?,
    );
    kep.get_pixel_checked((x0 + x1) / 2, (y0 + y1) / 2)
        .map(|p| p.0)
}

#[test]
fn tdd751_csak_korvonalnal_a_betu_belseje_atlatszo() {
    assert_eq!(negyzet_kozepe(false), Some([255, 255, 255, 255]));
    assert_eq!(negyzet_kozepe(true).map(|p| p[3]), Some(0));
}

#[test]
fn tdd751_a_regi_csaladnev_is_feljegyzett_valtozat() {
    let nevek = [
        (1, "Proba Light"),
        (2, "Regular"),
        (16, "Proba"),
        (17, "Light"),
    ];
    let adat: Vec<(String, bool, u16)> = ttf_betuk_adat(&proba_betu_nevekkel(&nevek, 300))
        .into_iter()
        .map(|a| (a.csalad, a.alnev, a.suly))
        .collect();
    assert_eq!(
        adat,
        vec![
            ("Proba".to_owned(), false, 300),
            ("Proba Light".to_owned(), true, 300)
        ]
    );
}

/// A kijelölés rétege mindkét rajzolási úton (TTF és CFF): sötétkék háttér,
/// fehér betű, és a kijelöletlen rész változatlan.
#[test]
fn tdd751_a_kijeloles_sotetkek_hattere_mindket_rajzolasi_uton() -> Result<(), String> {
    const CFF: &[u8] = include_bytes!("../testadatok/Cantarell-VF.otf");
    const TTF: &[u8] = include_bytes!("../../pr-app/ui/fonts/OpenSans-Regular.ttf");
    for (nev, betu) in [("TTF", TTF), ("CFF", CFF)] {
        let rajz = |kijeloles| {
            szoveg_rendereles(&SzovegRajzolasParam {
                tartalom: "HH\nHH",
                betu_bajtok: betu,
                subfont: 0,
                betu_px: 60.0,
                szintetikus_felkover: false,
                szintetikus_dolt: false,
                alahuzott: false,
                igazitas: 0,
                kitolto_rgb: 0x00_ff00,
                korvonal_rgb: 0,
                korvonal_vastagsag: 0.0,
                csak_korvonal: false,
                atlatszosag: 0.5,
                forgatas: 0.0,
                kurzor: None,
                kijeloles,
            })
        };
        let szamol =
            |kep: &image::RgbaImage, szin: [u8; 4]| kep.pixels().filter(|p| p.0 == szin).count();
        // az első sor második betűjétől a második sor első betűjének végéig
        let (Some(sima), Some(jelolt)) = (rajz(None).kep, rajz(Some((1, 4))).kep) else {
            return Err(format!("{nev}: nincs kép"));
        };
        assert_eq!(sima.dimensions(), jelolt.dimensions(), "{nev}");
        assert_eq!(
            szamol(&sima, [0, 0, 128, 255]),
            0,
            "{nev}: kijelölés nélkül"
        );
        let hatter = szamol(&jelolt, [0, 0, 128, 255]);
        assert!(hatter > 1000, "{nev}: sötétkék háttér ({hatter})");
        // a kijelölt betű tömör fehér, a szöveg átlátszóságától függetlenül
        let feher = szamol(&jelolt, [255, 255, 255, 255]);
        assert!(feher > 100, "{nev}: fehér kijelölt betű ({feher})");
        // a kijelöletlen betűk a kitöltőszínükben maradnak
        let zold = jelolt
            .pixels()
            .filter(|p| p.0[0] == 0 && p.0[1] == 255 && p.0[2] == 0 && p.0[3] == 128)
            .count();
        assert!(zold > 100, "{nev}: kijelöletlen betű ({zold})");
    }
    Ok(())
}
