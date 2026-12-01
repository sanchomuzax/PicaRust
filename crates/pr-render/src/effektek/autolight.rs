// A PicasaPy hisztogram alapú automatikus fényerő- és kontraszthúzása.

/*
Önálló mérőtábla-előállító parancs a repó gyökeréből. A `PICAPY_SRC`
környezeti változó a PicasaPy helyi klónjára mutasson. A parancs a teljes
táblát írja stdout-ra, a táblázatot nem olvassa vissza.

mkdir -p .tmp/autolight-159/picasapy-src &&
git -C "$PICAPY_SRC" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 |
    tar -x -C .tmp/autolight-159/picasapy-src &&
PYTHONPATH=.tmp/autolight-159/picasapy-src/src ${PYTHON:-python3} - <<'PY'
from __future__ import annotations

import numpy as np

from picasapy.ini.filters import parse_filters
from picasapy.render.chain import apply_filters

esetek = [
    ("sotet_egyszinu", "flat_dark", 1, 1, 0),
    ("vilagos_egyszinu", "flat_light", 1, 1, 0),
    ("semleges_egyszinu", "flat_neutral", 1, 1, 0),
    ("egy_az_egyben_1x1", "rgb_1x1", 1, 1, 0),
    ("sotet", "dark", 32, 16, 0),
    ("vilagos", "light", 32, 16, 0),
    ("kis_kontraszt", "low", 40, 20, 0),
    ("teljes_tartomany", "full", 16, 16, 0),
    ("fel_kerekites_0_5", "tails", 100, 1, 1),
    ("fel_kerekites_1_5_alatt", "tails", 300, 1, 1),
    ("fel_kerekites_1_5", "tails", 300, 1, 2),
    ("fel_kerekites_2_5_alatt", "tails", 500, 1, 1),
    ("fel_kerekites_2_5", "tails", 500, 1, 2),
    ("fel_kerekites_3_5_alatt", "tails", 700, 1, 3),
    ("fel_kerekites_3_5", "tails", 700, 1, 4),
    ("fekete_feher_kuszob_pontosan_400", "clip_tails", 400, 1, 2),
    ("nulla_fekete_reszleges_feherrel", "zero_partial", 500, 1, 2),
    ("nagy_320x240", "grid", 320, 240, 0),
    ("histogram_korlat_pontosan", "grid", 4095, 4097, 0),
    ("histogram_korlat_felett", "grid", 4096, 4096, 0),
]
parameterek = [
    ("hianyzo", None),
    ("zaro_ures", ""),
    ("szin_rovid", "f"),
    ("szin_hosszu", "f" * 64),
    ("szin_nem_hex", "zzzzzz"),
    ("szam", "2"),
    ("also_hataron_tul", "-999999"),
    ("felso_hataron_tul", "999999"),
    ("nan", "nan"),
    ("vegtelen", "inf"),
    ("negativ_vegtelen", "-inf"),
    ("tulcsordulas", "1e999"),
]

def merokep(minta: str, szelesseg: int, magassag: int, erv: int) -> np.ndarray:
    if minta == "flat_dark":
        return np.full((magassag, szelesseg, 3), (3, 2, 1), dtype=np.uint8)
    if minta == "flat_light":
        return np.full((magassag, szelesseg, 3), (251, 252, 253), dtype=np.uint8)
    if minta == "flat_neutral":
        return np.full((magassag, szelesseg, 3), (77, 77, 77), dtype=np.uint8)
    if minta == "rgb_1x1":
        return np.array([[[81, 139, 204]]], dtype=np.uint8)
    if minta in {"dark", "light", "low"}:
        yy, xx = np.indices((magassag, szelesseg), dtype=np.uint32)
        if minta == "dark":
            ertekek = (3 + (xx * 7 + yy * 11) % 41, 1 + (xx * 5 + yy * 3) % 29, 2 + (xx * 3 + yy * 5) % 37)
        elif minta == "light":
            ertekek = (214 + (xx * 7 + yy * 11) % 40, 216 + (xx * 5 + yy * 3) % 39, 211 + (xx * 3 + yy * 5) % 43)
        else:
            ertekek = (100 + (xx * 3 + yy * 7) % 43, 108 + (xx * 5 + yy * 11) % 39, 116 + (xx * 7 + yy * 13) % 37)
        return np.stack(ertekek, axis=2).astype(np.uint8)
    if minta == "full":
        ramp = np.arange(szelesseg * magassag, dtype=np.uint8).reshape(magassag, szelesseg)
        return np.repeat(ramp[:, :, None], 3, axis=2)
    if minta == "tails":
        kep = np.full((magassag, szelesseg, 3), (100, 120, 140), dtype=np.uint8)
        kep.reshape(-1, 3)[:erv] = (20, 25, 30)
        kep.reshape(-1, 3)[-erv:] = (230, 235, 240)
        return kep
    if minta == "clip_tails":
        kep = np.full((magassag, szelesseg, 3), (100, 120, 140), dtype=np.uint8)
        lapos = kep.reshape(-1, 3)
        lapos[0] = (0, 0, 0)
        lapos[1 : 1 + erv] = (20, 25, 30)
        lapos[-1] = (255, 255, 255)
        lapos[-1 - erv : -1] = (230, 235, 240)
        return kep
    if minta == "zero_partial":
        kep = np.full((magassag, szelesseg, 3), (100, 120, 140), dtype=np.uint8)
        kep.reshape(-1, 3)[:erv] = (0, 25, 30)
        kep.reshape(-1, 3)[-erv:] = (220, 235, 240)
        return kep
    if minta == "grid":
        xx = np.arange(szelesseg, dtype=np.uint32)[None, :]
        yy = np.arange(magassag, dtype=np.uint32)[:, None]
        kep = np.empty((magassag, szelesseg, 3), dtype=np.uint8)
        kep[:, :, 0] = (xx * 17 + yy * 13 + 19) % 250 + 3
        kep[:, :, 1] = (xx * 31 + yy * 7 + 37) % 250 + 3
        kep[:, :, 2] = (xx * 11 + yy * 23 + 59) % 250 + 3
        return kep
    raise ValueError(minta)

def lanc(parameter: str | None) -> str:
    return "autolight=1;" if parameter is None else f"autolight=1,{parameter};"

def meresi_sor(kep: np.ndarray, parameter: str | None) -> str:
    jelent = apply_filters(kep, parse_filters(lanc(parameter)))
    kimenet = jelent[0]
    if kimenet.shape != kep.shape:
        raise AssertionError((kep.shape, kimenet.shape))
    lut = np.zeros(256, dtype=np.uint8)
    jelen = np.zeros(256, dtype=np.bool_)
    for bemenet, eredmeny in zip(kep.reshape(-1), kimenet.reshape(-1), strict=True):
        if jelen[bemenet] and lut[bemenet] != eredmeny:
            raise AssertionError(f"Nem közös csatorna-LUT: {bemenet}")
        lut[bemenet] = eredmeny
        jelen[bemenet] = True
    lefedettseg = np.packbits(jelen, bitorder="little").tobytes().hex()
    allapot = "kimarad" if "autolight" in jelent[1] else "lefut"
    return f"{allapot},{lefedettseg},{lut.tobytes().hex()}"

print("# PicasaPy 0740144f teljes lánc: parse_filters -> apply_filters")
print("# Előállító parancs: az autolight.rs táblázata előtti önálló heredoc, teljes esetsorral")
print("# Minden M sor az adott teljes bemeneti képből mért közös csatorna-LUT.")
print("# Esetek: egyszínű sötét/világos/semleges, 1x1, sötét, világos, kis kontraszt, teljes tartomány;")
print("# x,5 küszöb 100/300/400/500/700 pixellel, nagy kép és az OpenCV hisztogram-korlát két oldala.")
print("# A 400 pixeles képen mindkét vágópontnál két pixel éri el pontosan a küszöböt;")
print("# egy-egy ritka 0 és 255 pixel a vágópontokon túli LUT-vágást méri.")
print("# Külön eset védi a 0 fekete pontot nem teljes fehérpont-tartománnyal.")
print("# Paraméteres esetek a kis kontrasztú képen; a rossz aritású lépés kihagyását rögzíti; a lánc elvágását külön teszt védi.")
for nev, minta, szelesseg, magassag, erv in esetek:
    print(f"C,{nev},{minta},{szelesseg},{magassag},{erv}")
for nev, ertek in parameterek:
    print(f"P,{nev},{'-' if ertek is None else ertek}")
for nev, minta, szelesseg, magassag, erv in esetek:
    kep = merokep(minta, szelesseg, magassag, erv)
    allapot, lefedettseg, lut = meresi_sor(kep, None).split(",")
    print(f"M,{nev},hianyzo,{allapot},{lefedettseg},{lut}", end="" if nev == esetek[-1][0] else "\n")
    if nev == "kis_kontraszt":
        for parameter_nev, parameter_ertek in parameterek[1:]:
            allapot, lefedettseg, lut = meresi_sor(kep, parameter_ertek).split(",")
            print(f"M,{nev},{parameter_nev},{allapot},{lefedettseg},{lut}")
PY
*/
/// A PicasaPy effekt belső neve.
pub const NEV: &str = "autolight";
pub const LANC_NEV: &str = "autolight";

