//! Az exportált JPEG adatai (#603), a PicasaPy szerint: a forrás APP1 és
//! APP13 blokkjai átkerülnek, a tájolás 1, a forrás bélyegképe nem megy
//! át, az EXIF mezői frissülnek, a hiányzó EXIF létrejön, az XMP dátuma az export ideje.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const EXIF_ID: &[u8] = b"Exif\0\0";
const XMP_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// A kódolt JPEG a forrás adataival; a mezőfrissítés csak exportnál fut.
pub(super) fn atvisz(forras: &Path, kodolt: Vec<u8>, frissit: bool) -> Vec<u8> {
    let Ok(forras_bajt) = std::fs::read(forras) else {
        return kodolt;
    };
    if !kodolt.starts_with(b"\xff\xd8") || !forras_bajt.starts_with(b"\xff\xd8") {
        return kodolt;
    }
    let most = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let elt = helyi_eltolas(most);
    let most_xmp = datum_szoveg(most, elt);
    let ido = std::fs::metadata(forras).and_then(|a| a.modified()).ok();
    let ido = ido
        .and_then(|i| i.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64);
    let olvaso =
        image::ImageReader::with_format(std::io::Cursor::new(&kodolt), image::ImageFormat::Jpeg);
    let m = olvaso.into_dimensions().ok();
    let mut szegmensek: Vec<Vec<u8>> = szegmensek(&forras_bajt)
        .into_iter()
        .filter(|(m, _)| *m == 0xE1 || *m == 0xED)
        .map(|(_, s)| s.to_vec())
        .collect();
    let (mut exif_kesz, mut xmp_kesz) = (false, false);
    for szegmens in &mut szegmensek {
        if szegmens[1] != 0xE1 {
            continue;
        }
        if !exif_kesz && szegmens.get(4..).is_some_and(|t| t.starts_with(EXIF_ID)) {
            *szegmens = if frissit {
                exif_uj(Some(szegmens), m, most, elt, ido).unwrap_or_else(|| tajolas_egre(szegmens))
            } else {
                tajolas_egre(szegmens)
            };
            exif_kesz = true;
        } else if !xmp_kesz && szegmens.get(4..).is_some_and(|t| t.starts_with(XMP_ID)) {
            if let Some(uj) = frissitett_xmp(&szegmens[4 + XMP_ID.len()..], &most_xmp)
                .and_then(|csomag| app1(XMP_ID, &csomag))
            {
                *szegmens = uj;
            }
            xmp_kesz = true;
        }
    }
    if frissit && !exif_kesz {
        szegmensek
            .splice(0..0, exif_uj(None, m, most, elt, ido))
            .for_each(drop);
    }
    beszur(kodolt, &szegmensek)
}

/// A SOI utáni szegmensek `(marker, nyers bájtok)` párjai az SOS-ig.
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
    let hossz = 2 + azonosito.len() + torzs.len();
    let mut ki = vec![0xFF, 0xE1];
    ki.extend_from_slice(&u16::try_from(hossz).ok()?.to_be_bytes());
    ki.extend_from_slice(&[azonosito, torzs].concat());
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
        let parancs = format!("[TimeZoneInfo]::Local.GetUtcOffset([DateTimeOffset]::FromUnixTimeSeconds({unix_mp})).TotalSeconds");
        let mut folyamat = std::process::Command::new("powershell.exe");
        folyamat.args(["-NoProfile", "-Command", &parancs]);
        std::os::windows::process::CommandExt::creation_flags(&mut folyamat, 0x0800_0000);
        let ki = folyamat
            .output()
            .map(|k| String::from_utf8_lossy(&k.stdout).into_owned());
        let ertek = ki.unwrap_or_default().trim().parse::<f64>().ok();
        if let Some(ertek) = ertek {
            return ertek as i64;
        }
    }
    std::fs::read("/etc/localtime")
        .ok()
        .and_then(|adat| tzif_eltolas(&adat, unix_mp))
        .unwrap_or(0)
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

