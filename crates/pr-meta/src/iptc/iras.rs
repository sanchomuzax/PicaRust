//! Az IPTC képaláírás (2:120) írása JPEG-be, minden más bájt megőrzésével (#610).
//!
//! A PicasaPy `metadata/iptc_writer.py` `write_iptc_caption` függvényének megfelelője:
//! csak az APP13 (Photoshop 3.0 / 8BIM) blokk épül újra, a szöveg UTF-8-ként megy az
//! 1:90 jelölővel; üres szöveg törli a mezőt. Fájlt nem nyit.

const FOTOSHOP: &[u8] = b"Photoshop 3.0\0";
const EROFORRAS_JEL: &[u8] = b"8BIM";
const IPTC_EROFORRAS: u16 = 0x0404;
const MD5_EROFORRAS: u16 = 0x0425;
const APP13: u8 = 0xed;
const SOS: u8 = 0xda;
const KARAKTERKESZLET: (u8, u8) = (1, 90);
const CREATED_DATE: (u8, u8) = (2, 55);
const CREATED_TIME: (u8, u8) = (2, 60);
const FELIRAT: (u8, u8) = (2, 120);
const KULCSSZO: (u8, u8) = (2, 25);
const UTF8_JELOLO: &[u8] = b"\x1b%G";
/// Az IPTC 2:120 szabvány korlátja bájtban.
const FELIRAT_KORLAT: usize = 2000;
/// Egy APP13 szegmens legnagyobb erőforrás-törzse: 65535, a hosszmező és az azonosító nélkül.
const SZEGMENS_TORZS: usize = 65535 - 2 - FOTOSHOP.len();

/// Egy 8BIM erőforrás: azonosító, a név nyers bájtjai (hosszbájttal) és az adat.
struct Eroforras<'a> {
    kod: u16,
    nev: &'a [u8],
    adat: Vec<u8>,
}

/// A JPEG bájtjai a megadott képaláírással; üres szövegnél a mező törlődik.
/// `None`, ha a bemenet nem ép fejlécű JPEG (ilyenkor a hívó a `.picasa.ini`-be ír).
pub fn felirat_beirva(bajtok: &[u8], felirat: &str) -> Option<Vec<u8>> {
    if !bajtok.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let (szegmensek, sos) = fejlec_szegmensek(bajtok)?;
    let mut fotoshop = Vec::new();
    let mut payloadok = Vec::new();
    for (index, szegmens) in szegmensek.iter().enumerate() {
        let tartalom = bajtok.get(szegmens.kezdet + 4..szegmens.veg)?;
        if szegmens.jelolo == APP13 && tartalom.starts_with(FOTOSHOP) {
            fotoshop.push(index);
            payloadok.extend_from_slice(&tartalom[FOTOSHOP.len()..]);
        }
    }
    let (eroforrasok, maradek) = eroforrasok(&payloadok);
    let uj = adatmezokkel(eroforrasok, vagott(felirat));
    let app13 = app13_sorositva(&uj, maradek)?;

    let mut ki = bajtok.get(..2)?.to_vec();
    let mut beszurva = false;
    for (index, szegmens) in szegmensek.iter().enumerate() {
        if fotoshop.contains(&index) {
            if fotoshop.first() == Some(&index) {
                ki.extend_from_slice(&app13);
            }
            beszurva = true;
            continue;
        }
        // meglévő APP13 híján az APP-blokkok után kerül be
        if !beszurva && fotoshop.is_empty() && !(0xe0..0xf0).contains(&szegmens.jelolo) {
            ki.extend_from_slice(&app13);
            beszurva = true;
        }
        ki.extend_from_slice(bajtok.get(szegmens.kezdet..szegmens.veg)?);
    }
    if !beszurva {
        ki.extend_from_slice(&app13);
    }
    ki.extend_from_slice(bajtok.get(sos..)?);
    Some(ki)
}

