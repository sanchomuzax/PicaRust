//! A két lapozónyíl nyugalmi, rámutatott és lenyomott rajza a PicasaPy képéhez mérve.

use super::kep_tesztek::{egeret_felenged, egeret_lenyom, egeret_mozgat, referencia_resz};
use super::*;

fn nyil_hely(irany: &str) -> u32 {
    if irany == "bal" {
        498
    } else {
        752
    }
}

fn nyil_kivagas(kep: &RgbImage, irany: &str) -> RgbImage {
    image::imageops::crop_imm(kep, nyil_hely(irany), 36, 30, 31).to_image()
}

/// A nyílrajz nélküli korong: a 64-es küszöbű mérés rontás-próbája.
fn rajz_nelkul(mut nyil: RgbImage) -> RgbImage {
    for y in 8..23 {
        for x in 8..22 {
            nyil.put_pixel(x, y, Rgb([220, 220, 220]));
        }
    }
    nyil
}

/// A nyíl területe a PicasaPy megfelelő állapotképével, 64-es és 16-os küszöbön. A `rontott`
/// kivágásnak a `rontas_kuszob` küszöbön pirosra kell váltania.
fn nyil_allapot_merese(
    kep: &RgbImage,
    irany: &str,
    allapot: &str,
    rontott: &RgbImage,
    rontas_kuszob: u8,
    hibak: &mut Vec<String>,
) -> Result<(), String> {
    let x = nyil_hely(irany);
    let py = referencia_resz(&format!("picasapy-nezo-nyil-{irany}-{allapot}.png"))?;
    let pr = nyil_kivagas(kep, irany);
    let nev = format!("nezo-felsosav-nyil-{irany}-{allapot} terulet={x},36,30x31");
    let mut sorok = String::new();
    for kuszob in [64, 16] {
        let elteres = kepek_osszevetese(&pr, &py, kuszob)?;
        sorok.push_str(&format!(
            "FELULETHUSEG: {nev} kuszob={kuszob} eltero={}/{}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        ));
        if elteres.eltero_arany() >= 0.05 {
            hibak.push(format!(
                "{irany} nyíl, {allapot}, {kuszob}-es küszöb: {}/{}",
                elteres.eltero_pixel, elteres.osszes_pixel
            ));
        }
    }
    let rontas = kepek_osszevetese(rontott, &py, rontas_kuszob)?;
    sorok.push_str(&format!(
        "FELULETHUSEG-RONTAS: {nev} kuszob={rontas_kuszob} eltero={}/{}\n",
        rontas.eltero_pixel, rontas.osszes_pixel
    ));
    std::io::stdout()
        .write_all(sorok.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    if rontas.eltero_arany() < 0.05 {
        hibak.push(format!(
            "{irany} nyíl, {allapot}: a rontott kép nem piros: {}/{}",
            rontas.eltero_pixel, rontas.osszes_pixel
        ));
    }
    Ok(())
}

#[test]
fn a_lapozonyilak_harom_allapota_a_picasapy_kepehez_egyezik() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-nyil-allapotok")?;
        pad.proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, 680));
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        let mut hibak = Vec::new();
        let felre = (10.0, 300.0);
        let kozep = |irany: &str| if irany == "bal" { 513.0 } else { 767.0 };

        egeret_mozgat(&pad.proba, felre.0, felre.1);
        let nyugalom = pad.proba.rajzol();
        for irany in ["bal", "jobb"] {
            let ures = rajz_nelkul(nyil_kivagas(&nyugalom, irany));
            nyil_allapot_merese(&nyugalom, irany, "nyugalom", &ures, 64, &mut hibak)?;
            egeret_mozgat(&pad.proba, kozep(irany), 52.0);
            let kep = pad.proba.rajzol();
            let ures = rajz_nelkul(nyil_kivagas(&kep, irany));
            nyil_allapot_merese(&kep, irany, "ramutatas", &ures, 64, &mut hibak)?;
            egeret_mozgat(&pad.proba, felre.0, felre.1);
        }

        // lenyomáskor a nyíl azonnal lapoz; a kép a 300 ms-os ismétlés előtt készül. A lenyomott
        // rajz a nyugalmitól csak halványan tér el, ezért a rontás a nyugalmi kép 16-os küszöbön
        for irany in ["jobb", "bal"] {
            egeret_lenyom(&pad.proba, kozep(irany), 52.0);
            let kep = pad.proba.rajzol();
            egeret_felenged(&pad.proba, kozep(irany), 52.0);
            let nyugalmi = nyil_kivagas(&nyugalom, irany);
            nyil_allapot_merese(&kep, irany, "lenyomas", &nyugalmi, 16, &mut hibak)?;
            egeret_mozgat(&pad.proba, felre.0, felre.1);
        }
        if hibak.is_empty() {
            Ok(())
        } else {
            Err(format!("a nyilak eltérnek: {}", hibak.join(", ")))
        }
    })
}
