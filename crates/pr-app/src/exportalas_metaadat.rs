//! Az exportált JPEG adatai (#603), a PicasaPy szerint: a forrás APP1 és
//! APP13 blokkjai átkerülnek, a tájolás 1, a forrás bélyegképe nem megy
//! át, az EXIF mezői frissülnek, a hiányzó EXIF és XMP létrejön, az XMP
//! dátuma az export ideje. Következő: bélyegkép, Interop, exif: szűrés.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const EXIF_ID: &[u8] = b"Exif\0\0";
const XMP_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// A kódolt JPEG a forrás adataival; nem JPEG forrásnál változatlan.
pub(super) fn atvisz(forras: &Path, kodolt: Vec<u8>) -> Vec<u8> {
    let Ok(forras_bajt) = std::fs::read(forras) else {
        return kodolt;
    };
    if !kodolt.starts_with(b"\xff\xd8") || !forras_bajt.starts_with(b"\xff\xd8") {
        return kodolt;
    }
    let most = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let eltolas = helyi_eltolas(most);
    let most_xmp = datum_szoveg(most, eltolas);
    let fajl_ido = std::fs::metadata(forras)
        .and_then(|a| a.modified())
        .ok()
        .and_then(|i| i.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_secs()).ok());
    let meret = kep_meret(&kodolt);
    let mut szegmensek: Vec<Vec<u8>> = szegmensek(&forras_bajt)
        .into_iter()
        .filter(|(m, _)| *m == 0xE1 || *m == 0xED)
        .map(|(_, s)| s.to_vec())
        .collect();
    let van = |id: &[u8], lista: &[Vec<u8>]| {
        lista
            .iter()
            .position(|s| s[1] == 0xE1 && s[4..].starts_with(id))
    };
    let (exif_i, xmp_i) = (van(EXIF_ID, &szegmensek), van(XMP_ID, &szegmensek));
    if let Some(i) = exif_i {
        szegmensek[i] = frissitett_exif(Some(&szegmensek[i]), meret, most, eltolas, fajl_ido)
            .unwrap_or_else(|| tajolas_egre(&szegmensek[i]));
    }
    if let Some(i) = xmp_i {
        if let Some(uj) = frissitett_xmp(&szegmensek[i][4 + XMP_ID.len()..], &most_xmp)
            .and_then(|csomag| app1(XMP_ID, &csomag))
        {
            szegmensek[i] = uj;
        }
    }
    if exif_i.is_none() {
        if let Some(uj) = frissitett_exif(None, meret, most, eltolas, fajl_ido) {
            szegmensek.insert(0, uj);
        }
    }
    if xmp_i.is_none() {
        let eredeti = fajl_ido.map(|i| datum_szoveg(i, helyi_eltolas(i)));
        let csomag = uj_xmp(&most_xmp, eredeti, exif_i.is_none());
        if let Some(uj) = app1(XMP_ID, csomag.as_bytes()) {
            let hely = van(EXIF_ID, &szegmensek).map_or(0, |i| i + 1);
            szegmensek.insert(hely, uj);
        }
    }
    beszur(kodolt, &szegmensek)
}

fn kep_meret(adat: &[u8]) -> Option<(u32, u32)> {
    const SOF: [u8; 13] = [
        0xC0, 0xC1, 0xC2, 0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF,
    ];
    szegmensek(adat).into_iter().find_map(|(m, s)| {
        if SOF.contains(&m) && s.len() >= 9 {
            let mag = u32::from(u16::from_be_bytes([s[5], s[6]]));
            let szel = u32::from(u16::from_be_bytes([s[7], s[8]]));
            (szel > 0 && mag > 0).then_some((szel, mag))
        } else {
            None
        }
    })
}

fn exif_datum(unix_mp: i64, eltolas_mp: i64) -> String {
    let helyi = unix_mp + eltolas_mp;
    let (ev, ho, nap) = crate::oldalsav::naptar_datum(helyi).unwrap_or((1970, 1, 1));
    let mp = helyi.rem_euclid(86_400);
    format!(
        "{ev:04}:{ho:02}:{nap:02} {:02}:{:02}:{:02}",
        mp / 3600,
        mp % 3600 / 60,
        mp % 60
    )
}

