//! GIF, BMP, TIFF és WEBP képmetaadatok olvasása bájttömbből.
//!
//! A modul nem dekódol képadatot és nem végez lemezműveletet; csak a fejléceket,
//! darabokat és az első IFD metaadatait vizsgálja korlátos (O(1)) memóriával.
//! WEBP és TIFF esetén a hívónak a teljes fájl bájtjait át kell adnia, mert a
//! WEBP-ben az EXIF és az XMP a fájl végén állhat, a TIFF-ben pedig az
//! IFD-mutatók bárhová mutathatnak a fájlon belül.

mod tiff;
mod tiff_planar2;

use crate::{Metaadat, Tiff, PILLOW_MAX_KEPMERET_PIXELS};

pub(crate) use tiff::{datum_bejegyzes_ertek, DatumBejegyzes, TiffXmp};

struct WebpAdat<'a> {
    szelesseg: u32,
    magassag: u32,
    exif: Option<&'a [u8]>,
    xmp: Option<&'a [u8]>,
    icc: bool,
}

/// GIF, BMP, TIFF vagy WEBP bájtokból kiolvassa a dátumot, tájolást és méretet.
pub(crate) fn olvas(bajtok: &[u8]) -> Metaadat {
    if bajtok.starts_with(b"GIF87a") || bajtok.starts_with(b"GIF89a") {
        return gif_olvas(bajtok).unwrap_or_default();
    }
    if bajtok.starts_with(b"BM") {
        return bmp_olvas(bajtok).unwrap_or_default();
    }
    if bajtok.starts_with(b"II") || bajtok.starts_with(b"MM") {
        return tiff::olvas(bajtok).unwrap_or_default();
    }
    if bajtok.get(..4) == Some(b"RIFF") && bajtok.get(8..12) == Some(b"WEBP") {
        return webp_olvas(bajtok).unwrap_or_default();
    }
    Metaadat::default()
}

/// WEBP bájtokból kinyeri az érvényes EXIF TIFF-szeletet a GPS-olvasáshoz.
pub(crate) fn webp_exif_szelet(bajtok: &[u8]) -> Option<&[u8]> {
    webp_elemzes(bajtok)?.exif
}

pub(crate) fn webp_xmp_szelet(bajtok: &[u8]) -> Option<&[u8]> {
    webp_elemzes(bajtok)?.xmp
}

pub(crate) fn webp_icc_van(bajtok: &[u8]) -> bool {
    webp_elemzes(bajtok).is_some_and(|adat| adat.icc)
}

/// TIFF fájl első IFD-jének egy mezője (típus és adat), klasszikus és BigTIFF alakban is.
pub(crate) fn tiff_ifd0_mezo(bajtok: &[u8], cimke: u16) -> Option<(u16, &[u8])> {
    let kep = crate::Tiff::uj_kep(bajtok)?;
    let mut talalat = None;
    tiff::ifd_bejar(&kep, kep.elso_ifd, |egy_cimke, mezo| {
        if egy_cimke == cimke {
            talalat = Some((mezo.tipus, mezo.adat));
        }
    });
    talalat
}

/// TIFF bájtokból az első IFD 700-as XMP-tagját adja vissza, ha a Pillow meg tudja nyitni a képet,
/// és a PicasaPy olvasója nem bukik el rajta.
pub(crate) fn tiff_xmp(bajtok: &[u8]) -> Option<TiffXmp<'_>> {
    tiff::xmp(bajtok)
}

