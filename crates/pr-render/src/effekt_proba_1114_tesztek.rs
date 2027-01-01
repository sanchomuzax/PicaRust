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
            "hdr51" | "eltolas6" | "zaj3736" | "mag3884" | "hatvanas3451" | "fekete3451" => 6,
            "eltolas5" => 5,
            "savhiba3884" => 8,
            "zajcsatorna3736" => 18,
            "kek3451" => 4,
            "feketeszint3451" => 3,
            "atmeret4188" => 5,
            "tilt7415" => 4,
            "szin357" => 2,
            "zaj700" => 1,
            "keret3166" => 4,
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

fn mintakep(szelesseg: u32, magassag: u32) -> RgbImage {
    RgbImage::from_fn(szelesseg, magassag, |x, y| {
        Rgb([
            ((x * 41 + y * 23 + 19) % 256) as u8,
            ((x * 13 + y * 67 + 83) % 256) as u8,
            ((x * 97 + y * 31 + 7) % 256) as u8,
        ])
    })
}
// test_focalzoom_kernel_3884: az eltolások csökkenő sorrendje, a sáv hiba
// keverése és a mag kimenete a PicasaPy futtatásának várt értékeivel.
#[test]
fn fokuszzoom_mag_eltolas_es_savhiba_egyezik() -> Result<(), String> {
    let rekordok = rekordok();
    // A tört Impact csonkolva számít: 50,6 az 50-es, 1,9 az 1-es értékkel
    // adja ugyanazt az eltolást, csonkolás nélkül eltérne.
    for (cimke, mintak, szelesseg, impact) in [
        ("eltolas5", 5, 1000, 50.0),
        ("eltolas6", 6, 40, 20.0),
        ("eltolas5", 5, 1000, 50.6),
        ("eltolas6", 6, 800, 1.9),
    ] {
        let rekord = rekordok
            .iter()
            .find(|r| r[0] == cimke)
            .ok_or_else(|| format!("hiányzó {cimke}"))?;
        for k in 1..=mintak {
            let vart = szam::<f64>(&rekord[mintak - k + 1])?;
            assert_eq!(
                super::eltolasi_ertek(szelesseg, impact, k, mintak),
                vart,
                "{cimke} k={k}"
            );
        }
    }
    let rekord = rekordok
        .iter()
        .find(|r| r[0] == "savhiba3884")
        .ok_or_else(|| "hiányzó savhiba3884".to_owned())?;
    // A sáv hiba próbája a kód belső függvényét hívja: a harmadik képpont az
    // első, a negyedik a második régi képpontot használja alap értéknek.
    let akk = [10_u8, 200, 30, 40, 250, 60, 70, 80];
    let minta = [100_u8, 0, 255, 5, 9, 128, 77, 3];
    for csoport in 0..2 {
        let regi = std::array::from_fn(|sav| [akk[csoport * 4 + sav], 0, 0]);
        let minta_csoport = std::array::from_fn(|sav| [minta[csoport * 4 + sav], 0, 0]);
        let kapott = super::sav_keveres(regi, minta_csoport);
        for sav in 0..4 {
            assert_eq!(
                kapott[sav][0],
                szam::<u8>(&rekord[csoport * 4 + sav + 1])?,
                "csoport {csoport} sáv {sav}"
            );
        }
    }
    assert_eq!(darab(&rekordok, "mag3884"), 3);
    for rekord in rekordok.iter().filter(|r| r[0] == "mag3884") {
        let (szelesseg, magassag) = (szam::<u32>(&rekord[1])?, szam::<u32>(&rekord[2])?);
        let kep = mintakep(szelesseg, magassag);
        let (x, y, impact) = (
            szam::<f64>(&rekord[3])?,
            szam::<f64>(&rekord[4])?,
            szam::<f64>(&rekord[5])?,
        );
        let nyers = rekord[5].clone();
        let pixelek = super::zoom_elmosas(&kep, x, y, impact, Some(&nyers))
            .map_err(|hiba| format!("mag3884: {hiba}"))?;
        let eredmeny = RgbImage::from_fn(szelesseg, magassag, |px, py| {
            Rgb(pixelek[(py * szelesseg + px) as usize])
        });
        assert_eq!(fnv1a64(&eredmeny), hexszam(&rekord[6])?, "{rekord:?}");
    }
    Ok(())
}
// test_noise_mt19937_3736: az első húzások és a csavar határán
// sorozat a PicasaPy generátor várt értékeivel.
#[test]
fn zaj_mt19937_huzasai_egyeznek() -> Result<(), String> {
    let rekordok = rekordok();
    let rekord = rekordok
        .iter()
        .find(|r| r[0] == "zaj3736")
        .ok_or_else(|| "hiányzó zaj3736".to_owned())?;
    let huzasok = super::super::_effekt_sixties::mt19937(30, 6);
    for (index, huzas) in huzasok.iter().enumerate() {
        assert_eq!(*huzas, szam::<u32>(&rekord[index + 1])?, "húzás {index}");
    }
    // A zaj réteg csatornák sorrendje: R a húzás 2., G az 1., B a 0. bájtja, a
    // várt érték a PicasaPy zaj réteg értékéből, teljes tartományon.
    let rekord = rekordok
        .iter()
        .find(|r| r[0] == "zajcsatorna3736")
        .ok_or_else(|| "hiányzó zajcsatorna3736".to_owned())?;
    for (index, huzas) in huzasok.iter().enumerate() {
        let kapott = super::super::_effekt_grain2::zaj_bajtok(*huzas);
        for csatorna in 0..3 {
            assert_eq!(
                kapott[csatorna],
                szam::<i32>(&rekord[index * 3 + csatorna + 1])?,
                "húzás {index} csatorna {csatorna}"
            );
        }
    }
    let rekord = rekordok
        .iter()
        .find(|r| r[0] == "zaj700")
        .ok_or_else(|| "hiányzó zaj700".to_owned())?;
    let hash = super::super::_effekt_sixties::mt19937(7, 700)
        .iter()
        .flat_map(|huzas| huzas.to_le_bytes())
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, bajt| {
            (hash ^ u64::from(bajt)).wrapping_mul(0x100_0000_01b3)
        });
    assert_eq!(hash, hexszam(&rekord[1])?);
    Ok(())
}
// A hatvanas évek görbéi és a keretek geometriája: a lánc kimenete
// és a keretek kimeneti mérete a PicasaPy futtatásának várt értékeivel.
#[test]
fn hatvanas_evek_es_keretek_lanca_egyezik() -> Result<(), String> {
    let rekordok = rekordok();
    let kep = mintakep(13, 9);
    let rekord = rekordok
        .iter()
        .find(|r| r[0] == "hatvanas3451")
        .ok_or_else(|| "hiányzó hatvanas3451".to_owned())?;
    ellenoriz(
        &kep,
        &lanc_kep("Sixties=1,20,00ffffff,0;", &kep)?,
        &rekord[1..],
        "hatvanas3451",
    )?;
    let fekete = RgbImage::from_pixel(4, 4, Rgb([0, 0, 0]));
    let rekord = rekordok
        .iter()
        .find(|r| r[0] == "fekete3451")
        .ok_or_else(|| "hiányzó fekete3451".to_owned())?;
    ellenoriz(
        &fekete,
        &lanc_kep("Sixties=1,20,00ffffff,0;", &fekete)?,
        &rekord[1..],
        "fekete3451",
    )?;
    // A görbék külön is: a fekete szintje 59, 22, 9, a kék 240, 245, 250
    // és 255 bemenetre 225, 235, 245, 255, a mester érték kivágása nélkül.
    let rekord = rekordok
        .iter()
        .find(|r| r[0] == "feketeszint3451")
        .ok_or_else(|| "hiányzó feketeszint3451".to_owned())?;
    let gorbe = super::super::_effekt_sixties::apply_curves(&fekete);
    for csatorna in 0..3 {
        assert_eq!(
            gorbe.get_pixel(0, 0)[csatorna],
            szam::<u8>(&rekord[csatorna + 1])?,
            "fekete csatorna {csatorna}"
        );
    }
    let rekord = rekordok
        .iter()
        .find(|r| r[0] == "kek3451")
        .ok_or_else(|| "hiányzó kek3451".to_owned())?;
    let kek_bemenet = RgbImage::from_fn(4, 1, |x, _| Rgb([0, 0, 240 + (x * 5) as u8]));
    let kek = super::super::_effekt_sixties::apply_curves(&kek_bemenet);
    for x in 0..4_u32 {
        assert_eq!(
            kek.get_pixel(x, 0)[2],
            szam::<u8>(&rekord[x as usize + 1])?,
            "kék bemenet {}",
            240 + x * 5
        );
    }
    assert_eq!(darab(&rekordok, "keret3166"), 6);
    let lancok = [
        "Border=1,20,5,0,000000,ffffff,0",
        "MuseumMatte=1,25,40,1a0e03,f0eae4",
        "DropShadow=1,4,90,10,000000,ffffff,30",
        "Polaroid=1,5,e2e2e2",
        "Cinemascope=1",
        "RoundedEdges=1",
    ];
    let kep = mintakep(80, 60);
    for rekord in rekordok.iter().filter(|r| r[0] == "keret3166") {
        let lanc = lancok[szam::<usize>(&rekord[1])?];
        let eredmeny = lanc_kep(lanc, &kep)?;
        assert_eq!(
            eredmeny.dimensions(),
            (szam::<u32>(&rekord[2])?, szam::<u32>(&rekord[3])?),
            "{lanc}"
        );
        assert_eq!(fnv1a64(&eredmeny), hexszam(&rekord[4])?, "{lanc}");
    }
    Ok(())
}

