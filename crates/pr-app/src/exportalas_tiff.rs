//! Az exportált JPEG TIFF/EXIF blokkjának helyben írása, átméretezése,
//! GPS/Interop védelme és az IFD1 bélyegkép újraépítése (#787).

use std::collections::HashMap;

#[path = "exportalas_tiff_belyeg.rs"]
mod regi_belyeg;

use super::belyegkep;
use super::{app1, datum_szoveg, EXIF_ID};

const SHORT: u16 = 3;
const LONG: u16 = 4;
const RACIONALIS: u16 = 5;
const UNDEFINED: u16 = 7;
const IFD1_TAGEK: [u16; 6] = [0x0103, 0x011A, 0x011B, 0x0128, 0x0201, 0x0202];

pub(super) enum ExifEredmeny {
    Uj(Vec<u8>),
    Kiuritve,
    Hiba,
}

pub(super) struct ExifBemenet<'a> {
    pub(super) szegmens: Option<&'a [u8]>,
    pub(super) meret: Option<(u32, u32)>,
    pub(super) forras_meret: Option<(u32, u32)>,
    pub(super) kicsi: Option<&'a image::RgbImage>,
    pub(super) most: (i64, i64),
    pub(super) ido: Option<(i64, i64)>,
    pub(super) taken_at_override: Option<&'a str>,
    pub(super) vagott: bool,
}

enum Ertek {
    Egesz(u16, u32),
    Bajtok(u16, Vec<u8>),
}

struct Valt {
    tag: u16,
    ertek: Ertek,
    modja: u8, // 0 = mindig, 1 = csak_ha_hianyzik, 2 = csak_ha_megvan
}

#[derive(Clone, Copy)]
struct Bej {
    tag: u16,
    tipus: u16,
    darab: u32,
    hely: usize,
}

fn tmeret(tipus: u16) -> Option<usize> {
    [1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8, 4]
        .get(tipus.checked_sub(1)? as usize)
        .copied()
}

fn szam(buf: &[u8], hely: usize, szel: usize, k: bool) -> Option<u32> {
    let b = buf.get(hely..hely + szel)?;
    Some((0..szel).fold(0, |e, i| {
        e | u32::from(b[if k { i } else { szel - 1 - i }]) << (8 * i)
    }))
}

fn ir_szam(buf: &mut [u8], hely: usize, ertek: u32, szel: usize, k: bool) {
    for i in 0..szel {
        buf[hely + if k { i } else { szel - 1 - i }] = (ertek >> (8 * i)) as u8;
    }
}

fn ifd_olvas(buf: &[u8], kezd: usize, k: bool) -> Option<(Vec<Bej>, u32)> {
    if kezd < 8 {
        return None;
    }
    let darab = usize::try_from(szam(buf, kezd, 2, k)?).ok()?;
    let kov_hely = kezd.checked_add(2)?.checked_add(darab.checked_mul(12)?)?;
    let kov = szam(buf, kov_hely, 4, k)?;
    let mut ki = Vec::with_capacity(darab);
    for i in 0..darab {
        let hely = kezd + 2 + i * 12;
        ki.push(Bej {
            tag: szam(buf, hely, 2, k)? as u16,
            tipus: szam(buf, hely + 2, 2, k)? as u16,
            darab: szam(buf, hely + 4, 4, k)?,
            hely,
        });
    }
    Some((ki, kov))
}

fn fogl_hozzaad(
    fogl: &mut Vec<(usize, usize, usize)>,
    buf: &[u8],
    hely: usize,
    lista: &[Bej],
    orig_len: usize,
    k: bool,
) {
    fogl.push((hely, hely + 2 + lista.len() * 12 + 4, usize::MAX));
    for b in lista {
        let Some(meret) = tmeret(b.tipus).and_then(|m| m.checked_mul(b.darab as usize)) else {
            continue;
        };
        if meret <= 4 {
            continue;
        }
        if let Some(off) = szam(buf, b.hely + 8, 4, k).map(|v| v as usize) {
            if off.checked_add(meret).is_some_and(|veg| veg <= orig_len) {
                fogl.push((off, off + meret, b.hely));
            }
        }
    }
    fogl.extend(regi_belyeg::elonezet_tartomanyok(buf, lista, orig_len, k));
}

