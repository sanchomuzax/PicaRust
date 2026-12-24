//! Az exportált JPEG adatai (#603, #787), a PicasaPy `export_metadata.py` és
//! `tiff_iras.py` szerint: a forrás APP1 és APP13 blokkjai átkerülnek, a
//! tájolás 1, a forrás bélyegképe sosem marad bent (300 px fölött új
//! bélyegkép készül), az EXIF és Interop mezői frissülnek, a hiányzó EXIF
//! és XMP létrejön, a meglévő XMP `exif:` mezői szűrődnek.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[path = "exportalas_belyegkep.rs"]
pub(super) mod belyegkep;
#[path = "exportalas_tiff.rs"]
mod tiff;
#[path = "exportalas_xmp.rs"]
mod xmp;

use tiff::{exif_uj, tajolas_egre, ExifBemenet, ExifEredmeny};

const EXIF_ID: &[u8] = b"Exif\0\0";
const XMP_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const FOTOSHOP_ID: &[u8] = b"Photoshop 3.0\0";
const MAX_SZEGMENS: usize = 0xFFFF;

type IdozonaLekerdezo<'a> = Box<dyn FnMut(&[i64]) -> Vec<Option<i64>> + 'a>;

/// Egy exportköteg során legfeljebb egyszer kérdezi le az időzóna-eltolásokat.
pub(crate) struct IdozonaGyorsitar<'a> {
    most: i64,
    idopontok: Vec<i64>,
    eltolasok: HashMap<i64, i64>,
    betoltve: bool,
    kulso: IdozonaLekerdezo<'a>,
}

impl<'a> IdozonaGyorsitar<'a> {
    pub(crate) fn uj(
        elemek: &[super::Elem],
        kulso: impl FnMut(&[i64]) -> Vec<Option<i64>> + 'a,
    ) -> Self {
        let most = rendszer_unix_mp(SystemTime::now());
        let mut halmaz = BTreeSet::new();
        halmaz.insert(most);
        for elem in elemek {
            if let Ok(adat) = std::fs::metadata(&elem.forras) {
                if let Ok(ido) = adat.modified() {
                    halmaz.insert(rendszer_unix_mp(ido));
                }
            }
        }
        Self {
            most,
            idopontok: halmaz.into_iter().collect(),
            eltolasok: HashMap::new(),
            betoltve: false,
            kulso: Box::new(kulso),
        }
    }

    pub(crate) fn eltolas(&mut self, unix_mp: i64) -> i64 {
        if !self.betoltve {
            let valasz = (self.kulso)(&self.idopontok);
            for (&mp, elt) in self.idopontok.iter().zip(valasz) {
                if let Some(elt) = elt {
                    self.eltolasok.insert(mp, elt);
                }
            }
            self.betoltve = true;
        }
        self.eltolasok
            .get(&unix_mp)
            .copied()
            .or_else(|| self.eltolasok.get(&self.most).copied())
            .unwrap_or(0)
    }
}

pub(crate) fn koteg_idozona_lekerdezes(idok: &[i64]) -> Vec<Option<i64>> {
    if idok.is_empty() {
        return Vec::new();
    }
    if cfg!(windows) {
        return crate::importalas_felulet_munkas::idozona::rendszer_eltolasok(idok)
            .into_iter()
            .map(|e| e.map(i64::from))
            .collect();
    }
    let adat = std::fs::read("/etc/localtime").ok();
    idok.iter()
        .map(|&mp| {
            adat.as_deref()
                .and_then(|b| tzif_eltolas(b, mp))
                .or(Some(0))
        })
        .collect()
}

fn rendszer_unix_mp(ido: SystemTime) -> i64 {
    match ido.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).unwrap_or(0),
        Err(e) => -(i64::try_from(e.duration().as_secs()).unwrap_or(0)),
    }
}

/// A kódolt JPEG a forrás adataival; csak a tájolás-tisztításhoz használható (`frissit = false`).
pub(super) fn atvisz(forras: &Path, kodolt: Vec<u8>, frissit: bool) -> Vec<u8> {
    let mut gyors = IdozonaGyorsitar::uj(&[], koteg_idozona_lekerdezes);
    atvisz_idozonaval(forras, kodolt, frissit, None, &mut gyors)
}

