//! A forrás bélyegképének eltávolítása az átmenő APP13 (Photoshop) és XMP blokkokból (#787).
//! Csak az újrakódoló export hívja, amely a bélyegképet is cseréli. A hibás vagy csonka
//! Photoshop-blokkból is kikerül a bélyegkép; a biztosan nem vágható XMP viszont a mezőivel együtt
//! változatlan marad. Ahol nincs bélyegkép, a blokk bájtra változatlan.

use std::collections::BTreeMap;
use std::ops::Range;

use super::{app1, MAX_SZEGMENS, XMP_ID};

const FOTOSHOP_ID: &[u8] = b"Photoshop 3.0\0";
const BELYEG_FEJEK: [&[u8]; 2] = [b"8BIM\x04\x09", b"8BIM\x04\x0C"];
const XMP_URI: &[u8] = b"http://ns.adobe.com/xap/1.0/";
const GIMG_URI: &[u8] = b"http://ns.adobe.com/xap/1.0/g/img/";
const XMP_NOTE_URI: &[u8] = b"http://ns.adobe.com/xmp/note/";
const EXT_XMP_ID: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";
const EXT_XMP_FEJ: usize = 32 + 4 + 4;
const EXT_XMP_MAX_ADAT: usize = MAX_SZEGMENS - 2 - EXT_XMP_ID.len() - EXT_XMP_FEJ;

enum XmpBelyegEredmeny {
    Nincs,
    Kesz(Vec<u8>),
    NemVaghato,
}

type ExtensionDarab = (usize, u32, u32, Vec<u8>);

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

/// A bélyegképet hordozó XMP mezőket kiveszi, és az extension csomagot újradarabolja.
/// Vágott képnél a biztonságosan nem feldolgozható, bélyegképet hordozó csomag kimarad.
pub(super) fn xmp_szegmensek_belyegkep_nelkul(
    szegmensek: Vec<Vec<u8>>,
    vagott: bool,
) -> Vec<Vec<u8>> {
    let mut helyettesites: Vec<Option<Vec<Vec<u8>>>> = std::iter::repeat_with(|| None)
        .take(szegmensek.len())
        .collect();
    let mut kihagy = vec![false; szegmensek.len()];
    let mut guid_cserek = Vec::new();

    for (i, szegmens) in szegmensek.iter().enumerate() {
        if !app1_e(szegmens, XMP_ID) {
            continue;
        }
        match xmp_szegmens_tisztitasa(szegmens) {
            XmpBelyegEredmeny::Nincs => {}
            XmpBelyegEredmeny::Kesz(uj) => helyettesites[i] = Some(vec![uj]),
            XmpBelyegEredmeny::NemVaghato if vagott => kihagy[i] = true,
            XmpBelyegEredmeny::NemVaghato => {}
        }
    }

    let mut csoportok: BTreeMap<[u8; 32], Vec<ExtensionDarab>> = BTreeMap::new();
    let mut torolt_guidok: Vec<[u8; 32]> = Vec::new();
    for (i, szegmens) in szegmensek.iter().enumerate() {
        if !app1_e(szegmens, EXT_XMP_ID) {
            continue;
        }
        if let Some((mut guid, teljes, eltol, adat)) = ext_xmp_adat(szegmens) {
            guid.make_ascii_uppercase();
            csoportok
                .entry(guid)
                .or_default()
                .push((i, teljes, eltol, adat));
        } else if vagott {
            kihagy[i] = true;
            if let Some(guid) = szegmens
                .get(4 + EXT_XMP_ID.len()..4 + EXT_XMP_ID.len() + 32)
                .filter(|g| g.iter().all(u8::is_ascii_hexdigit))
            {
                let mut norm = [0u8; 32];
                norm.copy_from_slice(guid);
                norm.make_ascii_uppercase();
                torolt_guidok.push(norm);
            }
        }
    }

    for (guid, mut darabok) in csoportok {
        let indexek: Vec<usize> = darabok.iter().map(|d| d.0).collect();
        let mut eldob_csoport = || {
            if vagott {
                for &i in &indexek {
                    kihagy[i] = true;
                }
                torolt_guidok.push(guid);
            }
        };
        let Some(csomag) = ext_xmp_osszerakas(&mut darabok) else {
            eldob_csoport();
            continue;
        };
        let tisztitott = match xmp_csomag_tisztitasa(&csomag) {
            XmpBelyegEredmeny::Nincs => continue,
            XmpBelyegEredmeny::NemVaghato => {
                eldob_csoport();
                continue;
            }
            XmpBelyegEredmeny::Kesz(uj) => uj,
        };
        let uj_guid = md5_hex(&tisztitott);
        let Some(uj_szegmensek) = ext_xmp_darabolas(&uj_guid, &tisztitott) else {
            eldob_csoport();
            continue;
        };
        let Some(&elso) = indexek.iter().min() else {
            continue;
        };
        helyettesites[elso] = Some(uj_szegmensek);
        for &i in &indexek {
            if i != elso {
                kihagy[i] = true;
            }
        }
        if guid != uj_guid {
            guid_cserek.push((guid, uj_guid));
        }
    }

    if !guid_cserek.is_empty() || !torolt_guidok.is_empty() {
        for (i, szegmens) in szegmensek.iter().enumerate() {
            if kihagy[i] || !app1_e(szegmens, XMP_ID) {
                continue;
            }
            let mut uj = helyettesites[i]
                .clone()
                .unwrap_or_else(|| vec![szegmens.clone()]);
            for egy in &mut uj {
                *egy = extended_hivatkozasok_frissitese(egy, &guid_cserek, &torolt_guidok);
            }
            if uj.first() != Some(szegmens) || uj.len() != 1 {
                helyettesites[i] = Some(uj);
            }
        }
    }

    let mut ki = Vec::new();
    for (i, szegmens) in szegmensek.into_iter().enumerate() {
        if kihagy[i] {
            continue;
        }
        if let Some(uj) = helyettesites[i].take() {
            ki.extend(uj);
        } else {
            ki.push(szegmens);
        }
    }
    ki
}

