//! Az exportált JPEG adatai (#603), a PicasaPy szerint: a forrás APP1 és
//! APP13 blokkjai átkerülnek, a tájolás 1, a forrás bélyegképe nem megy
//! át, az XMP dátuma az export ideje. Következő: mezőfrissítés, létrehozás.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const EXIF_ID: &[u8] = b"Exif\0\0";
const XMP_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// A kódolt JPEG a forrás adataival; nem JPEG forrásnál változatlan.
/// Az export és a másolat mentése is ezt hívja (#603, #601).
pub(crate) fn atvisz(forras: &Path, kodolt: Vec<u8>) -> Vec<u8> {
    let Ok(forras_bajt) = std::fs::read(forras) else {
        return kodolt;
    };
    if !kodolt.starts_with(b"\xff\xd8") || !forras_bajt.starts_with(b"\xff\xd8") {
        return kodolt;
    }
    let most = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let most_xmp = datum_szoveg(most, helyi_eltolas(most));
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
        if !exif_kesz && szegmens[4..].starts_with(EXIF_ID) {
            *szegmens = tajolas_egre(szegmens);
            exif_kesz = true;
        } else if !xmp_kesz && szegmens[4..].starts_with(XMP_ID) {
            if let Some(uj) = frissitett_xmp(&szegmens[4 + XMP_ID.len()..], &most_xmp)
                .and_then(|csomag| app1(XMP_ID, &csomag))
            {
                *szegmens = uj;
            }
            xmp_kesz = true;
        }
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
fn datum_szoveg(unix_mp: i64, eltolas_mp: i64) -> String {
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
fn helyi_eltolas(unix_mp: i64) -> i64 {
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
    let valtasok = kezdet + 44;
    let indexek = valtasok + sz[3] * szelesseg;
    let tipusok = indexek + sz[3];
    let mut tipus = 0;
    for i in 0..sz[3] {
        let nyers = adat.get(valtasok + i * szelesseg..valtasok + (i + 1) * szelesseg)?;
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
                let kezdet = keres + hely + minta.len();
                let veg = szoveg[kezdet..].find(idezo)? + kezdet;
                szoveg.replace_range(kezdet..veg, most);
                keres = kezdet + most.len();
                kesz = true;
            }
        }
        let nyit = format!("<{elotag}:ModifyDate>");
        let zar = format!("</{elotag}:ModifyDate>");
        let mut keres = 0;
        while let Some(hely) = szoveg[keres..].find(&nyit) {
            let kezdet = keres + hely + nyit.len();
            let veg = szoveg[kezdet..].find(&zar)? + kezdet;
            szoveg.replace_range(kezdet..veg, most);
            keres = kezdet + most.len();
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
