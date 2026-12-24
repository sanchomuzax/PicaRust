//! A foltjavítás Poisson-egyenletének közvetlen megoldója (#740).
//
//! A téglalap belső pontjain a `4u - (négy szomszéd) = jobb` rendszert oldja
//! meg, a téglalapon kívül nullát véve (a peremértékek a jobb oldalban
//! vannak): kétirányú szinusztranszformáció (DST-I), osztás a sajátértékkel,
//! vissza. Iteráció nincs, ezért nagy foltnál sem marad el a pontosságtól.
//! A sajátértékek egyszeres pontosságúak, mint a PicasaPy seamlessClone
//! hívásában: 600 képpontos sugárnál ez 5 árnyalatnyi eltérést is jelent,
//! a pontos (dupla) sajátérték a mérés szerint ennyivel tér el tőle.

use std::f64::consts::PI;

#[derive(Clone, Copy, Default)]
struct Komplex {
    re: f64,
    im: f64,
}

impl Komplex {
    fn fazis(szog: f64) -> Self {
        Self {
            re: szog.cos(),
            im: szog.sin(),
        }
    }

    fn szorzat(self, masik: Self) -> Self {
        Self {
            re: self.re * masik.re - self.im * masik.im,
            im: self.re * masik.im + self.im * masik.re,
        }
    }

    fn konjugalt(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }
}

// Kettőhatvány hosszú gyors Fourier-transzformáció helyben.
fn fft(adat: &mut [Komplex], forgatok: &[Komplex]) {
    let hossz = adat.len();
    let mut j = 0;
    for i in 1..hossz {
        let mut bit = hossz >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            adat.swap(i, j);
        }
    }
    let mut resz = 2;
    while resz <= hossz {
        let lepes = hossz / resz;
        for blokk in adat.chunks_exact_mut(resz) {
            let (also, felso) = blokk.split_at_mut(resz / 2);
            for (k, (a, b)) in also.iter_mut().zip(felso.iter_mut()).enumerate() {
                let t = b.szorzat(forgatok[k * lepes]);
                *b = Komplex {
                    re: a.re - t.re,
                    im: a.im - t.im,
                };
                *a = Komplex {
                    re: a.re + t.re,
                    im: a.im + t.im,
                };
            }
        }
        resz *= 2;
    }
}

// Tetszőleges hosszú DST-I, csipjel-transzformációval (Bluestein): egy
// menetben két valós sort dolgoz fel, az egyiket a valós, a másikat a
// képzetes részben.
struct Szinusz {
    csip: Vec<Komplex>,
    mag: Vec<Komplex>,
    forgatok: Vec<Komplex>,
}

impl Szinusz {
    fn uj(n: usize) -> Self {
        let hossz = (3 * n).next_power_of_two();
        let periodus = 4 * (n + 1);
        let csip: Vec<Komplex> = (0..=2 * n)
            .map(|m| Komplex::fazis(PI * ((m * m) % periodus) as f64 / (2 * (n + 1)) as f64))
            .collect();
        let forgatok: Vec<Komplex> = (0..hossz / 2)
            .map(|k| Komplex::fazis(-2.0 * PI * k as f64 / hossz as f64))
            .collect();
        let mut mag = vec![Komplex::default(); hossz];
        for (m, ertek) in csip.iter().enumerate() {
            if m < n {
                mag[m] = ertek.konjugalt();
            }
            if m > 0 {
                mag[hossz - m] = ertek.konjugalt();
            }
        }
        fft(&mut mag, &forgatok);
        Self {
            csip,
            mag,
            forgatok,
        }
    }

    // A `be` sorpár (hossza n) transzformáltja a `be` helyére kerül.
    fn alakit(&self, be: &mut [Komplex], munka: &mut Vec<Komplex>) {
        let hossz = self.mag.len();
        munka.clear();
        munka.resize(hossz, Komplex::default());
        for (j, ertek) in be.iter().enumerate() {
            munka[j + 1] = ertek.szorzat(self.csip[j + 1]);
        }
        fft(munka, &self.forgatok);
        for (ertek, mag) in munka.iter_mut().zip(&self.mag) {
            *ertek = ertek.szorzat(*mag).konjugalt();
        }
        fft(munka, &self.forgatok);
        let c = |k: usize, index: usize| -> Komplex {
            let konv = munka[index].konjugalt();
            let v = konv.szorzat(self.csip[k]);
            Komplex {
                re: v.re / hossz as f64,
                im: v.im / hossz as f64,
            }
        };
        for (hely, ertek) in be.iter_mut().enumerate() {
            let k = hely + 1;
            let (poz, neg) = (c(k, k), c(k, hossz - k));
            *ertek = Komplex {
                re: (poz.im - neg.im) / 2.0,
                im: (neg.re - poz.re) / 2.0,
            };
        }
    }
}

// Minden sor DST-I-je helyben, kettesével.
fn sorok_alakitasa(adat: &mut [f64], szel: usize, dst: &Szinusz) {
    let mut par = vec![Komplex::default(); szel];
    let mut munka = Vec::new();
    for sorok in adat.chunks_mut(2 * szel) {
        let (egyik, masik) = sorok.split_at_mut(szel);
        for (i, hely) in par.iter_mut().enumerate() {
            *hely = Komplex {
                re: egyik[i],
                im: masik.get(i).copied().unwrap_or(0.0),
            };
        }
        dst.alakit(&mut par, &mut munka);
        for (i, ertek) in par.iter().enumerate() {
            egyik[i] = ertek.re;
            if let Some(hely) = masik.get_mut(i) {
                *hely = ertek.im;
            }
        }
    }
}

