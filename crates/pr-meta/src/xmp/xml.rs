//! Korlátos XML-olvasó: az `expat` és az `ElementTree` viselkedése annyira, amennyit a PicasaPy
//! XMP-olvasója használ.
//!
//! Elemek, attribútumok, névterek feloldása, a szabványos entitások és a numerikus
//! karakterhivatkozások, CDATA, megjegyzés, feldolgozási utasítás, XML-deklaráció és olyan
//! DOCTYPE, amelynek belső részhalmaza nem definiál entitást vagy alapértéket. Minden
//! jólformáltsági hibánál `Err` jön (a PicasaPy `ParseError` esetén üres eredményt ad). A mélység,
//! a méret és az elemszám korlátos, a kód pánikmentes és iteratív.

use super::fa::{Elem, Fa, Nev};
use super::karakter::{nev_folytato, nev_kezdo, xml_karakter, xml_szokoz};
use std::collections::{HashMap, HashSet};

/// A feldolgozott szöveg legnagyobb mérete bájtban.
pub(super) const MAX_BAJT: usize = 32 * 1024 * 1024;
/// Az elemek legnagyobb egymásba ágyazása.
pub(super) const MAX_MELYSEG: usize = 1000;
/// Az elemek legnagyobb száma.
pub(super) const MAX_ELEM: usize = 400_000;
/// Az attribútumok legnagyobb összes száma.
const MAX_ATTRIBUTUM: usize = 1_000_000;
/// A névtér-deklarációk legnagyobb összes száma.
const MAX_NEVTER_DEKLARACIO: usize = 100_000;

const XML_NEVTER: &str = "http://www.w3.org/XML/1998/namespace";
const XMLNS_NEVTER: &str = "http://www.w3.org/2000/xmlns/";

/// Egy `&...;` hivatkozás értéke.
enum Hivatkozas {
    Jel(char),
    /// Nem szabványos entitásnév (a DOCTYPE-ban nincs deklarálva).
    Ismeretlen,
}

/// Jólformáltsági hiba vagy túllépett korlát.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Hiba;

type Eredmeny<T> = Result<T, Hiba>;

struct Nyitott<'a> {
    elem: usize,
    nev: &'a str,
    naplo_hossz: usize,
}

struct Elemzo<'a> {
    szoveg: &'a str,
    hely: usize,
    fa: Fa,
    uri_index: HashMap<String, usize>,
    /// Előtag (az alapértelmezett névtér üres kulccsal) -> kötések verme.
    kotesek: HashMap<&'a str, Vec<Option<usize>>>,
    /// A még élő kötések előtagjai, a visszavonáshoz.
    naplo: Vec<&'a str>,
    attributumok: usize,
    deklaraciok: usize,
    /// Az `standalone="yes"` XML-deklaráció.
    onallo: bool,
    /// A DOCTYPE külső azonosítót (SYSTEM vagy PUBLIC) tartalmaz.
    kulso_dtd: bool,
}

/// Az XML-szöveg elemzése; az eredmény fájának 0. eleme a gyökér.
pub(super) fn elemez(szoveg: &str) -> Eredmeny<Fa> {
    if szoveg.len() > MAX_BAJT {
        return Err(Hiba);
    }
    let mut elemzo = Elemzo::uj(szoveg);
    elemzo.dokumentum()?;
    Ok(elemzo.fa)
}

/// Egy `Name` jelsor szétbontása `(előtag, helyi név)` párra; legfeljebb egy kettőspont lehet.
fn minosit(nev: &str) -> Eredmeny<(Option<&str>, &str)> {
    let mut reszek = nev.split(':');
    let elso = reszek.next().unwrap_or_default();
    match (reszek.next(), reszek.next()) {
        (None, _) => Ok((None, elso)),
        (Some(helyi), None) => {
            let helyi_kezdo = helyi.chars().next().is_some_and(nev_kezdo);
            if elso.is_empty() || !helyi_kezdo {
                Err(Hiba)
            } else {
                Ok((Some(elso), helyi))
            }
        }
        _ => Err(Hiba),
    }
}

