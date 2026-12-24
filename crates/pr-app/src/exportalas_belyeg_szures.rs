//! A forrás bélyegképének eltávolítása az átmenő APP13 (Photoshop) és XMP blokkokból (#787).
//! Csak az újrakódoló export hívja, amely a bélyegképet is cseréli. A hibás vagy csonka
//! Photoshop-blokkból is kikerül a bélyegkép; a biztosan nem vágható XMP viszont a mezőivel együtt
//! változatlan marad. Ahol nincs bélyegkép, a blokk bájtra változatlan.

use std::ops::Range;

use super::{app1, MAX_SZEGMENS, XMP_ID};

const FOTOSHOP_ID: &[u8] = b"Photoshop 3.0\0";
const BELYEG_FEJEK: [&[u8]; 2] = [b"8BIM\x04\x09", b"8BIM\x04\x0C"];
const XMP_URI: &[u8] = b"http://ns.adobe.com/xap/1.0/";
const GIMG_URI: &[u8] = b"http://ns.adobe.com/xap/1.0/g/img/";

fn fotoshop_e(szegmens: &[u8]) -> bool {
    szegmens.get(1) == Some(&0xED)
        && szegmens
            .get(4..)
            .is_some_and(|t| t.starts_with(FOTOSHOP_ID))
}

/// A blokkok a `0x0409`/`0x040C` bélyegkép-erőforrások nélkül. A több APP13-ra darabolt
/// erőforrás-sor egyben vizsgálódik.
pub(super) fn photoshop_belyegkep_nelkul(szegmensek: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let ossz: Vec<u8> = szegmensek
        .iter()
        .filter(|s| fotoshop_e(s))
        .flat_map(|s| s[4 + FOTOSHOP_ID.len()..].iter().copied())
        .collect();
    let Some(tartott) = eroforrasok_belyegkep_nelkul(&ossz) else {
        return szegmensek;
    };
    let elso = szegmensek.iter().position(|s| fotoshop_e(s)).unwrap_or(0);
    let uj = tartott
        .chunks(MAX_SZEGMENS - 2 - FOTOSHOP_ID.len())
        .map(|darab| {
            let hossz = (2 + FOTOSHOP_ID.len() + darab.len()) as u16;
            [&[0xFF, 0xED], &hossz.to_be_bytes()[..], FOTOSHOP_ID, darab].concat()
        });
    let mut ki: Vec<Vec<u8>> = szegmensek.into_iter().filter(|s| !fotoshop_e(s)).collect();
    let hely = elso.min(ki.len());
    ki.splice(hely..hely, uj);
    ki
}

/// Az erőforrások a bélyegképek nélkül; `None`, ha nem volt bélyegkép. A hibás vagy csonka
/// erőforrást a következő `8BIM`-ig lépi át, így a mögötte álló bélyegkép sem marad bent.
fn eroforrasok_belyegkep_nelkul(torzs: &[u8]) -> Option<Vec<u8>> {
    let mut tartott = Vec::new();
    let mut belyeg = false;
    let mut hely = 0;
    while hely < torzs.len() {
        let maradek = &torzs[hely..];
        let hossz = eroforras_hossz(maradek).unwrap_or_else(|| kovetkezo_eroforras(maradek));
        if BELYEG_FEJEK.iter().any(|fej| maradek.starts_with(fej)) {
            belyeg = true;
        } else {
            tartott.extend_from_slice(&maradek[..hossz]);
        }
        hely += hossz;
    }
    belyeg.then_some(tartott)
}

/// A `b` elején álló ép erőforrás hossza (kitöltő bájttal), vagy `None`, ha hibás vagy csonka.
fn eroforras_hossz(b: &[u8]) -> Option<usize> {
    if !b.starts_with(b"8BIM") {
        return None;
    }
    let nev_hossz = usize::from(*b.get(6)?);
    let nev_veg = 7 + nev_hossz + usize::from((nev_hossz + 1) % 2 == 1);
    let meret = u32::from_be_bytes(b.get(nev_veg..nev_veg + 4)?.try_into().ok()?) as usize;
    let adat_veg = (nev_veg + 4).checked_add(meret)?;
    let utana = b.get(adat_veg..)?;
    // Páratlan hossz után kitöltő bájt jár, de ha a helyén már a következő `8BIM` áll, az író
    // kihagyta.
    let kitoltes = meret % 2 == 1 && !utana.starts_with(b"8BIM");
    Some((adat_veg + usize::from(kitoltes)).min(b.len()))
}

fn kovetkezo_eroforras(b: &[u8]) -> usize {
    b.windows(4)
        .skip(1)
        .position(|w| w == b"8BIM")
        .map_or(b.len(), |i| i + 1)
}

