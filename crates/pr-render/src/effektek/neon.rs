/// A PicasaPy `Neon` képpontonkénti és élkiemelő csővezetéke.
pub const NEV: &str = "neon";
pub const LANC_NEV: &str = "Neon";

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let fade = szam_parameter(parameterek, 0, 0.0)?.clamp(0.0, 100.0);
    let szin = szin_parameter(parameterek, 1, [255, 0, 0])?;
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let el = eldetektalas_b(kep);
    let szinezett = szinezett_el(&el, szin);
    Ok(keveres(kep, &szinezett, fade))
}

fn szam_parameter(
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
        .map_err(|_| hibas_parameter(nyers))?;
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
        return Err(hibas_parameter(nyers));
    }

    let bajtok = szoveg.as_bytes();
    let hossz = bajtok.len().min(8);
    let mut mezo = [b'0'; 8];
    mezo[8 - hossz..].copy_from_slice(&bajtok[..hossz]);
    Ok([
        hex_bajt(mezo[2], mezo[3]),
        hex_bajt(mezo[4], mezo[5]),
        hex_bajt(mezo[6], mezo[7]),
    ])
}

pub(super) fn hex_bajt(felso: u8, also: u8) -> u8 {
    hex_jegy(felso) * 16 + hex_jegy(also)
}

fn hex_jegy(jegy: u8) -> u8 {
    match jegy {
        b'0'..=b'9' => jegy - b'0',
        b'a'..=b'f' => jegy - b'a' + 10,
        b'A'..=b'F' => jegy - b'A' + 10,
        _ => 0,
    }
}

fn hibas_parameter(ok: impl Into<String>) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: ok.into(),
    }
}

fn eldetektalas_b(kep: &image::RgbImage) -> image::RgbImage {
    let elmosott = nativ_elmosas(kep);
    let elokeszitett = kontraszt_otven(&elmosott);
    let fuggoleges = sobel_gorbe(&elokeszitett, true);
    let vizszintes = sobel_gorbe(&elokeszitett, false);
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let f = fuggoleges.get_pixel(x, y).0;
        let v = vizszintes.get_pixel(x, y).0;
        image::Rgb(std::array::from_fn(|index| {
            (u16::from(f[index]) * u16::from(v[index]) / 255) as u8
        }))
    })
}

fn nativ_elmosas(kep: &image::RgbImage) -> image::RgbImage {
    let mut eredmeny = kep.clone();
    for _ in 0..2 {
        if eredmeny.width() >= 2 {
            let sugar = (eredmeny.width() as f32 * 0.5).min(2.0);
            if sugar > 1.0 {
                eredmeny = elmoso_menet(&eredmeny, true, egyutthatok(sugar));
            }
        }
    }
    for _ in 0..2 {
        if eredmeny.height() >= 2 {
            let sugar = (eredmeny.height() as f32 * 0.5).min(2.0);
            if sugar > 1.0 {
                eredmeny = elmoso_menet(&eredmeny, false, egyutthatok(sugar));
            }
        }
    }
    eredmeny
}

fn egyutthatok(sugar: f32) -> (i32, i32, u32, u32) {
    let mut n = sugar.trunc() as i32;
    let mut k = 6;
    if n > 1 {
        while k != 0 {
            k -= 1;
            n >>= 1;
            if n <= 1 {
                break;
            }
        }
    }
    if k != 0 {
        let v = ((f64::from(sugar) - 1.0) * f64::from(1_u32 << (k - 1))).trunc() as u32;
        let maszk = (1_u32 << k) - 1;
        let szelso = v & maszk;
        let h = ((v & !maszk) >> k) + 1;
        let oszto = (1_u32 << k) + 2 * v;
        (k, h as i32, szelso, oszto)
    } else {
        let h = 1 + ((f64::from(sugar - 1.0).ceil() * -0.5).trunc() as i32);
        (0, h, 0, (2 * h - 1) as u32)
    }
}

fn elmoso_menet(
    kep: &image::RgbImage,
    vizszintes: bool,
    (k, h, szelso, oszto): (i32, i32, u32, u32),
) -> image::RgbImage {
    let (szelesseg, magassag) = kep.dimensions();
    image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
        let mut pixel = [0; 3];
        for (csatorna, cel) in pixel.iter_mut().enumerate() {
            let mut osszeg = 0_u32;
            for eltolasa in -h..=h {
                let suly = if eltolasa.abs() == h {
                    szelso
                } else {
                    1_u32 << k
                };
                let (mintax, mintay) = if vizszintes {
                    ((i64::from(x) + i64::from(eltolasa)).clamp(0, i64::from(szelesseg - 1)) as u32, y)
                } else {
                    (x, (i64::from(y) + i64::from(eltolasa)).clamp(0, i64::from(magassag - 1)) as u32)
                };
                osszeg += u32::from(kep.get_pixel(mintax, mintay).0[csatorna]) * suly;
            }
            *cel = (osszeg / oszto) as u8;
        }
        image::Rgb(pixel)
    })
}

fn kontraszt_otven(kep: &image::RgbImage) -> image::RgbImage {
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let forras = kep.get_pixel(x, y).0;
        image::Rgb(std::array::from_fn(|index| {
            let resz = (i32::from(forras[index]) * 4096) >> 9;
            ((resz - 252) >> 2).clamp(0, 255) as u8
        }))
    })
}

fn sobel_gorbe(kep: &image::RgbImage, fuggoleges: bool) -> image::RgbImage {
    let (szelesseg, magassag) = kep.dimensions();
    if szelesseg < 3 || magassag < 3 {
        return image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
            image::Rgb(kep.get_pixel(x, y).0.map(gorbe_haromszog))
        });
    }
    image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
        let mut pixel = [0; 3];
        for (csatorna, cel) in pixel.iter_mut().enumerate() {
            let mut osszeg = 512_i32;
            if x == szelesseg - 1 && y == 0 {
                let a = i32::from(
                    kep.get_pixel(szelesseg - 2, if fuggoleges { 1 } else { 0 }).0[csatorna],
                );
                let b = i32::from(kep.get_pixel(szelesseg - 1, 1).0[csatorna]);
                let c = i32::from(kep.get_pixel(szelesseg - 1, 0).0[csatorna]);
                osszeg += if fuggoleges { 4 * a - 2 * b - 2 * c } else { 4 * a + 2 * c - 6 * b };
            } else {
                for dy in -1_i32..=1 {
                    for dx in -1_i32..=1 {
                        let suly = sobel_suly(fuggoleges, dx, dy);
                        if suly != 0 {
                            let mintax = (i64::from(x) + i64::from(dx))
                                .clamp(0, i64::from(szelesseg - 1)) as u32;
                            let mintay = (i64::from(y) + i64::from(dy))
                                .clamp(0, i64::from(magassag - 1)) as u32;
                            osszeg += suly * i32::from(kep.get_pixel(mintax, mintay).0[csatorna]);
                        }
                    }
                }
            }
            let valasz = (osszeg / 4).clamp(0, 255) as u8;
            *cel = gorbe_haromszog(valasz);
        }
        image::Rgb(pixel)
    })
}

fn sobel_suly(fuggoleges: bool, dx: i32, dy: i32) -> i32 {
    if fuggoleges {
        match (dx, dy) {
            (-1, -1) | (-1, 1) => -2,
            (1, -1) | (1, 1) => 2,
            (-1, 0) => -4,
            (1, 0) => 4,
            _ => 0,
        }
    } else {
        match (dx, dy) {
            (-1, -1) | (1, -1) => 2,
            (0, -1) => 4,
            (-1, 1) | (1, 1) => -2,
            (0, 1) => -4,
            _ => 0,
        }
    }
}

fn gorbe_haromszog(ertek: u8) -> u8 {
    let xs = [0.0, 128.0, 255.0];
    let ys = [0.0, 255.0, 0.0];
    let sigma = (xs[1] - xs[0]) / (xs[2] - xs[0]);
    let pivot = sigma * 0.0 + 2.0;
    let slope_diff = (ys[2] - ys[1]) / (xs[2] - xs[1])
        - (ys[1] - ys[0]) / (xs[1] - xs[0]);
    let second_middle = (6.0 * slope_diff / (xs[2] - xs[0])) / pivot;
    let x = f64::from(ertek);
    let (also, felso) = if ertek < 128 { (0, 1) } else { (1, 2) };
    let width = xs[felso] - xs[also];
    let left = (xs[felso] - x) / width;
    let right = (x - xs[also]) / width;
    let second_also = if also == 1 { second_middle } else { 0.0 };
    let second_felso = if felso == 1 { second_middle } else { 0.0 };
    let y = left * ys[also]
        + right * ys[felso]
        + ((left.powi(3) - left) * second_also + (right.powi(3) - right) * second_felso)
            * width
            * width
            / 6.0;
    let y = f64::from(y as f32);
    (y + 0.5).trunc().clamp(0.0, 255.0) as u8
}

fn szinezett_el(kep: &image::RgbImage, szin: [u8; 3]) -> image::RgbImage {
    let tabla: [[u8; 3]; 256] = std::array::from_fn(|szint| ujraszinezes(szin, szint as u8));
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let el = kep.get_pixel(x, y).0;
        let negyzet = el.map(|csatorna| (u16::from(csatorna) * u16::from(csatorna) / 255) as u8);
        let forditott = negyzet.map(|csatorna| 255 - csatorna);
        let szurke = haeberli_luma(forditott);
        image::Rgb(tabla[szurke.clamp(0, 255) as usize])
    })
}

pub(super) fn haeberli_luma([voros, zold, kek]: [u8; 3]) -> i32 {
    let voros = (632 * i32::from(voros)) >> 9;
    let zold = (1248 * i32::from(zold)) >> 9;
    let kek = (168 * i32::from(kek)) >> 9;
    (voros + zold + kek + 2) >> 2
}

pub(super) fn ujraszinezes(szin: [u8; 3], cel: u8) -> [u8; 3] {
    const SULYOK: [f64; 3] = [0.3086, 0.6094, 0.0820];
    let luma_szin = (SULYOK[0] * f64::from(szin[0])
        + SULYOK[1] * f64::from(szin[1])
        + SULYOK[2] * f64::from(szin[2])
        + 0.5)
        .floor() as i32;
    let elteres = i32::from(cel) - luma_szin;
    let tukrozott = elteres > 0;
    let mut ertekek: [f64; 3] =
        std::array::from_fn(|index| f64::from(szin[index]) + f64::from(elteres));
    if tukrozott {
        ertekek.iter_mut().for_each(|ertek| *ertek = 255.0 - *ertek);
    }

    for _ in 0..4 {
        let mut tulfutas = 0.0;
        for index in 0..3 {
            if ertekek[index] < 0.0 {
                tulfutas += SULYOK[index] * -ertekek[index];
                ertekek[index] = 0.0;
            }
        }
        if tulfutas == 0.0 {
            break;
        }
        let szabad_suly: f64 = (0..3)
            .filter(|index| ertekek[*index] > 0.0)
            .map(|index| SULYOK[index])
            .sum();
        if szabad_suly <= 1e-6 {
            break;
        }
        let visszavagas = tulfutas / szabad_suly;
        for ertek in &mut ertekek {
            if *ertek > 0.0 {
                *ertek -= visszavagas;
            }
        }
    }

    std::array::from_fn(|index| {
        let bajt = (ertekek[index].clamp(0.0, 255.0) + 1e-9).trunc() as u8;
        if tukrozott { 255 - bajt } else { bajt }
    })
}

