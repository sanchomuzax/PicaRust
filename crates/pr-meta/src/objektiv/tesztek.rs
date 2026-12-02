//! Az objektívnév-feloldó tesztjei. Minden elvárt érték futtatott PicasaPy-kimenet
//! (`crates/pr-meta/tests/generate_objektiv.py`), kézzel írt elvárás nincs.

use super::elvart_canon as canon;
use super::elvart_canon_leiras as canon_leiras;
use super::elvart_nikon as nikon;
use super::elvart_nikon::{Bemenet, Vart};
use super::elvart_nikon_leiras as nikon_leiras;
use super::elvart_tartalek as tartalek;
use super::tabla;
use super::{
    canon_leiras as canon_leiras_fv, canon_objektiv, canon_talalat, gyujto_f32, nikon_g,
    nikon_leiras as nikon_leiras_fv, nikon_objektiv, nikon_sorozat_kulcs, nikon_talalat,
    nikon_visszafejt, objektiv_neve, rekesz_f32, tartalek_leiras, Kulcsok, LensAzonosito,
    LensAzonositoHiba, NikonKulcsok, Talalat, ULP_TURES,
};

type Eredmeny = Result<(), String>;

fn bit_f32(bit: Option<u32>) -> Option<f32> {
    bit.map(f32::from_bits)
}

fn hexbol(szoveg: &str) -> Result<Vec<u8>, String> {
    if !szoveg.len().is_multiple_of(2) {
        return Err(format!("páratlan hosszú hexa szöveg: {szoveg}"));
    }
    (0..szoveg.len())
        .step_by(2)
        .map(|i| {
            let par = szoveg
                .get(i..i + 2)
                .ok_or_else(|| format!("nem hexa szöveg: {szoveg}"))?;
            u8::from_str_radix(par, 16).map_err(|hiba| format!("{par}: {hiba}"))
        })
        .collect()
}

fn hexre(bajtok: &[u8]) -> String {
    bajtok.iter().map(|bajt| format!("{bajt:02x}")).collect()
}

fn ellenoriz(elteresek: &[String]) -> Eredmeny {
    if elteresek.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} eltérés a PicasaPy kimenetétől:\n{}",
            elteresek.len(),
            elteresek.join("\n")
        ))
    }
}

