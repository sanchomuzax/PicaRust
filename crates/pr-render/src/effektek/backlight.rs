/// A PicasaPy `backlight` effekt.
pub const NEV: &str = "backlight";
pub const LANC_NEV: &str = "backlight";

const ALAP_MENNYISEG: f64 = 0.0;
const MINIMUM: f64 = 0.0;
const MAXIMUM: f64 = 1.0;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let mennyiseg = mennyiseg(parameterek)?;
    Ok(super::_effekt_fill::alkalmaz_erosseget(kep, mennyiseg))
}

fn mennyiseg(parameterek: &[String]) -> Result<f64, crate::Hiba> {
    if parameterek
        .first()
        .is_some_and(|nyers| nyers.trim().is_empty())
    {
        return Ok(ALAP_MENNYISEG);
    }
    let ertek = super::_effekt_radtint::lebego(parameterek, 0, Some(ALAP_MENNYISEG), NEV)?;
    Ok(ertek.clamp(MINIMUM, MAXIMUM))
}

#[cfg(test)]
// A tábla a PicasaPy 0740144f teljes parse_filters + apply_filters láncából jött.
// Előállító parancs a PicaRust gyökeréből, helyi PicasaPy klónnal:
// : "${PICASAPY_REPO:?Állítsd a PICASAPY_REPO változót a helyi klónra}"
// mkdir -p .tmp/picasapy-backlight
// git -C "$PICASAPY_REPO" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -x -C .tmp/picasapy-backlight
// PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.tmp/picasapy-backlight/src python3 - <<'PY' > .tmp/picasapy-backlight/tabla.rs
// import logging
// import warnings
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// logging.disable(logging.CRITICAL)
// warnings.filterwarnings("ignore", category=RuntimeWarning)
// small = np.array([
//     [0,0,0],[1,0,0],[1,1,1],[2,3,4],[4,0,0],[4,0,1],[10,20,30],
//     [32,64,96],[81,139,204],[127,128,129],[200,80,20],[217,0,0],
//     [255,0,0],[0,255,0],[0,0,255],[254,255,255],[255,255,255],
// ], dtype=np.uint8)[None,:,:]
// cases = [
//     ("missing", "backlight=1;"), ("empty", "backlight=1,;"),
//     ("zero", "backlight=1,0;"),
//     ("rounding_tie", "backlight=1,0.41576904603375126;"),
//     ("midpoint", "backlight=1,0.5;"),
//     ("lower_out_of_range", "backlight=1,-0.5;"),
//     ("upper_edge", "backlight=1,1;"),
//     ("upper_out_of_range", "backlight=1,1.5;"),
//     ("non_numeric", "backlight=1,nope;"), ("nan", "backlight=1,nan;"),
//     ("positive_infinity", "backlight=1,inf;"),
//     ("negative_infinity", "backlight=1,-inf;"),
//     ("overflow_to_infinity", "backlight=1,1e999;"),
//     ("trailing_empty", "backlight=1,0.5,;"),
//     ("space_around", "backlight=1, 0.5 ;"),
//     ("tab_around", "backlight=1,\t0.5\t;"),
// ]
// print('const PICASAPY_TABLA: &str = r#"')
// for name, chain in cases:
//     output = apply_filters(small.copy(), tuple(parse_filters(chain))).image
//     print(f"{name}|{chain}|{small.tobytes().hex()}|{output.tobytes().hex()}")
// ramp = np.arange(256, dtype=np.uint8)
// ramp = np.stack([ramp,ramp,ramp], axis=-1)[None,:,:]
// chain = "backlight=1,0.41576904603375126;"
// output = apply_filters(ramp.copy(), tuple(parse_filters(chain))).image
// print(f"ramp_tie|{chain}|{ramp.tobytes().hex()}|{output.tobytes().hex()}")
// y,x = np.indices((768,1024), dtype=np.uint16)
// large = np.stack([(x*37+y*13+1)&255,(x*11+y*29+81)&255,
//                   (x*19+y*7+204)&255],axis=-1).astype(np.uint8)
// chain = "backlight=1,0.625;"
// output = apply_filters(large.copy(), tuple(parse_filters(chain))).image
// fnv, weighted = 0xcbf29ce484222325, 0
// for index, value in enumerate(output.reshape(-1)):
//     fnv = ((fnv ^ int(value)) * 0x100000001b3) & 0xffffffffffffffff
//     weighted = (weighted + (index + 1) * int(value)) & 0xffffffffffffffff
// print(f"large|{chain}|1024|768|{fnv:016x}|{weighted:016x}")
// print('"#;', end='')
// PY
// A parancs kimenete a következő beágyazott konstans teljes bájtsora.
const PICASAPY_TABLA: &str = r#"
missing|backlight=1;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
empty|backlight=1,;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
zero|backlight=1,0;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
rounding_tie|backlight=1,0.41576904603375126;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|000000030000030303070a0c0c00000c0003192b3c39658c6aa9eea0a1a2f77224ff0000ff000000ff000000fffeffffffffff
midpoint|backlight=1,0.5;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|000000050000050505090d101000001000051f3446416f9870b1f5a8a9aaff7b29ff0000ff000000ff000000fffeffffffffff
lower_out_of_range|backlight=1,-0.5;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
upper_edge|backlight=1,1;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000003000003030303f49515200005200306d8ea690c1e7a1dcffd9dadbffbf67ff0000ff000000ff000000fffeffffffffff
upper_out_of_range|backlight=1,1.5;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000003000003030303f49515200005200306d8ea690c1e7a1dcffd9dadbffbf67ff0000ff000000ff000000fffeffffffffff
non_numeric|backlight=1,nope;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
nan|backlight=1,nan;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000000000000000000000000000000000001020810182c4c703f40414b1e072e00003f0000007f0000003ffdfefeffffff
positive_infinity|backlight=1,inf;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000003000003030303f49515200005200306d8ea690c1e7a1dcffd9dadbffbf67ff0000ff000000ff000000fffeffffffffff
negative_infinity|backlight=1,-inf;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
overflow_to_infinity|backlight=1,1e999;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000003000003030303f49515200005200306d8ea690c1e7a1dcffd9dadbffbf67ff0000ff000000ff000000fffeffffffffff
trailing_empty|backlight=1,0.5,;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|000000050000050505090d101000001000051f3446416f9870b1f5a8a9aaff7b29ff0000ff000000ff000000fffeffffffffff
space_around|backlight=1, 0.5 ;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|000000050000050505090d101000001000051f3446416f9870b1f5a8a9aaff7b29ff0000ff000000ff000000fffeffffffffff
tab_around|backlight=1,	0.5	;|0000000100000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|000000050000050505090d101000001000051f3446416f9870b1f5a8a9aaff7b29ff0000ff000000ff000000fffeffffffffff
ramp_tie|backlight=1,0.41576904603375126;|0000000101010202020303030404040505050606060707070808080909090a0a0a0b0b0b0c0c0c0d0d0d0e0e0e0f0f0f1010101111111212121313131414141515151616161717171818181919191a1a1a1b1b1b1c1c1c1d1d1d1e1e1e1f1f1f2020202121212222222323232424242525252626262727272828282929292a2a2a2b2b2b2c2c2c2d2d2d2e2e2e2f2f2f3030303131313232323333333434343535353636363737373838383939393a3a3a3b3b3b3c3c3c3d3d3d3e3e3e3f3f3f4040404141414242424343434444444545454646464747474848484949494a4a4a4b4b4b4c4c4c4d4d4d4e4e4e4f4f4f5050505151515252525353535454545555555656565757575858585959595a5a5a5b5b5b5c5c5c5d5d5d5e5e5e5f5f5f6060606161616262626363636464646565656666666767676868686969696a6a6a6b6b6b6c6c6c6d6d6d6e6e6e6f6f6f7070707171717272727373737474747575757676767777777878787979797a7a7a7b7b7b7c7c7c7d7d7d7e7e7e7f7f7f8080808181818282828383838484848585858686868787878888888989898a8a8a8b8b8b8c8c8c8d8d8d8e8e8e8f8f8f9090909191919292929393939494949595959696969797979898989999999a9a9a9b9b9b9c9c9c9d9d9d9e9e9e9f9f9fa0a0a0a1a1a1a2a2a2a3a3a3a4a4a4a5a5a5a6a6a6a7a7a7a8a8a8a9a9a9aaaaaaabababacacacadadadaeaeaeafafafb0b0b0b1b1b1b2b2b2b3b3b3b4b4b4b5b5b5b6b6b6b7b7b7b8b8b8b9b9b9babababbbbbbbcbcbcbdbdbdbebebebfbfbfc0c0c0c1c1c1c2c2c2c3c3c3c4c4c4c5c5c5c6c6c6c7c7c7c8c8c8c9c9c9cacacacbcbcbcccccccdcdcdcecececfcfcfd0d0d0d1d1d1d2d2d2d3d3d3d4d4d4d5d5d5d6d6d6d7d7d7d8d8d8d9d9d9dadadadbdbdbdcdcdcdddddddedededfdfdfe0e0e0e1e1e1e2e2e2e3e3e3e4e4e4e5e5e5e6e6e6e7e7e7e8e8e8e9e9e9eaeaeaebebebecececedededeeeeeeefefeff0f0f0f1f1f1f2f2f2f3f3f3f4f4f4f5f5f5f6f6f6f7f7f7f8f8f8f9f9f9fafafafbfbfbfcfcfcfdfdfdfefefeffffff|0000000303030707070a0a0a0c0c0c0f0f0f1111111313131616161818181a1a1a1c1c1c1e1e1e1f1f1f2121212323232525252727272828282a2a2a2b2b2b2d2d2d2f2f2f3030303232323333333535353636363838383a3a3a3b3b3b3c3c3c3d3d3d3f3f3f4141414141414343434444444646464747474848484a4a4a4b4b4b4c4c4c4d4d4d4f4f4f5050505151515252525353535555555656565757575858585a5a5a5a5a5a5c5c5c5d5d5d5e5e5e5f5f5f6060606262626262626363636565656666666767676868686969696a6a6a6b6b6b6c6c6c6d6d6d6e6e6e6f6f6f7070707171717272727474747474747575757777777777777878787a7a7a7a7a7a7b7b7b7c7c7c7d7d7d7e7e7e7f7f7f8080808181818282828383838484848585858686868686868888888888888989898a8a8a8b8b8b8c8c8c8d8d8d8e8e8e8f8f8f9090909090909191919393939393939494949595959696969797979898989898989999999a9a9a9b9b9b9c9c9c9d9d9d9d9d9d9e9e9e9f9f9fa0a0a0a1a1a1a1a1a1a2a2a2a3a3a3a4a4a4a5a5a5a6a6a6a6a6a6a7a7a7a8a8a8a9a9a9aaaaaaaaaaaaabababacacacadadadaeaeaeafafafafafafb0b0b0b1b1b1b1b1b1b3b3b3b3b3b3b4b4b4b5b5b5b6b6b6b6b6b6b7b7b7b8b8b8b9b9b9bababababababbbbbbbcbcbcbcbcbcbdbdbdbebebebfbfbfc0c0c0c0c0c0c1c1c1c2c2c2c2c2c2c3c3c3c4c4c4c5c5c5c6c6c6c6c6c6c7c7c7c8c8c8c8c8c8c9c9c9cacacacbcbcbcbcbcbcccccccdcdcdcececececececfcfcfd0d0d0d1d1d1d1d1d1d2d2d2d3d3d3d3d3d3d4d4d4d5d5d5d6d6d6d6d6d6d7d7d7d8d8d8d9d9d9d9d9d9dadadadbdbdbdbdbdbdcdcdcdddddddddddddedededfdfdfe0e0e0e0e0e0e1e1e1e2e2e2e3e3e3e3e3e3e4e4e4e5e5e5e5e5e5e6e6e6e7e7e7e7e7e7e8e8e8e9e9e9eaeaeaeaeaeaebebebececececececedededeeeeeeefefefefefeff0f0f0f1f1f1f1f1f1f2f2f2f3f3f3f3f3f3f4f4f4f5f5f5f5f5f5f6f6f6f7f7f7f8f8f8f8f8f8f9f9f9fafafafafafafbfbfbfcfcfcfcfcfcfdfdfdfefefeffffff
large|backlight=1,0.625;|1024|768|9f9392934d9b9ef5|0001ac7ce621cd60
"#;

