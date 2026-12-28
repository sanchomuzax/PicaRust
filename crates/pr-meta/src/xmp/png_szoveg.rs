//! A PNG szövegdarabokból a Pillow `info["xmp"]` értéke.
//!
//! A Pillow az első `IDAT` előtti `tEXt`, `zTXt` és `iTXt` darabokat olvassa meg a megnyitáskor, és
//! a `xmp` kulcsot a darabok sorrendjében írja felül: az `XML:com.adobe.xmp` kulcsú `iTXt` a
//! nyers bájtokat, a `xmp` nevű szöveg a megfelelő szövegértéket adja. A megnyitást megakasztó
//! szövegdarab (ismeretlen `zTXt` módszer, túl nagy kibontott adat, túl sok szöveg) `None`-t ad.
//! A PicasaPy a megnyitás után `getexif()`-et is hív; ha az elbukik (`getexif.rs`), nincs csomag.
//! Az animált PNG-nél ez a betöltés a következő képkocka `fcTL` darabjánál megáll.

use super::getexif;
use super::inflate::{kibont, Kibontas};
use std::borrow::Cow;

/// Egy tömörített szövegdarab kibontott méretének korlátja (a Pillow `MAX_TEXT_CHUNK`).
const SZOVEG_DARAB_KORLAT: usize = 1024 * 1024;
/// Az összes szöveg memóriakorlátja (a Pillow `MAX_TEXT_MEMORY`).
const SZOVEG_MEMORIA_KORLAT: usize = 64 * SZOVEG_DARAB_KORLAT;
/// A kibontott bájtok összes száma a kép darabjain át (védelem a tömörítési bombák ellen).
const OSSZES_KIBONTOTT_KORLAT: usize = 256 * 1024 * 1024;
/// Az `acTL` darabban elfogadott legnagyobb képkockaszám.
const LEGTOBB_KOCKA: u32 = 0x8000_0000;
const XMP_KULCS: &[u8] = b"xmp";
const ADOBE_XMP_KULCS: &[u8] = b"XML:com.adobe.xmp";

/// A kép XMP-csomagja; `None`, ha nincs, a Pillow nem tudná megnyitni a képet, vagy a PicasaPy a
/// `getexif()` hívásán elbukna.
pub(super) fn csomag(kep: &[u8]) -> Option<Cow<'_, [u8]>> {
    let (allapot, megnyitaskor) = allapot(kep)?;
    let xmp_nem_ures = allapot.xmp.as_deref().is_some_and(|xmp| !xmp.is_empty());
    if allapot.getexif.elbukik(xmp_nem_ures) {
        return None;
    }
    megnyitaskor
}

/// A régi szöveges profil alapján olvasott EXIF bájtok, `eXIf` darab nélkül.
pub(super) fn nyers_profil_exif(kep: &[u8]) -> Option<Vec<u8>> {
    let profil = allapot(kep)?.0.profil?;
    let mut jelek = profil.split(|bajt| *bajt == b'\n').skip(3).flatten();
    let mut bajtok = Vec::new();
    while let Some(elso) = jelek.find(|bajt| !matches!(bajt, b' ' | b'\t'..=b'\r')) {
        let masodik = jelek.next()?;
        let jegy = |jel: u8| char::from(jel).to_digit(16).map(|n| n as u8);
        bajtok.push(jegy(*elso)? * 16 + jegy(*masodik)?);
    }
    Some(bajtok)
}

fn allapot(kep: &[u8]) -> Option<(Allapot<'_>, Option<Cow<'_, [u8]>>)> {
    let mut allapot = Allapot::default();
    let mut hely = 8usize;
    while hely < kep.len() {
        let darab = crate::png_darab(kep, hely)?;
        if darab.tipus == b"IDAT" {
            break;
        }
        allapot.darab(darab.tipus, darab.adat)?;
        hely = darab.veg;
    }
    let megnyitaskor = allapot.xmp.clone();
    let animalt = allapot.animalt();
    // `exif` nélkül a `getexif()` betölti a képet, és az első `IDAT` utáni darabokat is beolvassa.
    if !allapot.getexif.van_exif() {
        allapot.kepadat_utan(kep, hely, animalt)?;
    }
    Some((allapot, megnyitaskor))
}

