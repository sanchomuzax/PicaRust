//! A Picasa képpont-hisztogram alapú színtoken-besorolása.

const SZIN_VODOR: [i8; 26] = [
    0, 1, 1, 1, 2, 3, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 5, 5, 5, 5, 6, 6, 0, -1,
];
const SZINES_TOKENS: [&str; 7] = ["red", "orange", "yellow", "green", "blue", "purple", "pink"];
const AKROMATIKUS_TOKENS: [&str; 3] = ["black", "white", "gray"];

/// A teljes RGB raszter alapján adja vissza a Picasa keresőtokenjeit.
///
/// A színes képpontok telítettsége súlyozza a hét hue-vödröt. Az S legfeljebb 50 értékű
/// képpontok és a 25. hue-tized kimarad. A legnagyobb összeg nyer, döntetlennél a magasabb
/// vödörindex. Üres hisztogram esetén a három akromatikus token jár.
pub fn szintokenek(kep: &image::RgbImage) -> Vec<&'static str> {
    let mut osszegek = [0_u128; SZINES_TOKENS.len()];
    for pixel in kep.pixels() {
        let [piros, zold, kek] = pixel.0;
        let maximum = piros.max(zold).max(kek);
        if maximum == 0 {
            continue;
        }
        let minimum = piros.min(zold).min(kek);
        let delta = i32::from(maximum - minimum);
        let telitettseg = (delta * 255) / i32::from(maximum);
        if telitettseg <= 50 {
            continue;
        }

        let piros = i32::from(piros);
        let zold = i32::from(zold);
        let kek = i32::from(kek);
        let hue_kor = if piros == i32::from(maximum) {
            ((zold - kek) * 255) / delta
        } else if zold == i32::from(maximum) {
            ((kek - piros) * 255) / delta + 510
        } else {
            ((piros - zold) * 255) / delta + 1020
        };
        let hue_kor = if hue_kor < 0 { hue_kor + 1530 } else { hue_kor };
        let hue_tized = (hue_kor / 6 / 10) as usize;
        let vodor = SZIN_VODOR[hue_tized];
        if vodor >= 0 {
            osszegek[vodor as usize] += telitettseg as u128;
        }
    }

    let nyertes = osszegek
        .iter()
        .enumerate()
        .max_by_key(|(index, ertek)| (**ertek, *index))
        .map(|(index, ertek)| (index, *ertek));
    match nyertes {
        Some((_, 0)) | None => AKROMATIKUS_TOKENS.to_vec(),
        Some((index, _)) => vec![SZINES_TOKENS[index]],
    }
}