/// FNV-1a 64, ugyanaz, mint a mérőszkriptben.
fn fnv(bajtok: impl Iterator<Item = u8>) -> u64 {
    bajtok.fold(0xcbf2_9ce4_8422_2325, |allapot, bajt| {
        (allapot ^ u64::from(bajt)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn szoveg_lenyomat(szovegek: impl Iterator<Item = String>) -> u64 {
    fnv(szovegek.flat_map(|szoveg| {
        let mut bajtok = szoveg.into_bytes();
        bajtok.push(b'\n');
        bajtok
    }))
}

// -- a beágyazott tábla és a konstansok -------------------------------------------------------

#[test]
fn a_beagyazott_tabla_darabszama_es_lenyomata_egyezik_a_picasapy_tablajaval() {
    let canon_bajtok = tabla::CANON.iter().flat_map(|rekord| {
        let mut bajtok = rekord.lens_type.to_le_bytes().to_vec();
        for bit in rekord.bitek {
            bajtok.extend(bit.to_le_bytes());
        }
        bajtok.extend(rekord.nev.bytes());
        bajtok.push(0);
        bajtok
    });
    let nikon_bajtok = tabla::NIKON.iter().flat_map(|rekord| {
        let mut bajtok = rekord.kulcs.to_le_bytes().to_vec();
        bajtok.extend(rekord.nev.bytes());
        bajtok.push(0);
        bajtok
    });
    assert_eq!(tabla::CANON.len(), tartalek::CANON_DARAB);
    assert_eq!(tabla::NIKON.len(), tartalek::NIKON_DARAB);
    assert_eq!(fnv(canon_bajtok), tartalek::CANON_LENYOMAT);
    assert_eq!(fnv(nikon_bajtok), tartalek::NIKON_LENYOMAT);
}

#[test]
fn a_konstansok_egyeznek_a_picasapy_konstansaival() {
    assert_eq!(ULP_TURES, tartalek::ULP_TURES);
    assert_eq!(super::CANON_MIN_ELEM, tartalek::CANON_MIN_ELEM);
    assert_eq!(super::CANON_LENS_TYPE_MAX, tartalek::CANON_LENS_TYPE_MAX);
    assert_eq!(super::NIKON_LENS_TYPE_MAX, tartalek::NIKON_LENS_TYPE_MAX);
    assert_eq!(super::NIKON_P_HOSSZ, tartalek::NIKON_P_HOSSZ);
    assert_eq!(super::NIKON_TITKOS_KEZDET, tartalek::NIKON_TITKOS_KEZDET);
    assert_eq!(super::NIKON_D50_KULCS, tartalek::NIKON_D50_KULCS);
    assert_eq!(super::NIKON_ALAP_KULCS, tartalek::NIKON_ALAP_KULCS);
    let mut verziok: Vec<(String, usize, bool)> = super::NIKON_VERZIOK
        .iter()
        .map(|(elotag, eltolas, titkos)| {
            (
                String::from_utf8_lossy(elotag).into_owned(),
                *eltolas,
                *titkos,
            )
        })
        .collect();
    verziok.sort();
    let vart: Vec<(String, usize, bool)> = tartalek::NIKON_VERZIOK
        .iter()
        .map(|(elotag, eltolas, titkos)| ((*elotag).to_string(), *eltolas, *titkos))
        .collect();
    assert_eq!(verziok, vart);
}

// -- Canon: canon_objektiv --------------------------------------------------------------------

fn canon_esetek(esetek: &[canon::Eset]) -> Eredmeny {
    let mut elteresek = Vec::new();
    for eset in esetek {
        let [gyujto_min, gyujto_max, rekesz_min, rekesz_max] = eset.bitek.map(bit_f32);
        let tenyleges = canon_objektiv(
            eset.lens_type,
            gyujto_min,
            gyujto_max,
            rekesz_min,
            rekesz_max,
        );
        if tenyleges != eset.vart {
            elteresek.push(format!(
                "{}: Rust={tenyleges:?}, PicasaPy={:?}",
                eset.cimke, eset.vart
            ));
        }
    }
    ellenoriz(&elteresek)
}

#[test]
fn minden_canon_rekord_a_sajat_negyesevel_a_picasapy_nevet_adja() -> Eredmeny {
    canon_esetek(canon::REKORDOK)
}

#[test]
fn a_canon_ulp_tures_hatara_egyezik_a_picasapy_kimenetevel() -> Eredmeny {
    canon_esetek(canon::ULP)
}

#[test]
fn a_canon_hianyzo_nulla_es_kulonleges_ertek_egyezik_a_picasapy_kimenetevel() -> Eredmeny {
    canon_esetek(canon::HIANYZO)
}

#[test]
fn ismeretlen_canon_azonosito_nem_ad_nevet() -> Eredmeny {
    canon_esetek(canon::ISMERETLEN)
}

// -- Nikon: nikon_objektiv és az elosztó --------------------------------------------------------

fn vart_egyezik(vart: &Vart, tenyleges: &Result<Option<&'static str>, LensAzonositoHiba>) -> bool {
    match (vart, tenyleges) {
        (Vart::Nev(nev), Ok(Some(kapott))) => nev == kapott,
        (Vart::Nincs, Ok(None)) => true,
        (Vart::Hiba(uzenet), Err(hiba)) => hiba.to_string() == *uzenet,
        _ => false,
    }
}

fn vart_szoveg(vart: &Vart) -> String {
    match vart {
        Vart::Nev(nev) => format!("név {nev:?}"),
        Vart::Nincs => "nincs név".to_string(),
        Vart::Hiba(uzenet) => format!("hiba {uzenet:?}"),
    }
}

fn nikon_esetek(esetek: &[nikon::AzonEset]) -> Eredmeny {
    let mut elteresek = Vec::new();
    for eset in esetek {
        let bajtok;
        let azonosito = match eset.bemenet {
            Bemenet::Bajtok(hexa) => {
                bajtok = hexbol(hexa)?;
                LensAzonosito::Bajtok(&bajtok)
            }
            Bemenet::Szoveg(szoveg) => LensAzonosito::Szoveg(szoveg),
        };
        let tenyleges = nikon_objektiv(azonosito);
        if !vart_egyezik(&eset.vart, &tenyleges) {
            elteresek.push(format!(
                "{}: Rust={tenyleges:?}, PicasaPy={}",
                eset.cimke,
                vart_szoveg(&eset.vart)
            ));
        }
    }
    ellenoriz(&elteresek)
}

#[test]
fn minden_nikon_rekord_bajtkulcsa_a_picasapy_nevet_adja() -> Eredmeny {
    nikon_esetek(nikon::REKORDOK)
}

#[test]
fn a_nikon_azonosito_szovegkent_a_picasapy_kimenetevel_egyezik() -> Eredmeny {
    nikon_esetek(nikon::SZOVEG)
}

#[test]
fn rossz_hosszusagu_nikon_azonosito_a_picasapy_hibauzenetet_adja() -> Eredmeny {
    nikon_esetek(nikon::HOSSZ)
}

#[test]
fn az_elosztot_a_make_mezo_donti_el_mint_a_picasapyban() -> Eredmeny {
    let mut elteresek = Vec::new();
    for eset in nikon::NEVE {
        let bajtok;
        let lens_id = match &eset.lens_id {
            Some(Bemenet::Bajtok(hexa)) => {
                bajtok = hexbol(hexa)?;
                Some(LensAzonosito::Bajtok(&bajtok))
            }
            Some(Bemenet::Szoveg(szoveg)) => Some(LensAzonosito::Szoveg(szoveg)),
            None => None,
        };
        let [gyujto_min, gyujto_max, rekesz_min, rekesz_max] = eset.bitek.map(bit_f32);
        let kulcsok = Kulcsok {
            lens_type: eset.lens_type,
            lens_id,
            gyujto_min,
            gyujto_max,
            rekesz_min,
            rekesz_max,
        };
        let tenyleges = objektiv_neve(eset.make, &kulcsok);
        if !vart_egyezik(&eset.vart, &tenyleges) {
            elteresek.push(format!(
                "{}: Rust={tenyleges:?}, PicasaPy={}",
                eset.cimke,
                vart_szoveg(&eset.vart)
            ));
        }
    }
    ellenoriz(&elteresek)
}

// -- Canon: canon_leiras és canon_talalat -------------------------------------------------------

fn canon_tomb(hossz: usize, e: [u16; 6]) -> Vec<u16> {
    if hossz < 28 {
        return vec![canon_leiras::TOLTO_ELSO; hossz];
    }
    let mut tomb = vec![canon_leiras::TOLTO_ELSO; 22];
    tomb.extend_from_slice(&e);
    tomb.resize(hossz, canon_leiras::TOLTO_UTOLSO);
    tomb
}

fn talalat_par(talalat: Option<Talalat>) -> Option<(String, bool)> {
    talalat.map(|talalat| (talalat.szoveg, talalat.tablanev))
}

fn canon_leiras_esetek(esetek: &[canon_leiras::Eset]) -> Eredmeny {
    let mut elteresek = Vec::new();
    for eset in esetek {
        let tomb = canon_tomb(eset.hossz, eset.e);
        let vart = eset.vart.map(|(szoveg, tabla)| (szoveg.to_string(), tabla));
        let tenyleges = talalat_par(canon_talalat(&tomb));
        let csak_szoveg = canon_leiras_fv(&tomb);
        if tenyleges != vart || csak_szoveg != vart.as_ref().map(|(szoveg, _)| szoveg.clone()) {
            elteresek.push(format!(
                "{}: Rust={tenyleges:?} / {csak_szoveg:?}, PicasaPy={vart:?}",
                eset.cimke
            ));
        }
    }
    ellenoriz(&elteresek)
}

#[test]
fn a_canon_tomb_a_tablarekordokbol_epitve_a_picasapy_leirasat_adja() -> Eredmeny {
    canon_leiras_esetek(canon_leiras::REKORDOK)
}

#[test]
fn a_canon_tomb_pontos_egyezesnel_tablanevet_ad_a_szomszedos_ertekeknel_nem() -> Eredmeny {
    canon_leiras_esetek(canon_leiras::TALALAT)
}

#[test]
fn a_canon_tartalek_leiras_agai_egyeznek_a_picasapy_kimenetevel() -> Eredmeny {
    canon_leiras_esetek(canon_leiras::TARTALEK)
}

#[test]
fn a_28_elemnel_rovidebb_canon_tombre_nincs_leiras() -> Eredmeny {
    canon_leiras_esetek(canon_leiras::HATAR)
}

#[test]
fn a_canon_rekesz_szamitas_minden_erteke_egyezik_a_picasapy_kimenetevel() {
    let lenyomat = fnv((0..=u16::MAX).flat_map(|e| rekesz_f32(e).to_bits().to_le_bytes()));
    assert_eq!(lenyomat, tartalek::REKESZ_LENYOMAT);
}

#[test]
fn a_canon_gyujto_szamitas_egyezik_a_picasapy_kimenetevel() {
    let mut allapot: u64 = 220;
    let mut lepes = || {
        allapot = allapot
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((allapot >> 40) & 0xFFFF) as u16
    };
    let mut bajtok = Vec::with_capacity(80_000);
    for _ in 0..20_000 {
        let szamlalo = lepes();
        let nevezo = lepes().max(1);
        bajtok.extend(gyujto_f32(szamlalo, nevezo).to_bits().to_le_bytes());
    }
    assert_eq!(fnv(bajtok.into_iter()), tartalek::GYUJTO_LENYOMAT);
}

// -- Nikon: visszafejtés, sorozat-kulcs, nikon_leiras ----------------------------------------

#[test]
fn a_nikon_visszafejtes_egyezik_a_picasapy_kimenetevel() -> Eredmeny {
    let mut elteresek = Vec::new();
    for eset in nikon_leiras::VISSZAFEJT {
        let adat = hexbol(eset.adat)?;
        let tenyleges = hexre(&nikon_visszafejt(&adat, eset.sorozat_kulcs, eset.szamlalo));
        if tenyleges != eset.vart {
            elteresek.push(format!(
                "{}: Rust={tenyleges}, PicasaPy={}",
                eset.cimke, eset.vart
            ));
        }
    }
    ellenoriz(&elteresek)
}

#[test]
fn a_nikon_sorozat_kulcs_a_szamjegyes_sorozatszambol_vagy_a_modellbol_jon() -> Eredmeny {
    let mut elteresek = Vec::new();
    for eset in nikon_leiras::SOROZAT {
        let tenyleges = nikon_sorozat_kulcs(eset.sorozatszam, eset.modell);
        if tenyleges != eset.vart {
            elteresek.push(format!(
                "{:?} / {:?}: Rust={tenyleges:#x}, PicasaPy={:#x}",
                eset.sorozatszam, eset.modell, eset.vart
            ));
        }
    }
    ellenoriz(&elteresek)
}

fn nikon_leiras_esetek(esetek: &[nikon_leiras::Eset]) -> Eredmeny {
    let mut elteresek = Vec::new();
    for eset in esetek {
        let adat = eset.adat.map(hexbol).transpose()?;
        let kulcsok = NikonKulcsok {
            sorozatszam: eset.sorozatszam,
            zarszamlalo: eset.szamlalo,
            modell: eset.modell,
        };
        let vart = eset.vart.map(|(szoveg, tabla)| (szoveg.to_string(), tabla));
        let tenyleges = talalat_par(nikon_talalat(adat.as_deref(), eset.lens_type, &kulcsok));
        let csak_szoveg = nikon_leiras_fv(adat.as_deref(), eset.lens_type, &kulcsok);
        if tenyleges != vart || csak_szoveg != vart.as_ref().map(|(szoveg, _)| szoveg.clone()) {
            elteresek.push(format!(
                "{}: Rust={tenyleges:?} / {csak_szoveg:?}, PicasaPy={vart:?}",
                eset.cimke
            ));
        }
    }
    ellenoriz(&elteresek)
}

#[test]
fn a_nikon_lensdata_a_tablarekordokbol_epitve_a_picasapy_leirasat_adja() -> Eredmeny {
    nikon_leiras_esetek(nikon_leiras::REKORDOK)
}

#[test]
fn a_nikon_lensdata_verzioinak_hosszhatarai_es_a_lens_type_hatarai_egyeznek() -> Eredmeny {
    nikon_leiras_esetek(nikon_leiras::VERZIOK)
}

#[test]
fn rossz_kulccsal_visszafejtett_nikon_adat_a_picasapy_eredmenyet_adja() -> Eredmeny {
    nikon_leiras_esetek(nikon_leiras::KULCSOK)
}

#[test]
fn a_nikon_tartalek_leiras_egyezik_a_picasapy_kimenetevel() -> Eredmeny {
    nikon_leiras_esetek(nikon_leiras::TARTALEK)
}

// -- a tartalék leírás -------------------------------------------------------------------------

fn tartalek_esetek(esetek: &[tartalek::Eset]) -> Eredmeny {
    let mut elteresek = Vec::new();
    for eset in esetek {
        let [gyujto_min, gyujto_max, rekesz_min, rekesz_max] = eset.bitek.map(f64::from_bits);
        let tenyleges = tartalek_leiras(gyujto_min, gyujto_max, rekesz_min, rekesz_max);
        if tenyleges != eset.vart {
            elteresek.push(format!(
                "{}: Rust={tenyleges:?}, PicasaPy={:?}",
                eset.cimke, eset.vart
            ));
        }
    }
    ellenoriz(&elteresek)
}

#[test]
fn a_tartalek_leiras_mind_a_16_agon_egyezik_a_picasapy_kimenetevel() -> Eredmeny {
    tartalek_esetek(tartalek::AGAK)
}

#[test]
fn a_tartalek_rekesz_ket_jegyu_formazasa_egyezik_a_picasapy_kimenetevel() -> Eredmeny {
    tartalek_esetek(tartalek::REKESZ)
}

#[test]
fn a_tartalek_gyujto_egeszre_csonkolasa_egyezik_a_picasapy_kimenetevel() -> Eredmeny {
    tartalek_esetek(tartalek::GYUJTO)
}

#[test]
fn a_tartalek_nem_nulla_proba_8_ulp_hatara_f32_biten_egyezik() -> Eredmeny {
    tartalek_esetek(tartalek::HATAR)
}

#[test]
fn a_tartalek_szoveg_osszes_ertekre_egyezik_a_picasapy_kimenetevel() {
    let rekesz = szoveg_lenyomat(
        (0..=u16::MAX).map(|e| tartalek_leiras(0.0, 0.0, f64::from(rekesz_f32(e)), 0.0)),
    );
    let gyujto = szoveg_lenyomat(
        (0..=u16::MAX).map(|e| tartalek_leiras(f64::from(gyujto_f32(e, 7)), 0.0, 0.0, 0.0)),
    );
    let nikon_teljes = szoveg_lenyomat((0..=u8::MAX).map(|b| {
        let g = nikon_g(b);
        tartalek_leiras(5.0 * g, 5.0 * g, g, g)
    }));
    let nikon_egy = szoveg_lenyomat((0..=u8::MAX).map(|b| {
        let g = nikon_g(b);
        tartalek_leiras(5.0 * g, 0.0, g, 0.0)
    }));
    assert_eq!(rekesz, tartalek::SZOVEG_REKESZ_LENYOMAT);
    assert_eq!(gyujto, tartalek::SZOVEG_GYUJTO_LENYOMAT);
    assert_eq!(nikon_teljes, tartalek::SZOVEG_NIKON_LENYOMAT);
    assert_eq!(nikon_egy, tartalek::SZOVEG_NIKON_EGY_LENYOMAT);
}