fn gif_olvas(bajtok: &[u8]) -> Option<Metaadat> {
    let lsd_szelesseg = le_u16(bajtok, 6)?;
    let lsd_magassag = le_u16(bajtok, 8)?;
    let packed = *bajtok.get(10)?;
    let mut hely = 13usize;
    if packed & 0x80 != 0 {
        let gct_hossz = gif_szintabla_meret(packed)?;
        let gct_veg = hely.checked_add(gct_hossz)?;
        bajtok.get(hely..gct_veg)?;
        hely = gct_veg;
    }

    while hely < bajtok.len() {
        let jelolo = *bajtok.get(hely)?;
        hely = hely.checked_add(1)?;
        match jelolo {
            0x21 => {
                // Kiterjesztési blokk: címke + hossz-prefixelt alblokkok 0x00 lezárásig.
                let cimke = *bajtok.get(hely)?;
                hely = hely.checked_add(1)?;
                let elso_hossz = usize::from(*bajtok.get(hely)?);
                hely = hely.checked_add(1)?;
                if elso_hossz == 0 {
                    // A Pillow 0xFE (komment) kivételével üres első alblokknál a következő bájtot
                    // újabb alblokk-hosszként olvassa tovább (`while self.data(): pass`).
                    if cimke == 0xfe {
                        continue;
                    }
                } else {
                    let veg = hely.checked_add(elso_hossz)?;
                    let elso_blokk = bajtok.get(hely..veg)?;
                    if cimke == 0xf9
                        && (elso_hossz < 3 || (elso_blokk[0] & 0x01 != 0 && elso_hossz < 4))
                    {
                        return None;
                    }
                    hely = veg;
                }
                loop {
                    let hossz = usize::from(*bajtok.get(hely)?);
                    hely = hely.checked_add(1)?;
                    if hossz == 0 {
                        break;
                    }
                    let veg = hely.checked_add(hossz)?;
                    bajtok.get(hely..veg)?;
                    hely = veg;
                }
            }
            0x2c => {
                let bal = le_u16(bajtok, hely)?;
                let felso = le_u16(bajtok, hely.checked_add(2)?)?;
                let kep_szelesseg = le_u16(bajtok, hely.checked_add(4)?)?;
                let kep_magassag = le_u16(bajtok, hely.checked_add(6)?)?;
                let kep_packed = *bajtok.get(hely.checked_add(8)?)?;
                hely = hely.checked_add(9)?;
                if kep_packed & 0x80 != 0 {
                    let lct_hossz = gif_szintabla_meret(kep_packed)?;
                    let lct_veg = hely.checked_add(lct_hossz)?;
                    bajtok.get(hely..lct_veg)?;
                    hely = lct_veg;
                }
                // A Pillow az első képkocka LZW-minimumkódhosszát is megköveteli.
                bajtok.get(hely)?;

                let szelesseg =
                    u32::from(lsd_szelesseg).max(u32::from(bal) + u32::from(kep_szelesseg));
                let magassag =
                    u32::from(lsd_magassag).max(u32::from(felso) + u32::from(kep_magassag));
                let (szelesseg, magassag) = pixel_korlat_ervenyes(szelesseg, magassag)?;
                return Some(Metaadat {
                    szelesseg: Some(szelesseg),
                    magassag: Some(magassag),
                    ..Metaadat::default()
                });
            }
            0x3b => return None,
            // A Pillow az ismeretlen bájtokat átugorja a blokkok között.
            _ => {}
        }
    }
    None
}

fn gif_szintabla_meret(packed: u8) -> Option<usize> {
    let szinek = 1usize.checked_shl(u32::from(packed & 0x07) + 1)?;
    szinek.checked_mul(3)
}

fn bmp_olvas(bajtok: &[u8]) -> Option<Metaadat> {
    let dib_meret = le_u32(bajtok, 14)?;
    if !matches!(dib_meret, 12 | 40 | 52 | 56 | 64 | 108 | 124) {
        return None;
    }
    let dib_veg = 14usize.checked_add(usize::try_from(dib_meret).ok()?)?;
    bajtok.get(..dib_veg)?;

    let (szelesseg, magassag, bpp, bi_clr_used) = if dib_meret == 12 {
        (
            u32::from(le_u16(bajtok, 18)?),
            u32::from(le_u16(bajtok, 20)?),
            le_u16(bajtok, 24)?,
            0u32,
        )
    } else {
        let szelesseg = le_u32(bajtok, 18)?;
        // A Pillow a magasság felső bájtja (eltolás 25 == 0xFF) alapján dönt a tükrözésről.
        let magassag = if *bajtok.get(25)? == 0xff {
            0u32.wrapping_sub(le_u32(bajtok, 22)?)
        } else {
            le_u32(bajtok, 22)?
        };
        let bpp = le_u16(bajtok, 28)?;
        let tomorites = le_u32(bajtok, 30)?;
        let bi_clr_used = le_u32(bajtok, 46)?;
        if !matches!(tomorites, 0..=3) {
            return None;
        }
        if tomorites == 3 && !bmp_bitfields_ervenyes(bajtok, dib_meret, bpp)? {
            return None;
        }
        (szelesseg, magassag, bpp, bi_clr_used)
    };

    if !matches!(bpp, 1 | 4 | 8 | 16 | 24 | 32) {
        return None;
    }
    if matches!(bpp, 1 | 4 | 8) {
        let szinek = if bi_clr_used != 0 {
            bi_clr_used
        } else {
            1u32 << bpp
        };
        if szinek == 0 || szinek > 65_536 {
            return None;
        }
    }
    let (szelesseg, magassag) = pixel_korlat_ervenyes(szelesseg, magassag)?;
    Some(Metaadat {
        szelesseg: Some(szelesseg),
        magassag: Some(magassag),
        ..Metaadat::default()
    })
}