/// Az XMP-szegmens bélyegkép nélkül. Ha a bélyegkép nem vágható ki biztosan (csonka elem, nem
/// bájtonkénti kódolás), a szegmens bájtra változatlan, ahogy a PicasaPy-ban: a forrás mezői nem
/// veszhetnek el.
pub(super) fn xmp_belyegkep_nelkul(szegmens: Vec<u8>) -> Vec<u8> {
    vagott_xmp(&szegmens).unwrap_or(szegmens)
}

/// A bélyegkép nélkül újra összerakott szegmens; `None`, ha nincs mit, vagy nem lehet biztosan
/// kivágni.
fn vagott_xmp(szegmens: &[u8]) -> Option<Vec<u8>> {
    let csomag = szegmens.get(4 + XMP_ID.len()..)?;
    let nullmentes: Vec<u8> = csomag.iter().copied().filter(|&b| b != 0).collect();
    let elotagok = Elotagok::uj(&nullmentes);
    if !van_belyegkep(&nullmentes, &elotagok) {
        return None;
    }
    let vege = csomag.iter().rposition(|&b| b != 0)? + 1;
    if csomag[..vege].contains(&0) {
        return None;
    }
    let tiszta = kivag(&csomag[..vege], &elotagok)?;
    if van_belyegkep(&tiszta, &elotagok) {
        return None;
    }
    app1(XMP_ID, &tiszta)
}

/// A két érintett névtér előtagjai: a szokásosak és a csomagban deklaráltak. Az XMP-nél az üres
/// előtag a deklarált alapértelmezett névtér.
struct Elotagok<'a> {
    xmp: Vec<&'a [u8]>,
    kep: Vec<&'a [u8]>,
}

impl<'a> Elotagok<'a> {
    fn uj(b: &'a [u8]) -> Self {
        let mut ki = Self {
            xmp: vec![b"xmp", b"xap"],
            kep: vec![b"xmpGImg", b"xapGImg"],
        };
        let deklaraciok = b
            .windows(5)
            .enumerate()
            .filter(|(_, w)| *w == b"xmlns")
            .filter_map(|(i, _)| deklaracio(&b[i + 5..]));
        for (elotag, uri) in deklaraciok {
            if uri == XMP_URI {
                ki.xmp.push(elotag);
            } else if uri == GIMG_URI && !elotag.is_empty() {
                ki.kep.push(elotag);
            }
        }
        ki
    }

    /// Egy `Thumbnails` az XMP névteréből, vagy bármi a bélyegkép-névtérből. Előtag nélkül csak
    /// elemnév tartozhat névtérhez, attribútumnév nem.
    fn belyeg_nev(&self, nev: &[u8], elem: bool) -> bool {
        let (elotag, helyi) = match nev.iter().position(|&c| c == b':') {
            Some(i) => (&nev[..i], &nev[i + 1..]),
            None if elem => (&nev[..0], nev),
            None => return false,
        };
        self.kep.contains(&elotag) || (helyi == b"Thumbnails" && self.xmp.contains(&elotag))
    }
}

/// Az `xmlns` utáni `[:előtag]="uri"` rész előtagja és URI-ja.
fn deklaracio(b: &[u8]) -> Option<(&[u8], &[u8])> {
    let egyenlo = b.iter().position(|&c| c == b'=')?;
    let nev = b[..egyenlo].trim_ascii_end();
    let elotag = match nev.split_first() {
        Some((b':', elotag)) => elotag,
        Some(_) => return None,
        None => nev,
    };
    let (&idezo, ertek) = b[egyenlo + 1..].trim_ascii_start().split_first()?;
    if !matches!(idezo, b'"' | b'\'') {
        return None;
    }
    let veg = ertek.iter().position(|&c| c == idezo)?;
    Some((elotag, &ertek[..veg]))
}

/// Egy nyitó címke; csonka címkénél `teljes` hamis, a `hossz` nulla.
struct Cimke<'a> {
    nev: &'a [u8],
    attributumok: Vec<(&'a [u8], Range<usize>)>,
    hossz: usize,
    onzaro: bool,
    teljes: bool,
}

impl Cimke<'_> {
    fn belyeges(&self, elotagok: &Elotagok) -> bool {
        elotagok.belyeg_nev(self.nev, true)
            || self
                .attributumok
                .iter()
                .any(|(nev, _)| elotagok.belyeg_nev(nev, false))
    }
}

fn nev_vege(b: &[u8], tol: usize) -> usize {
    b[tol..]
        .iter()
        .position(|c| c.is_ascii_whitespace() || matches!(c, b'/' | b'>' | b'<' | b'='))
        .map_or(b.len(), |i| tol + i)
}

