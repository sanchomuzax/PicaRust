//! A `referencia/picasapy-export-787/` mércéjének olvasói (#787). A várt értékek a PicasaPy
//! valódi exportjának fájljaiból jönnek (`export_787_picasapy.py`), egyik sincs kézzel beírva.

use super::*;
use std::collections::{BTreeMap, HashMap};

/// A mérőszkript által a forrásfájlokra beállított módosítási idő.
const FORRAS_MTIME: u64 = 1_700_000_000;
/// A két program bélyegképe legfeljebb ennyit térhet el átlagosan (0..255 csatornánként):
/// a főkép kicsinyítése és kódolása a két programban nem bitazonos.
const BELYEG_ELTERES: f64 = 4.0;

/// Egy EXIF-mező összevethető alakja: típus, darabszám, érték.
pub(super) type Mezo = (u16, u32, Vec<u8>);
pub(super) type Mezok = BTreeMap<(&'static str, u16), Mezo>;

pub(super) fn merce_fajl(relativ: &str) -> Result<PathBuf, String> {
    crate::kepernyokep::picasapy_referencia_fajl(&format!("picasapy-export-787/{relativ}"))
}

/// A készlet forrásképe a próba mappájába, a mérőszkript módosítási idejével.
pub(super) fn forrasmasolat(tar: &Tar, nev: &str) -> Result<PathBuf, String> {
    let cel = tar.f(nev);
    fs::copy(merce_fajl(&format!("forras/{nev}"))?, &cel).map_err(|e| e.to_string())?;
    let ido = SystemTime::UNIX_EPOCH + Duration::from_secs(FORRAS_MTIME);
    fs::File::options()
        .write(true)
        .open(&cel)
        .and_then(|f| f.set_modified(ido))
        .map_err(|e| e.to_string())?;
    Ok(cel)
}

struct Tiff<'a> {
    b: &'a [u8],
    nagy: bool,
}

impl<'a> Tiff<'a> {
    /// A JPEG első EXIF-blokkja.
    fn a_jpegbol(jpeg: &'a [u8]) -> Option<Self> {
        let (_, seg) = super::metaadat::szegmensek(jpeg)
            .into_iter()
            .find(|(m, s)| *m == 0xE1 && s.get(4..).is_some_and(|t| t.starts_with(b"Exif\0\0")))?;
        let b = seg.get(10..)?;
        Some(Self {
            b,
            nagy: b.starts_with(b"MM"),
        })
    }

    fn szam(&self, hely: usize, n: usize) -> u32 {
        let lepes = |e: u32, x: &u8| (e << 8) | u32::from(*x);
        let bajtok = &self.b[hely..hely + n];
        match self.nagy {
            true => bajtok.iter().fold(0, lepes),
            false => bajtok.iter().rev().fold(0, lepes),
        }
    }

    /// Az IFD bejegyzéseinek helyei és a következő IFD eltolása.
    fn ifd(&self, hely: usize) -> (Vec<usize>, usize) {
        let db = self.szam(hely, 2) as usize;
        let helyek = (0..db).map(|i| hely + 2 + i * 12).collect();
        (helyek, self.szam(hely + 2 + db * 12, 4) as usize)
    }

    /// Egy bejegyzés bájtsorrendtől független alakban.
    fn mezo(&self, hely: usize) -> (u16, Mezo) {
        let tag = self.szam(hely, 2) as u16;
        let tipus = self.szam(hely + 2, 2) as u16;
        let db = self.szam(hely + 4, 4);
        let (elem, darabok) = match tipus {
            3 => (2, 1),
            4 | 9 => (4, 1),
            5 | 10 => (4, 2),
            _ => (1, 1),
        };
        let n = db as usize * darabok;
        let adat = match n * elem <= 4 {
            true => hely + 8,
            false => self.szam(hely + 8, 4) as usize,
        };
        let ertek = (0..n)
            .flat_map(|i| match elem {
                1 => vec![self.b[adat + i]],
                _ => self.szam(adat + i * elem, elem).to_be_bytes().to_vec(),
            })
            .collect();
        (tag, (tipus, db, ertek))
    }

    fn mutato(&self, helyek: &[usize], tag: u16) -> Option<usize> {
        helyek
            .iter()
            .find(|&&h| self.szam(h, 2) as u16 == tag)
            .map(|&h| self.szam(h + 8, 4) as usize)
    }
}

