pub const NEV: &str = "tint";
pub const LANC_NEV: &str = "tint";

const ALAP_SZIN: [u8; 3] = [255, 255, 255];
const SZINTHUZAS_KEVERES: f64 = 0.30;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let preserve = preserve(parameterek)?;
    let szin = match parameterek.get(1) {
        Some(ertek) => rgb_hex(ertek)?,
        None => ALAP_SZIN,
    };
    let szinthuzott = szinthuzas(kep);
    let telitetlenitett = telitetlenites(&szinthuzott, preserve);
    let gamma = gamma_tabla(szin);
    let mut eredmeny = telitetlenitett;
    for pixel in eredmeny.pixels_mut() {
        for csatorna in &mut pixel.0 {
            if let Some(tabla) = gamma {
                *csatorna = tabla[usize::from(*csatorna)];
            }
        }
        *pixel = image::Rgb(tint_szorzas(pixel.0, szin));
    }
    Ok(eredmeny)
}

fn preserve(parameterek: &[String]) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.first() else {
        return Err(hibas_parameter("hiányzik a preserve érték"));
    };
    let ertek = nyers
        .trim()
        .parse::<f64>()
        .map_err(|_| hibas_parameter(nyers))?;
    if ertek.is_nan() {
        return Err(hibas_parameter(nyers));
    }
    if ertek == 256.0 {
        return Ok(ertek);
    }
    Ok(ertek.clamp(-1.0, 255.0))
}

fn hibas_parameter(ok: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: ok.to_owned(),
    }
}

fn rgb_hex(ertek: &str) -> Result<[u8; 3], crate::Hiba> {
    let nyers = ertek.trim();
    if nyers.is_empty() || !nyers.bytes().all(|karakter| karakter.is_ascii_hexdigit()) {
        return Err(hibas_parameter(nyers));
    }
    let mut mezo = String::with_capacity(8);
    mezo.extend(std::iter::repeat_n('0', 8_usize.saturating_sub(nyers.len())));
    mezo.push_str(&nyers[..nyers.len().min(8)]);
    let mezo = &mezo[..8];
    let csatorna = |kezdet| u8::from_str_radix(&mezo[kezdet..kezdet + 2], 16)
        .map_err(|_| hibas_parameter(nyers));
    Ok([csatorna(2)?, csatorna(4)?, csatorna(6)?])
}

pub(super) fn szinthuzas(kep: &image::RgbImage) -> image::RgbImage {
    let (szelesseg, magassag) = kep.dimensions();
    let felso_sor = magassag * 5 / 100;
    let also_sor = magassag * 95 / 100;
    let oszlopok = szelesseg * 95 / 100 - szelesseg * 5 / 100;
    let kuszob = kuszob(kep.width() as usize * kep.height() as usize);
    let mut hisztogramok = [[0_usize; 256]; 3];
    for y in felso_sor..also_sor {
        for x in 0..oszlopok {
            for (csatorna, hisztogram) in kep.get_pixel(x, y).0.iter().zip(&mut hisztogramok) {
                hisztogram[usize::from(*csatorna)] += 1;
            }
        }
    }
    let pontok = hisztogramok.map(|hisztogram| vagopontok(&hisztogram, kuszob));
    let kozos_also = pontok.iter().map(|(also, _)| *also).min().unwrap_or(0);
    let kozos_felso = pontok.iter().map(|(_, felso)| *felso).max().unwrap_or(255);
    let pontok = pontok.map(|(also, felso)| {
        (
            (also as f64 + SZINTHUZAS_KEVERES * (kozos_also as f64 - also as f64)) as u8,
            (felso as f64 + SZINTHUZAS_KEVERES * (kozos_felso as f64 - felso as f64)) as u8,
        )
    });

    let tablak = pontok.map(|(also, felso)| szinthuzo_tabla(also, felso));
    let mut eredmeny = kep.clone();
    for pixel in eredmeny.pixels_mut() {
        for (csatorna, tabla) in pixel.0.iter_mut().zip(&tablak) {
            *csatorna = tabla[usize::from(*csatorna)];
        }
    }
    eredmeny
}

fn kuszob(pixelszam: usize) -> usize {
    let egesz = pixelszam / 200;
    let maradek = pixelszam % 200;
    let kerekitetlen = match maradek.cmp(&100) {
        std::cmp::Ordering::Less => egesz,
        std::cmp::Ordering::Greater => egesz + 1,
        std::cmp::Ordering::Equal if egesz.is_multiple_of(2) => egesz,
        std::cmp::Ordering::Equal => egesz + 1,
    };
    kerekitetlen.max(1)
}

