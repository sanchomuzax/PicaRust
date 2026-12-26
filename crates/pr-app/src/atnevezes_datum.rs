//! Az Átnevezés dátum utótagja területi formában (#702), ahogy a PicasaPy `format_taken_at` adja.
//!
//! A formák táblázata a futó PicasaPy-ból való: `tests/atnevezes_datumformak_picasapy_702.py`.

/// Soronként: dátumminta, időminta, délelőtt, délután, a beállítások nevei szóközzel.
const FORMAK: &str = include_str!("atnevezes_datumformak.tsv");

/// Az ismeretlen területi beállítás formája a táblázatban.
const ISMERETLEN: &str = "C";

struct Forma {
    datum: String,
    ido: String,
    delelott: String,
    delutan: String,
    nevek: Option<WindowsNevek>,
}

struct WindowsNevek {
    honap_rovid: Vec<String>,
    honap_hosszu: Vec<String>,
    hetnap_rovid: Vec<String>,
    hetnap_hosszu: Vec<String>,
}

pub(super) struct Beallitas {
    forma: Forma,
}

#[cfg(any(windows, test))]
pub(super) struct WindowsMinta {
    pub(super) datum: String,
    pub(super) ido: String,
    pub(super) datum_elvalaszto: String,
    pub(super) ido_elvalaszto: String,
    pub(super) delelott: String,
    pub(super) delutan: String,
    pub(super) honap_rovid: Vec<String>,
    pub(super) honap_hosszu: Vec<String>,
    pub(super) honap_rovid_ragozott: Vec<String>,
    pub(super) honap_hosszu_ragozott: Vec<String>,
    pub(super) hetnap_rovid: Vec<String>,
    pub(super) hetnap_hosszu: Vec<String>,
}

struct Idopont {
    ev: u32,
    ho: u32,
    nap: u32,
    ora: u32,
    perc: u32,
    mp: u32,
}

/// A PicasaPy szerinti területi forma, ha nincs egyéni Windows-minta.
pub(super) fn beallitas(nyelv: &str) -> Beallitas {
    Beallitas {
        forma: forma(nyelv),
    }
}

/// Windows rövid dátum- és időmintája a fájlnévhez használható tokenekre alakítva.
#[cfg(any(windows, test))]
pub(super) fn windows_beallitas(minta: WindowsMinta) -> Option<Beallitas> {
    let datum = windows_minta(
        &minta.datum,
        true,
        &minta.datum_elvalaszto,
        &minta.ido_elvalaszto,
    )?;
    let ido = windows_minta(
        &minta.ido,
        false,
        &minta.datum_elvalaszto,
        &minta.ido_elvalaszto,
    )?;
    let ragozott = van_nap_token(&datum);
    let honap_rovid = if ragozott && !minta.honap_rovid_ragozott.is_empty() {
        minta.honap_rovid_ragozott
    } else {
        minta.honap_rovid
    };
    let honap_hosszu = if ragozott && !minta.honap_hosszu_ragozott.is_empty() {
        minta.honap_hosszu_ragozott
    } else {
        minta.honap_hosszu
    };
    Some(Beallitas {
        forma: Forma {
            datum,
            ido,
            delelott: minta.delelott,
            delutan: minta.delutan,
            nevek: Some(WindowsNevek {
                honap_rovid,
                honap_hosszu,
                hetnap_rovid: minta.hetnap_rovid,
                hetnap_hosszu: minta.hetnap_hosszu,
            }),
        },
    })
}

/// Áll-e a mintában a jel idézett szövegen kívül.
#[cfg(any(windows, test))]
fn idezeten_kivul(jelek: &[char], keresett: char) -> bool {
    let mut idezet = None;
    let mut i = 0;
    while i < jelek.len() {
        let jel = jelek[i];
        if jel == '\\' {
            i += 2;
            continue;
        }
        if let Some(vege) = idezet {
            if jel == vege {
                if jelek.get(i + 1) == Some(&vege) {
                    i += 2;
                    continue;
                }
                idezet = None;
            }
        } else if matches!(jel, '\'' | '"') {
            if jelek.get(i + 1) == Some(&jel) {
                i += 2;
                continue;
            }
            idezet = Some(jel);
        } else if jel == keresett {
            return true;
        }
        i += 1;
    }
    false
}

