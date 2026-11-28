/// Fekete-fehér effekt a PicasaPy 0740144f egész luma képletével.
pub const NEV: &str = "bw";
pub const LANC_NEV: &str = "bw";

pub fn alkalmaz(
    kep: &image::RgbImage,
    _parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let mut eredmeny = kep.clone();
    for pixel in eredmeny.pixels_mut() {
        let [voros, zold, kek] = pixel.0;
        let szurke = ((77 * u32::from(voros) + 151 * u32::from(zold) + 28 * u32::from(kek))
            >> 8) as u8;
        *pixel = image::Rgb([szurke; 3]);
    }
    Ok(eredmeny)
}

#[cfg(test)]
mod tesztek {
    use image::RgbImage;

    const BEMENET_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/alakzatok.png");
    const ELVART_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bw/alap__alakzatok.png");
    const BEMENET_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png");
    const ELVART_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bw/alap__szinatmenet.png");

    fn kep(adat: &[u8]) -> Result<RgbImage, image::ImageError> {
        Ok(image::load_from_memory(adat)?.to_rgb8())
    }

    fn eltero_pixelek(eredmeny: &RgbImage, elvart: &RgbImage) -> usize {
        eredmeny
            .pixels()
            .zip(elvart.pixels())
            .filter(|(kapott, vart)| kapott != vart)
            .count()
    }

    #[test]
    fn alakzatok_rogzitett_elvarasa_egyezik() -> Result<(), Box<dyn std::error::Error>> {
        let eredmeny = super::alkalmaz(&kep(BEMENET_ALAKZATOK)?, &[])?;
        let elvart = kep(ELVART_ALAKZATOK)?;

        assert_eq!(eltero_pixelek(&eredmeny, &elvart), 0);
        Ok(())
    }

    #[test]
    fn szinatmenet_rogzitett_elvarasa_egyezik() -> Result<(), Box<dyn std::error::Error>> {
        let eredmeny = super::alkalmaz(&kep(BEMENET_SZINATMENET)?, &[])?;
        let elvart = kep(ELVART_SZINATMENET)?;

        assert_eq!(eltero_pixelek(&eredmeny, &elvart), 0);
        Ok(())
    }
}
