//! A Mappakezelő Windows-útvonalainak felismerése és összevetése (#695).

/// A Windows-formájú útvonalakat komponensenként, kis- és nagybetűtől függetlenül veti össze.
/// `None` jelzi, ha legalább az egyik bemenet nem Windows-útvonal.
pub(super) fn windows_alatt(ut: &str, gyoker: &str) -> Option<bool> {
    if let (Some(ut), Some(gyoker)) = (perjeles(ut), perjeles(gyoker)) {
        return Some(gyoker.len() <= ut.len() && ut[..gyoker.len()] == gyoker[..]);
    }
    let ut = windows_utvonal(ut)?;
    let gyoker = windows_utvonal(gyoker)?;
    Some(
        ut.gyoker == gyoker.gyoker
            && gyoker.reszek.len() <= ut.reszek.len()
            && gyoker
                .reszek
                .iter()
                .zip(&ut.reszek)
                .all(|(gyoker_resz, ut_resz)| gyoker_resz == ut_resz),
    )
}

/// Két Windows-formájú útvonal ugyanarra a helyre mutat-e.
pub(super) fn windows_azonos(egyik: &str, masik: &str) -> Option<bool> {
    if let (Some(egyik), Some(masik)) = (perjeles(egyik), perjeles(masik)) {
        return Some(egyik == masik);
    }
    let egyik = windows_utvonal(egyik)?;
    let masik = windows_utvonal(masik)?;
    Some(egyik == masik)
}

/// A `/` kezdetű út részei csak `/` elválasztóval: Linuxon a `\\` a név része (#747).
fn perjeles(ut: &str) -> Option<Vec<&str>> {
    (ut.starts_with('/') && !ut.starts_with("//"))
        .then(|| ut.split('/').filter(|resz| !resz.is_empty()).collect())
}

/// Egy Windows-útvonal komponenseinek száma.
pub(super) fn windows_melyseg(ut: &str) -> Option<usize> {
    let ut = windows_utvonal(ut)?;
    Some(
        ut.gyoker
            .split('\\')
            .filter(|resz| !resz.is_empty())
            .count()
            + ut.reszek.len(),
    )
}

fn windowsos_alak(ut: &str) -> bool {
    // a `/` kezdetű út Linuxon is érvényes, ott a `\` a név része, nem elválasztó (#747)
    if ut.starts_with('/') && !ut.starts_with("//") {
        return false;
    }
    let bajtok = ut.as_bytes();
    ut.contains('\\')
        || (bajtok.len() >= 2 && bajtok[0].is_ascii_alphabetic() && bajtok[1] == b':')
        || ut.starts_with("//")
}

#[derive(PartialEq, Eq)]
struct WindowsUtvonal {
    gyoker: String,
    reszek: Vec<String>,
}

fn windows_utvonal(ut: &str) -> Option<WindowsUtvonal> {
    if !windowsos_alak(ut) {
        return None;
    }
    let ut = ut.replace('/', "\\");
    let ut = if let Some(maradek) = ut.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{maradek}")
    } else if let Some(maradek) = ut.strip_prefix(r"\\?\") {
        maradek.to_owned()
    } else {
        ut
    };
    let (gyoker, komponensek) = if let Some(maradek) = ut.strip_prefix(r"\\") {
        let mut reszek = maradek.split('\\').filter(|resz| !resz.is_empty());
        let szerver = reszek.next()?;
        let megosztas = reszek.next()?;
        (
            format!(
                r"\\{}\{}\",
                szerver.to_lowercase(),
                megosztas.to_lowercase()
            ),
            reszek.collect::<Vec<_>>(),
        )
    } else if ut.as_bytes().get(1) == Some(&b':') {
        let meghajto = ut[..2].to_lowercase();
        let maradek = &ut[2..];
        if let Some(maradek) = maradek.strip_prefix('\\') {
            (
                format!(r"{meghajto}\"),
                maradek.split('\\').collect::<Vec<_>>(),
            )
        } else {
            (meghajto, maradek.split('\\').collect::<Vec<_>>())
        }
    } else if let Some(maradek) = ut.strip_prefix('\\') {
        ("\\".to_owned(), maradek.split('\\').collect::<Vec<_>>())
    } else {
        (String::new(), ut.split('\\').collect::<Vec<_>>())
    };
    // a `C:kepek` alak relatív: a `..` kiléphet belőle (#747)
    let relativ = gyoker.is_empty() || (gyoker.len() == 2 && gyoker.ends_with(':'));
    let mut reszek = Vec::new();
    for resz in komponensek
        .into_iter()
        .filter(|resz| !resz.is_empty() && *resz != ".")
    {
        if resz == ".." {
            if reszek.last().is_some_and(|utolso| utolso != "..") {
                reszek.pop();
            } else if relativ {
                reszek.push("..".to_owned());
            }
        } else {
            reszek.push(resz.to_lowercase());
        }
    }
    Some(WindowsUtvonal { gyoker, reszek })
}

