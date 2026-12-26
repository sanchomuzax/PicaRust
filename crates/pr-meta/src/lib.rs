//! Képfájlok metaadatainak olvasása bájttömbből.
//!
//! A csomag nem végez lemezműveletet, és nem függ a felülettől vagy az indextől.
#![forbid(unsafe_code)]

mod formatumok;
pub mod gps;
pub mod iptc;
pub mod kamera;
mod kamera_folyam;
pub mod objektiv;
pub mod tulajdonsag;
#[cfg(test)]
mod tulajdonsag_tesztek;
pub mod video;
pub mod xmp;

const PILLOW_MAX_KEPMERET_PIXELS: u64 = 89_478_485;

/// A képfájlból olvasott, böngészéshez szükséges metaadatok.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metaadat {
    /// A készítés dátuma ISO-alakban.
    pub keszitve: Option<String>,
    /// Az EXIF tájolás 1 és 8 között, egyébként 1.
    pub tajolas: u8,
    /// A fájlban tárolt szélesség.
    pub szelesseg: Option<u32>,
    /// A fájlban tárolt magasság.
    pub magassag: Option<u32>,
}

impl Default for Metaadat {
    fn default() -> Self {
        Self {
            keszitve: None,
            tajolas: 1,
            szelesseg: None,
            magassag: None,
        }
    }
}

/// Képfájl bájtokból (JPEG, PNG, GIF, BMP, TIFF, WEBP) kiolvassa a dátumot,
/// tájolást és méretet.
///
/// Nem támogatott, csonka vagy olvashatatlan bemenetnél az üres metaadatot adja.
/// WEBP-nél (a fájl végi `EXIF`-darab miatt) és TIFF-nél (a tetszőleges helyre
/// mutató IFD-eltolások miatt) a hívónak a teljes fájlt át kell adnia.
/// VP8 veszteséges WEBP-nél a fejlécből ellenőrizhető az első partíció hossza,
/// de a képadatok belső bitfolyam-csonkítása teljes dekódolás nélkül nem dönthető el.
pub fn olvas(bajtok: &[u8]) -> Metaadat {
    if !bajtok.starts_with(b"\xff\xd8") && !bajtok.starts_with(b"\x89PNG\r\n\x1a\n") {
        return formatumok::olvas(bajtok);
    }
    let Some((szelesseg, magassag)) = kepmeret(bajtok) else {
        return Metaadat::default();
    };

    let exif = if bajtok.starts_with(b"\xff\xd8") {
        jpeg_exif(bajtok)
    } else {
        match png_exif(bajtok) {
            Ok(exif) => exif,
            Err(()) => return Metaadat::default(),
        }
    };
    let (keszitve, tajolas) = exif.map_or((None, 1), |exif| tiff_metaadat(&exif));

    Metaadat {
        keszitve,
        tajolas,
        szelesseg: Some(szelesseg),
        magassag: Some(magassag),
    }
}

/// Az EXIF tájolás szerinti megjelenített méretet adja vissza.
pub fn megjelenitett_meret(szelesseg: u32, magassag: u32, tajolas: u8) -> (u32, u32) {
    if (5..=8).contains(&tajolas) {
        (magassag, szelesseg)
    } else {
        (szelesseg, magassag)
    }
}

fn kepmeret(bajtok: &[u8]) -> Option<(u32, u32)> {
    let meret = if bajtok.starts_with(b"\xff\xd8") {
        jpeg_meret(bajtok)
    } else if bajtok.starts_with(b"\x89PNG\r\n\x1a\n") {
        png_meret(bajtok)
    } else {
        return None;
    };
    let (szelesseg, magassag) = meret?;
    let pixelek = u64::from(szelesseg).checked_mul(u64::from(magassag))?;
    (pixelek <= PILLOW_MAX_KEPMERET_PIXELS).then_some((szelesseg, magassag))
}