#[cfg(test)]
mod tesztek {
    use super::{mennyiseg, PICASAPY_TABLA};
    use crate::Hiba;
    use image::{Rgb, RgbImage};
    use std::error::Error;
    use std::io;

    fn parameterek(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    fn kep_hexbol(hex: &str) -> Result<RgbImage, Box<dyn Error>> {
        let adatok: Vec<u8> = hex
            .as_bytes()
            .chunks(2)
            .map(|par| -> Result<u8, Box<dyn Error>> {
                let hex = std::str::from_utf8(par)?;
                Ok(u8::from_str_radix(hex, 16)?)
            })
            .collect::<Result<_, _>>()?;
        assert_eq!(adatok.len() % 3, 0, "Nem teljes RGB pixel a táblában");
        let kep = RgbImage::from_raw((adatok.len() / 3) as u32, 1, adatok)
            .ok_or_else(|| io::Error::other("Nem készíthető RGB kép a táblából"))?;
        Ok(kep)
    }

    fn nagy_kep() -> RgbImage {
        RgbImage::from_fn(1024, 768, |x, y| {
            let x = u64::from(x);
            let y = u64::from(y);
            Rgb([
                ((x * 37 + y * 13 + 1) & 255) as u8,
                ((x * 11 + y * 29 + 81) & 255) as u8,
                ((x * 19 + y * 7 + 204) & 255) as u8,
            ])
        })
    }

    fn ellenorzoosszegek(kep: &RgbImage) -> (u64, u64) {
        let mut fnv = 0xcbf2_9ce4_8422_2325_u64;
        let mut sulyozott = 0_u64;
        for (index, ertek) in kep.as_raw().iter().copied().enumerate() {
            fnv = (fnv ^ u64::from(ertek)).wrapping_mul(0x0000_0100_0000_01b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(ertek));
        }
        (fnv, sulyozott)
    }

    #[test]
    fn backlight_nev_es_lanc_nev_a_regiszter_neve() {
        assert_eq!(super::NEV, "backlight");
        assert_eq!(super::LANC_NEV, "backlight");
    }

    #[test]
    fn hianyzo_es_ures_parameternel_nulla_az_alapertelmezett_mennyiseg() {
        assert_eq!(mennyiseg(&[]), Ok(0.0));
        assert_eq!(mennyiseg(&parameterek(&[""])), Ok(0.0));
        assert_eq!(mennyiseg(&parameterek(&["  "])), Ok(0.0));
    }

    #[test]
    fn a_kozos_szamolvaso_trimeli_a_szokozoket_es_tabokat() {
        assert_eq!(mennyiseg(&parameterek(&[" 0.5 "])), Ok(0.5));
        assert_eq!(mennyiseg(&parameterek(&["\t0.5\t"])), Ok(0.5));
    }

    #[test]
    fn nem_szamszeru_parameternel_hibat_ad() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            mennyiseg(&parameterek(&["nope"])),
            Err(Hiba::HibasParameter {
                effekt: "backlight".to_owned(),
                ok: "nope".to_owned(),
            })
        );
        let bemenet = kep_hexbol("518bcc")?;
        assert_eq!(
            crate::alkalmaz("backlight=1,nope;", &bemenet),
            Ok(bemenet)
        );
        Ok(())
    }

    #[test]
    fn a_mennyiseget_a_lanc_regisztertartomanyara_vagja() {
        assert_eq!(mennyiseg(&parameterek(&["-0.5"])), Ok(0.0));
        assert_eq!(mennyiseg(&parameterek(&["0"])), Ok(0.0));
        assert_eq!(mennyiseg(&parameterek(&["1"])), Ok(1.0));
        assert_eq!(mennyiseg(&parameterek(&["1.5"])), Ok(1.0));
        assert_eq!(mennyiseg(&parameterek(&["inf"])), Ok(1.0));
        assert_eq!(mennyiseg(&parameterek(&["-inf"])), Ok(0.0));
        assert!(matches!(
            mennyiseg(&parameterek(&["nan"])),
            Ok(ertek) if ertek.is_nan()
        ));
    }

    #[test]
    fn az_elso_mezot_olvassa_es_a_zaro_ures_mezot_elviseli() {
        assert_eq!(mennyiseg(&parameterek(&["0.5", ""])), Ok(0.5));
    }

    #[test]
    fn hibas_parametreszamnal_a_picarust_lanc_elvagja_a_kovetkezo_lepest(
    ) -> Result<(), Box<dyn Error>> {
        let bemenet = kep_hexbol("518bcc")?;
        assert_eq!(
            crate::alkalmaz_szigoruan("backlight=1;", &bemenet),
            Ok(bemenet.clone())
        );
        let lanc = "backlight=1,0.5,0.25;Invert=1;";
        assert_eq!(crate::alkalmaz(lanc, &bemenet), Ok(bemenet.clone()));
        assert!(matches!(
            crate::alkalmaz_szigoruan(lanc, &bemenet),
            Err(Hiba::HibasLanc(_))
        ));
        Ok(())
    }

    #[test]
    fn picasapy_teljes_lanc_tabla_kimenete_bajtra_egyezik() -> Result<(), Box<dyn Error>> {
        let mut esetek = 0;
        for sor in PICASAPY_TABLA.lines().filter(|sor| !sor.is_empty()) {
            let mezok: Vec<&str> = sor.split('|').collect();
            match mezok.as_slice() {
                [azon, lanc, bemenet, vart] => {
                    let bemenet = kep_hexbol(bemenet)?;
                    let vart = kep_hexbol(vart)?;
                    assert_eq!(
                        crate::alkalmaz(lanc, &bemenet),
                        Ok(vart),
                        "PicasaPy teljes lánc eltérés: {azon}, {lanc}"
                    );
                    esetek += 1;
                }
                ["large", lanc, "1024", "768", fnv, sulyozott] => {
                    let vart_fnv = u64::from_str_radix(fnv, 16)?;
                    let vart_sulyozott = u64::from_str_radix(sulyozott, 16)?;
                    let kimenet = crate::alkalmaz(lanc, &nagy_kep())?;
                    assert_eq!(kimenet.dimensions(), (1024, 768));
                    assert_eq!(ellenorzoosszegek(&kimenet), (vart_fnv, vart_sulyozott));
                    esetek += 1;
                }
                _ => return Err(io::Error::other(format!("Hibás PicasaPy táblasor: {sor}")).into()),
            }
        }
        assert!(esetek >= 15, "A PicasaPy táblája hiányos");
        Ok(())
    }
}
