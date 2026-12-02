//! GPS-koordináták olvasása EXIF-bájtokból és Picasa-geotag szövegből.
//!
//! A modul nem nyit fájlt. JPEG, PNG, EXIF-előtagos adat vagy önálló TIFF
//! bájtjai adhatók meg a GPS-adat olvasásához.

/// Földrajzi hely tizedes fokban.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoPoint {
    /// Északi szélesség pozitív, déli negatív.
    pub latitude: f64,
    /// Keleti hosszúság pozitív, nyugati negatív.
    pub longitude: f64,
}

impl GeoPoint {
    /// Érvényes koordinátapárt hoz létre.
    pub fn new(latitude: f64, longitude: f64) -> Option<Self> {
        if !latitude.is_finite()
            || !longitude.is_finite()
            || !(-90.0..=90.0).contains(&latitude)
            || !(-180.0..=180.0).contains(&longitude)
        {
            return None;
        }
        Some(Self {
            latitude,
            longitude,
        })
    }
}

/// EXIF GPS-koordinátát olvas JPEG, PNG, EXIF-előtagos, TIFF vagy WEBP bájtokból.
///
/// Sérült, hiányos vagy GPS-adat nélküli bemenet esetén `None` az eredmény.
/// WEBP-nél (a fájl végi `EXIF`-darab miatt) és TIFF-nél a hívónak a teljes
/// fájl bájtjait át kell adnia.
pub fn gps_from_exif(bajtok: &[u8]) -> Option<GeoPoint> {
    let tiff = if bajtok.starts_with(b"\x89PNG\r\n\x1a\n") {
        super::png_exif(bajtok).ok().flatten()?
    } else {
        exif_tiff(bajtok)?.to_vec()
    };
    gps_from_tiff(&tiff)
}

fn gps_from_tiff(tiff_bajtok: &[u8]) -> Option<GeoPoint> {
    let tiff = Tiff::new(tiff_bajtok)?;
    let gps_ifd = tiff.ifd_mutato(tiff.elso_ifd, 0x8825)?;
    let latitude = tiff
        .bejegyzes(gps_ifd, 2)
        .and_then(|bejegyzes| tiff.degrees(&bejegyzes))?;
    let longitude = tiff
        .bejegyzes(gps_ifd, 4)
        .and_then(|bejegyzes| tiff.degrees(&bejegyzes))?;
    let latitude_ref = tiff
        .bejegyzes(gps_ifd, 1)
        .and_then(|bejegyzes| tiff.ascii(&bejegyzes));
    let longitude_ref = tiff
        .bejegyzes(gps_ifd, 3)
        .and_then(|bejegyzes| tiff.ascii(&bejegyzes));
    GeoPoint::new(
        signed(latitude, latitude_ref.as_deref()),
        signed(longitude, longitude_ref.as_deref()),
    )
}

/// Picasa geotag-értéket állít elő hat tizedesjeggyel.
pub fn format_geotag(latitude: f64, longitude: f64) -> Option<String> {
    let point = GeoPoint::new(latitude, longitude)?;
    Some(format!("{:.6},{:.6}", point.latitude, point.longitude))
}

/// Picasa geotag szöveget olvas; a harmadik és további mezőket figyelmen
/// kívül hagyja, az érvénytelen vagy tartományon kívüli érték `None`.
pub fn parse_geotag(text: Option<&str>) -> Option<GeoPoint> {
    let mut mezok = text?.split(',');
    let latitude = mezok.next()?.trim().parse::<f64>().ok()?;
    let longitude = mezok.next()?.trim().parse::<f64>().ok()?;
    GeoPoint::new(latitude, longitude)
}

fn signed(degrees: f64, reference: Option<&str>) -> f64 {
    let marker = reference
        .unwrap_or_default()
        .trim()
        .chars()
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if marker == 'S' || marker == 'W' {
        -degrees
    } else {
        degrees
    }
}

fn exif_tiff(bajtok: &[u8]) -> Option<&[u8]> {
    if bajtok.starts_with(b"II") || bajtok.starts_with(b"MM") {
        return Some(bajtok);
    }
    if let Some(tiff) = bajtok.strip_prefix(b"Exif\0\0") {
        return Some(tiff);
    }
    if let Some(tiff) = crate::formatumok::webp_exif_szelet(bajtok) {
        return Some(tiff);
    }
    jpeg_exif_tiff(bajtok)
}