const HISZTOGRAM_KUSZOB_OSZTO: u64 = 200;
const HISZTOGRAM_KUSZOB_MINIMUM: u64 = 1;
const HISZTOGRAM_SZINTEK: usize = 256;
const RGB_CSATORNAK: usize = 3;
const FIXPONT_BIT: u32 = 16;
const KIMENETI_MAXIMUM: i64 = 255;

pub fn alkalmaz(
    kep: &image::RgbImage,
    _parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let pixel_db = u64::from(kep.width()) * u64::from(kep.height());
    let kuszob = hisztogram_kuszob(pixel_db);
    let (fekete, feher) = vagopontok_ablakbol(kep, 0..kep.width(), 0..kep.height(), kuszob);

    if feher <= fekete {
        return Ok(kep.clone());
    }

    let lut = szint_lut(fekete, feher);
    Ok(alkalmaz_lutot(kep, &lut))
}

pub(super) fn vagopontok_ablakbol(
    kep: &image::RgbImage,
    oszlopok: std::ops::Range<u32>,
    sorok: std::ops::Range<u32>,
    kuszob: u64,
) -> (u8, u8) {
    let mut hisztogramok = [[0_u64; HISZTOGRAM_SZINTEK]; RGB_CSATORNAK];
    for y in sorok {
        for x in oszlopok.clone() {
            let pixel = kep.get_pixel(x, y);
            for (csatorna, ertek) in pixel.0.into_iter().enumerate() {
                hisztogramok[csatorna][usize::from(ertek)] += 1;
            }
        }
    }

    let mut fekete = u8::MAX;
    let mut feher = u8::MIN;
    for hisztogram in &hisztogramok {
        let (csatorna_fekete, csatorna_feher) = vagopontok(hisztogram, kuszob);
        fekete = fekete.min(csatorna_fekete);
        feher = feher.max(csatorna_feher);
    }
    (fekete, feher)
}

