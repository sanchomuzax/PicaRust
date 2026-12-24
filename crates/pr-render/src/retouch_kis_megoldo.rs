//! A hármas és négyes sugár környéki, apró foltok megoldása (#740).
//
//! Ilyenkor a maszk szűkítése mindent elvisz, az egyenlet pontos megoldása a
//! változatlan cél volna. A PicasaPy mégis egy szinttel eltér tőle, mert az
//! OpenCV egyszeres pontosságú szinusztranszformációjának kerekítési
//! maradékát csonkolja. Ez a modul ugyanazt a számítást végzi, ugyanabban a
//! műveleti sorrendben és összevont szorzás-összeadással (a mért OpenCV
//! bináris így fordult), a 4, 8 és 12 hosszú transzformációkra; a mért
//! futtatással bitre egyezik.

use std::f64::consts::PI;

type Komplex = (f32, f32);

const SIN_120: f32 = 0.866_025_4;

/// Igaz, ha a `n` pont széles (vagy magas) belső téglalap transzformációja
/// itt megvan: a `2n + 2` hosszú 4, 8 vagy 12.
pub(crate) fn kezeli(n: usize) -> bool {
    matches!(n, 1 | 3 | 5)
}

// a*b - c*d, az első szorzat összevonva.
fn kulonbseg(a: f32, b: f32, c: f32, d: f32) -> f32 {
    a.mul_add(b, -(c * d))
}

// a*b + c*d, az első szorzat összevonva.
fn osszeg(a: f32, b: f32, c: f32, d: f32) -> f32 {
    a.mul_add(b, c * d)
}

// Négyes alapú lépés a fordított bitsorrendbe rakott négyes blokkokon (`negyed` a
// pontköz, a forgatótényező lépése `forgato_lepes`).
fn negyes_lepes(adat: &mut [Komplex], forgato: &[Komplex], negyed: usize, forgato_lepes: usize) {
    for blokk in adat.chunks_exact_mut(4 * negyed) {
        for j in 0..negyed {
            let (a, b, c, e) = (j, j + negyed, j + 2 * negyed, j + 3 * negyed);
            let (r0, i0, r1, i1, r2, i2, r3, i3);
            if j == 0 {
                let ((cr, ci), (er, ei)) = (blokk[c], blokk[e]);
                (r1, i1) = (cr + er, ci + ei);
                (r3, i3) = (ci - ei, er - cr);
                let ((ar, ai), (br, bi)) = (blokk[a], blokk[b]);
                (r0, i0) = (ar + br, ai + bi);
                (r2, i2) = (ar - br, ai - bi);
            } else {
                let dw = j * forgato_lepes;
                let (vr, vi) = blokk[b];
                let (wr, wi) = forgato[2 * dw];
                let elso = (kulonbseg(vr, wr, vi, wi), osszeg(vr, wi, vi, wr));
                let (vr, vi) = blokk[c];
                let (wr, wi) = forgato[dw];
                let (p0, q0) = (osszeg(vr, wi, vi, wr), kulonbseg(vr, wr, vi, wi));
                let (vr, vi) = blokk[e];
                let (wr, wi) = forgato[3 * dw];
                let (p3, q3) = (osszeg(vr, wi, vi, wr), kulonbseg(vr, wr, vi, wi));
                (r1, i1) = (q0 + q3, p0 + p3);
                (r3, i3) = (p0 - p3, q3 - q0);
                let (ar, ai) = blokk[a];
                (r0, i0) = (ar + elso.0, ai + elso.1);
                (r2, i2) = (ar - elso.0, ai - elso.1);
            }
            blokk[a] = (r0 + r1, i0 + i1);
            blokk[c] = (r0 - r1, i0 - i1);
            blokk[b] = (r2 + r3, i2 + i3);
            blokk[e] = (r2 - r3, i2 - i3);
        }
    }
}

fn kettes_lepes(adat: &mut [Komplex], forgato: &[Komplex], fel: usize, forgato_lepes: usize) {
    for blokk in adat.chunks_exact_mut(2 * fel) {
        for j in 0..fel {
            let (vr, vi) = blokk[j + fel];
            let (r1, i1) = if j == 0 {
                (vr, vi)
            } else {
                let (wr, wi) = forgato[j * forgato_lepes];
                (kulonbseg(vr, wr, vi, wi), osszeg(vi, wr, vr, wi))
            };
            let (r0, i0) = blokk[j];
            blokk[j] = (r0 + r1, i0 + i1);
            blokk[j + fel] = (r0 - r1, i0 - i1);
        }
    }
}

