//! Közös dobozelmosás futó összeggel (#658).
//!
//! Több effekt ugyanazt a súlyozott dobozszűrőt futtatja: a középső `2 * tavolsag - 1` minta
//! `belso_suly`, a két szélső `szelso_suly` súlyt kap, az összeg egész osztással áll vissza. A
//! korábbi változat képpontonként az egész ablakot bejárta, így az ideje a sugárral nőtt (egy
//! 1640x1090-es képen a Lomo és a Képregény nyolc másodperc fölött futott). Ez a változat a sor
//! előtagösszegeiből számol, ugyanazzal az egész aritmetikával: a kimenete képpontra azonos, az
//! ideje pedig nem függ a sugártól.

/// A szűrő egész együtthatói; a `tavolsag` legalább 1.
#[derive(Clone, Copy)]
pub(crate) struct Doboz {
    pub(crate) tavolsag: usize,
    pub(crate) szelso_suly: u32,
    pub(crate) belso_suly: u32,
    pub(crate) oszto: u32,
}

/// Amit a szűrő a kép szélén túl lát.
#[derive(Clone, Copy)]
pub(crate) enum Szel {
    /// Állandó érték.
    Allando(u8),
    /// A legszélső képpont ismétlődik.
    Ismetelt,
}

/// Egy menet a soronként tárolt, `csatornak` csatornás képen, vízszintesen vagy függőlegesen.
pub(crate) fn menet(
    bemenet: &[u8],
    szelesseg: usize,
    magassag: usize,
    csatornak: usize,
    vizszintes: bool,
    doboz: Doboz,
    szel: Szel,
) -> Vec<u8> {
    let (hossz, vonalak, lepes, vonallepes) = if vizszintes {
        (szelesseg, magassag, csatornak, szelesseg * csatornak)
    } else {
        (magassag, szelesseg, szelesseg * csatornak, csatornak)
    };
    let tavolsag = doboz.tavolsag;
    if hossz == 0 || tavolsag == 0 || doboz.oszto == 0 {
        return bemenet.to_vec();
    }
    let szelso_suly = u64::from(doboz.szelso_suly);
    let belso_suly = u64::from(doboz.belso_suly);
    let oszto = u64::from(doboz.oszto);
    let mut kimenet = vec![0_u8; bemenet.len()];
    // a vonal a két végén `tavolsag` mintával kiegészítve, és az előtagösszegei
    let mut parnazott = vec![0_u64; hossz + 2 * tavolsag];
    let mut elotag = vec![0_u64; hossz + 2 * tavolsag + 1];
    for vonal in 0..vonalak {
        for csatorna in 0..csatornak {
            let kezdet = vonal * vonallepes + csatorna;
            let (elso, utolso) = match szel {
                Szel::Allando(ertek) => (u64::from(ertek), u64::from(ertek)),
                Szel::Ismetelt => (
                    u64::from(bemenet[kezdet]),
                    u64::from(bemenet[kezdet + (hossz - 1) * lepes]),
                ),
            };
            parnazott[..tavolsag].fill(elso);
            parnazott[tavolsag + hossz..].fill(utolso);
            for hely in 0..hossz {
                parnazott[tavolsag + hely] = u64::from(bemenet[kezdet + hely * lepes]);
            }
            let mut osszeg = 0_u64;
            for (hely, ertek) in parnazott.iter().enumerate() {
                elotag[hely] = osszeg;
                osszeg += ertek;
            }
            elotag[hossz + 2 * tavolsag] = osszeg;
            for hely in 0..hossz {
                let kozep = hely + tavolsag;
                let belso = elotag[kozep + tavolsag] - elotag[kozep + 1 - tavolsag];
                let szelso = parnazott[kozep - tavolsag] + parnazott[kozep + tavolsag];
                kimenet[kezdet + hely * lepes] =
                    ((szelso_suly * szelso + belso_suly * belso) / oszto) as u8;
            }
        }
    }
    kimenet
}

#[cfg(test)]
mod tesztek {
    use super::{menet, Doboz, Szel};

