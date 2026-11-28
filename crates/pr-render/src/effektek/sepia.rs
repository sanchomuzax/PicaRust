pub const NEV: &str = "sepia";
pub const LANC_NEV: &str = "sepia";

/// A PicasaPy lánckapcsolása nem olvas effektparamétert.
pub fn alkalmaz(
    kep: &image::RgbImage,
    _parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let mut eredmeny = kep.clone();
    for pixel in eredmeny.pixels_mut() {
        let [voros, zold, kek] = pixel.0;
        let szurke = (77 * u32::from(voros) + 151 * u32::from(zold) + 28 * u32::from(kek)) >> 8;
        let alap = 255 - (((255 - szurke) * 218) >> 8);

        for (csatorna, arnyalat) in pixel.0.iter_mut().zip([155_u32, 125, 99]) {
            let ertek = if alap < 128 {
                (2 * alap * arnyalat) >> 8
            } else {
                255 - ((2 * (255 - alap) * (255 - arnyalat)) >> 8)
            };
            *csatorna = ertek as u8;
        }
    }
    Ok(eredmeny)
}