fn keveres(alap: &image::RgbImage, felso: &image::RgbImage, fade: f64) -> image::RgbImage {
    let alfa = (1.0 - fade / 100.0).clamp(0.0, 1.0) as f32;
    if alfa.to_bits().abs_diff(1.0_f32.to_bits()) < 8 {
        return felso.clone();
    }
    if alfa.to_bits().abs_diff(0.0_f32.to_bits()) < 8 {
        return alap.clone();
    }
    let mut suly = (alfa * 256.0).trunc() as i32;
    if suly > 0 {
        suly -= 1;
    }
    let paros_suly = 255 - suly;
    image::RgbImage::from_fn(alap.width(), alap.height(), |x, y| {
        let alul = alap.get_pixel(x, y).0;
        let felul = felso.get_pixel(x, y).0;
        image::Rgb(std::array::from_fn(|index| {
            let alul = i32::from(alul[index]);
            let felul = i32::from(felul[index]);
            let ertek = if alap.width() % 2 == 1 && x == alap.width() - 1 {
                felul + (((alul - felul) * suly) >> 8)
            } else {
                (alul * paros_suly + felul * suly) >> 8
            };
            ertek.clamp(0, 255) as u8
        }))
    })
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, LANC_NEV, NEV};
    use crate::Hiba;
    use image::{Rgb, RgbImage};
    use std::error::Error;

    const BEMENET_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/alakzatok.png");
    const BEMENET_BORTON: &[u8] = include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png");
    const BEMENET_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png");
    const ELVART_ALAP_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/neon/alap__alakzatok.png");
    const ELVART_ALAP_BORTON: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/neon/alap__borton.png");
    const ELVART_ALAP_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/neon/alap__szinatmenet.png");
    const ELVART_NEM_ALAP_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/neon/nem_alap__alakzatok.png");
    const ELVART_NEM_ALAP_BORTON: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/neon/nem_alap__borton.png");

    // A tábla a PicasaPy 0740144f teljes parse_filters + apply_filters láncából készült.
    // Előállítás: PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.tmp/picasapy-0740144f/src python3 - <<'PY' > .tmp/neon_pixels.tsv
    // import io, numpy as np
    // from PIL import Image
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // cases=[('odd_default',5,3,'Neon=1;',0),('even_short',4,6,'Neon=1,50,ff;',0),('one_by_n',1,7,'Neon=1,25,00ff00;',0),('odd_long',17,11,'Neon=1,37.5,123456789abc;',0),('large_257',257,129,'Neon=1,62.5,00ff00ff;',0),('nan_fade',7,5,'Neon=1,nan,00ff00;',0),('empty_color',7,5,'Neon=1,25,;',0),('nonhex_color',7,5,'Neon=1,25,zzzz;',0),('fade_100',8,5,'Neon=1,100,00aabbcc;',0),
    // ('corner_random_5x3',5,3,'Neon=1,0,00ff00',105),('corner_random_9x7',9,7,'Neon=1,0,008df7e7',1),('epsilon_color_00429383',9,7,'Neon=1,0,00429383',1),('color_0013579b',9,7,'Neon=1,0,0013579b',1),('color_00f0e1d2',9,7,'Neon=1,0,00f0e1d2',1),('color_00876543',9,7,'Neon=1,0,00876543',1),('color_0001fe80',9,7,'Neon=1,0,0001fe80',1),('fade_00001',9,7,'Neon=1,0.00001,00ff00',1),('fade_00004',9,7,'Neon=1,0.00004,00ff00',1)]
    // def mintakep(w,h,seed):
    //  if not seed:
    //   y,x=np.mgrid[:h,:w]; return np.stack([(x+y+11)%256,(2*x+3*y+37)%256,(5*x+7*y+73)%256],axis=-1).astype(np.uint8)
    //  state=seed; data=[]
    //  for _ in range(w*h*3):
    //   state^=(state<<13)&0xffffffff; state^=state>>17; state^=(state<<5)&0xffffffff; state&=0xffffffff; data.append(state&255)
    //  return np.asarray(data,dtype=np.uint8).reshape(h,w,3)
    // for name,w,h,lanc,seed in cases:
    //  src=mintakep(w,h,seed); report=apply_filters(src.copy(),tuple(parse_filters(lanc)))
    //  buf=io.BytesIO(); Image.fromarray(report.image).save(buf,format='PNG',compress_level=9)
    //  print(f'{name}|{w}|{h}|{lanc}|{seed}|{buf.getvalue().hex()}')
    // PY
    const PICASAPY_PIXELTABLA: &str = r#"
odd_default|5|3|Neon=1;|
89504e470d0a1a0a0000000d4948445200000005000000030802000000d45452af0000002b4944415478da4dc7b10900200c00b008dd7516fcff301fe85470105ccd96d699144512ebfb203697e2903cd43d0a019977b4b50000
000049454e44ae426082

even_short|4|6|Neon=1,50,ff;|
89504e470d0a1a0a0000000d49484452000000040000000608020000006b5ba822000000454944415478da05c1b11140001044d1fdbba7013312ba327a568644a40012e3bcc7306e308b07ce72562792bb534ed916f9daf575d4
91dcba4b1cad497ae12abc8b056e71fe7f531287751af0210000000049454e44ae426082

one_by_n|1|7|Neon=1,25,00ff00;|
89504e470d0a1a0a0000000d4948445200000001000000070802000000462eb0c3000000244944415478da63708cc967facfc4c2f4978991e93f330b1303130b1313131b1303132b0055fb043be0f1fa1d0000000049454e44ae
426082

odd_long|17|11|Neon=1,37.5,123456789abc;|
89504e470d0a1a0a0000000d49484452000000110000000b08020000001642f150000000dd4944415478da7d90416a5d510c43cff1bd214d9a41c834dbe8feb755caffb63a78ef87470b9918234b9690fbe3173f5eb1b4cec9b1
880517bcc3ccf3dbe7e6fd633d3d5b27fb6060895cbe68f5841e5f7e6ed6b69655525f6e17b1070e324d47d6d6a5eb7b9384e9a19b40ed8d0b8b53e6bf56d8132604284beb696b59ebbf482515e8893dc4b315c48bcfa534a126
4c8fe140b410c1dafb21585fe5a2dde1103c3cb12ce0c836490c888410eecdcca32e1e37992181dadc7aaa2de318b9dfc99984a0071d123aa2a9cdef3f52d468d143d0826034189163e98182db5fa3285fe045532c3800000000
49454e44ae426082