impl<'a> Elemzo<'a> {
    fn uj(szoveg: &'a str) -> Self {
        let mut elemzo = Self {
            szoveg,
            hely: 0,
            fa: Fa::default(),
            uri_index: HashMap::new(),
            kotesek: HashMap::new(),
            naplo: Vec::new(),
            attributumok: 0,
            deklaraciok: 0,
            onallo: false,
            kulso_dtd: false,
        };
        let xml = elemzo.uri(XML_NEVTER);
        elemzo.kotesek.insert("xml", vec![Some(xml)]);
        elemzo
    }

    fn uri(&mut self, ertek: &str) -> usize {
        if let Some(index) = self.uri_index.get(ertek) {
            return *index;
        }
        let index = self.fa.uri_k.len();
        self.fa.uri_k.push(ertek.to_owned());
        self.uri_index.insert(ertek.to_owned(), index);
        index
    }

    fn maradek(&self) -> &'a str {
        self.szoveg.get(self.hely..).unwrap_or_default()
    }

    fn kovetkezo(&self) -> Option<char> {
        self.maradek().chars().next()
    }

    fn kezdodik(&self, minta: &str) -> bool {
        self.maradek().starts_with(minta)
    }

    fn lep(&mut self, bajt: usize) {
        self.hely = self.hely.saturating_add(bajt);
    }

    /// A szóközök átugrása; az átugrott bájtok száma.
    fn szokoz_atugr(&mut self) -> usize {
        let hossz = self
            .maradek()
            .bytes()
            .take_while(|bajt| xml_szokoz(char::from(*bajt)))
            .count();
        self.lep(hossz);
        hossz
    }

    /// Egy `Name` jelsor (kettősponttal együtt); az első karakter nem lehet kettőspont.
    fn nev_olvas(&mut self) -> Eredmeny<&'a str> {
        let maradek = self.maradek();
        let mut jelek = maradek.char_indices();
        match jelek.next() {
            Some((_, jel)) if nev_kezdo(jel) => {}
            _ => return Err(Hiba),
        }
        let vege = jelek
            .find(|(_, jel)| !(nev_folytato(*jel) || *jel == ':'))
            .map_or(maradek.len(), |(hely, _)| hely);
        let nev = maradek.get(..vege).ok_or(Hiba)?;
        self.lep(vege);
        Ok(nev)
    }

    fn dokumentum(&mut self) -> Eredmeny<()> {
        let deklaracio = self.kezdodik("<?xml")
            && matches!(
                self.maradek().chars().nth(5),
                Some(' ' | '\t' | '\n' | '\r' | '?')
            );
        if deklaracio {
            self.xml_deklaracio()?;
        }
        let mut doctype_volt = false;
        loop {
            self.szokoz_atugr();
            if self.kezdodik("<!--") {
                self.megjegyzes()?;
            } else if self.kezdodik("<?") {
                self.feldolgozasi_utasitas()?;
            } else if self.kezdodik("<!DOCTYPE") && !doctype_volt {
                self.doctype()?;
                doctype_volt = true;
            } else {
                break;
            }
        }
        self.gyoker()?;
        loop {
            self.szokoz_atugr();
            if self.kovetkezo().is_none() {
                return Ok(());
            }
            if self.kezdodik("<!--") {
                self.megjegyzes()?;
            } else if self.kezdodik("<?") {
                self.feldolgozasi_utasitas()?;
            } else {
                return Err(Hiba);
            }
        }
    }

    fn gyoker(&mut self) -> Eredmeny<()> {
        if self.kovetkezo() != Some('<') {
            return Err(Hiba);
        }
        let mut verem: Vec<Nyitott<'a>> = Vec::new();
        self.kezdo_cimke(&mut verem)?;
        while !verem.is_empty() {
            match self.kovetkezo() {
                None => return Err(Hiba),
                Some('<') => {
                    if self.kezdodik("</") {
                        self.zaro_cimke(&mut verem)?;
                    } else if self.kezdodik("<!--") {
                        self.megjegyzes()?;
                    } else if self.kezdodik("<![CDATA[") {
                        self.cdata(&verem)?;
                    } else if self.kezdodik("<?") {
                        self.feldolgozasi_utasitas()?;
                    } else {
                        self.kezdo_cimke(&mut verem)?;
                    }
                }
                Some('&') => match self.hivatkozas()? {
                    Hivatkozas::Jel(jel) => {
                        self.szoveg_hozzaad(&verem, jel.encode_utf8(&mut [0u8; 4]));
                    }
                    Hivatkozas::Ismeretlen => return Err(Hiba),
                },
                Some(_) => self.szoveg_resz(&verem)?,
            }
        }
        Ok(())
    }

    /// A szöveg a legfelső elem `.text` mezőjébe kerül, amíg az elemnek nincs gyerekeleme.
    fn szoveg_hozzaad(&mut self, verem: &[Nyitott<'a>], resz: &str) {
        if resz.is_empty() {
            return;
        }
        let Some(nyitott) = verem.last() else {
            return;
        };
        if let Some(elem) = self.fa.elemek.get_mut(nyitott.elem) {
            if elem.gyerekek.is_empty() {
                elem.szoveg.get_or_insert_with(String::new).push_str(resz);
            }
        }
    }

    fn szoveg_resz(&mut self, verem: &[Nyitott<'a>]) -> Eredmeny<()> {
        let maradek = self.maradek();
        let vege = maradek.find(['<', '&']).unwrap_or(maradek.len());
        let resz = maradek.get(..vege).ok_or(Hiba)?;
        if !resz.chars().all(xml_karakter) || resz.contains("]]>") {
            return Err(Hiba);
        }
        self.szoveg_hozzaad(verem, resz);
        self.lep(vege);
        Ok(())
    }

    fn cdata(&mut self, verem: &[Nyitott<'a>]) -> Eredmeny<()> {
        self.lep("<![CDATA[".len());
        let maradek = self.maradek();
        let vege = maradek.find("]]>").ok_or(Hiba)?;
        let tartalom = maradek.get(..vege).ok_or(Hiba)?;
        if !tartalom.chars().all(xml_karakter) {
            return Err(Hiba);
        }
        self.szoveg_hozzaad(verem, tartalom);
        self.lep(vege + 3);
        Ok(())
    }

    fn megjegyzes(&mut self) -> Eredmeny<()> {
        self.lep(4);
        let maradek = self.maradek();
        let vege = maradek.find("--").ok_or(Hiba)?;
        if maradek
            .get(vege + 2..)
            .is_none_or(|utan| !utan.starts_with('>'))
        {
            return Err(Hiba);
        }
        if !maradek.get(..vege).ok_or(Hiba)?.chars().all(xml_karakter) {
            return Err(Hiba);
        }
        self.lep(vege + 3);
        Ok(())
    }

    fn feldolgozasi_utasitas(&mut self) -> Eredmeny<()> {
        self.lep(2);
        let cel = self.nev_olvas()?;
        if cel.contains(':') || cel.eq_ignore_ascii_case("xml") {
            return Err(Hiba);
        }
        if self.kezdodik("?>") {
            self.lep(2);
            return Ok(());
        }
        if self.szokoz_atugr() == 0 {
            return Err(Hiba);
        }
        let maradek = self.maradek();
        let vege = maradek.find("?>").ok_or(Hiba)?;
        if !maradek.get(..vege).ok_or(Hiba)?.chars().all(xml_karakter) {
            return Err(Hiba);
        }
        self.lep(vege + 2);
        Ok(())
    }

    /// `kulcs = "érték"` az XML-deklarációban; az érték ellenőrzése a hívó dolga.
    fn kulcs_ertek(&mut self, kulcs: &str, ervenyes: fn(&str) -> bool) -> Eredmeny<&'a str> {
        if !self.kezdodik(kulcs) {
            return Err(Hiba);
        }
        self.lep(kulcs.len());
        self.szokoz_atugr();
        if self.kovetkezo() != Some('=') {
            return Err(Hiba);
        }
        self.lep(1);
        self.szokoz_atugr();
        let idezojel = match self.kovetkezo() {
            Some(jel @ ('"' | '\'')) => jel,
            _ => return Err(Hiba),
        };
        self.lep(1);
        let maradek = self.maradek();
        let vege = maradek.find(idezojel).ok_or(Hiba)?;
        let ertek = maradek.get(..vege).ok_or(Hiba)?;
        if !ervenyes(ertek) {
            return Err(Hiba);
        }
        self.lep(vege + 1);
        Ok(ertek)
    }

    fn xml_deklaracio(&mut self) -> Eredmeny<()> {
        self.lep(5);
        if self.szokoz_atugr() == 0 {
            return Err(Hiba);
        }
        self.kulcs_ertek("version", verzio_ervenyes)?;
        let mut szokoz = self.szokoz_atugr() > 0;
        if self.kezdodik("encoding") {
            if !szokoz {
                return Err(Hiba);
            }
            self.kulcs_ertek("encoding", kodolasnev_ervenyes)?;
            szokoz = self.szokoz_atugr() > 0;
        }
        if self.kezdodik("standalone") {
            if !szokoz {
                return Err(Hiba);
            }
            let ertek = self.kulcs_ertek("standalone", |ertek| matches!(ertek, "yes" | "no"))?;
            self.onallo = ertek == "yes";
            self.szokoz_atugr();
        }
        if !self.kezdodik("?>") {
            return Err(Hiba);
        }
        self.lep(2);
        Ok(())
    }

    fn idezett(&mut self) -> Eredmeny<()> {
        let idezojel = match self.kovetkezo() {
            Some(jel @ ('"' | '\'')) => jel,
            _ => return Err(Hiba),
        };
        self.lep(1);
        let maradek = self.maradek();
        let vege = maradek.find(idezojel).ok_or(Hiba)?;
        if !maradek.get(..vege).ok_or(Hiba)?.chars().all(xml_karakter) {
            return Err(Hiba);
        }
        self.lep(vege + 1);
        Ok(())
    }

    fn doctype(&mut self) -> Eredmeny<()> {
        self.lep("<!DOCTYPE".len());
        if self.szokoz_atugr() == 0 {
            return Err(Hiba);
        }
        self.nev_olvas()?;
        let szokoz = self.szokoz_atugr() > 0;
        if szokoz && (self.kezdodik("SYSTEM") || self.kezdodik("PUBLIC")) {
            self.kulso_dtd = true;
        }
        if szokoz && self.kezdodik("SYSTEM") {
            self.lep(6);
            if self.szokoz_atugr() == 0 {
                return Err(Hiba);
            }
            self.idezett()?;
            self.szokoz_atugr();
        } else if szokoz && self.kezdodik("PUBLIC") {
            self.lep(6);
            if self.szokoz_atugr() == 0 {
                return Err(Hiba);
            }
            self.idezett()?;
            if self.szokoz_atugr() == 0 {
                return Err(Hiba);
            }
            self.idezett()?;
            self.szokoz_atugr();
        }
        if self.kovetkezo() == Some('[') {
            self.lep(1);
            self.belso_reszhalmaz()?;
            self.szokoz_atugr();
        }
        if self.kovetkezo() != Some('>') {
            return Err(Hiba);
        }
        self.lep(1);
        Ok(())
    }

    /// A DOCTYPE belső részhalmaza; entitás- és alapérték-deklaráció nem támogatott (`Err`).
    fn belso_reszhalmaz(&mut self) -> Eredmeny<()> {
        loop {
            self.szokoz_atugr();
            if self.kezdodik("]") {
                self.lep(1);
                return Ok(());
            } else if self.kezdodik("<!--") {
                self.megjegyzes()?;
            } else if self.kezdodik("<?") {
                self.feldolgozasi_utasitas()?;
            } else if self.kezdodik("<!ELEMENT") || self.kezdodik("<!NOTATION") {
                self.deklaracio_atugr()?;
            } else {
                return Err(Hiba);
            }
        }
    }

    fn deklaracio_atugr(&mut self) -> Eredmeny<()> {
        let maradek = self.maradek();
        let mut idezojel: Option<char> = None;
        for (hely, jel) in maradek.char_indices() {
            if !xml_karakter(jel) {
                return Err(Hiba);
            }
            match (idezojel, jel) {
                (Some(nyito), _) if jel == nyito => idezojel = None,
                (Some(_), _) => {}
                (None, '"' | '\'') => idezojel = Some(jel),
                (None, '>') => {
                    self.lep(hely + 1);
                    return Ok(());
                }
                (None, _) => {}
            }
        }
        Err(Hiba)
    }

    /// Egy `&...;` hivatkozás: az öt szabványos entitás, numerikus karakterhivatkozás vagy
    /// ismeretlen entitásnév (a hívó dönt a sorsáról).
    fn hivatkozas(&mut self) -> Eredmeny<Hivatkozas> {
        let utan = self.maradek().get(1..).ok_or(Hiba)?;
        if let Some(szamos) = utan.strip_prefix('#') {
            let (alap, jegyek, elojel) = match szamos.strip_prefix('x') {
                Some(hexa) => (16, hexa, 3),
                None => (10, szamos, 2),
            };
            let hossz = jegyek
                .find(|jel: char| !jel.is_digit(alap))
                .unwrap_or(jegyek.len());
            let jegyek_szoveg = jegyek.get(..hossz).ok_or(Hiba)?;
            if jegyek_szoveg.is_empty() || !jegyek.get(hossz..).is_some_and(|v| v.starts_with(';'))
            {
                return Err(Hiba);
            }
            let mut ertek = 0u32;
            for jel in jegyek_szoveg.chars() {
                let jegy = jel.to_digit(alap).ok_or(Hiba)?;
                ertek = ertek
                    .saturating_mul(alap)
                    .saturating_add(jegy)
                    .min(0x11_0000);
            }
            let jel = char::from_u32(ertek)
                .filter(|jel| *jel == '\r' || xml_karakter(*jel))
                .ok_or(Hiba)?;
            self.lep(elojel + hossz + 1);
            return Ok(Hivatkozas::Jel(jel));
        }
        for (nev, jel) in [
            ("lt;", '<'),
            ("gt;", '>'),
            ("amp;", '&'),
            ("quot;", '"'),
            ("apos;", '\''),
        ] {
            if utan.starts_with(nev) {
                self.lep(1 + nev.len());
                return Ok(Hivatkozas::Jel(jel));
            }
        }
        self.lep(1);
        self.nev_olvas()?;
        if self.kovetkezo() != Some(';') {
            return Err(Hiba);
        }
        self.lep(1);
        Ok(Hivatkozas::Ismeretlen)
    }

    /// Az ismeretlen entitás az attribútumértékből kimarad, ha a DOCTYPE külső azonosítót
    /// tartalmaz és a dokumentum nem önálló (az `expat` ilyenkor nem tudhatja, mit jelent).
    fn ismeretlen_kihagyhato(&self) -> bool {
        self.kulso_dtd && !self.onallo
    }

    fn attributum_ertek(&mut self) -> Eredmeny<String> {
        let idezojel = match self.kovetkezo() {
            Some(jel @ ('"' | '\'')) => jel,
            _ => return Err(Hiba),
        };
        self.lep(1);
        let mut ertek = String::new();
        loop {
            let jel = self.kovetkezo().ok_or(Hiba)?;
            if jel == idezojel {
                self.lep(1);
                return Ok(ertek);
            }
            match jel {
                '<' => return Err(Hiba),
                '&' => match self.hivatkozas()? {
                    Hivatkozas::Jel(jel) => ertek.push(jel),
                    Hivatkozas::Ismeretlen if self.ismeretlen_kihagyhato() => {}
                    Hivatkozas::Ismeretlen => return Err(Hiba),
                },
                '\t' | '\n' => {
                    ertek.push(' ');
                    self.lep(1);
                }
                _ if xml_karakter(jel) => {
                    ertek.push(jel);
                    self.lep(jel.len_utf8());
                }
                _ => return Err(Hiba),
            }
        }
    }

    fn kot(&mut self, elotag: &'a str, uri: Option<usize>) -> Eredmeny<()> {
        self.deklaraciok += 1;
        if self.deklaraciok > MAX_NEVTER_DEKLARACIO {
            return Err(Hiba);
        }
        self.kotesek.entry(elotag).or_default().push(uri);
        self.naplo.push(elotag);
        Ok(())
    }

    fn nevter_deklaracio(&mut self, nev: &'a str, ertek: &str) -> Eredmeny<()> {
        if nev == "xmlns" {
            if ertek == XML_NEVTER || ertek == XMLNS_NEVTER {
                return Err(Hiba);
            }
            let uri = (!ertek.is_empty()).then(|| self.uri(ertek));
            return self.kot("", uri);
        }
        let Some(elotag) = nev.strip_prefix("xmlns:") else {
            return Ok(());
        };
        match elotag {
            "xmlns" => Err(Hiba),
            "xml" if ertek == XML_NEVTER => Ok(()),
            "xml" => Err(Hiba),
            _ if ertek.is_empty() || ertek == XML_NEVTER || ertek == XMLNS_NEVTER => Err(Hiba),
            _ => {
                let uri = self.uri(ertek);
                self.kot(elotag, Some(uri))
            }
        }
    }

    fn visszavon(&mut self, hossz: usize) {
        while self.naplo.len() > hossz {
            if let Some(elotag) = self.naplo.pop() {
                if let Some(verem) = self.kotesek.get_mut(elotag) {
                    verem.pop();
                }
            }
        }
    }

    /// Az előtag névtere; előtag nélkül az alapértelmezett névtér (csak elemnevekre hívjuk így,
    /// mert az előtag nélküli attribútum nem tartozik névtérbe).
    fn feloldas(&self, elotag: Option<&str>) -> Eredmeny<Option<usize>> {
        let Some(elotag) = elotag else {
            return Ok(self
                .kotesek
                .get("")
                .and_then(|verem| verem.last().copied())
                .flatten());
        };
        self.kotesek
            .get(elotag)
            .and_then(|verem| verem.last().copied())
            .ok_or(Hiba)
    }

    fn kezdo_cimke(&mut self, verem: &mut Vec<Nyitott<'a>>) -> Eredmeny<()> {
        self.lep(1);
        let nev = self.nev_olvas()?;
        let (elem_elotag, helyi_nev) = minosit(nev)?;
        let mut nyers: Vec<(&'a str, String)> = Vec::new();
        let onzaro = loop {
            let szokoz = self.szokoz_atugr();
            match self.kovetkezo() {
                Some('>') => {
                    self.lep(1);
                    break false;
                }
                Some('/') => {
                    if !self.kezdodik("/>") {
                        return Err(Hiba);
                    }
                    self.lep(2);
                    break true;
                }
                Some(_) if szokoz > 0 => {
                    let attributum = self.nev_olvas()?;
                    minosit(attributum)?;
                    self.szokoz_atugr();
                    if self.kovetkezo() != Some('=') {
                        return Err(Hiba);
                    }
                    self.lep(1);
                    self.szokoz_atugr();
                    let ertek = self.attributum_ertek()?;
                    self.attributumok += 1;
                    if self.attributumok > MAX_ATTRIBUTUM {
                        return Err(Hiba);
                    }
                    nyers.push((attributum, ertek));
                }
                _ => return Err(Hiba),
            }
        };
        if verem.len() >= MAX_MELYSEG || self.fa.elemek.len() >= MAX_ELEM {
            return Err(Hiba);
        }
        let naplo_hossz = self.naplo.len();
        let eredmeny = self.elem_felvetele(verem, elem_elotag, helyi_nev, nyers);
        match eredmeny {
            Ok(index) if onzaro => {
                self.visszavon(naplo_hossz);
                let _ = index;
                Ok(())
            }
            Ok(index) => {
                verem.push(Nyitott {
                    elem: index,
                    nev,
                    naplo_hossz,
                });
                Ok(())
            }
            Err(hiba) => Err(hiba),
        }
    }

    /// A névterek kötése, a nevek feloldása és az elem fába vétele; az elem indexe.
    fn elem_felvetele(
        &mut self,
        verem: &[Nyitott<'a>],
        elotag: Option<&str>,
        helyi: &str,
        nyers: Vec<(&'a str, String)>,
    ) -> Eredmeny<usize> {
        let mut latott: HashSet<&str> = HashSet::new();
        for (attributum, ertek) in &nyers {
            if !latott.insert(*attributum) {
                return Err(Hiba);
            }
            self.nevter_deklaracio(attributum, ertek)?;
        }
        let uri = self.feloldas(elotag)?;
        let mut attributumok: Vec<(Nev, String)> = Vec::new();
        let mut feloldott: HashSet<(Option<usize>, String)> = HashSet::new();
        for (attributum, ertek) in nyers {
            if attributum == "xmlns" || attributum.starts_with("xmlns:") {
                continue;
            }
            let (attr_elotag, attr_helyi) = minosit(attributum)?;
            let attr_uri = match attr_elotag {
                None => None,
                Some(_) => self.feloldas(attr_elotag)?,
            };
            if !feloldott.insert((attr_uri, attr_helyi.to_owned())) {
                return Err(Hiba);
            }
            attributumok.push((
                Nev {
                    uri: attr_uri,
                    helyi: attr_helyi.to_owned(),
                },
                ertek,
            ));
        }
        let index = self.fa.elemek.len();
        self.fa.elemek.push(Elem {
            nev: Nev {
                uri,
                helyi: helyi.to_owned(),
            },
            attributumok,
            szoveg: None,
            gyerekek: Vec::new(),
        });
        if let Some(szulo) = verem.last() {
            if let Some(elem) = self.fa.elemek.get_mut(szulo.elem) {
                elem.gyerekek.push(index);
            }
        }
        Ok(index)
    }

    fn zaro_cimke(&mut self, verem: &mut Vec<Nyitott<'a>>) -> Eredmeny<()> {
        self.lep(2);
        let nev = self.nev_olvas()?;
        self.szokoz_atugr();
        if self.kovetkezo() != Some('>') {
            return Err(Hiba);
        }
        self.lep(1);
        let nyitott = verem.pop().ok_or(Hiba)?;
        if nyitott.nev != nev {
            return Err(Hiba);
        }
        self.visszavon(nyitott.naplo_hossz);
        Ok(())
    }
}

/// Az `expat` 2.6.3 (a PicasaPy futtatókörnyezete) a verziónak csak a jelkészletét nézi: a
/// `2.0` és az üres érték is elfogadott.
fn verzio_ervenyes(ertek: &str) -> bool {
    ertek
        .bytes()
        .all(|bajt| bajt.is_ascii_alphanumeric() || matches!(bajt, b'.' | b'_' | b'-'))
}

fn kodolasnev_ervenyes(ertek: &str) -> bool {
    let mut jelek = ertek.chars();
    jelek.next().is_some_and(|elso| elso.is_ascii_alphabetic())
        && jelek.all(|jel| jel.is_ascii_alphanumeric() || matches!(jel, '.' | '_' | '-'))
}