/// A JPEG bájtjai a teljes IPTC Keywords (2:25) listával; üres listánál törli a mezőt.
/// `None`, ha a bemenet nem ép fejlécű JPEG.
pub fn kulcsszavak_beirva(bajtok: &[u8], kulcsszavak: &[String]) -> Option<Vec<u8>> {
    if !bajtok.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let (szegmensek, sos) = fejlec_szegmensek(bajtok)?;
    let mut fotoshop = Vec::new();
    let mut payloadok = Vec::new();
    for (index, szegmens) in szegmensek.iter().enumerate() {
        let tartalom = bajtok.get(szegmens.kezdet + 4..szegmens.veg)?;
        if szegmens.jelolo == APP13 && tartalom.starts_with(FOTOSHOP) {
            fotoshop.push(index);
            payloadok.extend_from_slice(&tartalom[FOTOSHOP.len()..]);
        }
    }
    let (eroforrasok, maradek) = eroforrasok(&payloadok);
    let uj = kulcsszavakkal(eroforrasok, kulcsszavak);
    let app13 = app13_sorositva(&uj, maradek)?;

    let mut ki = bajtok.get(..2)?.to_vec();
    let mut beszurva = false;
    for (index, szegmens) in szegmensek.iter().enumerate() {
        if fotoshop.contains(&index) {
            if fotoshop.first() == Some(&index) {
                ki.extend_from_slice(&app13);
            }
            beszurva = true;
            continue;
        }
        if !beszurva && fotoshop.is_empty() && !(0xe0..0xf0).contains(&szegmens.jelolo) {
            ki.extend_from_slice(&app13);
            beszurva = true;
        }
        ki.extend_from_slice(bajtok.get(szegmens.kezdet..szegmens.veg)?);
    }
    if !beszurva {
        ki.extend_from_slice(&app13);
    }
    ki.extend_from_slice(bajtok.get(sos..)?);
    Some(ki)
}

/// Az IPTC kulcsszómezőket cseréli, a feliratot és az összes nem célzott adatmezőt megtartva.
fn kulcsszavakkal<'a>(
    eroforrasok: Vec<Eroforras<'a>>,
    kulcsszavak: &[String],
) -> Vec<Eroforras<'a>> {
    let meglevo = eroforrasok.iter().find(|e| e.kod == IPTC_EROFORRAS);
    let (mezok, maradek) = meglevo.map_or((Vec::new(), &[][..]), |e| adatmezok(&e.adat));
    let megtartott: Vec<&[u8]> = mezok
        .iter()
        .filter(|mezo| mezo.kulcs != KARAKTERKESZLET && mezo.kulcs != KULCSSZO)
        .map(|mezo| mezo.nyers)
        .collect();
    let mut payload = Vec::new();
    if !megtartott.is_empty() || kulcsszavak.iter().any(|cimke| !cimke.is_empty()) {
        payload.extend(kodolt_mezo(KARAKTERKESZLET, UTF8_JELOLO));
        for nyers in megtartott {
            payload.extend_from_slice(nyers);
        }
        for cimke in kulcsszavak.iter().filter(|cimke| !cimke.is_empty()) {
            payload.extend(kodolt_mezo(KULCSSZO, vagott_kulcsszo(cimke).as_bytes()));
        }
    }
    payload.extend_from_slice(maradek);

    let nev = meglevo.map_or(&[0, 0][..], |e| e.nev);
    let mut uj = Vec::new();
    let mut beszurva = false;
    for eroforras in eroforrasok {
        if eroforras.kod == IPTC_EROFORRAS {
            if !payload.is_empty() && !beszurva {
                uj.push(Eroforras {
                    kod: IPTC_EROFORRAS,
                    nev,
                    adat: payload.clone(),
                });
                beszurva = true;
            }
        } else {
            uj.push(eroforras);
        }
    }
    if !payload.is_empty() && !beszurva {
        uj.push(Eroforras {
            kod: IPTC_EROFORRAS,
            nev,
            adat: payload,
        });
    }
    uj
}

struct Szegmens {
    jelolo: u8,
    kezdet: usize,
    veg: usize,
}