/// Az IFD0, Exif, GPS, Interop és IFD1 mezői. A mutatók és a bélyegkép hossza helyett üres érték
/// áll (az eltolás a két programban más lehet), a `DateTime` számjegyei nullák (az export ideje).
pub(super) fn exif_mezok(jpeg: &[u8]) -> Option<Mezok> {
    let t = Tiff::a_jpegbol(jpeg)?;
    let (ifd0, ifd1_h) = t.ifd(t.szam(4, 4) as usize);
    let mut tablak = vec![("0", ifd0.clone())];
    if let Some(h) = t.mutato(&ifd0, 0x8769) {
        let exif = t.ifd(h).0;
        if let Some(i) = t.mutato(&exif, 0xA005) {
            tablak.push(("I", t.ifd(i).0));
        }
        tablak.push(("E", exif));
    }
    if let Some(h) = t.mutato(&ifd0, 0x8825) {
        tablak.push(("G", t.ifd(h).0));
    }
    if ifd1_h != 0 {
        tablak.push(("1", t.ifd(ifd1_h).0));
    }
    let mut ki = Mezok::new();
    for (nev, helyek) in tablak {
        for hely in helyek {
            let (tag, (tipus, db, mut ertek)) = t.mezo(hely);
            match (nev, tag) {
                ("0", 0x8769 | 0x8825) | ("E", 0xA005) | ("1", 0x0201 | 0x0202) => ertek.clear(),
                ("0", 0x0132) => ertek
                    .iter_mut()
                    .filter(|b| b.is_ascii_digit())
                    .for_each(|b| *b = b'0'),
                _ => {}
            }
            ki.insert((nev, tag), (tipus, db, ertek));
        }
    }
    Some(ki)
}

/// A PicasaPy mezői a PicaRust aláírásával: a két név az egyetlen szándékos eltérés.
pub(super) fn a_mi_alairasunkkal(mut mezok: Mezok) -> Mezok {
    for tag in [0x0131u16, 0x013B] {
        if let Some(mezo) = mezok.get_mut(&("0", tag)) {
            if mezo.2 == b"PicasaPy\0" {
                mezo.2 = b"PicaRust\0".to_vec();
            }
        }
    }
    mezok
}

/// Az `rdf:Description` elemek tulajdonságai `"névtér név" -> érték` alakban; a `ModifyDate`
/// számjegyei nullák, a `PicasaPy` aláírás `PicaRust`.
pub(super) fn xmp_tulajdonsagok(jpeg: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let xmp = xmp_szegmens_a_kimenetbol(jpeg).ok_or("nincs XMP")?;
    let cimkek: Vec<(&str, &str)> = xmp
        .split('<')
        .skip(1)
        .filter_map(|r| r.split_once('>'))
        .collect();
    let mut nevterek: HashMap<&str, &str> = HashMap::new();
    for (cimke, _) in &cimkek {
        for resz in cimke.split("xmlns:").skip(1) {
            let mut darabok = resz.splitn(3, '"');
            if let (Some(p), Some(uri)) = (darabok.next(), darabok.next()) {
                nevterek.insert(p.trim_end_matches('='), uri);
            }
        }
    }
    let teljes = |nev: &str| -> String {
        let (p, helyi) = nev.split_once(':').unwrap_or(("", nev));
        format!("{} {helyi}", nevterek.get(p).copied().unwrap_or(p))
    };
    let mut ki: BTreeMap<String, String> = BTreeMap::new();
    // 0: a Description-ön kívül, 1: benne, 2 fölött: egy tulajdonság elemben
    let mut melyseg = 0usize;
    let mut tulajdonsag = String::new();
    for (cimke, szoveg) in cimkek {
        if cimke.starts_with('?') {
            continue;
        }
        let zaro = cimke.starts_with('/');
        let onzaro = cimke.ends_with('/');
        let belul = cimke.trim_matches('/');
        let nev = belul.split_ascii_whitespace().next().unwrap_or("");
        let leiras = nev.ends_with(":Description") && melyseg <= 1;
        if leiras && !zaro {
            // a névtérnevek nem tartalmaznak idézőjelet: név="érték" párok
            let reszek: Vec<&str> = belul[nev.len()..].split('"').collect();
            for par in reszek.as_chunks::<2>().0 {
                let attr = par[0].trim().trim_end_matches('=');
                if !attr.starts_with("xmlns") && !attr.ends_with(":about") {
                    ki.insert(teljes(attr), par[1].to_owned());
                }
            }
            melyseg = usize::from(!onzaro);
            continue;
        }
        if zaro {
            melyseg = melyseg.saturating_sub(1);
        } else if melyseg >= 1 {
            if melyseg == 1 {
                tulajdonsag = teljes(nev);
                ki.entry(tulajdonsag.clone()).or_default();
            }
            melyseg += usize::from(!onzaro);
        }
        if melyseg >= 2 {
            ki.entry(tulajdonsag.clone())
                .or_default()
                .push_str(szoveg.trim());
        }
    }
    for (kulcs, ertek) in &mut ki {
        if kulcs.ends_with(" ModifyDate") {
            *ertek = ertek
                .chars()
                .map(|c| if c.is_ascii_digit() { '0' } else { c })
                .collect();
        }
        if ertek == "PicasaPy" {
            "PicaRust".clone_into(ertek);
        }
    }
    Ok(ki)
}