fn harmas_lepes(adat: &mut [Komplex], forgato: &[Komplex], harmad: usize, forgato_lepes: usize) {
    for blokk in adat.chunks_exact_mut(3 * harmad) {
        for j in 0..harmad {
            let (a, b, c) = (j, j + harmad, j + 2 * harmad);
            let (r1, i1, kulon_re, kulon_im);
            if j == 0 {
                let ((br, bi), (cr, ci)) = (blokk[b], blokk[c]);
                (r1, i1) = (br + cr, bi + ci);
                (kulon_re, kulon_im) = (bi - ci, cr - br);
            } else {
                let (vr, vi) = blokk[b];
                let (wr, wi) = forgato[j * forgato_lepes];
                let (r0, i0) = (kulonbseg(vr, wr, vi, wi), osszeg(vr, wi, vi, wr));
                let (vr, vi) = blokk[c];
                let (wr, wi) = forgato[2 * j * forgato_lepes];
                let (i2, r2) = (kulonbseg(vr, wr, vi, wi), osszeg(vr, wi, vi, wr));
                (r1, i1) = (r0 + i2, i0 + r2);
                (kulon_re, kulon_im) = (i0 - r2, i2 - r0);
            }
            let (r0, i0) = blokk[a];
            blokk[a] = (r0 + r1, i0 + i1);
            let (r0, i0) = (r0 - 0.5 * r1, i0 - 0.5 * i1);
            blokk[b] = (kulon_re.mul_add(SIN_120, r0), kulon_im.mul_add(SIN_120, i0));
            blokk[c] = (
                kulon_re.mul_add(-SIN_120, r0),
                kulon_im.mul_add(-SIN_120, i0),
            );
        }
    }
}

// Az OpenCV sorrendje a valós bemenet fordított bitsorrendjéhez.
fn sorrend(hossz: usize) -> &'static [usize] {
    match hossz {
        4 => &[0, 2, 1, 3],
        8 => &[0, 4, 2, 6, 1, 5, 3, 7],
        _ => &[0, 6, 3, 9, 1, 7, 4, 10, 2, 8, 5, 11],
    }
}

// Valós bemenet transzformációja; a kimenet képzetes része a szükséges.
fn dft(be: &[f32], inverz: bool) -> Vec<f32> {
    let hossz = be.len();
    let forgato: Vec<Komplex> = (0..hossz)
        .map(|i| {
            let szog = -2.0 * PI * i as f64 / hossz as f64;
            (szog.cos() as f32, szog.sin() as f32)
        })
        .collect();
    let mut adat: Vec<Komplex> = sorrend(hossz)
        .iter()
        .map(|&i| (be[i], if inverz { -0.0 } else { 0.0 }))
        .collect();
    negyes_lepes(&mut adat, &forgato, 1, hossz / 4);
    if hossz == 8 {
        kettes_lepes(&mut adat, &forgato, 4, 1);
    } else if hossz == 12 {
        harmas_lepes(&mut adat, &forgato, 4, 1);
    }
    let arany = (1.0 / hossz as f64) as f32;
    adat.into_iter()
        .map(|(_, im)| if inverz { im * -arany } else { im })
        .collect()
}

// Kétdimenziós szinusztranszformáció az OpenCV `dst` lépései szerint.
fn dst(be: &[f32], szel: usize, inverz: bool) -> Vec<f32> {
    let mag = be.len() / szel;
    let sorok: Vec<Vec<f32>> = be
        .chunks_exact(szel)
        .map(|sor| {
            let mut bovitett = vec![0.0; 2 * szel + 2];
            for (i, &ertek) in sor.iter().enumerate() {
                bovitett[i + 1] = ertek;
                bovitett[2 * szel + 1 - i] = -ertek;
            }
            dft(&bovitett, inverz)
        })
        .collect();
    let mut ki = vec![0.0; be.len()];
    for i in 0..szel {
        let mut bovitett = vec![0.0; 2 * mag + 2];
        for (j, sor) in sorok.iter().enumerate() {
            bovitett[j + 1] = sor[i + 1];
            bovitett[2 * mag + 1 - j] = -sor[i + 1];
        }
        let atalakitott = dft(&bovitett, inverz);
        for j in 0..mag {
            ki[j * szel + i] = atalakitott[j + 1];
        }
    }
    ki
}

fn sajatertekek(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 2.0 * (PI / (n + 1) as f64 * (i + 1) as f64).cos() as f32)
        .collect()
}

fn csatorna_megoldasa(mod_kulonbseg: &[f32], szel: usize) -> Vec<f32> {
    let vizszintes = sajatertekek(szel);
    let fuggoleges = sajatertekek(mod_kulonbseg.len() / szel);
    let mut atalakitott = dst(mod_kulonbseg, szel, false);
    for (hely, ertek) in atalakitott.iter_mut().enumerate() {
        *ertek /= vizszintes[hely % szel] + fuggoleges[hely / szel] - 4.0;
    }
    dst(&atalakitott, szel, true)
}

/// A `4u - szomszédok = jobb` rendszer megoldása képpontértékekké; a
/// PicasaPy a negáltját oldja meg és csonkol.
pub(crate) fn megold(szel: usize, jobb: &[[f64; 3]]) -> Vec<[u8; 3]> {
    let mut eredmeny = vec![[0; 3]; jobb.len()];
    for csatorna in 0..3 {
        let negalt: Vec<f32> = jobb.iter().map(|pont| -pont[csatorna] as f32).collect();
        let megoldas = csatorna_megoldasa(&negalt, szel);
        for (hely, ertek) in eredmeny.iter_mut().zip(megoldas) {
            hely[csatorna] = ertek.clamp(0.0, 255.0) as u8;
        }
    }
    eredmeny
}
