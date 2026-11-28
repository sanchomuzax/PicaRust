/// A PicasaPy Szűrt fekete-fehér effekt.
pub const NEV: &str = "ansel";
pub const LANC_NEV: &str = "ansel";

const ALAP_SZIN: [u8; 3] = [255, 255, 255];
const SULY_SZORZO: f32 = 256.0;
const SZURKE_MAX: i64 = 0xFFFF;

/// A bemeneti színnel súlyozott szürke képet adja vissza.
pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let szin = match parameterek.first() {
        Some(nyers) => rgb_hex(nyers)?,
        None => ALAP_SZIN,
    };
    Ok(alkalmaz_szin(kep, szin))
}

pub(crate) fn alkalmaz_szin(kep: &image::RgbImage, szin: [u8; 3]) -> image::RgbImage {
    let sulyok = ansel_sulyok(szin);

    let mut szurke = Vec::with_capacity(kep.pixels().len());
    let mut histogram = [0_i64; 256];
    let mut gyors_luma_osszeg = 0_i64;
    let mut bin_osszeg = 0_i64;

    for pixel in kep.pixels() {
        let voros = i64::from(pixel[0]);
        let zold = i64::from(pixel[1]);
        let kek = i64::from(pixel[2]);
        let y = (i64::from(sulyok[0]) * voros
            + i64::from(sulyok[1]) * zold
            + i64::from(sulyok[2]) * kek)
        .clamp(0, SZURKE_MAX) as u16;
        let bin = usize::from(y >> 8);
        histogram[bin] += 1;
        gyors_luma_osszeg += (2 * voros + 5 * zold + kek + 4) >> 3;
        bin_osszeg += bin as i64;
        szurke.push(y);
    }

    let mut pontos_n = 0_i64;
    for (bin, darab) in histogram.iter().enumerate() {
        let hozzajarulas = (((256 - bin) * bin) >> 6) as i64;
        pontos_n += hozzajarulas * *darab;
    }
    let n = pontos_n as u32 as i32;
    let erosseg = if n == 0 {
        0
    } else {
        let arany = ((gyors_luma_osszeg - bin_osszeg) as f64 / f64::from(n)) as f32;
        (SULY_SZORZO * arany.clamp(-1.0, 1.0)).trunc() as i32
    };

    let mut eredmeny = kep.clone();
    for (cel, y) in eredmeny.pixels_mut().zip(szurke) {
        let y = i64::from(y);
        let gorbe = ((SZURKE_MAX - y) * y) >> 14;
        let emeles = (gorbe as i32 * erosseg) >> 8;
        let szint = (y + i64::from(emeles)).clamp(0, SZURKE_MAX) >> 8;
        *cel = image::Rgb([szint as u8; 3]);
    }

    eredmeny
}

fn rgb_hex(nyers: &str) -> Result<[u8; 3], crate::Hiba> {
    let szoveg = nyers.trim();
    if szoveg.is_empty() || !szoveg.bytes().all(|karakter| karakter.is_ascii_hexdigit()) {
        return Err(hibas_szin(nyers));
    }

    let eleje = &szoveg.as_bytes()[..szoveg.len().min(8)];
    let mut mezo = [b'0'; 8];
    mezo[8 - eleje.len()..].copy_from_slice(eleje);
    let mezo = std::str::from_utf8(&mezo).map_err(|_| hibas_szin(nyers))?;
    let szin = u32::from_str_radix(mezo, 16).map_err(|_| hibas_szin(nyers))?;

    Ok([
        ((szin >> 16) & 0xFF) as u8,
        ((szin >> 8) & 0xFF) as u8,
        (szin & 0xFF) as u8,
    ])
}

fn hibas_szin(nyers: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: nyers.to_owned(),
    }
}