fn mutatott_ifd(
    buf: &[u8],
    mutato: Option<&Bej>,
    orig_len: usize,
    k: bool,
    fogl: &mut Vec<(usize, usize, usize)>,
) -> Vec<Bej> {
    let Some(m) = mutato else {
        return Vec::new();
    };
    if !matches!(m.tipus, 4 | 13) || m.darab != 1 {
        return Vec::new();
    }
    let Some(off) = szam(buf, m.hely + 8, 4, k).map(|v| v as usize) else {
        return Vec::new();
    };
    let Some((lista, _)) = ifd_olvas(buf, off, k) else {
        return Vec::new();
    };
    fogl_hozzaad(fogl, buf, off, &lista, orig_len, k);
    lista
}

fn interop_ifd(
    buf: &[u8],
    exif: &[Bej],
    orig_len: usize,
    k: bool,
    fogl: &mut Vec<(usize, usize, usize)>,
) -> Option<(Option<Bej>, Vec<Bej>, u32)> {
    let mutatok: Vec<&Bej> = exif.iter().filter(|b| b.tag == 0xA005).collect();
    if mutatok.is_empty() {
        return Some((None, Vec::new(), 0));
    }
    if mutatok.len() > 1 {
        let _ = mutatott_ifd(buf, Some(mutatok[0]), orig_len, k, fogl);
        return None;
    }
    let m = *mutatok[0];
    if !matches!(m.tipus, 4 | 13) || m.darab != 1 {
        return None;
    }
    let off = szam(buf, m.hely + 8, 4, k)? as usize;
    let (tagek, kov) = ifd_olvas(buf, off, k)?;
    fogl_hozzaad(fogl, buf, off, &tagek, orig_len, k);
    Some((Some(m), tagek, kov))
}

fn egesz_lista(buf: &[u8], b: &Bej, orig_len: usize, k: bool) -> Option<Vec<usize>> {
    let elem_szel: usize = match b.tipus {
        SHORT => 2,
        LONG | 13 => 4,
        _ => return None,
    };
    let db = usize::try_from(b.darab).ok()?;
    let ossz = elem_szel.checked_mul(db)?;
    if db == 0 {
        return None;
    }
    let alap = if ossz <= 4 {
        b.hely + 8
    } else {
        let off = usize::try_from(szam(buf, b.hely + 8, 4, k)?).ok()?;
        if off.checked_add(ossz).is_none_or(|veg| veg > orig_len) {
            return None;
        }
        off
    };
    let mut ki = Vec::with_capacity(db);
    for i in 0..db {
        ki.push(usize::try_from(szam(buf, alap + i * elem_szel, elem_szel, k)?).ok()?);
    }
    Some(ki)
}

fn cel_szabad(
    kezdet: usize,
    hossz: usize,
    kiveve: usize,
    orig_len: usize,
    fogl: &[(usize, usize, usize)],
) -> bool {
    let Some(veg) = kezdet.checked_add(hossz) else {
        return false;
    };
    kezdet >= 8
        && veg <= orig_len
        && !fogl
            .iter()
            .any(|f| f.2 != kiveve && kezdet < f.1 && f.0 < veg)
}

/// Az IFD0 tájolása 1-re, az IFD-lánc elvágva és a forrás bélyegképe törölve.
pub(super) fn tajolas_egre(szegmens: &[u8]) -> Vec<u8> {
    tajolas_egre_biztonsagos(szegmens, false).unwrap_or_else(|| szegmens.to_vec())
}