pub(super) fn alkalmaz_lutot(
    kep: &image::RgbImage,
    lut: &[u8; HISZTOGRAM_SZINTEK],
) -> image::RgbImage {
    let mut eredmeny = kep.clone();
    for (forras, cel) in kep.pixels().zip(eredmeny.pixels_mut()) {
        for (bemenet, kimenet) in forras.0.into_iter().zip(&mut cel.0) {
            *kimenet = lut[usize::from(bemenet)];
        }
    }
    eredmeny
}

pub(super) fn hisztogram_kuszob(pixel_db: u64) -> u64 {
    let also = pixel_db / HISZTOGRAM_KUSZOB_OSZTO;
    let maradek = pixel_db % HISZTOGRAM_KUSZOB_OSZTO;
    let fele = HISZTOGRAM_KUSZOB_OSZTO / 2;
    let kerekitett = if maradek > fele || (maradek == fele && also % 2 == 1) {
        also + 1
    } else {
        also
    };
    kerekitett.max(HISZTOGRAM_KUSZOB_MINIMUM)
}

pub(super) fn vagopontok(hisztogram: &[u64; HISZTOGRAM_SZINTEK], kuszob: u64) -> (u8, u8) {
    let mut osszeg = 0;
    let mut fekete = u8::MAX;
    for (ertek, darab) in hisztogram.iter().enumerate() {
        osszeg += *darab;
        if osszeg >= kuszob {
            fekete = ertek as u8;
            break;
        }
    }

    osszeg = 0;
    let mut feher = u8::MIN;
    for ertek in (0..hisztogram.len()).rev() {
        osszeg += hisztogram[ertek];
        if osszeg >= kuszob {
            feher = ertek as u8;
            break;
        }
    }
    (fekete, feher)
}