fn ansel_sulyok(szin: [u8; 3]) -> [i32; 3] {
    let nyers: [f64; 3] = szin.map(|csatorna| {
        f64::from((f64::from(csatorna) / 255.0) as f32)
    });
    let osszeg: f64 = nyers.iter().sum();
    if osszeg == 0.0 {
        return [85; 3];
    }

    let inverz = 1.0 / osszeg;
    nyers.map(|suly| (SULY_SZORZO * (suly * inverz) as f32).trunc() as i32)
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};

    const BEMENET_BORTON: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png");
    const ELVART_BORTON: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/ansel/alap__borton.png");
    const BEMENET_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png");
    const ELVART_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/ansel/alap__szinatmenet.png");

    fn kep(adat: &[u8]) -> Result<RgbImage, image::ImageError> {
        Ok(image::load_from_memory(adat)?.to_rgb8())
    }

    fn mintakep() -> RgbImage {
        RgbImage::from_fn(5, 1, |x, _| {
            Rgb(
                [
                    [81, 139, 204],
                    [10, 20, 30],
                    [128, 128, 128],
                    [250, 5, 120],
                    [255, 0, 1],
                ][x as usize],
            )
        })
    }

    fn egysoros_kep(pixelek: &[[u8; 3]]) -> RgbImage {
        RgbImage::from_fn(pixelek.len() as u32, 1, |x, _| Rgb(pixelek[x as usize]))
    }

    fn parameter(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    fn eltero_pixelek(eredmeny: &RgbImage, elvart: &RgbImage) -> usize {
        if eredmeny.dimensions() != elvart.dimensions() {
            return (eredmeny.width() * eredmeny.height()) as usize;
        }
        eredmeny
            .pixels()
            .zip(elvart.pixels())
            .filter(|(kapott, vart)| kapott != vart)
            .count()
    }

    #[test]
    fn alap_lanc_borton_elvarasa_egyezik() -> Result<(), Box<dyn std::error::Error>> {
        let bemenet = kep(BEMENET_BORTON)?;
        let elvart = kep(ELVART_BORTON)?;
        let eredmeny = crate::alkalmaz_szigoruan("ansel=1;", &bemenet)?;

        assert_eq!(eltero_pixelek(&eredmeny, &elvart), 0);
        Ok(())
    }

    #[test]
    fn alap_lanc_szinatmenet_elvarasa_egyezik() -> Result<(), Box<dyn std::error::Error>> {
        let bemenet = kep(BEMENET_SZINATMENET)?;
        let elvart = kep(ELVART_SZINATMENET)?;
        let eredmeny = crate::alkalmaz_szigoruan("ansel=1;", &bemenet)?;

        assert_eq!(eltero_pixelek(&eredmeny, &elvart), 0);
        Ok(())
    }

    #[test]
    fn hianyzo_szin_a_picasapy_alaperteket_hasznalja() -> Result<(), crate::Hiba> {
        let eredmeny = crate::alkalmaz("ansel=1;", &mintakep())?;
        let elvart = egysoros_kep(&[
            [124, 124, 124],
            [15, 15, 15],
            [111, 111, 111],
            [108, 108, 108],
            [70, 70, 70],
        ]);

        assert_eq!(eltero_pixelek(&eredmeny, &elvart), 0);
        Ok(())
    }

    #[test]
    fn ures_szin_hibaja_kihagyja_a_lanclepeset() {
        let bemenet = mintakep();

        assert!(matches!(
            super::alkalmaz(&bemenet, &parameter(&[""])),
            Err(crate::Hiba::HibasParameter { effekt, .. }) if effekt == "ansel"
        ));
        assert_eq!(crate::alkalmaz("ansel=1,;", &bemenet), Ok(bemenet));
    }

    #[test]
    fn nem_hex_szin_hibaja_kihagyja_a_lanclepeset() {
        let bemenet = mintakep();

        assert!(matches!(
            super::alkalmaz(&bemenet, &parameter(&["xyz"])),
            Err(crate::Hiba::HibasParameter { effekt, .. }) if effekt == "ansel"
        ));
        assert_eq!(crate::alkalmaz("ansel=1,xyz;", &bemenet), Ok(bemenet));
    }

    #[test]
    fn nyolc_jegynel_hosszabb_hexbol_az_elso_nyolc_szamit() -> Result<(), crate::Hiba> {
        let eredmeny = crate::alkalmaz("ansel=1,000000ff0;", &mintakep())?;
        let elvart = egysoros_kep(&[
            [192, 192, 192],
            [22, 22, 22],
            [110, 110, 110],
            [102, 102, 102],
            [0, 0, 0],
        ]);

        assert_eq!(eltero_pixelek(&eredmeny, &elvart), 0);
        Ok(())
    }

}
