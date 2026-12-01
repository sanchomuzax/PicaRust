pub const NEV: &str = "enhance";
pub const LANC_NEV: &str = "enhance";

const HISZTOGRAM_SZINTEK: usize = 256;
const CSATORNAK: usize = 3;
const KOZOS_PONT_KEVERESE: f64 = 0.30;

pub fn alkalmaz(
    kep: &image::RgbImage,
    _parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let teljes_kepmeret = u64::from(kep.width()) * u64::from(kep.height());
    let kuszob = super::_effekt_autolight::hisztogram_kuszob(teljes_kepmeret);
    let oszlop_elso = u64::from(kep.width()) * 5 / 100;
    let oszlop_vege = u64::from(kep.width()) * 95 / 100;
    let sor_elso = u64::from(kep.height()) * 5 / 100;
    let sor_vege = u64::from(kep.height()) * 95 / 100;
    let oszlop_db = oszlop_vege.saturating_sub(oszlop_elso) as u32;
    let oszlopok = 0..oszlop_db;
    let sorok = sor_elso as u32..sor_vege as u32;
    let mut szurke_kep = image::RgbImage::new(kep.width(), kep.height());
    let pontok: [(u8, u8); CSATORNAK] = std::array::from_fn(|csatorna| {
        for (forras, cel) in kep.pixels().zip(szurke_kep.pixels_mut()) {
            let ertek = forras.0[csatorna];
            *cel = image::Rgb([ertek; CSATORNAK]);
        }
        super::_effekt_autolight::vagopontok_ablakbol(
            &szurke_kep,
            oszlopok.clone(),
            sorok.clone(),
            kuszob,
        )
    });
    let kozos_fekete = pontok.iter().map(|(fekete, _)| *fekete).min().unwrap_or(u8::MAX);
    let kozos_feher = pontok.iter().map(|(_, feher)| *feher).max().unwrap_or(u8::MIN);
    let mut lutok = [[0_u8; HISZTOGRAM_SZINTEK]; CSATORNAK];
    for (csatorna, (fekete, feher)) in pontok.into_iter().enumerate() {
        let fekete = kevert_pont(fekete, kozos_fekete);
        let feher = kevert_pont(feher, kozos_feher);
        lutok[csatorna] = if feher <= fekete {
            std::array::from_fn(|szint| szint as u8)
        } else {
            super::_effekt_autolight::szint_lut(fekete, feher)
        };
    }

    // A csatornánként eltérő LUT miatt az autolight közös LUT-segédje nem használható.
    let mut eredmeny = kep.clone();
    for pixel in eredmeny.pixels_mut() {
        for (csatorna, ertek) in pixel.0.iter_mut().enumerate() {
            *ertek = lutok[csatorna][usize::from(*ertek)];
        }
    }
    Ok(eredmeny)
}

fn kevert_pont(pont: u8, kozos: u8) -> u8 {
    (f64::from(pont)
        + KOZOS_PONT_KEVERESE * (f64::from(kozos) - f64::from(pont))) as u8
}

#[cfg(test)]
mod tesztek {
    use super::{LANC_NEV, NEV};
    use image::{Rgb, RgbImage};
    use std::error::Error;

    const BEMENET_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/alakzatok.png");
    const BEMENET_BORTON: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png");
    const BEMENET_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png");
    const ELVART_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/enhance/alap__alakzatok.png");
    const ELVART_BORTON: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/enhance/alap__borton.png");
    const ELVART_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/enhance/alap__szinatmenet.png");