/// A tájolás és a bélyegkép biztonságos frissítése; `None` olvashatatlan IFD-nél, és vágott
/// képnél akkor is, ha a régi bélyegkép nem törölhető.
pub(super) fn tajolas_egre_biztonsagos(szegmens: &[u8], vagott: bool) -> Option<Vec<u8>> {
    let mut buf = szegmens.get(4 + EXIF_ID.len()..)?.to_vec();
    let k = match buf.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return None,
    };
    let ifd0_h = usize::try_from(szam(&buf, 4, 4, k)?).ok()?;
    let (ifd0, ifd1_h) = ifd_olvas(&buf, ifd0_h, k)?;
    let mut orig_len = buf.len();
    let mut fogl = Vec::new();
    fogl_hozzaad(&mut fogl, &buf, ifd0_h, &ifd0, orig_len, k);
    let exif = mutatott_ifd(
        &buf,
        ifd0.iter().find(|b| b.tag == 0x8769),
        orig_len,
        k,
        &mut fogl,
    );
    let _ = mutatott_ifd(
        &buf,
        ifd0.iter().find(|b| b.tag == 0x8825),
        orig_len,
        k,
        &mut fogl,
    );
    let _ = interop_ifd(&buf, &exif, orig_len, k, &mut fogl);
    let ifdk = regi_belyeg::ifd_lanc_tagek(&buf, ifd0_h, ifd1_h, &mut fogl, k, vagott)?;

    for b in &ifd0 {
        if b.tag == 0x0112 && b.darab == 1 && (b.tipus == SHORT || b.tipus == LONG) {
            let szel = if b.tipus == SHORT { 2 } else { 4 };
            ir_szam(&mut buf, b.hely + 8, 1, szel, k);
        }
    }
    let lanc_vege = ifd0_h + 2 + ifd0.len() * 12;
    buf[lanc_vege..lanc_vege + 4].fill(0);
    let teljes = regi_belyeg::regi_elonezet_torlese(&mut buf, &ifdk, &mut orig_len, &fogl, k);
    if vagott && !teljes {
        return None;
    }
    app1(EXIF_ID, &buf)
}

fn helyben_irhato(
    buf: &mut [u8],
    b: &Bej,
    ertek: &Ertek,
    k: bool,
    orig_len: usize,
    fogl: &[(usize, usize, usize)],
) -> bool {
    match ertek {
        Ertek::Egesz(_, val) => {
            if b.darab != 1 || (b.tipus != SHORT && b.tipus != LONG) {
                return false;
            }
            if b.tipus == SHORT && *val > 0xFFFF {
                return false;
            }
            let szel = if b.tipus == SHORT { 2 } else { 4 };
            ir_szam(buf, b.hely + 8, *val, szel, k);
            true
        }
        Ertek::Bajtok(tipus, bajtok) => {
            if b.tipus != *tipus || (b.darab as usize) < bajtok.len() {
                return false;
            }
            let Some(meret) = tmeret(b.tipus).and_then(|m| m.checked_mul(b.darab as usize)) else {
                return false;
            };
            let hely = if meret <= 4 {
                b.hely + 8
            } else {
                let Some(h) = szam(buf, b.hely + 8, 4, k).map(|v| v as usize) else {
                    return false;
                };
                if !cel_szabad(h, meret, b.hely, orig_len, fogl) {
                    return false;
                }
                h
            };
            buf[hely..hely + bajtok.len()].copy_from_slice(bajtok);
            buf[hely + bajtok.len()..hely + meret].fill(0);
            true
        }
    }
}

struct NyersErtek {
    tipus: u16,
    darab: u32,
    bajtok: Vec<u8>,
}

