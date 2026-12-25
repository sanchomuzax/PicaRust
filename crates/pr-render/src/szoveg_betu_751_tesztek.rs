//! A #751 hátralévő rajzolási és betűköz-próbái: GPOS tábla, gyors OTF
//! mérés, OTF körvonal szélessége, félkövér körvonallal és a 0 vastagságú
//! "csak körvonal" a körvonal színével.

use super::tesztek::proba_betu;
use crate::szoveg_rajzolo::{szoveg_meret, szoveg_rendereles, SzovegRajzolasParam};

fn u16b(ki: &mut Vec<u8>, ertek: u16) {
    ki.extend_from_slice(&ertek.to_be_bytes());
}

fn i16b(ki: &mut Vec<u8>, ertek: i16) {
    ki.extend_from_slice(&ertek.to_be_bytes());
}

fn u32b(ki: &mut Vec<u8>, ertek: u32) {
    ki.extend_from_slice(&ertek.to_be_bytes());
}

fn gpos_tabla(elso_gid: u16, masodik_gid: u16, fmt1_kern: i16, fmt2_kern: i16) -> Vec<u8> {
    // 1. Subtable 0: Extension (LookupType 9) -> PairPos Format 1: (elso_gid, masodik_gid) -> fmt1_kern
    let mut pair_pos1 = Vec::new();
    u16b(&mut pair_pos1, 1);
    u16b(&mut pair_pos1, 12);
    u16b(&mut pair_pos1, 0x0004);
    u16b(&mut pair_pos1, 0x0000);
    u16b(&mut pair_pos1, 1);
    u16b(&mut pair_pos1, 18);
    u16b(&mut pair_pos1, 1);
    u16b(&mut pair_pos1, 1);
    u16b(&mut pair_pos1, elso_gid);
    u16b(&mut pair_pos1, 1);
    u16b(&mut pair_pos1, masodik_gid);
    i16b(&mut pair_pos1, fmt1_kern);

    let mut ext0 = Vec::new();
    u16b(&mut ext0, 1);
    u16b(&mut ext0, 2);
    u32b(&mut ext0, 8);
    ext0.extend_from_slice(&pair_pos1);

    // 2. Subtable 1: PairPos Format 2: (masodik_gid, elso_gid) -> fmt2_kern
    let mut pair_pos2 = Vec::new();
    u16b(&mut pair_pos2, 2);
    u16b(&mut pair_pos2, 24);
    u16b(&mut pair_pos2, 0x0004);
    u16b(&mut pair_pos2, 0x0000);
    u16b(&mut pair_pos2, 30);
    u16b(&mut pair_pos2, 38);
    u16b(&mut pair_pos2, 2);
    u16b(&mut pair_pos2, 2);
    i16b(&mut pair_pos2, 0);
    i16b(&mut pair_pos2, 0);
    i16b(&mut pair_pos2, 0);
    i16b(&mut pair_pos2, fmt2_kern);
    u16b(&mut pair_pos2, 1);
    u16b(&mut pair_pos2, 1);
    u16b(&mut pair_pos2, masodik_gid);
    u16b(&mut pair_pos2, 1);
    u16b(&mut pair_pos2, masodik_gid);
    u16b(&mut pair_pos2, 1);
    u16b(&mut pair_pos2, 1);
    u16b(&mut pair_pos2, 1);
    u16b(&mut pair_pos2, elso_gid);
    u16b(&mut pair_pos2, 1);
    u16b(&mut pair_pos2, 1);

    let mut lookup0 = Vec::new();
    u16b(&mut lookup0, 9);
    u16b(&mut lookup0, 0);
    u16b(&mut lookup0, 1);
    u16b(&mut lookup0, 8);
    lookup0.extend_from_slice(&ext0);

    let mut lookup1 = Vec::new();
    u16b(&mut lookup1, 2);
    u16b(&mut lookup1, 0);
    u16b(&mut lookup1, 1);
    u16b(&mut lookup1, 8);
    lookup1.extend_from_slice(&pair_pos2);

    let mut lookup_list = Vec::new();
    u16b(&mut lookup_list, 2);
    let l0_off = 6_u16;
    let l1_off = l0_off + lookup0.len() as u16;
    u16b(&mut lookup_list, l0_off);
    u16b(&mut lookup_list, l1_off);
    lookup_list.extend_from_slice(&lookup0);
    lookup_list.extend_from_slice(&lookup1);

    let mut feature_list = Vec::new();
    u16b(&mut feature_list, 1);
    feature_list.extend_from_slice(b"kern");
    u16b(&mut feature_list, 8);
    u16b(&mut feature_list, 0);
    u16b(&mut feature_list, 2);
    u16b(&mut feature_list, 0);
    u16b(&mut feature_list, 1);

    let mut script_list = Vec::new();
    u16b(&mut script_list, 1);
    script_list.extend_from_slice(b"latn");
    u16b(&mut script_list, 8);
    u16b(&mut script_list, 4);
    u16b(&mut script_list, 0);
    u16b(&mut script_list, 0);
    u16b(&mut script_list, 0xffff);
    u16b(&mut script_list, 1);
    u16b(&mut script_list, 0);

    let mut gpos = Vec::new();
    let sl_off = 10_u16;
    let fl_off = sl_off + script_list.len() as u16;
    let ll_off = fl_off + feature_list.len() as u16;
    u16b(&mut gpos, 1);
    u16b(&mut gpos, 0);
    u16b(&mut gpos, sl_off);
    u16b(&mut gpos, fl_off);
    u16b(&mut gpos, ll_off);
    gpos.extend_from_slice(&script_list);
    gpos.extend_from_slice(&feature_list);
    gpos.extend_from_slice(&lookup_list);
    gpos
}