    // PicasaPy 0740144f teljes parse_filters + apply_filters láncából mért táblák.
    // Az előállító a forrásfájl végi parancs, önálló esetsorral, a meglévő táblát nem olvassa.
    const PICASAPY_TABLA: &str = r#"
C|odd_5x3|5|3|HEX|00051139523972a060abed88e4ffaf2b166464648c9db1b3d6ffdbffffff5728b79075dec9c3ffffffffffffff
C|even_6x4|6|4|HEX|00030b273c264f744077ad5a9fe574c6ff8e1e104246485c6d817795b991bdf2abe5ffc53c1d796455938c8eadb4c6c8dbfee2fffffc5b29b08362caaa9ae4d2d3fefaffffffffff
C|one_wide_1x7|1|7|HEX|0309111010281d173f2a1e5637256d442c8451339b
C|flat_5x5|5|5|RLE|25:4d4d4d
C|threshold_300|20|15|RLE|1:000000;1:000203;1:ffffff;1:fefdfb;296:61778d
C|threshold_500|25|20|RLE|52:61778d;1:000000;1:000203;1:050709;388:61778d;1:ffffff;1:fefdfb;1:f9f8f5;54:61778d
C|threshold_20000|200|100|RLE|1000:5f7287;100:000306;1:010408;17778:5f7287;1:fdfcfa;100:fffdfb;1020:5f7287
C|mixed_7x5|7|5|HEX|0002081e2f1c3d5b305c88447ab45799e06bb8ff7f170c3236394654655973926d92be81b1ea95cfffa82f165b4d436f6c6f838b9c96a9c8aac8f4bee7ffd2462084654d988479aca2a6c0c1d2d3e0fee7fefffb5e2aae7c57c19b83d5bab0e9d9dcfdf7ffffffffff
C|channel_green_black|6|4|HEX|05000c110518728182859a49995d6d507591648e5877517c8b6a449f8267569b8b6a5e537d7676918f3ea45262ecf1f3f8fbfe839c71975f944e775c629080755347896c6b9c848f
C|channel_blue_black|6|4|HEX|050d0011190572738e858e5b994b7b50669c648169773d898b59569f74765690966a4c637d6784918351a43f71eceff4f8fbfe83917e974d9f4e686c62848c754059895b799c779a
C|channel_blue_white|6|4|HEX|00070f0b131b6e7076838c3897465f4c6287607e497439708855329d7159528d806647427a646a8e802ca23aefeceff2f7fbfe808e6394498a4a654d5e8174723b3686575d9a7384
B|grid_1024x768|1024|768|eeeb5ef62321aae9|0001417ad93e7656
P|hianyzo|enhance=1;|enhance|dab1088c30d2bde5|0000000002e07e17
P|ures_zaro|enhance=1,;|enhance|dab1088c30d2bde5|0000000002e07e17
P|ures_tobbszor|enhance=1,,;|enhance|dab1088c30d2bde5|0000000002e07e17
P|szamszeru_felesleges|enhance=1,0.5;|unchanged|ce0a06c69ab51b2f|0000000002e6a765
P|nem_szamszeru|enhance=1,not_a_number;|unchanged|ce0a06c69ab51b2f|0000000002e6a765
P|tartomanyon_kivuli|enhance=1,999999;|unchanged|ce0a06c69ab51b2f|0000000002e6a765
P|nem_veges|enhance=1,nan;|unchanged|ce0a06c69ab51b2f|0000000002e6a765
P|tulcsordulas|enhance=1,1e999;|unchanged|ce0a06c69ab51b2f|0000000002e6a765
"#;

    fn kep(adat: &[u8]) -> Result<RgbImage, image::ImageError> {
        Ok(image::load_from_memory(adat)?.to_rgb8())
    }

