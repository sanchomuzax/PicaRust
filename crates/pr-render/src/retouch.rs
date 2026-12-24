//! A Retusálás foltjavítása (#596).
//
//! A régi Picasa csak a `retouch=1;` jelölőt írta a láncba, a javítás a mentett
//! képbe sült, ezért az ilyen bejegyzés azonosság. A PicasaPy saját
//! kiterjesztése a `retouch=2,<hex>;` alak: a hex húsz jegye öt, egyenként
//! négyjegyű, 65536-odokban mért mező - a célpont x és y koordinátája, a
//! forráspont x és y koordinátája, végül a sugár a kép rövidebb oldalához
//! mérve. Egy bejegyzésben több folt is állhat, vesszővel elválasztva.
//! A folt Poisson-keverés a PicasaPy seamlessClone hívásának
//! geometriájával (#615, #740).

#[path = "retouch_kis_megoldo.rs"]
mod kis_megoldo;
#[path = "retouch_megoldo.rs"]
mod megoldo;

struct Folt {
    cel: (f64, f64),
    forras: (f64, f64),
    sugar: f64,
}

pub(crate) fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let mut eredmeny = kep.clone();
    for nyers in parameterek {
        let folt = dekodol(nyers).ok_or_else(|| crate::Hiba::HibasParameter {
            effekt: "retouch".to_owned(),
            ok: nyers.clone(),
        })?;
        eredmeny = folt_alkalmazasa(&eredmeny, &folt);
    }
    Ok(eredmeny)
}

fn dekodol(nyers: &str) -> Option<Folt> {
    let nyers = nyers.trim();
    if nyers.len() != 20 || !nyers.bytes().all(|bajt| bajt.is_ascii_hexdigit()) {
        return None;
    }
    let mezo = |index: usize| -> Option<f64> {
        let ertek = u32::from_str_radix(&nyers[index * 4..index * 4 + 4], 16).ok()?;
        Some(f64::from(ertek) / 65536.0)
    };
    Some(Folt {
        cel: (mezo(0)?, mezo(1)?),
        forras: (mezo(2)?, mezo(3)?),
        sugar: mezo(4)?,
    })
}

// Tükrözött hely a képen kívülről, ahogy a PicasaPy pereme
// (a szélső képpont nem ismétlődik, a sorrend megfordul).
fn tukor(ertek: i64, meret: i64) -> i64 {
    if meret <= 1 {
        return 0;
    }
    let kor = 2 * meret - 2;
    let maradek = ertek.rem_euclid(kor);
    if maradek < meret {
        maradek
    } else {
        kor - maradek
    }
}

fn minta(kep: &image::RgbImage, x: i64, y: i64) -> [f64; 3] {
    let pixel = kep
        .get_pixel(
            tukor(x, i64::from(kep.width())) as u32,
            tukor(y, i64::from(kep.height())) as u32,
        )
        .0;
    [
        f64::from(pixel[0]),
        f64::from(pixel[1]),
        f64::from(pixel[2]),
    ]
}