/// Az IFD0 tájolása 1-re és az IFD-lánc elvágva, ahogy a PicasaPy: a
/// forrás bélyegképe nem megy át. Hibánál a blokk változatlan.
fn tajolas_egre(szegmens: &[u8]) -> Vec<u8> {
    let torzs = &szegmens[4 + EXIF_ID.len()..];
    let kicsi = match torzs.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return szegmens.to_vec(),
    };
    let szam = |buf: &[u8], hely: usize, szelesseg: usize| -> Option<u32> {
        let bajtok = buf.get(hely..hely + szelesseg)?;
        let mut ertek = 0u32;
        for i in 0..szelesseg {
            let index = if kicsi { i } else { szelesseg - 1 - i };
            ertek |= u32::from(bajtok[index]) << (8 * i);
        }
        Some(ertek)
    };
    let ifd_tajolas = |buf: &[u8], eltolas: u32| -> Option<(Vec<usize>, usize)> {
        let kezdet = usize::try_from(eltolas).ok().filter(|k| *k >= 8)?;
        let darab = usize::try_from(szam(buf, kezdet, 2)?).ok()?;
        let mut helyek = Vec::new();
        for i in 0..darab {
            let hely = kezdet + 2 + i * 12;
            if szam(buf, hely, 2)? == 0x0112 {
                if szam(buf, hely + 2, 2)? != 3 || szam(buf, hely + 4, 4)? < 1 {
                    return None;
                }
                helyek.push(hely + 8);
            }
        }
        let lanc_vege = kezdet + 2 + darab * 12;
        szam(buf, lanc_vege, 4)?;
        Some((helyek, lanc_vege))
    };
    let Some((helyek, lanc_vege)) = szam(torzs, 4, 4).and_then(|o| ifd_tajolas(torzs, o)) else {
        return szegmens.to_vec();
    };
    let mut ki = szegmens.to_vec();
    for hely in helyek {
        let hely = 4 + EXIF_ID.len() + hely;
        ki[hely] = u8::from(kicsi);
        ki[hely + 1] = u8::from(!kicsi);
    }
    ki[4 + EXIF_ID.len() + lanc_vege..4 + EXIF_ID.len() + lanc_vege + 4].fill(0);
    ki
}

