//! A Python `str(PurePosixPath(...))`, `str(PureWindowsPath(...))` és `.name`
//! lexikális, a futó platformtól független megfelelője (#302).

use super::ut::UtSzabaly;

/// A `str(Path(ut))` alak: a felesleges elválasztók és a `.` részek nélkül.
pub(crate) fn tiszta_ut(ut: &str, szabaly: UtSzabaly) -> String {
    let (horgony, reszek) = felbontas(ut, szabaly);
    let elvalaszto = match szabaly {
        UtSzabaly::Posix => "/",
        UtSzabaly::Windows => "\\",
    };
    let torzs = reszek.join(elvalaszto);
    if !horgony.is_empty() {
        return format!("{horgony}{torzs}");
    }
    let meghajtonak_latszik =
        szabaly == UtSzabaly::Windows && reszek.first().is_some_and(|r| meghajto_vege(r).is_some());
    if meghajtonak_latszik {
        format!(".\\{torzs}")
    } else if torzs.is_empty() {
        ".".to_owned()
    } else {
        torzs
    }
}

/// A `Path(ut).name`: az utolsó rész, vagy üres, ha a horgonyon túl nincs rész.
pub(crate) fn utnev(ut: &str, szabaly: UtSzabaly) -> String {
    felbontas(ut, szabaly).1.pop().unwrap_or_default()
}

/// Horgony (meghajtó és gyökér), valamint a nem üres, nem `.` részek.
fn felbontas(ut: &str, szabaly: UtSzabaly) -> (String, Vec<String>) {
    match szabaly {
        UtSzabaly::Posix => {
            let gyoker = if ut.starts_with("//") && !ut.starts_with("///") {
                "//"
            } else if ut.starts_with('/') {
                "/"
            } else {
                ""
            };
            (gyoker.to_owned(), reszekre(ut, '/'))
        }
        UtSzabaly::Windows => {
            let peres = ut.replace('/', "\\");
            let (meghajto, gyoker, maradek) = windows_bontas(&peres);
            let gyoker = if gyoker.is_empty() && megosztas_gyokere_potlando(meghajto) {
                "\\"
            } else {
                gyoker
            };
            (format!("{meghajto}{gyoker}"), reszekre(maradek, '\\'))
        }
    }
}

fn reszekre(ut: &str, elvalaszto: char) -> Vec<String> {
    ut.split(elvalaszto)
        .filter(|r| !r.is_empty() && *r != ".")
        .map(str::to_owned)
        .collect()
}

/// A meghajtójelölés (`X:`) bájthossza, ha a második karakter kettőspont.
fn meghajto_vege(ut: &str) -> Option<usize> {
    let mut jelek = ut.char_indices();
    jelek.next()?;
    jelek.next().filter(|(_, j)| *j == ':').map(|(i, _)| i + 1)
}

/// Az `ntpath.splitroot` (Python 3.12) megfelelője `\` elválasztós útra.
fn windows_bontas(ut: &str) -> (&str, &str, &str) {
    if let Some(egy_utan) = ut.strip_prefix('\\') {
        if !egy_utan.starts_with('\\') {
            return ("", &ut[..1], egy_utan);
        }
        let kezdet = if ut
            .get(..8)
            .is_some_and(|e| e.eq_ignore_ascii_case("\\\\?\\UNC\\"))
        {
            8
        } else {
            2
        };
        let megosztas_vege = ut[kezdet..]
            .find('\\')
            .map(|i| kezdet + i)
            .and_then(|i| ut[i + 1..].find('\\').map(|j| i + 1 + j));
        return match megosztas_vege {
            Some(v) => (&ut[..v], &ut[v..=v], &ut[v + 1..]),
            None => (ut, "", ""),
        };
    }
    let Some(vege) = meghajto_vege(ut) else {
        return ("", "", ut);
    };
    let (meghajto, tobbi) = ut.split_at(vege);
    match tobbi.strip_prefix('\\') {
        Some(relativ) => (meghajto, &tobbi[..1], relativ),
        None => (meghajto, "", tobbi),
    }
}

/// A `pathlib` a teljes `\\szerver\megosztas` meghajtó mögé gyökeret tesz.
fn megosztas_gyokere_potlando(meghajto: &str) -> bool {
    if !meghajto.starts_with('\\') || meghajto.ends_with('\\') {
        return false;
    }
    let reszek: Vec<&str> = meghajto.split('\\').collect();
    match reszek.len() {
        4 => !matches!(reszek[2], "" | "?" | "." | "?."),
        6 => true,
        _ => false,
    }
}
