pub const NEV: &str = "whitept";
pub const LANC_NEV: &str = "whitept";

const AUTOCOLOR: [[f32; 3]; 3] = [
    [1.9044, 0.4508, -0.3826],
    [-0.0532, 1.8018, 0.1995],
    [0.0491, -0.3057, 1.8576],
];
const AUTOCOLOR_INVERZ: [[f32; 3]; 3] = [
    [0.518_975_3, -0.109_710_13, 0.118_673_086],
    [0.016_540_727, 0.541_572_03, -0.054_756_21],
    [-0.010_995_472, 0.092_024_84, 0.526_181_2],
];

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let Some((voros, zold, kek)) = feherpont_szin(parameterek) else {
        return Ok(kep.clone());
    };
    Ok(alkalmaz_szin(kep, (voros, zold, kek)))
}

pub(super) fn alkalmaz_szin(
    kep: &image::RgbImage,
    szin: (u8, u8, u8),
) -> image::RgbImage {
    let (voros, zold, kek) = szin;
    if voros == 0 && zold == 0 && kek == 0 {
        return kep.clone();
    }

    let matrix = autocolor_matrix(voros, zold, kek);
    let mut eredmeny = kep.clone();
    for pixel in eredmeny.pixels_mut() {
        let bemenet = pixel.0.map(i64::from);
        for (sor, kimenet) in matrix.iter().zip(&mut pixel.0) {
            let osszeg = bemenet[0] * sor[0] + bemenet[1] * sor[1] + bemenet[2] * sor[2];
            *kimenet = (osszeg >> 16).clamp(0, 255) as u8;
        }
    }
    eredmeny
}

pub(super) fn feherpont_szin(parameterek: &[String]) -> Option<(u8, u8, u8)> {
    parameterek.iter().find_map(|ertek| {
        let ertek = ertek.trim();
        if ertek.len() < 6 || !ertek.bytes().all(|bajt| bajt.is_ascii_hexdigit()) {
            return None;
        }

        let forras = ertek.as_bytes();
        let mut mezo = [b'0'; 8];
        if forras.len() < mezo.len() {
            let eltolodas = mezo.len() - forras.len();
            mezo[eltolodas..].copy_from_slice(forras);
        } else {
            mezo.copy_from_slice(&forras[..8]);
        }
        Some((hex_bajt(&mezo[2..4]), hex_bajt(&mezo[4..6]), hex_bajt(&mezo[6..8])))
    })
}

fn hex_bajt(jegyek: &[u8]) -> u8 {
    hex_jegy(jegyek[0]) * 16 + hex_jegy(jegyek[1])
}

fn hex_jegy(jegy: u8) -> u8 {
    match jegy {
        b'0'..=b'9' => jegy - b'0',
        b'a'..=b'f' => jegy - b'a' + 10,
        b'A'..=b'F' => jegy - b'A' + 10,
        _ => 0,
    }
}

fn autocolor_matrix(voros: u8, zold: u8, kek: u8) -> [[i64; 3]; 3] {
    let voros = i32::from(voros.max(1));
    let zold = i32::from(zold.max(1));
    let kek = i32::from(kek.max(1));
    let luma = ((77 * voros + 151 * zold + 28 * kek) >> 8) as f32;
    let semleges = matrix_vektor(AUTOCOLOR_INVERZ, [luma; 3]);
    let becsult = matrix_vektor(AUTOCOLOR_INVERZ, [voros as f32, zold as f32, kek as f32]);
    let skala: [f32; 3] = std::array::from_fn(|index| semleges[index] / becsult[index]);
    let skala_inverz = std::array::from_fn(|sor| {
        std::array::from_fn(|oszlop| AUTOCOLOR_INVERZ[sor][oszlop] * skala[sor])
    });

    std::array::from_fn(|sor| {
        std::array::from_fn(|oszlop| {
            let ertek = szorzat(AUTOCOLOR[sor], oszlop, skala_inverz);
            (f64::from(ertek) * 65_536.0).trunc() as i64
        })
    })
}

fn matrix_vektor(matrix: [[f32; 3]; 3], vektor: [f32; 3]) -> [f32; 3] {
    // A NumPy @ futtatott float32-sorrendje: szorzat, majd két összevont szorzás-összeadás.
    std::array::from_fn(|sor| {
        let reszosszeg = matrix[sor][0] * vektor[0];
        let reszosszeg = matrix[sor][1].mul_add(vektor[1], reszosszeg);
        matrix[sor][2].mul_add(vektor[2], reszosszeg)
    })
}