fn bmp_bitfields_ervenyes(bajtok: &[u8], dib_meret: u32, bpp: u16) -> Option<bool> {
    let r = le_u32(bajtok, 54)?;
    let g = le_u32(bajtok, 58)?;
    let b = le_u32(bajtok, 62)?;
    let a = if dib_meret >= 56 {
        le_u32(bajtok, 66)?
    } else {
        0
    };
    Some(match bpp {
        32 => matches!(
            (r, g, b, a),
            (0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0)
                | (0xff00_0000, 0x00ff_0000, 0x0000_ff00, 0)
                | (0xff00_0000, 0x0000_ff00, 0x0000_00ff, 0)
                | (0xff00_0000, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff)
                | (0x0000_00ff, 0x0000_ff00, 0x00ff_0000, 0xff00_0000)
                | (0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000)
                | (0xff00_0000, 0x0000_ff00, 0x0000_00ff, 0x00ff_0000)
                | (0, 0, 0, 0)
        ),
        24 => (r, g, b) == (0x00ff_0000, 0x0000_ff00, 0x0000_00ff),
        16 => matches!(
            (r, g, b),
            (0xf800, 0x07e0, 0x001f) | (0x7c00, 0x03e0, 0x001f)
        ),
        _ => false,
    })
}

fn webp_olvas(bajtok: &[u8]) -> Option<Metaadat> {
    let adat = webp_elemzes(bajtok)?;
    let (keszitve, tajolas) = adat.exif.map_or((None, 1), tiff::metaadat_szigoru);
    Some(Metaadat {
        keszitve,
        tajolas,
        szelesseg: Some(adat.szelesseg),
        magassag: Some(adat.magassag),
    })
}