/// A kódolt JPEG a forrás adataival; a mezők frissítése és az időzóna eltárolt eltolása.
pub(super) fn atvisz_idozonaval(
    forras: &Path,
    kodolt: Vec<u8>,
    frissit: bool,
    taken_at_override: Option<&str>,
    idozona: &mut IdozonaGyorsitar<'_>,
) -> Vec<u8> {
    let Ok(forras_bajt) = std::fs::read(forras) else {
        return kodolt;
    };
    if !kodolt.starts_with(b"\xff\xd8") || !forras_bajt.starts_with(b"\xff\xd8") {
        return kodolt;
    }
    let mut kimenet_szegmensek: Vec<Vec<u8>> = szegmensek(&forras_bajt)
        .into_iter()
        .filter(|(m, _)| *m == 0xE1 || *m == 0xED)
        .map(|(_, s)| s.to_vec())
        .collect();
    photoshop_belyegkep_szures(&mut kimenet_szegmensek);

    if !frissit {
        let exif_i = elso_szegmens(&kimenet_szegmensek, EXIF_ID);
        if let Some(i) = exif_i {
            kimenet_szegmensek[i] = tajolas_egre(&kimenet_szegmensek[i]);
        }
        return beszur(kodolt, &kimenet_szegmensek);
    }

    let most = rendszer_unix_mp(SystemTime::now());
    let elt = idozona.eltolas(most);
    let most_xmp = datum_szoveg(most, elt);
    let ido = std::fs::metadata(forras)
        .and_then(|a| a.modified())
        .ok()
        .map(rendszer_unix_mp);
    let ido_elt = ido.map(|mp| idozona.eltolas(mp));
    let meret =
        image::ImageReader::with_format(std::io::Cursor::new(&kodolt), image::ImageFormat::Jpeg)
            .into_dimensions()
            .ok();
    let forras_meret = forras_jpeg_meret(&forras_bajt);
    let kicsi = meret
        .filter(|&(sz, m)| belyegkep::kell_belyegkep(sz, m))
        .and_then(|_| belyegkep::kicsinyitett_kodoltbol(&kodolt));

    let exif_i = elso_szegmens(&kimenet_szegmensek, EXIF_ID);
    let xmp_i = elso_szegmens(&kimenet_szegmensek, XMP_ID);

    let exif_eredmeny = exif_uj(ExifBemenet {
        szegmens: exif_i.map(|i| kimenet_szegmensek[i].as_slice()),
        meret,
        forras_meret,
        kicsi: kicsi.as_ref(),
        most: (most, elt),
        ido: ido.zip(ido_elt),
        taken_at_override,
    });

    let xmp_uj = match xmp_i {
        Some(i) => xmp::frissitett_xmp(&kimenet_szegmensek[i][4 + XMP_ID.len()..], &most_xmp)
            .and_then(|csomag| app1(XMP_ID, &csomag)),
        None => {
            let csomag = if exif_i.is_none() {
                let felvetel = ido.zip(ido_elt).map(|(mp, e)| datum_szoveg(mp, e));
                xmp::uj_xmp_teljes(&most_xmp, felvetel.as_deref())
            } else {
                xmp::uj_xmp_modositas(&most_xmp)
            };
            app1(XMP_ID, &csomag)
        }
    };

    if let Some(uj_xmp) = xmp_uj {
        if let Some(i) = xmp_i {
            kimenet_szegmensek[i] = uj_xmp;
        } else {
            let hely = exif_i.map_or(0, |i| i + 1);
            kimenet_szegmensek.insert(hely, uj_xmp);
        }
    }

    match exif_eredmeny {
        ExifEredmeny::Uj(uj_exif) => {
            if let Some(i) = exif_i {
                kimenet_szegmensek[i] = uj_exif;
            } else {
                kimenet_szegmensek.insert(0, uj_exif);
            }
        }
        ExifEredmeny::Kiuritve => {
            if let Some(i) = exif_i {
                kimenet_szegmensek.remove(i);
            }
        }
        ExifEredmeny::Hiba => {
            if let Some(i) = exif_i {
                kimenet_szegmensek[i] = tajolas_egre(&kimenet_szegmensek[i]);
            }
        }
    }

    beszur(kodolt, &kimenet_szegmensek)
}

fn elso_szegmens(szegmensek: &[Vec<u8>], azonosito: &[u8]) -> Option<usize> {
    szegmensek.iter().position(|s| {
        s.get(1) == Some(&0xE1) && s.get(4..).is_some_and(|t| t.starts_with(azonosito))
    })
}