// Vált: tag, típus, érték, mód; Bej: tag, típus, darab, hossz, érték helye, mező helye
struct Valt(u16, u16, Vec<u8>, u8);
struct Bej(u16, u16, u32, usize, usize, usize);
fn tmeret(tipus: u16) -> Option<usize> {
    [1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8]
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
    let kov = szam(buf, kezd.checked_add(2 + darab.checked_mul(12)?)?, 4, k)?;
    let mut ki = Vec::new();
    for i in 0..darab {
        let hely = kezd + 2 + i * 12;
        let tag = szam(buf, hely, 2, k)? as u16;
        let tipus = szam(buf, hely + 2, 2, k)? as u16;
        let db = szam(buf, hely + 4, 4, k)?;
        let hossz = tmeret(tipus).map_or(4, |m| m.saturating_mul(db as usize));
        let mut eh = hely + 8;
        if hossz > 4 {
            eh = szam(buf, hely + 8, 4, k)? as usize;
        }
        if eh < 8 || buf.get(eh..eh.saturating_add(hossz)).is_none() {
            eh = hely + 8;
        }
        ki.push(Bej(
            tag,
            tipus,
            db,
            if eh == hely + 8 { hossz.min(4) } else { hossz },
            eh,
            hely,
        ));
    }
    Some((ki, kov))
}
fn ifd_frissit(
    buf: &mut Vec<u8>,
    regiek: &[Bej],
    valt: &[Valt],
    (kov, k, f): (u32, bool, &[(usize, usize, usize)]),
) -> Option<Option<usize>> {
    let szb = |b: &Bej| b.3 <= 4 || !f.iter().any(|f| f.2 != b.5 && b.4 < f.1 && f.0 < b.4 + b.3);
    let mut ujak: Vec<&Valt> = Vec::new();
    for v in valt {
        let meg: Vec<&Bej> = regiek.iter().filter(|b| b.0 == v.0).collect();
        if meg.len() > 1 {
            return None;
        } // kétszer szereplő tag: a forrás marad
        if (v.3 == 1 && !meg.is_empty()) || (v.3 == 2 && meg.is_empty()) {
            continue;
        }
        let hb = !meg.is_empty() && meg.iter().all(|b| (b.1, b.3) == (v.1, v.2.len()) && szb(b));
        if hb {
            for b in meg {
                buf[b.4..b.4 + v.2.len()].copy_from_slice(&v.2);
            }
        } else {
            ujak.push(v);
        }
    }
    if ujak.is_empty() {
        return Some(None);
    }
    let mut lista = Vec::new();
    for b in regiek {
        if !ujak.iter().any(|v| v.0 == b.0) {
            let e = if b.3 <= 4 {
                buf[b.4..b.4 + b.3].to_vec()
            } else {
                Vec::new()
            };
            lista.push((b.0, b.1, b.2, e, (b.3 > 4).then_some(b.4)));
        }
    }
    for v in &ujak {
        let db = (v.2.len() / tmeret(v.1).unwrap_or(1)) as u32;
        lista.push((v.0, v.1, db, v.2.clone(), None));
    }
    lista.sort_by_key(|e| e.0);
    buf.resize(buf.len() + buf.len() % 2, 0);
    let kezd = buf.len();
    buf.resize(kezd + 2 + lista.len() * 12 + 4, 0);
    ir_szam(buf, kezd, lista.len() as u32, 2, k);
    for (i, (tag, tipus, darab, ertek, regi)) in lista.iter().enumerate() {
        let hely = kezd + 2 + i * 12;
        ir_szam(buf, hely, u32::from(*tag), 2, k);
        ir_szam(buf, hely + 2, u32::from(*tipus), 2, k);
        ir_szam(buf, hely + 4, *darab, 4, k);
        if let Some(regi) = regi {
            ir_szam(buf, hely + 8, u32::try_from(*regi).ok()?, 4, k);
        } else if ertek.len() <= 4 {
            buf[hely + 8..hely + 8 + ertek.len()].copy_from_slice(ertek);
        } else {
            buf.resize(buf.len() + buf.len() % 2, 0);
            let uj = u32::try_from(buf.len()).ok()?;
            ir_szam(buf, hely + 8, uj, 4, k);
            buf.extend_from_slice(ertek);
        }
    }
    ir_szam(buf, kezd + 2 + lista.len() * 12, kov, 4, k);
    Some(Some(kezd))
}
fn exif_uj(
    sz: Option<&[u8]>,
    meret: Option<(u32, u32)>,
    most: i64,
    elt: i64,
    ido: Option<i64>,
) -> Option<Vec<u8>> {
    let mut buf = sz.map_or(b"II*\0\x08\0\0\0\0\0\0\0\0\0".to_vec(), |s| {
        s[10..].to_vec()
    });
    let k = match buf.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return None,
    };
    let ifd0_h = usize::try_from(szam(&buf, 4, 4, k)?).ok()?;
    let (ifd0, ifd1_h) = ifd_olvas(&buf, ifd0_h, k)?;
    let ifd1 = (ifd1_h >= 8)
        .then_some(ifd1_h as usize)
        .and_then(|h| ifd_olvas(&buf, h, k).map(|(e, _)| (h, e)));
    let mutato = ifd0.iter().find(|b| b.0 == 0x8769);
    let (exif_h, exif, exif_kov) = match mutato {
        Some(b) if b.1 == 4 && b.2 == 1 => {
            let hely = usize::try_from(szam(&buf, b.4, 4, k)?).ok()?;
            let (e, kov) = ifd_olvas(&buf, hely, k)?;
            (Some(hely), e, kov)
        }
        Some(_) => return None,
        None => (None, Vec::new(), 0),
    };
    let mut fogl = Vec::new();
    let mut add = |hely: Option<usize>, lista: &[Bej]| {
        if let Some(h) = hely {
            fogl.push((h, h + 2 + lista.len() * 12 + 4, usize::MAX));
        }
        for b in lista {
            if b.3 > 4 {
                fogl.push((b.4, b.4 + b.3, b.5));
            }
        }
    };
    add(Some(ifd0_h), &ifd0);
    add(exif_h, &exif);
    if let Some((h, e)) = &ifd1 {
        add(Some(*h), e);
    }
    if let Some((_, lista)) = &ifd1 {
        let mezo = |tag: u16| lista.iter().find(|b| b.0 == tag && b.1 == 4 && b.2 == 1);
        if let (Some(h), Some(l)) = (mezo(0x0201), mezo(0x0202)) {
            let kezd = szam(&buf, h.4, 4, k).unwrap_or(0) as usize;
            let meret = szam(&buf, l.4, 4, k).unwrap_or(0) as usize;
            let veg = kezd.saturating_add(meret);
            let fed = fogl.iter().any(|f| f.2 != h.5 && kezd < f.1 && f.0 < veg);
            if meret > 0 && kezd >= 8 && veg <= buf.len() && !fed {
                if veg == buf.len() {
                    buf.truncate(kezd);
                } else {
                    buf[kezd..veg].fill(0);
                }
            }
        }
    }
    let szoveg = |s: &str| [s.as_bytes(), b"\0"].concat();
    let datum =
        |i: i64, e: i64| szoveg(&datum_szoveg(i, e)[..19].replace('-', ":").replace('T', " "));
    let nev = szoveg("PicasaPy");
    let sz_e = |ertek: u32, tipus: u16| {
        let mut b = vec![0; tmeret(tipus).unwrap_or(4)];
        let hossz = b.len();
        ir_szam(&mut b, 0, ertek, hossz, k);
        b
    };
    let v = Valt;
    let mut exif_v = vec![v(0x9000, 7, b"0220".to_vec(), 1)];
    if let Some((szel, mag)) = meret {
        let tipus = |e: u32| if e > 65535 { 4 } else { 3 };
        exif_v.push(v(0xA002, tipus(szel), sz_e(szel, tipus(szel)), 0));
        exif_v.push(v(0xA003, tipus(mag), sz_e(mag, tipus(mag)), 0));
    }
    if let Some(ido) = ido {
        exif_v.push(v(0x9003, 2, datum(ido, helyi_eltolas(ido)), 1));
    }
    let uj_h = ifd_frissit(&mut buf, &exif, &exif_v, (exif_kov, k, &fogl))?;
    let mut ifd0_v = vec![
        v(0x0131, 2, nev.clone(), 1),
        v(0x013B, 2, nev, 1),
        v(0x0132, 2, datum(most, elt), 0),
        v(0x0112, 3, sz_e(1, 3), 2),
    ];
    if let Some(hely) = uj_h {
        ifd0_v.push(v(0x8769, 4, sz_e(hely as u32, 4), 0));
    }
    match ifd_frissit(&mut buf, &ifd0, &ifd0_v, (0, k, &fogl))? {
        Some(hely) => ir_szam(&mut buf, 4, hely as u32, 4, k),
        None => {
            let lanc_vege = ifd0_h + 2 + ifd0.len() * 12;
            buf[lanc_vege..lanc_vege + 4].fill(0);
        }
    }
    app1(EXIF_ID, &buf)
}

