//! Az exportált JPEG adatai (#603, #787), a PicasaPy `export_metadata.py` és
//! `tiff_iras.py` szerint: a forrás APP1 és APP13 blokkjai átkerülnek, a
//! tájolás 1, a forrás bélyegképe kikerül (300 px fölött új bélyegkép
//! készül; a biztosan nem vágható XMP változatlan marad), az EXIF és Interop
//! mezői frissülnek, a hiányzó EXIF és XMP létrejön, a meglévő XMP `exif:`
//! mezői szűrődnek.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[path = "exportalas_belyeg_szures.rs"]
mod belyeg_szures;
#[path = "exportalas_belyegkep.rs"]
pub(super) mod belyegkep;
#[path = "exportalas_tiff.rs"]
mod tiff;
#[path = "exportalas_xmp.rs"]
mod xmp;

pub(crate) use tiff::idobelyeg_exif_frissit;
use tiff::{exif_uj, tajolas_egre, ExifBemenet, ExifEredmeny};
pub(crate) use xmp::idobelyeg_xmp;

const EXIF_ID: &[u8] = b"Exif\0\0";
const XMP_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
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

/// A kódolt JPEG a forrás adataival és ICC színprofillal (átméretezett importhoz, #777).
pub(super) fn atvisz_icc(forras: &Path, kodolt: Vec<u8>) -> Vec<u8> {
    let mut gyors = IdozonaGyorsitar::uj(&[], koteg_idozona_lekerdezes);
    atvisz_belso(forras, kodolt, false, false, None, &mut gyors, true)
}

/// A Mentés kimenete (#872): mint az export, de a forrás ICC-profiljával együtt.
pub(crate) fn atvisz_mentesnel(forras: &Path, kodolt: Vec<u8>, vagott: bool) -> Vec<u8> {
    let mut gyors = IdozonaGyorsitar::uj(&[], koteg_idozona_lekerdezes);
    atvisz_belso(forras, kodolt, true, vagott, None, &mut gyors, true)
}

/// A kódolt JPEG a forrás adataival; a mezők frissítése és az időzóna eltárolt eltolása.
pub(super) fn atvisz_idozonaval(
    forras: &Path,
    kodolt: Vec<u8>,
    frissit: bool,
    vagott: bool,
    taken_at_override: Option<&str>,
    idozona: &mut IdozonaGyorsitar<'_>,
) -> Vec<u8> {
    atvisz_belso(
        forras,
        kodolt,
        frissit,
        vagott,
        taken_at_override,
        idozona,
        false,
    )
}

fn icc_szegmens(jelolo: u8, szegmens: &[u8]) -> bool {
    jelolo == 0xE2 && szegmens.get(4..16) == Some(b"ICC_PROFILE\0")
}

/// Az első ICC-rész fejléce szerint RGB-képhez való-e a profil. A kimenet mindig RGB: a szürke
/// vagy CMYK profil elszínezné.
fn rgb_szinprofil(szegmensek: &[(u8, &[u8])]) -> bool {
    szegmensek.iter().any(|(m, s)| {
        icc_szegmens(*m, s) && s.get(16) == Some(&1) && s.get(34..38) == Some(b"RGB ")
    })
}

