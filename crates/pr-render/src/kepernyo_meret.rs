//! A szerkesztő képernyőméretű előnézetének kicsinyítő művelete.

/// A képernyőterülethez kicsinyíti a képet háromszögszűrővel.
pub fn kicsinyit_triangle(kep: &image::RgbImage, szelesseg: u32, magassag: u32) -> image::RgbImage {
    image::imageops::resize(
        kep,
        szelesseg,
        magassag,
        image::imageops::FilterType::Triangle,
    )
}

#[cfg(test)]
mod tesztek {
    use super::kicsinyit_triangle;
    use image::{imageops, Rgb, RgbImage};

    #[test]
    fn a_triangle_szuro_pontosan_megegyezik_az_image_altalanos_resize_eredmenyevel() {
        let forras = RgbImage::from_fn(17, 11, |x, y| {
            Rgb([
                (x * 13 + y * 7) as u8,
                (x * 3 + y * 19) as u8,
                (x * 17 + y * 5) as u8,
            ])
        });
        let konkret = kicsinyit_triangle(&forras, 7, 5);
        let altalanos = imageops::resize(&forras, 7, 5, imageops::FilterType::Triangle);
        assert_eq!(konkret, altalanos);
    }
}