#[cfg(any(windows, test))]
fn windows_literal(kimenet: &mut String, szoveg: &str) {
    if szoveg.is_empty() {
        return;
    }
    if szoveg.chars().all(|jel| jel == '\'') {
        // idézeten kívül is dupla jel: így nem olvad össze a szomszéd szakasszal
        kimenet.push_str(&szoveg.repeat(2));
        return;
    }
    // a közvetlenül előtte záródó szakasz folytatódik: a két összeérő jel aposztróf volna
    let zaro_jelek = kimenet.chars().rev().take_while(|jel| *jel == '\'').count();
    if zaro_jelek % 2 == 1 {
        kimenet.pop();
    } else {
        kimenet.push('\'');
    }
    for jel in szoveg.chars() {
        kimenet.push(jel);
        if jel == '\'' {
            kimenet.push('\'');
        }
    }
    kimenet.push('\'');
}

#[cfg(any(windows, test))]
fn windows_elvalaszto(kimenet: &mut String, elvalaszto: &str) {
    if elvalaszto
        .chars()
        .any(|jel| jel.is_ascii_alphabetic() || jel == '\'')
    {
        windows_literal(kimenet, elvalaszto);
    } else {
        kimenet.push_str(elvalaszto);
    }
}

/// A Windows `.NET` mintából Qt-mintát készít; a rövid időhöz másodpercet illeszt.
#[cfg(any(windows, test))]
pub(super) fn windows_minta(
    minta: &str,
    datum: bool,
    datum_elvalaszto: &str,
    ido_elvalaszto: &str,
) -> Option<String> {
    let jelek: Vec<char> = minta.chars().collect();
    if jelek.is_empty() {
        return None;
    }
    let mut eredmeny = String::new();
    let mut idezet = None;
    let mut literal = String::new();
    let mut perc_megvolt = false;
    let masodperc_megvolt = idezeten_kivul(&jelek, 's');
    let mut ertelmezheto = false;
    let mut i = 0;
    while i < jelek.len() {
        let jel = jelek[i];
        if jel == '\\' {
            let kovetkezo = *jelek.get(i + 1)?;
            if idezet.is_some() {
                literal.push(kovetkezo);
            } else if kovetkezo == '\'' {
                eredmeny.push_str("''");
            } else {
                windows_literal(&mut eredmeny, &kovetkezo.to_string());
            }
            i += 2;
            continue;
        }
        if let Some(vege) = idezet {
            if jel == vege {
                if jelek.get(i + 1) == Some(&vege) {
                    literal.push(jel);
                    i += 2;
                    continue;
                }
                windows_literal(&mut eredmeny, &literal);
                literal.clear();
                idezet = None;
            } else {
                literal.push(jel);
            }
            i += 1;
            continue;
        }
        if matches!(jel, '\'' | '"') {
            if jelek.get(i + 1) == Some(&jel) {
                if jel == '\'' {
                    eredmeny.push_str("''");
                } else {
                    windows_literal(&mut eredmeny, "\"");
                }
                i += 2;
            } else {
                idezet = Some(jel);
                i += 1;
            }
            continue;
        }
        if !jel.is_ascii_alphabetic() {
            match jel {
                '/' if datum => windows_elvalaszto(&mut eredmeny, datum_elvalaszto),
                ':' if !datum => windows_elvalaszto(&mut eredmeny, ido_elvalaszto),
                _ => eredmeny.push(jel),
            }
            i += 1;
            continue;
        }

        let mut vege = i + 1;
        while jelek.get(vege) == Some(&jel) {
            vege += 1;
        }
        let hossz = vege - i;
        let token = match jel {
            'y' if datum => "yyyy",
            'M' if datum && (1..=4).contains(&hossz) => match hossz {
                1 => "M",
                2 => "MM",
                3 => "MMM",
                _ => "MMMM",
            },
            'd' if datum && (1..=4).contains(&hossz) => match hossz {
                1 => "d",
                2 => "dd",
                3 => "ddd",
                _ => "dddd",
            },
            'h' | 'H' if !datum && hossz <= 2 => {
                if hossz == 2 {
                    if jel == 'h' {
                        "hh"
                    } else {
                        "HH"
                    }
                } else if jel == 'h' {
                    "h"
                } else {
                    "H"
                }
            }
            'm' if !datum && hossz <= 2 => {
                if hossz == 2 {
                    "mm"
                } else {
                    "m"
                }
            }
            's' if !datum && hossz <= 2 => {
                if hossz == 2 {
                    "ss"
                } else {
                    "s"
                }
            }
            // a Qt az egy- és a kétbetűs alakból is nagybetűs napszakot ad (`winToQtFormat`)
            't' if !datum && (1..=2).contains(&hossz) => "AP",
            _ => return None,
        };
        ertelmezheto = true;
        eredmeny.push_str(token);
        if jel == 'm' && !datum && !perc_megvolt {
            perc_megvolt = true;
            // Szándékos eltérés a PicasaPy-tól: ha a minta már tartalmaz másodpercet (pl. H:mm:ss), nem duplázza.
            if !masodperc_megvolt {
                if let Some(elvalaszto) = i.checked_sub(1).and_then(|elozo| jelek.get(elozo)) {
                    if !elvalaszto.is_alphanumeric() && *elvalaszto != '_' {
                        if matches!(*elvalaszto, '\'' | '"') {
                            // A PicasaPy a perc előtti idézőjelet másolja a másodperc elé.
                            // A második jel így a rövid időminta maradékát idézett szöveggé teszi.
                            eredmeny.push('\'');
                            eredmeny.push_str("ss");
                            i = vege;
                            continue;
                        }
                        if *elvalaszto == ':' {
                            windows_elvalaszto(&mut eredmeny, ido_elvalaszto);
                        } else {
                            eredmeny.push(*elvalaszto);
                        }
                    }
                }
                eredmeny.push_str("ss");
            }
        }
        i = vege;
    }
    if idezet.is_some() || !ertelmezheto {
        return None;
    }
    Some(eredmeny)
}