fn jpeg_meret(bajtok: &[u8]) -> Option<(u32, u32)> {
    if !bajtok.starts_with(b"\xff\xd8\xff") {
        return None;
    }
    let mut hely = 2usize;
    let mut meret = None;
    while hely < bajtok.len() {
        let jelolo = jpeg_kovetkezo_jelolo(bajtok, &mut hely)?;
        if (0x01..=0xbf).contains(&jelolo) {
            return None;
        }
        if jelolo == 0xda {
            let hossz = usize::from(be_u16(bajtok, hely)?);
            let veg = hely.checked_add(hossz)?;
            bajtok.get(hely..veg)?;
            return meret;
        }
        if jelolo == 0xde {
            return None;
        }
        if jpeg_hossz_nelkuli_jelolo(jelolo) {
            continue;
        }
        let hossz = usize::from(be_u16(bajtok, hely)?);
        if hossz < 2 {
            hely = hely.checked_add(2)?;
            continue;
        }
        let adatkezdet = hely.checked_add(2)?;
        let veg = hely.checked_add(hossz)?;
        let adat = bajtok.get(adatkezdet..veg)?;
        if jelolo == 0xdb && !jpeg_dqt_ervenyes(adat) {
            return None;
        }
        if jpeg_sof_jelolo(jelolo) {
            if adat.first() != Some(&8) {
                return None;
            }
            let komponensek = usize::from(*adat.get(5)?);
            if !matches!(komponensek, 1 | 3 | 4) {
                return None;
            }
            let vart_hossz = 8usize.checked_add(komponensek.checked_mul(3)?)?;
            if hossz < vart_hossz {
                return None;
            }
            let magassag = u32::from(be_u16(adat, 1)?);
            let szelesseg = u32::from(be_u16(adat, 3)?);
            if szelesseg == 0 || magassag == 0 {
                return None;
            }
            meret = Some((szelesseg, magassag));
        }
        hely = veg;
    }
    None
}

fn jpeg_dqt_ervenyes(adat: &[u8]) -> bool {
    let mut hely = 0usize;
    while hely < adat.len() {
        let Some(leiro) = adat.get(hely) else {
            return false;
        };
        hely += 1;
        let pontossag = leiro >> 4;
        if pontossag > 1 || leiro & 0x0f > 3 {
            return false;
        }
        let ertek_hossz = 64 * (usize::from(pontossag) + 1);
        let Some(veg) = hely.checked_add(ertek_hossz) else {
            return false;
        };
        if adat.get(hely..veg).is_none() {
            return false;
        }
        hely = veg;
    }
    true
}

pub(crate) fn jpeg_kovetkezo_jelolo(bajtok: &[u8], hely: &mut usize) -> Option<u8> {
    while *hely < bajtok.len() {
        if bajtok.get(*hely) != Some(&0xff) {
            *hely = hely.checked_add(1)?;
            continue;
        }
        while bajtok.get(*hely) == Some(&0xff) {
            *hely = hely.checked_add(1)?;
        }
        let jelolo = *bajtok.get(*hely)?;
        *hely = hely.checked_add(1)?;
        if jelolo != 0 {
            return Some(jelolo);
        }
    }
    None
}

pub(crate) fn jpeg_sof_jelolo(jelolo: u8) -> bool {
    (0xc0..=0xcf).contains(&jelolo) && !matches!(jelolo, 0xc4 | 0xc8 | 0xcc)
}

pub(crate) fn jpeg_hossz_nelkuli_jelolo(jelolo: u8) -> bool {
    jelolo == 0xc8 || (0xd0..=0xd9).contains(&jelolo) || (0xf0..=0xfd).contains(&jelolo)
}

fn png_meret(bajtok: &[u8]) -> Option<(u32, u32)> {
    let ihdr = png_darab(bajtok, 8)?;
    if ihdr.tipus != b"IHDR" || ihdr.adat.len() < 13 || !ihdr.crc_ervenyes() {
        return None;
    }
    let szelesseg = be_u32(ihdr.adat, 0)?;
    let magassag = be_u32(ihdr.adat, 4)?;
    if szelesseg == 0 || magassag == 0 {
        return None;
    }
    let mut hely = ihdr.veg;
    while hely < bajtok.len() {
        let darab = png_darab(bajtok, hely)?;
        if darab.tipus == b"IDAT" {
            if !png_idat_megfelelo(bajtok, darab) {
                return None;
            }
            return Some((szelesseg, magassag));
        }
        if !darab.crc_ervenyes() || darab.tipus == b"IEND" {
            return None;
        }
        hely = darab.veg;
    }
    None
}

