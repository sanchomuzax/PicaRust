//! TIFF fájlok és szigorú IFD-bejárású EXIF-blokkok olvasása.
//!
//! A Pillow `TiffImagePlugin` mód- és tömörítéstábláját, valamint az
//! `ImageFileDirectory_v2.load` soros, első olvashatatlan bejegyzésnél
//! megálló viselkedését követi O(1) veremmemóriával.

use crate::{datum_iso, megjelenitett_meret, tajolas_ervenyes, Bajsorrend, Metaadat, Tiff};

use super::pixel_korlat_ervenyes;

const TAMOGATOTT_TOMORITESEK: &[u32] = &[
    1, 2, 3, 4, 5, 6, 7, 8, 32771, 32773, 32809, 32946, 34676, 34677, 34925, 50000, 50001,
];

#[derive(Clone, Copy)]
pub(super) struct TiffMezo<'a> {
    pub(super) tipus: u16,
    darab: usize,
    pub(super) adat: &'a [u8],
}

#[derive(Default)]
struct TiffIfd0<'a> {
    szelesseg: Option<TiffMezo<'a>>,
    magassag: Option<TiffMezo<'a>>,
    bps: Option<TiffMezo<'a>>,
    tomorites: Option<TiffMezo<'a>>,
    fotometria: Option<TiffMezo<'a>>,
    kitoltesi_sorrend: Option<TiffMezo<'a>>,
    csik_eltolasok: Option<TiffMezo<'a>>,
    sorok_csikonkent: Option<TiffMezo<'a>>,
    tajolas: Option<TiffMezo<'a>>,
    mintak_szama: Option<TiffMezo<'a>>,
    planar_konfiguracio: Option<TiffMezo<'a>>,
    datum: Option<TiffMezo<'a>>,
    szintabla: Option<TiffMezo<'a>>,
    csempe_szelesseg: Option<TiffMezo<'a>>,
    csempe_magassag: Option<TiffMezo<'a>>,
    csempe_eltolasok: Option<TiffMezo<'a>>,
    extra_mintak: Option<TiffMezo<'a>>,
    minta_formatum: Option<TiffMezo<'a>>,
    exif_ifd: Option<TiffMezo<'a>>,
    xmp: Option<TiffMezo<'a>>,
    wmphoto_tiltott: bool,
}