large_257|257|129|Neon=1,62.5,00ff00ff;|
89504e470d0a1a0a0000000d49484452000001010000008108020000004f4998c600003ce34944415478dacd9ddb9324c775def33b9975ebea9e999dd925146107421648844885ec08871c26452c2e22619937c914088037537b032586f5e277ff250a45f8c54f14e9178729d1244170b1004dc2a0248a219a0c05b90469875712f63e3b7da9aaf443665667ddb2b2aa7b7af5a2109253b335d55d274f9edf77ce87d923bf112325088033e20007388300a9ff87d7d6252187b47f06d6b5eae7419c41c0ba96208ef00e1067b89243dec1bd729d23e4143070403070d47f4f7d9d817262190a09b2ef4d82e72419a8eb1e5ad73982239c63e0a02b39e46ddc53ebfac610587f3b0709fd4bac7ff793f80cfdaa60e0b824eefef8fe57e8abb59f67a01c9211d9ff6e8838404c108e7b3b874718387039237907f7cb7581902304b824eafdbc1ceb1224c10ad0a06b2528a154209220e0f28a8a7b38563fcf2910081d9f9dff7a0156003ef7f3223e9d3c9632e2b8284e7ebaf8267d8b4100979fc56fdfa30717c1ff2f6e7c1f3fe0141244f9fb43c480904036bf250ee86c8c89fa2ab3967bb2d72907cb484a7573e04402fa33735d3bc55e8229c0419719f68e7192625f7dff04a200114858df1bf3202a7fbf5ecfc1e6584aca0558b9cec00b20870431c7b5cdf529ed2748010e5c6114ccf18010a8bf4bdf1844f9d9347f678abd0f3ffe5184825de4006701ff1e7d3fa4c4fe790964280094d70222a224c15420a28ee746080ee91c41305c06f6efd183147b6a5d502810110206eafbbc5ceb929083e59012e4f81b593dc6d104b32565052e0202084ee83e1030708130a0881090fe9e89e63df8ac4b202759e838ebfaf914b3e71f7d513f7fe22ce5dfa7bf60f412c0cfe3e913ac2e5200f0ebf845804450a83f5c88909218138ea00012cc04470832f7ddfd9a4aa21c32b31e192140f5169baf2c2138c45990002e039c219084057206112012140984f0db827220a762812c43c1c0c9ac17a0a2b12df86c0507380c1083d48d89026c493943c0110488033237d611fe7f4fbc80777380b38b1c9c33f0bffde14f6ed33d425886ff022c2359585b134798601a61c229e87a6e65c86074191012b444010a0841802844cc8857b7bbc1e1b60032140531e97dad04229a007c815ce2322800f831e6391874c88839820dc3bf04721419d0faccedcfe2057c6af2d814649eff8cfffcafffcfdbf471409ca7a738c24f2103f831cd97c8434cd4ef17faf9279c821c0c200e2618099060ce705e002b2a0a3006523f43e6e71daff814fb09529566a850b144769f1e0041a01e994e81fac3830aff4bcacb2dc8fa2c654e8c7587aee63a481ce22c21002eab673ac7ea01e6a050202c3fcbae2d6582d9871eff28228e8be637cff99ffdecab0bca188232fce760190a4654febb114d12a4d5eda5f2b7730487741610c065060e0a18e816ee0022a04820529986f99dbe21df5e57b12c4721412a95f2b9b600624c7282c4efebaf2cd14ddc65204218522c108dbb1fd648711b29507d1b4f317bfed14f22e4b8c81971249ce5fc1b3f7865419f01c4793c9d91fc2c728e7085e27fd15f724465f857cf9f748acb18c06825400183404758624419648ea20031f3c848876a5798dcc7514831c365f3a7d22ddc9500471452cc11963ba6fb752fc072ca55f8375b90fa77a920b6822cc00685c3147b134c19714045597e9bee4a8010aaad49ef6f1d5bca73e279f66e0e980f00e21f7e78eb55bc067066ede62b2a72c8f2dfe50813a431264441d7e9628afd890919ea5d5a20bb4ff70842200a1113050cc440e3b27f98f09f132bb791de6bd5363bc1348764b8a4fe46133274c6c8118ebb9f725d858c1cb2f15ad6b7f117f1a9e4b12988e322679c6326eefff583ab78a7fa0e3f812733b00be09cc21cf21afea77acd44fbf6cb180070011240507e1eb5cc2ca32207536986498104cc3bd01a2609c121ce1184dacad5233ba613421020148804859e597b0136c76a495901d8a15d3db215154cdd986ff81147304936712090a05bb8c38838c200b140583b99d85b4a8ad9871eff088b382e9adf3ce75ff9d95717b4b2b6722ac056c825915a54e16782a9cefa3a9edb011d85d021839160a05bb85b0082227d63106d2910f7ccbc2591da9724506e23bdd716600211486490c065060112b770478208a1a0489d2c47dc8fbd5e1032a82cc3b58d4f307be1d14fb290e32207099670e4fc1b3ff8e6823eab42c6bfa27f9d815d820811afa87815d7004108428acbd357f57ec00006128c0483507f5e19962451611e99557ce0268c751682a6d84b680a7086cbea23bfa91f5914588fac376b2fc0722a16586590b25214d28f2c871c140e5562a60a5350519656f77102880051403147e0c85c9f13cfe3dd9c41e0a2fe81b77f78eb2a5ec3baf8c30b2023998331ab8053669f5d27132038b24206035f60754c2740109a90c120f40ed057a46a5d97a01cd22e66f45e2b818c648a590e29710924180206ba893beaef5289593564f8de8fb54e1964868211dcdbf80bf8e4e4b12923f3fc537eff6f1e5cc5bbca90f11efc738ef8320521e215f2ab789d91e0082748a3ceed9749d2fb40000465c8548f2c2399434ac00ecf8d14a8f2ca7275fc85005d66e040c0406fd31d061e202ac3bf4fd65e0065f66f3f0ba94f99b984a933fa851f7dfcc565a6ff16ba89bb92884347595a3f97fa965266ffaaf85366ff735a41d5dac81c7f210b7332692dfe34fff62999e3af3999e8284b913a32d13afc536fd1ac75bd00562aca9aadc963fb85401890c8c054c860c497c8eee3be3a99a823d3b8fb29d72561852257f5bdee6dbcccfe55f1079c33e2dff8a1cefe19f89c56ff12bfb187c3971045142f917d0bafc1cafebbb75f0622062e18a9a2a9fe4ae5301b53b59edd3804575ed929f627943255644400e20b64f7718f20d48e698a483d597b0e9653b144b642510b7b0521878eb2fee190200e719628d05b39f89c56c79813844018524c08a83b73ad147f88035c65fff6094a02ea3067bea6822348302db3ffd6eda53564dca43b0c5c27d9a48f4c0c54fb2c3c0b5f2acae6541420e6573453e13f420270894b65c8b8a543461822e688c88fbd74adab22fb0a850ac38e6dbc52fc218e98dfffd1c9b770cd1433c42ddc793fce9fa1b32f210a112db07a85ae718fed9741e83331c89c891130d08a74c5a0f6fd737380031c858899293232d02dba5b00aa5e5686ffdeac3d075b60b5a0ccdeb26d2e51584cc027fc54b9848ab2770b0247a8be676ddf51fdef4e30ad157f30175ff9d99f97c51fbbc89893b4b3ff66f1a7f6b7d7b8843efee29ee2123a6490cefd1a2990572d5f71891ccc4e657bb7df25b294f61888e9ecdf1c7f75f88f149b1b713fe57a1b9768d9c627b5e20fe720f18d1f7f734e9f515c8211ddc49d27f0d421ce7e9ee200e11cab6fe1b59026eaf44575bed9bc1f26f5991802144890fdc8ecaf85830300c1d11ae508467c81d5314e8020a4d0d4f2fab3f646f1c73e9920838eb2f00e3f8038c2399b4b30229566088401c56d5c62bda5548b3fa20cff65f1c7e212b934f5e2b6ecb3e56f3fc091cd2518e826dd958d90a18a72233880c9180b09d8c50cc7b52afc0b0429520652210310b77047121142f566b6659b033880847e338b4a2dbb651b7fc12efe9040ccefffe8c155bcc60c9758203bc6fdf3f4cc11def112220e31a7d5ab787d823df7f65b5d6700319090c4736239cc23ab862e0707d05196f4f19781df2273fc451450dce06eed597b59fc29b37ceb648c8c8a0cd23fccb4720973ca14a14ab22b27a47aedd9147fcc6f6e147f9a5cc2cefed17d32210a8e704e95ff4b2e718c13a22040688a8c02ebf03f98034895ff404a82e7b505d812794a330932b12c60a0b77107e0c2c432c7b6e6cf255495c5b18da7d87bfed11759c8715180f4fffa8d1fabe24f854b3c89df3a4b8f5c46400816587d9bbe3bc541adf8d3779f2a17e26245529aba6c2d74757180569473137718b8303b66e320d8f2bae7baf8a3d16f95e4ab53665e8006859f031c062d5c8208516885ffd62de539f13cde2d187847f1a79d4bd8e8d7713299612fb1b8840a1905d4b93c0ac814194dc63c8203e4406650a6cfb52afc738429a61204ba6c4246764cf76171894d5449552ec11ddbf80bf8e4e4b11923f3fc39bffb93e36b781db85ce3124fe30367f18e4b08887886e2bbf85e8afde1f7c92450901492b86c0b5d5d1ca02c32eae32ff882ccf117913a65fa2b7f9ae8578b7f48e65024df173712c4199ce508aa5cc21c7fd79fa570a0dfb6e24fe0e0128ee24ff9b713058738dbe412924cc5ac5a641cc1011868a5e86f4bfad4b5fd6281554ca9402855c8202141b7715782382960e2dad67cd61951b6e612dcc15e2ac51fe2ace0dff8e92b0b5a01576a5ce219fae011ce5d84208882d81b7833460a88e15ca2c850acb0308cacfab5e8e2000774a48a8c655df626eeca2acae9cdda557db32cfed8a19d912932820dc28d352ec188dfd4583a14140944562dafbe7594d97fb5f8f3badae2bab84477f1a7f2b7b771091d32dab8c4180e504399bdd716a09ce402cb3d9c2955493acad25c49b954616a78bdbfc625a08a19ee534d897ecbeae7bd9f3c785567ff752ef10c3e7888b31788078818e83bf84ea0458a03ee530193158a9c983acc09eb9e3a390021b04e99ba2e7b0c4d7f03521583feacbd8a7e2ba1bd5964f479adf5f1b7a5c8a86b7936966ed69e4bf4ab7fb3c9fe6dfe50e3121dc59f96bf5d1f7feb5c021c518898afb984a8a640be852f5d314321491f7f7baf55cf3fa0680fb3924b00e226ee301091aa98c58e6dcd679d91c97fc01cdbb88d7e19719080e4dff8e937179431bcd4e412cfe0836770741122a189045dc3b709e1682e5180341f0005cc52c8b4728019ed25982a2d7b89720a10372807d550ddfaba77a1dfb296b74291430ec28d690b975085a90a9768dd3a0cfae5b8a83f9b32fb67566652e312026182d4cafedb4f2676c8b0b8443d64d4fa220671006650a68e267ddbafda2e96c8a7d82febc525ca043857e772c325fcebfd4d2e9143aac294631b57b57fa5fb578bb7aedff936be6b870c9b4b3c85df3aa0a32b08277cc224bf4ad730f03ecb9051101808ba6e462a17125d1c40899f8984396506521719794dfcdc273cb48b3f95902cf529735d64f47cadf771d8e412faf85b2932b6d49e3ff4f8471019dd7f4bf1a7854bf8e8fedbfa2504c06fe28ec2d25d45c6a11cc0123f93e7f6bb4026289a62a68b195691110d2e31a810d7ca255a9f4fbbee9f38e6fceb375e5e526eb2ff3a97780acf1ce0e80f288944c824bf8a6b6ce07d2af56706a90a530c9c0180e2c44629d4e40025ca61b8822aca098c5e7ca8eebf6dc7946d8fccfd5a8b433acb1194d97ff9c80419f1b38feedf147f5ec56ba6c0d5ce257c74ffadfd120ae53443464d9cebcf012428372853565bc0ba74ff19c9399629f60422344286d60b92113f8fd2fd5b21a33059ae87ee9f3803ff87eb37bf8b37a105b32d5ce23c3d7d84739fe7090f38cbf955bcc6c6f74b
90f533aa1740e542143439c0018e028a75f5d3d4655bc5cf4375ff30128082ccf177086e6ce31215f17379ca1ca1fb6fe512bdba7f67bfc4bd924bb4f64b0ce2003a63b4c4cfbdbaff05562b2a0e7058e312aac85816a636694953aa245bfceca5fb27cee6fceb37beb9a40cb8d2c5259ec433e7e8972e8b00a27c01b6d32fa17221ad1b25d332d24439655db68972c6e9febb5a4c7c5e6b8238a2736d5c823885fa94d9d1a1eba3fb6f72091fddff26fd12fe1cc06e31a9664d9dbaff9ce41ccb1893292616971006658635943942f75f860cd362e5a7fb270e88bfbffef61b789341805eeae212cfe003e7f82317020e2ed88a5f65d7d8f6fa2518319d0b1185b0daa6ca22a3d18b6bf13347241ae2e7a1ba7f548b8c8370631b9758ddc7492b9718aafb6f72094fddff26fd12fe1c406b8cabe267b7ee7f816c45f93e0e0d97d0c7dfb2c8a851665bdfc8202e91692e015fdd3f71ccf9576f7c2d27c6f0521797e0089ea10f1e8973170407e76cc5afe21adb72bf04932010adf980423966c7e4655db6897246e8fecd8ea9a3ac6cd7f176bed6077458e312b770d714a6e2a042f287e9fe5bb984f0151e8eef97f0e700658b494d49e5600573ac224c524ca08b199a4b1c434759c52536d0fdafffadac2264ecd3fd83ffecfacf7f801fd642468d4b7084cfe2b7f7a2830b9c039c65fc2a7b8d6dbb5f02e6f5d07c608afdc41419adbaec3d408455bdf808ddbff5599a16136fdc084bfc5c72095d3140587e96e374ff4d2ee1a9fbdfb05fc29303a8cf322773fcf5d0fd2be1ed1e0e9a5c82119102268836d1fdd78a8cbeba7fe26ccefffb8d3f030952c58c362ec11184943c8bdf9e4453fd02acd40b701afd120051a1cec4fb38ab1bf92a75d91694335cf7afc2b3ea309405b141b831a5bd89c52524f86ddc950051a8be67e6243346f7dfe4123ebaffcdfb253c3980c91859db0c9576ddff1c8b1cecb0c12574c50c91e1122375ff76c8d0e2674fdd3ff8cfaeffe207f81b20707089005182e907f06c942417d437c14e81b6da2f41108516e390384b8f8448caad5c1f7f1104966070acee7f3dc7a6944578871f7184734d2ea1e86f5057bf0dd6fdd7b80421f0d1fd6fde2fe1c301a429324a75fcf5d87ed5f39f60aa438653fc3c4ef75f2b32faeafe89632efefb8d3f63c481b08b4b7084eaf4f5343e1026f105943b802f0718d42f415a1bc10092e0822160740516ca51e2e71aca19aafb67d5169341b8b18d4baceee304ed5c6298eebfc9253c75ff9bf74bf870006b8e133c75ff0b2c55f8372143945c428dbe6a4399233800652433144c77d87ae8fec1af5f7febaff0835abf448d4ba8d3578cc993f44c104717c8bc007e1c6068bf44c9c1522409d229de2940574089aacb32f0728e8dbb16eed0fd9b762173fc05b121e147899f1b5c82382215fea9aa6ef2d7fd37b984a7ee7f2bfd123e1ca039c7c9adfb5f205bd06a82598214fa94597289fb7a5c80c52546cfff29b944dbbbdda1fb9ff33fbdf1e509cd02245d5c2240540e7d78124f0749a47780cc97030ced97501c8c233ca4b33998c425e01121893fc0f28416d4a2171facfbb7271f2abdb83f6e246bf495c525e64446fc8c80c6eafe9b5cc253f7bf957e895e0ed03ac7c9adfb9f6399a1d8c361580d19b774c808438a3922da40f75f7289158cf8c747f70f7efdfa5bdfc35faa899a5d5c42202ab7dff378cabc000338c0d07e09d263fc0ecc1ca70b6a9f11b7e89ec2abb6f87984eedf8476553190855330d85caf7109465c0dd851e267351b6cb4eebfc9257c74ffdbea97e8e500ad739cdcbaff05650c7484474c616a5d648455641cadfb378259e46039495b94daa3fb9ff33fbdf15f27344d30ebe21202918ddecfd353411c5f50bfdc8f038ce89750fd30f61c27f57bdea29f0ba2204452ceb119a7fb37991932b0ccb49878861f35faaac625d4614e54475f8dd0fd37b90437d9a75bf7bfad7e093707e89ae3e4d0fdabf09f62564599eda3afc6e9fed5106fd936facaa5fb07bf7efde76fe22f53ec39b84488d8de7ead1dc097030ced9750d2076acc719ae3e43e9de4e022a4498009ef6bc277e8fe61e9c533c841b8b1c9254af1b3e212d522e330dd7f8d4b98f0dfaffbdf56bf849b0374cd7172e8fe979431f023bc43857f7dfc3545466161e971ba7f9b4b94e2672fddff9c7ff1c697229a249839b8444c137bfb3d8fa72a87e03e0e30a25f42ed0053da9f34e638ad5080844020b89e492dc6e9fead83795eb4eb783b5f6b35faaac1258cf8b9d2613854f75fe7129ebaff2df64bb83940d71ca72eddff1cab158a29f6124ad57c7d13324c94ad738991f37f2c2ec13d75ffd7afbff52a5e3f72720915feeded77bd03f87180a1fd12e5a83fd561db36c72920041c91607acedc60dd7f5964542d2672086e24883396f8d970893941080aadcf729ceebfc225001efbe9feb7d82fe1e0008e394e5dbaff05ad2468dfe2122a5adf6e133f8f9effc340d99a4bf8eafebf78e3cb9c82b3ca2ea48d4b4448ecd397fa9de7f1543084030ced9750eb333a50e1bf758e933928735169a7f4d3fd37e6ebb341b8b1365f9f819b0e4355628f5a0b359ebaff1a97f0d4fd6fb15fc2cd016a28c747f79f4132089b4b942d26cc1a7db581ee7f1d3232c8aed34b53f77ffdfacfafe1752b64b4708918134b79a5ffddf3f4943f0718da2f51ae9fc1d91031e84ad71c2765a6c1f40bb01e1cd2affb77ccd7ef7d35d1277eb6b1f450dd7f934b4494fae8feb7d82fe1e000968554cb1c2747f127ad720940a86e6915655bb9c4200e50f64be41d63fc5a75ff7f7ae3cb9c42753269e5122192d83cff72e45bcb21d8c90186f64ba87525fe2708e08a738e93e27dd2f413fbe9febbe6ebfbbc9a69cb7c7d3dfacae612e374ff352e4108277ebaff6df54bb83980d1184b2532f3d1fd672808c2e212ea93d22d264a5dd3e012833900ab8ebef2d1fd5fbffed655bcb6efe41221920966cdedd79f030ced9728d7a7d89b60a66ad97d739c0a060085ee27664677eed0fdb7ced7f77c35f7e9b0395f5f0d580e2b45c6c1baff1a979080a7ee7f8bfd126e0e50133ff7eafe55f69f6a2ea15e807a91b1ca25c63b7fa9f0dfd576d7d4fd7ff1c69716949dede61221e284d2d679fffe1c6068bf843dc7892300aef8cc7102490630acd49958143afb6fd7fd77cdd7f77b35c5a135fa8a598f4c1b1f9959462374ff352ec1114cfc74ffdbea977073002d7e4621498b9f7b75ffeaf4b5dfd62fd11c7db5c1fc1f237ed6930ffb75ffaaf893627644475d5c22c624c5ac75debf3f0718d42f5143994663df3fc709e050ad3f540890c8410bac5a75ff5df3f53d5fcdb6f9fa15f133b732c5a1ba7f54e7d844d5dab3fb64b2957e09370728e7d8348b3f5dba7f09a08d4b987e095d981aadfb37e95645fceca3fbffe28d2f2f2973708900f184665df3fe3d39c0d07e89da1c2732e1bf778e93b9b60011432e96542cb0c8eb05818a3aa536facae7d5a4bed157f61c9b11ba7f9b4b1082d4cafe7b4f26bac8b841bf849b03d4e6d8f8e8fe3348063ea559954b98284b61501d7d356efe0fabb49878e9fe7f7afde7afe2b529f66674d8c52526984e30ebda7e3d39c0a07e89729d233883b34482a0b4cfa2778e93f5394a0648909853c6bb33cbda7cfd71bebfa5f8995ae6d80cd6fddb5ca20082b6a10ff0f2fd1dd92fe1e600cd3936bdba7f0622f3599ae24fa5c8a83e4b6a39050de000863199f2bf87eeff8b37be34a795834b449824944e30eb9af7efc30186f64b94eb53e8162b223dc7b2778e53f573cc331473cc5537ad68ccef6f99af3fcef7d7b49868e3a356df5f4fdd7f8d4b10c404131fdd7fabefef887e895e0ed031c7a653f7af105e4a7b5afc5c9dafbf5ddfdf0c45561132f6e8fed5f67b448f74718918698a9963fbf5e10083fa25ca751b651202b535f5ce71aaf5bd9c60b942b1c042f3815ae7ebb67d7f45d0e1fbebaffbaf997896ba739fc1c8ade2e7a1fd126e0ee0effb6b177fd4b4bc2697d899ef6fabeeff8b37bebca0558afd2e2e1120566dae8e79ff3e1c6050bf446d8e93e2128410e04be48a4b841ebed765f15355772458c9071e82efafbfeedfe612009f54943f3d27131fdfdfa1e2ca1a07f0f4fdb575ffac2a987d28bebfadbaff57f13a411cd13bbab844a2c37fead87e7b39c0a07e097bdd46992aa3f6f7bd6ef4bd40bd964628416297bebf8374ff2597c850041479eafefd7d7f470c552ebfebfebebfb5e24f8ad984f4f177f7bebf5dc51f13fedbb9840aff2966e6f4d5feeff6728041fd12e5ba3efe1a2e411073ac1ed07d4fdfeb36e9834e650d2383d899efafbfeedfe6120c3cc1c453f7efeffb3b62a8727908f69c6363a35fab5d4eb4ced7df81ef6fabee5f6dbffb8d7e89924bc448a7d88f91bab75f370718d42f61afd7502651a087b278f85e77f7bd80919e3b1d4888ddf8fefaebfe6d2e9183718a3c75ff837c7f878a2b6d0ee039c7a6d675adc4cffaf8bb73dfdf2eddbfda7ebbb8448838a5d904b35e5f02370718d42f51aedb739c149700f84dbaebe97bede87b6180ba3da10cf90ae0b47d7ffd75ff369790a01889a7ee7f90efef507165c9013ce7d8d8ba7ff5336a587cd77cfdd3f6fdedd0fdbfc620a6b4dfc52562a4b3358275dd8f9b03f8f74bd8eb338d32d75c6289ec18c73e739c7afb5e4c4423b122461de2d06df9fe0ed2fddbea377502f3d1fd0ff5fd1d21ae542990e71c9b5af1a72a98ddb5ef6f97ee7f412b42d8c525024429cd52eca9f0efbe1f070718d42f61af1f54b904d35516f299e3e4ee7b813efd32095a2157c67be2f47c7ffd75ff369760408489a7ee7fa8efef0871250379ceb1a9eafef557b06ac9b153dfdf56ddbf622f29ed77718918e90c07c93afb77dd8f8303f8f74bd8eb84e090ced6b8c4098e1944686ad923fc2e1abed732433ec752f90f78cdff19eafb3b48f76f857fc62988bd75ff437d7f87165b540ae439c7c646bfaa76517289ddfbfe76e9fe95f2aa8b4b08c429cda6d8afe9febbeea78b030cea97b0d7a7ddfd122162f71ca7debe17db5f42e7a8656d74ebbebf4374ff6b2e518042c49ebaff11bebfe33880cf1c1bbbf863658c29d387b95dfbfe76e9fe018eb67e09c525224c66d84f3015d65c16c7fd747100ff7e097b9d23384367c9e21212740b7701d1f49718e477d1e12fa19ebf99bdbe45dfdf81ba7fad1c2e00a220c5c4bf663fd4f7770407907a2463cf1c9b5af6afc4cff61c9b5dfafe76e9fe55f1a78b4b70442afc8748c86ffbede200fefd126dfe12752ec111f4ce71eaed7b69f5bd563c47ed0301eb56560cf5fd1da4fb2f1f990402c49ebaff71bebf233880cafedd736c6aba7f75ed51c3926367bebf5dba7f064e1476718908c90c07134cd5582e9ffb69e500fefd124d9469730925e53263fc622b2b1ee677e1f6bd36fd095432b24d7d7f07e9fe4bdf5f09108918134fddff38dfdf11e68a5ac8e59c635345bf021029cd6c2eb14bdf5f07fa7570094230a5bd29f62324fec8bc9503f8f74bd8eb551743cd25f4f117b17b8e93c3efc2cff75adfa72a0a051bfafe0ed2
fd97249f8154f8f7d4fd8ff3fd1d5a6c29bba51d736c6aba7f9006265687e14e7d7fbb74ff2aac76718910c91ece4c301d84cc9b1ca054b2f4f64bd4d6a7f5394e2a310351102169fa4b78fa5d78fa5e97dbbbeea51cedfb3b48f75ffafe160091089178eafe47fbfe0e2db6e4602be4ee3936b5e28f2d7edebdefaf43f7efe0128420a5e90c071112ea1b31e8e600d2bb5fc25eafce71126a8ed36ddc55fd1221258e394e6ebf8b21bed76a87a71a1f18e6fb3b48f75fd6652578803034e1dfa76830cef77760b185afa8c89c736c6aba7f75ed7e5bbfc46e7c7fbb75ff1c14747189109329f652eca97bf3bf9f2607c8fdfa256aebd36e2e11acfb25c450bf8be1bed77acb5af38141bebf4375ff2685209088061646c6f9fe0e2ab614c00a79db29b353f7cfead38277eafbebd0fd33040e2e31a1d90cfb3126439179ed10fc2d5c530acbde7e09f71c2735c883817344aa97a375c460afdfc508df6b59ee03ca9f7890efef50ddbfaacb422b76624fddff26bebffec516857296c8d523f3d3fd730631c5acca2576e7fbdba5fb57db6f179708104fb13f35e17fd0fdd438c02becea0a796fbf446d9d93113f57b8c4b1edc854fa640ff1bb18ed7bad5f5d71961e31278f7edfdfa1ba7f66c23f51605cf47c0b23a37d7ffd8b2da6c8688f58ebd1fd039c489cb18a8cbbf4fd75147fdc5c6242b3190e4cf81f763f350ef0325e5979f44bd4d6a7d86b728902e008028a836af81fe27731def7babc7f75267ec9c7f77790eebfaccb9af01f79eafe37f4fdf52c6e3070b5639ac35cbfeebf6c97532867f7bebf0eddbfda7e5bb9044734c37e8abd90e211f753498156fcebec9b5661caeb6faca24c61fc25ee4ae241bdc54a0cf2bbd8d0f75a82129aeee3574499643b7c7f87eafe4ba50da7a0a18ae9291a6ce2fbeb59dc60e0aac85800d24ff76f86b21c3e14df5fa7eedfc525629a29ed43d35f622807904bfa1a5ece213d7c7feb739c6a5c42858cd030d6b225cddfef624bbed7472091e1bf0849fc188b053266e6d8d4eab24375ffe59fa10ef89ebaffcd7d7f3dd7a59963d376986bd7fdd704b33bf6fd75e8fe41411797100855f127a464dcfdac770026f225fb3abd5c1814e5f937365026bf853b8c38210a4dc658cefdf7d7fd6fcbf7ba0080cb0cfbe216dd2bcdfa6abebf2374ff5afc4481b290a121b5f94d7c7ffdd6cb222363a600ead6fd97e2e787e2fbebd0fdab935b17974868aa461ca853e688fb597300c9b34c7e9d5eb6d46ffd7f6343fd668ebff558564b81bc74ffdbf3bd26d52fa1f840d09caf3f54f7cff478b9406d23febaffcd7d7f7dd62521d32d26605acdd2a3fbb7dae51e82efaf43f7afb6df562e4108f67098621652a25ce8466c959a038083f1659ebf4caf141ebebfe57a03658a9bb823091c81d20b52e5ab2f06e9feb7e87bcd8005b2b7f0732128aef9fe0ed5fd97af9a1a08ae1ebd7f66b6a1ef6fef3ad3c535a9a52ca650ebd0fddbe2e7ddfbfeba75ff5d5ce2048b882653ec279806884673099d02310ec91779f632bd22bd878cd8739c4a2e7153d15f53642fd568f63be0a3fbdfbaefb5d26530900869c211d258dd7f7990d5e79b21031136f7fded5d67c473486daf4b823586b93675ffeac2fd87e4fbebd4fd8b2e2ec1114c7130c55e44934db8843e04338e429cc8e52b74557a5f3bd328b3c2251e9890214c61506dfb2507f0d4fd9f86efb54a5b2204ebf9422374ffea9f5478cf3ad97865669bfbfef6ae5b736c743dd812818a8eecbf2698dd9defaf5bf7dfc5256ee16e4813258b08116f328fe83c3d1544f105c921f9095bbe42af4aef6b1bbebffc16ee307035c8c31406eb29908feefff47caf8902813086d4dae9e7c40b8374ff3018cb12840dc8cc36f7fd75af97736c8ab562846c85499bee9f03e261f9fe3a74ff8abdb47289394e52eca7984534d9904b9cc7534114ad5f00bc2afdaed5eab73a9738d615b3aa2ca07c0d3c75ffa7ea7b4dfae7337148ef78f657ff2d8201ba7ff567b476d0f766665bf1fd75af5bf3f5c1ac5e0587ee9f55c5cfbbf4fd75ebfebbb8c42ddc0b29dec3a11efad9e6aa388c0384d1858283f1132c5fc1abd2efdada1c277dfc058802054cec54b6dc0a3c75ffa7ed7bad5af0180af1ecbb3f04eeaffb17d05954c2110c1a16b02ddf5fc73a239eafdb854ac5c89a033475ffd68ef9107c7fddbaff2e2eb14096622fc12ca1b439c575e87d3e81278320be5070307182e52b744d7a5c5b9b7ca81b59c9889f11d73246b57729bb231fddff0e7caf19e80378f6a967ff8dc025c1b8a7ee9f2b56152062e07248c1615bbebf6e64a88a8c2aba5753a0f6e28f5ab7fb2576e6fbebd6fd777189dbb82b28dcc39918698464732ef19b381f8ac905c901b303785c5b8a9f6b5c82ccb4e05abf4419fe7d74ffbbf1bdd67d2f0167ff49e9850afe931f5fff2bfcc0a1fb5782b0100947601d2ebd32b36df9fe3ad64dbb10ab89a2d461b755f7afae7d28bebf6edd7f1797b883e304b309a631a5a523d3682e2141efa3f7c794ea17804c0ad4776d6d8e13c0d5183f6e8df1b3af35cfbfe8d5fdefccf75a173f19c745cefe09e149fe646fa60b887216fea061010dbd38b7c4cfe120df5fc7fc1fa57ecb2bc3e279c901aac59ff5dfa85b4c3497e0d61c1bb12ddf5fd9f0fdadebfe61d02f56d5317e2597e08a4baca898601a6312aefdae37e212efc5fb539a2931dc095419947a7d7fab2e869a4b30e2b5586677a5abf06fa35fc7c9644bbed7a2cbf7bad2f7c23863fcd7cffe8bbaff40f355e38822c41ce1d061015bf4fded5a2fe7eb5749bee600adba7fa828fb307c7fddbaff2e2e710f0f422433ec278ae4406cce25de8bf7a7d8533dc12758be826bd2c3f7b7ad5f028420401c50d4e41212b4a26289bc57f7bf1bdfeb7adf8be4ffef477ff7273ffa8f15ff81daab46104adbaddee64105872dfafe76ad97ed42b2ae18517311ebba7f56153fefd2f7b757f7dfca2516c8325aa5d857d97fdbe481a1c89c32c8f7d1fb6738d03b404b0ad4eefb6b7309d59660fa25d429b3a535af343bed3d999cb6ef756bdfcb577ef6e727b464052f8d98eaa3e604c20813d2d93ffc33b3edfafe762143355f5f121a3f4339d0d4fdab6b1f8aef6f9feebf9d4bdcc1bd189319f623d2836736e112658bc9fbf0c41e0e951cbaed10dceefbdbda2f5176d8b6f63f2c90a95390fb74b103dfebaebe17251d8024930b59af1a418414874854481b94996dd7f7b775dd2e32367f26876ceafe597d5af08e7c7f7b75ffad5c02e0c734577e302192eadcabf15c22a7e23771fe0087aa23cc8703d4c4cf7af41599e3af163fd747be2d9197a72ff7c9e4b47dafdd7d2fda7fa028bd98ccd74e857f81508d7f1b94996dd7f7b7b95eced72f2c9159f933aa96dcd0fd7306f1507c7fddbaff2e2e91a1c891a5d88f29b11accb7c0259ec053077446f504f77280d2f7b7da2f715ccb189bd9fc520b3ffb4f26a7ed7bdddbf7b2f61f80e96320042afcab90366858c0d67d7f9beb6591d19a6363cf9c9173ac6aba7f75fcddbdef6fafeebf954b30f007348f30499184484cb16e3c97b07d7f9fc05307ae14a8ddf7d7ee97288cf83940d4e412d5ec3fe83d999caaefb577df8b1e22a8be1682234a3051c59fa199d9d67d7f6bebaab542ed984d2e218115e52755dd7fd92eb47bdfdf5edd7f2b975841aaf01f525275641acd25d6bebfe7e9699d02f57180dae82be32f71578d8452ea98e6cc2513fe55f6df231c3e6ddf6bffbe176614bb02144494c698a874a29cafef93999d86ef6f1319aa2263a14e308d7032c7724e2bd69839b37bdf5f0fdd7f934b0842709f4e222426fc471b72899aefef793c7d40871607302f80d3f7b7ec973836bebf3663b247be2d91a9e75f62feaed07edabed7c3fd2e4c2e34a1bd0813a6c3ff80ccec347c7f6bebd2ccd7976de124a3625e45bf4dc1e0ce7c7f7b75ffad5c42207c80c504b39092b2c564432e61fbfe9ec7d30738e3c3016aa3af1819f133a2709d31d6b75f53fc11cdb940adfe12a7e77b3da2ef45b9b6098402247230466c5066761abebfb51a7f5e153f37873ecc69659fdacb22e38e7d7f7b75ffad5c822024618e2c461a2209cc67b9152ea132c6be14a8ddf7b7267eb61993ddf55b755be36ee5d2a9fa5e8feb7b014444214758e04014447cc8ac9e53f2fdadcdd7cf748b099a431f967ae64c2eabb5e787e2fbdbabfb6fe51202e1099601e284e2124b6fc2259abebfe7f1f481070768a04c2d7e56a3af9a5c426dbf65d76fb329bed55fe2f47caf87fa5d18e9431823258882580e59d646f943f4fdadb63eb25c4f4ba5aea10f66c847ad5d68a7bebf3ebaff269700444158208f902a772d7b8aeb380ed0f4fdd52f809303347d7f958b614dfc5c1bf9660b3fadd630dee52f717abed723fc2ecae2a77a0116c872922b148a918987e8fb5b6d7e972b2a9a5c42151f4cdb11d56af3bbf7fdf5d0fdb770098ee8048b107164ec5536e412adbebfe7f1742f0768fafe2e903d3021a3c925caedb7ecfa6dce056a62e9dc8cbedabaeff570bf0ba1a40f09d200b19a175f40890c4a3fb287e4fb5bae5b269edc31f1b3b489672d82c15df8fefae8fe9b5c821006149f6011611220362d787c432ed1f4fded4b81da7d7f6f913efe06eb76b9f6edb79afd778576c525f4f177bbbed7a3fc2e94f421499012821cb22029b5bf3a31705503160fc5f7179576a1f580e58eec936a435e77effbdbabfb6fe512aa42b04016d2a424f95be11235dfdf5e0ed0eafb5b8ebe6a7289eaf6bbee07681c826bbebf9afefa6f6b9ebed723fc2e980effd310b124d2d382f5774f8fda1720810e41e2a9fafe36e6eba3cbecb1d0a91195932e77effbeb9ef7dfc525084148c91c4b020b3129b1f456b844cdf7b79703b4fafe2af17388b8c925ece28fdd0fd0c5014adfdf0c72d0b6e6e37b3dc2efc2147f92182947a006795487b228a85a7af2edd6f71766f4956917a29af070b59e3953e20cfeb07c7f7d74ff4d2ea1b29d393241b19d316e86ccdb7d7fdd1ca0cbf7b736faaaabf8638f03ece20055dfdf01dbaf8feff508bf0bd5f792208d9030a2924b54bf93fa8b67bc5977e8fb5b133f3bcc1e0dfa5da7403bf6fdf5d1fd37b98442d127587240c50b6dbbb6252e516be573a7405dbebfa65daece254af45bebfaede2004ddf5fcf6dcdc7f73a1dee77a1fa5e424a6225fd043292ade3eba0b7054b33b71bdf5facdb85186b131eaaec93ad8b3ff4b07c7f7d74ff4d2ec111c7983cc05c505cb6986ca2fb87d3f7d77d08eef2fde5d618bf8eedb7d2f5dbc5015a7d7f7db6351fdfeb117e17b0b27f10cf200b53cc68f3a060da1fc3e603a7edfb5bced7cf2bc3b29b762f6b26a584283bf6fdf5d1fd37b9042154936e1f6051ba6b6d914b347d7f1d1cc0e1fb5b8b65cd81dbac81545b3940b7efaf6b5bf3f1bd4eb137c2efa22cfe7084522ba6dce3eba44a31341fd88defaf6a31b17c7f2bc24333477bed14c61e86efaf8feebfc92504a218e903cc89482009d78e4c9b72892edf5f070770f8fe36b94475fb6d9105b4720087efaf635bf3f1bd1ee77761c27f
42248c5960cf771290b2cc85a638386ddfdf9af8b9d5ec915567f2b09dfbfe7aeafe6b5c020894cfc53116dca892a83b5bf546e62edfdfae14c8edfbdbe4126ddb6f7d2e50ed24e3e1fbdbbeadf5fa5eabf03fd4efa244bf01a20258d65d0c1d833f1854ffc0117e490d32383ddfdf72f45587f0b03e7440ed503bf6fdf5d3fdd7b9044794607a8c39c80013335f7f13645e387d7fbb0ec16edfdf1a97686cbfcd30593f047bfbfe36d7fb7daf9f1bee7701121ce104a909ffa5bf84e777555a7d64f4d2e9f9fe9645c66eb34751c39f8cf82e7d7f3d75ff352e4108424a63a477714c087875befe865c42d1dfd656be2e0ee0f6fdad71895af1a7793f4d0ee0effb5b5beff5bd9e626f84df4599fd0b8452237336e86492621223ddc3bb94275f724abebfaac5d6817e9b1dc3e96e7d7f7d74ff4d2e2110274825e83e9da863893d5f7f1b5ca2ddf7b79503f4fafeda5cc2d6fd77b97d3539c040dfdff521b5d7f7fa13e285117e1765f1875358f59718e07b4d24242e32fa2521493cc0f28416a7e0fb5bafcbf6990d8a3338da99efafa7eebfc6250822a434417a0fc78068ced71fc725a4e99770f8feb6a640bdbebf35b7af26fa6d1a36d652a0a1bebf552ed1e97b3dc5fe58dd7f1223552c6855f19718e67b9dd3ef2bb5acb8457703c45bf7fd2d475f3574ff056b0b3f29f6624c76e6fbeba9fbaf71098128c15402f7e804089af3f5c772095598920edfdfe62118141cf5f9fef6a2dfdabf553b048ff3fd6510076d739c6cdfeb717e171c6182a91a375680ad2afe12837daf190246780bbf108c843ac96dd7f7b7cbecb15547be8f3302d16e7c7fbd75ffdce612c09588d218e93d3c60a0d6f9fae338803594a5d3f7b7c901520fdfdf2eddbf435dd308ffe37c7fb5f8b931c7290c289e617f13dd7f885882b286bfc428dfebe216ddce4122a24988c9567d7fdb8587ac5b2faeb2ff1df8fe7aeafe51e5121c5182fd08c91dba0f08de365f7f1c97c820732a0a8d02dbaf6d72807d0fdfdf2eddbfa33db0e4001bfafe965c4282dfae8ebefa847871b4ee5f8d1b2b5afc2546fa5edfc15d094120c12926fd3ddb8aef6f57f1a74b2f9e4ad00e7c7f3d75ffac2a7e265c09294d30cdc16e77cfd7df844ba8e24fd7b5b514e82a5e3ba477f4fafe76e9fe1d831bca14681bbebf6b7f09457f038af770b089ee3f408c767f89f1bed784882398202c07ee8e2cb6547d7f1dc59f56bd3897b8b403df5f4fddbfbab7924b088409f643c477e8be63befe500e50f64b4833e3a9ebdada21f80dfcc5199cebf5fdedd2fd77e3525166e15bf1fd2d475fc1f84b3c2f5edc40f79f080a25b06cf197d8c8f75afd2d42eb85ccd6b9a1ef6fabeedfa1179774e9b47d7f15faf5d1fddbbebf2afc4f305da1b88363d6f00a19cd25a4113f97fd125dd7da1c6081ecafe96f62a4bdbebfeee28f83036cd1f7f7a636b18d54f8fff0e31f1dadfb0f113370a54a6afa4b6ce87b6d4e1428fd0736f4fd6dd7fd77ebc52f19d27e8abebfdeba7f6efbfe0a7c3ec17e88e42edd77cfd71f7a9f39603246725f6b7300c6f9f7e5f719825edfdfeee28f7072802dfbfe1269f1f3f3e2c54d74ff9cc26e7f892df85ee754308081953d3403fa011abebfedbaff6ebdf82575e1e9f9fe26987aeafe6ddf5fc24b21c509ce70847770cf3d5f7f28975819f133ebaecd37532016f237f23725f5fbfe76e9fefb3800dfbaefafa0681f673efcf8c746ebfe558dbedb5f625bbed79201a05c300a2cff8111bebfedbaff6ebdf825097eaabebf2ff8e9fe511d7dc5f1f909f6224c5654dcc33dc77cfd715ca21c7de5be767d0826ce42fec64abd002edf5f87eedfcd011868750abebf2f8a4f6da2fb17143afd25b6e87bad7e3f538781001e73815a7d7f7bcd066b7a7109717abebf09524fddbfedfb4bb8125292e04020bc8d7beef9fae3b88424d4dcd07a3840c219f81bcb3725f5f8fe3a74ff8e6c9b1149f0adfbfeeee3f0238f7f6cb4ee5ff581b8fd25b6ea7b5d8008a54f3d7316615a7d7fbb74ffdd7a7121894ecff7d7a0df7eddbf3dc84065ff119225e5f71a8e4c9b21733dfacaea97705dab3900714c05cbf81bab5f97440edf5fb7eedfc101d8e9f8febec83f85f78cd7fd0b0addfe12a7e07b2d19c090a95c2818eafbeb137eaa7a715e00a7e4fb9b20f5d4fddbbebf8008e90b139c51e1df3d5f7f349790eddfb30e0e9070449cadd40bc01dbebf6eddbf8303c853f0fd3dc0e1471effd868ddbfca84ddfe12a7e17b0d6319d1c3079abebf0edd7fb75e9c4eb03c25dfdfe7f1494fddbfedfbcbf1f904d318072071db395f7f84ef6f6e465f99c35ccfb5fa109c7208ceb2cb6facde545fd056dfdf5eddbfe3df524e6ddbf5fdfd24ff0cde335ef7afbac01dfe12a7e77bcd5000042c3af94039c7c6aecb3a74ff0ebdf8db745b0dfedf96efaf9a631361f2693fddbf8da50941487f98e08c40b4427e4c771df3f5477309e6519baf7080190771b6bafcc6ea7b9294ef6f0b97e8d5fd3bfe2d2598ddccf7b7227e3ec0e1471fffddd1ba7f857eddfe12debed725976811ff77ff4e551be5ed7ca0599775ebfebbf4e212781bb74fc3f7f779bce8a9fbb77d7f053e9f208d704014b8e7eb8fe312eab3ec2a8eb57380e4cc859083045b5d7e63f517b2c3f7d747f7dfdd2f418a4b6cd1f7f7d3fcb3ec3de375ff8222b7bfc44e7cafd7ef409d0f34ebb27dbaff76bdf89c966a58f6767d7f234c3eadd16fbfeebf2c4c118290be90e02040b440f680ee3ae6eb8ff3fdad899f7baf7d8a9ed99b9db9a0f482197f63f5bd82da7d7f7d74ff5d5c42f9fe0eddd61cbebf0738fcd8e3bf3b5af76f8680b8fc2576e57b2d1914e2adf0817a5db657f7dfa5177f5b8db1dfb6efef27f082b7ee7fedfb2b1026f8a308079c02f77cfdd1bebfe5e82bcf6b3f848f8abd50bf002bf1c6f2cd3965c766be7ec9253c75ff5d5cc22859067584bb7c7f3fcd3f8bf78cd7fdaba296c35f62b7bed78524283f32cd079a75d95edd7f975efc1827cc3a986fc5f73742f2a9475ff4d4fd9743590841445f4830159802dc3d5f7fb4efaf3efe7a5ffb51fc2ef6f805153232f1c6eacdb7a9c5f7d753f7dfc52594fc818628c11cbebffb38f33b8f7f7c13ddbffa1987bfc4ce7daf0b90e9a957ea37bb2edbabfb77e8c50b3050b05ddfdfe7f082a7eedf1e7dc51125f80f310e88820532a5316e9dafbf099760553f04f7b51cc187c54731552f40c056fceaeadab18eb2eb8cd15ff7dfd52f51801580bfbd8ddbf7f733f439bc87dbcf7f90ee5fa15f87bfc443f2bd56b910173951297ef6d4fd3bf4e26a5cde167d7f23c42f3efa82a7eebff4fd8d9084f4872afc13847bbefe26bebf553f849e6ba7d87b467c00a9b880cba080adf857575fcb89d5b884bfeebf8b4b282c4dddc5197fdfdf7d1cfecebb3e8e78bcee9ffafc251e96eff59a0fac2019494fdd7f9f5e5c1fe6b6355fff39bc103f967aeafe4bdfdf005199fdcfb17a80075df3f537f4fdf5bf56a19cf7054f20bdac3ac258c6bfbafa5a4164738941baffee7e0952a2cecd7d7f3f8bcfb15fe3f6f31faafb77fb4b3c6cdfeb428265c8d7fe039ee1c7a11757b3ffb7e2fb1b227ef1d1e7bd75ff66f23366212513fc91404a08dcf3f537f4fdf5bf5655ccde1bbc1f93cb17d4c7f680ff39fb1f8cb8cd2506e9febbb844198637f4fdddc7c1bf7bd7efb178bcee5f856d87bfc43f02dfebd50ac51c2ba1c61af7eafe7bf5e202e1b67c7f7f0fcf278fa59ebaffd2f757e8f03fe194c8b616932dfafefa5fab50ce7bc51f23fdcf172000b13cce5ec6cb40587289a1baffae7e8932b3dfd0f7f733f8f7f46b81fdfc87eafeddfe12ff487caf57242548022223ac903974ffbd7a71c5bfb6325f3f42f2f1473fe1a9fb2f87b2a498851427f82395fdbbe7eb6feefbeb796de9fbfbdee08f910617c091f193e5f25bf42a475c7e964375ffadfd12a528b59575f8fbfece70f0f1777e02316797c6ebfeddfe12ffd87caf19b878400b66863c9b8f5c89abca47565a725c61c41984aceac5cbec9f41484bd1c074d6d5bfae4e99cfe113d13b27b6eedca1fb2f7d7f234c227c21c6842894a0b771bb00388584901014da8e1c4cfd1f620c4cffa7df7a8e3cd3ddd2dac50d7a2b50ff09109aeb534c139a4ad07bf99f60125c909c3da0632cbe8557b9b686260956503ec7cab2db19f0dc64c52a7c3d7a4c767c8e52878cfd52c9c24c2d5b8dbefa0c3ec7df1d829bea27e37fffbf6f1ae1a79a82accdffa4955110448849840951900100639019adb48b2188110318c0aacf16b57502575fb38c2e001c6073cc1fd042f58511224622d35733461290806490e6b3eb5f679019b2dca0cc1c28482e2913eb737adb6bc4111ed2b9d22ba1347e94c6f90b08e4fab9ab67446558f25997841cf2093c193d96ae75ff27fc8b7ff72577ed39c134a234c217022412fc012d8e3157a9112321c17380416d77fa7198e72e7dd6196441b936a3d6df6f94ef89428cadeb099210939c2efe0ade89e4972f143c5b16c7747c15d7042246eac6588e6c49790e6906cd0f786e05586ea605fb0f7f4e304d30338c69ed2f41087f0b1fe4ef8ed6baff13fedf7ef195392dd5a1d66c3be54464622009e22402241c610148920c52a2c8911b1743f54c6af102cd7541e200470548e222230ee0266ea9aa0c87522ae8df0fc8f2f3d25f71bf7506996365fa25888156c8332aeee2be60ce19f913cc802bcc2021559765100401848c4401527f55f9b560201095af7befba125afef2afbc1397f467f9b7d77ff26d7cc75d7b56214de00f240519e42dfc8339c9480e56a020ca554c0224483214d6575cfaac2bd2c488ccfdb75edbb21e62b2c2e718c4a3d13ffbfd053dc02287fc1a7d93200a14841cc4180ad55c0fe2239e5b01142da2d41e8630a58312659ed0f204cb72abffa78fff322e08060ec6dffaf12fbe8def946a0b15bd997ed3f5d757ad0b0419b10205900192912c003361b60cc90a4599ff6c5b0f112ee973e69e718b6e4b90fa5b65f5f75bd7ca8edfd9be5e90b931f3ef2a93b202ecff03b75cb59e6339d4750000000049454e44ae426082