fn png_idat_megfelelo(bajtok: &[u8], elso: PngDarab<'_>) -> bool {
    let mut darab = elso;
    let mut hossz = 0usize;
    let mut kezdet = [0u8; 3];
    let mut kezdet_hossz = 0usize;
    loop {
        let Some(uj_hossz) = hossz.checked_add(darab.adat.len()) else {
            return false;
        };
        hossz = uj_hossz;
        let masolando = (3 - kezdet_hossz).min(darab.adat.len());
        kezdet[kezdet_hossz..kezdet_hossz + masolando].copy_from_slice(&darab.adat[..masolando]);
        kezdet_hossz += masolando;

        let Some(kovetkezo) = png_darab(bajtok, darab.veg) else {
            break;
        };
        if kovetkezo.tipus != b"IDAT" {
            break;
        }
        darab = kovetkezo;
    }
    hossz >= 8
        && kezdet_hossz == 3
        && zlib_fejlec_ervenyes(&kezdet[..2])
        && (kezdet[2] >> 1) & 0x03 != 0x03
}

pub(crate) struct PngDarab<'a> {
    pub(crate) tipus: &'a [u8],
    pub(crate) adat: &'a [u8],
    crc_adat: &'a [u8],
    crc: u32,
    pub(crate) veg: usize,
}

impl PngDarab<'_> {
    pub(crate) fn crc_ervenyes(&self) -> bool {
        png_crc32(self.crc_adat) == self.crc
    }
}

pub(crate) fn png_darab(bajtok: &[u8], hely: usize) -> Option<PngDarab<'_>> {
    let hossz = usize::try_from(be_u32(bajtok, hely)?).ok()?;
    let tipus_kezdet = hely.checked_add(4)?;
    let adatkezdet = hely.checked_add(8)?;
    let crc_kezdet = adatkezdet.checked_add(hossz)?;
    let veg = crc_kezdet.checked_add(4)?;
    Some(PngDarab {
        tipus: bajtok.get(tipus_kezdet..adatkezdet)?,
        adat: bajtok.get(adatkezdet..crc_kezdet)?,
        crc_adat: bajtok.get(tipus_kezdet..crc_kezdet)?,
        crc: be_u32(bajtok, crc_kezdet)?,
        veg,
    })
}

fn zlib_fejlec_ervenyes(bajtok: &[u8]) -> bool {
    let Some((cmf, flg)) = bajtok.first().zip(bajtok.get(1)) else {
        return false;
    };
    let fejlec = (u16::from(*cmf) << 8) | u16::from(*flg);
    cmf & 0x0f == 8 && cmf >> 4 <= 7 && fejlec.is_multiple_of(31)
}

pub(crate) fn jpeg_exif(bajtok: &[u8]) -> Option<Vec<u8>> {
    if !bajtok.starts_with(b"\xff\xd8\xff") {
        return None;
    }
    let mut hely = 2usize;
    let mut tiff = Vec::new();
    let mut talalt = false;
    let mut sos = false;
    while hely < bajtok.len() {
        let jelolo = jpeg_kovetkezo_jelolo(bajtok, &mut hely)?;
        if (0x01..=0xbf).contains(&jelolo) {
            return None;
        }
        if jelolo == 0xda {
            let hossz = usize::from(be_u16(bajtok, hely)?);
            let veg = hely.checked_add(hossz.max(2))?;
            bajtok.get(hely..veg)?;
            sos = true;
            break;
        }
        if jpeg_hossz_nelkuli_jelolo(jelolo) {
            continue;
        }
        let hossz = usize::from(be_u16(bajtok, hely)?);
        if hossz < 2 {
            hely = hely.checked_add(2)?;
            continue;
        }
        let adatkezdet = hely.checked_add(2)?;
        let veg = hely.checked_add(hossz)?;
        let szegmens = bajtok.get(adatkezdet..veg)?;
        if jelolo == 0xe1 && szegmens.starts_with(b"Exif\0\0") {
            tiff.extend_from_slice(szegmens.get(6..)?);
            talalt = true;
        }
        hely = veg;
    }
    (sos && talalt).then_some(tiff)
}

