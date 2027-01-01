//! A db3-átvétel lemezes futtatója: mappánként egyetlen `.picasa.ini`-írás, a PicasaPy
//! `rekordokat_atvesz` szerint.

use std::collections::hash_map::RandomState;
use std::collections::HashSet;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::path::PathBuf;

use crate::db3_atvetel::{
    mappa_atvetel, mappa_atvetel_nevekkel, meglevo_albumtokenek, AtvetelJelentes, Db3Foto,
};
use crate::iras::{betolt_vagy_ures, dokumentum_frissit};

/// Nem nulla, véletlen 64 bites kontaktazonosító `%I64x` alakban.
pub fn uj_kontakt_azonosito() -> String {
    loop {
        let ertek = RandomState::new().build_hasher().finish();
        if ertek != 0 {
            return format!("{ertek:x}");
        }
    }
}

/// A fotók mappánkénti átvétele. Nem létező mappát nem hoz létre, kihagyja. Ha egy mappában nincs
/// mit írni, a fájlhoz hozzá sem nyúl.
pub fn mappakat_atvesz(csoportok: &[(PathBuf, Vec<Db3Foto>)]) -> io::Result<AtvetelJelentes> {
    mappakat_atvesz_kepekkel(csoportok, &mut HashSet::new())
}

/// Mint a [`mappakat_atvesz`], és az `irt_kepek` halmazba teszi azoknak a képeknek az útját,
/// amelyekhez legalább egy mező a `.picasa.ini`-be került (#1206).
pub fn mappakat_atvesz_kepekkel(
    csoportok: &[(PathBuf, Vec<Db3Foto>)],
    irt_kepek: &mut HashSet<PathBuf>,
) -> io::Result<AtvetelJelentes> {
    let mut albumtokenek: HashSet<String> = csoportok
        .iter()
        .flat_map(|(_, fotok)| fotok.iter())
        .flat_map(|foto| foto.album_helyek.iter().map(|(token, _)| token.clone()))
        .collect();
    if !albumtokenek.is_empty() {
        for (mappa, _) in csoportok.iter().filter(|(mappa, _)| mappa.is_dir()) {
            let dokumentum = betolt_vagy_ures(&mappa.join(".picasa.ini"))?;
            for token in meglevo_albumtokenek(&dokumentum) {
                albumtokenek.remove(&token);
            }
        }
    }
    let mut osszes = AtvetelJelentes::default();
    for (mappa, fotok) in csoportok.iter().filter(|(mappa, _)| mappa.is_dir()) {
        let ut = mappa.join(".picasa.ini");
        let proba = {
            let dokumentum = betolt_vagy_ures(&ut)?;
            mappa_atvetel(
                &dokumentum,
                fotok,
                Some(&albumtokenek),
                &mut uj_kontakt_azonosito,
            )
            .map_err(|hiba| io::Error::new(io::ErrorKind::InvalidData, hiba))?
            .1
        };
        if proba.kulcsszo + proba.hely + proba.arc + proba.sorrend == 0 {
            osszes = osszes
                + AtvetelJelentes {
                    kihagyott: proba.kihagyott,
                    ..AtvetelJelentes::default()
                };
            continue;
        }
        let mut utolso = AtvetelJelentes::default();
        let mut nevek = HashSet::new();
        dokumentum_frissit(&ut, true, |dokumentum| {
            nevek.clear();
            let (uj, jelentes) = mappa_atvetel_nevekkel(
                dokumentum,
                fotok,
                Some(&albumtokenek),
                &mut uj_kontakt_azonosito,
                &mut nevek,
            )?;
            utolso = jelentes;
            Ok(uj)
        })?;
        irt_kepek.extend(nevek.iter().map(|nev| mappa.join(nev)));
        osszes = osszes
            + AtvetelJelentes {
                mappak: 1,
                ..utolso
            };
    }
    Ok(osszes)
}
