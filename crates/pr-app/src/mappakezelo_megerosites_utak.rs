//! Az útvonalak szöveges szabályai a Mappakezelőben (#335): teljes meghajtó, öröklődés, szülő.
//! Mindkét elválasztó (`/` és `\`) érvényes, a fájlrendszerhez egyik sem nyúl.

use crate::mappakezelo_utvonalak::{windows_alatt, windows_melyseg};

const ELVALASZTOK: [char; 2] = ['/', '\\'];

/// Igaz, ha az útvonal egy teljes meghajtó: a `/` gyökér, vagy meghajtóbetű kettősponttal,
/// legfeljebb egy záró elválasztóval (`C:`, `C:\`).
#[must_use]
pub fn teljes_meghajto(utvonal: &str) -> bool {
    if utvonal == "/" {
        return true;
    }
    let mut jelek = utvonal.chars();
    let (betu, kettospont, zaro, tobb) = (jelek.next(), jelek.next(), jelek.next(), jelek.next());
    betu.is_some_and(|jel| jel.is_ascii_alphabetic())
        && kettospont == Some(':')
        && zaro.is_none_or(|jel| ELVALASZTOK.contains(&jel))
        && tobb.is_none()
}

/// Igaz, ha az `utvonal` maga a `gyoker`, vagy alatta van. A meghajtó gyökerére is érvényes.
pub(super) fn alatta(utvonal: &str, gyoker: &str) -> bool {
    if utvonal.is_empty() || gyoker.is_empty() {
        return false;
    }
    if let Some(alatt) = windows_alatt(utvonal, gyoker) {
        return alatt;
    }
    let torzs = gyoker.trim_end_matches(ELVALASZTOK);
    utvonal.strip_prefix(torzs).is_some_and(|maradek| {
        maradek.starts_with(ELVALASZTOK) || (maradek.is_empty() && torzs.len() < gyoker.len())
    }) || utvonal == gyoker
}

/// Egy ős mélysége: minél hosszabb a gyökér a záró elválasztó nélkül, annál közelebbi.
fn melyseg(gyoker: &str) -> usize {
    windows_melyseg(gyoker).unwrap_or_else(|| gyoker.trim_end_matches(ELVALASZTOK).len())
}

/// A legközelebbi ős (vagy maga a mappa) bejegyzése: a gyökere és az értéke.
pub(super) fn legkozelebbi<'a, T: Copy>(
    parok: &'a [(String, T)],
    utvonal: &str,
) -> Option<(&'a str, T)> {
    parok
        .iter()
        .filter(|(gyoker, _)| alatta(utvonal, gyoker))
        .max_by_key(|(gyoker, _)| melyseg(gyoker))
        .map(|(gyoker, ertek)| (gyoker.as_str(), *ertek))
}

/// A lista legközelebbi gyökere, amely maga a mappa vagy az őse.
pub(super) fn legkozelebbi_gyoker<'a>(gyokerek: &'a [String], utvonal: &str) -> Option<&'a str> {
    gyokerek
        .iter()
        .map(String::as_str)
        .filter(|gyoker| alatta(utvonal, gyoker))
        .max_by_key(|gyoker| melyseg(gyoker))
}

/// Több forrás egy-egy bejegyzése közül a legmélyebb gyökerű értéke; azonos mélységnél a felsorolás
/// korábbi eleme marad.
pub(super) fn legmelyebb<'a, T>(jeloltek: impl IntoIterator<Item = (&'a str, T)>) -> Option<T> {
    jeloltek
        .into_iter()
        .reduce(|eddig, uj| {
            if melyseg(uj.0) > melyseg(eddig.0) {
                uj
            } else {
                eddig
            }
        })
        .map(|(_, ertek)| ertek)
}

/// A szülőmappa; a gyökérnek és a meghajtónak nincs.
pub(super) fn szulo(utvonal: &str) -> Option<&str> {
    // a `/` kezdetű útban a fordított perjel a név része, nem elválasztó (#747)
    if utvonal.starts_with('/') && !utvonal.starts_with("//") {
        let torzs = utvonal.trim_end_matches('/');
        let hely = torzs.rfind('/')?;
        return torzs.get(..hely.max(1));
    }
    let torzs = utvonal.trim_end_matches(ELVALASZTOK);
    let hely = torzs.rfind(ELVALASZTOK)?;
    let vege = if hely == 2
        && torzs
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
        && torzs.as_bytes().get(1) == Some(&b':')
    {
        hely + 1
    } else {
        hely.max(1)
    };
    torzs.get(..vege)
}

#[cfg(test)]
mod tesztek {
    use crate::mappakezelo_megerosites::utak::szulo;

    /// A perjel kezdetű út szülőjét csak a perjel választja el (#747).
    #[test]
    fn a_perjel_kezdetu_ut_szuloje_csak_perjellel_valik_el_747() {
        assert_eq!(szulo(r"/kepek/egy\ketto"), Some("/kepek"));
        assert_eq!(szulo(r"/kepek/egy\ketto/al"), Some(r"/kepek/egy\ketto"));
        assert_eq!(szulo("/kepek"), Some("/"));
        assert_eq!(szulo("/"), None);
        assert_eq!(szulo(r"C:\kepek\al"), Some(r"C:\kepek"));
    }
}
