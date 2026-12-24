//! A Retusálás maradék esetei a futtatott PicasaPy kimenetéhez (#740):
//! nagy ecset (100, 300, 600 képpont) valódi fotón futásidővel, a teljes
//! fotós foltterület pixelpontos összevetése, forrásszéli ecset, nagy ecset
//! az oldalak közepén, két képpont széles befoglaló, hármas és négyes
//! sugár. A várt értékeket és a fotót a
//! `referencia/picasapy-retouch/maradek_merese.py` állítja elő.

use image::{Rgb, RgbImage};
use std::io::Write;
use std::time::Instant;

const VART: &str = include_str!("../../pr-app/referencia/picasapy-retouch/maradek_vart.txt");
const FOTO: &[u8] = include_bytes!("../../pr-app/referencia/picasapy-retouch/foto_400x300.png");
const NAGYITAS: u32 = 4;

fn minta_kep() -> RgbImage {
    fn tri(i: u32, p: u32) -> i32 {
        ((i % p) as i32 - (p / 2) as i32).abs()
    }
    RgbImage::from_fn(96, 72, |x, y| {
        let sakk = (((x / 2 + y / 2) % 2) * 12) as i32 - 6;
        Rgb([
            (70 + 2 * tri(x, 28) + tri(y, 20) + sakk) as u8,
            (180 - 2 * tri(y, 24) - tri(x, 32) + sakk) as u8,
            (60 + 2 * tri(x + y, 26) - sakk) as u8,
        ])
    })
}

// A mérő programmal azonos, egész számos kétirányú nagyítás.
fn nagyitas(kicsi: &RgbImage) -> RgbImage {
    let (szel, mag) = kicsi.dimensions();
    RgbImage::from_fn(szel * NAGYITAS, mag * NAGYITAS, |x, y| {
        let (x0, y0) = (x / NAGYITAS, y / NAGYITAS);
        let (x1, y1) = ((x0 + 1).min(szel - 1), (y0 + 1).min(mag - 1));
        let (fx, fy) = (x % NAGYITAS, y % NAGYITAS);
        let sulyok = [
            ((NAGYITAS - fx) * (NAGYITAS - fy), x0, y0),
            (fx * (NAGYITAS - fy), x1, y0),
            ((NAGYITAS - fx) * fy, x0, y1),
            (fx * fy, x1, y1),
        ];
        Rgb([0, 1, 2].map(|csatorna| {
            let osszeg: u32 = sulyok
                .iter()
                .map(|&(suly, px, py)| suly * u32::from(kicsi.get_pixel(px, py).0[csatorna]))
                .sum();
            ((osszeg + NAGYITAS * NAGYITAS / 2) / (NAGYITAS * NAGYITAS)) as u8
        }))
    })
}

struct Eset<'a> {
    foto: bool,
    nev: &'a str,
    folt: &'a str,
    doboz: [u32; 4],
    lepes: usize,
    hatar: u8,
    vart: Vec<u8>,
}

fn foto_vart(nev: &str) -> Option<Vec<&'static [u8]>> {
    Some(match nev {
        "foto_r100" => vec![include_bytes!(
            "../../pr-app/referencia/picasapy-retouch/foto_r100_picasapy.png"
        )],
        "foto_r300" => vec![include_bytes!(
            "../../pr-app/referencia/picasapy-retouch/foto_r300_picasapy.png"
        )],
        "foto_r600" => vec![
            include_bytes!("../../pr-app/referencia/picasapy-retouch/foto_r600_0_picasapy.png"),
            include_bytes!("../../pr-app/referencia/picasapy-retouch/foto_r600_1_picasapy.png"),
        ],
        "foto_r300_jobb_szel" => vec![include_bytes!(
            "../../pr-app/referencia/picasapy-retouch/foto_r300_jobb_szel_picasapy.png"
        )],
        "foto_r100_forras_szel" => vec![include_bytes!(
            "../../pr-app/referencia/picasapy-retouch/foto_r100_forras_szel_picasapy.png"
        )],
        "foto_r300_forras_szel" => vec![include_bytes!(
            "../../pr-app/referencia/picasapy-retouch/foto_r300_forras_szel_picasapy.png"
        )],
        _ => return None,
    })
}