fn sfnt_tabla_csere(betu: &[u8], tag: &[u8; 4], uj_adat: Vec<u8>) -> Vec<u8> {
    let db = u16::from_be_bytes([betu[4], betu[5]]) as usize;
    let mut tablak: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    let mut volt = false;
    for i in 0..db {
        let rec = 12 + i * 16;
        let t: [u8; 4] = betu[rec..rec + 4].try_into().unwrap_or([0; 4]);
        let off = u32::from_be_bytes(betu[rec + 8..rec + 12].try_into().unwrap_or([0; 4])) as usize;
        let len =
            u32::from_be_bytes(betu[rec + 12..rec + 16].try_into().unwrap_or([0; 4])) as usize;
        if &t == tag {
            tablak.push((t, uj_adat.clone()));
            volt = true;
        } else {
            tablak.push((t, betu[off..off + len].to_vec()));
        }
    }
    if !volt {
        tablak.push((*tag, uj_adat));
    }
    tablak.sort_by_key(|(t, _)| *t);
    let mut ki = Vec::new();
    ki.extend_from_slice(&betu[0..4]);
    u16b(&mut ki, tablak.len() as u16);
    ki.extend_from_slice(&[0; 6]);
    let mut hely = 12 + tablak.len() * 16;
    for (cimke, adat) in &tablak {
        ki.extend_from_slice(cimke);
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
fn tdd751_a_gpos_tablabol_is_jon_a_betukoz_ttf_es_otf_uton() -> Result<(), String> {
    use ab_glyph::{Font, FontRef};

    let ttf_alap = proba_betu("GposTtf", "Regular", 400);
    let ttf_gpos = sfnt_tabla_csere(&ttf_alap, b"GPOS", gpos_tabla(1, 2, -200, -150));

    let otf_alap: &[u8] = include_bytes!("../testadatok/Cantarell-VF.otf");
    let otf_ref = FontRef::try_from_slice(otf_alap).map_err(|h| h.to_string())?;
    let (g_a, g_v) = (otf_ref.glyph_id('A').0, otf_ref.glyph_id('V').0);
    let otf_gpos = sfnt_tabla_csere(otf_alap, b"GPOS", gpos_tabla(g_a, g_v, -200, -150));

    let mer = |betu: &[u8], szoveg: &str| {
        szoveg_meret(&SzovegRajzolasParam {
            tartalom: szoveg,
            betu_bajtok: betu,
            subfont: 0,
            betu_px: 100.0,
            szintetikus_felkover: false,
            szintetikus_dolt: false,
            alahuzott: false,
            igazitas: 0,
            kitolto_rgb: 0xff_ffff,
            korvonal_rgb: 0,
            korvonal_vastagsag: 0.0,
            csak_korvonal: false,
            atlatszosag: 1.0,
            forgatas: 0.0,
            kurzor: None,
            kijeloles: None,
        })
        .0
    };

    let ttf_ij = mer(&ttf_gpos, "IJ");
    let ttf_alap_ij = mer(&ttf_alap, "IJ");
    assert!(
        (ttf_ij - (ttf_alap_ij - 20.0)).abs() < 0.01,
        "TTF Format 1 GPOS: {ttf_ij} vs {}",
        ttf_alap_ij - 20.0
    );
    let ttf_ji = mer(&ttf_gpos, "JI");
    assert!(
        (ttf_ji - (ttf_alap_ij - 15.0)).abs() < 0.01,
        "TTF Format 2 GPOS: {ttf_ji} vs {}",
        ttf_alap_ij - 15.0
    );

    let egyseg = f64::from(otf_ref.units_per_em().ok_or("em")?);
    let otf_av = mer(&otf_gpos, "AV");
    let otf_alap_av = mer(otf_alap, "AV");
    let vart_av = otf_alap_av - 200.0 * 100.0 / egyseg;
    assert!(
        (otf_av - vart_av).abs() < 0.05,
        "OTF Format 1 GPOS: {otf_av} vs {vart_av}"
    );
    let otf_va = mer(&otf_gpos, "VA");
    let otf_alap_va = mer(otf_alap, "VA");
    let vart_va = otf_alap_va - 150.0 * 100.0 / egyseg;
    assert!(
        (otf_va - vart_va).abs() < 0.05,
        "OTF Format 2 GPOS: {otf_va} vs {vart_va}"
    );
    Ok(())
}

#[test]
fn tdd751_az_otf_meres_gyorsabb_es_egyezik_a_rajzzal() {
    let otf: &[u8] = include_bytes!("../testadatok/Cantarell-VF.otf");
    let hosszu = "WWWWWWWWWWWWWWWWWWWW";
    let param = SzovegRajzolasParam {
        tartalom: hosszu,
        betu_bajtok: otf,
        subfont: 0,
        betu_px: 48.0,
        szintetikus_felkover: false,
        szintetikus_dolt: false,
        alahuzott: false,
        igazitas: 0,
        kitolto_rgb: 0xff_ffff,
        korvonal_rgb: 0,
        korvonal_vastagsag: 1.0,
        csak_korvonal: false,
        atlatszosag: 1.0,
        forgatas: 0.0,
        kurzor: None,
        kijeloles: None,
    };
    let rajz = szoveg_rendereles(&param);
    let mert = szoveg_meret(&param);
    assert!((mert.0 - rajz.doboz_szel).abs() < 1e-6);
    assert!((mert.1 - rajz.doboz_mag).abs() < 1e-6);
    // terhelt gépen is igaz mérce: tíz mérés együtt is gyorsabb tíz rajzolásnál
    let ido = |munka: &dyn Fn()| {
        let kezdet = std::time::Instant::now();
        (0..10).for_each(|_| munka());
        kezdet.elapsed()
    };
    let rajzolas = ido(&|| drop(szoveg_rendereles(&param)));
    let meres = ido(&|| {
        let _ = szoveg_meret(&param);
    });
    assert!(
        meres * 2 < rajzolas,
        "az OTF mérés ne raszterizáljon ({meres:?}, a rajzolás {rajzolas:?})"
    );
}

#[test]
fn tdd751_az_otf_korvonal_szelessege_egyezik_a_toll_meretevel() -> Result<(), String> {
    let otf: &[u8] = include_bytes!("../testadatok/Cantarell-VF.otf");
    let rajzol = |vastagsag: f64| {
        szoveg_rendereles(&SzovegRajzolasParam {
            tartalom: "I",
            betu_bajtok: otf,
            subfont: 0,
            betu_px: 80.0,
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
        .kep
    };
    let szelesseg = |vastagsag: f64| -> Result<u32, String> {
        let kep = rajzol(vastagsag).ok_or("nincs OTF kép")?;
        let oszlopok: Vec<u32> = kep
            .enumerate_pixels()
            .filter(|(_, _, p)| p.0[3] > 127)
            .map(|(x, _, _)| x)
            .collect();
        match (oszlopok.iter().min(), oszlopok.iter().max()) {
            (Some(min), Some(max)) => Ok(max - min + 1),
            _ => Ok(0),
        }
    };
    let sima = szelesseg(0.0)?;
    assert!(sima > 0);
    assert_eq!(szelesseg(0.25)?, sima + 2, "2px toll");
    assert_eq!(szelesseg(1.0)?, sima + 8, "8px toll");
    let kep8 = rajzol(1.0).ok_or("nincs 8px kép")?;
    let mut min_x = u32::MAX;
    let mut min_y = u32::MAX;
    for (x, y, p) in kep8.enumerate_pixels() {
        if p.0[3] > 200 {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
        }
    }
    assert!(
        kep8.get_pixel(min_x, min_y).0[3] <= 64,
        "a körvonal sarka kerekített, nem szögletes: {:?}",
        kep8.get_pixel(min_x, min_y).0
    );
    Ok(())
}

#[test]
fn tdd751_felkover_es_korvonal_egyutt_korbefogja_a_betut() -> Result<(), String> {
    let ttf = proba_betu("Proba", "Regular", 400);
    let otf: &[u8] = include_bytes!("../testadatok/Cantarell-VF.otf");
    for (nev, betu) in [("TTF", ttf.as_slice()), ("OTF", otf)] {
        let kep = szoveg_rendereles(&SzovegRajzolasParam {
            tartalom: "I",
            betu_bajtok: betu,
            subfont: 0,
            betu_px: 100.0,
            szintetikus_felkover: true,
            szintetikus_dolt: false,
            alahuzott: false,
            igazitas: 0,
            kitolto_rgb: 0xff_ffff,
            korvonal_rgb: 0xff_0000,
            korvonal_vastagsag: 0.5,
            csak_korvonal: false,
            atlatszosag: 1.0,
            forgatas: 0.0,
            kurzor: None,
            kijeloles: None,
        })
        .kep
        .ok_or_else(|| format!("{nev}: nincs kép"))?;
        let jobb_szel = kep
            .enumerate_pixels()
            .filter(|(_, _, p)| p.0[3] > 127)
            .map(|(x, _, _)| x)
            .max()
            .unwrap_or(0);
        let piros_szelen = kep
            .enumerate_pixels()
            .filter(|&(x, _, p)| x + 2 >= jobb_szel && p.0[3] > 127 && p.0[0] > 180 && p.0[1] < 100)
            .count();
        assert!(
            piros_szelen > 10,
            "{nev}: a félkövér jobb szélén is látszania kell a körvonalnak ({piros_szelen})"
        );
    }
    Ok(())
}

#[test]
fn tdd751_nulla_vastagsagu_csak_korvonal_a_korvonal_szinevel_latszik() -> Result<(), String> {
    let ttf = proba_betu("Proba", "Regular", 400);
    let otf: &[u8] = include_bytes!("../testadatok/Cantarell-VF.otf");
    for (nev, betu) in [("TTF", ttf.as_slice()), ("OTF", otf)] {
        let kep = szoveg_rendereles(&SzovegRajzolasParam {
            tartalom: "I",
            betu_bajtok: betu,
            subfont: 0,
            betu_px: 60.0,
            szintetikus_felkover: false,
            szintetikus_dolt: false,
            alahuzott: false,
            igazitas: 0,
            kitolto_rgb: 0xff_ffff,
            korvonal_rgb: 0xff_0000,
            korvonal_vastagsag: 0.0,
            csak_korvonal: true,
            atlatszosag: 1.0,
            forgatas: 0.0,
            kurzor: None,
            kijeloles: None,
        })
        .kep
        .ok_or_else(|| format!("{nev}: a 0 vastagságú csak körvonalnak látszania kell"))?;
        let piros = kep
            .pixels()
            .filter(|p| p.0[3] > 127 && p.0[0] > 180 && p.0[1] < 80 && p.0[2] < 80)
            .count();
        let feher = kep
            .pixels()
            .filter(|p| p.0[3] > 127 && p.0[0] > 180 && p.0[1] > 180 && p.0[2] > 180)
            .count();
        assert!(
            piros > 50 && feher == 0,
            "{nev}: piros={piros}, feher={feher}"
        );
    }
    Ok(())
}

/// A mentett felirat rajza is a `GPOS` betűközt használja, különben az Alkalmaz után a felirat
/// szélessége megugrana a szerkesztőben látotthoz képest.
#[test]
fn tdd751_a_mentett_felirat_betukoze_a_szerkesztoevel_egyezik() -> Result<(), String> {
    use crate::lanc::szoveg::SzovegBlokk;
    use crate::szoveg_rajz::{felirat_rajzolas_betukkel, BetuBajtok, ValasztottBetu};
    use ab_glyph::{Font, FontRef};
    use std::sync::Arc;

    let alap: &[u8] = include_bytes!("../testadatok/Cantarell-VF.otf");
    let betu = FontRef::try_from_slice(alap).map_err(|h| h.to_string())?;
    let (a, v) = (betu.glyph_id('A').0, betu.glyph_id('V').0);
    let egyseg = betu.units_per_em().ok_or("em")?;
    let jobb_szel = |kern: i16| -> Result<u32, String> {
        let bajtok = Arc::new(sfnt_tabla_csere(alap, b"GPOS", gpos_tabla(a, v, kern, 0)));
        let mut blokk = SzovegBlokk::uj("AV".to_owned(), 0.1, 0.2);
        blokk.meret = 0.5;
        blokk.korvonal_vastagsag = 0.0;
        let kep = felirat_rajzolas_betukkel(
            &image::RgbImage::new(400, 200),
            &[blokk],
            1.0,
            &|_| {
                Some(ValasztottBetu {
                    bajtok: BetuBajtok::Tarolt(Arc::clone(&bajtok)),
                    subfont: 0,
                    szintetikus_felkover: false,
                    szintetikus_dolt: false,
                })
            },
        );
        kep.enumerate_pixels()
            .filter(|(_, _, p)| p.0[0] > 127)
            .map(|(x, _, _)| x)
            .max()
            .ok_or_else(|| "nincs felirat a képen".to_owned())
    };
    let elteres = f64::from(jobb_szel(0)?) - f64::from(jobb_szel(-200)?);
    let vart = 200.0 * 100.0 / f64::from(egyseg);
    assert!((elteres - vart).abs() <= 1.0, "{elteres} a várt {vart} helyett");
    Ok(())
}