nan_fade|7|5|Neon=1,nan,00ff00;|
89504e470d0a1a0a0000000d494844520000000700000005080200000006f8618f0000003d4944415478da4dca310a803010
00b0546e10a42ff0ff4f94b3b4072e0aae214da7b381c1228593e3a7c5101645814931850b04c8f7363bfdd39b497a00ca45
13006aa456b70000000049454e44ae426082

empty_color|7|5|Neon=1,25,;|
89504e470d0a1a0a0000000d494844520000000700000005080200000006f8618f000000174944415478da63e456f5646462
45432c8cccecb410050071ce01a75be09e240000000049454e44ae426082

nonhex_color|7|5|Neon=1,25,zzzz;|
89504e470d0a1a0a0000000d494844520000000700000005080200000006f8618f000000174944415478da63e456f5646462
45432c8cccecb410050071ce01a75be09e240000000049454e44ae426082

fade_100|8|5|Neon=1,100,00aabbcc;|
89504e470d0a1a0a0000000d4948445200000008000000050802000000f7f33a02000000174944415478da63e456f5646462c5442c8cccecb49600008b4101cf5e307af10000000049454e44ae426082
corner_random_5x3|5|3|Neon=1,0,00ff00|105|89504e470d0a1a0a0000000d4948445200000005000000030802000000d45452af0000003b4944415478da013000cfff0088ff8852ff52f4fff4c1ffc100850000e2ffe2fefffe6fff6fa9ffa900d40002b600b6fd00fd3d003d1a001a982b98c8b019d1e227c6e60000000049454e44ae426082
epsilon_color_00429383|9|7|Neon=1,0,00429383|1|89504e470d0a1a0a0000000d494844520000000900000007080200000055f9f037000000cf4944415478da01c4003bff01c4ffffea00f0d8d8d8f4f4f46b34440d0000adf1e1e7e7e7c2c2c200b6fff7368777aafbebc1ffffd8ffff87d8c8b9fffaebffffaafbeb0183d4c4382b38400003fa0000448b7b565656fafafa282528f6f9f601f5ffffcf0000a6bcac944454b300f3bfc2bf1f1f1fe9e9e9eaeaea044d9484f6f6f6717171f4000016000ddbdbdb070707fbfbfbd7d7d701fbffff03000088d8c80e0e0e1414147373731111111919194f4f4f02f70000f70000c8c8c86a1a2afcfcfcfafafaf9f9f9494949251a2546506c264e03f1890000000049454e44ae426082
corner_random_9x7|9|7|Neon=1,0,008df7e7|1|89504e470d0a1a0a0000000d494844520000000900000007080200000055f9f037000000cf4944415478da01c4003bff01c5ffffe60000cae0d0f4f4f47c2c3c0d00009cf9e9e7e7e7c2c2c200b5ffff258f7fa0fffac2ffffd9ffff76e0d0b8ffffecffffa0fffa0172dccc492333410000fa0000329383565656fafafa361d2dea00f301f6ffffcf000094c4b4a63c4caf0000b1caba1f1f1fe9e9e9eaeaea043b9c8cf6f6f6766e76f300001a0000dbdbdb070707fbfbfbd7d7d701fcffff03000076e0d00e0e0e1812186f756f1111111919194f4f4f02f60000f70000c8c8c87c1222f8fef8fafafaf9f9f9494949351222c51b693e038bc9850000000049454e44ae426082
color_0013579b|9|7|Neon=1,0,0013579b|1|89504e470d0a1a0a0000000d494844520000000900000007080200000055f9f037000000cf4944415478da01c4003bff01c4fffff2fb00d4d400f3f300673e000d0000b4ea00e5e500c0c0d300b9fdff387cc0b1f5ffc1ffffd7ffff8bcfffbafeffebffffb1f5ff0187cbff343400400000f900004780c459593cf9f9002a2a00f7f70001f4ffffd00000a8b1f5924f0bb9fc00bbbbfb222205e7e700e9e9ed045089cdf6f6f676763df30000100400dbdbdb08082afafafdd7d7d701fbffff0300008ccf000f0f001616006e6ea611111119191952523002f60000f60000c6c6d9652200fcfc00fafafaf9f9f94c4c30212100c9db646d23e688ad0000000049454e44ae426082
color_00f0e1d2|9|7|Neon=1,0,00f0e1d2|1|89504e470d0a1a0a0000000d494844520000000900000007080200000055f9f037000000cf4944415478da01c4003bff01f9eadbf8f8f8d8d8d8f4f4f4424848000606e3d7d7e7e7e7c2c2c200f4e5d6796a5beddecff8e9dafff0e1cabbacf5e6d7fff9eaeddecf01c6b7a830303009182000fff77d6f6f565656fafafa262626f8f8f801fffeeffaececb4b4b4526170f3e4d5c1c1c11f1f1fe9e9e9eaeaea04867878f6f6f671717100fdee080808dbdbdb070707fbfbfbd7d7d701fffff8000007cabbac0e0e0e1414147373731111111919194f4f4f0200fdf500fff0c8c8c8283746fcfcfcfafafaf9f9f94949491e1e1e539f7445308187f80000000049454e44ae426082
color_00876543|9|7|Neon=1,0,00876543|1|89504e470d0a1a0a0000000d494844520000000900000007080200000055f9f037000000cf4944415478da01c4003bff01ffe9c700f4f4d8d8d8f4f4f4344f4f000505f1d1d1e7e7e7c2c2c200ffe2c0876543fbd9b7ffe8c6fff2d0d8b694ffe3c1fffad8fbd9b701d4b2902b3333001a2d0000ed8b6969565656fafafa252727f9f7f701ffffdd00eaeabcb0b044668500e0c1c2c0c01f1f1fe9e9e9eaeaea04947272f6f6f671717100fedf000c0cdbdbdb070707fbfbfbd7d7d701fffff000000cd8b6970e0e0e1414147373731111111919194f4f4f0200feeb0000e1c8c8c81a3c5bfcfcfcfafafaf9f9f94949491a2020bbb26e6b992d21520000000049454e44ae426082
color_0001fe80|9|7|Neon=1,0,0001fe80|1|89504e470d0a1a0a0000000d494844520000000900000007080200000055f9f037000000b14944415478da25cdbf0a010100c7f15f92c9a4a4a4bc81814c9752b7d8fc79014fe001c4a24cd62b03dd0b889294baa45cc7a24e37d94c36d3e54a51f735f8bcc0471e2cc0c029307f4008033e068ece0d6d41cb920d47b8418dfd0e9e60832a6c1cf842045a973b0426ee0a2c50041ee8dd8f610509461d821c533d7bc9f4a1ae309cb5af2f292fc5978b5bcd448a743ae90b3118385dee53d03825bba8a3d9e5aef03ff9ad1826a0a164659bf83bf801f6e683036a4ba7670000000049454e44ae426082
fade_00001|9|7|Neon=1,0.00001,00ff00|1|89504e470d0a1a0a0000000d494844520000000900000007080200000055f9f037000000ad4944415478da05c1b1a9c2500040d19b0d1c40b0d0c6527e1ab7d02edab8809001e4f76ef01dc0d2460c6225a4d1808d06d2585adbd83c7808b9ff1c6aebb3e7cc6cecf8ed3b18366e32331e70f1c281c2e2eefde56beebcb2faf8292c9838b9796b6da39113b9f9c24569b9734734d6d61d3b6a69d9b3979ba7a67c812b1cd9bb0f86c6868691a381034e24ad6d423263d6a79f924ed753ba3064f5b32218a29127ead62dbff0c7d26565f50f22747249d6b561650000000049454e44ae426082
fade_00004|9|7|Neon=1,0.00004,00ff00|1|89504e470d0a1a0a0000000d494844520000000900000007080200000055f9f037000000ad4944415478da05c1b1a9c2500040d19b0d1c40b0d0c6527e1ab7d02edab8809001e4f76ef01dc0d2460c6225a4d1808d06d2585adbd83c7808b9ff1c6aebb3e7cc6cecf8ed3b18366e32331e70f1c281c2e2eefde56beebcb2faf8292c9838b9796b6da39113b9f9c24569b9734734d6d61d3b6a69d9b3979ba7a67c812b1cd9bb0f86c6868691a381034e24ad6d423263d6a79f924ed753ba3064f5b32218a29127ead62dbff0c7d26565f50f22747249d6b561650000000049454e44ae426082
"#;

    #[test]
    fn a_picasapy_lancnevet_es_az_ot_rogzitett_elvarast_hasznalja(
    ) -> Result<(), Box<dyn Error>> {
        assert_eq!(NEV, "neon");
        assert_eq!(LANC_NEV, "Neon");

        for (nev, bemenet, elvart, lanc) in [
            (
                "alap_alakzatok",
                BEMENET_ALAKZATOK,
                ELVART_ALAP_ALAKZATOK,
                "Neon=1;",
            ),
            (
                "alap_borton",
                BEMENET_BORTON,
                ELVART_ALAP_BORTON,
                "Neon=1;",
            ),
            (
                "alap_szinatmenet",
                BEMENET_SZINATMENET,
                ELVART_ALAP_SZINATMENET,
                "Neon=1;",
            ),
            (
                "nem_alap_alakzatok",
                BEMENET_ALAKZATOK,
                ELVART_NEM_ALAP_ALAKZATOK,
                "Neon=1,50,00ff0000;",
            ),
            (
                "nem_alap_borton",
                BEMENET_BORTON,
                ELVART_NEM_ALAP_BORTON,
                "Neon=1,50,00ff0000;",
            ),
        ] {
            let bemenet = image::load_from_memory(bemenet)?.to_rgb8();
            let elvart = image::load_from_memory(elvart)?.to_rgb8();
            let eredmeny = crate::alkalmaz(lanc, &bemenet)?;
            let (darab, peldak) = eltero_pixelek(&eredmeny, &elvart);
            assert_eq!(darab, 0, "{nev}: {darab} eltérő pixel, példák: {peldak:?}");
        }
        Ok(())
    }

    #[test]
    fn a_picasapy_teljes_lanc_merotablaja_bitre_egyezik() -> Result<(), Box<dyn Error>> {
        let mut esetek: Vec<(String, u32, u32, String, u32, String)> = Vec::new();
        for sor in PICASAPY_PIXELTABLA.lines().map(str::trim).filter(|sor| !sor.is_empty()) {
            if sor.contains('|') {
                let mut mezok = sor.splitn(6, '|');
                let nev = mezok
                    .next()
                    .ok_or_else(|| std::io::Error::other("hiányzik az eset neve"))?;
                let szelesseg = mezok
                    .next()
                    .ok_or_else(|| std::io::Error::other("hiányzik a szélesség"))?
                    .parse()?;
                let magassag = mezok
                    .next()
                    .ok_or_else(|| std::io::Error::other("hiányzik a magasság"))?
                    .parse()?;
                let lanc = mezok
                    .next()
                    .ok_or_else(|| std::io::Error::other("hiányzik a lánc"))?;
                let seed_vagy_png = mezok
                    .next()
                    .ok_or_else(|| std::io::Error::other("hiányzik a PicasaPy PNG"))?;
                let (mag, png_hex) = if let Ok(mag) = seed_vagy_png.parse::<u32>() {
                    (mag, mezok.next().unwrap_or_default())
                } else {
                    (0, seed_vagy_png)
                };
                esetek.push((
                    nev.to_owned(),
                    szelesseg,
                    magassag,
                    lanc.to_owned(),
                    mag,
                    png_hex.to_owned(),
                ));
            } else if let Some(eset) = esetek.last_mut() {
                eset.5.push_str(sor);
            }
        }

        for (nev, szelesseg, magassag, lanc, mag, png_hex) in esetek {
            let bemenet = if mag == 0 {
                mintakep(szelesseg, magassag)
            } else {
                pszeudoveletlen_mintakep(szelesseg, magassag, mag)
            };
            let elvart = image::load_from_memory(&hex_bajtok(&png_hex))?.to_rgb8();
            let eredmeny = crate::alkalmaz(&lanc, &bemenet)?;
            assert_eq!(eredmeny.dimensions(), (szelesseg, magassag), "{nev}: méret");
            if nev.starts_with("corner_random_") {
                assert_eq!(
                    eredmeny.get_pixel(szelesseg - 1, 0),
                    elvart.get_pixel(szelesseg - 1, 0),
                    "{nev}: jobb felső sarok"
                );
            }
            let (darab, peldak) = eltero_pixelek(&eredmeny, &elvart);
            assert_eq!(darab, 0, "{nev}: {darab} eltérő pixel, példák: {peldak:?}");
        }
        Ok(())
    }

    #[test]
    fn a_parameterek_alapjai_hibai_tartomanya_es_lancvagasa_picasapy_szerinti(
    ) -> Result<(), Box<dyn Error>> {
        let kep = mintakep(5, 3);
        let alap = crate::alkalmaz("Neon=1;", &kep)?;
        assert_ne!(alap, kep, "a Neon alapértékkel is feldolgoz");
        assert_eq!(alkalmaz(&kep, &[])?, alap, "a hiányzó fade és szín alapértékű");
        assert_eq!(
            alkalmaz(&kep, &["12.5".to_owned()])?,
            crate::alkalmaz("Neon=1,12.5,ff0000;", &kep)?,
            "a közvetlen alkalmazás hiányzó színnél pirosat használ"
        );
        assert_eq!(alkalmaz(&kep, &["NaN".to_owned(), "ff0000".to_owned()])?, alap);
        assert_eq!(alkalmaz(&kep, &["inf".to_owned(), "ff0000".to_owned()])?, alap);

        for ertek in ["", "hibas"] {
            assert!(matches!(
                alkalmaz(&kep, &[ertek.to_owned()]),
                Err(Hiba::HibasParameter { ref effekt, .. }) if effekt == NEV
            ));
        }
        for szin in ["", "zzzz"] {
            assert!(matches!(
                alkalmaz(&kep, &["0".to_owned(), szin.to_owned()]),
                Err(Hiba::HibasParameter { ref effekt, .. }) if effekt == NEV
            ));
        }

        let fade0 = crate::alkalmaz("Neon=1,0,ff0000;", &kep)?;
        let fade100 = crate::alkalmaz("Neon=1,100,ff0000;", &kep)?;
        assert_eq!(alkalmaz(&kep, &["-1".to_owned(), "ff0000".to_owned()])?, fade0);
        assert_eq!(alkalmaz(&kep, &["101".to_owned(), "ff0000".to_owned()])?, fade100);

        for lanc in [
            "Neon=1,12.5;",
            "Neon=1,,ff0000;",
            "Neon=1,hibas,ff0000;",
            "Neon=1,0,;",
            "Neon=1,0,zzzz;",
        ] {
            assert_eq!(crate::alkalmaz(lanc, &kep)?, kep, "{lanc}");
        }

        let csak_elozo = crate::alkalmaz("Invert=1;", &kep)?;
        assert_eq!(
            crate::alkalmaz("Invert=1;Neon=1,0,ff0000,7;Invert=1;", &kep)?,
            csak_elozo,
            "a fölös Neon-paraméternél a PicaRust olvasója elvágja a láncot"
        );
        Ok(())
    }

    fn mintakep(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb([
                ((x + y + 11) % 256) as u8,
                ((2 * x + 3 * y + 37) % 256) as u8,
                ((5 * x + 7 * y + 73) % 256) as u8,
            ])
        })
    }

    fn pszeudoveletlen_mintakep(szelesseg: u32, magassag: u32, mag: u32) -> RgbImage {
        let mut allapot = mag;
        RgbImage::from_fn(szelesseg, magassag, |_, _| {
            let mut rgb = [0; 3];
            for csatorna in &mut rgb {
                allapot ^= allapot << 13;
                allapot ^= allapot >> 17;
                allapot ^= allapot << 5;
                *csatorna = allapot as u8;
            }
            Rgb(rgb)
        })
    }

    fn eltero_pixelek(eredmeny: &RgbImage, elvart: &RgbImage) -> (usize, Vec<String>) {
        let mut darab = 0;
        let mut peldak = Vec::new();
        for (index, (kapott, vart)) in eredmeny.pixels().zip(elvart.pixels()).enumerate() {
            if kapott != vart {
                darab += 1;
                if peldak.len() < 8 {
                    let x = index as u32 % eredmeny.width();
                    let y = index as u32 / eredmeny.width();
                    peldak.push(format!("({x},{y}): {:?} != {:?}", kapott.0, vart.0));
                }
            }
        }
        (darab, peldak)
    }

    fn hex_bajtok(hex: &str) -> Vec<u8> {
        hex.chars()
            .filter(|karakter| !karakter.is_whitespace())
            .collect::<Vec<_>>()
            .chunks(2)
            .filter(|par| par.len() == 2)
            .map(|par| super::hex_bajt(par[0] as u8, par[1] as u8))
            .collect()
    }
}