fn app1_e(szegmens: &[u8], azonosito: &[u8]) -> bool {
    szegmens.get(1) == Some(&0xE1) && szegmens.get(4..).is_some_and(|t| t.starts_with(azonosito))
}

fn xmp_szegmens_tisztitasa(szegmens: &[u8]) -> XmpBelyegEredmeny {
    let Some(csomag) = szegmens.get(4 + XMP_ID.len()..) else {
        return XmpBelyegEredmeny::Nincs;
    };
    match xmp_csomag_tisztitasa(csomag) {
        XmpBelyegEredmeny::Kesz(tiszta) => {
            app1(XMP_ID, &tiszta).map_or(XmpBelyegEredmeny::NemVaghato, XmpBelyegEredmeny::Kesz)
        }
        egyeb => egyeb,
    }
}

fn xmp_csomag_tisztitasa(csomag: &[u8]) -> XmpBelyegEredmeny {
    let nullmentes: Vec<u8> = csomag.iter().copied().filter(|&b| b != 0).collect();
    if !van_belyegkep(&nullmentes) {
        return XmpBelyegEredmeny::Nincs;
    }
    let Some(vege) = csomag.iter().rposition(|&b| b != 0).map(|i| i + 1) else {
        return XmpBelyegEredmeny::NemVaghato;
    };
    if csomag[..vege].contains(&0) {
        return XmpBelyegEredmeny::NemVaghato;
    }
    let Some(tiszta) = kivag(&csomag[..vege]) else {
        return XmpBelyegEredmeny::NemVaghato;
    };
    if van_belyegkep(&tiszta) {
        return XmpBelyegEredmeny::NemVaghato;
    }
    XmpBelyegEredmeny::Kesz(tiszta)
}

fn ext_xmp_adat(szegmens: &[u8]) -> Option<([u8; 32], u32, u32, Vec<u8>)> {
    let adat = szegmens.get(4..)?.strip_prefix(EXT_XMP_ID)?;
    let guid: [u8; 32] = adat.get(..32)?.try_into().ok()?;
    let teljes = u32::from_be_bytes(adat.get(32..36)?.try_into().ok()?);
    let eltol = u32::from_be_bytes(adat.get(36..40)?.try_into().ok()?);
    Some((guid, teljes, eltol, adat.get(40..)?.to_vec()))
}