fn szorzat(sor: [f32; 3], oszlop: usize, matrix: [[f32; 3]; 3]) -> f32 {
    let reszosszeg = sor[0] * matrix[0][oszlop];
    let reszosszeg = sor[1].mul_add(matrix[1][oszlop], reszosszeg);
    sor[2].mul_add(matrix[2][oszlop], reszosszeg)
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, autocolor_matrix};
    use image::{Rgb, RgbImage};

    fn kep() -> RgbImage {
        RgbImage::from_pixel(1, 1, Rgb([81, 139, 204]))
    }

    fn fut(parameterek: &[&str]) -> Result<RgbImage, crate::Hiba> {
        let parameterek: Vec<String> = parameterek.iter().map(|ertek| (*ertek).to_owned()).collect();
        alkalmaz(&kep(), &parameterek)
    }

    #[test]
    fn hianyzo_ures_es_ervenytelen_szin_nem_valtoztat() {
        let bemenet = kep();

        assert_eq!(alkalmaz(&bemenet, &[]), Ok(bemenet.clone()));
        assert_eq!(fut(&[""]), Ok(bemenet.clone()));
        assert_eq!(fut(&["xyzxyz"]), Ok(bemenet));
    }

    #[test]
    fn elso_ervenyes_szint_hasznalja_a_picasapy_kimenetet() {
        assert_eq!(fut(&["ff0000"]), Ok(RgbImage::from_pixel(1, 1, Rgb([255, 255, 0]))));
    }

    #[test]
    fn nyolc_jegy_utani_reszt_elhagyja_a_picasapy_szerint() {
        assert_eq!(fut(&["000000ff0000"]), Ok(RgbImage::from_pixel(1, 1, Rgb([10, 0, 50]))));
    }

    #[test]
    fn ervenytelen_mezo_utan_megkeresi_a_kovetkezo_ervenyes_szint() {
        assert_eq!(fut(&["xyzxyz", "ff0000"]), Ok(RgbImage::from_pixel(1, 1, Rgb([255, 255, 0]))));
    }

    fn elvaras_sorok() -> impl Iterator<Item = Vec<&'static str>> {
        include_str!("../../tests/whitept_elvaras.csv")
            .lines()
            .filter(|sor| !sor.is_empty() && !sor.starts_with('#'))
            .map(|sor| sor.split(',').collect())
    }

    #[test]
    fn matrix_egyezik_a_futtatott_picasapy_tabla_minden_szinere() {
        let mut esetek = 0;
        for mezok in elvaras_sorok() {
            if mezok[0] != "M" {
                continue;
            }
            assert_eq!(mezok.len(), 13);
            let szin = [
                mezok[1].parse().unwrap_or_default(),
                mezok[2].parse().unwrap_or_default(),
                mezok[3].parse().unwrap_or_default(),
            ];
            let mut vart = [[0_i64; 3]; 3];
            for (index, ertek) in mezok[4..].iter().enumerate() {
                vart[index / 3][index % 3] = ertek.parse().unwrap_or_default();
            }
            assert_eq!(autocolor_matrix(szin[0], szin[1], szin[2]), vart, "szín: {szin:?}");
            esetek += 1;
        }
        assert!(esetek >= 200, "A PicasaPy-tábla csak {esetek} mátrixot tartalmaz");
    }

    #[test]
    fn teljes_picasapy_lanc_pixeljei_egyeznek() {
        let mut esetek = 0;
        for mezok in elvaras_sorok() {
            if mezok[0] != "P" {
                continue;
            }
            assert_eq!(mezok.len(), 10);
            let ertekek: Vec<u8> = mezok[1..]
                .iter()
                .map(|ertek| ertek.parse().unwrap_or_default())
                .collect();
            let feherpont = format!("ff{:02x}{:02x}{:02x}", ertekek[0], ertekek[1], ertekek[2]);
            let bemenet = RgbImage::from_pixel(1, 1, Rgb([ertekek[3], ertekek[4], ertekek[5]]));
            let kimenet = alkalmaz(&bemenet, &[feherpont]).unwrap_or_default();
            assert_eq!(
                kimenet.get_pixel(0, 0).0,
                [ertekek[6], ertekek[7], ertekek[8]],
                "fehérpont: {}, bemenet: {:?}",
                mezok[1..4].join(","),
                bemenet.get_pixel(0, 0).0
            );
            esetek += 1;
        }
        assert!(esetek >= 3, "A PicasaPy-lánctábla csak {esetek} képpontot tartalmaz");
    }
}