/// A felvétel ideje fájlnév-utótagnak a kiválasztott formával.
#[cfg(test)]
pub(super) fn datum_utotag(iso: &str, nyelv: &str) -> String {
    datum_utotag_beallitassal(iso, &beallitas(nyelv))
}

pub(super) fn datum_utotag_beallitassal(iso: &str, beallitas: &Beallitas) -> String {
    let szoveg = iso.trim();
    let nyers = || biztonsagos(&szoveg.chars().take(10).collect::<String>());
    let Some((idopont, van_ido)) = iso_idopont(szoveg) else {
        return nyers();
    };
    let forma = &beallitas.forma;
    let datum = kitolt(&forma.datum, forma, &idopont);
    biztonsagos(&if van_ido {
        format!("{datum} {}", kitolt(&forma.ido, forma, &idopont))
    } else {
        datum
    })
}

/// ISO dátumot olvas; hibás idő esetén a PicasaPyhoz hasonlóan csak az érvényes napot adja.
fn iso_idopont(szoveg: &str) -> Option<(Idopont, bool)> {
    let b = szoveg.as_bytes();
    if b.len() < 10 || b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') {
        return None;
    }
    let ev = kettes_szam(b, 0, 4)?;
    let ho = kettes_szam(b, 5, 7)?;
    let nap = kettes_szam(b, 8, 10)?;
    if !ervenyes_datum(ev, ho, nap) {
        return None;
    }
    let datum = Idopont {
        ev,
        ho,
        nap,
        ora: 0,
        perc: 0,
        mp: 0,
    };
    if b.len() == 10 {
        return Some((datum, false));
    }
    if !matches!(b.get(10), Some(&b'T') | Some(&b' ')) {
        return Some((datum, false));
    }
    let mut index = 11;
    let Some(ora) = kettes_szam(b, index, index + 2) else {
        return Some((datum, false));
    };
    index += 2;
    if b.get(index) != Some(&b':') {
        return Some((datum, false));
    }
    index += 1;
    let Some(perc) = kettes_szam(b, index, index + 2) else {
        return Some((datum, false));
    };
    index += 2;
    let mut mp = 0;
    if b.get(index) == Some(&b':') {
        index += 1;
        let Some(masodperc) = kettes_szam(b, index, index + 2) else {
            return Some((datum, false));
        };
        mp = masodperc;
        index += 2;
    }
    if b.get(index) == Some(&b'.') {
        index += 1;
        let kezdet = index;
        while b.get(index).is_some_and(|byte| byte.is_ascii_digit()) {
            index += 1;
        }
        if index == kezdet {
            return Some((datum, false));
        }
    }
    if b.get(index) == Some(&b'Z') {
        index += 1;
    } else if matches!(b.get(index), Some(&b'+') | Some(&b'-')) {
        index += 1;
        let Some(ora_eltolas) = kettes_szam(b, index, index + 2) else {
            return Some((datum, false));
        };
        index += 2;
        if b.get(index) != Some(&b':') {
            return Some((datum, false));
        }
        index += 1;
        let Some(perc_eltolas) = kettes_szam(b, index, index + 2) else {
            return Some((datum, false));
        };
        if ora_eltolas > 23 || perc_eltolas > 59 {
            return Some((datum, false));
        }
        index += 2;
    }
    if index != b.len() || ora > 23 || perc > 59 || mp > 59 {
        return Some((datum, false));
    }
    Some((
        Idopont {
            ora,
            perc,
            mp,
            ..datum
        },
        true,
    ))
}