fn nyers_ertek(ertek: &Ertek, k: bool) -> NyersErtek {
    match ertek {
        Ertek::Egesz(tipus, val) => {
            let t = if *tipus == SHORT && *val > 0xFFFF {
                LONG
            } else {
                *tipus
            };
            let szel = if t == SHORT { 2 } else { 4 };
            let mut b = vec![0u8; szel];
            ir_szam(&mut b, 0, *val, szel, k);
            NyersErtek {
                tipus: t,
                darab: 1,
                bajtok: b,
            }
        }
        Ertek::Bajtok(tipus, bajtok) => {
            let elem = tmeret(*tipus).unwrap_or(1);
            let db = (bajtok.len() / elem) as u32;
            NyersErtek {
                tipus: *tipus,
                darab: db,
                bajtok: bajtok.clone(),
            }
        }
    }
}

/// Az IFD-bejegyzések rendezése: érvényesek tag szerint stabilan; az
/// érvénytelen típusúak a forrásbeli előző érvényes sor után maradnak.
fn rendez_ifd(sorok: Vec<(u16, u16, u32, Vec<u8>, bool)>) -> Vec<(u16, u16, u32, Vec<u8>, bool)> {
    if sorok.iter().all(|s| tmeret(s.1).is_some()) {
        let mut ki = sorok;
        ki.sort_by_key(|s| s.0);
        return ki;
    }
    let mut kozepen = vec![false; sorok.len()];
    let mut van_utana = false;
    for i in (0..sorok.len()).rev() {
        if tmeret(sorok[i].1).is_none() {
            if van_utana {
                kozepen[i] = true;
            }
        } else if !sorok[i].4 {
            van_utana = true;
        }
    }
    let mut utana: HashMap<Option<usize>, Vec<usize>> = HashMap::new();
    let mut vegen = Vec::new();
    let mut elozo: Option<usize> = None;
    for (i, sor) in sorok.iter().enumerate() {
        if tmeret(sor.1).is_none() {
            if kozepen[i] {
                utana.entry(elozo).or_default().push(i);
            } else {
                vegen.push(i);
            }
        } else if !sor.4 {
            elozo = Some(i);
        }
    }
    let mut ervenyes: Vec<usize> = (0..sorok.len())
        .filter(|&i| tmeret(sorok[i].1).is_some())
        .collect();
    ervenyes.sort_by_key(|&i| sorok[i].0);
    let mut rend = utana.remove(&None).unwrap_or_default();
    for i in ervenyes {
        rend.push(i);
        if let Some(extr) = utana.remove(&Some(i)) {
            rend.extend(extr);
        }
    }
    rend.extend(vegen);
    let mut opciok: Vec<_> = sorok.into_iter().map(Some).collect();
    rend.into_iter().filter_map(|i| opciok[i].take()).collect()
}