pub(super) fn szint_lut(fekete: u8, feher: u8) -> [u8; HISZTOGRAM_SZINTEK] {
    let tartomany = i64::from(feher) - i64::from(fekete);
    let erosites = (KIMENETI_MAXIMUM << FIXPONT_BIT) / tartomany;
    std::array::from_fn(|bemenet| {
        let szint = i64::try_from(bemenet).unwrap_or_default() - i64::from(fekete);
        let kimenet = (szint * erosites) >> FIXPONT_BIT;
        kimenet.clamp(0, KIMENETI_MAXIMUM) as u8
    })
}

#[cfg(test)]
mod tesztek {
    use std::collections::HashMap;

    use image::{Rgb, RgbImage};

    const BEMENET_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/alakzatok.png");
    const BEMENET_BORTON: &[u8] = include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png");
    const BEMENET_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png");
    const ELVART_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/autolight/alap__alakzatok.png");
    const ELVART_BORTON: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/autolight/alap__borton.png");
    const ELVART_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/autolight/alap__szinatmenet.png");

    const MEROTABLA: &str = r#"# PicasaPy 0740144f teljes lánc: parse_filters -> apply_filters
# Előállító parancs: az autolight.rs táblázata előtti önálló heredoc, teljes esetsorral
# Minden M sor az adott teljes bemeneti képből mért közös csatorna-LUT.
# Esetek: egyszínű sötét/világos/semleges, 1x1, sötét, világos, kis kontraszt, teljes tartomány;
# x,5 küszöb 100/300/400/500/700 pixellel, nagy kép és az OpenCV hisztogram-korlát két oldala.
# A 400 pixeles képen mindkét vágópontnál két pixel éri el pontosan a küszöböt;
# egy-egy ritka 0 és 255 pixel a vágópontokon túli LUT-vágást méri.
# Külön eset védi a 0 fekete pontot nem teljes fehérpont-tartománnyal.
# Paraméteres esetek a kis kontrasztú képen; a rossz aritású lépés kihagyását rögzíti; a lánc elvágását külön teszt védi.
C,sotet_egyszinu,flat_dark,1,1,0
C,vilagos_egyszinu,flat_light,1,1,0
C,semleges_egyszinu,flat_neutral,1,1,0
C,egy_az_egyben_1x1,rgb_1x1,1,1,0
C,sotet,dark,32,16,0
C,vilagos,light,32,16,0
C,kis_kontraszt,low,40,20,0
C,teljes_tartomany,full,16,16,0
C,fel_kerekites_0_5,tails,100,1,1
C,fel_kerekites_1_5_alatt,tails,300,1,1
C,fel_kerekites_1_5,tails,300,1,2
C,fel_kerekites_2_5_alatt,tails,500,1,1
C,fel_kerekites_2_5,tails,500,1,2
C,fel_kerekites_3_5_alatt,tails,700,1,3
C,fel_kerekites_3_5,tails,700,1,4
C,fekete_feher_kuszob_pontosan_400,clip_tails,400,1,2
C,nulla_fekete_reszleges_feherrel,zero_partial,500,1,2
C,nagy_320x240,grid,320,240,0
C,histogram_korlat_pontosan,grid,4095,4097,0
C,histogram_korlat_felett,grid,4096,4096,0
P,hianyzo,-
P,zaro_ures,
P,szin_rovid,f
P,szin_hosszu,ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
P,szin_nem_hex,zzzzzz
P,szam,2
P,also_hataron_tul,-999999
P,felso_hataron_tul,999999
P,nan,nan
P,vegtelen,inf
P,negativ_vegtelen,-inf
P,tulcsordulas,1e999
M,sotet_egyszinu,hianyzo,lefut,0e00000000000000000000000000000000000000000000000000000000000000,00007fff000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,vilagos_egyszinu,hianyzo,lefut,0000000000000000000000000000000000000000000000000000000000000038,0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000007fff0000
M,semleges_egyszinu,hianyzo,lefut,0000000000000000002000000000000000000000000000000000000000000000,00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000004d00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,egy_az_egyben_1x1,hianyzo,lefut,0000000000000000000002000000000000080000000000000010000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000007800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000fe000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,sotet,hianyzo,lefut,feffffffff0f0000000000000000000000000000000000000000000000000000,0000060c12181e242a30363c42484e545b61676d73797f858b91979da3a9b0b6bcc2c8ced4dae0e6ecf2f8fe0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,vilagos,hianyzo,lefut,0000000000000000000000000000000000000000000000000000f8ffffffff7f,0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000050b11171d23292f353b41474d53585e646a70767c82888e949aa0a6abb1b7bdc3c9cfd5dbe1e7edf3f9fe00
M,kis_kontraszt,hianyzo,lefut,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000004090e13181d22272c31353a3f44494e53585d62666b70757a7f84898e93989ca1a6abb0b5babfc4c9cdd2d7dce1e6ebf0f5fafe00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,kis_kontraszt,zaro_ures,lefut,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000004090e13181d22272c31353a3f44494e53585d62666b70757a7f84898e93989ca1a6abb0b5babfc4c9cdd2d7dce1e6ebf0f5fafe00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,kis_kontraszt,szin_rovid,kimarad,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f90919293949596979800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,kis_kontraszt,szin_hosszu,kimarad,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f90919293949596979800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,kis_kontraszt,szin_nem_hex,kimarad,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f90919293949596979800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,kis_kontraszt,szam,kimarad,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f90919293949596979800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,kis_kontraszt,also_hataron_tul,kimarad,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f90919293949596979800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,kis_kontraszt,felso_hataron_tul,kimarad,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f90919293949596979800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,kis_kontraszt,nan,kimarad,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f90919293949596979800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,kis_kontraszt,vegtelen,kimarad,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f90919293949596979800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,kis_kontraszt,negativ_vegtelen,kimarad,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f90919293949596979800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,kis_kontraszt,tulcsordulas,kimarad,000000000000000000000000f0ffffffffffff01000000000000000000000000,000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f90919293949596979800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
M,teljes_tartomany,hianyzo,lefut,ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff,000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f606162636465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9fa0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebfc0c1c2c3c4c5c6c7c8c9cacbcccdcecfd0d1d2d3d4d5d6d7d8d9dadbdcdddedfe0e1e2e3e4e5e6e7e8e9eaebecedeeeff0f1f2f3f4f5f6f7f8f9fafbfcfdfeff
M,fel_kerekites_0_5,hianyzo,lefut,0000104200000000000000001000000100100000000000000000000040080100,0000000000000000000000000000000000000000000000000005000000000b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000005c0000000000000000000000000000000000000073000000000000000000000000000000000000008b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000f300000000f900000000fe000000000000000000000000000000
M,fel_kerekites_1_5_alatt,hianyzo,lefut,0000104200000000000000001000000100100000000000000000000040080100,0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000007f00000000000000000000000000000000000000ff0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000ff00000000ff00000000ff000000000000000000000000000000
M,fel_kerekites_1_5,hianyzo,lefut,0000104200000000000000001000000100100000000000000000000040080100,0000000000000000000000000000000000000000000000000005000000000b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000005c0000000000000000000000000000000000000073000000000000000000000000000000000000008b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000f300000000f900000000fe000000000000000000000000000000
M,fel_kerekites_2_5_alatt,hianyzo,lefut,0000104200000000000000001000000100100000000000000000000040080100,0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000007f00000000000000000000000000000000000000ff0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000ff00000000ff00000000ff000000000000000000000000000000
M,fel_kerekites_2_5,hianyzo,lefut,0000104200000000000000001000000100100000000000000000000040080100,0000000000000000000000000000000000000000000000000005000000000b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000005c0000000000000000000000000000000000000073000000000000000000000000000000000000008b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000f300000000f900000000fe000000000000000000000000000000
M,fel_kerekites_3_5_alatt,hianyzo,lefut,0000104200000000000000001000000100100000000000000000000040080100,0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000007f00000000000000000000000000000000000000ff0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000ff00000000ff00000000ff000000000000000000000000000000
M,fel_kerekites_3_5,hianyzo,lefut,0000104200000000000000001000000100100000000000000000000040080100,0000000000000000000000000000000000000000000000000005000000000b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000005c0000000000000000000000000000000000000073000000000000000000000000000000000000008b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000f300000000f900000000fe000000000000000000000000000000
M,fekete_feher_kuszob_pontosan_400,hianyzo,lefut,0100104200000000000000001000000100100000000000000000000040080180,0000000000000000000000000000000000000000000000000005000000000b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000005c0000000000000000000000000000000000000073000000000000000000000000000000000000008b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000f300000000f900000000fe0000000000000000000000000000ff
M,nulla_fekete_reszleges_feherrel,hianyzo,lefut,0100004200000000000000001000000100100000000000000000001000080100,000000000000000000000000000000000000000000000000001a000000001f0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006a000000000000000000000000000000000000007f000000000000000000000000000000000000009400000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000e90000000000000000000000000000f900000000ff000000000000000000000000000000
M,nagy_320x240,hianyzo,lefut,f8ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff1f,00000000000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e606162636465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9ea0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbec0c1c2c3c4c5c6c7c8c9cacbcccdcecfd0d1d2d3d4d5d6d7d8d9dadbdcdddee0e1e2e3e4e5e6e7e8e9eaebecedeeeff0f1f2f3f4f5f6f7f8f9fafbfcfdfeff000000
M,histogram_korlat_pontosan,hianyzo,lefut,f8ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff1f,00000000000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e606162636465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9ea0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbec0c1c2c3c4c5c6c7c8c9cacbcccdcecfd0d1d2d3d4d5d6d7d8d9dadbdcdddee0e1e2e3e4e5e6e7e8e9eaebecedeeeff0f1f2f3f4f5f6f7f8f9fafbfcfdfeff000000
M,histogram_korlat_felett,hianyzo,lefut,f8ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff1f,00000000000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e606162636465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9ea0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbec0c1c2c3c4c5c6c7c8c9cacbcccdcecfd0d1d2d3d4d5d6d7d8d9dadbdcdddee0e1e2e3e4e5e6e7e8e9eaebecedeeeff0f1f2f3f4f5f6f7f8f9fafbfcfdfeff000000"#;