fn kettes_szam(b: &[u8], kezdet: usize, vege: usize) -> Option<u32> {
    let resz = b.get(kezdet..vege)?;
    if resz.len() != vege - kezdet || !resz.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(resz).ok()?.parse().ok()
}

fn ervenyes_datum(ev: u32, ho: u32, nap: u32) -> bool {
    if ev == 0 {
        return false;
    }
    let szoko = ev.is_multiple_of(4) && (!ev.is_multiple_of(100) || ev.is_multiple_of(400));
    let napok = match ho {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if szoko => 29,
        2 => 28,
        _ => return false,
    };
    (1..=napok).contains(&nap)
}

/// A beállítás formája: előbb nyelv és terület, majd nyelvi alap, végül az ismeretlené.
fn forma(nyelv: &str) -> Forma {
    let nev = nyelv
        .split(['.', '@'])
        .next()
        .unwrap_or_default()
        .replace('-', "_");
    let reszek: Vec<&str> = nev.split('_').filter(|resz| !resz.is_empty()).collect();
    let Some(nyers_kod) = reszek.first().map(|kod| kod.to_ascii_lowercase()) else {
        return ismeretlen_forma();
    };
    let kod = match nyers_kod.as_str() {
        "no" => "nb",
        "tl" => "fil",
        "sh" => "sr",
        "mo" => "ro",
        "in" => "id",
        "iw" => "he",
        kod => kod,
    };
    let terulet = reszek.iter().skip(1).find(|resz| {
        (resz.len() == 2 && resz.bytes().all(|jel| jel.is_ascii_alphabetic()))
            || (resz.len() == 3 && resz.bytes().all(|jel| jel.is_ascii_digit()))
    });
    let teljes = terulet.map(|terulet| format!("{kod}_{}", terulet.to_ascii_uppercase()));
    teljes
        .as_deref()
        .and_then(forma_neven)
        .or_else(|| forma_neven(kod))
        .or_else(|| forma_neven(ISMERETLEN))
        .unwrap_or_else(ismeretlen_forma)
}

fn ismeretlen_forma() -> Forma {
    Forma {
        datum: "d MM yyyy".to_owned(),
        ido: "HH:mm:ss".to_owned(),
        delelott: String::new(),
        delutan: String::new(),
        nevek: None,
    }
}

fn forma_neven(nev: &str) -> Option<Forma> {
    FORMAK.lines().find_map(|sor| {
        let mut mezok = sor.split('\t');
        let forma = Forma {
            datum: mezok.next()?.to_owned(),
            ido: mezok.next()?.to_owned(),
            delelott: mezok.next()?.to_owned(),
            delutan: mezok.next()?.to_owned(),
            nevek: None,
        };
        mezok
            .next()?
            .split(' ')
            .any(|egyik| egyik == nev)
            .then_some(forma)
    })
}

enum QtToken<'a> {
    Aposztrof,
    Szoveg(&'a str),
    Mezo(&'a str),
}

fn kovetkezo_qt_token<'a>(maradek: &mut &'a str, idezet: &mut bool) -> Option<QtToken<'a>> {
    let jel = maradek.chars().next()?;
    if maradek.starts_with("''") {
        *maradek = &maradek[2..];
        return Some(QtToken::Aposztrof);
    }
    let hossz = if *idezet || !jel.is_ascii_alphabetic() {
        jel.len_utf8()
    } else if maradek.starts_with("Ap") || maradek.starts_with("AP") {
        2
    } else {
        maradek.len() - maradek.trim_start_matches(jel).len()
    };
    let (elem, tovabb) = maradek.split_at(hossz);
    *maradek = tovabb;
    if jel == '\'' {
        *idezet = !*idezet;
        Some(QtToken::Szoveg(""))
    } else if *idezet || !jel.is_ascii_alphabetic() {
        Some(QtToken::Szoveg(elem))
    } else {
        Some(QtToken::Mezo(elem))
    }
}