fn webp_elemzes(bajtok: &[u8]) -> Option<WebpAdat<'_>> {
    if bajtok.get(..4) != Some(b"RIFF") || bajtok.get(8..12) != Some(b"WEBP") {
        return None;
    }
    let riff_meret = usize::try_from(le_u32(bajtok, 4)?).ok()?;
    if riff_meret < 4 {
        return None;
    }
    let riff_veg = 8usize.checked_add(riff_meret)?;
    let tartalom = bajtok.get(..riff_veg)?;

    let mut hely = 12usize;
    let mut vp8x: Option<(u8, u32, u32)> = None;
    let mut kep_meret: Option<(u32, u32)> = None;
    let mut van_anim = false;
    let mut van_anmf = false;
    let mut elso_exif: Option<&[u8]> = None;
    let mut elso_xmp: Option<&[u8]> = None;
    let mut van_iccp = false;

    while hely < riff_veg {
        let (negyes, adat, kovetkezo) = riff_darab(tartalom, hely)?;
        if hely == 12 && !matches!(negyes, b"VP8 " | b"VP8X" | b"VP8L") {
            return None;
        }
        match negyes {
            b"VP8X" if hely == 12 => {
                if adat.len() < 10 {
                    return None;
                }
                let jelzok = *adat.first()?;
                if jelzok & !0x3e != 0 {
                    return None;
                }
                let szelesseg = le_u24_plus_1(adat, 4)?;
                let magassag = le_u24_plus_1(adat, 7)?;
                vp8x = Some((jelzok, szelesseg, magassag));
            }
            b"VP8X" => return None,
            b"VP8 " => {
                if vp8x.is_some_and(|(jelzok, _, _)| jelzok & 0x02 != 0) {
                    return None;
                }
                if vp8x.is_some() && kep_meret.is_some() {
                    return None;
                }
                if kep_meret.is_none() {
                    kep_meret = Some(vp8_meret(adat)?);
                }
            }
            b"VP8L" => {
                if vp8x.is_some_and(|(jelzok, _, _)| jelzok & 0x02 != 0) {
                    return None;
                }
                if vp8x.is_some() && kep_meret.is_some() {
                    return None;
                }
                if kep_meret.is_none() {
                    kep_meret = Some(vp8l_meret(adat)?);
                }
            }
            b"ANIM" => {
                let padozott_hossz = adat.len().checked_add(adat.len() % 2)?;
                if !vp8x.is_some_and(|(jelzok, _, _)| jelzok & 0x02 != 0) || padozott_hossz < 6 {
                    return None;
                }
                van_anim = true;
            }
            b"ANMF" => {
                let (jelzok, vaszon_w, vaszon_h) = vp8x?;
                if jelzok & 0x02 == 0 || !van_anim || !anmf_ervenyes(adat, vaszon_w, vaszon_h) {
                    return None;
                }
                van_anmf = true;
            }
            b"EXIF" if elso_exif.is_none() => {
                elso_exif = Some(adat);
            }
            b"XMP " if elso_xmp.is_none() => {
                elso_xmp = Some(adat);
            }
            b"ICCP" => {
                van_iccp = !adat.is_empty();
            }
            _ => {}
        }
        hely = kovetkezo;
    }

    let (szelesseg, magassag, exif) = if let Some((jelzok, vaszon_w, vaszon_h)) = vp8x {
        if jelzok & 0x02 != 0 {
            if !van_anim || !van_anmf {
                return None;
            }
        } else {
            let (fw, fh) = kep_meret?;
            if fw != vaszon_w || fh != vaszon_h {
                return None;
            }
        }
        let exif = if jelzok & 0x08 != 0 { elso_exif } else { None };
        (vaszon_w, vaszon_h, exif)
    } else {
        let (fw, fh) = kep_meret?;
        (fw, fh, None)
    };

    let (szelesseg, magassag) = pixel_korlat_ervenyes(szelesseg, magassag)?;
    let xmp = vp8x
        .filter(|(jelzok, _, _)| jelzok & 0x04 != 0)
        .and(elso_xmp);
    let icc = vp8x.is_some_and(|(jelzok, _, _)| jelzok & 0x20 != 0) && van_iccp;
    let tiszta_exif = match exif {
        Some(mut nyers) => {
            while let Some(maradek) = nyers.strip_prefix(b"Exif\0\0") {
                nyers = maradek;
            }
            if nyers.is_empty() {
                None
            } else {
                Tiff::uj(nyers)?;
                Some(nyers)
            }
        }
        None => None,
    };

    Some(WebpAdat {
        szelesseg,
        magassag,
        exif: tiszta_exif,
        xmp,
        icc,
    })
}

fn riff_darab(tartalom: &[u8], hely: usize) -> Option<(&[u8], &[u8], usize)> {
    let negyes = tartalom.get(hely..hely.checked_add(4)?)?;
    let meret = usize::try_from(le_u32(tartalom, hely.checked_add(4)?)?).ok()?;
    let adat_kezdet = hely.checked_add(8)?;
    let adat_veg = adat_kezdet.checked_add(meret)?;
    let adat = tartalom.get(adat_kezdet..adat_veg)?;
    let kovetkezo = adat_veg.checked_add(meret % 2)?;
    tartalom.get(..kovetkezo)?;
    Some((negyes, adat, kovetkezo))
}