pub(crate) fn png_exif(bajtok: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    let mut hely = 8usize;
    let mut tiff = None;
    let mut hibas_exif = false;
    let mut idat_utan = false;
    while hely < bajtok.len() {
        let darab = png_darab(bajtok, hely).ok_or(())?;
        if darab.tipus == b"IDAT" {
            idat_utan = true;
        }
        if !idat_utan && !darab.crc_ervenyes() {
            return Err(());
        }
        if darab.tipus == b"eXIf" {
            let adat = darab.adat.strip_prefix(b"Exif\0\0").unwrap_or(darab.adat);
            let csonka_fejlec =
                adat.len() < 8 && (adat.starts_with(b"II*\0") || adat.starts_with(b"MM\0*"));
            if !csonka_fejlec && Tiff::uj(adat).is_none() {
                tiff = None;
                hibas_exif = true;
            } else {
                tiff = Some(adat.to_vec());
                hibas_exif = false;
            }
        }
        if darab.tipus == b"IEND" {
            return if hibas_exif { Err(()) } else { Ok(tiff) };
        }
        hely = darab.veg;
    }
    if hibas_exif {
        Err(())
    } else {
        Ok(tiff)
    }
}

fn png_crc32(bajtok: &[u8]) -> u32 {
    let mut crc = !0u32;
    for bajt in bajtok {
        crc ^= u32::from(*bajt);
        for _ in 0..8 {
            let maszk = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xedb8_8320 & maszk);
        }
    }
    !crc
}

pub(crate) fn be_u16(bajtok: &[u8], hely: usize) -> Option<u16> {
    let veg = hely.checked_add(2)?;
    let par: [u8; 2] = bajtok.get(hely..veg)?.try_into().ok()?;
    Some(u16::from_be_bytes(par))
}

pub(crate) fn be_u32(bajtok: &[u8], hely: usize) -> Option<u32> {
    let veg = hely.checked_add(4)?;
    let negy: [u8; 4] = bajtok.get(hely..veg)?.try_into().ok()?;
    Some(u32::from_be_bytes(negy))
}

#[derive(Clone, Copy)]
pub(crate) enum Bajsorrend {
    Kis,
    Nagy,
}

pub(crate) struct Tiff<'a> {
    pub(crate) bajtok: &'a [u8],
    pub(crate) sorrend: Bajsorrend,
    pub(crate) elso_ifd: usize,
    bigtiff: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Bejegyzes {
    pub(crate) tipus: u16,
    pub(crate) darab: u32,
    pub(crate) ertek: [u8; 4],
}

impl<'a> Tiff<'a> {
    pub(crate) fn uj(bajtok: &'a [u8]) -> Option<Self> {
        let sorrend = match bajtok.get(..4)? {
            b"II*\0" | b"II\0*" => Bajsorrend::Kis,
            // A Pillow `MM\0+` fejlécet klasszikus IFD-törzs esetén is megnyitja.
            b"MM\0*" | b"MM*\0" | b"MM\0+" => Bajsorrend::Nagy,
            _ => return None,
        };
        let tiff = Self {
            bajtok,
            sorrend,
            elso_ifd: 0,
            bigtiff: false,
        };
        Some(Self {
            elso_ifd: usize::try_from(tiff.u32(4)?).ok()?,
            ..tiff
        })
    }

    pub(crate) fn uj_kep(bajtok: &'a [u8]) -> Option<Self> {
        if bajtok.get(..4) == Some(b"II+\0") {
            let tiff = Self {
                bajtok,
                sorrend: Bajsorrend::Kis,
                elso_ifd: 0,
                bigtiff: true,
            };
            let elso_ifd = usize::try_from(tiff.u64(8)?).ok()?;
            return (elso_ifd != 0).then_some(Self { elso_ifd, ..tiff });
        }
        let tiff = Self::uj(bajtok)?;
        (tiff.elso_ifd != 0).then_some(tiff)
    }

    pub(crate) fn u16(&self, hely: usize) -> Option<u16> {
        let veg = hely.checked_add(2)?;
        let par: [u8; 2] = self.bajtok.get(hely..veg)?.try_into().ok()?;
        Some(match self.sorrend {
            Bajsorrend::Kis => u16::from_le_bytes(par),
            Bajsorrend::Nagy => u16::from_be_bytes(par),
        })
    }

    pub(crate) fn u32(&self, hely: usize) -> Option<u32> {
        let veg = hely.checked_add(4)?;
        let negy: [u8; 4] = self.bajtok.get(hely..veg)?.try_into().ok()?;
        Some(match self.sorrend {
            Bajsorrend::Kis => u32::from_le_bytes(negy),
            Bajsorrend::Nagy => u32::from_be_bytes(negy),
        })
    }

