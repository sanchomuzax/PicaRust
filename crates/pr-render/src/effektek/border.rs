/// A PicasaPy `Border` effekt.
pub const NEV: &str = "border";
pub const LANC_NEV: &str = "Border";

const KIMENET_FORRAS_SZORZO: u64 = 128;
const KIMENET_ABSZOLUT_PLAFON: u64 = 256_000_000;
const KIMENET_NAGY_FORRAS_SZORZO: u64 = 4;
const Q_X_MEREDEK: i64 = 240;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let (szelesseg, magassag) = kep.dimensions();
    if szelesseg == 0 || magassag == 0 {
        return Ok(kep.clone());
    }

    let kulso = vastagsag(parameter(parameterek, 0, 20.0)?)?;
    let belso = vastagsag(parameter(parameterek, 1, 5.0)?)?;
    let sugar_szazalek = parameter(parameterek, 2, 0.0)?;
    let kulso_szin = szin_parameter(parameterek, 3, [0, 0, 0])?;
    let belso_szin = szin_parameter(parameterek, 4, [255, 255, 255])?;
    let felirat_szazalek = parameter(parameterek, 5, 0.0)?;

    let sugar_max = f64::from(szelesseg.min(magassag)) / 2.0;
    let sugar = kerekites_picasa(dinamikus_csuszka(sugar_szazalek, sugar_max))
        .min(szelesseg / 2)
        .min(magassag / 2);
    let felirat_max = f64::from(magassag) / 6.0;
    let felirat = dinamikus_csuszka(felirat_szazalek, felirat_max)
        .trunc()
        .clamp(0.0, f64::from(u32::MAX)) as u32;

    let keret = kulso
        .checked_add(belso)
        .ok_or_else(|| hiba("a keret vastagsága túl nagy"))?;
    let dupla_keret = keret
        .checked_mul(2)
        .ok_or_else(|| hiba("a keret vastagsága túl nagy"))?;
    let kimeneti_szelesseg = szelesseg
        .checked_add(dupla_keret)
        .ok_or_else(|| hiba("a keret kimeneti szélessége túl nagy"))?;
    let kimeneti_magassag = magassag
        .checked_add(dupla_keret)
        .and_then(|meret| meret.checked_add(felirat))
        .ok_or_else(|| hiba("a keret kimeneti magassága túl nagy"))?;
    meret_ellenorzese(kep, kimeneti_szelesseg, kimeneti_magassag)?;

    let kulso_sugar = kulso_sarok_sugar(szelesseg, magassag, belso, sugar);
    let mut kimenet = image::RgbImage::from_pixel(
        kimeneti_szelesseg,
        kimeneti_magassag,
        image::Rgb(kulso_szin),
    );
    if belso > 0 {
        for y in kulso..kulso + magassag + 2 * belso {
            for x in kulso..kulso + szelesseg + 2 * belso {
                kimenet.put_pixel(x, y, image::Rgb(belso_szin));
            }
        }
    }

    if kulso_sugar > 0 {
        let racs = q_racs(kulso_sugar);
        let sugar_negyzetes = i64::from(kulso_sugar);
        let belso_negyzet = 256 * sugar_negyzetes * sugar_negyzetes
            - 256 * sugar_negyzetes
            + 64;
        let kulso_negyzet = 256 * sugar_negyzetes * sugar_negyzetes
            + 256 * sugar_negyzetes
            + 64;
        let racs_meret = kulso_sugar * 2;
        let jobb = kulso + szelesseg + 2 * belso - kulso_sugar;
        let also = kulso + magassag + 2 * belso - kulso_sugar;
        for (cel_y, racs_y) in [(kulso, 0), (also, kulso_sugar)] {
            for (cel_x, racs_x) in [(kulso, 0), (jobb, kulso_sugar)] {
                for y in 0..kulso_sugar {
                    for x in 0..kulso_sugar {
                        let racs_index = ((racs_y + y) * racs_meret + racs_x + x) as usize;
                        let fedes = sarok_fedes(racs[racs_index], belso_negyzet, kulso_negyzet);
                        let pixel = kever_rgb_fedessel(kulso_szin, belso_szin, fedes);
                        kimenet.put_pixel(cel_x + x, cel_y + y, image::Rgb(pixel));
                    }
                }
            }
        }
    }

    if sugar == 0 {
        kep_masolasa(kep, &mut kimenet, keret);
        return Ok(kimenet);
    }

    let racs = q_racs(sugar);
    let racs_meret = sugar * 2;
    let sugar_i64 = i64::from(sugar);
    let forras_belso_negyzet = 256 * (sugar_i64 - 1) * (sugar_i64 - 1);
    let forras_kulso_negyzet = 256 * sugar_i64 * sugar_i64;
    let s = sugar as usize;
    let mut sarokcelfoltok = Vec::with_capacity(4);
    let sarkok = [
        (keret, keret, 0, 0, 0, 0),
        (keret + szelesseg - sugar, keret, szelesseg - sugar, 0, sugar, 0),
        (keret, keret + magassag - sugar, 0, magassag - sugar, 0, sugar),
        (
            keret + szelesseg - sugar,
            keret + magassag - sugar,
            szelesseg - sugar,
            magassag - sugar,
            sugar,
            sugar,
        ),
    ];
    for (cel_x, cel_y, _, _, _, _) in sarkok {
        let mut cel_folt = Vec::with_capacity(s * s);
        for y in 0..sugar {
            for x in 0..sugar {
                cel_folt.push(*kimenet.get_pixel(cel_x + x, cel_y + y));
            }
        }
        sarokcelfoltok.push(cel_folt);
    }

    kep_masolasa(kep, &mut kimenet, keret);
    for (sarok, (cel_x, cel_y, forras_x, forras_y, racs_x, racs_y)) in
        sarkok.into_iter().enumerate()
    {
        for y in 0..sugar {
            for x in 0..sugar {
                let racs_index = ((racs_y + y) * racs_meret + racs_x + x) as usize;
                let fedes = sarok_fedes(
                    racs[racs_index],
                    forras_belso_negyzet,
                    forras_kulso_negyzet,
                );
                let cel = sarokcelfoltok[sarok][(y as usize) * s + x as usize].0;
                let forras = kep.get_pixel(forras_x + x, forras_y + y).0;
                let alfa = (255 * u32::from(fedes)) >> 8;
                let pixel = std::array::from_fn(|csatorna| {
                    ((u32::from(cel[csatorna]) * (255 - alfa)
                        + u32::from(forras[csatorna]) * alfa)
                        / 255) as u8
                });
                kimenet.put_pixel(cel_x + x, cel_y + y, image::Rgb(pixel));
            }
        }
    }
    Ok(kimenet)
}