fn ifd_frissit(
    buf: &mut Vec<u8>,
    regiek: &[Bej],
    valt: &[Valt],
    kov: u32,
    k: bool,
    orig_len: usize,
    fogl: &[(usize, usize, usize)],
) -> Option<Option<usize>> {
    let mut ujak: Vec<(u16, NyersErtek)> = Vec::new();
    for v in valt {
        let meg: Vec<&Bej> = regiek.iter().filter(|b| b.tag == v.tag).collect();
        if meg.is_empty() && v.modja == 2 {
            continue;
        }
        if !meg.is_empty() && v.modja != 1 && meg.len() > 1 {
            return None;
        }
        if let Some(&b) = meg.first() {
            if v.modja == 1 || helyben_irhato(buf, b, &v.ertek, k, orig_len, fogl) {
                continue;
            }
        }
        ujak.push((v.tag, nyers_ertek(&v.ertek, k)));
    }
    if ujak.is_empty() {
        return Some(None);
    }
    let mut sorok = Vec::new();
    for b in regiek {
        if !ujak.iter().any(|(tag, _)| *tag == b.tag) {
            sorok.push((
                b.tag,
                b.tipus,
                b.darab,
                buf[b.hely + 8..b.hely + 12].to_vec(),
                false,
            ));
        }
    }
    for (tag, nyers) in ujak {
        sorok.push((tag, nyers.tipus, nyers.darab, nyers.bajtok, true));
    }
    let sorok = rendez_ifd(sorok);
    if sorok.len() > 0xFFFF {
        return None;
    }
    if buf.len() % 2 == 1 {
        buf.push(0);
    }
    let kezd = buf.len();
    let tabla_hossz = 2 + sorok.len() * 12 + 4;
    let adat_kezd = kezd + tabla_hossz;
    buf.resize(adat_kezd, 0);
    ir_szam(buf, kezd, sorok.len() as u32, 2, k);
    for (i, (tag, tipus, darab, ertek, uj_e)) in sorok.iter().enumerate() {
        let hely = kezd + 2 + i * 12;
        ir_szam(buf, hely, u32::from(*tag), 2, k);
        ir_szam(buf, hely + 2, u32::from(*tipus), 2, k);
        ir_szam(buf, hely + 4, *darab, 4, k);
        if *uj_e && ertek.len() > 4 {
            if buf.len() % 2 == 1 {
                buf.push(0);
            }
            let uj_off = u32::try_from(buf.len()).ok()?;
            ir_szam(buf, hely + 8, uj_off, 4, k);
            buf.extend_from_slice(ertek);
        } else {
            let max = ertek.len().min(4);
            buf[hely + 8..hely + 8 + max].copy_from_slice(&ertek[..max]);
        }
    }
    ir_szam(buf, kezd + 2 + sorok.len() * 12, kov, 4, k);
    Some(Some(kezd))
}

fn ifd1_epites(buf: &mut Vec<u8>, jpeg: &[u8], k: bool) -> Option<usize> {
    if buf.len() % 2 == 1 {
        buf.push(0);
    }
    let kezd = buf.len();
    let tabla = 2 + 12 * IFD1_TAGEK.len() + 4;
    let x_off = u32::try_from(kezd + tabla).ok()?;
    let y_off = u32::try_from(kezd + tabla + 8).ok()?;
    let kep_off = u32::try_from(kezd + tabla + 16).ok()?;
    let kep_len = u32::try_from(jpeg.len()).ok()?;
    buf.resize(kezd + tabla + 16, 0);
    ir_szam(buf, kezd, IFD1_TAGEK.len() as u32, 2, k);
    let sorok = [
        (IFD1_TAGEK[0], SHORT, 6u32),
        (IFD1_TAGEK[1], RACIONALIS, x_off),
        (IFD1_TAGEK[2], RACIONALIS, y_off),
        (IFD1_TAGEK[3], SHORT, 2u32),
        (IFD1_TAGEK[4], LONG, kep_off),
        (IFD1_TAGEK[5], LONG, kep_len),
    ];
    for (i, (tag, tipus, ertek)) in sorok.iter().enumerate() {
        let hely = kezd + 2 + i * 12;
        ir_szam(buf, hely, u32::from(*tag), 2, k);
        ir_szam(buf, hely + 2, u32::from(*tipus), 2, k);
        ir_szam(buf, hely + 4, 1, 4, k);
        let szel = if *tipus == SHORT { 2 } else { 4 };
        ir_szam(buf, hely + 8, *ertek, szel, k);
    }
    ir_szam(buf, x_off as usize, 72, 4, k);
    ir_szam(buf, x_off as usize + 4, 1, 4, k);
    ir_szam(buf, y_off as usize, 72, 4, k);
    ir_szam(buf, y_off as usize + 4, 1, 4, k);
    buf.extend_from_slice(jpeg);
    if jpeg.len() % 2 == 1 {
        buf.push(0);
    }
    Some(kezd)
}