#[derive(Default)]
struct Allapot<'a> {
    xmp: Option<Cow<'a, [u8]>>,
    szoveg_memoria: usize,
    kibontott: usize,
    getexif: getexif::Info,
    profil: Option<Vec<u8>>,
    /// Az `acTL` darab érvényes képkockaszáma.
    kockak: Option<u32>,
    volt_fctl: bool,
}

/// A bájtok Latin-1 szövegként, majd UTF-8-ra alakítva (a Pillow `decode("latin-1")` lépése).
pub(super) fn latin1_utf8(bajtok: &[u8]) -> Vec<u8> {
    bajtok
        .iter()
        .map(|bajt| char::from(*bajt))
        .collect::<String>()
        .into_bytes()
}

/// A szöveg a legelső nulla bájtnál kulcsra és értékre válik; nulla nélkül az érték üres.
fn kulcs_ertek(adat: &[u8]) -> (&[u8], &[u8]) {
    match adat.iter().position(|bajt| *bajt == 0) {
        Some(hely) => (
            adat.get(..hely).unwrap_or_default(),
            adat.get(hely + 1..).unwrap_or_default(),
        ),
        None => (adat, &[]),
    }
}

impl<'a> Allapot<'a> {
    fn darab(&mut self, tipus: &[u8], adat: &'a [u8]) -> Option<()> {
        match tipus {
            b"tEXt" => self.szoveg(adat),
            b"zTXt" => self.tomoritett_szoveg(adat),
            b"iTXt" => self.nemzetkozi_szoveg(adat),
            b"eXIf" => {
                self.getexif.exif_darab(adat);
                Some(())
            }
            b"acTL" => self.animacio_vezerlo(adat),
            b"fcTL" => {
                self.volt_fctl = true;
                Some(())
            }
            _ => Some(()),
        }
    }

    /// Az `acTL` darab a Pillow szabályaival: a második érvényes érvényteleníti az elsőt, a csonka
    /// darabnál `None`.
    fn animacio_vezerlo(&mut self, adat: &[u8]) -> Option<()> {
        if adat.len() < 8 {
            return None;
        }
        if self.kockak.take().is_none() {
            let kockak = crate::be_u32(adat, 0)?;
            self.kockak = (1..=LEGTOBB_KOCKA).contains(&kockak).then_some(kockak);
        }
        Some(())
    }

    /// A Pillow `is_animated` értéke a megnyitás végén: az `fcTL` nélküli alapkép külön képkocka.
    fn animalt(&self) -> bool {
        self.kockak
            .is_some_and(|kockak| kockak > 1 || !self.volt_fctl)
    }

    /// A `load()` közben az első `IDAT`-tól olvasott darabok (CRC-ellenőrzés nélkül); `None`, ha a
    /// Pillow itt elbukik. A képpontokat nem bontja ki.
    fn kepadat_utan(&mut self, kep: &'a [u8], mut hely: usize, animalt: bool) -> Option<()> {
        while let Some(fej) = kep.get(hely..hely.checked_add(8)?) {
            let tipus = fej.get(4..)?;
            let ervenyes = tipus
                .iter()
                .all(|bajt| bajt.is_ascii_alphanumeric() || *bajt == b'_');
            if !ervenyes || tipus == b"IEND" || (animalt && tipus == b"fcTL") {
                break;
            }
            let hossz = usize::try_from(crate::be_u32(fej, 0)?).ok()?;
            let kezdet = hely.checked_add(8)?;
            let veg = kezdet.checked_add(hossz)?;
            self.darab(tipus, kep.get(kezdet..veg)?)?;
            hely = veg.checked_add(4)?;
        }
        Some(())
    }