fn kep_masolasa(
    kep: &image::RgbImage,
    kimenet: &mut image::RgbImage,
    eltolas: u32,
) {
    for (x, y, pixel) in kep.enumerate_pixels() {
        kimenet.put_pixel(x + eltolas, y + eltolas, *pixel);
    }
}

fn parameter(
    parameterek: &[String],
    index: usize,
    alap: f64,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let ertek = nyers
        .trim()
        .parse::<f64>()
        .map_err(|_| hiba(nyers))?;
    Ok(if ertek.is_finite() { ertek } else { alap })
}

fn szin_parameter(
    parameterek: &[String],
    index: usize,
    alap: [u8; 3],
) -> Result<[u8; 3], crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let szoveg = nyers.trim();
    if szoveg.is_empty() || !szoveg.bytes().all(|bajt| bajt.is_ascii_hexdigit()) {
        return Err(hiba(nyers));
    }
    let forras = szoveg.as_bytes();
    let hossz = forras.len().min(8);
    let mut mezo = [b'0'; 8];
    mezo[8 - hossz..].copy_from_slice(&forras[..hossz]);
    Ok([
        hex_bajt(mezo[2], mezo[3]),
        hex_bajt(mezo[4], mezo[5]),
        hex_bajt(mezo[6], mezo[7]),
    ])
}

fn hex_bajt(elso: u8, masodik: u8) -> u8 {
    let nibble = |bajt: u8| match bajt {
        b'0'..=b'9' => bajt - b'0',
        b'a'..=b'f' => bajt - b'a' + 10,
        b'A'..=b'F' => bajt - b'A' + 10,
        _ => 0,
    };
    (nibble(elso) << 4) | nibble(masodik)
}

