use super::DobozEgyutthatok;

pub(super) fn doboz_menet_kep(
    bemenet: &[[u8; 3]],
    szelesseg: usize,
    magassag: usize,
    vizszintes: bool,
    egyutthatok: DobozEgyutthatok,
) -> Vec<[u8; 3]> {
    let mut kimenet = vec![[0_u8; 3]; bemenet.len()];
    let tengelymeret = if vizszintes { szelesseg } else { magassag };
    let vonalak = if vizszintes { magassag } else { szelesseg };
    let sugar = i64::from(egyutthatok.tavolsag);
    let belso_suly = i64::from(1_u32 << egyutthatok.k);
    let szelso_suly = i64::from(egyutthatok.szelso_suly);
    let kulonbseg = szelso_suly - belso_suly;
    let oszto = i64::from(egyutthatok.oszto);
    for vonal in 0..vonalak {
        let mut osszegek = [0_i64; 3];
        for offset in -sugar..=sugar {
            let suly = if offset == -sugar || offset == sugar {
                szelso_suly
            } else {
                belso_suly
            };
            let mintahely = offset.clamp(0, tengelymeret as i64 - 1) as usize;
            let minta_index = index(vizszintes, szelesseg, vonal, mintahely);
            for (channel, osszeg) in osszegek.iter_mut().enumerate() {
                *osszeg += i64::from(bemenet[minta_index][channel]) * suly;
            }
        }
        for hely in 0..tengelymeret {
            let kimenet_index = index(vizszintes, szelesseg, vonal, hely);
            for (channel, osszeg) in osszegek.iter().enumerate() {
                kimenet[kimenet_index][channel] = (osszeg / oszto) as u8;
            }
            if hely + 1 == tengelymeret {
                continue;
            }
            let regi_hely = (hely as i64 - sugar).clamp(0, tengelymeret as i64 - 1) as usize;
            let uj_bal_hely = (hely as i64 + 1 - sugar).clamp(0, tengelymeret as i64 - 1) as usize;
            let regi_jobb_hely = (hely as i64 + sugar).clamp(0, tengelymeret as i64 - 1) as usize;
            let uj_hely = (hely as i64 + sugar + 1).clamp(0, tengelymeret as i64 - 1) as usize;
            let regi_index = index(vizszintes, szelesseg, vonal, regi_hely);
            let uj_bal_index = index(vizszintes, szelesseg, vonal, uj_bal_hely);
            let regi_jobb_index = index(vizszintes, szelesseg, vonal, regi_jobb_hely);
            let uj_index = index(vizszintes, szelesseg, vonal, uj_hely);
            for (channel, osszeg) in osszegek.iter_mut().enumerate() {
                let regi = i64::from(bemenet[regi_index][channel]);
                let uj = i64::from(bemenet[uj_index][channel]);
                let regi_bal = regi;
                let uj_bal = i64::from(bemenet[uj_bal_index][channel]);
                let regi_jobb = i64::from(bemenet[regi_jobb_index][channel]);
                let uj_jobb = uj;
                *osszeg += belso_suly * (uj - regi)
                    + kulonbseg * (uj_bal + uj_jobb - regi_bal - regi_jobb);
            }
        }
    }
    kimenet
}

pub(super) fn doboz_menet_maszk(
    bemenet: &[u8],
    szelesseg: usize,
    magassag: usize,
    blur: f64,
    vizszintes: bool,
) -> Vec<u8> {
    let tengelymeret = if vizszintes { szelesseg } else { magassag };
    let vonalak = if vizszintes { magassag } else { szelesseg };
    let egyutthatok = super::doboz_egyutthatok(blur.min(tengelymeret as f64 * 0.5));
    let belso_suly = i64::from(1_u32 << egyutthatok.k);
    let szelso_suly = i64::from(egyutthatok.szelso_suly);
    let kulonbseg = szelso_suly - belso_suly;
    let tavolsag = i64::from(egyutthatok.tavolsag);
    let teljes = i64::from(255_u32 * egyutthatok.oszto);
    let oszto = i64::from(egyutthatok.oszto);
    let mut kimenet = vec![255_u8; bemenet.len()];
    for vonal in 0..vonalak {
        let mut osszeg = 0_i64;
        for offset in -tavolsag..=tavolsag {
            let mintahely = offset;
            if mintahely < 0 || mintahely >= tengelymeret as i64 {
                continue;
            }
            let minta_index = index(vizszintes, szelesseg, vonal, mintahely as usize);
            let suly = if offset == -tavolsag || offset == tavolsag {
                szelso_suly
            } else {
                belso_suly
            };
            osszeg += suly * i64::from(255 - bemenet[minta_index]);
        }
        for hely in 0..tengelymeret {
            let kimenet_index = index(vizszintes, szelesseg, vonal, hely);
            kimenet[kimenet_index] = ((teljes - osszeg) / oszto) as u8;
            if hely + 1 == tengelymeret {
                continue;
            }
            let regi_hely = hely as i64 - tavolsag;
            let uj_bal_hely = hely as i64 + 1 - tavolsag;
            let regi_jobb_hely = hely as i64 + tavolsag;
            let uj_hely = hely as i64 + tavolsag + 1;
            let regi = ertek(bemenet, szelesseg, vonal, vizszintes, regi_hely, tengelymeret);
            let uj = ertek(bemenet, szelesseg, vonal, vizszintes, uj_hely, tengelymeret);
            let regi_bal = regi;
            let uj_bal = ertek(bemenet, szelesseg, vonal, vizszintes, uj_bal_hely, tengelymeret);
            let regi_jobb = ertek(bemenet, szelesseg, vonal, vizszintes, regi_jobb_hely, tengelymeret);
            let uj_jobb = uj;
            osszeg += belso_suly * (uj - regi)
                + kulonbseg * (uj_bal + uj_jobb - regi_bal - regi_jobb);
        }
    }
    kimenet
}

fn index(vizszintes: bool, szelesseg: usize, vonal: usize, hely: usize) -> usize {
    if vizszintes {
        vonal * szelesseg + hely
    } else {
        hely * szelesseg + vonal
    }
}

fn ertek(
    bemenet: &[u8],
    szelesseg: usize,
    vonal: usize,
    vizszintes: bool,
    hely: i64,
    tengelymeret: usize,
) -> i64 {
    if !(0..tengelymeret as i64).contains(&hely) {
        return 0;
    }
    let index = index(vizszintes, szelesseg, vonal, hely as usize);
    i64::from(255 - bemenet[index])
}
