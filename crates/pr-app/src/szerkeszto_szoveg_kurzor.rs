//! A feliratmező kurzora (#751): a kattintott pont bájtpozícióra váltása a
//! rajzoló betűmértékeivel, és a kurzorhely visszaadása a beviteli mezőnek.

use super::{szin, Piszkozat};
use crate::{AppWindow, SzovegAllapot};
use slint::ComponentHandle;

const FOKUSZ_LEPES: i32 = 1 << 20;

/// A feliratmező fókuszkérésébe csomagolt kurzorhely visszaállítása.
pub(super) fn fokusz_kerelem(globalis: &SzovegAllapot, byte_offset: Option<usize>) {
    let generacio = (globalis.get_fokusz_kerelem() / FOKUSZ_LEPES + 1).rem_euclid(2048);
    let hely = byte_offset.map_or(FOKUSZ_LEPES - 1, |offset| {
        i32::try_from(offset)
            .unwrap_or(FOKUSZ_LEPES - 2)
            .clamp(0, FOKUSZ_LEPES - 2)
    });
    globalis.set_fokusz_kerelem(generacio * FOKUSZ_LEPES + hely);
}

/// A feliratba kattintott pontot a renderer betűmértékeivel bájtpozícióra váltja.
pub(super) fn kurzor_bajt(app: &AppWindow, p: &Piszkozat, x: f64, y: f64, betu_px: f64) -> usize {
    let globalis = app.global::<SzovegAllapot>();
    let rajz = globalis.invoke_szoveg_render(
        p.tartalom.clone().into(),
        p.betutipus.clone().into(),
        betu_px as f32,
        p.felkover,
        p.dolt,
        p.alahuzott,
        p.igazitas as i32,
        szin(p.kitolto_rgb),
        szin(p.korvonal_rgb),
        p.korvonal_vastagsag as f32,
        p.csak_korvonal,
        p.atlatszosag as f32,
        p.forgatas as f32,
        globalis.get_betu_verzio(),
        -1,
    );
    let sorok: Vec<(usize, usize)> = {
        let mut sorok = Vec::new();
        let mut kezdet = 0;
        for (index, karakter) in p.tartalom.char_indices() {
            if karakter == '\n' {
                let mut veg = index;
                if veg > kezdet && p.tartalom.as_bytes()[veg - 1] == b'\r' {
                    veg -= 1;
                }
                sorok.push((kezdet, veg));
                kezdet = index + karakter.len_utf8();
            }
        }
        let mut veg = p.tartalom.len();
        if veg > kezdet && p.tartalom.as_bytes()[veg - 1] == b'\r' {
            veg -= 1;
        }
        sorok.push((kezdet, veg));
        sorok
    };
    let szelesseg = f64::from(rajz.doboz_szel).max(0.0);
    let magassag = f64::from(rajz.doboz_mag).max(1.0);
    let kepmeret = rajz.kep.size();
    let dx = x - f64::from(kepmeret.width) * 0.5;
    let dy = y - f64::from(kepmeret.height) * 0.5;
    let helyi_x = szelesseg * 0.5 + dx * p.forgatas.cos() + dy * p.forgatas.sin();
    let helyi_y = magassag * 0.5 - dx * p.forgatas.sin() + dy * p.forgatas.cos();
    let sor_magassag = magassag / sorok.len() as f64;
    let index = (helyi_y / sor_magassag).floor() as isize;
    let sor_index = index.clamp(0, sorok.len() as isize - 1) as usize;
    let (kezdet, veg) = sorok[sor_index];
    let sor = &p.tartalom[kezdet..veg];
    let mertes = |resz: &str| {
        f64::from(
            globalis
                .invoke_szoveg_render(
                    resz.into(),
                    p.betutipus.clone().into(),
                    betu_px as f32,
                    p.felkover,
                    p.dolt,
                    false,
                    0,
                    szin(p.kitolto_rgb),
                    szin(p.korvonal_rgb),
                    0.0,
                    false,
                    1.0,
                    0.0,
                    globalis.get_betu_verzio(),
                    -1,
                )
                .doboz_szel,
        )
    };
    let teljes_sor_szel = mertes(sor);
    let sor_bal = match p.igazitas {
        1 => (szelesseg - teljes_sor_szel) * 0.5,
        2 => szelesseg - teljes_sor_szel,
        _ => 0.0,
    };
    let cel_x = helyi_x - sor_bal;
    let mut hatarok = vec![(kezdet, "")];
    for (offset, karakter) in sor.char_indices() {
        let vege = offset + karakter.len_utf8();
        hatarok.push((kezdet + vege, &sor[..vege]));
    }
    let mut bal = 0;
    let mut jobb = hatarok.len();
    while bal < jobb {
        let kozep = bal + (jobb - bal) / 2;
        if mertes(hatarok[kozep].1) < cel_x {
            bal = kozep + 1;
        } else {
            jobb = kozep;
        }
    }
    let jeloltek = [bal.saturating_sub(1), bal.min(hatarok.len() - 1)];
    let legjobb = jeloltek
        .into_iter()
        .min_by(|&a, &b| {
            (mertes(hatarok[a].1) - cel_x)
                .abs()
                .total_cmp(&(mertes(hatarok[b].1) - cel_x).abs())
        })
        .unwrap_or(0);
    hatarok[legjobb].0
}
