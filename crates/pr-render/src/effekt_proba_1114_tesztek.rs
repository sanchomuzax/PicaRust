//! Az effektek próbái a PicasaPy futtatásából (#1114). A várt értékeket a
//! generáló szkript által írt elvárásfájl adja, a próba azt olvassa.
use image::{Rgb, RgbImage};
const ELVARAS: &str = include_str!("../tests/effekt_proba_1114_elvaras.txt");
fn rekordok() -> Vec<Vec<String>> {
    let mut tokenok = ELVARAS.split_whitespace();
    let mut rekordok = Vec::new();
    while let Some(cimke) = tokenok.next() {
        let darab = match cimke {
            "allapot4157" => 2,
            "bemenet4906" => 3,
            "glimmer" => 5,
            "hdr51" => 6,
            _ => 7,
        };
        let mut rekord = vec![cimke.to_owned()];
        rekord.extend(tokenok.by_ref().take(darab).map(str::to_owned));
        rekordok.push(rekord);
    }
    rekordok
}
// Hiányos elvárásfájlnál a próba bukjon, ne nulla esettel legyen zöld.
fn darab(rekordok: &[Vec<String>], cimke: &str) -> usize {
    rekordok.iter().filter(|r| r[0] == cimke).count()
}
fn szam<T: std::str::FromStr>(szoveg: &str) -> Result<T, String> {
    szoveg.parse().map_err(|_| format!("hibás szám: {szoveg}"))
}
fn hexszam(szoveg: &str) -> Result<u64, String> {
    u64::from_str_radix(szoveg, 16).map_err(|_| format!("hibás szám: {szoveg}"))
}
fn fnv1a64(kep: &RgbImage) -> u64 {
    kep.as_raw()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, bajt| {
            (hash ^ u64::from(*bajt)).wrapping_mul(0x100_0000_01b3)
        })
}
fn lanc_kep(lanc: &str, kep: &RgbImage) -> Result<RgbImage, String> {
    crate::alkalmaz(lanc, kep).map_err(|hiba| format!("a lánc hibát adott: {lanc}: {hiba}"))
}
// Eltérésnél az első különböző képpont várt és kapott értéke is kiíródik.
fn ellenoriz(
    bemenet: &RgbImage,
    eredmeny: &RgbImage,
    vart: &[String],
    cimke: &str,
) -> Result<(), String> {
    let vart_fnv = hexszam(&vart[0])?;
    let vart_elso = (
        szam::<u32>(&vart[1])?,
        szam::<u32>(&vart[2])?,
        [
            szam::<u8>(&vart[3])?,
            szam::<u8>(&vart[4])?,
            szam::<u8>(&vart[5])?,
        ],
    );
    let kapott_elso = (0..eredmeny.height())
        .flat_map(|y| (0..eredmeny.width()).map(move |x| (x, y)))
        .find(|&(x, y)| eredmeny.get_pixel(x, y) != bemenet.get_pixel(x, y))
        .map_or((0, 0, eredmeny.get_pixel(0, 0).0), |(x, y)| {
            (x, y, eredmeny.get_pixel(x, y).0)
        });
    assert!(fnv1a64(eredmeny) == vart_fnv && kapott_elso == vart_elso,
            "{cimke}: várt fnv {vart_fnv:016x}, kapott {:016x}; várt első {vart_elso:?}, kapott {kapott_elso:?}",
            fnv1a64(eredmeny));
    Ok(())
}
// A PicasaPy default_rng(4157) mintája: az várt értékek fájljában lévő PCG64
// állapotból, a kimeneti szavak bájtjai sorban.
struct Minta4157 {
    allapot: u128,
    novekmeny: u128,
    bajtok: [u8; 8],
    hely: usize,
}
impl Minta4157 {
    fn uj(rekordok: &[Vec<String>]) -> Result<Self, String> {
        let rekord = rekordok
            .iter()
            .find(|r| r[0] == "allapot4157")
            .ok_or_else(|| "hiányzó allapot4157".to_owned())?;
        let olvas = |s: &str| u128::from_str_radix(s, 16).map_err(|_| format!("hibás szám: {s}"));
        Ok(Self {
            allapot: olvas(&rekord[1])?,
            novekmeny: olvas(&rekord[2])?,
            bajtok: [0; 8],
            hely: 8,
        })
    }
    fn bajt(&mut self) -> u8 {
        if self.hely >= 8 {
            self.allapot = self
                .allapot
                .wrapping_mul(0x2360_ed05_1fc6_5da4_4385_df64_9fcc_f645)
                .wrapping_add(self.novekmeny);
            let kevert = ((self.allapot >> 64) as u64) ^ (self.allapot as u64);
            self.bajtok = kevert
                .rotate_right((self.allapot >> 122) as u32)
                .to_le_bytes();
            self.hely = 0;
        }
        let bajt = self.bajtok[self.hely];
        self.hely += 1;
        bajt
    }
    fn kep(&mut self, szelesseg: u32, magassag: u32) -> RgbImage {
        let kep = RgbImage::from_fn(szelesseg, magassag, |_, _| {
            Rgb([self.bajt(), self.bajt(), self.bajt()])
        });
        // A PicasaPy mintája minden kép után a négy bájtos határig lép,
        // a határ előtti maradék bájt kimarad a sorozatból.
        for _ in 0..(4 - (szelesseg * magassag * 3) % 4) % 4 {
            self.bajt();
        }
        kep
    }
}
// test_glimmer_alpha_blend_4157: a base és top tömb fél alfával a PicasaPy
// bemenetén, páros és páratlan szélességgel. Ugyanez a keverés a pixelate
// és a hdr saját képletével is védett, a hdr a láncon át, páratlan
// szélességen és fél értékkel.
#[test]
fn glimmer_alfa_keveres_a_picasapy_bemeneten_egyezik() -> Result<(), String> {
    let rekordok = rekordok();
    assert_eq!(darab(&rekordok, "glimmer"), 2);
    let mut minta = Minta4157::uj(&rekordok)?;
    for rekord in rekordok.iter().filter(|r| r[0] == "glimmer") {
        let szelesseg = szam::<u32>(&rekord[1])?;
        let mut base = minta.kep(szelesseg, 49);
        let mut top = minta.kep(szelesseg, 49);
        base.get_pixel_mut(szelesseg - 1, 22)[0] = 0;
        top.get_pixel_mut(szelesseg - 1, 22)[0] = 147;
        let vart_pixel = [
            szam::<u8>(&rekord[3])?,
            szam::<u8>(&rekord[4])?,
            szam::<u8>(&rekord[5])?,
        ];
        for eredmeny in [
            super::super::_effekt_soften::alfa_keveres(&base, &top, 0.5),
            super::super::_effekt_pixelate::kever_normal_fade(&base, &top, 50.0),
        ] {
            assert_eq!(
                fnv1a64(&eredmeny),
                hexszam(&rekord[2])?,
                "szélesség: {szelesseg}"
            );
            assert_eq!(eredmeny.get_pixel(szelesseg - 1, 22).0, vart_pixel);
        }
        if szelesseg == 51 {
            let hdr = rekordok
                .iter()
                .find(|r| r[0] == "hdr51")
                .ok_or_else(|| "hiányzó hdr51".to_owned())?;
            ellenoriz(
                &base,
                &lanc_kep("HDR=1,20,3,50;", &base)?,
                &hdr[1..],
                "hdr51",
            )?;
        }
    }
    Ok(())
}
// test_glimmer_alpha_blend_4157 második esete a PicasaPy 120x180 bemenetén:
// a tört steps értéke csonkul.
#[test]
fn quantize_tort_steps_erteke_csonkul() -> Result<(), String> {
    let rekordok = rekordok();
    assert_eq!(darab(&rekordok, "quantize4157"), 2);
    let kep = Minta4157::uj(&rekordok)?.kep(180, 120);
    for rekord in rekordok.iter().filter(|r| r[0] == "quantize4157") {
        let lanc = format!("QuantizePalette=1,{},80,0;", rekord[1]);
        ellenoriz(&kep, &lanc_kep(&lanc, &kep)?, &rekord[2..], &lanc)?;
    }
    Ok(())
}
fn sha256_hex(adat: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut allapot: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut uzenet = adat.to_vec();
    let bit_hossz = (adat.len() as u64) * 8;
    uzenet.push(0x80);
    while uzenet.len() % 64 != 56 {
        uzenet.push(0);
    }
    uzenet.extend(bit_hossz.to_be_bytes());
    for blokk in uzenet.as_chunks::<64>().0 {
        let mut w = [0_u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                blokk[4 * i],
                blokk[4 * i + 1],
                blokk[4 * i + 2],
                blokk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (
            allapot[0], allapot[1], allapot[2], allapot[3], allapot[4], allapot[5], allapot[6],
            allapot[7],
        );
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (cel, ertek) in allapot.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *cel = cel.wrapping_add(ertek);
        }
    }
    allapot.iter().map(|ertek| format!("{ertek:08x}")).collect()
}
// test_radialblur_native_4906: mind a 28 eset közvetlenül a zoom_elmosas
// függvénnyel, nyers Impact értékkel, a JSON natív sha256 elvárás értékével. Az
// alfa csatorna ugyanazzal a maggal fut, szürke képként.
#[test]
fn fokuszzoom_4906_esetei_a_nativ_elvarassal_egyeznek() -> Result<(), String> {
    let rekordok = rekordok();
    assert_eq!(darab(&rekordok, "eset4906"), 28);
    let mut bemenetek: Vec<(u32, u32, Vec<u8>)> = Vec::new();
    for rekord in rekordok.iter().filter(|r| r[0] == "bemenet4906") {
        let (szelesseg, magassag) = (szam::<u32>(&rekord[1])?, szam::<u32>(&rekord[2])?);
        let bajtok: Result<Vec<u8>, String> = rekord[3]
            .as_bytes()
            .chunks(2)
            .map(|par| {
                u8::from_str_radix(std::str::from_utf8(par).unwrap_or(""), 16)
                    .map_err(|_| "hibás bemenet".to_owned())
            })
            .collect();
        match bemenetek
            .iter_mut()
            .find(|(w, h, _)| *w == szelesseg && *h == magassag)
        {
            Some((_, _, eddig)) => eddig.extend(bajtok?),
            None => bemenetek.push((szelesseg, magassag, bajtok?)),
        }
    }
    for rekord in rekordok.iter().filter(|r| r[0] == "eset4906") {
        let (szelesseg, magassag) = (szam::<u32>(&rekord[2])?, szam::<u32>(&rekord[3])?);
        let bgra = &bemenetek
            .iter()
            .find(|(w, h, _)| *w == szelesseg && *h == magassag)
            .ok_or_else(|| "hiányzó bemenet".to_owned())?
            .2;
        let kep = RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let alap = ((y * szelesseg + x) * 4) as usize;
            Rgb([bgra[alap + 2], bgra[alap + 1], bgra[alap]])
        });
        let alfa = RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let ertek = bgra[((y * szelesseg + x) * 4 + 3) as usize];
            Rgb([ertek, ertek, ertek])
        });
        let (x, y, impact) = (
            szam::<f64>(&rekord[4])? / f64::from(szelesseg),
            szam::<f64>(&rekord[5])? / f64::from(magassag),
            szam::<f64>(&rekord[6])?,
        );
        let nyers = rekord[6].clone();
        let hiba = |e: crate::Hiba| format!("eset {}: {e}", rekord[1]);
        let szines = super::zoom_elmosas(&kep, x, y, impact, Some(&nyers)).map_err(hiba)?;
        let alfa_eredmeny = super::zoom_elmosas(&alfa, x, y, impact, Some(&nyers)).map_err(hiba)?;
        let kimenet: Vec<u8> = szines
            .iter()
            .zip(&alfa_eredmeny)
            .flat_map(|(pixel, alfa_pixel)| [pixel[2], pixel[1], pixel[0], alfa_pixel[0]])
            .collect();
        assert_eq!(sha256_hex(&kimenet), rekord[7], "eset {}", rekord[1]);
    }
    Ok(())
}