/// Az IFD1 beágyazott bélyegképe.
pub(super) fn belyegkep_bajtok(jpeg: &[u8]) -> Option<&[u8]> {
    let t = Tiff::a_jpegbol(jpeg)?;
    let (_, ifd1_h) = t.ifd(t.szam(4, 4) as usize);
    if ifd1_h == 0 {
        return None;
    }
    let ifd1 = t.ifd(ifd1_h).0;
    let hely = t.mutato(&ifd1, 0x0201)?;
    let hossz = t.mutato(&ifd1, 0x0202)?;
    t.b.get(hely..hely.checked_add(hossz)?)
}

/// A kvantálási táblák (a minőségfokozat) és a mintavételezés.
fn dqt_es_sof(jpeg: &[u8]) -> Vec<Vec<u8>> {
    super::metaadat::szegmensek(jpeg)
        .into_iter()
        .filter(|(m, _)| *m == 0xDB || *m == 0xC0)
        .map(|(_, s)| s[4..].to_vec())
        .collect()
}

pub(super) fn atlagos_elteres(a: &RgbImage, b: &RgbImage) -> Result<f64, String> {
    if a.dimensions() != b.dimensions() {
        return Err(format!(
            "eltérő méret: {:?} és {:?}",
            a.dimensions(),
            b.dimensions()
        ));
    }
    let ossz: u64 = a
        .as_raw()
        .iter()
        .zip(b.as_raw())
        .map(|(x, y)| u64::from(x.abs_diff(*y)))
        .sum();
    Ok(ossz as f64 / a.as_raw().len() as f64)
}

pub(super) fn dekodol(jpeg: &[u8]) -> Result<RgbImage, String> {
    image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg)
        .map(|k| k.to_rgb8())
        .map_err(|e| e.to_string())
}

/// A két kimenet bélyegképe: egyforma minőség, mintavételezés, méret és közel azonos képpontok.
/// Ha a PicasaPy kimenetében nincs bélyegkép, a miénkben sem lehet.
pub(super) fn belyegkep_egyezik(mienk: &[u8], merce: &[u8], nev: &str) -> Result<(), String> {
    let (a, b) = (belyegkep_bajtok(mienk), belyegkep_bajtok(merce));
    let (Some(a), Some(b)) = (a, b) else {
        assert_eq!(a.is_some(), b.is_some(), "{nev}: bélyegkép megléte");
        return Ok(());
    };
    assert_eq!(dqt_es_sof(a), dqt_es_sof(b), "{nev}: DQT és SOF0");
    let elteres = atlagos_elteres(&dekodol(a)?, &dekodol(b)?)?;
    assert!(
        elteres <= BELYEG_ELTERES,
        "{nev}: a bélyegkép átlagos eltérése {elteres:.2}"
    );
    Ok(())
}

/// A teljes metaadat-összevetés: EXIF mezőnként, bélyegkép, XMP tulajdonságonként.
pub(super) fn kimenet_egyezik(mienk: &[u8], nev: &str) -> Result<Mezok, String> {
    let merce = bajtok(&merce_fajl(&format!("merce/{nev}"))?)?;
    let vart = a_mi_alairasunkkal(exif_mezok(&merce).ok_or("a mércében nincs EXIF")?);
    let kapott = exif_mezok(mienk).ok_or_else(|| format!("{nev}: nincs EXIF"))?;
    assert_eq!(kapott, vart, "{nev}: EXIF mezők");
    belyegkep_egyezik(mienk, &merce, nev)?;
    assert_eq!(
        xmp_tulajdonsagok(mienk)?,
        xmp_tulajdonsagok(&merce)?,
        "{nev}: XMP tulajdonságok"
    );
    Ok(kapott)
}

/// A minta bélyegkép-kicsinyítése képpontra azonos a PicasaPy kimenetével.
pub(super) fn lanczos_egyezik(minta: RgbImage, nev: &str) -> Result<(), String> {
    let merce = image::open(merce_fajl(&format!("lanczos/{nev}.png"))?)
        .map_err(|e| e.to_string())?
        .to_rgb8();
    let kicsi = super::metaadat::belyegkep::kicsinyitett(minta);
    assert_eq!(kicsi.dimensions(), merce.dimensions(), "{nev}");
    let elteres = kicsi
        .enumerate_pixels()
        .find(|(x, y, p)| merce.get_pixel(*x, *y) != *p);
    assert!(
        elteres.is_none(),
        "{nev}: az első eltérő képpont {elteres:?}"
    );
    Ok(())
}

/// A mérőszkript kockás-zajos mintája, ugyanazzal az egész számos képlettel.
pub(super) fn kockas_minta(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        let r = if (x / 32 + y / 32).is_multiple_of(2) {
            220
        } else {
            40
        };
        let g = ((x * x / 7 + y * 13) % 256) as u8;
        let b = (y * 255 / mag) as u8;
        image::Rgb([r, g, b])
    })
}