/// Az APP13 (`Photoshop 3.0\0`) blokkokból eltávolítja a `0x0409`/`0x040C` bélyegképeket.
fn photoshop_belyegkep_szures(szegmensek: &mut Vec<Vec<u8>>) {
    let ps_indexek: Vec<usize> = szegmensek
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            (s.get(1) == Some(&0xED) && s.get(4..).is_some_and(|t| t.starts_with(FOTOSHOP_ID)))
                .then_some(i)
        })
        .collect();
    if ps_indexek.is_empty() {
        return;
    }
    let mut ossz_torzs = Vec::new();
    for &i in &ps_indexek {
        ossz_torzs.extend_from_slice(&szegmensek[i][4 + FOTOSHOP_ID.len()..]);
    }
    let mut van_belyeg = false;
    let mut tartott = Vec::new();
    let mut hely = 0usize;
    while let Some(fej) = ossz_torzs.get(hely..hely + 12) {
        if !fej.starts_with(b"8BIM") {
            break;
        }
        let kod = u16::from_be_bytes([fej[4], fej[5]]);
        let nev_hossz = usize::from(fej[6]);
        let nev_veg = hely + 7 + nev_hossz + usize::from((nev_hossz + 1) % 2 == 1);
        let Some(meret_b) = ossz_torzs.get(nev_veg..nev_veg + 4) else {
            break;
        };
        let Ok(meret_arr) = meret_b.try_into() else {
            break;
        };
        let meret = u32::from_be_bytes(meret_arr) as usize;
        let adat_kezd = nev_veg + 4;
        let Some(adat_veg) = adat_kezd.checked_add(meret) else {
            break;
        };
        let veg = adat_veg + (meret % 2);
        if veg > ossz_torzs.len() {
            break;
        }
        if matches!(kod, 0x0409 | 0x040C) {
            van_belyeg = true;
        } else {
            tartott.extend_from_slice(&ossz_torzs[hely..veg]);
        }
        hely = veg;
    }
    if !van_belyeg {
        return;
    }
    tartott.extend_from_slice(ossz_torzs.get(hely..).unwrap_or_default());
    let elso = ps_indexek[0];
    for &i in ps_indexek.iter().rev() {
        szegmensek.remove(i);
    }
    if tartott.is_empty() {
        return;
    }
    let max_darab = MAX_SZEGMENS - 2 - FOTOSHOP_ID.len();
    for (k, darab) in tartott.chunks(max_darab).enumerate() {
        let hossz = (2 + FOTOSHOP_ID.len() + darab.len()) as u16;
        let mut seg = vec![0xFF, 0xED];
        seg.extend_from_slice(&hossz.to_be_bytes());
        seg.extend_from_slice(FOTOSHOP_ID);
        seg.extend_from_slice(darab);
        szegmensek.insert(elso + k, seg);
    }
}

fn forras_jpeg_meret(adat: &[u8]) -> Option<(u32, u32)> {
    for (marker, seg) in szegmensek(adat) {
        let sof = matches!(
            marker,
            0xC0 | 0xC1
                | 0xC2
                | 0xC3
                | 0xC5
                | 0xC6
                | 0xC7
                | 0xC9
                | 0xCA
                | 0xCB
                | 0xCD
                | 0xCE
                | 0xCF
        );
        if sof && seg.len() >= 9 {
            let mag = u32::from(u16::from_be_bytes([seg[5], seg[6]]));
            let szel = u32::from(u16::from_be_bytes([seg[7], seg[8]]));
            if szel > 0 && mag > 0 {
                return Some((szel, mag));
            }
        }
    }
    None
}

/// A SOI utáni szegmensek `(marker, nyers bajtok)` párjai az SOS-ig.
pub(crate) fn szegmensek(adat: &[u8]) -> Vec<(u8, &[u8])> {
    let mut ki = Vec::new();
    let mut hely = 2;
    while hely + 4 <= adat.len() && adat[hely] == 0xFF {
        let marker = adat[hely + 1];
        if marker == 0xFF {
            hely += 1;
            continue;
        }
        let hossz = usize::from(u16::from_be_bytes([adat[hely + 2], adat[hely + 3]]));
        if marker == 0xDA || hossz < 2 || hely + 2 + hossz > adat.len() {
            break;
        }
        ki.push((marker, &adat[hely..hely + 2 + hossz]));
        hely += 2 + hossz;
    }
    ki
}

fn app1(azonosito: &[u8], torzs: &[u8]) -> Option<Vec<u8>> {
    let hossz = 2usize
        .checked_add(azonosito.len())?
        .checked_add(torzs.len())?;
    if hossz > MAX_SZEGMENS {
        return None;
    }
    let mut ki = vec![0xFF, 0xE1];
    ki.extend_from_slice(&u16::try_from(hossz).ok()?.to_be_bytes());
    ki.extend_from_slice(azonosito);
    ki.extend_from_slice(torzs);
    Some(ki)
}