    fn u64(&self, hely: usize) -> Option<u64> {
        let veg = hely.checked_add(8)?;
        let nyolc: [u8; 8] = self.bajtok.get(hely..veg)?.try_into().ok()?;
        Some(match self.sorrend {
            Bajsorrend::Kis => u64::from_le_bytes(nyolc),
            Bajsorrend::Nagy => u64::from_be_bytes(nyolc),
        })
    }

    pub(crate) fn bejegyzes(&self, ifd: usize, keresett: u16) -> Option<Bejegyzes> {
        let darab = usize::from(self.u16(ifd)?);
        let kezdet = ifd.checked_add(2)?;
        let mut talalat = None;
        for index in 0..darab {
            let Some(tol) = index
                .checked_mul(12)
                .and_then(|eltolas| kezdet.checked_add(eltolas))
            else {
                break;
            };
            let Some(cimke) = self.u16(tol) else {
                break;
            };
            if cimke == keresett {
                let Some(tipus) = tol.checked_add(2).and_then(|pozicio| self.u16(pozicio)) else {
                    break;
                };
                let Some(ertek_darab) = tol.checked_add(4).and_then(|pozicio| self.u32(pozicio))
                else {
                    break;
                };
                let Some(ertek_kezdet) = tol.checked_add(8) else {
                    break;
                };
                let Some(ertek_vege) = ertek_kezdet.checked_add(4) else {
                    break;
                };
                let Some(ertek) = self
                    .bajtok
                    .get(ertek_kezdet..ertek_vege)
                    .and_then(|ertek| ertek.try_into().ok())
                else {
                    break;
                };
                talalat = Some(Bejegyzes {
                    tipus,
                    darab: ertek_darab,
                    ertek,
                });
            }
        }
        talalat
    }

    pub(crate) fn ifd_mutato(&self) -> Option<usize> {
        self.sub_ifd(self.elso_ifd, 0x8769)
    }

    pub(crate) fn sub_ifd(&self, ifd: usize, tag: u16) -> Option<usize> {
        let bejegyzes = self.bejegyzes(ifd, tag)?;
        if !matches!(bejegyzes.tipus, 3 | 4 | 6 | 8 | 9 | 13 | 16) || bejegyzes.darab == 0 {
            return None;
        }
        usize::try_from(self.egesz(&bejegyzes)?).ok()
    }

    pub(crate) fn next_ifd(&self, ifd: usize) -> Option<usize> {
        let darab = usize::from(self.u16(ifd)?);
        let mutato_hely = ifd.checked_add(2)?.checked_add(darab.checked_mul(12)?)?;
        let kovetkezo = usize::try_from(self.u32(mutato_hely)?).ok()?;
        (kovetkezo != 0).then_some(kovetkezo)
    }

    pub(crate) fn ascii(&self, bejegyzes: &Bejegyzes) -> Option<Vec<u8>> {
        if bejegyzes.tipus != 2 {
            return None;
        }
        let darab = usize::try_from(bejegyzes.darab).ok()?;
        if darab == 0 {
            return Some(Vec::new());
        }
        let ertek = if darab <= 4 {
            bejegyzes.ertek.get(..darab)?
        } else {
            let tol = usize::try_from(self.ertek_egesz(bejegyzes)?).ok()?;
            let veg = tol.checked_add(darab)?;
            self.bajtok.get(tol..veg)?
        };
        let ertek = if ertek.last() == Some(&0) {
            &ertek[..ertek.len() - 1]
        } else {
            ertek
        };
        Some(ertek.to_vec())
    }