fn szokoz_utan(b: &[u8], mut i: usize) -> usize {
    while b.get(i).is_some_and(u8::is_ascii_whitespace) {
        i += 1;
    }
    i
}

/// A `b` elején álló nyitó címke, amennyire olvasható; más szerkezetnél `None`.
fn cimke(b: &[u8]) -> Option<Cimke<'_>> {
    let elso = *b.get(1)?;
    if b[0] != b'<' || elso.is_ascii_whitespace() || b"/!?<>".contains(&elso) {
        return None;
    }
    let mut i = nev_vege(b, 1);
    let mut ki = Cimke {
        nev: &b[1..i],
        attributumok: Vec::new(),
        hossz: 0,
        onzaro: false,
        teljes: false,
    };
    loop {
        let kezd = i;
        i = szokoz_utan(b, i);
        let onzaro = b.get(i) == Some(&b'/') && b.get(i + 1) == Some(&b'>');
        if onzaro || b.get(i) == Some(&b'>') {
            ki.hossz = i + 1 + usize::from(onzaro);
            ki.onzaro = onzaro;
            ki.teljes = true;
            return Some(ki);
        }
        let veg = nev_vege(b, i);
        if veg == i {
            return Some(ki);
        }
        let egyenlo = szokoz_utan(b, veg);
        let idezo_hely = szokoz_utan(b, egyenlo + 1);
        let zaro = match (b.get(egyenlo), b.get(idezo_hely)) {
            (Some(b'='), Some(&idezo @ (b'"' | b'\''))) => b
                .get(idezo_hely + 1..)
                .and_then(|m| m.iter().position(|&c| c == idezo))
                .map(|p| idezo_hely + 1 + p),
            _ => None,
        };
        let Some(zaro) = zaro else {
            ki.attributumok.push((&b[i..veg], kezd..veg));
            return Some(ki);
        };
        ki.attributumok.push((&b[i..veg], kezd..zaro + 1));
        i = zaro + 1;
    }
}

fn van_belyegkep(b: &[u8], elotagok: &Elotagok) -> bool {
    (0..b.len())
        .filter(|&i| b[i] == b'<')
        .filter_map(|i| cimke(&b[i..]))
        .any(|c| c.belyeges(elotagok))
}

/// A csomag a bélyegkép elemei és attribútumai nélkül; `None`, ha egy bélyegkép-elem csonka.
fn kivag(b: &[u8], elotagok: &Elotagok) -> Option<Vec<u8>> {
    let mut ki = Vec::with_capacity(b.len());
    let mut hely = 0;
    while hely < b.len() {
        let c = (b[hely] == b'<').then(|| cimke(&b[hely..])).flatten();
        let Some(c) = c else {
            ki.push(b[hely]);
            hely += 1;
            continue;
        };
        if !c.teljes {
            if c.belyeges(elotagok) {
                return None;
            }
            ki.push(b[hely]);
            hely += 1;
            continue;
        }
        if elotagok.belyeg_nev(c.nev, true) {
            hely += match c.onzaro {
                true => c.hossz,
                false => elem_vege(&b[hely..], c.nev)?,
            };
            continue;
        }
        let mut eddig = 0;
        for (_, tartomany) in c
            .attributumok
            .iter()
            .filter(|(nev, _)| elotagok.belyeg_nev(nev, false))
        {
            ki.extend_from_slice(&b[hely + eddig..hely + tartomany.start]);
            eddig = tartomany.end;
        }
        ki.extend_from_slice(&b[hely + eddig..hely + c.hossz]);
        hely += c.hossz;
    }
    Some(ki)
}

/// A `b` elején álló `nev` elem hossza a hozzá tartozó zárócímkével, azonos nevű beágyazással is.
fn elem_vege(b: &[u8], nev: &[u8]) -> Option<usize> {
    let mut melyseg = 0usize;
    let mut hely = 0;
    while hely < b.len() {
        let maradek = &b[hely..];
        if maradek.starts_with(b"</") {
            let veg = maradek.iter().position(|&c| c == b'>')?;
            if maradek[2..veg].trim_ascii() == nev {
                melyseg = melyseg.checked_sub(1)?;
                if melyseg == 0 {
                    return Some(hely + veg + 1);
                }
            }
            hely += veg + 1;
            continue;
        }
        match (maradek[0] == b'<').then(|| cimke(maradek)).flatten() {
            Some(c) => {
                melyseg += usize::from(c.nev == nev && c.teljes && !c.onzaro);
                hely += c.hossz.max(1);
            }
            None => hely += 1,
        }
    }
    None
}