fn jpeg_exif_tiff(bajtok: &[u8]) -> Option<&[u8]> {
    if !bajtok.starts_with(b"\xff\xd8") {
        return None;
    }
    let mut hely = 2usize;
    while hely < bajtok.len() {
        while bajtok.get(hely) == Some(&0xff) {
            hely = hely.checked_add(1)?;
        }
        let jelolo = *bajtok.get(hely)?;
        hely = hely.checked_add(1)?;
        if jelolo == 0xda || jelolo == 0xd9 {
            return None;
        }
        if jelolo == 0x01 || jelolo == 0xd8 || (0xd0..=0xd7).contains(&jelolo) {
            continue;
        }
        let hossz = usize::from(be_u16(bajtok, hely)?);
        if hossz < 2 {
            return None;
        }
        let adatkezdet = hely.checked_add(2)?;
        let veg = hely.checked_add(hossz)?;
        let szegmens = bajtok.get(adatkezdet..veg)?;
        if jelolo == 0xe1 {
            if let Some(tiff) = szegmens.strip_prefix(b"Exif\0\0") {
                return Some(tiff);
            }
        }
        hely = veg;
    }
    None
}

#[derive(Clone, Copy)]
enum Bajsorrend {
    Kis,
    Nagy,
}

#[derive(Clone, Copy)]
struct Bejegyzes {
    tipus: u16,
    darab: u64,
    ertek: [u8; 8],
}

struct Tiff<'a> {
    bajtok: &'a [u8],
    sorrend: Bajsorrend,
    elso_ifd: usize,
    bigtiff: bool,
}

impl<'a> Tiff<'a> {
    fn new(bajtok: &'a [u8]) -> Option<Self> {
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
        let sorrend = match bajtok.get(..4)? {
            b"II*\0" | b"II\0*" => Bajsorrend::Kis,
            b"MM\0*" | b"MM*\0" | b"MM\0+" => Bajsorrend::Nagy,
            _ => return None,
        };
        let tiff = Self {
            bajtok,
            sorrend,
            elso_ifd: 0,
            bigtiff: false,
        };
        let elso_ifd = usize::try_from(tiff.u32(4)?).ok()?;
        (elso_ifd != 0).then_some(Self { elso_ifd, ..tiff })
    }

    fn u16(&self, hely: usize) -> Option<u16> {
        let veg = hely.checked_add(2)?;
        let par: [u8; 2] = self.bajtok.get(hely..veg)?.try_into().ok()?;
        Some(match self.sorrend {
            Bajsorrend::Kis => u16::from_le_bytes(par),
            Bajsorrend::Nagy => u16::from_be_bytes(par),
        })
    }