/// A 700-as (XMP) tag abban az alakban, ahogy a Pillow az `info["xmp"]` értékbe teszi.
pub(crate) enum TiffXmp<'a> {
    /// 1-es (BYTE) és 7-es (UNDEFINED) típus: a nyers bájtok.
    Bajtok(&'a [u8]),
    /// 2-es (ASCII) típus: Latin-1 szövegként olvasandó bájtok a záró nulla nélkül.
    Latin1(&'a [u8]),
}

/// TIFF fájl metaadatainak kiolvasása a Pillow `TiffImagePlugin` szabályai szerint.
pub(super) fn olvas(bajtok: &[u8]) -> Option<Metaadat> {
    let tiff = Tiff::uj_kep(bajtok)?;
    let ifd0 = ifd0_beolvas(&tiff);
    if ifd0.wmphoto_tiltott {
        return None;
    }

    let tomorites = match ifd0.tomorites {
        Some(mezo) => u32::try_from(elso_szam_egesz(&tiff, mezo)?).ok()?,
        None => 1,
    };
    if !TAMOGATOTT_TOMORITESEK.contains(&tomorites) {
        return None;
    }

    let nyers_szelesseg = ifd0
        .szelesseg
        .and_then(|mezo| elso_egesz(&tiff, mezo))
        .and_then(|ertek| u32::try_from(ertek).ok())?;
    let nyers_magassag = ifd0
        .magassag
        .and_then(|mezo| elso_egesz(&tiff, mezo))
        .and_then(|ertek| u32::try_from(ertek).ok())?;

    let mut fotometria = match ifd0.fotometria {
        Some(mezo) => elso_egesz(&tiff, mezo)?,
        None => 0,
    };
    if tomorites == 6 {
        fotometria = 6;
    }
    let kitoltes = match ifd0.kitoltesi_sorrend {
        Some(mezo) => elso_egesz(&tiff, mezo)?,
        None => 1,
    };

    let minta_formatum = match ifd0.minta_formatum {
        Some(mezo) => minta_formatum_ertek(&tiff, mezo)?,
        None => 1,
    };
    let mut extra = [0i64; 3];
    let (mut extra_hossz, extra_darab, extra_maximum) = match ifd0.extra_mintak {
        Some(mezo) => {
            let (darab, maximum) = egeszek(&tiff, mezo, &mut extra)?;
            (darab.min(extra.len()), darab, maximum)
        }
        None => (0, 0, None),
    };

    let alap_mintak = if tomorites == 6 && matches!(fotometria, 2 | 6) {
        3
    } else {
        1
    };
    let mut mintak_szama = match ifd0.mintak_szama {
        Some(mezo) => usize::try_from(elso_egesz(&tiff, mezo)?).ok()?,
        None => alap_mintak,
    };
    if mintak_szama == 0 {
        return None;
    }
    let planar2_levagas = ifd0
        .planar_konfiguracio
        .and_then(|mezo| elso_szam_egesz(&tiff, mezo))
        == Some(2)
        && extra_darab > 0
        && extra_maximum == Some(0);
    if extra_darab > extra.len() && !planar2_levagas {
        return None;
    }
    let bps_levagas = if planar2_levagas { extra_darab } else { 0 };
    if planar2_levagas {
        mintak_szama = mintak_szama.checked_sub(extra_darab)?;
        extra_hossz = 0;
    }
    if mintak_szama == 0 || mintak_szama > 6 {
        return None;
    }

    let mut bps = [1i64; 6];
    let bps_hossz = match ifd0.bps {
        Some(mezo) => bps_kibont(&tiff, mezo, mintak_szama, bps_levagas, &mut bps)?,
        None if planar2_levagas => 0,
        None => {
            bps[..mintak_szama].fill(1);
            mintak_szama
        }
    };
    if bps_hossz != mintak_szama {
        return None;
    }

    if !mod_tamogatott(
        tiff.sorrend,
        fotometria,
        minta_formatum,
        kitoltes,
        &bps[..bps_hossz],
        &extra[..extra_hossz],
    ) {
        return None;
    }

    // A Pillow TiffImagePlugin.py levágja a nulla extra síkokat, majd a rawmode
    // hosszával korlátozza az egy síkhoz tartozó eltolások számát.
    if tomorites == 1
        && planar2_levagas
        && planar2_extra_sik_kifutas(
            &tiff,
            &ifd0,
            (nyers_szelesseg, nyers_magassag),
            fotometria,
            minta_formatum,
            kitoltes,
            &bps[..bps_hossz],
        )
    {
        return None;
    }

    if tomorites == 1 {
        let van_csik = ifd0.csik_eltolasok.is_some();
        let van_csempe = ifd0.csempe_eltolasok.is_some()
            && ifd0
                .csempe_szelesseg
                .and_then(|mezo| elso_egesz(&tiff, mezo))
                .is_some()
            && ifd0
                .csempe_magassag
                .and_then(|mezo| elso_egesz(&tiff, mezo))
                .is_some();
        if !van_csik && !van_csempe {
            return None;
        }
    }

    if fotometria == 3 && ifd0.szintabla.is_none() {
        return None;
    }

    let (nyers_szelesseg, nyers_magassag) = pixel_korlat_ervenyes(nyers_szelesseg, nyers_magassag)?;
    let (keszitve, tajolas) = ifd0_metaadat(&tiff, &ifd0);
    // A Pillow `TiffImagePlugin` az 5-8 tájolásnál felcseréli az `image.size` oldalait,
    // FLOAT és RATIONAL típus esetén is, míg a `reader.py` csak egésznél adja vissza.
    let oldalcsere_tajolas = ifd0
        .tajolas
        .and_then(|mezo| elso_szam_egesz(&tiff, mezo))
        .and_then(tajolas_ervenyes)
        .unwrap_or(1);
    let (szelesseg, magassag) =
        megjelenitett_meret(nyers_szelesseg, nyers_magassag, oldalcsere_tajolas);
    Some(Metaadat {
        keszitve,
        tajolas,
        szelesseg: Some(szelesseg),
        magassag: Some(magassag),
    })
}

/// A megnyitható TIFF első IFD-jének XMP-tartalma, ha a PicasaPy olvasója is eljut hozzá.
///
/// A 2-es típust a Pillow `str`-ként adja. Ha nincs Orientation (274) tag, a `getexif()` a nem
/// üres szövegben bájtmintát keres, és `TypeError`-ral megáll: a PicasaPy ekkor semmit nem olvas.
pub(super) fn xmp(bajtok: &[u8]) -> Option<TiffXmp<'_>> {
    olvas(bajtok)?;
    let ifd0 = ifd0_beolvas(&Tiff::uj_kep(bajtok)?);
    let mezo = ifd0.xmp?;
    match mezo.tipus {
        1 | 7 => Some(TiffXmp::Bajtok(mezo.adat)),
        2 if ifd0.tajolas.is_some() => ascii_szelet(mezo).map(TiffXmp::Latin1),
        _ => None,
    }
}