fn vastagsag(ertek: f64) -> Result<u32, crate::Hiba> {
    let csonkitott = ertek.trunc();
    if csonkitott <= 0.0 {
        return Ok(0);
    }
    if csonkitott > f64::from(u32::MAX) {
        return Err(hiba("a keret vastagsága túl nagy"));
    }
    Ok(csonkitott as u32)
}

fn dinamikus_csuszka(szazalek: f64, maximum: f64) -> f64 {
    let t = szazalek.clamp(0.0, 100.0);
    let also = 0.0_f32;
    let felso = maximum as f32;
    f64::from(also) + (f64::from(felso) - f64::from(also)) * t / 100.0
}

fn kerekites_picasa(ertek: f64) -> u32 {
    ertek
        .round_ties_even()
        .clamp(0.0, f64::from(u32::MAX)) as u32
}

fn kulso_sarok_sugar(szelesseg: u32, magassag: u32, belso: u32, sugar: u32) -> u32 {
    if belso == 0 {
        return 0;
    }
    let belso_szelesseg = szelesseg.saturating_add(2 * belso);
    let belso_magassag = magassag.saturating_add(2 * belso);
    if sugar == 0 {
        return 1.min(belso_szelesseg / 2).min(belso_magassag / 2);
    }
    sugar
        .saturating_add(belso)
        .saturating_add(1)
        .min(belso_szelesseg / 2)
        .min(belso_magassag / 2)
}

fn q_racs(sugar: u32) -> Vec<i64> {
    let racsmeret = sugar * 2;
    let mut racs = Vec::with_capacity((racsmeret as usize) * (racsmeret as usize));
    for y in 0..racsmeret {
        for x in 0..racsmeret {
            let dx = i64::from(x) - i64::from(sugar) + 1;
            let dy = i64::from(y) - i64::from(sugar) + 1;
            racs.push(256 * (dx * dx + dy * dy) - Q_X_MEREDEK * i64::from(x));
        }
    }
    racs
}

fn sarok_fedes(q: i64, belso_negyzet: i64, kulso_negyzet: i64) -> u16 {
    if q <= belso_negyzet {
        return 256;
    }
    if q >= kulso_negyzet {
        return 0;
    }
    let skala = (1_i64 << 24) / (kulso_negyzet - belso_negyzet);
    (((kulso_negyzet - q) * skala) >> 16) as u16
}

fn kever_rgb_fedessel(kulso: [u8; 3], belso: [u8; 3], fedes: u16) -> [u8; 3] {
    if fedes == 0 {
        return kulso;
    }
    if fedes >= 256 {
        return belso;
    }
    let fedes = u32::from(fedes);
    let alfa = (255 * fedes) >> 8;
    std::array::from_fn(|csatorna| {
        (((u32::from(kulso[csatorna]) * (255 - alfa)) >> 8)
            + ((u32::from(belso[csatorna]) * fedes) >> 8))
            .min(255) as u8
    })
}

fn meret_ellenorzese(
    kep: &image::RgbImage,
    szelesseg: u32,
    magassag: u32,
) -> Result<(), crate::Hiba> {
    let forras = u64::from(kep.width()) * u64::from(kep.height());
    let kimenet = u64::from(szelesseg) * u64::from(magassag);
    let plafon = forras
        .saturating_mul(KIMENET_FORRAS_SZORZO)
        .min(KIMENET_ABSZOLUT_PLAFON.max(forras.saturating_mul(KIMENET_NAGY_FORRAS_SZORZO)));
    if kimenet > plafon || kimenet.saturating_mul(3) > isize::MAX as u64 {
        return Err(hiba("a keret kimenete túllépi a biztonságos méretet"));
    }
    Ok(())
}