    /// A korábbi, képpontonként az egész ablakot bejáró számolás: ez az összehasonlítás alapja.
    fn ablakos_menet(
        bemenet: &[u8],
        szelesseg: usize,
        magassag: usize,
        csatornak: usize,
        vizszintes: bool,
        doboz: Doboz,
        szel: Szel,
    ) -> Vec<u8> {
        let hossz = (if vizszintes { szelesseg } else { magassag }) as isize;
        let tavolsag = doboz.tavolsag as isize;
        let mut kimenet = vec![0_u8; bemenet.len()];
        for y in 0..magassag {
            for x in 0..szelesseg {
                for csatorna in 0..csatornak {
                    let pozicio = (if vizszintes { x } else { y }) as isize;
                    let mut osszeg = 0_u64;
                    for eltolas in -tavolsag..=tavolsag {
                        let suly = if eltolas.abs() == tavolsag {
                            doboz.szelso_suly
                        } else {
                            doboz.belso_suly
                        };
                        let hely = pozicio + eltolas;
                        let minta = match szel {
                            Szel::Allando(ertek) if hely < 0 || hely >= hossz => ertek,
                            _ => {
                                let hely = hely.clamp(0, hossz - 1) as usize;
                                let (mx, my) = if vizszintes { (hely, y) } else { (x, hely) };
                                bemenet[(my * szelesseg + mx) * csatornak + csatorna]
                            }
                        };
                        osszeg += u64::from(minta) * u64::from(suly);
                    }
                    kimenet[(y * szelesseg + x) * csatornak + csatorna] =
                        (osszeg / u64::from(doboz.oszto)) as u8;
                }
            }
        }
        kimenet
    }

    struct Veletlen(u64);

    impl Veletlen {
        fn kovetkezo(&mut self, hatar: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % hatar.max(1)
        }
    }

    #[test]
    fn a_futo_osszeges_menet_keppontra_azonos_az_ablakos_szamolassal_658() {
        let mut veletlen = Veletlen(658);
        let mut esetek = 0;
        for (szelesseg, magassag) in [(1, 1), (1, 9), (9, 1), (2, 3), (17, 11), (40, 23)] {
            for csatornak in [1, 3] {
                let bemenet: Vec<u8> = (0..szelesseg * magassag * csatornak)
                    .map(|_| veletlen.kovetkezo(256) as u8)
                    .collect();
                // a sugár a képnél kisebb, akkora és jóval nagyobb is lehet
                for tavolsag in [1, 2, 3, 5, 8, 23, 64] {
                    for kitevo in [0_u32, 1, 3, 6] {
                        let belso_suly = 1_u32 << kitevo;
                        let szelso_suly = veletlen.kovetkezo(u64::from(belso_suly)) as u32;
                        let oszto = belso_suly * (2 * tavolsag as u32 - 1) + 2 * szelso_suly;
                        let doboz = Doboz {
                            tavolsag,
                            szelso_suly,
                            belso_suly,
                            oszto,
                        };
                        for szel in [Szel::Allando(255), Szel::Allando(0), Szel::Ismetelt] {
                            for vizszintes in [true, false] {
                                let meret = (szelesseg, magassag, csatornak);
                                let gyors = menet(
                                    &bemenet, szelesseg, magassag, csatornak, vizszintes, doboz,
                                    szel,
                                );
                                let ablakos = ablakos_menet(
                                    &bemenet, szelesseg, magassag, csatornak, vizszintes, doboz,
                                    szel,
                                );
                                assert_eq!(
                                    gyors, ablakos,
                                    "{meret:?}, {tavolsag}, {belso_suly}, {szelso_suly}, {vizszintes}"
                                );
                                esetek += 1;
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(esetek, 6 * 2 * 7 * 4 * 3 * 2);
    }

    #[test]
    fn az_egyseges_kep_egyseges_marad_es_az_ures_kep_nem_omlik_ossze_658() {
        let doboz = Doboz {
            tavolsag: 4,
            szelso_suly: 3,
            belso_suly: 8,
            oszto: 8 * 7 + 6,
        };
        let kep = vec![200_u8; 5 * 4 * 3];
        for vizszintes in [true, false] {
            let egyseges = menet(&kep, 5, 4, 3, vizszintes, doboz, Szel::Ismetelt);
            assert_eq!(egyseges, kep);
            let ures = menet(&[], 0, 0, 3, vizszintes, doboz, Szel::Ismetelt);
            assert!(ures.is_empty());
        }
    }
}