    fn u32(&self, hely: usize) -> Option<u32> {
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

    fn i32(&self, hely: usize) -> Option<i32> {
        let veg = hely.checked_add(4)?;
        let negy: [u8; 4] = self.bajtok.get(hely..veg)?.try_into().ok()?;
        Some(match self.sorrend {
            Bajsorrend::Kis => i32::from_le_bytes(negy),
            Bajsorrend::Nagy => i32::from_be_bytes(negy),
        })
    }

    fn bejegyzes(&self, ifd: usize, keresett: u16) -> Option<Bejegyzes> {
        let (darab, kezdet, lepes) = if self.bigtiff {
            (
                usize::try_from(self.u64(ifd)?).ok()?,
                ifd.checked_add(8)?,
                20usize,
            )
        } else {
            (usize::from(self.u16(ifd)?), ifd.checked_add(2)?, 12usize)
        };
        let mut talalat = None;
        for index in 0..darab {
            let tol = index.checked_mul(lepes)?.checked_add(kezdet)?;
            let cimke = self.u16(tol)?;
            let tipus = self.u16(tol.checked_add(2)?)?;
            let (ertek_darab, ertek) = if self.bigtiff {
                let db = self.u64(tol.checked_add(4)?)?;
                let ertek_hely = tol.checked_add(12)?;
                let nyolc: [u8; 8] = self
                    .bajtok
                    .get(ertek_hely..ertek_hely.checked_add(8)?)?
                    .try_into()
                    .ok()?;
                (db, nyolc)
            } else {
                let db = u64::from(self.u32(tol.checked_add(4)?)?);
                let ertek_hely = tol.checked_add(8)?;
                let negy: [u8; 4] = self
                    .bajtok
                    .get(ertek_hely..ertek_hely.checked_add(4)?)?
                    .try_into()
                    .ok()?;
                let mut nyolc = [0u8; 8];
                nyolc[..4].copy_from_slice(&negy);
                (db, nyolc)
            };
            if cimke == keresett {
                talalat = Some(Bejegyzes {
                    tipus,
                    darab: ertek_darab,
                    ertek,
                });
            }
        }
        talalat
    }

    fn ifd_mutato(&self, ifd: usize, cimke: u16) -> Option<usize> {
        let bejegyzes = self.bejegyzes(ifd, cimke)?;
        if bejegyzes.darab == 0 {
            return None;
        }
        let ertek = match bejegyzes.tipus {
            3 => u64::from(self.inline_u16(&bejegyzes)?),
            4 | 13 => u64::from(self.inline_u32(&bejegyzes)?),
            16 if self.bigtiff => self.inline_u64(&bejegyzes),
            _ => return None,
        };
        usize::try_from(ertek).ok()
    }

    fn inline_u16(&self, bejegyzes: &Bejegyzes) -> Option<u16> {
        let par: [u8; 2] = bejegyzes.ertek.get(..2)?.try_into().ok()?;
        Some(match self.sorrend {
            Bajsorrend::Kis => u16::from_le_bytes(par),
            Bajsorrend::Nagy => u16::from_be_bytes(par),
        })
    }

    fn inline_u32(&self, bejegyzes: &Bejegyzes) -> Option<u32> {
        let negy: [u8; 4] = bejegyzes.ertek[..4].try_into().ok()?;
        Some(match self.sorrend {
            Bajsorrend::Kis => u32::from_le_bytes(negy),
            Bajsorrend::Nagy => u32::from_be_bytes(negy),
        })
    }

    fn inline_u64(&self, bejegyzes: &Bejegyzes) -> u64 {
        match self.sorrend {
            Bajsorrend::Kis => u64::from_le_bytes(bejegyzes.ertek),
            Bajsorrend::Nagy => u64::from_be_bytes(bejegyzes.ertek),
        }
    }

    fn kulso_eltolas(&self, bejegyzes: &Bejegyzes) -> Option<usize> {
        if self.bigtiff {
            usize::try_from(self.inline_u64(bejegyzes)).ok()
        } else {
            usize::try_from(self.inline_u32(bejegyzes)?).ok()
        }
    }

    fn ascii(&self, bejegyzes: &Bejegyzes) -> Option<String> {
        if bejegyzes.tipus != 2 {
            return None;
        }
        let darab = usize::try_from(bejegyzes.darab).ok()?;
        if darab == 0 {
            return Some(String::new());
        }
        let inline_hatar = if self.bigtiff { 8 } else { 4 };
        let adat = if darab <= inline_hatar {
            bejegyzes.ertek.get(..darab)?
        } else {
            let kezdet = self.kulso_eltolas(bejegyzes)?;
            let veg = kezdet.checked_add(darab)?;
            self.bajtok.get(kezdet..veg)?
        };
        let adat = adat.strip_suffix(&[0]).unwrap_or(adat);
        Some(String::from_utf8_lossy(adat).into_owned())
    }

    fn degrees(&self, bejegyzes: &Bejegyzes) -> Option<f64> {
        if !matches!(bejegyzes.tipus, 5 | 10) || bejegyzes.darab < 2 {
            return None;
        }
        let darab = usize::try_from(bejegyzes.darab).ok()?.min(3);
        let kezdet = self.kulso_eltolas(bejegyzes)?;
        let mut ertekek = [0.0f64; 3];
        for (index, ertek) in ertekek.iter_mut().take(darab).enumerate() {
            let tol = kezdet.checked_add(index.checked_mul(8)?)?;
            let nevezo_hely = tol.checked_add(4)?;
            let (szamlalo, nevezo) = if bejegyzes.tipus == 5 {
                (f64::from(self.u32(tol)?), f64::from(self.u32(nevezo_hely)?))
            } else {
                (f64::from(self.i32(tol)?), f64::from(self.i32(nevezo_hely)?))
            };
            if nevezo == 0.0 {
                return None;
            }
            *ertek = szamlalo / nevezo;
        }
        let mut fok = ertekek[0] + ertekek[1] / 60.0;
        if darab > 2 {
            fok += ertekek[2] / 3600.0;
        }
        Some(fok)
    }
}

fn be_u16(bajtok: &[u8], hely: usize) -> Option<u16> {
    let veg = hely.checked_add(2)?;
    let par: [u8; 2] = bajtok.get(hely..veg)?.try_into().ok()?;
    Some(u16::from_be_bytes(par))
}
