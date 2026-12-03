//! A személynevek az MWG és a Microsoft régiókból, a PicasaPy `xmp_person_names` szerint.
//!
//! Az érvényes MWG-név kiszorítja a Microsoft-neveket; csupa érvénytelen MWG-régió mellett a
//! Microsoft-nevek megmaradnak. Egy régió értéke attribútumban vagy gyerekelemben áll, és az
//! egyetlen `rdf:Description` gyerek tartalma számít a régió (és a terület) tartalmának.

use super::fa::Fa;
use super::karakter::python_levag;
use super::szam::python_float;
use super::{NS_MPREG, NS_MPRI, NS_MWG, NS_RDF, NS_STAREA};

/// A beágyazott listák együttes bejárási kerete (elemlátogatások száma).
const BEJARAS_KERET: usize = 8_000_000;
/// A visszaadott nevek együttes legnagyobb mérete bájtban.
const NEVEK_KORLAT: usize = 64 * 1024 * 1024;

/// A személynevek dokumentum-sorrendben; a korlátok túllépésénél üres lista.
pub(super) fn szemelynevek(fa: &Fa) -> Vec<String> {
    nevek(fa).unwrap_or_default()
}

fn nevek(fa: &Fa) -> Option<Vec<String>> {
    let mut keret = BEJARAS_KERET;
    let mut ki = Vec::new();
    let mut bajtok = 0usize;
    let mwg = regiok(fa, NS_MWG, "RegionList", &mut keret)?;
    gyujt(fa, &mwg, mwg_nev, &mut ki, &mut bajtok)?;
    if !ki.is_empty() {
        return Some(ki);
    }
    let mp = regiok(fa, NS_MPRI, "Regions", &mut keret)?;
    gyujt(fa, &mp, mp_nev, &mut ki, &mut bajtok)?;
    Some(ki)
}

/// Az összes `rdf:li` a megadott nevű listák alatt; a beágyazott listák régiói többször szerepelnek.
fn regiok(fa: &Fa, lista_uri: &str, lista_nev: &str, keret: &mut usize) -> Option<Vec<usize>> {
    let mut ki = Vec::new();
    for lista in fa.bejar(0, lista_uri, lista_nev, keret)? {
        ki.extend(fa.bejar(lista, NS_RDF, "li", keret)?);
    }
    Some(ki)
}

fn gyujt(
    fa: &Fa,
    regiok: &[usize],
    nev_fuggveny: fn(&Fa, usize) -> Option<String>,
    ki: &mut Vec<String>,
    bajtok: &mut usize,
) -> Option<()> {
    for regio in regiok {
        if let Some(nev) = nev_fuggveny(fa, *regio) {
            *bajtok = bajtok.checked_add(nev.len())?;
            if *bajtok > NEVEK_KORLAT {
                return None;
            }
            ki.push(nev);
        }
    }
    Some(())
}

/// Ha az elem egyetlen gyereke `rdf:Description`, annak tartalma számít.
fn nyit(fa: &Fa, elem: usize) -> usize {
    match fa.egyetlen_gyerek(elem) {
        Some(gyerek) if fa.egyezo_elem(gyerek, NS_RDF, "Description") => gyerek,
        _ => elem,
    }
}

/// Attribútum- vagy elemalakban álló érték: előbb az attribútum (üresen is), különben az első
/// közvetlen gyerekelem szövege.
fn ertek<'a>(fa: &'a Fa, elem: usize, uri: &str, helyi: &str) -> Option<&'a str> {
    if let Some(attributum) = fa.attributum(elem, uri, helyi) {
        return Some(attributum);
    }
    fa.szoveg(fa.gyerek(elem, uri, helyi)?)
}

/// A méret szabályos, ha számként olvasható és nem nulla vagy negatív (a NaN átmegy).
fn meret_ervenyes(szoveg: Option<&str>) -> bool {
    szoveg
        .and_then(python_float)
        .is_some_and(|szam| szam > 0.0 || szam.is_nan())
}

fn mwg_nev(fa: &Fa, regio: usize) -> Option<String> {
    let regio = nyit(fa, regio);
    let nev = python_levag(ertek(fa, regio, NS_MWG, "Name").unwrap_or_default());
    let tipus_hibas = ertek(fa, regio, NS_MWG, "Type")
        .is_some_and(|tipus| !python_levag(tipus).eq_ignore_ascii_case("face"));
    if nev.is_empty() || tipus_hibas {
        return None;
    }
    let forras = fa
        .gyerek(regio, NS_MWG, "Area")
        .map_or(regio, |terulet| nyit(fa, terulet));
    let szeles = ertek(fa, forras, NS_STAREA, "w");
    let magas = ertek(fa, forras, NS_STAREA, "h");
    (meret_ervenyes(szeles) && meret_ervenyes(magas)).then(|| nev.to_owned())
}

fn mp_nev(fa: &Fa, regio: usize) -> Option<String> {
    let regio = nyit(fa, regio);
    let nev = python_levag(ertek(fa, regio, NS_MPREG, "PersonDisplayName").unwrap_or_default());
    if nev.is_empty() {
        return None;
    }
    let teglalap = ertek(fa, regio, NS_MPREG, "Rectangle").unwrap_or_default();
    let reszek: Vec<&str> = teglalap.split(',').collect();
    let [_, _, szeles, magas] = reszek.as_slice() else {
        return None;
    };
    (meret_ervenyes(Some(szeles)) && meret_ervenyes(Some(magas))).then(|| nev.to_owned())
}