#[cfg(test)]
mod tesztek {
    use super::{windows_alatt, windows_azonos, windows_melyseg};

    /// A hálózati út gépe és megosztása a gyökér, kis- és nagybetűtől függetlenül (#747).
    #[test]
    fn a_halozati_ut_gyokere_a_szerver_es_a_megosztas_747() {
        assert_eq!(
            windows_alatt(
                r"\\szerver\megosztas\kepek\al",
                r"\\SZERVER\MEGOSZTAS\kepek"
            ),
            Some(true)
        );
        assert_eq!(
            windows_alatt(r"\\szerver\masik\kepek", r"\\szerver\megosztas"),
            Some(false)
        );
        assert_eq!(
            windows_azonos(r"//szerver/megosztas/kepek", r"\\szerver\megosztas\kepek\"),
            Some(true)
        );
        assert_eq!(
            windows_azonos(
                r"\\?\UNC\szerver\megosztas\kepek",
                r"\\szerver\megosztas\kepek"
            ),
            Some(true)
        );
        assert_eq!(windows_melyseg(r"\\szerver\megosztas\kepek"), Some(3));
        // a `..` a hálózati gyökér fölé sem lép
        assert_eq!(
            windows_azonos(r"\\szerver\megosztas\..\..\x", r"\\szerver\megosztas\x"),
            Some(true)
        );
        // megosztás nélkül nincs hálózati gyökér
        assert_eq!(windows_alatt(r"\\szerver\kepek", r"\\szerver"), None);
    }

    /// A `..` a szülőbe lép, a gyökér fölé nem, a `C:kepek` alakban sem (#747).
    #[test]
    fn a_pont_pont_a_szulobe_lep_747() {
        assert_eq!(
            windows_azonos(r"C:\kepek\al\..\mas", r"c:\kepek\mas"),
            Some(true)
        );
        assert_eq!(
            windows_alatt(r"C:\kepek\..\titok", r"C:\kepek"),
            Some(false)
        );
        assert_eq!(windows_azonos(r"C:\..\kepek", r"C:\kepek"), Some(true));
        assert_eq!(windows_azonos(r"C:kepek\..\mas", r"C:mas"), Some(true));
        assert_eq!(windows_azonos(r"C:..\kepek", r"C:kepek"), Some(false));
        assert_eq!(windows_alatt(r"..\kepek\al", r"..\kepek"), Some(true));
    }

    /// A `C:` a meghajtó aktuális mappája, nem a gyökér; a `C:kepek` sem a gyökér alatti (#747).
    #[test]
    fn a_meghajto_gyokere_elvalasztoval_es_nelkule_ugyanaz_747() {
        assert_eq!(windows_azonos("C:", r"C:\"), Some(false));
        assert_eq!(windows_alatt(r"C:\kepek", "C:"), Some(false));
        assert_eq!(windows_alatt(r"C:\kepek", r"D:\"), Some(false));
        assert_eq!(windows_azonos(r"C:kepek", r"C:\kepek"), Some(false));
        assert_eq!(windows_melyseg("C:"), Some(1));
    }

    /// Linuxon a `\` a név része: a `/` kezdetű út nem Windows-útvonal (#747).
    #[test]
    fn a_perjel_kezdetu_ut_nem_windows_utvonal_747() {
        assert_eq!(
            windows_alatt(r"/kepek/egy\ketto", "/kepek/egy"),
            Some(false)
        );
        assert_eq!(
            windows_alatt(r"/kepek/egy\ketto/al", r"/kepek/egy\ketto"),
            Some(true)
        );
        assert_eq!(
            windows_azonos(r"/kepek/egy\ketto", "/kepek/egy/ketto"),
            Some(false)
        );
        assert_eq!(windows_melyseg(r"/kepek/egy\ketto"), None);
        // a meghajtós és a hálózati alak továbbra is Windows-útvonal
        assert_eq!(windows_alatt(r"C:\kepek\al", r"C:\kepek"), Some(true));
    }
}
