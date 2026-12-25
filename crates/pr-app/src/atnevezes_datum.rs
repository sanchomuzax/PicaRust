//! Az Átnevezés dátum utótagja területi formában (#702), ahogy a PicasaPy `format_taken_at` adja.
//!
//! A formák táblázata a futó PicasaPy-ból való: `tests/atnevezes_datumformak_picasapy_702.py`.

/// Soronként: dátumminta, időminta, délelőtt, délután, a beállítások nevei szóközzel.
const FORMAK: &str = include_str!("atnevezes_datumformak.tsv");

/// Az ismeretlen területi beállítás formája a táblázatban.
const ISMERETLEN: &str = "C";

struct Forma {
    datum: &'static str,
    ido: &'static str,
    delelott: &'static str,
    delutan: &'static str,
}

struct Idopont {
    ev: u32,
    ho: u32,
    nap: u32,
    ora: u32,
    perc: u32,
    mp: u32,
}

/// A felvétel ideje fájlnév-utótagnak, területi formában: a rövid dátumforma 4 jegyű évvel,
/// mögötte a rövid időforma másodperccel, a tiltott fájlnév-karakterek `-`-re cserélve. Idő
/// nélküli értéknél csak a dátum, értelmezhetetlen szövegnél az első 10 karakter.
pub(super) fn datum_utotag(iso: &str, nyelv: &str) -> String {
    let szoveg = iso.trim();
    let reszek: Vec<&str> = szoveg.split(['-', 'T', ':', ' ']).collect();
    let szam = |i: usize| reszek.get(i).and_then(|r| r.parse::<u32>().ok());
    let nyers = || biztonsagos(&szoveg.chars().take(10).collect::<String>());
    let (Some(ev), Some(ho), Some(nap)) = (szam(0), szam(1), szam(2)) else {
        return nyers();
    };
    if !(1..=12).contains(&ho) || !(1..=31).contains(&nap) {
        return nyers();
    }
    let Some(forma) = forma(nyelv) else {
        return nyers();
    };
    let ido = match (szam(3), szam(4), szam(5)) {
        (Some(ora), Some(perc), Some(mp)) if ora < 24 && perc < 60 && mp < 60 => {
            Some((ora, perc, mp))
        }
        _ => None,
    };
    let (ora, perc, mp) = ido.unwrap_or_default();
    let idopont = Idopont {
        ev,
        ho,
        nap,
        ora,
        perc,
        mp,
    };
    let datum = kitolt(forma.datum, &forma, &idopont);
    biztonsagos(&if ido.is_some() {
        format!("{datum} {}", kitolt(forma.ido, &forma, &idopont))
    } else {
        datum
    })
}

/// A beállítás formája: előbb a nyelv és a terület, aztán a nyelv, végül az ismeretlené. A
/// kódolás és a változat (`hu_HU.UTF-8`, `de@euro`) és az írásrendszer nem számít.
fn forma(nyelv: &str) -> Option<Forma> {
    let nev = nyelv.split(['.', '@']).next().unwrap_or_default();
    let mut reszek = nev.split('_');
    let kod = match reszek.next().unwrap_or_default() {
        // a norvég régi neve a rendszerekben
        "no" => "nb",
        kod => kod,
    };
    let teljes = reszek.next_back().map(|terulet| format!("{kod}_{terulet}"));
    teljes
        .and_then(|teljes| forma_neven(&teljes))
        .or_else(|| forma_neven(kod))
        .or_else(|| forma_neven(ISMERETLEN))
}

fn forma_neven(nev: &str) -> Option<Forma> {
    FORMAK.lines().find_map(|sor| {
        let mut mezok = sor.split('\t');
        let forma = Forma {
            datum: mezok.next()?,
            ido: mezok.next()?,
            delelott: mezok.next()?,
            delutan: mezok.next()?,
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
    // éjfél és dél a 12 órás formában 12
    let ora12 = (idopont.ora + 11) % 12 + 1;
    let ertek = match elem {
        "yyyy" => return format!("{:04}", idopont.ev),
        "Ap" if idopont.ora < 12 => return forma.delelott.to_owned(),
        "Ap" => return forma.delutan.to_owned(),
        "MM" | "M" => idopont.ho,
        "dd" | "d" => idopont.nap,
        "HH" | "H" => idopont.ora,
        "hh" | "h" => ora12,
        "mm" | "m" => idopont.perc,
        "ss" => idopont.mp,
        ismeretlen => return ismeretlen.to_owned(),
    };
    format!("{ertek:0hossz$}", hossz = elem.len())
}

fn biztonsagos(szoveg: &str) -> String {
    szoveg
        .replace(|c| "\\/:*?\"<>|".contains(c), "-")
        .trim()
        .to_owned()
}
