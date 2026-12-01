// A PicasaPy 25 százalékos, fix automatikus derítőfénye.
pub const NEV: &str = "autobacklight";
pub const LANC_NEV: &str = "autobacklight";

const EROSSEG: f64 = 0.25;

pub fn alkalmaz(
    kep: &image::RgbImage,
    _parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    Ok(super::_effekt_fill::alkalmaz_erosseget(kep, EROSSEG))
}

/*
A beágyazott táblát a PicasaPy 0740144f teljes `parse_filters` + `apply_filters`
lánca méri. A parancs a PicasaPy helyi klónjától a rögzített commitot bontja ki,
a táblázatot nem olvassa. A `PICAPY_SRC` változó a klónra mutasson.

A PicaRust repó gyökeréből futtasd:

: "${PICAPY_SRC:?Állítsd a PICAPY_SRC változót egy helyi PicasaPy-klónra}"
mkdir -p .tmp/autobacklight-173/picasapy-src

git -C "$PICAPY_SRC" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy |
    tar -x -C .tmp/autobacklight-173/picasapy-src

PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.tmp/autobacklight-173/picasapy-src/src python3 - <<'PY' > .tmp/autobacklight-173/picasapy-tabla.rs
from __future__ import annotations

import numpy as np
from picasapy.ini.filters import parse_filters
from picasapy.render.chain import apply_filters

kis_rgb = np.array(
    [[0, 0, 0], [1, 1, 1], [2, 3, 4], [4, 0, 0], [4, 0, 1], [10, 20, 30],
     [32, 64, 96], [81, 139, 204], [127, 128, 129], [200, 80, 20], [217, 0, 0],
     [255, 0, 0], [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255]],
    dtype=np.uint8,
)[None, :, :]
szurke_rampa = np.repeat(np.arange(256, dtype=np.uint8)[None, :, None], 3, axis=2)
parameterek = [
    ("hianyzo", None), ("ures", ""), ("rovid_szinalaku", "f"),
    ("hosszu_szinalaku", "f" * 64), ("nem_hex", "zzzzzz"),
    ("nem_szamszeru", "nope"), ("szam_tartomanyon_kivul_alul", "-999999"),
    ("szam_tartomanyon_kivul_felul", "999999"), ("nan", "nan"),
    ("vegtelen", "inf"), ("negativ_vegtelen", "-inf"),
    ("tulcsordulas", "1e999"), ("zaroures", "0.25,"),
]

def sor(nev: str, lanc: str, kep: np.ndarray, fajta: str) -> None:
    jelentes = apply_filters(kep.copy(), parse_filters(lanc))
    kimenet = jelentes[0]
    allapot = "kimarad" if "autobacklight" in jelentes[1] else "lefut"
    print(f"{fajta}|{nev}|{lanc}|{allapot}|{kep.tobytes().hex()}|{kimenet.tobytes().hex()}")

def ellenorzoosszeg(adatok: bytes) -> tuple[str, str]:
    fnv = 0xcbf29ce484222325
    sulyozott = 0
    for index, bajt in enumerate(adatok):
        fnv = ((fnv ^ bajt) * 0x100000001b3) & 0xffffffffffffffff
        sulyozott = (sulyozott + (index + 1) * bajt) & 0xffffffffffffffff
    return f"{fnv:016x}", f"{sulyozott:016x}"

print('const PICASAPY_TABLA: &str = r#"')
print("# PicasaPy 0740144f: parse_filters -> apply_filters, teljes lánc")
print("# C és P sorok teljes RGB-bájtsorozata; L sor: 1024x768 teljes képkimeneti ellenőrzőösszeg.")
print("# A nem üres extra paraméteres láncsorokat a PicasaPy-regiszter kihagyja.")
sor("kis_rgb", "autobacklight=1;", kis_rgb, "C")
sor("szurke_rampa", "autobacklight=1;", szurke_rampa, "C")
for nev, ertek in parameterek:
    lanc = "autobacklight=1;" if ertek is None else f"autobacklight=1,{ertek};"
    sor(nev, lanc, kis_rgb, "P")
y, x = np.indices((768, 1024), dtype=np.uint32)
nagy = np.stack(((x * 37 + y * 13 + 1) & 255,
                  (x * 11 + y * 29 + 81) & 255,
                  (x * 19 + y * 7 + 204) & 255), axis=2).astype(np.uint8)
nagy_kimenet = apply_filters(nagy.copy(), parse_filters("autobacklight=1;"))[0]
bemeneti_fnv, bemeneti_suly = ellenorzoosszeg(nagy.tobytes())
kimeneti_fnv, kimeneti_suly = ellenorzoosszeg(nagy_kimenet.tobytes())
print(f"L|nagy_1024x768|1024|768|{bemeneti_fnv}|{kimeneti_fnv}|{bemeneti_suly}|{kimeneti_suly}")
print('"#;')
PY

A stdout az egész beágyazott Rust deklaráció, az összes táblasorral. A fájl
sorait ellenőrzés után másold a `PICASAPY_TABLA` deklaráció helyére.
*/