/// Új XMP: metaadat nélküli forrásnál a mért csomag, EXIF-esnél csak a
/// módosítás dátuma, a PicasaPy szerint.
fn uj_xmp(most: &str, eredeti: Option<String>, teljes: bool) -> String {
    let ter = if teljes {
        let eredeti = eredeti.map_or(String::new(), |i| {
            format!("\n    exif:DateTimeOriginal=\"{i}\"")
        });
        format!("\n    xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n    xmlns:exif=\"http://ns.adobe.com/exif/1.0/\"\n    xmp:ModifyDate=\"{most}\"{eredeti}>\n   <dc:creator><rdf:Seq><rdf:li>PicasaPy</rdf:li></rdf:Seq></dc:creator>\n  </rdf:Description>")
    } else {
        format!("\n    xmp:ModifyDate=\"{most}\"/>")
    };
    format!("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\"\n    xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"{ter}\n </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>")
}

/// A SOI utáni szegmensek `(marker, nyers bájtok)` párjai az SOS-ig.
pub(super) fn szegmensek(adat: &[u8]) -> Vec<(u8, &[u8])> {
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

struct Valtozas {
    tag: u16,
    tipus: u16,
    ertek: Vec<u8>,
    mod_: u8,
}
struct Bejegyzes {
    tag: u16,
    tipus: u16,
    darab: u32,
    ertek: Vec<u8>,
    hely: usize,
}
fn tipus_meret(tipus: u16) -> Option<usize> {
    [1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8]
        .get(usize::from(tipus.checked_sub(1)?))
        .copied()
}
fn szam(buf: &[u8], hely: usize, szelesseg: usize, kicsi: bool) -> Option<u32> {
    let b = buf.get(hely..hely + szelesseg)?;
    let mut ertek = 0u32;
    for i in 0..szelesseg {
        ertek |= u32::from(b[if kicsi { i } else { szelesseg - 1 - i }]) << (8 * i);
    }
    Some(ertek)
}
fn ir_szam(buf: &mut [u8], hely: usize, ertek: u32, szelesseg: usize, kicsi: bool) {
    for i in 0..szelesseg {
        buf[hely + if kicsi { i } else { szelesseg - 1 - i }] = (ertek >> (8 * i)) as u8;
    }
}
fn ifd_olvas(buf: &[u8], kezdet: usize, kicsi: bool) -> Option<(Vec<Bejegyzes>, u32)> {
    if kezdet < 8 {
        return None;
    }
    let darab = usize::try_from(szam(buf, kezdet, 2, kicsi)?).ok()?;
    let kovetkezo = szam(
        buf,
        kezdet.checked_add(2 + darab.checked_mul(12)?)?,
        4,
        kicsi,
    )?;
    let mut ki = Vec::new();
    for i in 0..darab {
        let hely = kezdet + 2 + i * 12;
        let (tag, tipus, db) = (
            szam(buf, hely, 2, kicsi)? as u16,
            szam(buf, hely + 2, 2, kicsi)? as u16,
            szam(buf, hely + 4, 4, kicsi)?,
        );
        let hossz = tipus_meret(tipus)?.checked_mul(usize::try_from(db).ok()?)?;
        let ertek_hely = if hossz <= 4 {
            hely + 8
        } else {
            usize::try_from(szam(buf, hely + 8, 4, kicsi)?).ok()?
        };
        if ertek_hely < 8 && hossz > 4 {
            return None;
        }
        ki.push(Bejegyzes {
            tag,
            tipus,
            darab: db,
            ertek: buf
                .get(ertek_hely..ertek_hely.checked_add(hossz)?)?
                .to_vec(),
            hely: ertek_hely,
        });
    }
    Some((ki, kovetkezo))
}
/// A változások egy IFD-re: egyező típusnál helyben, egyébként bővített
/// másolat a blokk végén, az új hellyel. Hibánál `None`.
fn ifd_frissit(
    buf: &mut Vec<u8>,
    bejegyzesek: &[Bejegyzes],
    valtozasok: &[Valtozas],
    kovetkezo: u32,
    kicsi: bool,
) -> Option<Option<usize>> {
    let (mut ujak, mut helyben): (Vec<&Valtozas>, Vec<&Valtozas>) = (Vec::new(), Vec::new());
    for v in valtozasok {
        let meglevo: Vec<&Bejegyzes> = bejegyzesek.iter().filter(|b| b.tag == v.tag).collect();
        if (v.mod_ == 1 && !meglevo.is_empty()) || (v.mod_ == 2 && meglevo.is_empty()) {
            continue;
        }
        if !meglevo.is_empty()
            && meglevo
                .iter()
                .all(|b| b.tipus == v.tipus && b.ertek.len() == v.ertek.len())
        {
            for b in meglevo {
                buf[b.hely..b.hely + v.ertek.len()].copy_from_slice(&v.ertek);
            }
            helyben.push(v);
        } else {
            ujak.push(v);
        }
    }
    if ujak.is_empty() {
        return Some(None);
    }
    let mut lista: Vec<(u16, u16, u32, Vec<u8>)> = bejegyzesek
        .iter()
        .filter(|b| !ujak.iter().any(|v| v.tag == b.tag))
        .map(|b| {
            let ertek = helyben
                .iter()
                .find(|v| v.tag == b.tag)
                .map_or(&b.ertek, |v| &v.ertek);
            (b.tag, b.tipus, b.darab, ertek.clone())
        })
        .collect();
    for v in &ujak {
        let darab = u32::try_from(v.ertek.len() / tipus_meret(v.tipus)?).ok()?;
        lista.push((v.tag, v.tipus, darab, v.ertek.clone()));
    }
    lista.sort_by_key(|e| e.0);
    if buf.len() % 2 == 1 {
        buf.push(0);
    }
    let kezdet = buf.len();
    buf.resize(kezdet + 2 + lista.len() * 12 + 4, 0);
    ir_szam(buf, kezdet, lista.len() as u32, 2, kicsi);
    for (i, (tag, tipus, darab, ertek)) in lista.iter().enumerate() {
        let hely = kezdet + 2 + i * 12;
        ir_szam(buf, hely, u32::from(*tag), 2, kicsi);
        ir_szam(buf, hely + 2, u32::from(*tipus), 2, kicsi);
        ir_szam(buf, hely + 4, *darab, 4, kicsi);
        if ertek.len() <= 4 {
            buf[hely + 8..hely + 8 + ertek.len()].copy_from_slice(ertek);
        } else {
            if buf.len() % 2 == 1 {
                buf.push(0);
            }
            let uj_hely = u32::try_from(buf.len()).ok()?;
            ir_szam(buf, hely + 8, uj_hely, 4, kicsi);
            buf.extend_from_slice(ertek);
        }
    }
    ir_szam(buf, kezdet + 2 + lista.len() * 12, kovetkezo, 4, kicsi);
    Some(Some(kezdet))
}
/// Frissített vagy új EXIF a PicasaPy mezői szerint; hibánál `None`.
fn frissitett_exif(
    szegmens: Option<&[u8]>,
    meret: Option<(u32, u32)>,
    most: i64,
    eltolas: i64,
    fajl_ido: Option<i64>,
) -> Option<Vec<u8>> {
    let mut buf: Vec<u8> = match szegmens {
        Some(s) => s[4 + EXIF_ID.len()..].to_vec(),
        None => b"II*\0\x08\0\0\0\0\0\0\0\0\0".to_vec(),
    };
    let kicsi = match buf.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return None,
    };
    let ifd0_hely = usize::try_from(szam(&buf, 4, 4, kicsi)?).ok()?;
    let (ifd0, _) = ifd_olvas(&buf, ifd0_hely, kicsi)?;
    let mutato = ifd0.iter().find(|b| b.tag == 0x8769);
    let (exif, exif_kov) = match mutato {
        Some(b) if b.tipus == 4 && b.darab == 1 => {
            let hely = usize::try_from(szam(&b.ertek, 0, 4, kicsi)?).ok()?;
            ifd_olvas(&buf, hely, kicsi)?
        }
        Some(_) => return None,
        None => (Vec::new(), 0),
    };
    let szoveg = |s: &str| [s.as_bytes(), b"\0"].concat();
    let nev = szoveg("PicasaPy");
    let szam_ertek = |ertek: u32, tipus: u16| {
        let mut b = vec![0; tipus_meret(tipus).unwrap_or(4)];
        let hossz = b.len();
        ir_szam(&mut b, 0, ertek, hossz, kicsi);
        b
    };
    let mut exif_valtozas = vec![Valtozas {
        tag: 0x9000,
        tipus: 7,
        ertek: b"0220".to_vec(),
        mod_: 1,
    }];
    if let Some((szel, mag)) = meret {
        for (tag, oldal) in [(0xA002, szel), (0xA003, mag)] {
            let tipus = if oldal <= 0xFFFF { 3 } else { 4 };
            exif_valtozas.push(Valtozas {
                tag,
                tipus,
                ertek: szam_ertek(oldal, tipus),
                mod_: 0,
            });
        }
    }
    if let Some(ido) = fajl_ido {
        exif_valtozas.push(Valtozas {
            tag: 0x9003,
            tipus: 2,
            ertek: szoveg(&exif_datum(ido, helyi_eltolas(ido))),
            mod_: 1,
        });
    }
    let exif_uj_hely = ifd_frissit(&mut buf, &exif, &exif_valtozas, exif_kov, kicsi)?;
    let mut ifd0_valtozas = vec![
        Valtozas {
            tag: 0x0131,
            tipus: 2,
            ertek: nev.clone(),
            mod_: 1,
        },
        Valtozas {
            tag: 0x013B,
            tipus: 2,
            ertek: nev,
            mod_: 1,
        },
        Valtozas {
            tag: 0x0132,
            tipus: 2,
            ertek: szoveg(&exif_datum(most, eltolas)),
            mod_: 0,
        },
        Valtozas {
            tag: 0x0112,
            tipus: 3,
            ertek: szam_ertek(1, 3),
            mod_: 2,
        },
    ];
    if let Some(hely) = exif_uj_hely {
        let ertek = szam_ertek(u32::try_from(hely).ok()?, 4);
        match mutato {
            Some(b) => buf[b.hely..b.hely + 4].copy_from_slice(&ertek),
            None => ifd0_valtozas.push(Valtozas {
                tag: 0x8769,
                tipus: 4,
                ertek,
                mod_: 0,
            }),
        }
    }
    match ifd_frissit(&mut buf, &ifd0, &ifd0_valtozas, 0, kicsi)? {
        Some(hely) => ir_szam(&mut buf, 4, u32::try_from(hely).ok()?, 4, kicsi),
        None => {
            let lanc_vege = ifd0_hely + 2 + ifd0.len() * 12;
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