    fn memoria(&mut self, karakterek: usize) -> Option<()> {
        self.szoveg_memoria = self.szoveg_memoria.saturating_add(karakterek);
        (self.szoveg_memoria <= SZOVEG_MEMORIA_KORLAT).then_some(())
    }

    /// A kibontás a Pillow `_safe_zlib_decompress` szabályaival: `Ok(None)` a `zlib.error`.
    fn kibont(&mut self, adat: &[u8]) -> Option<Option<Vec<u8>>> {
        match kibont(adat, SZOVEG_DARAB_KORLAT) {
            Kibontas::Kesz(ki) => {
                self.kibontott = self.kibontott.saturating_add(ki.len());
                (self.kibontott <= OSSZES_KIBONTOTT_KORLAT).then_some(Some(ki))
            }
            Kibontas::Hibas => Some(None),
            Kibontas::Tulnagy => None,
        }
    }

    fn szoveg(&mut self, adat: &[u8]) -> Option<()> {
        let (kulcs, ertek) = kulcs_ertek(adat);
        if kulcs.is_empty() {
            return Some(());
        }
        if kulcs == XMP_KULCS {
            self.xmp = Some(Cow::Owned(latin1_utf8(ertek)));
        }
        if kulcs == b"Raw profile type exif" {
            self.profil = Some(ertek.to_vec());
        }
        self.getexif.szoveg(kulcs, ertek, true);
        self.memoria(ertek.len())
    }

    fn tomoritett_szoveg(&mut self, adat: &[u8]) -> Option<()> {
        let (kulcs, tomor) = kulcs_ertek(adat);
        if tomor.first().is_some_and(|modszer| *modszer != 0) {
            return None;
        }
        let ertek = self
            .kibont(tomor.get(1..).unwrap_or_default())?
            .unwrap_or_default();
        if kulcs.is_empty() {
            return Some(());
        }
        if kulcs == XMP_KULCS {
            self.xmp = Some(Cow::Owned(latin1_utf8(&ertek)));
        }
        if kulcs == b"Raw profile type exif" {
            self.profil = Some(ertek.clone());
        }
        self.getexif.szoveg(kulcs, &ertek, false);
        self.memoria(ertek.len())
    }

    fn nemzetkozi_szoveg(&mut self, adat: &'a [u8]) -> Option<()> {
        let Some((kulcs, maradek)) = adat.iter().position(|bajt| *bajt == 0).map(|hely| {
            (
                adat.get(..hely).unwrap_or_default(),
                adat.get(hely + 1..).unwrap_or_default(),
            )
        }) else {
            return Some(());
        };
        let (Some(jelzo), Some(modszer)) = (maradek.first(), maradek.get(1)) else {
            return Some(());
        };
        let nyelv_es_szoveg = maradek.get(2..).unwrap_or_default();
        let mut reszek = nyelv_es_szoveg.splitn(3, |bajt| *bajt == 0);
        let (Some(nyelv), Some(forditas), Some(ertek)) =
            (reszek.next(), reszek.next(), reszek.next())
        else {
            return Some(());
        };
        let ertek: Cow<'a, [u8]> = if *jelzo == 0 {
            Cow::Borrowed(ertek)
        } else if *modszer == 0 {
            match self.kibont(ertek)? {
                Some(ki) => Cow::Owned(ki),
                None => return Some(()),
            }
        } else {
            return Some(());
        };
        if kulcs == ADOBE_XMP_KULCS {
            self.xmp = Some(ertek.clone());
            self.getexif.bajtos_xmp();
        }
        let (Ok(szoveg), Ok(_), Ok(_)) = (
            std::str::from_utf8(&ertek),
            std::str::from_utf8(nyelv),
            std::str::from_utf8(forditas),
        ) else {
            return Some(());
        };
        if kulcs == XMP_KULCS {
            self.xmp = Some(ertek.clone());
        }
        if kulcs == b"Raw profile type exif" {
            self.profil = Some(ertek.to_vec());
        }
        self.getexif.szoveg(kulcs, &ertek, false);
        self.memoria(szoveg.chars().count())
    }
}