#[cfg(test)]
const PICASAPY_TABLA: &str = r#"
# PicasaPy 0740144f: parse_filters -> apply_filters, teljes lánc
# C és P sorok teljes RGB-bájtsorozata; L sor: 1024x768 teljes képkimeneti ellenőrzőösszeg.
# A nem üres extra paraméteres láncsorokat a PicasaPy-regiszter kihagyja.
C|kis_rgb|autobacklight=1;|lefut|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|000000010101030507070000070001111f2d2c53785e9cdf919293e3621cfc0000ff000000ff000000fffeffffffffff
C|szurke_rampa|autobacklight=1;|lefut|0000000101010202020303030404040505050606060707070808080909090a0a0a0b0b0b0c0c0c0d0d0d0e0e0e0f0f0f1010101111111212121313131414141515151616161717171818181919191a1a1a1b1b1b1c1c1c1d1d1d1e1e1e1f1f1f2020202121212222222323232424242525252626262727272828282929292a2a2a2b2b2b2c2c2c2d2d2d2e2e2e2f2f2f3030303131313232323333333434343535353636363737373838383939393a3a3a3b3b3b3c3c3c3d3d3d3e3e3e3f3f3f4040404141414242424343434444444545454646464747474848484949494a4a4a4b4b4b4c4c4c4d4d4d4e4e4e4f4f4f5050505151515252525353535454545555555656565757575858585959595a5a5a5b5b5b5c5c5c5d5d5d5e5e5e5f5f5f6060606161616262626363636464646565656666666767676868686969696a6a6a6b6b6b6c6c6c6d6d6d6e6e6e6f6f6f7070707171717272727373737474747575757676767777777878787979797a7a7a7b7b7b7c7c7c7d7d7d7e7e7e7f7f7f8080808181818282828383838484848585858686868787878888888989898a8a8a8b8b8b8c8c8c8d8d8d8e8e8e8f8f8f9090909191919292929393939494949595959696969797979898989999999a9a9a9b9b9b9c9c9c9d9d9d9e9e9e9f9f9fa0a0a0a1a1a1a2a2a2a3a3a3a4a4a4a5a5a5a6a6a6a7a7a7a8a8a8a9a9a9aaaaaaabababacacacadadadaeaeaeafafafb0b0b0b1b1b1b2b2b2b3b3b3b4b4b4b5b5b5b6b6b6b7b7b7b8b8b8b9b9b9babababbbbbbbcbcbcbdbdbdbebebebfbfbfc0c0c0c1c1c1c2c2c2c3c3c3c4c4c4c5c5c5c6c6c6c7c7c7c8c8c8c9c9c9cacacacbcbcbcccccccdcdcdcecececfcfcfd0d0d0d1d1d1d2d2d2d3d3d3d4d4d4d5d5d5d6d6d6d7d7d7d8d8d8d9d9d9dadadadbdbdbdcdcdcdddddddedededfdfdfe0e0e0e1e1e1e2e2e2e3e3e3e4e4e4e5e5e5e6e6e6e7e7e7e8e8e8e9e9e9eaeaeaebebebecececedededeeeeeeefefeff0f0f0f1f1f1f2f2f2f3f3f3f4f4f4f5f5f5f6f6f6f7f7f7f8f8f8f9f9f9fafafafbfbfbfcfcfcfdfdfdfefefeffffff|0000000101010303030505050707070909090b0b0b0c0c0c0e0e0e0f0f0f1111111313131414141616161717171919191a1a1a1c1c1c1d1d1d1e1e1e1f1f1f2020202222222323232525252626262727272929292a2a2a2b2b2b2c2c2c2d2d2d2e2e2e3030303131313232323434343535353636363737373838383939393b3b3b3c3c3c3d3d3d3f3f3f3f3f3f4040404141414343434444444545454747474747474848484949494b4b4b4c4c4c4d4d4d4e4e4e4f4f4f5050505151515252525353535555555555555656565757575959595a5a5a5b5b5b5c5c5c5c5c5c5e5e5e5f5f5f6060606161616262626363636464646565656666666767676868686969696a6a6a6b6b6b6c6c6c6d6d6d6e6e6e6f6f6f7070707171717272727373737474747575757676767777777777777979797a7a7a7b7b7b7c7c7c7c7c7c7d7d7d7f7f7f8080808080808181818282828383838484848585858686868787878888888989898a8a8a8a8a8a8c8c8c8d8d8d8e8e8e8e8e8e8f8f8f9090909191919292929393939494949595959696969797979797979898989999999a9a9a9b9b9b9c9c9c9d9d9d9e9e9e9f9f9fa0a0a0a0a0a0a1a1a1a3a3a3a3a3a3a4a4a4a5a5a5a6a6a6a7a7a7a8a8a8a8a8a8a9a9a9aaaaaaabababacacacadadadaeaeaeafafafb0b0b0b0b0b0b1b1b1b2b2b2b3b3b3b4b4b4b5b5b5b6b6b6b7b7b7b7b7b7b8b8b8b9b9b9babababbbbbbbcbcbcbcbcbcbdbdbdbebebebfbfbfc0c0c0c1c1c1c2c2c2c3c3c3c3c3c3c4c4c4c5c5c5c6c6c6c7c7c7c8c8c8c8c8c8c9c9c9cacacacbcbcbcccccccdcdcdcececececececfcfcfd0d0d0d1d1d1d2d2d2d3d3d3d3d3d3d4d4d4d5d5d5d6d6d6d7d7d7d8d8d8d9d9d9d9d9d9dadadadbdbdbdcdcdcdddddddededededededfdfdfe0e0e0e1e1e1e2e2e2e2e2e2e3e3e3e4e4e4e5e5e5e6e6e6e7e7e7e7e7e7e8e8e8e9e9e9eaeaeaebebebececececececedededeeeeeeefefeff0f0f0f1f1f1f1f1f1f2f2f2f3f3f3f4f4f4f5f5f5f5f5f5f6f6f6f7f7f7f8f8f8f9f9f9fafafafafafafbfbfbfcfcfcfdfdfdfefefeffffff
P|hianyzo|autobacklight=1;|lefut|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|000000010101030507070000070001111f2d2c53785e9cdf919293e3621cfc0000ff000000ff000000fffeffffffffff
P|ures|autobacklight=1,;|lefut|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|000000010101030507070000070001111f2d2c53785e9cdf919293e3621cfc0000ff000000ff000000fffeffffffffff
P|rovid_szinalaku|autobacklight=1,f;|kimarad|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
P|hosszu_szinalaku|autobacklight=1,ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff;|kimarad|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
P|nem_hex|autobacklight=1,zzzzzz;|kimarad|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
P|nem_szamszeru|autobacklight=1,nope;|kimarad|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
P|szam_tartomanyon_kivul_alul|autobacklight=1,-999999;|kimarad|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
P|szam_tartomanyon_kivul_felul|autobacklight=1,999999;|kimarad|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
P|nan|autobacklight=1,nan;|kimarad|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
P|vegtelen|autobacklight=1,inf;|kimarad|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
P|negativ_vegtelen|autobacklight=1,-inf;|kimarad|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
P|tulcsordulas|autobacklight=1,1e999;|kimarad|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
P|zaroures|autobacklight=1,0.25,;|kimarad|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff|0000000101010203040400000400010a141e204060518bcc7f8081c85014d90000ff000000ff000000fffeffffffffff
L|nagy_1024x768|1024|768|1222f28df69a8325|fcca85efad2adc05|000142bc08f70000|000167d19bb3f328
"#;

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, EROSSEG, LANC_NEV, NEV, PICASAPY_TABLA};
    use crate::{alkalmaz as lanc_alkalmaz, lanc};
    use image::{Rgb, RgbImage};
    use std::error::Error;
    use std::io;

    const BEMENET_BORTON: &[u8] = include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png");
    const BEMENET_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png");
    const ELVARAS_BORTON: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/autobacklight/alap__borton.png");
    const ELVARAS_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/autobacklight/alap__szinatmenet.png");

    fn hex_bajtok(hex: &str) -> Result<Vec<u8>, Box<dyn Error>> {
        hex
            .as_bytes()
            .chunks(2)
            .map(|par| -> Result<u8, Box<dyn Error>> {
                Ok(u8::from_str_radix(std::str::from_utf8(par)?, 16)?)
            })
            .collect::<Result<_, _>>()
    }

    fn kep_hexbol(hex: &str) -> Result<RgbImage, Box<dyn Error>> {
        let adatok = hex_bajtok(hex)?;
        if adatok.len() % 3 != 0 {
            return Err(Box::new(io::Error::other("Nem teljes RGB pixel a táblában")));
        }
        let szelesseg = u32::try_from(adatok.len() / 3)?;
        RgbImage::from_raw(szelesseg, 1, adatok)
            .ok_or_else(|| Box::new(io::Error::other("Nem készíthető RGB kép")) as Box<dyn Error>)
    }

    fn assert_kep_egyezik(kapott: &RgbImage, elvart: &RgbImage, nev: &str) {
        let eltero_pixelek = kapott
            .pixels()
            .zip(elvart.pixels())
            .filter(|(kapott, elvart)| kapott != elvart)
            .count();
        assert!(
            kapott.dimensions() == elvart.dimensions() && kapott.as_raw() == elvart.as_raw(),
            "{nev}: kapott méret {:?}, elvárt méret {:?}, eltérő pixel: {eltero_pixelek}",
            kapott.dimensions(),
            elvart.dimensions()
        );
    }

    fn kep_pngbol(adatok: &[u8]) -> Result<RgbImage, Box<dyn Error>> {
        Ok(image::load_from_memory(adatok)?.to_rgb8())
    }

    fn ellenorzoosszeg(kep: &RgbImage) -> (u64, u64) {
        let mut fnv = 0xcbf2_9ce4_8422_2325_u64;
        let mut sulyozott = 0_u64;
        for (index, bajt) in kep.as_raw().iter().copied().enumerate() {
            fnv = (fnv ^ u64::from(bajt)).wrapping_mul(0x0000_0100_0000_01b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(bajt));
        }
        (fnv, sulyozott)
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

    #[test]
    fn autobacklight_nev_es_lancnev_kanonikus() {
        assert_eq!(NEV, "autobacklight");
        assert_eq!(LANC_NEV, "autobacklight");
        assert_eq!(EROSSEG, 0.25);
    }

    #[test]
    fn autobacklight_picasapy_teljes_lanc_tabla_egyezik() -> Result<(), Box<dyn Error>> {
        let mut mertek = 0;
        for sor in PICASAPY_TABLA
            .lines()
            .filter(|sor| sor.starts_with("C|") || sor.starts_with("P|"))
        {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 6, "Hibás táblasor: {sor}");
            let bemenet = kep_hexbol(mezok[4])?;
            let elvart = kep_hexbol(mezok[5])?;
            let lanc_eredmeny = lanc::ertelmez(mezok[2]);
            let kimenet = lanc_alkalmaz(mezok[2], &bemenet)?;
            assert_kep_egyezik(&kimenet, &elvart, mezok[1]);
            assert!(
                mezok[3] == "lefut" || mezok[3] == "kimarad",
                "Ismeretlen mérési állapot: {}",
                mezok[3]
            );
            if mezok[3] == "lefut" {
                assert_eq!(lanc_eredmeny.elvagva, None, "{}", mezok[1]);
                assert_eq!(lanc_eredmeny.lepesek.len(), 1, "{}", mezok[1]);
            } else {
                assert!(lanc_eredmeny.elvagva.is_some(), "{}", mezok[1]);
                assert!(lanc_eredmeny.lepesek.is_empty(), "{}", mezok[1]);
                assert_eq!(kimenet, bemenet, "{}", mezok[1]);
            }
            mertek += 1;
        }
        assert_eq!(mertek, 15, "A teljes mérőtáblának minden sora fusson");
        Ok(())
    }

    #[test]
    fn autobacklight_kezelo_figyelmen_kivul_hagyja_a_parametereket(
    ) -> Result<(), Box<dyn Error>> {
        let kis_sor = PICASAPY_TABLA
            .lines()
            .find(|sor| sor.starts_with("C|kis_rgb|"))
            .ok_or_else(|| io::Error::other("Hiányzik a kis RGB mérősor"))?;
        let kis_mezok: Vec<_> = kis_sor.split('|').collect();
        let bemenet = kep_hexbol(kis_mezok[4])?;
        let elvart = kep_hexbol(kis_mezok[5])?;
        for sor in PICASAPY_TABLA.lines().filter(|sor| sor.starts_with("P|")) {
            let mezok: Vec<_> = sor.split('|').collect();
            let mezok_lancja = mezok[2]
                .split_once('=')
                .ok_or_else(|| io::Error::other("Hiányzik az egyenlőségjel"))?
                .1
                .trim_end_matches(';');
            let parameterek: Vec<String> = mezok_lancja
                .split(',')
                .skip(1)
                .map(str::to_owned)
                .collect();
            let kimenet = alkalmaz(&bemenet, &parameterek)?;
            assert_kep_egyezik(&kimenet, &elvart, mezok[1]);
        }
        Ok(())
    }

    #[test]
    fn autobacklight_nagy_kepen_a_teljes_kimeneti_ellenorzoosszeg_egyezik(
    ) -> Result<(), Box<dyn Error>> {
        let sor = PICASAPY_TABLA
            .lines()
            .find(|sor| sor.starts_with("L|nagy_1024x768|"))
            .ok_or_else(|| io::Error::other("Hiányzik a nagy képes mérősor"))?;
        let mezok: Vec<_> = sor.split('|').collect();
        assert_eq!(mezok.len(), 8);
        let kep = nagy_kep();
        assert_eq!(kep.dimensions(), (mezok[2].parse()?, mezok[3].parse()?));
        assert_eq!(ellenorzoosszeg(&kep), (u64::from_str_radix(mezok[4], 16)?, u64::from_str_radix(mezok[6], 16)?));
        let kimenet = lanc_alkalmaz("autobacklight=1;", &kep)?;
        assert_eq!(ellenorzoosszeg(&kimenet), (u64::from_str_radix(mezok[5], 16)?, u64::from_str_radix(mezok[7], 16)?));
        Ok(())
    }

    #[test]
    fn autobacklight_rogzitett_teljes_lanc_elvarasok_egyeznek() -> Result<(), Box<dyn Error>> {
        let esetek = [
            ("borton", BEMENET_BORTON, ELVARAS_BORTON),
            ("szinatmenet", BEMENET_SZINATMENET, ELVARAS_SZINATMENET),
        ];
        for (nev, bemenet, elvaras) in esetek {
            let bemenet = kep_pngbol(bemenet)?;
            let elvaras = kep_pngbol(elvaras)?;
            assert!(
                bemenet.as_raw() != elvaras.as_raw(),
                "{nev}: a mérce nem gyakorolná az effektet"
            );
            let kimenet = lanc_alkalmaz("autobacklight=1;", &bemenet)?;
            assert_kep_egyezik(&kimenet, &elvaras, nev);
        }
        Ok(())
    }

    #[test]
    fn autobacklight_tobbletparameternel_a_lanc_prefixnel_elvag() {
        let kep = RgbImage::from_pixel(1, 1, Rgb([81, 139, 204]));
        let lancszoveg = "autobacklight=1,nan;Invert=1;";
        let ertelmezett = lanc::ertelmez(lancszoveg);

        assert!(ertelmezett.elvagva.is_some());
        assert!(ertelmezett.lepesek.is_empty());
        assert_eq!(lanc_alkalmaz(lancszoveg, &kep), Ok(kep));
    }
}