    pub(crate) fn egesz(&self, bejegyzes: &Bejegyzes) -> Option<i64> {
        // a 16-os típus (LONG8) a JPEG/PNG EXIF-ben is egész, a PicasaPy (Pillow) szerint (#401)
        if bejegyzes.darab == 0 || !matches!(bejegyzes.tipus, 3 | 4 | 6 | 8 | 9 | 13 | 16) {
            return None;
        }
        let meret = match bejegyzes.tipus {
            3 | 8 => 2usize,
            4 | 9 | 13 => 4usize,
            6 => 1usize,
            16 => 8usize,
            _ => return None,
        };
        let teljes_meret = meret.checked_mul(usize::try_from(bejegyzes.darab).ok()?)?;
        let adat = if teljes_meret <= 4 {
            bejegyzes.ertek.get(..meret)?
        } else {
            let tol = usize::try_from(self.ertek_egesz(bejegyzes)?).ok()?;
            let veg = tol.checked_add(teljes_meret)?;
            self.bajtok.get(tol..veg)?.get(..meret)?
        };
        match bejegyzes.tipus {
            3 => {
                let ertek: [u8; 2] = adat.try_into().ok()?;
                Some(i64::from(match self.sorrend {
                    Bajsorrend::Kis => u16::from_le_bytes(ertek),
                    Bajsorrend::Nagy => u16::from_be_bytes(ertek),
                }))
            }
            4 | 13 => {
                let ertek: [u8; 4] = adat.try_into().ok()?;
                Some(i64::from(match self.sorrend {
                    Bajsorrend::Kis => u32::from_le_bytes(ertek),
                    Bajsorrend::Nagy => u32::from_be_bytes(ertek),
                }))
            }
            6 => Some(i64::from(adat[0] as i8)),
            16 => {
                let ertek: [u8; 8] = adat.try_into().ok()?;
                i64::try_from(match self.sorrend {
                    Bajsorrend::Kis => u64::from_le_bytes(ertek),
                    Bajsorrend::Nagy => u64::from_be_bytes(ertek),
                })
                .ok()
            }
            8 => {
                let ertek: [u8; 2] = adat.try_into().ok()?;
                Some(i64::from(match self.sorrend {
                    Bajsorrend::Kis => i16::from_le_bytes(ertek),
                    Bajsorrend::Nagy => i16::from_be_bytes(ertek),
                }))
            }
            9 => {
                let ertek: [u8; 4] = adat.try_into().ok()?;
                Some(i64::from(match self.sorrend {
                    Bajsorrend::Kis => i32::from_le_bytes(ertek),
                    Bajsorrend::Nagy => i32::from_be_bytes(ertek),
                }))
            }
            _ => None,
        }
    }

    fn ertek_egesz(&self, bejegyzes: &Bejegyzes) -> Option<u32> {
        Some(match self.sorrend {
            Bajsorrend::Kis => u32::from_le_bytes(bejegyzes.ertek),
            Bajsorrend::Nagy => u32::from_be_bytes(bejegyzes.ertek),
        })
    }

    pub(crate) fn nyers_adat<'b>(&'b self, bejegyzes: &'b Bejegyzes) -> Option<&'b [u8]> {
        let meret = tiff_tipus_meret(bejegyzes.tipus)?;
        let darab = usize::try_from(bejegyzes.darab).ok()?;
        if darab == 0 {
            return None;
        }
        let teljes_meret = meret.checked_mul(darab)?;
        if teljes_meret <= 4 {
            bejegyzes.ertek.get(..teljes_meret)
        } else {
            let tol = usize::try_from(self.ertek_egesz(bejegyzes)?).ok()?;
            let veg = tol.checked_add(teljes_meret)?;
            self.bajtok.get(tol..veg)
        }
    }

    pub(crate) fn datum_bejegyzes(
        &self,
        bejegyzes: &Bejegyzes,
    ) -> Option<formatumok::DatumBejegyzes> {
        let adat = self.nyers_adat(bejegyzes)?;
        let darab = usize::try_from(bejegyzes.darab).ok()?;
        formatumok::datum_bejegyzes_ertek(self.sorrend, bejegyzes.tipus, darab, adat)
    }
}

fn tiff_tipus_meret(tipus: u16) -> Option<usize> {
    match tipus {
        1 | 2 | 6 | 7 => Some(1),
        3 | 8 => Some(2),
        4 | 9 | 11 | 13 => Some(4),
        5 | 10 | 12 => Some(8),
        _ => None,
    }
}