fn vagopontok(hisztogram: &[usize; 256], kuszob: usize) -> (u8, u8) {
    let mut osszeg = 0;
    let also = hisztogram.iter().position(|darab| {
        osszeg += darab;
        osszeg >= kuszob
    });
    let mut osszeg = 0;
    let felso = hisztogram.iter().rev().position(|darab| {
        osszeg += darab;
        osszeg >= kuszob
    });
    match (also, felso) {
        (Some(also), Some(felso)) => (also as u8, 255 - felso as u8),
        _ => (255, 0),
    }
}

fn szinthuzo_tabla(also: u8, felso: u8) -> [u8; 256] {
    let mut tabla = [0; 256];
    if felso <= also {
        for (ertek, kimenet) in tabla.iter_mut().enumerate() {
            *kimenet = ertek as u8;
        }
        return tabla;
    }
    let nyereseg = (255_i64 << 16) / i64::from(felso - also);
    for (ertek, kimenet) in tabla.iter_mut().enumerate() {
        let atvitel = ((ertek as i64 - i64::from(also)) * nyereseg) >> 16;
        *kimenet = atvitel.clamp(0, 255) as u8;
    }
    tabla
}

fn telitetlenites(kep: &image::RgbImage, preserve: f64) -> image::RgbImage {
    let preserve = preserve as f32;
    let preserve = preserve.trunc() as i32;
    telitetlenites_egesz(kep, preserve)
}

pub(super) fn telitetlenites_egesz(kep: &image::RgbImage, preserve: i32) -> image::RgbImage {
    if preserve == 256 {
        return kep.clone();
    }
    let suly = 256_i32.wrapping_sub(preserve);
    let mut eredmeny = kep.clone();
    for pixel in eredmeny.pixels_mut() {
        let [voros, zold, kek] = pixel.0.map(i32::from);
        let luma = (77 * voros + 151 * zold + 28 * kek) >> 8;
        *pixel = image::Rgb([
            csatorna_megorzese(voros, luma, suly),
            csatorna_megorzese(zold, luma, suly),
            csatorna_megorzese(kek, luma, suly),
        ]);
    }
    eredmeny
}

fn csatorna_megorzese(csatorna: i32, luma: i32, suly: i32) -> u8 {
    let kulonbseg = luma.wrapping_sub(csatorna);
    csatorna
        .wrapping_add(kulonbseg.wrapping_mul(suly) >> 8)
        .clamp(0, 255) as u8
}

pub(super) fn gamma_tabla(szin: [u8; 3]) -> Option<[u8; 256]> {
    let maximum = *szin.iter().max()?;
    let osszeg = szin.iter().map(|ertek| u32::from(*ertek)).sum::<u32>() * 85;
    if maximum == 0 || osszeg == 0 {
        return None;
    }
    let arany = f32::from(maximum) * 255.0 / osszeg as f32;
    let tenyezo = (arany - 1.0) * 0.5 + 1.0;
    if tenyezo == 1.0 {
        return None;
    }
    let kitevo = 1.0 / tenyezo;
    Some(std::array::from_fn(|szint| {
        ((szint as f32 / 255.0).powf(kitevo) * 255.0 + 0.5)
            .floor()
            .clamp(0.0, 255.0) as u8
    }))
}

fn tint_szorzas(pixel: [u8; 3], szin: [u8; 3]) -> [u8; 3] {
    let maximum = *szin.iter().max().unwrap_or(&0);
    if maximum == 0 {
        return [0; 3];
    }
    let skala = (65536.0 / f64::from(maximum) + 0.5).floor() as u64;
    std::array::from_fn(|index| {
        ((u64::from(pixel[index]) * u64::from(szin[index]) * skala) >> 16).min(255) as u8
    })
}

#[cfg(test)]
mod tesztek {
    use image::RgbImage;

    const BEMENET: &[u8] = include_bytes!("../../../../elvarasok/effekt/bemenet/alakzatok.png");
    const MINTA_PIXELEK: [[u8; 3]; 4] = [
        [81, 139, 204],
        [10, 20, 30],
        [255, 0, 0],
        [128, 128, 128],
    ];

