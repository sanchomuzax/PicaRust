//! A #904 menü és üzenetsáv képi mérése.

use super::*;

pub(super) fn szin_befoglalo(kep: &RgbImage, szin: [u8; 3]) -> Option<(u32, u32, u32, u32)> {
    let mut hatar = (kep.width(), kep.height(), 0, 0);
    let mut talalt = false;
    for y in 0..kep.height() {
        for x in 0..kep.width() {
            if kep.get_pixel(x, y).0 == szin {
                talalt = true;
                hatar.0 = hatar.0.min(x);
                hatar.1 = hatar.1.min(y);
                hatar.2 = hatar.2.max(x);
                hatar.3 = hatar.3.max(y);
            }
        }
    }
    talalt.then_some((
        hatar.0,
        hatar.1,
        hatar.2 - hatar.0 + 1,
        hatar.3 - hatar.1 + 1,
    ))
}

pub(super) fn picasapy_keppel_osszevet(
    kep: &RgbImage,
    terulet: (u32, u32, u32, u32),
    fajl: &str,
    allapot: &str,
    kimenet: &Path,
) -> Eredmeny904 {
    let referencia = picasapy_referencia_fajl(&format!("picasapy-gyujtemeny/{fajl}"))?;
    let sajat = kimenet.join(format!("{allapot}.png"));
    let kivagas =
        image::imageops::crop_imm(kep, terulet.0, terulet.1, terulet.2, terulet.3).to_image();
    kivagas.save(&sajat).map_err(|hiba| hiba.to_string())?;
    let elteres = png_osszevetese(&sajat, &referencia, 64)?;
    let sor = format!(
        "FELULETHUSEG: {allapot} terulet={},{},{}x{} kuszob=64 eltero={}/{}\n",
        terulet.0, terulet.1, terulet.2, terulet.3, elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(elteres.egyezik(0.05), "{sor}");
    Ok(())
}