fn hiba(ok: impl Into<String>) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: ok.into(),
    }
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, parameter, szin_parameter};
    use crate::{alkalmaz as alkalmaz_lancban, Hiba};

    // Előállító parancs a PicasaPy teljes láncával:
    // ```text
    // mkdir -p .tmp/picasapy-0740144f
    // git -C "$PICAPY_SRC" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 | tar -x -C .tmp/picasapy-0740144f
    // PYTHONPATH=.tmp/picasapy-0740144f/src python3 - <<'PY'
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // esetek = [("odd_default",9,7,"Border=1;",20,5,0,0),
    //           ("even_rounded_caption",8,6,"Border=1,4,3,75,00ff0000,000000ff,100;",4,3,75,100),
    //           ("odd_rounded",9,13,"Border=1,3.9,2.8,80,0000ff,00ff00,100;",3,2,80,100),
    //           ("thin1xN",1,7,"Border=1,2,1,100,ff0000,00ff00,0;",2,1,100,0),
    //           ("negative_and_clamped",7,13,"Border=1,-2,1,150,ff0000,ff00,100;",0,1,100,100),
    //           ("nondefault_thickness",40,30,"Border=1,60,52.5,0,00000000,00ffffff,0;",60,52,0,0)]
    // for nev,w,h,lanc,kulso,belso,sarok_szazalek,felirat_szazalek in esetek:
    //     kep=np.empty((h,w,3),dtype=np.uint8)
    //     for y in range(h):
    //         for x in range(w): kep[y,x]=[(67*x+29*y+11)%256,(17*x+83*y+37)%256,(113*x+41*y+73)%256]
    //     eredmeny=apply_filters(kep,parse_filters(lanc)); assert not eredmeny.skipped
    //     oh,ow=eredmeny.image.shape[:2]
    //     sugar=min(round(min(w,h)/2*min(100,max(0,sarok_szazalek))/100),w//2,h//2)
    //     kulso_sugar=0 if belso==0 else (min(1,(w+2*belso)//2,(h+2*belso)//2) if sugar==0 else min(sugar+belso+1,(w+2*belso)//2,(h+2*belso)//2))
    //     keret=kulso+belso
    //     pontok={(0,0),(ow-1,0),(0,oh-1),(ow-1,oh-1),(ow//2,0),(0,oh//2),(ow//2,oh//2),(ow//2,oh-1),(ow-1,oh//2),(kulso,kulso),(kulso+max(0,kulso_sugar//2),kulso+max(0,kulso_sugar//2)),(kulso+max(0,kulso_sugar-1),kulso+max(0,kulso_sugar-1)),(keret-1,keret-1),(keret,keret),(keret+1,keret+1),(keret+w//2,keret+h//2),(keret+w-1,keret+h-1),(keret+w-1,keret),(keret,keret+h-1),(keret+w//2,keret-1),(keret+w//2,keret+h),(ow-kulso-1,kulso),(ow-kulso-1,oh-kulso-1),(keret+sugar-1,keret+sugar-1)}
    //     pontok=sorted((x,y) for x,y in pontok if 0<=x<ow and 0<=y<oh)
    //     print(f"@{nev}|{w}|{h}|{lanc}|{ow}|{oh}")
    //     print(" "+";".join(f"{x},{y},{eredmeny.image[y,x,0]:02x}{eredmeny.image[y,x,1]:02x}{eredmeny.image[y,x,2]:02x}" for x,y in pontok))
    // PY
    // ```
    const PICASAPY_ELVARASOK: &str = r#"
@odd_default|9|7|Border=1;|59|57
 0,0,000000;0,28,000000;0,56,000000;20,20,ffffff;24,24,ffffff;25,25,0b2549;25,31,b9173f;26,26,6b89e3;29,0,000000;29,24,ffffff;29,28,6e6288;29,32,ffffff;29,56,000000;33,25,23add1;33,31,d19fc7;38,20,ffffff;38,36,979797;58,0,000000;58,28,000000;58,56,000000
@even_rounded_caption|8|6|Border=1,4,3,75,00ff0000,000000ff,100;|22|21
 0,0,ff0000;0,10,ff0000;0,20,ff0000;4,4,ff0000;6,6,0000ff;7,7,071886;7,12,0000ff;8,8,6b89e3;9,9,cbed7d;11,0,ff0000;11,6,0000ff;11,10,6e6288;11,13,0000ff;11,20,ff0000;14,7,865d9f;14,12,0000ff;17,4,ff0000;17,16,ff0000;21,0,ff0000;21,10,ff0000;21,20,ff0000