fn folt_alkalmazasa(kep: &image::RgbImage, folt: &Folt) -> image::RgbImage {
    let (szel, mag) = (i64::from(kep.width()), i64::from(kep.height()));
    if szel == 0 || mag == 0 {
        return kep.clone();
    }
    let rovidebb = f64::from(kep.width().min(kep.height()));
    // Fél értéknél a PicasaPy párosra kerekít (Python round).
    let sugar = ((folt.sugar * rovidebb).round_ties_even() as i64).max(1);
    let cel = (
        (folt.cel.0 * szel as f64).round_ties_even() as i64,
        (folt.cel.1 * mag as f64).round_ties_even() as i64,
    );
    let forras = (
        (folt.forras.0 * szel as f64).round_ties_even() as i64,
        (folt.forras.1 * mag as f64).round_ties_even() as i64,
    );
    // Egy képpont sugarú körnél a PicasaPy közvetlenül a diszkrét
    // Poisson-egyenletet oldja a középpontra, a négy cél-szomszédot
    // rögzítve; a képszélen ilyenkor semmi nem változik.
    if sugar == 1 {
        let mut eredmeny = kep.clone();
        if cel.0 > 0 && cel.1 > 0 && cel.0 + 1 < szel && cel.1 + 1 < mag {
            let mut osszeg = [0.0; 3];
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let cel_szomszed = minta(kep, cel.0 + dx, cel.1 + dy);
                let forras_szomszed = minta(kep, forras.0 + dx, forras.1 + dy);
                for csatorna in 0..3 {
                    osszeg[csatorna] += cel_szomszed[csatorna] - forras_szomszed[csatorna];
                }
            }
            let forras_kozep = minta(kep, forras.0, forras.1);
            let pixel = [0, 1, 2].map(|csatorna| {
                ((osszeg[csatorna] + 4.0 * forras_kozep[csatorna]) / 4.0)
                    .round_ties_even()
                    .clamp(0.0, 255.0) as u8
            });
            eredmeny.put_pixel(cel.0 as u32, cel.1 as u32, image::Rgb(pixel));
        }
        return eredmeny;
    }
    // A maszk a kör képen belüli forrású pontjai, a folt szélső
    // sora és oszlopa nélkül, ahogy a seamlessClone vágja (#740).
    let maszk_pont = |dx: i64, dy: i64| -> bool {
        dx.abs() < sugar
            && dy.abs() < sugar
            && dx * dx + dy * dy <= sugar * sugar
            && (0..szel).contains(&(forras.0 + dx))
            && (0..mag).contains(&(forras.1 + dy))
    };
    let (mut bx0, mut bx1, mut by0, mut by1) = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
    for dy in -sugar..=sugar {
        for dx in -sugar..=sugar {
            if maszk_pont(dx, dy) {
                bx0 = bx0.min(dx);
                bx1 = bx1.max(dx);
                by0 = by0.min(dy);
                by1 = by1.max(dy);
            }
        }
    }
    if bx1 < bx0 || bx1 - bx0 < 2 || by1 - by0 < 2 {
        return kep.clone();
    }
    let (roi_szel, roi_mag) = ((bx1 - bx0 + 1) as usize, (by1 - by0 + 1) as usize);
    // A téglalap a cél közepére igazodik, tükrözött folytatással.
    let (vagas_x0, vagas_y0) = ((cel.0 - sugar).max(0), (cel.1 - sugar).max(0));
    let (vagas_x1, vagas_y1) = ((cel.0 + sugar + 1).min(szel), (cel.1 + sugar + 1).min(mag));
    let parna = sugar + 4;
    let roi_x0 = cel.0 - vagas_x0 + parna - (roi_szel as i64) / 2;
    let roi_y0 = cel.1 - vagas_y0 + parna - (roi_mag as i64) / 2;
    let mut cel_ertekek: Vec<[f64; 3]> = Vec::with_capacity(roi_szel * roi_mag);
    let mut forras_ertekek: Vec<[f64; 3]> = Vec::with_capacity(roi_szel * roi_mag);
    let mut maszk: Vec<bool> = Vec::with_capacity(roi_szel * roi_mag);
    for j in 0..roi_mag as i64 {
        for i in 0..roi_szel as i64 {
            let (dx, dy) = (bx0 + i, by0 + j);
            let bent = maszk_pont(dx, dy);
            maszk.push(bent);
            forras_ertekek.push(if bent {
                minta(kep, forras.0 + dx, forras.1 + dy)
            } else {
                [0.0; 3]
            });
            let vagas_x = tukor(roi_x0 + i - parna, vagas_x1 - vagas_x0);
            let vagas_y = tukor(roi_y0 + j - parna, vagas_y1 - vagas_y0);
            cel_ertekek.push(minta(kep, vagas_x0 + vagas_x, vagas_y0 + vagas_y));
        }
    }
    // A maszk háromszoros szűkítése: a pont körül a 7x7-es négyzet
    // minden pontja maszk, a téglalapon kívül nem az.
    let szukitett = |i: i64, j: i64| -> bool {
        (-3..=3).all(|dy| {
            (-3..=3).all(|dx| {
                let (x, y) = (i + dx, j + dy);
                x >= 0
                    && y >= 0
                    && (x as usize) < roi_szel
                    && (y as usize) < roi_mag
                    && maszk[y as usize * roi_szel + x as usize]
            })
        })
    };
    // Átmenet minden élen: szűkített pontból a forrásé.
    let mut atmenet_x: Vec<[f64; 3]> = Vec::with_capacity(roi_szel * roi_mag);
    let mut atmenet_y: Vec<[f64; 3]> = Vec::with_capacity(roi_szel * roi_mag);
    for j in 0..roi_mag {
        for i in 0..roi_szel {
            let ertekek = if szukitett(i as i64, j as i64) {
                &forras_ertekek
            } else {
                &cel_ertekek
            };
            let a = ertekek[j * roi_szel + i];
            let b = ertekek[j * roi_szel + tukor(i as i64 + 1, roi_szel as i64) as usize];
            let c = ertekek[tukor(j as i64 + 1, roi_mag as i64) as usize * roi_szel + i];
            atmenet_x.push([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
            atmenet_y.push([c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        }
    }
    // Megoldott pont a téglalap belseje, a perem a cél értéke.
    let (belso_szel, belso_mag) = (roi_szel - 2, roi_mag - 2);
    let mut jobb_oldal: Vec<[f64; 3]> = Vec::with_capacity(belso_szel * belso_mag);
    for j in 1..roi_mag - 1 {
        for i in 1..roi_szel - 1 {
            let mut osszeg = [0.0; 3];
            for csatorna in 0..3 {
                osszeg[csatorna] = -(atmenet_x[j * roi_szel + i][csatorna]
                    - atmenet_x[j * roi_szel + i - 1][csatorna]
                    + atmenet_y[j * roi_szel + i][csatorna]
                    - atmenet_y[(j - 1) * roi_szel + i][csatorna]);
            }
            for (dx, dy) in [(1_i64, 0_i64), (-1, 0), (0, 1), (0, -1)] {
                let (x, y) = (i as i64 + dx, j as i64 + dy);
                if x == 0 || y == 0 || x as usize == roi_szel - 1 || y as usize == roi_mag - 1 {
                    let hatar = cel_ertekek[y as usize * roi_szel + x as usize];
                    for csatorna in 0..3 {
                        osszeg[csatorna] += hatar[csatorna];
                    }
                }
            }
            jobb_oldal.push(osszeg);
        }
    }
    // Az apró foltnál a PicasaPy kerekítési maradéka is látszik (#740),
    // különben a pontos megoldás a mérce.
    let megoldas = if kis_megoldo::kezeli(belso_szel) && kis_megoldo::kezeli(belso_mag) {
        kis_megoldo::megold(belso_szel, &jobb_oldal)
    } else {
        megoldo::megold(belso_szel, &jobb_oldal)
    };
    // Csak a kivágott rész pontja íródik, csonkolt értékkel.
    let mut eredmeny = kep.clone();
    for j in 0..belso_mag {
        for i in 0..belso_szel {
            let vagas_x = roi_x0 + i as i64 + 1 - parna;
            let vagas_y = roi_y0 + j as i64 + 1 - parna;
            if vagas_x >= 0
                && vagas_y >= 0
                && vagas_x < vagas_x1 - vagas_x0
                && vagas_y < vagas_y1 - vagas_y0
            {
                eredmeny.put_pixel(
                    (vagas_x0 + vagas_x) as u32,
                    (vagas_y0 + vagas_y) as u32,
                    image::Rgb(megoldas[j * belso_szel + i]),
                );
            }
        }
    }
    eredmeny
}

#[cfg(test)]
#[path = "retouch_tesztek.rs"]
mod tesztek;