fn atvisz_belso(
    forras: &Path,
    kodolt: Vec<u8>,
    frissit: bool,
    vagott: bool,
    taken_at_override: Option<&str>,
    idozona: &mut IdozonaGyorsitar<'_>,
    icc_vel: bool,
) -> Vec<u8> {
    let Ok(forras_bajt) = std::fs::read(forras) else {
        return kodolt;
    };
    if !kodolt.starts_with(b"\xff\xd8") || !forras_bajt.starts_with(b"\xff\xd8") {
        return kodolt;
    }
    let forras_szegmensek = szegmensek(&forras_bajt);
    let icc_vel = icc_vel && rgb_szinprofil(&forras_szegmensek);
    let mut kimenet_szegmensek: Vec<Vec<u8>> = forras_szegmensek
        .into_iter()
        .filter(|(m, s)| *m == 0xE1 || *m == 0xED || (icc_vel && icc_szegmens(*m, s)))
        .map(|(_, s)| s.to_vec())
        .collect();

    if !frissit {
        let exif_i = elso_szegmens(&kimenet_szegmensek, EXIF_ID);
        if let Some(i) = exif_i {
            kimenet_szegmensek[i] = tajolas_egre(&kimenet_szegmensek[i]);
        }
        return beszur(kodolt, &kimenet_szegmensek);
    }

    // Csak az újrakódoló export cseréli a bélyegképet: az importált másolat blokkjai érintetlenek.
    let mut kimenet_szegmensek = belyeg_szures::photoshop_belyegkep_nelkul(kimenet_szegmensek);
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

    for i in (0..kimenet_szegmensek.len()).rev() {
        if Some(i) == exif_i || !app1_e(&kimenet_szegmensek[i], EXIF_ID) {
            continue;
        }
        match tiff::tajolas_egre_biztonsagos(&kimenet_szegmensek[i], vagott) {
            Some(uj) => kimenet_szegmensek[i] = uj,
            None if vagott => kimenet_szegmensek[i].clear(),
            None => {}
        }
    }

    let exif_eredmeny = exif_uj(ExifBemenet {
        szegmens: exif_i.map(|i| kimenet_szegmensek[i].as_slice()),
        meret,
        forras_meret,
        kicsi: kicsi.as_ref(),
        most: (most, elt),
        ido: ido.zip(ido_elt),
        taken_at_override,
        vagott,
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
                kimenet_szegmensek[i] = if vagott {
                    // ha a régi bélyegkép nem törölhető biztosan, az egész szegmens kimarad
                    tiff::tajolas_egre_biztonsagos(&kimenet_szegmensek[i], true).unwrap_or_default()
                } else {
                    tajolas_egre(&kimenet_szegmensek[i])
                };
            }
        }
    }

    let kimenet_szegmensek =
        belyeg_szures::xmp_szegmensek_belyegkep_nelkul(kimenet_szegmensek, vagott);

    beszur(kodolt, &kimenet_szegmensek)
}

fn app1_e(szegmens: &[u8], azonosito: &[u8]) -> bool {
    szegmens.get(1) == Some(&0xE1) && szegmens.get(4..).is_some_and(|t| t.starts_with(azonosito))
}