/// EXIF TIFF-szeletből olvassa a dátumot és tájolást a Pillow IFD-leállási szabályával.
pub(super) fn metaadat_szigoru(bajtok: &[u8]) -> (Option<String>, u8) {
    let Some(tiff) = Tiff::uj(bajtok) else {
        return (None, 1);
    };
    if tiff.elso_ifd == 0 {
        return (None, 1);
    }
    let ifd0 = ifd0_beolvas(&tiff);
    ifd0_metaadat(&tiff, &ifd0)
}

fn ifd0_beolvas<'a>(tiff: &Tiff<'a>) -> TiffIfd0<'a> {
    let mut ifd0 = TiffIfd0::default();
    ifd_bejar(tiff, tiff.elso_ifd, |cimke, mezo| match cimke {
        0x0100 => ifd0.szelesseg = Some(mezo),
        0x0101 => ifd0.magassag = Some(mezo),
        0x0102 => ifd0.bps = Some(mezo),
        0x0103 => ifd0.tomorites = Some(mezo),
        0x0106 => ifd0.fotometria = Some(mezo),
        0x010a => ifd0.kitoltesi_sorrend = Some(mezo),
        0x0111 => ifd0.csik_eltolasok = Some(mezo),
        0x0112 => ifd0.tajolas = Some(mezo),
        0x0115 => ifd0.mintak_szama = Some(mezo),
        0x0116 => ifd0.sorok_csikonkent = Some(mezo),
        0x011c => ifd0.planar_konfiguracio = Some(mezo),
        0x0132 => ifd0.datum = Some(mezo),
        0x0140 => ifd0.szintabla = Some(mezo),
        0x0142 => ifd0.csempe_szelesseg = Some(mezo),
        0x0143 => ifd0.csempe_magassag = Some(mezo),
        0x0144 => ifd0.csempe_eltolasok = Some(mezo),
        0x0152 => ifd0.extra_mintak = Some(mezo),
        0x0153 => ifd0.minta_formatum = Some(mezo),
        0x02bc => ifd0.xmp = Some(mezo),
        0x8769 => ifd0.exif_ifd = Some(mezo),
        0xbc01 => ifd0.wmphoto_tiltott = true,
        _ => {}
    });
    ifd0
}

