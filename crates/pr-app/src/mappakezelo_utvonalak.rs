//! A Mappakezelő Windows-útvonalainak felismerése és összevetése (#695).

/// A Windows-formájú útvonalakat komponensenként, kis- és nagybetűtől függetlenül veti össze.
/// `None` jelzi, ha legalább az egyik bemenet nem Windows-útvonal.
pub(super) fn windows_alatt(ut: &str, gyoker: &str) -> Option<bool> {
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
    let egyik = windows_utvonal(egyik)?;
    let masik = windows_utvonal(masik)?;
    Some(egyik == masik)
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
    let (gyoker, komponensek, min_melyseg) = if let Some(maradek) = ut.strip_prefix(r"\\") {
        let mut reszek = maradek.split('\\').filter(|resz| !resz.is_empty());
        let gep = reszek.next()?;
        let megosztas = reszek.next()?;
        (
            format!(r"\\{}\{}\", gep.to_lowercase(), megosztas.to_lowercase()),
            reszek.collect::<Vec<_>>(),
            0,
        )
    } else if ut.as_bytes().get(1) == Some(&b':') {
        let meghajto = ut[..2].to_lowercase();
        let maradek = &ut[2..];
        if let Some(maradek) = maradek.strip_prefix('\\') {
            (
                format!(r"{meghajto}\"),
                maradek.split('\\').collect::<Vec<_>>(),
                0,
            )
        } else {
            (meghajto, maradek.split('\\').collect::<Vec<_>>(), 1)
        }
    } else if let Some(maradek) = ut.strip_prefix('\\') {
        ("\\".to_owned(), maradek.split('\\').collect::<Vec<_>>(), 0)
    } else {
        (String::new(), ut.split('\\').collect::<Vec<_>>(), 0)
    };
    let mut reszek = Vec::new();
    for resz in komponensek
        .into_iter()
        .filter(|resz| !resz.is_empty() && *resz != ".")
    {
        if resz == ".." {
            if reszek.len() > min_melyseg && reszek.last().is_some_and(|utolso| utolso != "..") {
                reszek.pop();
            } else if gyoker.is_empty() {
                reszek.push("..".to_owned());
            }
        } else {
            reszek.push(resz.to_lowercase());
        }
    }
    Some(WindowsUtvonal { gyoker, reszek })
}