fn ext_xmp_osszerakas(darabok: &mut [ExtensionDarab]) -> Option<Vec<u8>> {
    let teljes = usize::try_from(darabok.first()?.1).ok()?;
    if darabok
        .iter()
        .any(|d| usize::try_from(d.1).ok() != Some(teljes))
    {
        return None;
    }
    darabok.sort_by_key(|d| d.2);
    let mut osszes = 0usize;
    for (_, _, eltol, adat) in darabok.iter() {
        if usize::try_from(*eltol).ok()? != osszes {
            return None;
        }
        osszes = osszes.checked_add(adat.len())?;
        if osszes > teljes {
            return None;
        }
    }
    if osszes != teljes {
        return None;
    }
    let mut csomag = Vec::with_capacity(teljes);
    for (_, _, _, adat) in darabok {
        csomag.extend_from_slice(adat);
    }
    Some(csomag)
}

fn md5_hex(adat: &[u8]) -> [u8; 32] {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut ki = [0; 32];
    for (i, b) in crate::gyujtemeny_jelszo::md5(adat).iter().enumerate() {
        ki[i * 2] = HEX[usize::from(*b >> 4)];
        ki[i * 2 + 1] = HEX[usize::from(*b & 0x0F)];
    }
    ki
}

fn ext_xmp_darabolas(guid: &[u8; 32], csomag: &[u8]) -> Option<Vec<Vec<u8>>> {
    let teljes = u32::try_from(csomag.len()).ok()?;
    let darabok: Vec<&[u8]> = if csomag.is_empty() {
        vec![&[]]
    } else {
        csomag.chunks(EXT_XMP_MAX_ADAT).collect()
    };
    darabok
        .iter()
        .enumerate()
        .map(|(i, adat)| {
            let mut torzs = Vec::with_capacity(EXT_XMP_FEJ + adat.len());
            torzs.extend_from_slice(guid);
            torzs.extend_from_slice(&teljes.to_be_bytes());
            torzs.extend_from_slice(
                &u32::try_from(i.checked_mul(EXT_XMP_MAX_ADAT)?)
                    .ok()?
                    .to_be_bytes(),
            );
            torzs.extend_from_slice(adat);
            app1(EXT_XMP_ID, &torzs)
        })
        .collect()
}

/// Hatókörhelyes névtér-verem az XMP elemzéséhez. Az alapértelmezett névtér (`""`) csak
/// elemekre érvényes, attribútumokra az XML-szabvány szerint nem.
struct NevterVerem<'a> {
    retegek: Vec<Vec<(&'a [u8], &'a [u8])>>,
}

impl<'a> NevterVerem<'a> {
    fn uj() -> Self {
        Self {
            retegek: vec![vec![
                (b"xmp", XMP_URI),
                (b"xap", XMP_URI),
                (b"xmpGImg", GIMG_URI),
                (b"xapGImg", GIMG_URI),
                (b"xmpNote", XMP_NOTE_URI),
            ]],
        }
    }

    fn push_cimke(&mut self, b: &'a [u8], c: &Cimke<'a>) {
        let mut uj = Vec::new();
        for (nev, _, ert) in &c.attributumok {
            if *nev == b"xmlns" {
                uj.push((b"".as_slice(), &b[ert.clone()]));
            } else if let Some(elotag) = nev.strip_prefix(b"xmlns:") {
                uj.push((elotag, &b[ert.clone()]));
            }
        }
        self.retegek.push(uj);
    }

    fn pop(&mut self) {
        if self.retegek.len() > 1 {
            self.retegek.pop();
        }
    }

    fn uri(&self, elotag: &[u8]) -> Option<&[u8]> {
        self.retegek.iter().rev().find_map(|reteg| {
            reteg
                .iter()
                .rev()
                .find(|(p, _)| *p == elotag)
                .map(|(_, u)| *u)
        })
    }

    fn nev_uri<'s, 'n>(&'s self, nev: &'n [u8], elem: bool) -> Option<(&'s [u8], &'n [u8])> {
        let (elotag, helyi) = match nev.iter().position(|&c| c == b':') {
            Some(i) => (&nev[..i], &nev[i + 1..]),
            None if elem => (&nev[..0], nev),
            None => return None,
        };
        Some((self.uri(elotag)?, helyi))
    }