pub(super) fn ifd_bejar<'a, F>(tiff: &Tiff<'a>, ifd: usize, mut feldolgoz: F)
where
    F: FnMut(u16, TiffMezo<'a>),
{
    let (darab, kezdet, lepes, inline_hatar) = if tiff.bigtiff {
        let Some(db) = tiff.u64(ifd).and_then(|v| usize::try_from(v).ok()) else {
            return;
        };
        let Some(k) = ifd.checked_add(8) else {
            return;
        };
        (db, k, 20usize, 8usize)
    } else {
        let Some(db) = tiff.u16(ifd).map(usize::from) else {
            return;
        };
        let Some(k) = ifd.checked_add(2) else {
            return;
        };
        (db, k, 12usize, 4usize)
    };

    for index in 0..darab {
        let Some(tol) = index
            .checked_mul(lepes)
            .and_then(|eltolas| kezdet.checked_add(eltolas))
        else {
            break;
        };
        let Some(cimke) = tiff.u16(tol) else {
            break;
        };
        let Some(tipus) = tol.checked_add(2).and_then(|hely| tiff.u16(hely)) else {
            break;
        };
        let (ertek_darab, nyers) = if tiff.bigtiff {
            let Some(db) = tol
                .checked_add(4)
                .and_then(|hely| tiff.u64(hely))
                .and_then(|v| usize::try_from(v).ok())
            else {
                break;
            };
            let Some(ertek_kezdet) = tol.checked_add(12) else {
                break;
            };
            let Some(ertek_vege) = ertek_kezdet.checked_add(8) else {
                break;
            };
            let Some(szelet) = tiff.bajtok.get(ertek_kezdet..ertek_vege) else {
                break;
            };
            (db, szelet)
        } else {
            let Some(db) = tol
                .checked_add(4)
                .and_then(|hely| tiff.u32(hely))
                .and_then(|v| usize::try_from(v).ok())
            else {
                break;
            };
            let Some(ertek_kezdet) = tol.checked_add(8) else {
                break;
            };
            let Some(ertek_vege) = ertek_kezdet.checked_add(4) else {
                break;
            };
            let Some(szelet) = tiff.bajtok.get(ertek_kezdet..ertek_vege) else {
                break;
            };
            (db, szelet)
        };

        let Some(egyseg) = tipus_meret(tipus) else {
            // Ismeretlen TIFF típust a Pillow átugorja, a többi bejegyzést tovább olvassa.
            continue;
        };
        let Some(teljes_meret) = ertek_darab.checked_mul(egyseg) else {
            break;
        };
        if teljes_meret == 0 {
            continue;
        }
        let adat = if teljes_meret <= inline_hatar {
            let Some(szelet) = nyers.get(..teljes_meret) else {
                break;
            };
            szelet
        } else {
            let Some(eltolas) = kulso_eltolas(tiff.sorrend, tiff.bigtiff, nyers) else {
                break;
            };
            let Some(szelet) = eltolas
                .checked_add(teljes_meret)
                .and_then(|veg| tiff.bajtok.get(eltolas..veg))
            else {
                // Olvashatatlan külső adattartománynál a Pillow megáll az IFD-ben.
                break;
            };
            szelet
        };

        feldolgoz(
            cimke,
            TiffMezo {
                tipus,
                darab: ertek_darab,
                adat,
            },
        );
    }
}

fn kulso_eltolas(sorrend: Bajsorrend, bigtiff: bool, nyers: &[u8]) -> Option<usize> {
    if bigtiff {
        let nyolc: [u8; 8] = nyers.try_into().ok()?;
        let ertek = match sorrend {
            Bajsorrend::Kis => u64::from_le_bytes(nyolc),
            Bajsorrend::Nagy => u64::from_be_bytes(nyolc),
        };
        usize::try_from(ertek).ok()
    } else {
        let negy: [u8; 4] = nyers.try_into().ok()?;
        let ertek = match sorrend {
            Bajsorrend::Kis => u32::from_le_bytes(negy),
            Bajsorrend::Nagy => u32::from_be_bytes(negy),
        };
        usize::try_from(ertek).ok()
    }
}

fn tipus_meret(tipus: u16) -> Option<usize> {
    match tipus {
        1 | 2 | 6 | 7 => Some(1),
        3 | 8 => Some(2),
        4 | 9 | 11 | 13 => Some(4),
        5 | 10 | 12 | 16 => Some(8),
        _ => None,
    }
}

fn egesz_tipus_meret(tipus: u16) -> Option<usize> {
    match tipus {
        3 | 8 => Some(2),
        4 | 9 | 13 => Some(4),
        6 => Some(1),
        16 => Some(8),
        _ => None,
    }
}

fn egesz_elem_at(tiff: &Tiff<'_>, mezo: TiffMezo<'_>, index: usize) -> Option<i64> {
    let meret = egesz_tipus_meret(mezo.tipus)?;
    let kezdet = index.checked_mul(meret)?;
    let veg = kezdet.checked_add(meret)?;
    let szelet = mezo.adat.get(kezdet..veg)?;
    match mezo.tipus {
        3 => {
            let par: [u8; 2] = szelet.try_into().ok()?;
            Some(i64::from(match tiff.sorrend {
                Bajsorrend::Kis => u16::from_le_bytes(par),
                Bajsorrend::Nagy => u16::from_be_bytes(par),
            }))
        }
        4 | 13 => {
            let negy: [u8; 4] = szelet.try_into().ok()?;
            Some(i64::from(match tiff.sorrend {
                Bajsorrend::Kis => u32::from_le_bytes(negy),
                Bajsorrend::Nagy => u32::from_be_bytes(negy),
            }))
        }
        6 => Some(i64::from(*szelet.first()? as i8)),
        8 => {
            let par: [u8; 2] = szelet.try_into().ok()?;
            Some(i64::from(match tiff.sorrend {
                Bajsorrend::Kis => i16::from_le_bytes(par),
                Bajsorrend::Nagy => i16::from_be_bytes(par),
            }))
        }
        9 => {
            let negy: [u8; 4] = szelet.try_into().ok()?;
            Some(i64::from(match tiff.sorrend {
                Bajsorrend::Kis => i32::from_le_bytes(negy),
                Bajsorrend::Nagy => i32::from_be_bytes(negy),
            }))
        }
        16 => {
            let nyolc: [u8; 8] = szelet.try_into().ok()?;
            let ertek = match tiff.sorrend {
                Bajsorrend::Kis => u64::from_le_bytes(nyolc),
                Bajsorrend::Nagy => u64::from_be_bytes(nyolc),
            };
            i64::try_from(ertek).ok()
        }
        _ => None,
    }
}

fn elso_egesz(tiff: &Tiff<'_>, mezo: TiffMezo<'_>) -> Option<i64> {
    egesz_elem_at(tiff, mezo, 0)
}

pub(crate) enum DatumBejegyzes {
    Szoveg(Vec<u8>),
    Megallit,
}

/// EXIF `DateTimeOriginal` (0x9003) nyers mezőjét értékeli a Pillow igazságérték-szabályával.
pub(crate) fn datum_bejegyzes_ertek(
    sorrend: Bajsorrend,
    tipus: u16,
    darab: usize,
    adat: &[u8],
) -> Option<DatumBejegyzes> {
    if tipus == 2 {
        let ertek = adat.strip_suffix(&[0]).unwrap_or(adat);
        return (!ertek.is_empty()).then(|| DatumBejegyzes::Szoveg(ertek.to_vec()));
    }
    if darab == 0 {
        return None;
    }
    let nem_ures = match tipus {
        1 | 7 => true,
        _ if darab > 1 => true,
        3 | 4 | 6 | 8 | 9 | 13 | 16 => adat.iter().any(|bajt| *bajt != 0),
        5 | 10 => {
            let (szamlalo, nevezo) = adat.split_at_checked(4)?;
            szamlalo != [0, 0, 0, 0] || nevezo == [0, 0, 0, 0]
        }
        11 => f32_szelet(sorrend, adat)? != 0.0,
        12 => f64_szelet(sorrend, adat)? != 0.0,
        _ => return None,
    };
    nem_ures.then_some(DatumBejegyzes::Megallit)
}

/// Egész és pontos egész értékű RATIONAL/SRATIONAL/FLOAT/DOUBLE mezőt is `i64`-ként olvas.
fn elso_szam_egesz(tiff: &Tiff<'_>, mezo: TiffMezo<'_>) -> Option<i64> {
    if let Some(egesz) = elso_egesz(tiff, mezo) {
        return Some(egesz);
    }
    if mezo.darab == 0 {
        return None;
    }
    match mezo.tipus {
        5 => {
            let (szamlalo, nevezo) = mezo.adat.get(..8)?.split_at(4);
            let szamlalo = u32_szelet(tiff.sorrend, szamlalo)?;
            let nevezo = u32_szelet(tiff.sorrend, nevezo)?;
            if nevezo == 0 || !szamlalo.is_multiple_of(nevezo) {
                return None;
            }
            Some(i64::from(szamlalo / nevezo))
        }
        10 => {
            let (szamlalo, nevezo) = mezo.adat.get(..8)?.split_at(4);
            let szamlalo = i64::from(i32_szelet(tiff.sorrend, szamlalo)?);
            let nevezo = i64::from(i32_szelet(tiff.sorrend, nevezo)?);
            if nevezo == 0 || szamlalo % nevezo != 0 {
                return None;
            }
            Some(szamlalo / nevezo)
        }
        11 => lebegopontos_egesz(f64::from(f32_szelet(tiff.sorrend, mezo.adat.get(..4)?)?)),
        12 => lebegopontos_egesz(f64_szelet(tiff.sorrend, mezo.adat.get(..8)?)?),
        _ => None,
    }
}

fn u32_szelet(sorrend: Bajsorrend, szelet: &[u8]) -> Option<u32> {
    let negy: [u8; 4] = szelet.try_into().ok()?;
    Some(match sorrend {
        Bajsorrend::Kis => u32::from_le_bytes(negy),
        Bajsorrend::Nagy => u32::from_be_bytes(negy),
    })
}

fn i32_szelet(sorrend: Bajsorrend, szelet: &[u8]) -> Option<i32> {
    let negy: [u8; 4] = szelet.try_into().ok()?;
    Some(match sorrend {
        Bajsorrend::Kis => i32::from_le_bytes(negy),
        Bajsorrend::Nagy => i32::from_be_bytes(negy),
    })
}

fn f32_szelet(sorrend: Bajsorrend, szelet: &[u8]) -> Option<f32> {
    let negy: [u8; 4] = szelet.try_into().ok()?;
    Some(match sorrend {
        Bajsorrend::Kis => f32::from_le_bytes(negy),
        Bajsorrend::Nagy => f32::from_be_bytes(negy),
    })
}

fn f64_szelet(sorrend: Bajsorrend, szelet: &[u8]) -> Option<f64> {
    let nyolc: [u8; 8] = szelet.try_into().ok()?;
    Some(match sorrend {
        Bajsorrend::Kis => f64::from_le_bytes(nyolc),
        Bajsorrend::Nagy => f64::from_be_bytes(nyolc),
    })
}

fn lebegopontos_egesz(ertek: f64) -> Option<i64> {
    if !ertek.is_finite() || ertek.fract() != 0.0 {
        return None;
    }
    if ertek < 0.0 || ertek > f64::from(u32::MAX) {
        return None;
    }
    Some(i64::from(ertek as u32))
}

fn egeszek(
    tiff: &Tiff<'_>,
    mezo: TiffMezo<'_>,
    kimenet: &mut [i64],
) -> Option<(usize, Option<i64>)> {
    let mut maximum = None;
    for index in 0..mezo.darab {
        let ertek = egesz_elem_at(tiff, mezo, index)?;
        if let Some(cel) = kimenet.get_mut(index) {
            *cel = ertek;
        }
        maximum = Some(maximum.map_or(ertek, |eddigi: i64| eddigi.max(ertek)));
    }
    Some((mezo.darab, maximum))
}

fn minta_formatum_ertek(tiff: &Tiff<'_>, mezo: TiffMezo<'_>) -> Option<i64> {
    if mezo.darab == 0 {
        return None;
    }
    let elso = egesz_elem_at(tiff, mezo, 0)?;
    if mezo.darab == 1 {
        return Some(elso);
    }
    if elso != 1 {
        return None;
    }
    for index in 1..mezo.darab {
        if egesz_elem_at(tiff, mezo, index)? != 1 {
            return None;
        }
    }
    Some(1)
}

fn bps_kibont(
    tiff: &Tiff<'_>,
    mezo: TiffMezo<'_>,
    mintak_szama: usize,
    levagott: usize,
    kimenet: &mut [i64; 6],
) -> Option<usize> {
    let tenyleges = mezo.darab.saturating_sub(levagott);
    if tenyleges == 0 {
        return None;
    }
    let masolando = tenyleges.min(mintak_szama);
    for (index, cel) in kimenet.iter_mut().take(masolando).enumerate() {
        *cel = egesz_elem_at(tiff, mezo, index)?;
    }
    if mintak_szama > tenyleges && tenyleges == 1 {
        let elso = kimenet[0];
        kimenet[..mintak_szama].fill(elso);
        return Some(mintak_szama);
    }
    Some(masolando)
}

fn planar2_extra_sik_kifutas(
    tiff: &Tiff<'_>,
    ifd0: &TiffIfd0<'_>,
    meret: (u32, u32),
    fotometria: i64,
    minta_formatum: i64,
    kitoltes: i64,
    bps: &[i64],
) -> bool {
    let (szelesseg, magassag) = meret;
    let Some(rawmode_hossz) = super::tiff_planar2::planar2_rawmode_hossz(
        tiff.sorrend,
        fotometria,
        minta_formatum,
        kitoltes,
        bps,
    ) else {
        return true;
    };

    let (eltolasok, csempek_sikonkent) = if let Some(eltolasok) = ifd0.csik_eltolasok {
        let sorok = match ifd0.sorok_csikonkent {
            Some(mezo) => {
                let Some(sorok) =
                    elso_egesz(tiff, mezo).and_then(|ertek| u32::try_from(ertek).ok())
                else {
                    return false;
                };
                sorok
            }
            None => magassag,
        };
        if sorok == 0 {
            return false;
        }
        (eltolasok, magassag.div_ceil(sorok))
    } else if let Some(eltolasok) = ifd0.csempe_eltolasok {
        let Some(csempe_szelesseg) = ifd0
            .csempe_szelesseg
            .and_then(|mezo| elso_egesz(tiff, mezo))
            .and_then(|ertek| u32::try_from(ertek).ok())
        else {
            return false;
        };
        let Some(csempe_magassag) = ifd0
            .csempe_magassag
            .and_then(|mezo| elso_egesz(tiff, mezo))
            .and_then(|ertek| u32::try_from(ertek).ok())
        else {
            return false;
        };
        if csempe_szelesseg == 0 || csempe_magassag == 0 {
            return false;
        }
        let csempe_oszlopok = szelesseg.div_ceil(csempe_szelesseg);
        let csempe_sorok = magassag.div_ceil(csempe_magassag);
        let Some(csempek) = csempe_oszlopok.checked_mul(csempe_sorok) else {
            return false;
        };
        (eltolasok, csempek)
    } else {
        return false;
    };

    let Some(ervenyes_sik_eltolasok) = usize::try_from(csempek_sikonkent)
        .ok()
        .and_then(|csempek| rawmode_hossz.checked_mul(csempek))
    else {
        return false;
    };
    eltolasok.darab > ervenyes_sik_eltolasok
}

fn mod_tamogatott(
    sorrend: Bajsorrend,
    fotometria: i64,
    minta_formatum: i64,
    kitoltes: i64,
    bps: &[i64],
    extra: &[i64],
) -> bool {
    let kis_endi = matches!(sorrend, Bajsorrend::Kis);
    match (fotometria, minta_formatum, kitoltes, extra) {
        (0, 1, 1, []) => matches!(bps, [1] | [2] | [4] | [8]) || (kis_endi && bps == [16]),
        (0, 1, 2, []) => matches!(bps, [1] | [2] | [4] | [8]),
        (0, 3, 1, []) => bps == [32],
        (1, 1, 1, []) => {
            matches!(bps, [1] | [2] | [4] | [8] | [16]) || (kis_endi && matches!(bps, [12] | [32]))
        }
        (1, 1, 1, [2]) => bps == [8, 8],
        (1, 1, 2, []) => matches!(bps, [1] | [2] | [4] | [8]) || (kis_endi && bps == [16]),
        (1, 2, 1, []) => matches!(bps, [8] | [16] | [32]),
        (1, 3, 1, []) => bps == [32],
        (2, 1, 1, []) => matches!(
            bps,
            [16, 16, 16] | [16, 16, 16, 16] | [8, 8, 8] | [8, 8, 8, 8]
        ),
        (2, 1, 1, [0..=2]) => matches!(bps, [16, 16, 16, 16] | [8, 8, 8, 8]),
        (2, 1, 1, [999]) => bps == [8, 8, 8, 8],
        (2, 1, 1, [0..=2, 0]) => bps == [8, 8, 8, 8, 8],
        (2, 1, 1, [0..=2, 0, 0]) => bps == [8, 8, 8, 8, 8, 8],
        (2, 1, 2, []) => bps == [8, 8, 8],
        (3, 1, 1, []) => matches!(bps, [1] | [2] | [4] | [8]),
        (3, 1, 1, [2]) => bps == [8, 8],
        (3, 1, 1, [0]) => bps == [8, 8],
        (3, 1, 2, []) => matches!(bps, [1] | [2] | [4] | [8]),
        (5, 1, 1, []) => matches!(bps, [16, 16, 16, 16] | [8, 8, 8, 8]),
        (5, 1, 1, [0]) => bps == [8, 8, 8, 8, 8],
        (5, 1, 1, [0, 0]) => bps == [8, 8, 8, 8, 8, 8],
        (6, 1, 1, []) => matches!(bps, [8, 8, 8] | [8]),
        (8, 1, 1, []) => bps == [8, 8, 8],
        _ => false,
    }
}

fn ifd0_metaadat(tiff: &Tiff<'_>, ifd0: &TiffIfd0<'_>) -> (Option<String>, u8) {
    let datum = match ifd0
        .exif_ifd
        .and_then(|mezo| elso_egesz(tiff, mezo))
        .and_then(|eltolas| usize::try_from(eltolas).ok())
        .and_then(|exif_ifd| szigoru_bejegyzes(tiff, exif_ifd, 0x9003))
        .and_then(|mezo| datum_bejegyzes_ertek(tiff.sorrend, mezo.tipus, mezo.darab, mezo.adat))
    {
        Some(DatumBejegyzes::Szoveg(ertek)) => datum_iso(&ertek),
        Some(DatumBejegyzes::Megallit) => None,
        None => ifd0
            .datum
            .and_then(ascii_szelet)
            .filter(|ertek| !ertek.is_empty())
            .and_then(datum_iso),
    };
    let tajolas = ifd0
        .tajolas
        .and_then(|mezo| elso_egesz(tiff, mezo))
        .and_then(tajolas_ervenyes)
        .unwrap_or(1);
    (datum, tajolas)
}

fn szigoru_bejegyzes<'a>(tiff: &Tiff<'a>, ifd: usize, keresett: u16) -> Option<TiffMezo<'a>> {
    let mut talalat = None;
    ifd_bejar(tiff, ifd, |cimke, mezo| {
        if cimke == keresett {
            talalat = Some(mezo);
        }
    });
    talalat
}

fn ascii_szelet(mezo: TiffMezo<'_>) -> Option<&[u8]> {
    if mezo.tipus != 2 {
        return None;
    }
    Some(mezo.adat.strip_suffix(&[0]).unwrap_or(mezo.adat))
}

#[cfg(test)]
mod tests;