/// A fejléc szegmensei a SOI után a SOS-ig, és a SOS helye.
fn fejlec_szegmensek(bajtok: &[u8]) -> Option<(Vec<Szegmens>, usize)> {
    let mut szegmensek = Vec::new();
    let mut hely = 2usize;
    while hely + 4 <= bajtok.len() {
        if bajtok[hely] != 0xff {
            return None;
        }
        let jelolo = bajtok[hely + 1];
        if jelolo == 0xff {
            hely += 1;
            continue;
        }
        if jelolo == SOS {
            return Some((szegmensek, hely));
        }
        let hossz = usize::from(u16::from_be_bytes([bajtok[hely + 2], bajtok[hely + 3]]));
        let veg = hely + 2 + hossz;
        if hossz < 2 || veg > bajtok.len() {
            return None;
        }
        szegmensek.push(Szegmens {
            jelolo,
            kezdet: hely,
            veg,
        });
        hely = veg;
    }
    None
}

/// A 8BIM erőforrások és a nem értett maradék (azt változatlanul írjuk vissza).
fn eroforrasok(blokk: &[u8]) -> (Vec<Eroforras<'_>>, &[u8]) {
    let mut lista = Vec::new();
    let mut hely = 0usize;
    while let Some((eroforras, kovetkezo)) = egy_eroforras(blokk, hely) {
        lista.push(eroforras);
        hely = kovetkezo;
    }
    (lista, blokk.get(hely..).unwrap_or_default())
}

fn egy_eroforras(blokk: &[u8], hely: usize) -> Option<(Eroforras<'_>, usize)> {
    let fej = blokk.get(hely..hely.checked_add(12)?)?;
    if !fej.starts_with(EROFORRAS_JEL) {
        return None;
    }
    let kod = u16::from_be_bytes([fej[4], fej[5]]);
    let nev_hossz = usize::from(fej[6]);
    let nev_veg = hely + 7 + nev_hossz + usize::from((nev_hossz + 1) % 2 == 1);
    let nev = blokk.get(hely + 6..nev_veg)?;
    let meret = blokk.get(nev_veg..nev_veg + 4)?;
    let meret = usize::try_from(u32::from_be_bytes(meret.try_into().ok()?)).ok()?;
    let kezdet = nev_veg + 4;
    let veg = kezdet.checked_add(meret)?;
    let adat = blokk.get(kezdet..veg)?.to_vec();
    Some((Eroforras { kod, nev, adat }, veg + meret % 2))
}

/// Egy IPTC adatmező: rekord, mező és a teljes nyers bájtsor.
struct Adatmezo<'a> {
    kulcs: (u8, u8),
    nyers: &'a [u8],
}

fn adatmezok(adat: &[u8]) -> (Vec<Adatmezo<'_>>, &[u8]) {
    let mut lista = Vec::new();
    let mut hely = 0usize;
    while let Some((mezo, veg)) = egy_adatmezo(adat, hely) {
        lista.push(mezo);
        hely = veg;
    }
    (lista, adat.get(hely..).unwrap_or_default())
}

fn egy_adatmezo(adat: &[u8], hely: usize) -> Option<(Adatmezo<'_>, usize)> {
    let fej = adat.get(hely..hely.checked_add(5)?)?;
    if fej[0] != 0x1c {
        return None;
    }
    let kulcs = (fej[1], fej[2]);
    let mut hossz = usize::from(u16::from_be_bytes([fej[3], fej[4]]));
    let mut kezdet = hely + 5;
    if hossz & 0x8000 != 0 {
        // kiterjesztett hossz: az alsó 15 bit a hosszmező bájtszáma
        let jegyek = hossz & 0x7fff;
        if jegyek == 0 {
            return None;
        }
        kezdet = hely + 5 + jegyek;
        hossz = adat
            .get(hely + 5..kezdet)?
            .iter()
            .try_fold(0usize, |e, b| {
                e.checked_mul(256)?.checked_add(usize::from(*b))
            })?;
    }
    let veg = kezdet.checked_add(hossz)?;
    let nyers = adat.get(hely..veg)?;
    Some((Adatmezo { kulcs, nyers }, veg))
}

/// Szabványos (nem kiterjesztett) adatmező; az érték a hívónál már korlátozott.
fn kodolt_mezo(kulcs: (u8, u8), ertek: &[u8]) -> Vec<u8> {
    let hossz = u16::try_from(ertek.len()).unwrap_or(u16::MAX);
    let mut ki = vec![0x1c, kulcs.0, kulcs.1];
    ki.extend_from_slice(&hossz.to_be_bytes());
    ki.extend_from_slice(ertek);
    ki
}