    fn belyeg_nev(&self, nev: &[u8], elem: bool) -> bool {
        self.nev_uri(nev, elem).is_some_and(|(uri, helyi)| {
            uri == GIMG_URI || (helyi == b"Thumbnails" && uri == XMP_URI)
        })
    }

    fn has_extended_nev(&self, nev: &[u8], elem: bool) -> bool {
        self.nev_uri(nev, elem)
            .is_some_and(|(uri, helyi)| uri == XMP_NOTE_URI && helyi == b"HasExtendedXMP")
    }
}

/// Egy nyitó címke; csonka címkénél `teljes` hamis, a `hossz` nulla.
struct Cimke<'a> {
    nev: &'a [u8],
    attributumok: Vec<(&'a [u8], Range<usize>, Range<usize>)>,
    hossz: usize,
    onzaro: bool,
    teljes: bool,
}

impl Cimke<'_> {
    fn belyeges(&self, verem: &NevterVerem<'_>) -> bool {
        verem.belyeg_nev(self.nev, true)
            || self
                .attributumok
                .iter()
                .any(|(nev, _, _)| verem.belyeg_nev(nev, false))
    }
}

fn kulonleges_blokk_vege(b: &[u8]) -> Option<usize> {
    if b.starts_with(b"<!--") {
        return b
            .get(4..)?
            .windows(3)
            .position(|w| w == b"-->")
            .map(|p| 4 + p + 3);
    }
    if b.starts_with(b"<![CDATA[") {
        return b
            .get(9..)?
            .windows(3)
            .position(|w| w == b"]]>")
            .map(|p| 9 + p + 3);
    }
    if b.starts_with(b"<?") {
        return b
            .get(2..)?
            .windows(2)
            .position(|w| w == b"?>")
            .map(|p| 2 + p + 2);
    }
    None
}

fn extended_hivatkozasok_frissitese(
    szegmens: &[u8],
    guid_cserek: &[([u8; 32], [u8; 32])],
    torolt_guidok: &[[u8; 32]],
) -> Vec<u8> {
    let Some(csomag) = szegmens.get(4 + XMP_ID.len()..) else {
        return szegmens.to_vec();
    };
    let mut ki = Vec::with_capacity(csomag.len());
    let mut verem = NevterVerem::uj();
    let mut hely = 0usize;
    while hely < csomag.len() {
        let maradek = &csomag[hely..];
        if let Some(veg) = kulonleges_blokk_vege(maradek) {
            ki.extend_from_slice(&maradek[..veg]);
            hely += veg;
            continue;
        }
        if maradek.starts_with(b"</") {
            if let Some(veg) = maradek.iter().position(|&c| c == b'>') {
                verem.pop();
                ki.extend_from_slice(&maradek[..=veg]);
                hely += veg + 1;
                continue;
            }
        }
        let Some(c) = (maradek[0] == b'<').then(|| cimke(maradek)).flatten() else {
            ki.push(csomag[hely]);
            hely += 1;
            continue;
        };
        if !c.teljes {
            ki.push(csomag[hely]);
            hely += 1;
            continue;
        }
        verem.push_cimke(maradek, &c);
        if verem.has_extended_nev(c.nev, true) && !c.onzaro {
            if let Some(elem_len) = elem_vege(maradek, c.nev) {
                if let Some(zaro_kezd) = maradek[..elem_len].iter().rposition(|&b| b == b'<') {
                    let ertek = maradek[c.hossz..zaro_kezd].trim_ascii();
                    if torolt_guidok.iter().any(|g| ertek.eq_ignore_ascii_case(g)) {
                        verem.pop();
                        hely += elem_len;
                        continue;
                    }
                    if let Some((_, uj)) = guid_cserek
                        .iter()
                        .find(|(r, _)| ertek.eq_ignore_ascii_case(r))
                    {
                        ki.extend_from_slice(&maradek[..c.hossz]);
                        ki.extend_from_slice(uj);
                        ki.extend_from_slice(&maradek[zaro_kezd..elem_len]);
                        verem.pop();
                        hely += elem_len;
                        continue;
                    }
                }
            }
        }
        let mut eddig = 0usize;
        for (nev, teljes_t, ert_t) in &c.attributumok {
            if !verem.has_extended_nev(nev, false) {
                continue;
            }
            let ertek = maradek[ert_t.clone()].trim_ascii();
            if torolt_guidok.iter().any(|g| ertek.eq_ignore_ascii_case(g)) {
                ki.extend_from_slice(&maradek[eddig..teljes_t.start]);
                eddig = teljes_t.end;
            } else if let Some((_, uj)) = guid_cserek
                .iter()
                .find(|(r, _)| ertek.eq_ignore_ascii_case(r))
            {
                ki.extend_from_slice(&maradek[eddig..ert_t.start]);
                ki.extend_from_slice(uj);
                eddig = ert_t.end;
            }
        }
        ki.extend_from_slice(&maradek[eddig..c.hossz]);
        if c.onzaro {
            verem.pop();
        }
        hely += c.hossz;
    }
    if ki == csomag {
        szegmens.to_vec()
    } else {
        app1(XMP_ID, &ki).unwrap_or_else(|| szegmens.to_vec())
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
            ki.attributumok.push((&b[i..veg], kezd..veg, veg..veg));
            return Some(ki);
        };
        ki.attributumok
            .push((&b[i..veg], kezd..zaro + 1, idezo_hely + 1..zaro));
        i = zaro + 1;
    }
}

