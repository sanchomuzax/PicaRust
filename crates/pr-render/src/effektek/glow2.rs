/// A PicasaPy glow2 effektje. A glow feldolgozóját használja újra.
pub const NEV: &str = "glow2";
pub const LANC_NEV: &str = "glow2";

// A PicasaPy 0740144f550d87ebb29e5e62cfdb70683f141ad2 teljes láncával mérve.
// Előállítás:
// mkdir -p .tmp/picasapy-0740144f
// git -C "$PICAPY_REPO" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -x -C .tmp/picasapy-0740144f
// PYTHONPATH=.tmp/picasapy-0740144f/src PYTHONDONTWRITEBYTECODE=1 python3 - <<'PY' > .tmp/glow2-table.txt
// import logging
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// logging.disable(logging.CRITICAL)
// 
// def source(width, height):
//     y, x = np.indices((height, width), dtype=np.uint32)
//     return np.stack(((67*x+29*y+11)%256, (17*x+83*y+37)%256, (113*x+41*y+73)%256), axis=-1).astype(np.uint8)
// 
// def grid(width, height, x_slots, y_slots):
//     return {(x*(width-1)//(x_slots-1), y*(height-1)//(y_slots-1)) for x in range(x_slots) for y in range(y_slots)}
// 
// def row(name, width, height, chain, points=None, special=None):
//     image = source(width, height)
//     if special == 'weight_tie':
//         image[:] = 255
//         image[0, 2] = 0
//     output = apply_filters(image.copy(), parse_filters(chain)).image.copy()
//     if points is None:
//         points = {(x,y) for y in range(height) for x in range(width)}
//     points = sorted(points, key=lambda point:(point[1], point[0]))
//     pixels = ';'.join(f'{x},{y},{"".join(f"{int(c):02x}" for c in image[y,x])},{"".join(f"{int(c):02x}" for c in output[y,x])}' for x,y in points)
//     print(f'{name}|{width}|{height}|{chain}|{pixels}')
// 
// row('default_5x3',5,3,'glow2=1;')
// row('odd_multi_9x5',9,5,'glow2=1,0.325,3.0;')
// row('even_half_radius_8x5',8,5,'glow2=1,0.75,12.5;', {(0,0),(7,0),(4,2),(0,4),(7,4)})
// row('one_by_n_1x7',1,7,'glow2=1,1,3;')
// row('empty_intensity_5x3',5,3,'glow2=1,,2.5;', {(0,0),(2,1),(4,2)})
// row('nonnumeric_intensity_5x3',5,3,'glow2=1,nem-szam,2.5;', {(0,0),(2,1),(4,2)})
// row('intensity_nan_5x3',5,3,'glow2=1,nan,2.5;', {(0,0),(2,1),(4,2)})
// row('intensity_inf_5x3',5,3,'glow2=1,inf,2.5;', {(0,0),(2,1),(4,2)})
// row('radius_nan_5x3',5,3,'glow2=1,0.5,nan;', {(0,0),(2,1),(4,2)})
// row('radius_inf_5x3',5,3,'glow2=1,0.5,inf;', {(0,0),(2,1),(4,2)})
// row('half_radius_1100x300',1100,300,'glow2=1,0.75,12.5;', grid(1100,300,4,3)|{(1,0),(260,0),(18,73),(0,98),(875,299),(1098,299)})
// row('radius_cap_1100x300',1100,300,'glow2=1,0.5,260;', grid(1100,300,4,3)|{(8,0),(788,146),(876,299)})
// row('scale_1100x300',1100,300,'glow2=1,0.5,2.469705;', grid(1100,300,4,3)|{(146,3),(784,152),(882,299)})
// row('weight_f64_97x61',97,61,'glow2=1,0.999999985,2.469705;', {(0,0),(48,30),(96,60)})
// row('weight_tie_5x1',5,1,'glow2=1,0.005859375,3;', special='weight_tie')
// PY
//
// A táblázat színparaméter-ágat nem tartalmaz: a glow2 csak intenzitást és sugarat olvas.

