//! Az E-mail felületek (#983) elemenkénti összevetése: a teljes lapra vett 5% egy hiányzó
//! rádiógombot vagy szövegsort nem vesz észre, ezért minden felirat és gomb a saját területén
//! mérve. A kis területen a két betűrajzoló élsimítása egymagában is 5% fölött van, ezért itt a
//! mérce az, amit ugyanott az elem hiánya adna.

use image::RgbImage;

use crate::kepernyokep::kepek_osszevetese;

/// Az elem neve és területe: x, y, szélesség, magasság.
pub(crate) type Elem = (&'static str, u32, u32, u32, u32);

/// A hibás elemek nevei. Egy elem akkor jó, ha a mi képünk legalább egyötöddel közelebb van a
/// PicasaPy-éhoz, mint az elem hiányát jelentő egyszínű terület. A hiány színe a terület bal felső
/// képpontja, ezért a terület sarka mindig háttér legyen: a leggyakoribb szín a rádiókörnél a kör
/// belseje lenne, és a hiányzó kör átmenne.
pub(crate) fn hianyzo_elemek(
    allapot: &str,
    py: &RgbImage,
    mienk: &RgbImage,
    elemek: &[Elem],
) -> Result<Vec<&'static str>, String> {
    let mut hibasak = Vec::new();
    for &(nev, x, y, szel, mag) in elemek {
        let vag = |kep: &RgbImage| image::imageops::crop_imm(kep, x, y, szel, mag).to_image();
        let referencia = vag(py);
        let ures = RgbImage::from_pixel(szel, mag, *referencia.get_pixel(0, 0));
        let elteres = kepek_osszevetese(&referencia, &vag(mienk), 64)?.eltero_pixel;
        let hiany = kepek_osszevetese(&referencia, &ures, 64)?.eltero_pixel;
        if hiany == 0 {
            return Err(format!("{allapot} {nev}: a területen nincs mit mérni"));
        }
        std::io::Write::write_all(
            &mut std::io::stdout(),
            format!(
                "ELEM: {allapot} {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={elteres}/{} hiany_eseten={hiany}\n",
                szel * mag
            )
            .as_bytes(),
        )
        .map_err(|hiba| hiba.to_string())?;
        if elteres * 5 > hiany * 4 {
            hibasak.push(nev);
        }
    }
    Ok(hibasak)
}