fn elso_szegmens(szegmensek: &[Vec<u8>], azonosito: &[u8]) -> Option<usize> {
    szegmensek.iter().position(|s| app1_e(s, azonosito))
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

// Próbákban: hányszor kérdezte ez a szál az időzónát (a felület szála nem olvashat lemezt, #912).
#[cfg(test)]
std::thread_local! {
    pub(crate) static IDOZONA_OLVASASOK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A helyi eltérés az UTC-től, a rendszer időzóna-állományából.
pub(crate) fn helyi_eltolas(unix_mp: i64) -> i64 {
    #[cfg(test)]
    IDOZONA_OLVASASOK.with(|db| db.set(db.get() + 1));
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
    let blokk_hossz = |sz: [usize; 6], idoszelesseg: usize| -> Option<usize> {
        sz[3]
            .checked_mul(idoszelesseg)?
            .checked_add(sz[3])?
            .checked_add(sz[4].checked_mul(6)?)?
            .checked_add(sz[5])?
            .checked_add(sz[2].checked_mul(idoszelesseg + 4)?)?
            .checked_add(sz[1])?
            .checked_add(sz[0])
    };
    let elso = szamlalok(0)?;
    let v1_meret = blokk_hossz(elso, 4)?;
    let (kezdet, sz) = if adat.get(4).is_some_and(|v| *v >= b'2') {
        let kezdet = 44usize.checked_add(v1_meret)?;
        if adat.get(kezdet..kezdet + 4)? != b"TZif" {
            return None;
        }
        (kezdet, szamlalok(kezdet)?)
    } else {
        (0, elso)
    };
    let szelesseg = if kezdet == 0 { 4 } else { 8 };
    let valt = kezdet + 44;
    let indexek = valt + sz[3].checked_mul(szelesseg)?;
    let tipusok = indexek + sz[3];
    let mut tipus = 0;
    let mut utolso_ido: Option<i64> = None;
    for i in 0..sz[3] {
        let nyers = adat.get(valt + i * szelesseg..valt + (i + 1) * szelesseg)?;
        let ido = nyers.iter().fold(0i64, |v, b| (v << 8) | i64::from(*b));
        let ido = (ido << (64 - 8 * szelesseg)) >> (64 - 8 * szelesseg);
        utolso_ido = Some(ido);
        if ido <= unix_mp {
            tipus = usize::from(*adat.get(indexek + i)?);
        }
    }
    if kezdet > 0 && utolso_ido.is_none_or(|utolso| unix_mp > utolso) {
        if let Some(zaro_veg) = kezdet.checked_add(44)?.checked_add(blokk_hossz(sz, 8)?) {
            if let Some(farok) = adat.get(zaro_veg..) {
                if let Some(sor_bajt) = farok.strip_prefix(b"\n") {
                    let sor_veg = sor_bajt
                        .iter()
                        .position(|&b| b == b'\n')
                        .unwrap_or(sor_bajt.len());
                    if let Ok(sor) = std::str::from_utf8(&sor_bajt[..sor_veg]) {
                        if let Some(elt) = posix_tz_eltolas(sor.trim(), unix_mp) {
                            return Some(elt);
                        }
                    }
                }
            }
        }
    }
    let hely = tipusok + tipus.checked_mul(6).filter(|_| tipus < sz[4])?;
    Some(i64::from(i32::from_be_bytes(
        adat.get(hely..hely + 4)?.try_into().ok()?,
    )))
}

#[derive(Clone, Copy)]
enum PosixSzabaly {
    JulianusEgy(i64),                                  // Jn: 1..=365, szökőnap nélkül
    JulianusNulla(i64),                                // n: 0..=365, szökőnappal
    HonapHetNap { honap: u8, het: u8, het_napja: u8 }, // Mm.w.d
}

fn posix_tz_eltolas(sor: &str, unix_mp: i64) -> Option<i64> {
    if sor.is_empty() {
        return None;
    }
    let r = posix_nev(sor)?;
    let (std_elt, r) = posix_ido_eltolas(r, true)?;
    if r.is_empty() {
        return Some(std_elt);
    }
    let r = posix_nev(r)?;
    let (dst_elt, r) = if r.starts_with(',') {
        (std_elt + 3_600, r)
    } else {
        posix_ido_eltolas(r, true)?
    };
    let r = r.strip_prefix(',')?;
    let (kezd_szabaly, kezd_ido, r) = posix_szabaly_es_ido(r)?;
    let r = r.strip_prefix(',')?;
    let (veg_szabaly, veg_ido, r) = posix_szabaly_es_ido(r)?;
    if !r.is_empty() {
        return None;
    }
    let (ev, _, _) = crate::oldalsav::naptar_datum(unix_mp)?;
    let mut atmenetek = [
        (posix_utc(ev - 1, kezd_szabaly, kezd_ido, std_elt)?, dst_elt),
        (posix_utc(ev - 1, veg_szabaly, veg_ido, dst_elt)?, std_elt),
        (posix_utc(ev, kezd_szabaly, kezd_ido, std_elt)?, dst_elt),
        (posix_utc(ev, veg_szabaly, veg_ido, dst_elt)?, std_elt),
        (posix_utc(ev + 1, kezd_szabaly, kezd_ido, std_elt)?, dst_elt),
        (posix_utc(ev + 1, veg_szabaly, veg_ido, dst_elt)?, std_elt),
    ];
    atmenetek.sort_by_key(|a| a.0);
    atmenetek
        .into_iter()
        .rfind(|(t, _)| *t <= unix_mp)
        .map(|(_, elt)| elt)
}

fn posix_nev(s: &str) -> Option<&str> {
    if let Some(belso) = s.strip_prefix('<') {
        let veg = belso.find('>')?;
        return (veg >= 1).then_some(&belso[veg + 1..]);
    }
    let veg = s
        .bytes()
        .position(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b',' | b'<' | b'>'))
        .unwrap_or(s.len());
    (veg >= 3).then_some(&s[veg..])
}

fn posix_szam(s: &str, max_jegy: usize) -> Option<(i64, &str)> {
    let db = s
        .bytes()
        .take(max_jegy)
        .take_while(u8::is_ascii_digit)
        .count();
    (db > 0).then(|| s[..db].parse().ok().map(|v| (v, &s[db..])))?
}

fn posix_ido_eltolas(s: &str, forditott: bool) -> Option<(i64, &str)> {
    let (elojel, s) = match s.as_bytes().first() {
        Some(b'+') => (1i64, &s[1..]),
        Some(b'-') => (-1i64, &s[1..]),
        _ => (1i64, s),
    };
    let (ora, mut r) = posix_szam(s, 3)?;
    let (mut perc, mut mp) = (0i64, 0i64);
    if let Some(utana) = r.strip_prefix(':') {
        (perc, r) = posix_szam(utana, 2)?;
        if !(0..60).contains(&perc) {
            return None;
        }
        if let Some(utana) = r.strip_prefix(':') {
            (mp, r) = posix_szam(utana, 2)?;
            if !(0..60).contains(&mp) {
                return None;
            }
        }
    }
    let ossz = elojel * (ora * 3_600 + perc * 60 + mp);
    Some((if forditott { -ossz } else { ossz }, r))
}

fn posix_szabaly_es_ido(s: &str) -> Option<(PosixSzabaly, i64, &str)> {
    let (szabaly, r) = if let Some(utana) = s.strip_prefix('J') {
        let (n, r) = posix_szam(utana, 3)?;
        (
            (1..=365)
                .contains(&n)
                .then_some(PosixSzabaly::JulianusEgy(n))?,
            r,
        )
    } else if let Some(utana) = s.strip_prefix('M') {
        let (ho, r) = posix_szam(utana, 2)?;
        let (het, r) = posix_szam(r.strip_prefix('.')?, 1)?;
        let (nap, r) = posix_szam(r.strip_prefix('.')?, 1)?;
        if !(1..=12).contains(&ho) || !(1..=5).contains(&het) || !(0..=6).contains(&nap) {
            return None;
        }
        (
            PosixSzabaly::HonapHetNap {
                honap: ho as u8,
                het: het as u8,
                het_napja: nap as u8,
            },
            r,
        )
    } else {
        let (n, r) = posix_szam(s, 3)?;
        (
            (0..=365)
                .contains(&n)
                .then_some(PosixSzabaly::JulianusNulla(n))?,
            r,
        )
    };
    let (ido, r) = if let Some(utana) = r.strip_prefix('/') {
        posix_ido_eltolas(utana, false)?
    } else {
        (7_200, r)
    };
    Some((szabaly, ido, r))
}

fn napok_1970_ota(ev: i64, ho: u8, nap: u8) -> i64 {
    let y = ev - i64::from(ho <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (i64::from(ho) + if ho > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(nap) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn szokoev(ev: i64) -> bool {
    ev % 4 == 0 && (ev % 100 != 0 || ev % 400 == 0)
}

fn posix_utc(ev: i64, szabaly: PosixSzabaly, faliora_mp: i64, elotte_eltolas: i64) -> Option<i64> {
    let napok = match szabaly {
        PosixSzabaly::JulianusEgy(n) => {
            napok_1970_ota(ev, 1, 1) + n - 1 + i64::from(szokoev(ev) && n >= 60)
        }
        PosixSzabaly::JulianusNulla(n) => napok_1970_ota(ev, 1, 1) + n,
        PosixSzabaly::HonapHetNap {
            honap,
            het,
            het_napja,
        } => {
            let hossz = match honap {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31i64,
                4 | 6 | 9 | 11 => 30,
                2 if szokoev(ev) => 29,
                2 => 28,
                _ => return None,
            };
            let elseje = napok_1970_ota(ev, honap, 1);
            let elseje_hetnap = (elseje + 4).rem_euclid(7);
            let elso = 1 + (i64::from(het_napja) - elseje_hetnap).rem_euclid(7);
            let nap = if het == 5 {
                let utolso_hetnap = (elseje_hetnap + hossz - 1).rem_euclid(7);
                hossz - (utolso_hetnap - i64::from(het_napja)).rem_euclid(7)
            } else {
                let jelolt = elso + (i64::from(het) - 1) * 7;
                if jelolt > hossz {
                    jelolt - 7
                } else {
                    jelolt
                }
            };
            napok_1970_ota(ev, honap, nap as u8)
        }
    };
    Some(napok * 86_400 + faliora_mp - elotte_eltolas)
}

/// Az XMP dátuma az export idejére és az `exif:` mezők szűrése.
#[cfg(test)]
pub(super) fn frissitett_xmp(csomag: &[u8], most: &str) -> Option<Vec<u8>> {
    xmp::frissitett_xmp(csomag, most)
}