// test_glimmer_resize_4188: a legközelebbi szomszédos átméretezés négy
// mérete a PicasaPy várt értékével. A simított út esete kimarad, mert
// a kódnak nincs külön hívható simított átméretezése ezen a felületen.
#[test]
fn atmeretezes_legkozelebbi_szomszeddal_egyezik() -> Result<(), String> {
    let rekordok = rekordok();
    assert_eq!(darab(&rekordok, "atmeret4188"), 4);
    for rekord in rekordok.iter().filter(|r| r[0] == "atmeret4188") {
        let (sw, sh, w, h) = (
            szam::<u32>(&rekord[1])?,
            szam::<u32>(&rekord[2])?,
            szam::<u32>(&rekord[3])?,
            szam::<u32>(&rekord[4])?,
        );
        let kep = RgbImage::from_fn(sw, sh, |x, y| {
            let alap = ((y * sw + x) * 3) as u8;
            Rgb([alap, alap + 1, alap + 2])
        });
        let kapott =
            super::super::_effekt_pixelate::atmeretez_legkozelebbi_szomszeddal(&kep, (w, h));
        assert_eq!(kapott.dimensions(), (w, h), "{rekord:?}");
        assert_eq!(fnv1a64(&kapott), hexszam(&rekord[5])?, "{rekord:?}");
    }
    Ok(())
}
// test_chain_optional_color_357: a tint, ansel és dir_tint szín nélkül is
// lefut fehér alapértékkel, a színes alak változatlan, a tint preserve
// nélkül továbbra is hibás.
#[test]
fn opcionalis_szinparameter_lanca_egyezik() -> Result<(), String> {
    let rekordok = rekordok();
    let kep = mintakep(64, 48);
    let lancok = [
        "tint=1,0.500000;",
        "ansel=1;",
        "dir_tint=1,0.500000,0.500000,0.500000,0.500000;",
        "tint=1,0.300000,ff8040;",
    ];
    assert_eq!(darab(&rekordok, "szin357"), 4);
    for rekord in rekordok.iter().filter(|r| r[0] == "szin357") {
        let lanc = lancok[szam::<usize>(&rekord[1])?];
        let kapott =
            crate::alkalmaz_szigoruan(lanc, &kep).map_err(|hiba| format!("{lanc}: {hiba}"))?;
        assert_eq!(kapott.dimensions(), kep.dimensions(), "{lanc}");
        assert_eq!(fnv1a64(&kapott), hexszam(&rekord[2])?, "{lanc}");
        if lanc == "ansel=1;" {
            assert!(kapott
                .pixels()
                .all(|pixel| pixel[0] == pixel[1] && pixel[1] == pixel[2]));
        }
        if lanc.starts_with("tint=1,0.300000") {
            assert_ne!(kapott, kep);
        }
    }
    assert!(crate::alkalmaz_szigoruan("tint=1;", &kep).is_err());
    Ok(())
}
// test_chain_tilt_crop_7415: tilt utáni crop64 a kivágott ablakra futtatja
// újra az effektet, mindkét crop64 értékkel, a fordított sorrend is egyezik.
#[test]
fn tilt_es_crop64_sorrendje_egyezik() -> Result<(), String> {
    let rekordok = rekordok();
    let kep = RgbImage::from_fn(1024, 256, |x, y| {
        Rgb([
            (x % 256) as u8,
            (y % 256) as u8,
            ((x * 13 + y * 7) % 256) as u8,
        ])
    });
    // A vágást a crop kulcs adja, a lánc crop64 eleme előzmény, ezért a
    // vágásos futás fut, nem a szigorú effektlánc.
    let lancok = [
        (
            "tilt=1,0.391249,0.000000;crop64=1,418029009e3fcfff;",
            "rect64(418029009e3fcfff)",
        ),
        (
            "tilt=1,0.391249,0.000000;crop64=1,6a402600c47fecff;",
            "rect64(6a402600c47fecff)",
        ),
        (
            "crop64=1,418029009e3fcfff;tilt=1,0.391249,0.000000;",
            "rect64(418029009e3fcfff)",
        ),
    ];
    assert_eq!(darab(&rekordok, "tilt7415"), 3);
    for rekord in rekordok.iter().filter(|r| r[0] == "tilt7415") {
        let (lanc, vagas) = lancok[szam::<usize>(&rekord[1])?];
        let kapott = crate::vagas::alkalmaz_vagassal(
            &crate::vagas::tenyleges_lepesek(lanc, Some(vagas)),
            &kep,
            1.0,
        );
        assert_eq!(
            kapott.dimensions(),
            (szam::<u32>(&rekord[2])?, szam::<u32>(&rekord[3])?),
            "{lanc}"
        );
        assert_eq!(fnv1a64(&kapott), hexszam(&rekord[4])?, "{lanc}");
    }
    Ok(())
}