pub(super) fn exif_uj(bemenet: ExifBemenet<'_>) -> ExifEredmeny {
    let mut buf = bemenet
        .szegmens
        .map_or(b"II*\0\x08\0\0\0\0\0\0\0\0\0".to_vec(), |s| {
            s[10..].to_vec()
        });
    let k = match buf.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return ExifEredmeny::Hiba,
    };
    let Some(ifd0_h) = szam(&buf, 4, 4, k).and_then(|o| usize::try_from(o).ok()) else {
        return ExifEredmeny::Hiba;
    };
    let Some((ifd0, ifd1_h)) = ifd_olvas(&buf, ifd0_h, k) else {
        return ExifEredmeny::Hiba;
    };
    let mut orig_len = buf.len();
    let mut fogl = Vec::new();
    fogl_hozzaad(&mut fogl, &buf, ifd0_h, &ifd0, orig_len, k);

    let exif_mutato = ifd0.iter().find(|b| b.tag == 0x8769).copied();
    let (exif, exif_kov) = match exif_mutato {
        Some(b) if matches!(b.tipus, 4 | 13) && b.darab == 1 => {
            let Some(hely) = szam(&buf, b.hely + 8, 4, k).and_then(|o| usize::try_from(o).ok())
            else {
                return ExifEredmeny::Hiba;
            };
            let Some((e, kov)) = ifd_olvas(&buf, hely, k) else {
                return ExifEredmeny::Hiba;
            };
            fogl_hozzaad(&mut fogl, &buf, hely, &e, orig_len, k);
            (e, kov)
        }
        Some(_) => return ExifEredmeny::Hiba,
        None => (Vec::new(), 0),
    };

    let _ = mutatott_ifd(
        &buf,
        ifd0.iter().find(|b| b.tag == 0x8825),
        orig_len,
        k,
        &mut fogl,
    );
    let interop = interop_ifd(&buf, &exif, orig_len, k, &mut fogl);
    let Some(ifdk) =
        regi_belyeg::ifd_lanc_tagek(&buf, ifd0_h, ifd1_h, &mut fogl, k, bemenet.vagott)
    else {
        return ExifEredmeny::Hiba;
    };
    let teljes = regi_belyeg::regi_elonezet_torlese(&mut buf, &ifdk, &mut orig_len, &fogl, k);
    if bemenet.vagott && !teljes {
        return ExifEredmeny::Hiba;
    }

    let szoveg = |s: &str| [s.as_bytes(), b"\0"].concat();
    let datum =
        |i: i64, e: i64| szoveg(&datum_szoveg(i, e)[..19].replace('-', ":").replace('T', " "));
    let nev = szoveg("PicaRust");

    let mut exif_v = vec![Valt {
        tag: 0x9000,
        ertek: Ertek::Bajtok(UNDEFINED, b"0220".to_vec()),
        modja: 1,
    }];
    if let Some((szel, mag)) = bemenet.meret {
        exif_v.push(Valt {
            tag: 0xA002,
            ertek: Ertek::Egesz(SHORT, szel),
            modja: 0,
        });
        exif_v.push(Valt {
            tag: 0xA003,
            ertek: Ertek::Egesz(SHORT, mag),
            modja: 0,
        });
    }
    if let Some(ov) = bemenet.taken_at_override {
        exif_v.push(Valt {
            tag: 0x9003,
            ertek: Ertek::Bajtok(2, szoveg(ov)),
            modja: 0,
        });
    } else if let Some((ido, e)) = bemenet.ido {
        exif_v.push(Valt {
            tag: 0x9003,
            ertek: Ertek::Bajtok(2, datum(ido, e)),
            modja: 1,
        });
    }

    let mut uj_exif_extra: Vec<Valt> = Vec::new();
    if let (Some((src_sz, src_m)), Some((mutato, interop_tagek, interop_kov))) =
        (bemenet.forras_meret, interop)
    {
        let interop_v = [
            Valt {
                tag: 0x0002,
                ertek: Ertek::Bajtok(UNDEFINED, b"0100".to_vec()),
                modja: 1,
            },
            Valt {
                tag: 0x1001,
                ertek: Ertek::Egesz(LONG, src_sz),
                modja: 1,
            },
            Valt {
                tag: 0x1002,
                ertek: Ertek::Egesz(LONG, src_m),
                modja: 1,
            },
        ];
        let Some(uj_interop_h) = ifd_frissit(
            &mut buf,
            &interop_tagek,
            &interop_v,
            interop_kov,
            k,
            orig_len,
            &fogl,
        ) else {
            return ExifEredmeny::Hiba;
        };
        if let Some(hely) = uj_interop_h {
            if let Some(m) = mutato {
                let szel = if m.tipus == SHORT { 2 } else { 4 };
                ir_szam(&mut buf, m.hely + 8, hely as u32, szel, k);
            } else {
                uj_exif_extra.push(Valt {
                    tag: 0xA005,
                    ertek: Ertek::Egesz(LONG, hely as u32),
                    modja: 0,
                });
            }
        }
    }
    exif_v.extend(uj_exif_extra);

    let Some(uj_exif_h) = ifd_frissit(&mut buf, &exif, &exif_v, exif_kov, k, orig_len, &fogl)
    else {
        return ExifEredmeny::Hiba;
    };

    let mut ifd0_v = vec![
        Valt {
            tag: 0x0131,
            ertek: Ertek::Bajtok(2, nev.clone()),
            modja: 1,
        },
        Valt {
            tag: 0x013B,
            ertek: Ertek::Bajtok(2, nev),
            modja: 1,
        },
        Valt {
            tag: 0x0132,
            ertek: Ertek::Bajtok(2, datum(bemenet.most.0, bemenet.most.1)),
            modja: 0,
        },
        Valt {
            tag: 0x0112,
            ertek: Ertek::Egesz(SHORT, 1),
            modja: 2,
        },
    ];
    if let Some(hely) = uj_exif_h {
        if let Some(m) = exif_mutato {
            let szel = if m.tipus == SHORT { 2 } else { 4 };
            ir_szam(&mut buf, m.hely + 8, hely as u32, szel, k);
        } else {
            ifd0_v.push(Valt {
                tag: 0x8769,
                ertek: Ertek::Egesz(LONG, hely as u32),
                modja: 0,
            });
        }
    }
    let Some(uj_ifd0_h) = ifd_frissit(&mut buf, &ifd0, &ifd0_v, ifd1_h, k, orig_len, &fogl) else {
        return ExifEredmeny::Hiba;
    };
    let ifd0_hely = match uj_ifd0_h {
        Some(hely) => {
            ir_szam(&mut buf, 4, hely as u32, 4, k);
            hely
        }
        None => ifd0_h,
    };
    let ifd0_db = szam(&buf, ifd0_hely, 2, k).unwrap_or(0) as usize;
    let ifd0_kov_hely = ifd0_hely + 2 + ifd0_db * 12;

    if let Some(kicsi) = bemenet.kicsi {
        for q in belyegkep::MINOSEGEK {
            let Some(jpeg) = belyegkep::kodol_belyegkep(kicsi, q) else {
                ir_szam(&mut buf, ifd0_kov_hely, 0, 4, k);
                return app1(EXIF_ID, &buf).map_or(ExifEredmeny::Hiba, ExifEredmeny::Uj);
            };
            let mut jelolt = buf.clone();
            if let Some(ifd1_off) = ifd1_epites(&mut jelolt, &jpeg, k) {
                ir_szam(&mut jelolt, ifd0_kov_hely, ifd1_off as u32, 4, k);
                if let Some(seg) = app1(EXIF_ID, &jelolt) {
                    return ExifEredmeny::Uj(seg);
                }
            }
        }
        return ExifEredmeny::Kiuritve;
    }

    ir_szam(&mut buf, ifd0_kov_hely, 0, 4, k);
    app1(EXIF_ID, &buf).map_or(ExifEredmeny::Hiba, ExifEredmeny::Uj)
}

