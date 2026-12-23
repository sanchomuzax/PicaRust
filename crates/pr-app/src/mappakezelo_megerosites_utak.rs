//! Az útvonalak szöveges szabályai a Mappakezelőben (#335): teljes meghajtó, öröklődés, szülő.
//! Mindkét elválasztó (`/` és `\`) érvényes, a fájlrendszerhez egyik sem nyúl.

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
    if windowsos_alak(utvonal) && windowsos_alak(gyoker) {
        let ut_reszei = windows_reszek(utvonal);
        let gyoker_reszei = windows_reszek(gyoker);
        return gyoker_reszei.len() <= ut_reszei.len()
            && gyoker_reszei
                .iter()
                .zip(ut_reszei.iter())
                .all(|(gyoker_resz, ut_resz)| {
                    gyoker_resz.to_lowercase() == ut_resz.to_lowercase()
                });
    }
    let torzs = gyoker.trim_end_matches(ELVALASZTOK);
    utvonal.strip_prefix(torzs).is_some_and(|maradek| {
        maradek.starts_with(ELVALASZTOK) || (maradek.is_empty() && torzs.len() < gyoker.len())
    }) || utvonal == gyoker
}

/// Két útvonal azonos, Windowson a kis- és nagybetűt, valamint a perjel irányát figyelmen kívül
/// hagyva.
pub(super) fn azonos(egyik: &str, masik: &str) -> bool {
    if windowsos_alak(egyik) && windowsos_alak(masik) {
        let egyik_reszei = windows_reszek(egyik);
        let masik_reszei = windows_reszek(masik);
        egyik_reszei.len() == masik_reszei.len()
            && egyik_reszei
                .iter()
                .zip(masik_reszei.iter())
                .all(|(bal, jobb)| bal.to_lowercase() == jobb.to_lowercase())
    } else {
        egyik == masik
    }
}

fn windowsos_alak(utvonal: &str) -> bool {
    let bajtok = utvonal.as_bytes();
    (bajtok.len() >= 2 && bajtok[0].is_ascii_alphabetic() && bajtok[1] == b':')
        || utvonal.starts_with(r"\\")
        || utvonal.starts_with("//")
}

fn windows_reszek(utvonal: &str) -> Vec<&str> {
    utvonal
        .split(ELVALASZTOK)
        .filter(|resz| !resz.is_empty())
        .collect()
}

/// Egy ős mélysége: minél hosszabb a gyökér a záró elválasztó nélkül, annál közelebbi.
fn melyseg(gyoker: &str) -> usize {
    if windowsos_alak(gyoker) {
        windows_reszek(gyoker).len()
    } else {
        gyoker.trim_end_matches(ELVALASZTOK).len()
    }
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
    let torzs = utvonal.trim_end_matches(ELVALASZTOK);
    let hely = torzs.rfind(ELVALASZTOK)?;
    torzs.get(..hely.max(1))
}