@odd_rounded|9|13|Border=1,3.9,2.8,80,0000ff,00ff00,100;|19|25
 0,0,0000ff;0,12,0000ff;0,24,0000ff;3,3,0000ff;4,4,00ed11;5,5,00ff00;5,17,00ff00;6,6,6b89e3;8,8,2b5117;9,0,0000ff;9,4,00ff00;9,11,c55b03;9,12,e2ae2c;9,18,00ff00;9,24,0000ff;13,5,00ff00;13,17,00ff00;15,3,0000ff;15,21,0000ff;18,0,0000ff;18,12,0000ff;18,24,0000ff
@thin1xN|1|7|Border=1,2,1,100,ff0000,00ff00,0;|7|13
 0,0,ff0000;0,6,ff0000;0,12,ff0000;2,2,00ff00;3,0,ff0000;3,2,00ff00;3,3,0b2549;3,6,621ec4;3,9,b9173f;3,10,00ff00;3,12,ff0000;4,2,00ff00;4,4,00ff00;4,10,679700;6,0,ff0000;6,6,ff0000;6,12,ff0000
@negative_and_clamped|7|13|Border=1,-2,1,150,ff0000,ff00,100;|9|17
 0,0,b74700;0,8,00ff00;0,16,ff0000;1,1,02d40e;1,13,00ff00;2,2,6b89e3;3,3,cbed7d;4,0,00ff00;4,7,824a92;4,8,9f9dbb;4,14,00ff00;4,16,ff0000;7,1,14ef1f;7,13,03fb00;8,0,c53900;8,8,00ff00;8,16,ff0000
@nondefault_thickness|40|30|Border=1,60,52.5,0,00000000,00ffffff,0;|264|254
 0,0,000000;0,127,000000;0,253,000000;60,60,ffffff;111,111,ffffff;112,112,0b2549;112,141,548cee;113,113,6b89e3;132,0,000000;132,111,ffffff;132,127,fa5684;132,142,ffffff;132,253,000000;151,112,40bc80;151,141,892325;203,60,ffffff;203,193,979797;263,0,000000;263,127,000000;263,253,000000