fn tiff_metaadat(bajtok: &[u8]) -> (Option<String>, u8) {
    let Some(tiff) = Tiff::uj(bajtok) else {
        return (None, 1);
    };
    let datum = match tiff
        .ifd_mutato()
        .and_then(|exif_ifd| tiff.bejegyzes(exif_ifd, 0x9003))
        .and_then(|bejegyzes| tiff.datum_bejegyzes(&bejegyzes))
    {
        Some(formatumok::DatumBejegyzes::Szoveg(ertek)) => datum_iso(&ertek),
        Some(formatumok::DatumBejegyzes::Megallit) => None,
        None => tiff
            .bejegyzes(tiff.elso_ifd, 0x0132)
            .and_then(|bejegyzes| tiff.ascii(&bejegyzes))
            .filter(|ertek| !ertek.is_empty())
            .and_then(|ertek| datum_iso(&ertek)),
    };

    let tajolas = tiff
        .bejegyzes(tiff.elso_ifd, 0x0112)
        .and_then(|bejegyzes| tiff.egesz(&bejegyzes))
        .and_then(tajolas_ervenyes)
        .unwrap_or(1);
    (datum, tajolas)
}

fn tajolas_ervenyes(ertek: i64) -> Option<u8> {
    let tajolas = u8::try_from(ertek).ok()?;
    (1..=8).contains(&tajolas).then_some(tajolas)
}

pub(crate) fn datum_iso(bajtok: &[u8]) -> Option<String> {
    let szoveg: String = bajtok
        .iter()
        .map(|bajt| char::from(*bajt))
        .map(|jel| if datum_whitespace(jel) { ' ' } else { jel })
        .collect();
    let szoveg = szoveg.trim_matches(char::is_whitespace);
    let bytes = szoveg.as_bytes();
    let mut hely = 0;
    let ev = datum_mezo(bytes, &mut hely, 4, 4, false)?;
    datum_karakter(bytes, &mut hely, b':')?;
    let honap = datum_mezo(bytes, &mut hely, 1, 2, false)?;
    datum_karakter(bytes, &mut hely, b':')?;
    let nap = datum_mezo(bytes, &mut hely, 1, 2, true)?;
    let elvalaszto_kezdet = hely;
    while bytes
        .get(hely)
        .is_some_and(|bajt| bajt.is_ascii_whitespace())
    {
        hely += 1;
    }
    if hely == elvalaszto_kezdet {
        return None;
    }
    let ora = datum_mezo(bytes, &mut hely, 1, 2, false)?;
    datum_karakter(bytes, &mut hely, b':')?;
    let perc = datum_mezo(bytes, &mut hely, 1, 2, false)?;
    datum_karakter(bytes, &mut hely, b':')?;
    let masodperc = datum_mezo(bytes, &mut hely, 1, 2, false)?;
    if hely != bytes.len() {
        return None;
    }
    if ev == 0 || !(1..=12).contains(&honap) || ora > 23 || perc > 59 || masodperc > 59 {
        return None;
    }
    let napok = match honap {
        2 if szokoev(ev) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if nap == 0 || nap > napok {
        return None;
    }
    Some(format!(
        "{ev:04}-{honap:02}-{nap:02}T{ora:02}:{perc:02}:{masodperc:02}"
    ))
}

fn datum_karakter(bajtok: &[u8], hely: &mut usize, vart: u8) -> Option<()> {
    if bajtok.get(*hely) != Some(&vart) {
        return None;
    }
    *hely += 1;
    Some(())
}

fn datum_whitespace(jel: char) -> bool {
    jel.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&jel)
}

fn datum_mezo(
    bajtok: &[u8],
    hely: &mut usize,
    minimum: usize,
    maximum: usize,
    vezetoszokoz: bool,
) -> Option<u32> {
    if vezetoszokoz && bajtok.get(*hely) == Some(&b' ') {
        *hely += 1;
        let bajt = *bajtok.get(*hely)?;
        if !(b'1'..=b'9').contains(&bajt) {
            return None;
        }
        *hely += 1;
        return Some(u32::from(bajt - b'0'));
    }
    let kezdet = *hely;
    let mut ertek = 0u32;
    while bajtok.get(*hely).is_some_and(|bajt| bajt.is_ascii_digit()) && *hely - kezdet < maximum {
        ertek = ertek * 10 + u32::from(bajtok[*hely] - b'0');
        *hely += 1;
    }
    ((*hely - kezdet) >= minimum).then_some(ertek)
}

fn szokoev(ev: u32) -> bool {
    ev.is_multiple_of(4) && (!ev.is_multiple_of(100) || ev.is_multiple_of(400))
}

#[cfg(test)]
mod tests;