fn beolvas(sor: &str) -> Option<Eset<'_>> {
    let mut mezok = sor.split(' ');
    let foto = mezok.next()? == "foto";
    let nev = mezok.next()?;
    let folt = mezok.next()?;
    let mut doboz = [0; 4];
    for ertek in &mut doboz {
        *ertek = mezok.next()?.parse().ok()?;
    }
    let lepes = mezok.next()?.parse().ok()?;
    let hatar = mezok.next()?.parse().ok()?;
    let hexa = mezok.next()?;
    let vart = if foto {
        if hexa != "png" && hexa != "png2" {
            return None;
        }
        Vec::new()
    } else {
        (0..hexa.len() / 2)
            .map(|i| u8::from_str_radix(&hexa[2 * i..2 * i + 2], 16).ok())
            .collect::<Option<Vec<u8>>>()?
    };
    Some(Eset {
        foto,
        nev,
        folt,
        doboz,
        lepes,
        hatar,
        vart,
    })
}

// Egy eset mérése: a hibák szövege, üres lista, ha minden rendben.
fn merd(eset: &Eset<'_>, kep: &RgbImage) -> Result<Vec<String>, String> {
    let lanc = format!("retouch=2,{};", eset.folt);
    let kezdet = Instant::now();
    let eredmeny = crate::alkalmaz(&lanc, kep).map_err(|hiba| format!("{hiba:?}"))?;
    let ido = kezdet.elapsed().as_secs_f64();
    let [x0, y0, x1, y1] = eset.doboz;
    let vart_kep = if eset.foto {
        let pngk = foto_vart(eset.nev)
            .ok_or_else(|| format!("{}: hiányzó PicasaPy-fotóreferencia", eset.nev))?;
        let mut vart = Vec::new();
        for png in pngk {
            vart.extend(
                image::load_from_memory(png)
                    .map_err(|hiba| format!("{}: hibás PicasaPy-fotóreferencia: {hiba}", eset.nev))?
                    .to_rgb8()
                    .into_raw(),
            );
        }
        vart
    } else {
        eset.vart.clone()
    };
    let mut vart = vart_kep.iter();
    let (mut legnagyobb, mut osszeg, mut darab) = (0_u8, 0_u64, 0_u64);
    for y in (y0..=y1).step_by(eset.lepes) {
        for x in (x0..=x1).step_by(eset.lepes) {
            for csatorna in 0..3 {
                let &elvart = vart.next().ok_or("rövid várt adat")?;
                let elteres = eredmeny.get_pixel(x, y).0[csatorna].abs_diff(elvart);
                legnagyobb = legnagyobb.max(elteres);
                osszeg += u64::from(elteres);
                darab += 1;
            }
        }
    }
    let mut hibak = Vec::new();
    if vart.next().is_some() {
        hibak.push(format!("{}: a minták száma nem egyezik", eset.nev));
    }
    let kivul = eredmeny
        .enumerate_pixels()
        .zip(kep.pixels())
        .filter(|((x, y, uj), regi)| {
            *uj != *regi && !((x0..=x1).contains(x) && (y0..=y1).contains(y))
        })
        .count();
    let atlag = osszeg as f64 / darab.max(1) as f64;
    // Közvetlenül a kimenetre: a futásidő zöld próbánál is látszik.
    writeln!(
        std::io::stdout(),
        "{}: legnagyobb eltérés {legnagyobb}, átlag {atlag:.4}, futásidő {ido:.2} s",
        eset.nev
    )
    .map_err(|hiba| hiba.to_string())?;
    if legnagyobb > eset.hatar {
        hibak.push(format!(
            "{}: legnagyobb eltérés {legnagyobb} (határ {}), átlag {atlag:.4}",
            eset.nev, eset.hatar
        ));
    }
    if kivul != 0 {
        hibak.push(format!(
            "{}: a befoglalón kívül {kivul} változott",
            eset.nev
        ));
    }
    Ok(hibak)
}

fn futtat(fotok: bool) -> Result<(), String> {
    let kep = if fotok {
        let kicsi = image::load_from_memory(FOTO).map_err(|hiba| hiba.to_string())?;
        nagyitas(&kicsi.to_rgb8())
    } else {
        minta_kep()
    };
    let mut hibak = Vec::new();
    let mut futott = 0;
    for sor in VART.lines() {
        let eset = beolvas(sor).ok_or_else(|| "hibás mérési sor".to_owned())?;
        if eset.foto == fotok {
            hibak.extend(merd(&eset, &kep)?);
            futott += 1;
        }
    }
    let minimum = if fotok { 6 } else { 8 };
    assert!(
        futott >= minimum,
        "kevés eset: {futott}, elvárt legalább {minimum}"
    );
    assert!(hibak.is_empty(), "{}", hibak.join("\n"));
    Ok(())
}

#[test]
fn a_nagy_ecset_valodi_foton_a_picasapy_kimenetehez_kozeli() -> Result<(), String> {
    futtat(true)
}

#[test]
fn a_szel_a_keskeny_folt_es_a_kis_sugar_a_picasapy_kimenetet_adja() -> Result<(), String> {
    futtat(false)
}