/// A blokkok a vezető APP0 után, vagy az SOI után.
fn beszur(kodolt: Vec<u8>, szegmensek: &[Vec<u8>]) -> Vec<u8> {
    if szegmensek.is_empty() {
        return kodolt;
    }
    let app0_vege = match kodolt.get(2..6) {
        Some(&[0xFF, 0xE0, hi, lo]) => 4 + usize::from(u16::from_be_bytes([hi, lo])),
        _ => 2,
    };
    let pont = [2, app0_vege][usize::from(app0_vege <= kodolt.len())];
    let mut ki = kodolt[..pont].to_vec();
    szegmensek.iter().for_each(|s| ki.extend_from_slice(s));
    ki.extend_from_slice(&kodolt[pont..]);
    ki
}

/// XMP-dátum helyi időben, az UTC-től való eltéréssel (ISO 8601).
pub(crate) fn datum_szoveg(unix_mp: i64, eltolas_mp: i64) -> String {
    let helyi = unix_mp + eltolas_mp;
    let (ev, ho, nap) = crate::oldalsav::naptar_datum(helyi).unwrap_or((1970, 1, 1));
    let (mp, elt) = (helyi.rem_euclid(86_400), eltolas_mp.abs());
    let jel = ['+', '-'][usize::from(eltolas_mp < 0)];
    let (o, p, m, eo, ep) = (
        mp / 3600,
        mp % 3600 / 60,
        mp % 60,
        elt / 3600,
        elt % 3600 / 60,
    );
    format!("{ev:04}-{ho:02}-{nap:02}T{o:02}:{p:02}:{m:02}{jel}{eo:02}:{ep:02}")
}

/// A helyi eltérés az UTC-től, a rendszer időzóna-állományából.
pub(crate) fn helyi_eltolas(unix_mp: i64) -> i64 {
    #[cfg(windows)]
    {
        if let Some(Some(elt)) =
            crate::importalas_felulet_munkas::idozona::rendszer_eltolasok(&[unix_mp]).first()
        {
            return i64::from(*elt);
        }
    }
    std::fs::read("/etc/localtime")
        .ok()
        .and_then(|adat| tzif_eltolas(&adat, unix_mp))
        .unwrap_or(0)
}

/// A helyi eltérés az UTC-től, a rendszer időzóna-állományából.
#[cfg(test)]
pub(super) fn tzif_eltolas_proba(adat: &[u8], unix_mp: i64) -> Option<i64> {
    tzif_eltolas(adat, unix_mp)
}

fn tzif_eltolas(adat: &[u8], unix_mp: i64) -> Option<i64> {
    let u32be =
        |h: usize| usize::try_from(u32::from_be_bytes(adat.get(h..h + 4)?.try_into().ok()?)).ok();
    if adat.get(..4)? != b"TZif" {
        return None;
    }
    let szamlalok = |k: usize| -> Option<[usize; 6]> {
        (0..6)
            .map(|i| u32be(k + 20 + i * 4))
            .collect::<Option<Vec<_>>>()?
            .try_into()
            .ok()
    };
    let elso = szamlalok(0)?;
    let v1_meret = elso[3] * 5 + elso[4] * 6 + elso[5] + elso[2] * 8 + elso[1] + elso[0];
    let (kezdet, sz) = if adat.get(4).is_some_and(|v| *v >= b'2') {
        let kezdet = 44 + v1_meret;
        if adat.get(kezdet..kezdet + 4)? != b"TZif" {
            return None;
        }
        (kezdet, szamlalok(kezdet)?)
    } else {
        (0, elso)
    };
    let szelesseg = if kezdet == 0 { 4 } else { 8 };
    let valt = kezdet + 44;
    let indexek = valt + sz[3] * szelesseg;
    let tipusok = indexek + sz[3];
    let mut tipus = 0;
    for i in 0..sz[3] {
        let nyers = adat.get(valt + i * szelesseg..valt + (i + 1) * szelesseg)?;
        let ido = nyers.iter().fold(0i64, |v, b| (v << 8) | i64::from(*b));
        let ido = (ido << (64 - 8 * szelesseg)) >> (64 - 8 * szelesseg);
        if ido <= unix_mp {
            tipus = usize::from(*adat.get(indexek + i)?);
        }
    }
    let hely = tipusok + tipus.checked_mul(6).filter(|_| tipus < sz[4])?;
    Some(i64::from(i32::from_be_bytes(
        adat.get(hely..hely + 4)?.try_into().ok()?,
    )))
}

/// Az XMP dátuma az export idejére és az `exif:` mezők szűrése.
#[cfg(test)]
pub(super) fn frissitett_xmp(csomag: &[u8], most: &str) -> Option<Vec<u8>> {
    xmp::frissitett_xmp(csomag, most)
}