/// A meglévő (vagy hiányzó) EXIF APP1 szegmens frissítése csak `DateTimeOriginal` (0x9003) és
/// hiányzó `ExifVersion` (0x9000) mezőkkel; az IFD0, GPS, Interop és IFD1 változatlan marad.
pub(crate) fn idobelyeg_exif_frissit(szegmens: Option<&[u8]>, exif_datum: &str) -> Option<Vec<u8>> {
    let mut buf = match szegmens {
        Some(seg) => seg.get(4 + EXIF_ID.len()..)?.to_vec(),
        None => b"II*\0\x08\0\0\0\0\0\0\0\0\0".to_vec(),
    };
    let k = match buf.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return None,
    };
    let ifd0_h = usize::try_from(szam(&buf, 4, 4, k)?).ok()?;
    let (ifd0, ifd1_h) = ifd_olvas(&buf, ifd0_h, k)?;
    let orig_len = buf.len();
    let mut fogl = Vec::new();
    fogl_hozzaad(&mut fogl, &buf, ifd0_h, &ifd0, orig_len, k);

    let exif_mutato = ifd0.iter().find(|b| b.tag == 0x8769).copied();
    let (exif, exif_kov) = match exif_mutato {
        Some(b) if matches!(b.tipus, 4 | 13) && b.darab == 1 => {
            let hely = usize::try_from(szam(&buf, b.hely + 8, 4, k)?).ok()?;
            let (e, kov) = ifd_olvas(&buf, hely, k)?;
            fogl_hozzaad(&mut fogl, &buf, hely, &e, orig_len, k);
            (e, kov)
        }
        Some(_) => return None,
        None => (Vec::new(), 0),
    };
    let _ = mutatott_ifd(
        &buf,
        ifd0.iter().find(|b| b.tag == 0x8825),
        orig_len,
        k,
        &mut fogl,
    );
    let _ = interop_ifd(&buf, &exif, orig_len, k, &mut fogl);
    let mut kovetkezo = usize::try_from(ifd1_h).ok().unwrap_or(0);
    let mut korlat = 0usize;
    while kovetkezo != 0 && korlat < 8 {
        let Some((ifd, kov)) = ifd_olvas(&buf, kovetkezo, k) else {
            break;
        };
        fogl_hozzaad(&mut fogl, &buf, kovetkezo, &ifd, orig_len, k);
        kovetkezo = usize::try_from(kov).ok().unwrap_or(0);
        korlat += 1;
    }

    let szoveg = [exif_datum.as_bytes(), b"\0"].concat();
    let exif_v = [
        Valt {
            tag: 0x9003,
            ertek: Ertek::Bajtok(2, szoveg),
            modja: 0,
        },
        Valt {
            tag: 0x9000,
            ertek: Ertek::Bajtok(UNDEFINED, b"0220".to_vec()),
            modja: 1,
        },
    ];
    let uj_exif_h = ifd_frissit(&mut buf, &exif, &exif_v, exif_kov, k, orig_len, &fogl)?;
    if let Some(hely) = uj_exif_h {
        if let Some(m) = exif_mutato {
            let szel = if m.tipus == SHORT { 2 } else { 4 };
            ir_szam(&mut buf, m.hely + 8, hely as u32, szel, k);
        } else {
            let ifd0_v = [Valt {
                tag: 0x8769,
                ertek: Ertek::Egesz(LONG, hely as u32),
                modja: 0,
            }];
            if let Some(uj_ifd0_h) =
                ifd_frissit(&mut buf, &ifd0, &ifd0_v, ifd1_h, k, orig_len, &fogl)?
            {
                ir_szam(&mut buf, 4, uj_ifd0_h as u32, 4, k);
            }
        }
    }
    app1(EXIF_ID, &buf)
}