    fn negypixeles_kep(pixelek: [[u8; 3]; 4]) -> RgbImage {
        RgbImage::from_fn(4, 1, |x, _| image::Rgb(pixelek[x as usize]))
    }

    fn bemenet() -> Result<RgbImage, Box<dyn std::error::Error>> {
        Ok(image::load_from_memory(BEMENET)?.to_rgb8())
    }

    fn parameterek(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    #[test]
    fn alap_szinezesi_kimenete_elter_a_bemenettol() -> Result<(), Box<dyn std::error::Error>> {
        let kep = bemenet()?;
        let eredmeny = super::alkalmaz(&kep, &parameterek(&["0"]))?;

        assert_ne!(eredmeny, kep);
        Ok(())
    }

    #[test]
    fn hianyzik_ures_vagy_nem_szamszeru_preserve_hibat_ad(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let kep = bemenet()?;

        for ertekek in [&[][..], &[""][..], &["nem-szam"][..]] {
            assert!(super::alkalmaz(&kep, &parameterek(ertekek)).is_err());
        }
        Ok(())
    }

    #[test]
    fn hianyzik_szin_eseten_az_alapertelmezett_feher_szint_hasznalja(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let kep = bemenet()?;
        let alap = super::alkalmaz(&kep, &parameterek(&["0"]))?;
        let feher = super::alkalmaz(&kep, &parameterek(&["0", "ffffff"]))?;

        assert_eq!(alap, feher);
        Ok(())
    }

    #[test]
    fn tartomanyon_kivuli_preserve_a_picasapy_hatarara_vagodik(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let kep = bemenet()?;
        let also_kivant = super::alkalmaz(&kep, &parameterek(&["-200"]))?;
        let also_hatar = super::alkalmaz(&kep, &parameterek(&["-1"]))?;
        let felso_kivant = super::alkalmaz(&kep, &parameterek(&["300"]))?;
        let felso_hatar = super::alkalmaz(&kep, &parameterek(&["255"]))?;

        assert_eq!(also_kivant, also_hatar);
        assert_eq!(felso_kivant, felso_hatar);
        Ok(())
    }

    #[test]
    fn haromszazas_preserve_a_picasapy_teljes_lanc_kimenetet_adja() {
        let kapott = crate::alkalmaz_szigoruan(
            "tint=1,300,00ff00;",
            &negypixeles_kep(MINTA_PIXELEK),
        );
        let elvart = negypixeles_kep([
            [0, 187, 0],
            [0, 69, 0],
            [0, 0, 0],
            [0, 180, 0],
        ]);

        assert_eq!(kapott, Ok(elvart));
    }

    #[test]
    fn vegtelen_preserve_255_re_vagodik_es_a_picasapy_kimenetet_adja() {
        let kapott = super::alkalmaz(
            &negypixeles_kep(MINTA_PIXELEK),
            &parameterek(&["inf"]),
        );
        let elvart = negypixeles_kep([
            [80, 137, 202],
            [9, 18, 28],
            [253, 0, 0],
            [127, 127, 127],
        ]);

        assert_eq!(kapott, Ok(elvart));
    }

    #[test]
    fn negativ_vegtelen_preserve_negativ_egyre_vagodik_es_a_picasapy_kimenetet_adja() {
        let kapott = super::alkalmaz(
            &negypixeles_kep(MINTA_PIXELEK),
            &parameterek(&["-inf"]),
        );
        let elvart = negypixeles_kep([
            [127, 126, 126],
            [17, 16, 16],
            [74, 75, 75],
            [127, 127, 127],
        ]);

        assert_eq!(kapott, Ok(elvart));
    }

    #[test]
    fn ff8040_szinnel_a_picasapy_teljes_lanc_kimenetet_adja() {
        let kapott = crate::alkalmaz_szigoruan(
            "tint=1,127.5,ff8040;",
            &negypixeles_kep(MINTA_PIXELEK),
        );
        let elvart = negypixeles_kep([
            [131, 79, 46],
            [29, 18, 10],
            [183, 31, 15],
            [152, 76, 38],
        ]);

        assert_eq!(kapott, Ok(elvart));
    }

    #[test]
    fn nan_preserve_hiba_es_a_lancban_kimarad() {
        let kep = negypixeles_kep(MINTA_PIXELEK);

        assert!(super::alkalmaz(&kep, &parameterek(&["nan"])).is_err());
        assert_eq!(crate::alkalmaz("tint=1,nan,ffffffff;", &kep), Ok(kep));
    }
}