#[cfg(any(windows, test))]
fn van_nap_token(minta: &str) -> bool {
    let mut idezet = false;
    let mut maradek = minta;
    while let Some(token) = kovetkezo_qt_token(&mut maradek, &mut idezet) {
        if matches!(token, QtToken::Mezo("d" | "dd")) {
            return true;
        }
    }
    false
}

/// A Qt mintájának kitöltése; az aposztrófok közti szöveg változatlan.
fn kitolt(minta: &str, forma: &Forma, idopont: &Idopont) -> String {
    let mut ki = String::new();
    let mut idezet = false;
    let mut maradek = minta;
    while let Some(token) = kovetkezo_qt_token(&mut maradek, &mut idezet) {
        match token {
            QtToken::Aposztrof => ki.push('\''),
            QtToken::Szoveg(szoveg) => ki.push_str(szoveg),
            QtToken::Mezo(elem) => ki.push_str(&mezo(elem, forma, idopont)),
        }
    }
    ki
}

fn mezo(elem: &str, forma: &Forma, idopont: &Idopont) -> String {
    let ora12 = (idopont.ora + 11) % 12 + 1;
    let ertek = match elem {
        "yyyy" => return format!("{:04}", idopont.ev),
        "MMM" => {
            return forma
                .nevek
                .as_ref()
                .and_then(|nevek| nevek.honap_rovid.get(idopont.ho as usize - 1))
                .cloned()
                .unwrap_or_else(|| elem.to_owned());
        }
        "MMMM" => {
            return forma
                .nevek
                .as_ref()
                .and_then(|nevek| nevek.honap_hosszu.get(idopont.ho as usize - 1))
                .cloned()
                .unwrap_or_else(|| elem.to_owned());
        }
        "ddd" => {
            return forma
                .nevek
                .as_ref()
                .and_then(|nevek| nevek.hetnap_rovid.get(hetnap(idopont) as usize))
                .cloned()
                .unwrap_or_else(|| elem.to_owned());
        }
        "dddd" => {
            return forma
                .nevek
                .as_ref()
                .and_then(|nevek| nevek.hetnap_hosszu.get(hetnap(idopont) as usize))
                .cloned()
                .unwrap_or_else(|| elem.to_owned());
        }
        "Ap" if idopont.ora < 12 => return forma.delelott.clone(),
        "Ap" => return forma.delutan.clone(),
        "AP" if idopont.ora < 12 => return forma.delelott.to_uppercase(),
        "AP" => return forma.delutan.to_uppercase(),
        "MM" | "M" => idopont.ho,
        "dd" | "d" => idopont.nap,
        "HH" | "H" => idopont.ora,
        "hh" | "h" => ora12,
        "mm" | "m" => idopont.perc,
        "ss" | "s" => idopont.mp,
        ismeretlen => return ismeretlen.to_owned(),
    };
    format!("{ertek:0hossz$}", hossz = elem.len())
}

fn hetnap(idopont: &Idopont) -> u32 {
    const ELTOLAS: [u32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let ev = if idopont.ho < 3 {
        idopont.ev - 1
    } else {
        idopont.ev
    };
    (ev + ev / 4 - ev / 100 + ev / 400 + ELTOLAS[idopont.ho as usize - 1] + idopont.nap) % 7
}

pub(super) fn biztonsagos(szoveg: &str) -> String {
    let mut ki = String::new();
    for mut jel in szoveg.chars() {
        if matches!(
            jel,
            '\u{061c}'
                | '\u{200e}'
                | '\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2066}'..='\u{2069}'
        ) {
            continue;
        }
        if matches!(jel, '\u{00a0}' | '\u{202f}') {
            jel = ' ';
        }
        if "\\/:*?\"<>|".contains(jel) {
            ki.push('-');
        } else {
            ki.push(jel);
        }
    }
    ki.trim().to_owned()
}