/// A felirat mező cseréje; a többi mező nyers bájtjai és a többi erőforrás megmarad.
fn adatmezokkel<'a>(eroforrasok: Vec<Eroforras<'a>>, felirat: &str) -> Vec<Eroforras<'a>> {
    let meglevo = eroforrasok.iter().find(|e| e.kod == IPTC_EROFORRAS);
    let (mezok, maradek) = meglevo.map_or((Vec::new(), &[][..]), |e| adatmezok(&e.adat));
    let megtartott: Vec<&[u8]> = mezok
        .iter()
        .filter(|mezo| mezo.kulcs != KARAKTERKESZLET && mezo.kulcs != FELIRAT)
        .map(|mezo| mezo.nyers)
        .collect();
    let mut payload = Vec::new();
    if !megtartott.is_empty() || !felirat.is_empty() {
        payload.extend(kodolt_mezo(KARAKTERKESZLET, UTF8_JELOLO));
        megtartott
            .iter()
            .for_each(|nyers| payload.extend_from_slice(nyers));
        if !felirat.is_empty() {
            payload.extend(kodolt_mezo(FELIRAT, felirat.as_bytes()));
        }
    }
    payload.extend_from_slice(maradek);
    let nev: &'a [u8] = meglevo.map_or(&[0, 0][..], |e| e.nev);

    let mut uj = Vec::new();
    let mut beirva = payload.is_empty();
    for eroforras in eroforrasok {
        if eroforras.kod != IPTC_EROFORRAS {
            uj.push(eroforras);
        } else if !beirva {
            uj.push(Eroforras {
                kod: IPTC_EROFORRAS,
                nev,
                adat: payload.clone(),
            });
            beirva = true;
        }
    }
    if !beirva {
        uj.push(Eroforras {
            kod: IPTC_EROFORRAS,
            nev,
            adat: payload,
        });
    }
    uj
}