fn van_belyegkep(b: &[u8]) -> bool {
    let mut verem = NevterVerem::uj();
    let mut hely = 0usize;
    while hely < b.len() {
        let maradek = &b[hely..];
        if let Some(veg) = kulonleges_blokk_vege(maradek) {
            hely += veg;
            continue;
        }
        if maradek.starts_with(b"</") {
            if let Some(veg) = maradek.iter().position(|&c| c == b'>') {
                verem.pop();
                hely += veg + 1;
                continue;
            }
        }
        let Some(c) = (maradek[0] == b'<').then(|| cimke(maradek)).flatten() else {
            hely += 1;
            continue;
        };
        verem.push_cimke(maradek, &c);
        if c.belyeges(&verem) {
            return true;
        }
        if !c.teljes || c.onzaro {
            verem.pop();
        }
        hely += c.hossz.max(1);
    }
    false
}

/// A csomag a bélyegkép elemei és attribútumai nélkül; `None`, ha egy bélyegkép-elem csonka.
fn kivag(b: &[u8]) -> Option<Vec<u8>> {
    let mut ki = Vec::with_capacity(b.len());
    let mut verem = NevterVerem::uj();
    let mut hely = 0;
    while hely < b.len() {
        let maradek = &b[hely..];
        if let Some(veg) = kulonleges_blokk_vege(maradek) {
            ki.extend_from_slice(&maradek[..veg]);
            hely += veg;
            continue;
        }
        if maradek.starts_with(b"</") {
            if let Some(veg) = maradek.iter().position(|&c| c == b'>') {
                verem.pop();
                ki.extend_from_slice(&maradek[..=veg]);
                hely += veg + 1;
                continue;
            }
        }
        let c = (maradek[0] == b'<').then(|| cimke(maradek)).flatten();
        let Some(c) = c else {
            ki.push(b[hely]);
            hely += 1;
            continue;
        };
        verem.push_cimke(maradek, &c);
        if !c.teljes {
            if c.belyeges(&verem) {
                return None;
            }
            verem.pop();
            ki.push(b[hely]);
            hely += 1;
            continue;
        }
        if verem.belyeg_nev(c.nev, true) {
            verem.pop();
            hely += match c.onzaro {
                true => c.hossz,
                false => elem_vege(maradek, c.nev)?,
            };
            continue;
        }
        let mut eddig = 0;
        for (_, tartomany, _) in c
            .attributumok
            .iter()
            .filter(|(nev, _, _)| verem.belyeg_nev(nev, false))
        {
            ki.extend_from_slice(&maradek[eddig..tartomany.start]);
            eddig = tartomany.end;
        }
        ki.extend_from_slice(&maradek[eddig..c.hossz]);
        if c.onzaro {
            verem.pop();
        }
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
        if let Some(veg) = kulonleges_blokk_vege(maradek) {
            hely += veg;
            continue;
        }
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