    struct Eset {
        nev: String,
        minta: String,
        szelesseg: u32,
        magassag: u32,
        erv: usize,
    }

    fn kep(adat: &[u8]) -> Result<RgbImage, image::ImageError> {
        Ok(image::load_from_memory(adat)?.to_rgb8())
    }

    fn elso_eltero_pixel(kapott: &RgbImage, elvart: &RgbImage) -> Option<(usize, [u8; 3], [u8; 3])> {
        kapott
            .pixels()
            .zip(elvart.pixels())
            .enumerate()
            .find_map(|(index, (kapott, elvart))| {
                (kapott != elvart).then_some((index, kapott.0, elvart.0))
            })
    }

    fn merokep(
        minta: &str,
        szelesseg: u32,
        magassag: u32,
        erv: usize,
    ) -> Result<RgbImage, Box<dyn std::error::Error>> {
        if !matches!(
            minta,
            "flat_dark" | "flat_light" | "flat_neutral" | "rgb_1x1" | "dark" | "light"
                | "low" | "full" | "tails" | "clip_tails" | "zero_partial" | "grid"
        ) {
            return Err(std::io::Error::other(format!("Ismeretlen mérőkép: {minta}")).into());
        }
        Ok(RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let index = y as usize * szelesseg as usize + x as usize;
            let szin = match minta {
                "flat_dark" => [3, 2, 1],
                "flat_light" => [251, 252, 253],
                "flat_neutral" => [77, 77, 77],
                "rgb_1x1" => [81, 139, 204],
                "dark" => [
                    (3 + (x * 7 + y * 11) % 41) as u8,
                    (1 + (x * 5 + y * 3) % 29) as u8,
                    (2 + (x * 3 + y * 5) % 37) as u8,
                ],
                "light" => [
                    (214 + (x * 7 + y * 11) % 40) as u8,
                    (216 + (x * 5 + y * 3) % 39) as u8,
                    (211 + (x * 3 + y * 5) % 43) as u8,
                ],
                "low" => [
                    (100 + (x * 3 + y * 7) % 43) as u8,
                    (108 + (x * 5 + y * 11) % 39) as u8,
                    (116 + (x * 7 + y * 13) % 37) as u8,
                ],
                "full" => [index as u8; 3],
                "tails" if index < erv => [20, 25, 30],
                "tails" if index >= szelesseg as usize * magassag as usize - erv => {
                    [230, 235, 240]
                }
                "tails" => [100, 120, 140],
                "clip_tails" if index == 0 => [0, 0, 0],
                "clip_tails" if index < 1 + erv => [20, 25, 30],
                "clip_tails" if index == szelesseg as usize * magassag as usize - 1 => {
                    [255, 255, 255]
                }
                "clip_tails"
                    if index >= szelesseg as usize * magassag as usize - 1 - erv =>
                {
                    [230, 235, 240]
                }
                "clip_tails" => [100, 120, 140],
                "zero_partial" if index < erv => [0, 25, 30],
                "zero_partial"
                    if index >= szelesseg as usize * magassag as usize - erv =>
                {
                    [220, 235, 240]
                }
                "zero_partial" => [100, 120, 140],
                "grid" => [
                    ((x * 17 + y * 13 + 19) % 250 + 3) as u8,
                    ((x * 31 + y * 7 + 37) % 250 + 3) as u8,
                    ((x * 11 + y * 23 + 59) % 250 + 3) as u8,
                ],
                _ => [0, 0, 0],
            };
            Rgb(szin)
        }))
    }

    fn tabla_sorok() -> impl Iterator<Item = Vec<&'static str>> {
        MEROTABLA
            .lines()
            .filter(|sor| !sor.is_empty() && !sor.starts_with('#'))
            .map(|sor| sor.split(',').collect())
    }

    fn hex(adat: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        if !adat.len().is_multiple_of(2) {
            return Err(std::io::Error::other("Páratlan hosszú hexadat a táblázatban").into());
        }
        adat.as_bytes()
            .chunks(2)
            .map(|par| {
                let karakterek = std::str::from_utf8(par)?;
                Ok(u8::from_str_radix(karakterek, 16)?)
            })
            .collect()
    }

    fn esetek() -> Result<Vec<Eset>, Box<dyn std::error::Error>> {
        tabla_sorok()
            .filter(|mezok| mezok[0] == "C")
            .map(|mezok| {
                Ok(Eset {
                    nev: mezok[1].to_owned(),
                    minta: mezok[2].to_owned(),
                    szelesseg: mezok[3].parse()?,
                    magassag: mezok[4].parse()?,
                    erv: mezok[5].parse()?,
                })
            })
            .collect()
    }

    fn parameterterek(
    ) -> Result<HashMap<&'static str, Option<&'static str>>, Box<dyn std::error::Error>> {
        tabla_sorok()
            .filter(|mezok| mezok[0] == "P")
            .map(|mezok| {
                let nev = mezok.get(1).copied().ok_or_else(|| {
                    std::io::Error::other("Hiányzik a paraméternév a táblázatból")
                })?;
                let ertek = mezok.get(2).copied().ok_or_else(|| {
                    std::io::Error::other("Hiányzik a paraméterérték a táblázatból")
                })?;
                Ok((nev, (ertek != "-").then_some(ertek)))
            })
            .collect()
    }

    fn lanc(parameter: Option<&str>) -> String {
        parameter.map_or_else(
            || "autolight=1;".to_owned(),
            |ertek| format!("autolight=1,{ertek};"),
        )
    }

    #[test]
    fn a_kuszob_picasapy_bankers_kerekiteset_hasznalja() {
        assert_eq!(super::hisztogram_kuszob(0), 1);
        assert_eq!(super::hisztogram_kuszob(100), 1);
        assert_eq!(super::hisztogram_kuszob(299), 1);
        assert_eq!(super::hisztogram_kuszob(300), 2);
        assert_eq!(super::hisztogram_kuszob(351), 2);
        assert_eq!(super::hisztogram_kuszob(500), 2);
        assert_eq!(super::hisztogram_kuszob(700), 4);
    }

    #[test]
    fn autolight_ures_kepekre_is_ures_eredmenyt_ad() -> Result<(), crate::Hiba> {
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0)] {
            let bemenet = RgbImage::from_pixel(szelesseg, magassag, Rgb([81, 139, 204]));
            let kimenet = super::alkalmaz(&bemenet, &[])?;
            assert_eq!(kimenet.dimensions(), (szelesseg, magassag));
            assert!(kimenet.pixels().next().is_none());
        }

        let bemenet = RgbImage::from_pixel(1, 1, Rgb([81, 139, 204]));
        let kimenet = super::alkalmaz(&bemenet, &[])?;
        assert_eq!(kimenet.dimensions(), (1, 1));
        assert_eq!(kimenet.pixels().count(), 1);
        assert_eq!(kimenet.get_pixel(0, 0), &Rgb([0, 120, 254]));
        Ok(())
    }

    #[test]
    fn a_harom_rogzitett_picasapy_eset_minden_pixele_egyezik(
    ) -> Result<(), Box<dyn std::error::Error>> {
        for (bemenet, elvart) in [
            (BEMENET_ALAKZATOK, ELVART_ALAKZATOK),
            (BEMENET_BORTON, ELVART_BORTON),
            (BEMENET_SZINATMENET, ELVART_SZINATMENET),
        ] {
            let bemenet = kep(bemenet)?;
            let elvart = kep(elvart)?;
            let kapott = crate::alkalmaz("autolight=1;", &bemenet)?;
            assert_eq!(kapott.dimensions(), elvart.dimensions());
            assert_eq!(
                elso_eltero_pixel(&kapott, &elvart),
                None,
                "Az autolight első eltérése"
            );
        }
        Ok(())
    }

    #[test]
    fn a_futtatott_picasapy_lanc_minden_merokepet_bitre_egyeztet(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let esetek: HashMap<_, _> = esetek()?
            .into_iter()
            .map(|eset| (eset.nev.clone(), eset))
            .collect();
        let parameterek = parameterterek()?;
        let mut mertek = 0;

        for mezok in tabla_sorok().filter(|sor| sor[0] == "M") {
            let eset = esetek
                .get(mezok[1])
                .ok_or_else(|| std::io::Error::other("A mérősorhoz nincs eset"))?;
            let parameter = *parameterek
                .get(mezok[2])
                .ok_or_else(|| std::io::Error::other("A mérősorhoz nincs paraméter"))?;
            let bemenet = merokep(&eset.minta, eset.szelesseg, eset.magassag, eset.erv)?;
            let eredmeny = crate::alkalmaz(&lanc(parameter), &bemenet)?;
            let lefutas = mezok[3];
            assert!(matches!(lefutas, "lefut" | "kimarad"));
            if lefutas == "kimarad" {
                assert_eq!(eredmeny, bemenet, "Kihagyott PicasaPy-lépés: {}", mezok[2]);
            }

            let lefedett = hex(mezok[4])?;
            let lut = hex(mezok[5])?;
            assert_eq!(lefedett.len(), 32);
            assert_eq!(lut.len(), 256);
            for (pixelindex, (forras, cel)) in bemenet.pixels().zip(eredmeny.pixels()).enumerate() {
                for csatorna in 0..3 {
                    let ertek = usize::from(forras.0[csatorna]);
                    assert_ne!(
                        lefedett[ertek / 8] & (1 << (ertek % 8)),
                        0,
                        "Hiányzó mért intenzitás: eset={}, paraméter={}, érték={ertek}",
                        mezok[1],
                        mezok[2]
                    );
                    assert_eq!(
                        cel.0[csatorna], lut[ertek],
                        "Eltérő képpont: eset={}, paraméter={}, index={pixelindex}, csatorna={csatorna}",
                        mezok[1],
                        mezok[2]
                    );
                }
            }
            mertek += 1;
        }

        assert_eq!(esetek.len(), 20);
        assert_eq!(parameterek.len(), 12);
        assert_eq!(mertek, 31);
        Ok(())
    }

    #[test]
    fn a_hibas_autolight_arity_elvagja_a_lancot() -> Result<(), Box<dyn std::error::Error>> {
        let bemenet = merokep("low", 40, 20, 0)?;
        let invertalt = crate::alkalmaz("Invert=1;", &bemenet)?;
        assert_ne!(invertalt, bemenet);

        let ures_mezo = crate::alkalmaz("autolight=1,;Invert=1;", &bemenet)?;
        assert_eq!(
            ures_mezo,
            crate::alkalmaz("autolight=1;Invert=1;", &bemenet)?
        );

        for parameter in [
            "f",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "zzzzzz",
            "ertek",
            "-999999",
            "999999",
            "nan",
            "inf",
            "-inf",
            "1e999",
        ] {
            let teljes_lanc = format!("autolight=1,{parameter};Invert=1;");
            assert_eq!(
                crate::alkalmaz(&teljes_lanc, &bemenet)?,
                bemenet,
                "A hibás aritás után nem futhat le az invert: {parameter}"
            );
        }
        Ok(())
    }
}