/// Az XMP dátuma az export idejére, minden alakban (`xmp:`/`xap:`,
/// idézőjel/aposztróf, mező/elem). Hiányos csomagnál `None`.
pub(super) fn frissitett_xmp(csomag: &[u8], most: &str) -> Option<Vec<u8>> {
    let mut szoveg = std::str::from_utf8(csomag).ok()?.to_owned();
    let kell = [
        "<x:xmpmeta",
        "</x:xmpmeta>",
        "<rdf:Description",
        "</rdf:RDF>",
    ];
    if !kell.iter().all(|s| szoveg.contains(s)) {
        return None;
    }
    let mut kesz = false;
    for elotag in ["xmp", "xap"] {
        for idezo in ['"', '\''] {
            let minta = format!("{elotag}:ModifyDate={idezo}");
            let mut keres = 0;
            while let Some(hely) = szoveg[keres..].find(&minta) {
                let kezd = keres + hely + minta.len();
                let veg = szoveg[kezd..].find(idezo)? + kezd;
                szoveg.replace_range(kezd..veg, most);
                keres = kezd + most.len();
                kesz = true;
            }
        }
        let nyit = format!("<{elotag}:ModifyDate>");
        let zar = format!("</{elotag}:ModifyDate>");
        let mut keres = 0;
        while let Some(hely) = szoveg[keres..].find(&nyit) {
            let kezd = keres + hely + nyit.len();
            let veg = szoveg[kezd..].find(&zar)? + kezd;
            szoveg.replace_range(kezd..veg, most);
            keres = kezd + most.len();
            kesz = true;
        }
    }
    if !kesz {
        let hely = szoveg.find("<rdf:Description")? + "<rdf:Description".len();
        let tag_vege = szoveg[hely..].find('>')? + hely;
        let nevter = [" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"", ""]
            [usize::from(szoveg[..tag_vege].contains("xmlns:xmp="))];
        szoveg.insert_str(hely, &format!("{nevter} xmp:ModifyDate=\"{most}\""));
    }
    Some(szoveg.into_bytes())
}