"#;

    fn bemeneti_kep(szelesseg: u32, magassag: u32) -> image::RgbImage {
        image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
            image::Rgb([
                ((67 * x + 29 * y + 11) % 256) as u8,
                ((17 * x + 83 * y + 37) % 256) as u8,
                ((113 * x + 41 * y + 73) % 256) as u8,
            ])
        })
    }

    fn hex_pixel(hex: &str) -> [u8; 3] {
        std::array::from_fn(|index| {
            u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).unwrap_or(0)
        })
    }

    #[test]
    fn picasapy_teljes_lancabol_mert_pixelek_egyeznek() {
        let sorok: Vec<_> = PICASAPY_ELVARASOK.trim().lines().collect();
        for index in (0..sorok.len()).step_by(2) {
            if index + 1 >= sorok.len() {
                continue;
            }
            let mezok: Vec<_> = sorok[index].trim().trim_start_matches('@').split('|').collect();
            let nev = mezok[0];
            let szelesseg = mezok[1].parse::<u32>().unwrap_or(u32::MAX);
            let magassag = mezok[2].parse::<u32>().unwrap_or(u32::MAX);
            let kimeneti_szelesseg = mezok[4].parse::<u32>().unwrap_or(u32::MAX);
            let kimeneti_magassag = mezok[5].parse::<u32>().unwrap_or(u32::MAX);
            let kep = bemeneti_kep(szelesseg, magassag);
            let eredmeny = crate::alkalmaz_szigoruan(mezok[3], &kep);
            assert!(eredmeny.is_ok(), "{nev}: {eredmeny:?}");
            let eredmeny = eredmeny.unwrap_or_else(|_| image::RgbImage::new(0, 0));

            assert_eq!(
                eredmeny.dimensions(),
                (kimeneti_szelesseg, kimeneti_magassag),
                "{nev}: PicasaPy kimeneti méret"
            );
            for minta in sorok[index + 1].trim().split(';') {
                let mut mezok = minta.split(',');
                let x = mezok.next().unwrap_or("").parse::<u32>().unwrap_or(u32::MAX);
                let y = mezok.next().unwrap_or("").parse::<u32>().unwrap_or(u32::MAX);
                let vart = hex_pixel(mezok.next().unwrap_or(""));
                assert_eq!(eredmeny.get_pixel(x, y).0, vart, "{nev}: eltérő pixel ({x}, {y})");
            }
        }
    }

    #[test]
    fn hianyzo_parameterek_az_alaperteket_hasznaljak() {
        let kep = bemeneti_kep(9, 7);
        let alap = alkalmaz(&kep, &[]);
        assert!(alap.is_ok(), "{alap:?}");
        let alap = alap.unwrap_or_else(|_| image::RgbImage::new(0, 0));
        let explicit: Vec<String> = ["20", "5", "0", "000000", "ffffff", "0"]
            .into_iter()
            .map(str::to_owned)
            .collect();

        assert_eq!(alkalmaz(&kep, &explicit), Ok(alap));
    }

    #[test]
    fn ures_es_nem_szamszeru_mezok_hibat_adnak_es_a_lanc_kihagyja_a_border_lepest() {
        let kep = bemeneti_kep(9, 7);
        let ures = vec![String::new()];
        let nem_szam = vec!["húsz".to_owned()];

        assert_eq!(
            parameter(&ures, 0, 20.0),
            Err(Hiba::HibasParameter {
                effekt: "border".to_owned(),
                ok: String::new(),
            })
        );
        assert!(matches!(parameter(&nem_szam, 0, 20.0), Err(Hiba::HibasParameter { .. })));
        assert_eq!(alkalmaz_lancban("Border=1,;", &kep), Ok(kep.clone()));
        assert_eq!(alkalmaz_lancban("Border=1,nem;", &kep), Ok(kep.clone()));
        assert_eq!(
            alkalmaz_lancban("Border=1,20,5,0,hibas,ffffff,0;", &kep),
            Ok(kep.clone())
        );
    }

    #[test]
    fn ures_vagy_hibas_szinszoveg_hibat_ad() {
        let ures = vec![String::new()];
        let hibas = vec!["gg0000".to_owned()];

        assert!(matches!(
            szin_parameter(&ures, 0, [0, 0, 0]),
            Err(Hiba::HibasParameter { .. })
        ));
        assert!(matches!(
            szin_parameter(&hibas, 0, [0, 0, 0]),
            Err(Hiba::HibasParameter { .. })
        ));
    }

    #[test]
    fn nem_veges_szamnal_az_alapertek_marad_ervenyes() {
        let kep = bemeneti_kep(9, 7);
        let alap = alkalmaz(&kep, &[]);
        assert!(alap.is_ok(), "{alap:?}");
        let alap = alap.unwrap_or_else(|_| image::RgbImage::new(0, 0));
        for ertek in ["nan", "inf", "-inf", "1e999"] {
            let parameterek = vec![ertek.to_owned()];
            assert_eq!(alkalmaz(&kep, &parameterek), Ok(alap.clone()), "{ertek}");
        }
    }

    #[test]
    fn reszleges_border_parameternel_a_picarust_lancszabaly_elvagja_a_lancot() {
        let kep = bemeneti_kep(9, 7);
        let ertelmezett = crate::lanc::ertelmez("Border=1,20,5;Invert=1;");

        assert!(ertelmezett.lepesek.is_empty());
        assert!(ertelmezett.elvagva.is_some());
        assert_eq!(alkalmaz_lancban("Border=1,20,5;Invert=1;", &kep), Ok(kep));
    }

    #[test]
    fn nagyon_nagy_vastagsag_kimenetet_nem_foglal_es_a_lanc_kihagyja() {
        let kep = bemeneti_kep(9, 7);
        let parameterek = vec!["1e300".to_owned()];

        assert!(matches!(
            alkalmaz(&kep, &parameterek),
            Err(Hiba::HibasParameter { .. })
        ));
        assert_eq!(
            alkalmaz_lancban("Border=1,1e300;", &kep),
            Ok(kep)
        );
    }
    #[test]
    fn a_keret_a_tizenot_mert_nativ_mmx_esettel_bajtra_egyezik() {
        // Esetenként: név, szélesség, magasság, sugár, belső és külső
        // vastagság, külső és belső szín, forrás, várt ellenőrzőösszeg.
        // A forrás kötőjel esetén egyszínű (32, 64, 96), különben képpontonként
        // hat hexajegy. A várt érték a futtatott PicasaPy draw_border
        // kimenetének FNV-1a ellenőrzőösszege, ugyanazzal a bemenettel.
        const ESETEK: &str = "\
c1|5|5|2|1|1|c86432|0adc5a|-|0a9b370ab0b712ab
c2|7|7|3|1|2|1e8cdc|faf014|-|bce6b2bd66f70de7
c3|4|6|1|2|1|000000|ff00ff|-|51594434d1c27d80
c4|9|8|4|1|1|0cc863|f01e3c|-|e0f65bc7cb76ed1d
c5|6|10|3|3|2|4d2196|05c878|-|e19007f87deb4d65
e1|3|3|1|1|1|2828c8|c8fa0a|-|98014fb44867c6b1
e2|12|4|2|2|3|fa0a78|1e1e1e|-|39d420fa0e13a022
e3|10|9|3|0|2|5ab43c|f014c8|-|0b87820fc10d9e93
r0a|3|2|0|1|2|ff0000|0000ff|-|71d32e6c39a3c58f
r0b|5|7|0|3|1|1e8cdc|faf014|-|b5f2b277f85c577c
r0c|4|3|0|0|2|0cc863|f01e3c|-|a731f9d366c9eaf9
r0d|2|2|0|1|1|000000|ff00ff|-|c0094fa9434e1255
r0e|3|2|0|1|2|c86432|0adc5a|-|3d87ca9c3d097dd5
p1|5|5|2|1|1|c86432|0adc5a|bb3e730a44a6c66c02ff7b9ee93a0228233ff6e0ba89ff91644f120594eafb928e80d58280b5739726ec7754268b56a89729279b55fa2ed7a551abd35690d2057ab8c5194e58035774dabd|9b7588042ea2ae86
p2|7|6|3|2|1|1e8cdc|faf014|bb3e730a44a6c66c02ff7b9ee93a0228233ff6e0ba89ff91644f120594eafb928e80d58280b5739726ec7754268b56a89729279b55fa2ed7a551abd35690d2057ab8c5194e58035774dabd7c2d95eb8e671c74c008ab062ca79cb39e5410821c1687d1365775dcd842bd8ea19c2226c03ad7ed93ce525f1b029e45cedc24|7e95f06544f9192d";
        for sor in ESETEK.lines() {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 10, "hibás eset: {sor}");
            let szam = |index: usize| mezok[index].parse::<u32>().unwrap_or(u32::MAX);
            let (szelesseg, magassag, sugar) = (szam(1), szam(2), szam(3));
            let (belso, kulso) = (szam(4), szam(5));
            let mut kep = image::RgbImage::from_pixel(szelesseg, magassag, image::Rgb([32, 64, 96]));
            if mezok[8] != "-" {
                for (index, pixel) in kep.pixels_mut().enumerate() {
                    *pixel = image::Rgb(hex_pixel(&mezok[8][index * 6..index * 6 + 6]));
                }
            }
            let szazalek = 200.0 * f64::from(sugar) / f64::from(szelesseg.min(magassag));
            let parameterek: Vec<String> = [
                kulso.to_string(),
                belso.to_string(),
                szazalek.to_string(),
                mezok[6].to_owned(),
                mezok[7].to_owned(),
                "0".to_owned(),
            ]
            .into_iter()
            .collect();
            let futas = alkalmaz(&kep, &parameterek);
            assert!(futas.is_ok(), "{}: {futas:?}", mezok[0]);
            let kimenet = futas.unwrap_or_else(|_| image::RgbImage::new(0, 0));
            assert_eq!(
                kimenet.dimensions(),
                (szelesseg + 2 * (kulso + belso), magassag + 2 * (kulso + belso)),
                "{}: kimeneti méret",
                mezok[0]
            );
            let ellenorzo = kimenet.as_raw().iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, &bajt| {
                (h ^ u64::from(bajt)).wrapping_mul(0x0100_0000_01b3)
            });
            assert_eq!(format!("{ellenorzo:016x}"), mezok[9], "{}: képpontok", mezok[0]);
        }
    }

}