    fn hex(adat: &str) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut eredmeny = Vec::with_capacity(adat.len() / 2);
        let (parok, maradek) = adat.as_bytes().as_chunks::<2>();
        if !maradek.is_empty() {
            return Err("A mérőtábla hexadata páratlan hosszú".into());
        }
        for par in parok {
            let par = std::str::from_utf8(par)?;
            eredmeny.push(u8::from_str_radix(par, 16)?);
        }
        Ok(eredmeny)
    }

    fn rle(adat: &str) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut eredmeny = Vec::new();
        for sor in adat.split(';') {
            let (darab, szin) = sor
                .split_once(':')
                .ok_or("Hibás RLE sor a mérőtáblában")?;
            let darab = darab.parse::<usize>()?;
            let szin = hex(szin)?;
            if szin.len() != 3 {
                return Err("Az RLE színnek három bájtosnak kell lennie".into());
            }
            for _ in 0..darab {
                eredmeny.extend_from_slice(&szin);
            }
        }
        Ok(eredmeny)
    }

    fn mintakep(nev: &str) -> Result<RgbImage, Box<dyn Error>> {
        let (szelesseg, magassag) = match nev {
            "odd_5x3" => (5, 3),
            "even_6x4" => (6, 4),
            "one_wide_1x7" => (1, 7),
            "flat_5x5" => (5, 5),
            "threshold_300" => (20, 15),
            "threshold_500" => (25, 20),
            "threshold_20000" => (200, 100),
            "mixed_7x5" => (7, 5),
            "channel_green_black" | "channel_blue_black" | "channel_blue_white" => (6, 4),
            _ => return Err(format!("Ismeretlen mérőkép: {nev}").into()),
        };
        if nev == "threshold_300" {
            let mut kep = RgbImage::from_pixel(szelesseg, magassag, Rgb([100, 120, 140]));
            for (x, pixel) in [
                [5, 10, 15],
                [10, 15, 20],
                [250, 245, 240],
                [245, 240, 235],
            ]
            .into_iter()
            .enumerate()
            {
                kep.put_pixel(x as u32, 0, Rgb(pixel));
            }
            return Ok(kep);
        }
        if nev == "threshold_500" {
            let mut kep = RgbImage::from_pixel(szelesseg, magassag, Rgb([100, 120, 140]));
            for (x, pixel) in [
                [5, 10, 15],
                [10, 15, 20],
                [15, 20, 25],
                [250, 245, 240],
                [245, 240, 235],
                [240, 235, 230],
            ]
            .into_iter()
            .enumerate()
            {
                let (x, y) = if x < 3 {
                    (x as u32 + 2, 2)
                } else {
                    (x as u32 + 15, 17)
                };
                kep.put_pixel(x, y, Rgb(pixel));
            }
            return Ok(kep);
        }
        if nev == "threshold_20000" {
            let mut kep = RgbImage::from_pixel(szelesseg, magassag, Rgb([100, 120, 140]));
            for x in 0..100 {
                kep.put_pixel(x, 5, Rgb([10, 20, 30]));
                kep.put_pixel(80 + x, 94, Rgb([250, 245, 240]));
            }
            kep.put_pixel(100, 5, Rgb([11, 21, 31]));
            kep.put_pixel(79, 94, Rgb([249, 244, 239]));
            return Ok(kep);
        }
        if nev == "flat_5x5" {
            return Ok(RgbImage::from_pixel(szelesseg, magassag, Rgb([77, 77, 77])));
        }
        if nev.starts_with("channel_") {
            let (fekete, feher) = match nev {
                "channel_green_black" => (
                    [[20, 30], [5, 10], [40, 50]],
                    [[220, 230], [230, 240], [240, 250]],
                ),
                "channel_blue_black" => (
                    [[20, 30], [40, 50], [5, 10]],
                    [[220, 230], [230, 240], [240, 250]],
                ),
                "channel_blue_white" => (
                    [[20, 30], [40, 50], [60, 70]],
                    [[220, 230], [230, 240], [240, 250]],
                ),
                _ => return Err(format!("Ismeretlen csatornamérő: {nev}").into()),
            };
            let mut kep = RgbImage::new(szelesseg, magassag);
            for (index, pixel) in kep.pixels_mut().enumerate() {
                *pixel = Rgb([
                    80 + ((index * 17) % 80) as u8,
                    80 + ((index * 23) % 80) as u8,
                    80 + ((index * 31) % 80) as u8,
                ]);
            }
            for csatorna in 0..3 {
                kep.as_mut()[csatorna] = fekete[csatorna][0];
                kep.as_mut()[3 + csatorna] = fekete[csatorna][1];
                kep.as_mut()[15 * 3 + csatorna] = feher[csatorna][0];
                kep.as_mut()[16 * 3 + csatorna] = feher[csatorna][1];
            }
            if nev == "channel_blue_white" {
                kep.as_mut()[14 * 3 + 2] = 238;
            }
            return Ok(kep);
        }
        let mut kep = RgbImage::new(szelesseg, magassag);
        for y in 0..magassag {
            for x in 0..szelesseg {
                kep.put_pixel(
                    x,
                    y,
                    Rgb([
                        ((x * 17 + y * 13 + 3) % 256) as u8,
                        ((x * 31 + y * 7 + 9) % 256) as u8,
                        ((x * 11 + y * 23 + 17) % 256) as u8,
                    ]),
                );
            }
        }
        Ok(kep)
    }

    fn nagy_mintakep() -> RgbImage {
        let mut kep = RgbImage::new(1024, 768);
        for y in 0..768_u32 {
            for x in 0..1024_u32 {
                kep.put_pixel(
                    x,
                    y,
                    Rgb([
                        ((x * 17 + y * 13 + 19) % 250 + 3) as u8,
                        ((x * 31 + y * 7 + 37) % 250 + 3) as u8,
                        ((x * 11 + y * 23 + 59) % 250 + 3) as u8,
                    ]),
                );
            }
        }
        kep
    }

    fn mert_kimenet(nev: &str) -> Result<RgbImage, Box<dyn Error>> {
        let kezdet = format!("C|{nev}|");
        let sor = PICASAPY_TABLA
            .lines()
            .find(|sor| sor.starts_with(&kezdet))
            .ok_or_else(|| format!("Hiányzik a mérőtábla esete: {nev}"))?;
        let mezok: Vec<_> = sor.split('|').collect();
        let szelesseg = mezok[2].parse::<u32>()?;
        let magassag = mezok[3].parse::<u32>()?;
        let adatok = match mezok[4] {
            "HEX" => hex(mezok[5])?,
            "RLE" => rle(mezok[5])?,
            formatum => return Err(format!("Ismeretlen táblaformátum: {formatum}").into()),
        };
        RgbImage::from_raw(szelesseg, magassag, adatok)
            .ok_or_else(|| "Hibás méretű elvárt kép a mérőtáblában".into())
    }

    fn ellenorzoosszeg(kep: &RgbImage) -> (u64, u64) {
        let mut fnv = 0xcbf2_9ce4_8422_2325_u64;
        let mut sulyozott = 0_u64;
        for (index, ertek) in kep.as_raw().iter().copied().enumerate() {
            fnv = (fnv ^ u64::from(ertek)).wrapping_mul(0x0000_0100_0000_01b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(ertek));
        }
        (fnv, sulyozott)
    }

    fn eltero_pixelek(eredmeny: &RgbImage, elvart: &RgbImage) -> usize {
        assert_eq!(eredmeny.dimensions(), elvart.dimensions());
        eredmeny
            .pixels()
            .zip(elvart.pixels())
            .filter(|(kapott, vart)| kapott.0 != vart.0)
            .count()
    }

    #[test]
    fn enhance_a_harom_rogzitett_elvarast_minden_pixelben_teljesiti(
    ) -> Result<(), Box<dyn Error>> {
        assert_eq!(NEV, "enhance");
        assert_eq!(LANC_NEV, "enhance");
        for (nev, bemenet, elvart) in [
            ("alakzatok", BEMENET_ALAKZATOK, ELVART_ALAKZATOK),
            ("borton", BEMENET_BORTON, ELVART_BORTON),
            ("szinatmenet", BEMENET_SZINATMENET, ELVART_SZINATMENET),
        ] {
            let bemenet = kep(bemenet)?;
            let elvart = kep(elvart)?;
            let kapott = crate::alkalmaz("enhance=1;", &bemenet)?;
            assert_eq!(eltero_pixelek(&kapott, &elvart), 0, "{nev}");
        }
        Ok(())
    }

    #[test]
    fn enhance_picasapy_lanc_minden_merokepet_bajtra_egyeztet(
    ) -> Result<(), Box<dyn Error>> {
        for sor in PICASAPY_TABLA.lines().filter(|sor| sor.starts_with("C|")) {
            let mezok: Vec<_> = sor.split('|').collect();
            let nev = mezok[1];
            let szelesseg = mezok[2].parse::<u32>()?;
            let magassag = mezok[3].parse::<u32>()?;
            let bemenet = mintakep(nev)?;
            assert_eq!(bemenet.dimensions(), (szelesseg, magassag), "{nev}");
            let elvart_adat = match mezok[4] {
                "HEX" => hex(mezok[5])?,
                "RLE" => rle(mezok[5])?,
                formátum => {
                    return Err(format!("Ismeretlen táblaformátum: {formátum}").into());
                }
            };
            let elvart = RgbImage::from_raw(szelesseg, magassag, elvart_adat)
                .ok_or("Hibás méretű elvárt kép a mérőtáblában")?;
            let kapott = crate::alkalmaz("enhance=1;", &bemenet)?;
            assert_eq!(
                kapott.as_raw(),
                elvart.as_raw(),
                "{nev}: {} eltérő pixel",
                eltero_pixelek(&kapott, &elvart)
            );
        }
        Ok(())
    }

    #[test]
    fn enhance_a_zold_es_kek_feketevalamint_a_kek_feherpontot_is_meres_vedi(
    ) -> Result<(), Box<dyn Error>> {
        for nev in [
            "channel_green_black",
            "channel_blue_black",
            "channel_blue_white",
        ] {
            let elvart = mert_kimenet(nev)?;
            let kapott = crate::alkalmaz("enhance=1;", &mintakep(nev)?)?;
            assert_eq!(
                eltero_pixelek(&kapott, &elvart),
                0,
                "{nev}: {} eltérő pixel",
                eltero_pixelek(&kapott, &elvart)
            );
        }
        Ok(())
    }

    #[test]
    fn enhance_a_300_es_500_pixeles_paros_felkuszoboket_meres_vedi(
    ) -> Result<(), Box<dyn Error>> {
        for (nev, bemenet) in [
            ("threshold_300", mintakep("threshold_300")?),
            ("threshold_500", mintakep("threshold_500")?),
        ] {
            let elvart = mert_kimenet(nev)?;
            let kapott = crate::alkalmaz("enhance=1;", &bemenet)?;
            assert_eq!(
                eltero_pixelek(&kapott, &elvart),
                0,
                "{nev}: {} eltérő pixel",
                eltero_pixelek(&kapott, &elvart)
            );
        }
        Ok(())
    }

    #[test]
    fn enhance_a_nagy_meretu_merokep_ellenorzoosszege_egyezik(
    ) -> Result<(), Box<dyn Error>> {
        let sor = PICASAPY_TABLA
            .lines()
            .find(|sor| sor.starts_with("B|grid_1024x768|"))
            .ok_or("Hiányzik a nagy mérőkép")?;
        let mezok: Vec<_> = sor.split('|').collect();
        let kapott = crate::alkalmaz("enhance=1;", &nagy_mintakep())?;
        let (fnv, sulyozott) = ellenorzoosszeg(&kapott);
        assert_eq!(fnv, u64::from_str_radix(mezok[4], 16)?);
        assert_eq!(sulyozott, u64::from_str_radix(mezok[5], 16)?);
        Ok(())
    }

    #[test]
    fn enhance_a_hianyzo_es_ures_mezo_alapertelmezett_lancot_ad(
    ) -> Result<(), Box<dyn Error>> {
        let bemenet = mintakep("threshold_300")?;
        let alap = crate::alkalmaz("enhance=1;", &bemenet)?;
        assert_ne!(alap.as_raw(), bemenet.as_raw());
        for lanc in ["enhance=1,;", "enhance=1,,;"] {
            assert_eq!(crate::alkalmaz(lanc, &bemenet)?, alap, "{lanc}");
        }
        Ok(())
    }

    #[test]
    fn enhance_a_tobblet_szamszeru_nem_szamszeru_tartomanyon_kivuli_es_nem_veges_mezot_kihagyja(
    ) -> Result<(), Box<dyn Error>> {
        let bemenet = mintakep("threshold_300")?;
        let alap = crate::alkalmaz("enhance=1;", &bemenet)?;
        assert_ne!(alap.as_raw(), bemenet.as_raw());
        for sor in PICASAPY_TABLA.lines().filter(|sor| sor.starts_with("P|")) {
            let mezok: Vec<_> = sor.split('|').collect();
            let kapott = crate::alkalmaz(mezok[2], &bemenet)?;
            let vart = match mezok[3] {
                "enhance" => crate::alkalmaz("enhance=1;", &bemenet)?,
                "unchanged" => bemenet.clone(),
                kimenettipus => {
                    return Err(format!("Ismeretlen mért kimenet: {kimenettipus}").into());
                }
            };
            assert_eq!(kapott.as_raw(), vart.as_raw(), "{}: {}", mezok[1], mezok[2]);
            let (fnv, sulyozott) = ellenorzoosszeg(&kapott);
            assert_eq!(fnv, u64::from_str_radix(mezok[4], 16)?, "{}", mezok[1]);
            assert_eq!(sulyozott, u64::from_str_radix(mezok[5], 16)?, "{}", mezok[1]);
        }
        Ok(())
    }

    // Előállító parancs a PicaRust gyökeréből. A `PICAPY_REPO` a PicasaPy helyi
    // klónjára mutat; minden eset a parancsban szerepel, a táblát nem olvassa.
    // ```sh
    // mkdir -p .tmp/enhance-170/picasapy-src
    // git -C "$PICAPY_REPO" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 | tar -x -C .tmp/enhance-170/picasapy-src
    // PYTHONPATH=.tmp/enhance-170/picasapy-src/src python3 - <<'PY'
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // def pattern(w,h):
    //     y,x=np.indices((h,w),dtype=np.uint32)
    //     return np.stack(((x*17+y*13+3)%256,(x*31+y*7+9)%256,(x*11+y*23+17)%256),axis=2).astype(np.uint8)
    // def threshold():
    //     a=np.full((15,20,3),(100,120,140),dtype=np.uint8)
    //     a[0,:4]=[[5,10,15],[10,15,20],[250,245,240],[245,240,235]]
    //     return a
    // def threshold_500():
    //     a=np.full((20,25,3),(100,120,140),dtype=np.uint8)
    //     a[2,2:5]=[[5,10,15],[10,15,20],[15,20,25]]
    //     a[17,18:21]=[[250,245,240],[245,240,235],[240,235,230]]
    //     return a
    // def channel_case(name):
    //     a=np.empty((4,6,3),dtype=np.uint8)
    //     flat=a.reshape(-1,3)
    //     for i in range(24): flat[i]=[80+(i*17)%80,80+(i*23)%80,80+(i*31)%80]
    //     tails={
    //       'channel_green_black': ([[20,30],[5,10],[40,50]],[[220,230],[230,240],[240,250]]),
    //       'channel_blue_black': ([[20,30],[40,50],[5,10]],[[220,230],[230,240],[240,250]]),
    //       'channel_blue_white': ([[20,30],[40,50],[60,70]],[[220,230],[230,240],[240,250]]),
    //     }
    //     blacks, whites=tails[name]
    //     for c in range(3): flat[0,c],flat[1,c]=blacks[c]; flat[15,c],flat[16,c]=whites[c]
    //     if name=='channel_blue_white': flat[14,2]=238
    //     return a
    // def threshold_large():
    //     a=np.full((100,200,3),(100,120,140),dtype=np.uint8)
    //     a[5,0:100]=[10,20,30]; a[5,100]=[11,21,31]
    //     a[94,80:180]=[250,245,240]; a[94,79]=[249,244,239]
    //     return a
    // def grid(w,h):
    //     y,x=np.indices((h,w),dtype=np.uint32)
    //     return np.stack(((x*17+y*13+19)%250+3,(x*31+y*7+37)%250+3,(x*11+y*23+59)%250+3),axis=2).astype(np.uint8)
    // def run(a,c): return apply_filters(a.copy(),tuple(parse_filters(c))).image
    // def digest(a):
    //     f=0xcbf29ce484222325; s=0
    //     for i,v in enumerate(a.reshape(-1)):
    //         f=((f^int(v))*0x100000001b3)&0xffffffffffffffff
    //         s=(s+(i+1)*int(v))&0xffffffffffffffff
    //     return f'{f:016x}',f'{s:016x}'
    // def rle(a):
    //     p=a.reshape(-1,3).tolist(); o=[]; i=0
    //     while i<len(p):
    //         j=i+1
    //         while j<len(p) and p[j]==p[i]: j+=1
    //         o.append(f'{j-i}:{bytes(p[i]).hex()}'); i=j
    //     return ';'.join(o)
    // esetek=[('odd_5x3',pattern(5,3),'HEX'),('even_6x4',pattern(6,4),'HEX'),('one_wide_1x7',pattern(1,7),'HEX'),('flat_5x5',np.full((5,5,3),(77,77,77),dtype=np.uint8),'RLE'),('threshold_300',threshold(),'RLE'),('threshold_500',threshold_500(),'RLE'),('threshold_20000',threshold_large(),'RLE'),('mixed_7x5',pattern(7,5),'HEX'),('channel_green_black',channel_case('channel_green_black'),'HEX'),('channel_blue_black',channel_case('channel_blue_black'),'HEX'),('channel_blue_white',channel_case('channel_blue_white'),'HEX')]
    // print()
    // for n,a,m in esetek:
    //     b=run(a,'enhance=1;'); p=b.tobytes().hex() if m=='HEX' else rle(b)
    //     print(f'C|{n}|{a.shape[1]}|{a.shape[0]}|{m}|{p}')
    // print('B|grid_1024x768|1024|768|'+'|'.join(digest(run(grid(1024,768),'enhance=1;'))))
    // a=threshold()
    // for n,c in [('hianyzo','enhance=1;'),('ures_zaro','enhance=1,;'),('ures_tobbszor','enhance=1,,;'),('szamszeru_felesleges','enhance=1,0.5;'),('nem_szamszeru','enhance=1,not_a_number;'),('tartomanyon_kivuli','enhance=1,999999;'),('nem_veges','enhance=1,nan;'),('tulcsordulas','enhance=1,1e999;')]:
    //     b=run(a,c); alap=run(a,'enhance=1;'); mod='enhance' if np.array_equal(b,alap) else 'unchanged'
    //     print(f'P|{n}|{c}|{mod}|'+'|'.join(digest(b)))
    // PY
    // ```
}
