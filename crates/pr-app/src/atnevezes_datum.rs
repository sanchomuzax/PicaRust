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
}

pub(super) struct Beallitas {
    forma: Forma,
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
pub(super) fn windows_beallitas(
    _nyelv: &str,
    datum: &str,
    ido: &str,
    datum_elvalaszto: &str,
    ido_elvalaszto: &str,
    delelott: &str,
    delutan: &str,
) -> Option<Beallitas> {
    let datum = windows_minta(datum, true, datum_elvalaszto, ido_elvalaszto)?;
    let ido = windows_minta(ido, false, datum_elvalaszto, ido_elvalaszto)?;
    Some(Beallitas {
        forma: Forma {
            datum,
            ido,
            delelott: delelott.to_owned(),
            delutan: delutan.to_owned(),
        },
    })
}

/// Áll-e a mintában a jel idézett szövegen kívül.
#[cfg(any(windows, test))]
fn idezeten_kivul(jelek: &[char], keresett: char) -> bool {
    let mut idezet = false;
    let mut elozo = ' ';
    for &jel in jelek {
        if matches!(jel, '\'' | '"') {
            idezet = !idezet;
        } else if jel == keresett && !idezet && elozo != '\\' {
            return true;
        }
        elozo = jel;
    }
    false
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
    let mut eredmeny = String::new();
    let mut idezet = false;
    let mut perc_megvolt = false;
    let masodperc_megvolt = idezeten_kivul(&jelek, 's');
    let mut ev_megvolt = false;
    let mut honap_megvolt = false;
    let mut nap_megvolt = false;
    let mut i = 0;
    while i < jelek.len() {
        let jel = jelek[i];
        // a `.NET` a kettős idézőjeles szöveget is szó szerint veszi, a Qt csak az aposztrófosat
        if jel == '"' {
            idezet = !idezet;
            eredmeny.push('\'');
            i += 1;
            continue;
        }
        if jel == '\'' {
            if jelek.get(i + 1) == Some(&'\'') {
                eredmeny.push_str("''");
                i += 2;
                continue;
            }
            idezet = !idezet;
            eredmeny.push(jel);
            i += 1;
            continue;
        }
        if jel == '\\' && !idezet {
            let kovetkezo = *jelek.get(i + 1)?;
            eredmeny.push('\'');
            eredmeny.push(kovetkezo);
            eredmeny.push('\'');
            i += 2;
            continue;
        }
        if idezet || !jel.is_ascii_alphabetic() {
            let ki = match jel {
                '/' if datum && !idezet => datum_elvalaszto,
                ':' if !datum && !idezet => ido_elvalaszto,
                _ => {
                    eredmeny.push(jel);
                    i += 1;
                    continue;
                }
            };
            eredmeny.push_str(ki);
            i += 1;
            continue;
        }

        let mut vege = i + 1;
        while jelek.get(vege) == Some(&jel) {
            vege += 1;
        }
        let hossz = vege - i;
        let token = match jel {
            'y' if datum => {
                ev_megvolt = true;
                "yyyy"
            }
            'M' if datum && hossz <= 2 => {
                honap_megvolt = true;
                if hossz == 2 {
                    "MM"
                } else {
                    "M"
                }
            }
            'd' if datum && hossz <= 2 => {
                nap_megvolt = true;
                if hossz == 2 {
                    "dd"
                } else {
                    "d"
                }
            }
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
            't' if !datum && hossz <= 2 => "Ap",
            _ => return None,
        };
        eredmeny.push_str(token);
        if jel == 'm' && !datum && !perc_megvolt {
            perc_megvolt = true;
            if !masodperc_megvolt {
                let elvalaszto = i
                    .checked_sub(1)
                    .and_then(|elozo| jelek.get(elozo))
                    .filter(|elozo| !elozo.is_ascii_alphanumeric());
                if let Some(elvalaszto) = elvalaszto {
                    if matches!(*elvalaszto, ':' | '\'' | '"') {
                        eredmeny.push_str(ido_elvalaszto);
                    } else {
                        eredmeny.push(*elvalaszto);
                    }
                }
                eredmeny.push_str("ss");
            }
        }
        i = vege;
    }
    if idezet || (datum && !(ev_megvolt && honap_megvolt && nap_megvolt)) {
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
        };
        mezok
            .next()?
            .split(' ')
            .any(|egyik| egyik == nev)
            .then_some(forma)
    })
}

/// A Qt mintájának kitöltése; az aposztrófok közti szöveg változatlan.
fn kitolt(minta: &str, forma: &Forma, idopont: &Idopont) -> String {
    let mut ki = String::new();
    let mut idezet = false;
    let mut maradek = minta;
    while let Some(jel) = maradek.chars().next() {
        let hossz = if idezet || !jel.is_ascii_alphabetic() {
            jel.len_utf8()
        } else if maradek.starts_with("Ap") {
            2
        } else {
            maradek.len() - maradek.trim_start_matches(jel).len()
        };
        let (elem, tovabb) = maradek.split_at(hossz);
        maradek = tovabb;
        if jel == '\'' {
            idezet = !idezet;
        } else if idezet || !jel.is_ascii_alphabetic() {
            ki.push(jel);
        } else {
            ki.push_str(&mezo(elem, forma, idopont));
        }
    }
    ki
}

fn mezo(elem: &str, forma: &Forma, idopont: &Idopont) -> String {
    let ora12 = (idopont.ora + 11) % 12 + 1;
    let ertek = match elem {
        "yyyy" => return format!("{:04}", idopont.ev),
        "Ap" if idopont.ora < 12 => return forma.delelott.clone(),
        "Ap" => return forma.delutan.clone(),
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

fn biztonsagos(szoveg: &str) -> String {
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