fn anmf_ervenyes(adat: &[u8], vaszon_w: u32, vaszon_h: u32) -> bool {
    if adat.len() <= 16 {
        return false;
    }
    let Some(keret_x) = le_u24(adat, 0).and_then(|v| v.checked_mul(2)) else {
        return false;
    };
    let Some(keret_y) = le_u24(adat, 3).and_then(|v| v.checked_mul(2)) else {
        return false;
    };
    let mut hely = 16usize;
    let mut van_kepkocka = false;
    while hely < adat.len() {
        let Some((negyes, aladat, kovetkezo)) = riff_darab(adat, hely) else {
            return false;
        };
        let meret = match negyes {
            b"VP8 " => vp8_meret(aladat),
            b"VP8L" => vp8l_meret(aladat),
            b"ALPH" => {
                hely = kovetkezo;
                continue;
            }
            _ => return false,
        };
        let Some((fw, fh)) = meret else {
            return false;
        };
        if van_kepkocka {
            return false;
        }
        let Some(jobb) = keret_x.checked_add(fw) else {
            return false;
        };
        let Some(alul) = keret_y.checked_add(fh) else {
            return false;
        };
        if jobb > vaszon_w || alul > vaszon_h {
            return false;
        }
        van_kepkocka = true;
        hely = kovetkezo;
    }
    van_kepkocka
}

fn vp8_meret(adat: &[u8]) -> Option<(u32, u32)> {
    let fej = adat.get(..10)?;
    if fej[0] & 1 != 0 || (fej[0] >> 1) & 0x07 > 3 || (fej[0] >> 4) & 0x01 == 0 {
        return None;
    }
    if fej[3..6] != [0x9d, 0x01, 0x2a] {
        return None;
    }
    // A libwebp fejléc-ellenőrzése az első partíció hosszát meghaladó adatot is megköveteli.
    let elso_particio =
        (u32::from(fej[0]) | (u32::from(fej[1]) << 8) | (u32::from(fej[2]) << 16)) >> 5;
    if adat.len() <= usize::try_from(elso_particio).ok()? {
        return None;
    }
    let szelesseg = u32::from(le_u16(fej, 6)? & 0x3fff);
    let magassag = u32::from(le_u16(fej, 8)? & 0x3fff);
    (szelesseg > 0 && magassag > 0).then_some((szelesseg, magassag))
}

fn vp8l_meret(adat: &[u8]) -> Option<(u32, u32)> {
    if adat.first() != Some(&0x2f) {
        return None;
    }
    let bitek = le_u32(adat, 1)?;
    if bitek >> 29 != 0 {
        return None;
    }
    let szelesseg = (bitek & 0x3fff) + 1;
    let magassag = ((bitek >> 14) & 0x3fff) + 1;
    Some((szelesseg, magassag))
}

pub(super) fn pixel_korlat_ervenyes(szelesseg: u32, magassag: u32) -> Option<(u32, u32)> {
    if szelesseg == 0 || magassag == 0 {
        return None;
    }
    let pixelek = u64::from(szelesseg).checked_mul(u64::from(magassag))?;
    (pixelek <= PILLOW_MAX_KEPMERET_PIXELS).then_some((szelesseg, magassag))
}

fn le_u16(bajtok: &[u8], hely: usize) -> Option<u16> {
    let veg = hely.checked_add(2)?;
    let par: [u8; 2] = bajtok.get(hely..veg)?.try_into().ok()?;
    Some(u16::from_le_bytes(par))
}

fn le_u32(bajtok: &[u8], hely: usize) -> Option<u32> {
    let veg = hely.checked_add(4)?;
    let negy: [u8; 4] = bajtok.get(hely..veg)?.try_into().ok()?;
    Some(u32::from_le_bytes(negy))
}

fn le_u24(bajtok: &[u8], hely: usize) -> Option<u32> {
    let veg = hely.checked_add(3)?;
    let harom = bajtok.get(hely..veg)?;
    Some(u32::from(harom[0]) | (u32::from(harom[1]) << 8) | (u32::from(harom[2]) << 16))
}

fn le_u24_plus_1(bajtok: &[u8], hely: usize) -> Option<u32> {
    le_u24(bajtok, hely)?.checked_add(1)
}