/// APP13 szegmens(ek); 64 KB fölött több szegmensre darabolva. Üres törzsnél üres.
fn app13_sorositva(eroforrasok: &[Eroforras<'_>], maradek: &[u8]) -> Option<Vec<u8>> {
    let mut torzs = Vec::new();
    for eroforras in eroforrasok {
        torzs.extend_from_slice(EROFORRAS_JEL);
        torzs.extend_from_slice(&eroforras.kod.to_be_bytes());
        torzs.extend_from_slice(eroforras.nev);
        torzs.extend_from_slice(&u32::try_from(eroforras.adat.len()).ok()?.to_be_bytes());
        torzs.extend_from_slice(&eroforras.adat);
        if eroforras.adat.len() % 2 == 1 {
            torzs.push(0);
        }
    }
    torzs.extend_from_slice(maradek);
    let mut ki = Vec::new();
    for darab in torzs.chunks(SZEGMENS_TORZS) {
        let hossz = u16::try_from(FOTOSHOP.len() + darab.len() + 2).ok()?;
        ki.extend_from_slice(&[0xff, APP13]);
        ki.extend_from_slice(&hossz.to_be_bytes());
        ki.extend_from_slice(FOTOSHOP);
        ki.extend_from_slice(darab);
    }
    Some(ki)
}

/// A szöveg eleje legfeljebb a korlátnyi UTF-8 bájtban, karakterhatáron vágva.
fn vagott(szoveg: &str) -> &str {
    let mut veg = szoveg.len().min(FELIRAT_KORLAT);
    while !szoveg.is_char_boundary(veg) {
        veg -= 1;
    }
    &szoveg[..veg]
}

/// Az IPTC 2:25 címkét legfeljebb 64 UTF-8 bájtban, karakterhatáron vágja.
fn vagott_kulcsszo(szoveg: &str) -> &str {
    let mut veg = szoveg.len().min(64);
    while !szoveg.is_char_boundary(veg) {
        veg -= 1;
    }
    &szoveg[..veg]
}

/// Az APP13 Photoshop 3.0 erőforrások dátumfrissítése (`1:90`, `2:55`, `2:60` + `0x0425` MD5) a
/// PicasaPy `iptc_writer._replace_timestamp_iptc_segments` szerint. Visszaadja az APP13
/// szegmenseket (64 KB fölött darabolva).
pub fn app13_idobelyeggel(
    fotoshop_blokkok: &[&[u8]],
    datum_8: &[u8],
    ido_zona: &[u8],
    md5: &dyn Fn(&[u8]) -> [u8; 16],
) -> Option<Vec<Vec<u8>>> {
    let mut osszevont = Vec::new();
    for blokk in fotoshop_blokkok {
        osszevont.extend_from_slice(blokk);
    }
    let (eroforrasok, maradek) = eroforrasok(&osszevont);
    let mut iptc_adat = Vec::new();
    let mut iptc_nev: &[u8] = &[0, 0];
    let mut md5_nev: &[u8] = &[0, 0];
    let mut van_iptc_nev = false;
    let mut van_md5_nev = false;
    for eroforras in &eroforrasok {
        if eroforras.kod == IPTC_EROFORRAS {
            if !van_iptc_nev {
                iptc_nev = eroforras.nev;
                van_iptc_nev = true;
            }
            iptc_adat.extend_from_slice(&eroforras.adat);
        } else if eroforras.kod == MD5_EROFORRAS && !van_md5_nev {
            md5_nev = eroforras.nev;
            van_md5_nev = true;
        }
    }
    let (mezok, dataset_tail) = adatmezok(&iptc_adat);
    let megtartott: Vec<&[u8]> = mezok
        .iter()
        .filter(|mezo| !matches!(mezo.kulcs, KARAKTERKESZLET | CREATED_DATE | CREATED_TIME))
        .map(|mezo| mezo.nyers)
        .collect();
    let mut uj_iptc = Vec::new();
    uj_iptc.extend(kodolt_mezo(KARAKTERKESZLET, UTF8_JELOLO));
    for nyers in megtartott {
        uj_iptc.extend_from_slice(nyers);
    }
    uj_iptc.extend(kodolt_mezo(CREATED_DATE, datum_8));
    uj_iptc.extend(kodolt_mezo(CREATED_TIME, ido_zona));
    uj_iptc.extend_from_slice(dataset_tail);

    let osszeg = md5(&uj_iptc);
    let elso_cel = eroforrasok
        .iter()
        .position(|e| matches!(e.kod, IPTC_EROFORRAS | MD5_EROFORRAS));
    let mut uj_eroforrasok = Vec::new();
    let mut beszurva = false;
    for (hely, eroforras) in eroforrasok.into_iter().enumerate() {
        if Some(hely) == elso_cel && !beszurva {
            uj_eroforrasok.push(Eroforras {
                kod: IPTC_EROFORRAS,
                nev: iptc_nev,
                adat: uj_iptc.clone(),
            });
            uj_eroforrasok.push(Eroforras {
                kod: MD5_EROFORRAS,
                nev: md5_nev,
                adat: osszeg.to_vec(),
            });
            beszurva = true;
        }
        if !matches!(eroforras.kod, IPTC_EROFORRAS | MD5_EROFORRAS) {
            uj_eroforrasok.push(eroforras);
        }
    }
    if !beszurva {
        uj_eroforrasok.push(Eroforras {
            kod: IPTC_EROFORRAS,
            nev: iptc_nev,
            adat: uj_iptc,
        });
        uj_eroforrasok.push(Eroforras {
            kod: MD5_EROFORRAS,
            nev: md5_nev,
            adat: osszeg.to_vec(),
        });
    }
    let sorositott = app13_sorositva(&uj_eroforrasok, maradek)?;
    let mut darabok = Vec::new();
    let mut pos = 0usize;
    while pos + 4 <= sorositott.len() {
        let hossz = usize::from(u16::from_be_bytes([
            sorositott[pos + 2],
            sorositott[pos + 3],
        ]));
        let veg = pos + 2 + hossz;
        darabok.push(sorositott.get(pos..veg)?.to_vec());
        pos = veg;
    }
    Some(darabok)
}