fn transzponal(adat: &[f64], szel: usize) -> Vec<f64> {
    let mag = adat.len() / szel;
    (0..adat.len())
        .map(|hely| adat[hely % mag * szel + hely / mag])
        .collect()
}

// A `2 - 2cos` tagok az OpenCV szűrőértékei szerint, egyszeres pontosságban.
fn szurok(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 2.0 * (PI / (n + 1) as f64 * (i + 1) as f64).cos() as f32)
        .collect()
}

// Egy csatorna megoldása helyben.
fn csatorna_megoldasa(
    jobb: &mut Vec<f64>,
    szel: usize,
    vizszintes: &Szinusz,
    fuggoleges: &Szinusz,
) {
    let mag = jobb.len() / szel;
    sorok_alakitasa(jobb, szel, vizszintes);
    let mut oszlopok = transzponal(jobb, szel);
    sorok_alakitasa(&mut oszlopok, mag, fuggoleges);
    let (fx, fy) = (szurok(szel), szurok(mag));
    for (hely, ertek) in oszlopok.iter_mut().enumerate() {
        let sajat = (fx[hely / mag] + fy[hely % mag]) - 4.0;
        *ertek /= -f64::from(sajat);
    }
    sorok_alakitasa(&mut oszlopok, mag, fuggoleges);
    *jobb = transzponal(&oszlopok, mag);
    sorok_alakitasa(jobb, szel, vizszintes);
    let arany = 4.0 / ((szel + 1) * (mag + 1)) as f64;
    for ertek in jobb.iter_mut() {
        *ertek *= arany;
    }
}

fn pontos(szel: usize, jobb: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let vizszintes = Szinusz::uj(szel);
    let fuggoleges = Szinusz::uj(jobb.len() / szel);
    let mut eredmeny = vec![[0.0; 3]; jobb.len()];
    for csatorna in 0..3 {
        let mut adat: Vec<f64> = jobb.iter().map(|pont| pont[csatorna]).collect();
        csatorna_megoldasa(&mut adat, szel, &vizszintes, &fuggoleges);
        for (hely, ertek) in eredmeny.iter_mut().zip(adat) {
            hely[csatorna] = ertek;
        }
    }
    eredmeny
}

/// A `szel` széles belső téglalap megoldása képpontértékekké. A PicasaPy
/// csonkol; a kis ráhagyás azért kell, hogy a pontosan egész érték a
/// lebegőpontos maradék miatt ne essen egy szinttel lejjebb.
pub(crate) fn megold(szel: usize, jobb: &[[f64; 3]]) -> Vec<[u8; 3]> {
    pontos(szel, jobb)
        .into_iter()
        .map(|pont| pont.map(|ertek| (ertek + 1e-6).floor().clamp(0.0, 255.0) as u8))
        .collect()
}

#[cfg(test)]
mod tesztek {
    use super::{pontos, Komplex, Szinusz};
    use std::f64::consts::PI;

    // A megoldás maradéka: 4u - szomszédok - jobb, a legnagyobb eltérés.
    fn maradek(szel: usize, jobb: &[[f64; 3]], u: &[[f64; 3]]) -> f64 {
        let mag = jobb.len() / szel;
        let mut legnagyobb = 0.0_f64;
        for j in 0..mag {
            for i in 0..szel {
                for c in 0..3 {
                    let mut ertek = 4.0 * u[j * szel + i][c] - jobb[j * szel + i][c];
                    if i > 0 {
                        ertek -= u[j * szel + i - 1][c];
                    }
                    if i + 1 < szel {
                        ertek -= u[j * szel + i + 1][c];
                    }
                    if j > 0 {
                        ertek -= u[(j - 1) * szel + i][c];
                    }
                    if j + 1 < mag {
                        ertek -= u[(j + 1) * szel + i][c];
                    }
                    legnagyobb = legnagyobb.max(ertek.abs());
                }
            }
        }
        legnagyobb
    }

    #[test]
    fn a_szinusztranszformacio_tetszoleges_hosszban_az_osszeget_adja() {
        for n in [1_usize, 2, 5, 13, 97, 600] {
            let dst = Szinusz::uj(n);
            let be: Vec<Komplex> = (0..n)
                .map(|i| Komplex {
                    re: ((i * 37) % 511) as f64 - 255.0,
                    im: ((i * 11) % 97) as f64,
                })
                .collect();
            let mut ki = be.clone();
            dst.alakit(&mut ki, &mut Vec::new());
            for (k, ertek) in ki.iter().enumerate() {
                let (mut re, mut im) = (0.0, 0.0);
                for (j, x) in be.iter().enumerate() {
                    let s = (PI * ((j + 1) * (k + 1)) as f64 / (n + 1) as f64).sin();
                    re += x.re * s;
                    im += x.im * s;
                }
                assert!(
                    (ertek.re - re).abs() < 1e-7 && (ertek.im - im).abs() < 1e-7,
                    "n={n} k={k}: {} {} helyett {re} {im}",
                    ertek.re,
                    ertek.im
                );
            }
        }
    }

    #[test]
    fn a_kis_meretu_megoldas_kielegiti_az_egyenletet() {
        for (szel, mag) in [(1, 1), (2, 5), (13, 7), (40, 3)] {
            let jobb: Vec<[f64; 3]> = (0..szel * mag)
                .map(|i| [0, 1, 2].map(|c| ((i * 37 + c * 11) % 511) as f64 - 255.0))
                .collect();
            let u = pontos(szel, &jobb);
            // Az egyszeres pontosságú sajátérték miatt nem gépi nulla.
            let hiba = maradek(szel, &jobb, &u);
            assert!(hiba < 1e-2, "{szel}x{mag}: maradék {hiba}");
        }
    }
}