#[cfg(test)]
const PICASAPY_ELVARASOK: &str = r#"
default_5x3|5|3|glow2=1;|0,0,0b2549,173558;1,0,4e36ba,5a46c0;2,0,91472b,9b573e;3,0,d4589c,d867a5;4,0,17690d,2c7722;0,1,287872,33857f;1,1,6b89e3,7595e6;2,1,ae9a54,b5a565;3,1,f1abc5,f2b4cb;4,1,34bc36,47c349;0,2,45cb9b,4fd1a5;1,2,88dc0c,91e026;2,2,cbed7d,d0ef8b;3,2,0efeee,26fef0;4,2,510f5f,612e6f
odd_multi_9x5|9|5|glow2=1,0.325,3.0;|0,0,0b2549,163058;1,0,4e36ba,5942c0;2,0,91472b,99533e;3,0,d4589c,d764a5;4,0,17690d,2a7524;5,0,5a7a7e,68858b;6,0,9d8bef,a696f0;7,0,e09c60,e3a672;8,0,23add1,37b5d6;0,1,287872,33817f;1,1,6b89e3,7491e5;2,1,ae9a54,b4a264;3,1,f1abc5,f2b2cb;4,1,34bc36,45c24a;5,1,77cda7,83d2b0;6,1,bade18,c1e132;7,1,fdef89,fdf096;8,1,4000fa,521cfa;0,2,45cb9b,4fcea5;1,2,88dc0c,90de25;2,2,cbed7d,cfee8a;3,2,0efeee,22feef;4,2,510f5f,60266f;5,2,9420d0,9e36d5;6,2,d73141,db4656;7,2,1a42b2,3057ba;8,2,5d5323,6c663c;0,3,621ec4,6b2ecb;1,3,a52f35,ab3f4b;2,3,e840a6,e950af;3,3,2b5117,3d6130;4,3,6e6288,7a7194;5,3,b173f9,b881f9;6,3,f4846a,f5917a;7,3,3795db,4aa1df;8,3,7aa64c,86b060;0,4,7f71ed,877bef;1,4,c2825e,c68c71;2,4,0593cf,199cd4;3,4,48a440,57ad55;4,4,8bb5b1,95bcb9;5,4,cec622,d2cc3a;6,4,11d793,28db9f;7,4,54e804,64ea1f;8,4,97f975,a0f984
even_half_radius_8x5|8|5|glow2=1,0.75,12.5;|0,0,0b2549,233a67;7,0,e09c60,e4a87d;4,2,510f5f,662b7d;0,4,7f71ed,8c80f0;7,4,54e804,6ceb35
one_by_n_1x7|1|7|glow2=1,1,3;|0,0,0b2549,1d426d;0,1,287872,3d9094;0,2,45cb9b,5dd6b7;0,3,621ec4,7d4cd7;0,4,7f71ed,9a91f3;0,5,9cc416,b5d256;0,6,b9173f,cd4971
empty_intensity_5x3|5|3|glow2=1,,2.5;|0,0,0b2549,0b2549;2,1,ae9a54,ae9a54;4,2,510f5f,510f5f
nonnumeric_intensity_5x3|5|3|glow2=1,nem-szam,2.5;|0,0,0b2549,0b2549;2,1,ae9a54,ae9a54;4,2,510f5f,510f5f
intensity_nan_5x3|5|3|glow2=1,nan,2.5;|0,0,0b2549,0b2549;2,1,ae9a54,ae9a54;4,2,510f5f,510f5f
intensity_inf_5x3|5|3|glow2=1,inf,2.5;|0,0,0b2549,284b6e;2,1,ae9a54,c0b57d;4,2,510f5f,765886
radius_nan_5x3|5|3|glow2=1,0.5,nan;|0,0,0b2549,0b2851;2,1,ae9a54,c1ad5e;4,2,510f5f,5a106a
radius_inf_5x3|5|3|glow2=1,0.5,inf;|0,0,0b2549,0b2851;2,1,ae9a54,ae9b5b;4,2,510f5f,521266
half_radius_1100x300|1100|300|glow2=1,0.75,12.5;|0,0,0b2549,35496c;1,0,4e36ba,6e58c8;260,0,17690d,518d49;366,0,d573d7,df96e1;732,0,9fc165,b7d08c;1099,0,ac2064,c05d8b;18,73,0602ec,4340f1;0,98,25ebfb,59f0fc;0,149,ec7426,f1965c;366,149,b6c2b4,c8d1c6;732,149,801042,9f4b71;1099,149,8d6f41,a99370;0,299,ea162c,f04e5d;366,299,b464ba,c68acb;732,299,7eb248,9ec575;875,299,eb3167,f0648c;1098,299,4800d6,753ee0;1099,299,8b1147,a84c76
radius_cap_1100x300|1100|300|glow2=1,0.5,260;|0,0,0b2549,273f60;8,0,23add1,3db7d7;366,0,d573d7,db88dd;732,0,9fc165,aecb7e;1099,0,ac2064,b9447d;788,146,d1cf7f,d8d794;0,149,ec7426,ef8745;366,149,b6c2b4,c1cbc0;732,149,801042,943660;1099,149,8d6f41,9f8660;0,299,ea162c,ed374a;366,299,b464ba,c07dc5;732,299,7eb248,93be66;876,299,2e42d8,5061de;1099,299,8b1147,9e3865
scale_1100x300|1100|300|glow2=1,0.5,2.469705;|0,0,0b2549,1f385f;366,0,d573d7,dc88de;732,0,9fc165,afcd81;1099,0,ac2064,ba457f;146,3,98d036,a9d857;0,149,ec7426,ef894c;366,149,b6c2b4,c2ccc0;732,149,801042,953761;1099,149,8d6f41,9f8560;784,152,737db1,8a92be;0,299,ea162c,ef3548;366,299,b464ba,c17ac5;732,299,7eb248,92bf66;882,299,c0a87e,cab693;1099,299,8b1147,9c3667
weight_f64_97x61|97|61|glow2=1,0.999999985,2.469705;|0,0,0b2549,344c76;48,30,010f47,535e85;96,60,f7f945,fbfc84
weight_tie_5x1|5|1|glow2=1,0.005859375,3;|0,0,ffffff,ffffff;1,0,ffffff,ffffff;2,0,000000,000000;3,0,ffffff,ffffff;4,0,ffffff,ffffff
"#;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    super::_effekt_glow::alkalmaz(kep, parameterek).map_err(|hiba| match hiba {
        crate::Hiba::HibasParameter { ok, .. } => crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok,
        },
        masik => masik,
    })
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, PICASAPY_ELVARASOK};
    use crate::Hiba;
    use image::{Rgb, RgbImage};

    fn forras(nev: &str, szelesseg: u32, magassag: u32) -> RgbImage {
        if nev == "weight_tie_5x1" {
            let mut kep = RgbImage::from_pixel(szelesseg, magassag, Rgb([255; 3]));
            kep.put_pixel(szelesseg / 2, 0, Rgb([0; 3]));
            return kep;
        }
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let x = u64::from(x);
            let y = u64::from(y);
            Rgb([
                ((67 * x + 29 * y + 11) % 256) as u8,
                ((17 * x + 83 * y + 37) % 256) as u8,
                ((113 * x + 41 * y + 73) % 256) as u8,
            ])
        })
    }

    fn rgb(hex: &str) -> Rgb<u8> {
        assert_eq!(hex.len(), 6, "Hibás RGB-hexa: {hex}");
        let mut csatornak = [0; 3];
        for (index, csatorna) in csatornak.iter_mut().enumerate() {
            let kezdet = index * 2;
            let ertek = u8::from_str_radix(&hex[kezdet..kezdet + 2], 16);
            assert!(ertek.is_ok(), "Hibás RGB-hexa: {hex}");
            *csatorna = ertek.unwrap_or_default();
        }
        Rgb(csatornak)
    }

    fn mezo<'a>(mezok: &mut impl Iterator<Item = &'a str>, nev: &str) -> &'a str {
        let ertek = mezok.next();
        assert!(ertek.is_some(), "Hiányzó táblamező: {nev}");
        ertek.unwrap_or_default()
    }

    fn u32_mezo(szoveg: &str, nev: &str) -> u32 {
        let ertek = szoveg.parse::<u32>();
        assert!(ertek.is_ok(), "Hibás táblamező: {nev} ({szoveg})");
        ertek.unwrap_or_default()
    }

    fn parameter(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    #[test]
    fn picasapy_teljes_lanc_elvarasai_egyeznek() {
        for sor in PICASAPY_ELVARASOK.trim().lines() {
            let mut mezok = sor.splitn(5, '|');
            let nev = mezo(&mut mezok, "név");
            let szelesseg = u32_mezo(mezo(&mut mezok, "szélesség"), "szélesség");
            let magassag = u32_mezo(mezo(&mut mezok, "magasság"), "magasság");
            let lanc = mezo(&mut mezok, "lánc");
            let pontok = mezo(&mut mezok, "képpontok");
            let bemenet = forras(nev, szelesseg, magassag);
            let eredmeny = crate::alkalmaz(lanc, &bemenet);
            assert!(eredmeny.is_ok(), "{nev}: a lánc hibát adott: {eredmeny:?}");
            let eredmeny = eredmeny.unwrap_or_default();
            assert_eq!(eredmeny.dimensions(), bemenet.dimensions(), "{nev}");
            for pont in pontok.split(';') {
                let mut mezok = pont.split(',');
                let x = u32_mezo(mezo(&mut mezok, "x"), "x");
                let y = u32_mezo(mezo(&mut mezok, "y"), "y");
                let vart_bemenet = rgb(mezo(&mut mezok, "bemeneti RGB"));
                let vart_kimenet = rgb(mezo(&mut mezok, "kimeneti RGB"));
                assert_eq!(bemenet.get_pixel(x, y), &vart_bemenet, "{nev} bemenet ({x},{y})");
                assert_eq!(eredmeny.get_pixel(x, y), &vart_kimenet, "{nev} ({x},{y})");
            }
        }
    }

    #[test]
    fn parameterek_hianya_uressege_hibaja_es_neve_a_picasapy_szerint_viselkedik() {
        let kep = forras("paraméter", 5, 3);
        let alap = alkalmaz(&kep, &[]);
        assert_eq!(alap, crate::alkalmaz("glow2=1;", &kep));
        assert_ne!(alap, Ok(kep.clone()));
        assert_eq!(
            alkalmaz(&kep, &parameter(&["0.5"])),
            super::super::_effekt_glow::alkalmaz(&kep, &parameter(&["0.5"])),
        );

        for ertekek in [&[""][..], &["nem-szam"], &["0.5", ""]] {
            assert!(matches!(
                alkalmaz(&kep, &parameter(ertekek)),
                Err(Hiba::HibasParameter { effekt, .. }) if effekt == "glow2"
            ));
        }
        for lanc in ["glow2=1,,3;", "glow2=1,nem-szam,3;"] {
            assert_eq!(crate::alkalmaz(lanc, &kep), Ok(kep.clone()), "{lanc}");
        }
        let reszleges = crate::lanc::ertelmez("glow2=1,0.5;");
        assert!(reszleges.lepesek.is_empty());
        assert!(reszleges.elvagva.is_some());
        assert_eq!(crate::alkalmaz("glow2=1,0.5;", &kep), Ok(kep));
    }

    #[test]
    fn tartomanyok_es_nem_veges_parameterek_a_picasapy_szerint_viselkednek() {
        let kep = forras("tartomány", 5, 3);
        let maximalis_intenzitas = crate::alkalmaz("glow2=1,1,2.5;", &kep);
        assert_ne!(maximalis_intenzitas, Ok(kep.clone()));
        assert_eq!(crate::alkalmaz("glow2=1,-1,2.5;", &kep), Ok(kep.clone()));
        assert_eq!(
            crate::alkalmaz("glow2=1,2,2.5;", &kep),
            maximalis_intenzitas,
        );
        assert_eq!(
            crate::alkalmaz("glow2=1,0.5,251;", &kep),
            crate::alkalmaz("glow2=1,0.5,250;", &kep),
        );
        assert_eq!(
            crate::alkalmaz("glow2=1,0.5,nan;", &kep),
            crate::alkalmaz("glow2=1,0.5,0;", &kep),
        );
        assert_eq!(
            crate::alkalmaz("glow2=1,0.5,inf;", &kep),
            crate::alkalmaz("glow2=1,0.5,250;", &kep),
        );
        assert_eq!(
            crate::alkalmaz("glow2=1,inf,2.5;", &kep),
            maximalis_intenzitas,
        );
        assert_eq!(crate::alkalmaz("glow2=1,nan,2.5;", &kep), Ok(kep.clone()));
    }

    #[test]
    fn ures_kepeken_sem_panikol_es_az_egypixeles_keptol_elter() {
        let egy = RgbImage::from_pixel(1, 1, Rgb([11, 37, 73]));
        let eredmeny = alkalmaz(&egy, &[]);
        assert!(eredmeny.is_ok());
        assert_ne!(eredmeny, Ok(egy));
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0)] {
            let kep = RgbImage::new(szelesseg, magassag);
            let kozvetlen = alkalmaz(&kep, &[]);
            assert!(kozvetlen.is_ok(), "{szelesseg}x{magassag}: {kozvetlen:?}");
            let kozvetlen = kozvetlen.unwrap_or_default();
            assert_eq!(kozvetlen.dimensions(), (szelesseg, magassag));
            assert_eq!(kozvetlen.pixels().count(), 0);
            let lanc = crate::alkalmaz("glow2=1;", &kep);
            assert!(lanc.is_ok(), "{szelesseg}x{magassag}: {lanc:?}");
            let lanc = lanc.unwrap_or_default();
            assert_eq!(lanc.dimensions(), (szelesseg, magassag));
            assert_eq!(lanc.pixels().count(), 0);
        }
    }
}
