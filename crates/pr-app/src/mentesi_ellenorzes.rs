//! A szerkesztés mentése előtti ellenőrzések (#931): az írható mappa (PicasaPy
//! `_check_writable_before_save`) és a láncőr (`pr_render::lanc_or`). A háttérszálon futnak.

use std::fs::OpenOptions;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// A mentés hibájának fajtája: ebből dől el, melyik ablak nyílik.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MentesHibaFaja {
    /// Egyéb hiba: a hibasávon marad.
    Egyeb,
    Irasvedett,
    Lemez,
    Lanc,
}

/// A mentés hibája a fajtájával.
#[derive(Debug)]
pub(crate) struct MentesHiba {
    pub(crate) faja: MentesHibaFaja,
    pub(crate) szoveg: String,
}

impl MentesHiba {
    pub(crate) fn uj(faja: MentesHibaFaja, szoveg: impl Into<String>) -> Self {
        Self {
            faja,
            szoveg: szoveg.into(),
        }
    }

    /// Az ini írásának hibája: a fájlrendszer és az ini sorosításának hibája lemezhiba (a
    /// PicasaPy `IniSaveError`-ja is), a szándékosan elutasított tartalom nem az.
    pub(crate) fn irasi(hiba: std::io::Error) -> Self {
        let ini_hiba = hiba.get_ref().is_some_and(|ok| ok.is::<pr_ini::IniError>());
        let faja = if hiba.kind() == std::io::ErrorKind::InvalidData && !ini_hiba {
            MentesHibaFaja::Egyeb
        } else {
            MentesHibaFaja::Lemez
        };
        Self::uj(faja, hiba.to_string())
    }
}

/// A próbafájl hibájának fajtája: a megtelt lemez és a kvóta lemezhiba, mert az írásvédett
/// mappa üzenete ott félrevezetne (#931); minden más írásvédett mappa, ahogy a PicasaPy-ban.
fn proba_hiba_faja(faja: std::io::ErrorKind) -> MentesHibaFaja {
    use std::io::ErrorKind;
    match faja {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => MentesHibaFaja::Lemez,
        _ => MentesHibaFaja::Irasvedett,
    }
}

/// A mappába ténylegesen írható-e: egy próbafájl létrehozása és törlése (Windowson a
/// jogosultságbit nem megbízható). A hiba fajtája dönti el, melyik ablak nyílik (#931).
pub(crate) fn mappa_ellenorzese(mappa: &Path) -> Result<(), MentesHiba> {
    mappa_ellenorzese_nyitoval(mappa, |proba| {
        OpenOptions::new().write(true).create_new(true).open(proba)
    })
}

/// Mint a `mappa_ellenorzese`, megadható próbafájl nyitás mellett: a megtelt lemez próbája
/// így a teljes utat járja, nem csak a hiba besorolását (#931).
fn mappa_ellenorzese_nyitoval(
    mappa: &Path,
    nyitas: impl Fn(&Path) -> std::io::Result<std::fs::File>,
) -> Result<(), MentesHiba> {
    static SORSZAM: AtomicU64 = AtomicU64::new(0);
    let proba = mappa.join(format!(
        ".picarust-irasproba-{}-{}",
        std::process::id(),
        SORSZAM.fetch_add(1, Ordering::Relaxed)
    ));
    match nyitas(&proba) {
        Ok(_) => {
            if std::fs::remove_file(&proba).is_err() {
                crate::naplo(&format!("a próbafájl nem törölhető: {}", proba.display()));
            }
            Ok(())
        }
        Err(hiba) => {
            let faja = proba_hiba_faja(hiba.kind());
            let szoveg = if faja == MentesHibaFaja::Irasvedett {
                "a mappa írásvédett".to_owned()
            } else {
                hiba.to_string()
            };
            Err(MentesHiba::uj(faja, szoveg))
        }
    }
}

/// A láncőr: a `szakasz` eddigi láncához képest új hibás tagot nem írunk ki.
pub(crate) fn lanc_ellenorzese(ini: &Path, szakasz: &str, lanc: &str) -> Result<(), MentesHiba> {
    let elozo = crate::szerkeszto::filters_olvasasa(ini, szakasz).map_err(MentesHiba::irasi)?;
    match pr_render::lanc_or::visszautasitas(&elozo, lanc, szakasz) {
        Some(uzenet) => Err(MentesHiba::uj(MentesHibaFaja::Lanc, uzenet)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn az_irhato_mappaban_nem_marad_probafajl_931() -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-irhato")?;
        assert!(mappa_ellenorzese(&alap.0).is_ok());
        let maradek = std::fs::read_dir(&alap.0)
            .map_err(|h| h.to_string())?
            .count();
        assert_eq!(maradek, 0);
        let hianyzo = mappa_ellenorzese(&alap.0.join("nincs"));
        assert_eq!(
            hianyzo.map_err(|hiba| hiba.faja),
            Err(MentesHibaFaja::Irasvedett)
        );
        // létező mappa, amelybe a rendszergazda sem írhat
        #[cfg(target_os = "linux")]
        assert!(mappa_ellenorzese(Path::new("/proc")).is_err());
        Ok(())
    }

    #[test]
    fn a_probafajl_lemezhibaja_nem_irasvedett_931() {
        use std::io::ErrorKind;
        // a megtelt lemez a lemezhiba ablakát nyitja
        for faja in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
            assert_eq!(proba_hiba_faja(faja), MentesHibaFaja::Lemez, "{faja:?}");
        }
        // a nem írható mappa minden más oka az írásvédett ablakot
        for faja in [
            ErrorKind::PermissionDenied,
            ErrorKind::NotFound,
            ErrorKind::ReadOnlyFilesystem,
        ] {
            assert_eq!(
                proba_hiba_faja(faja),
                MentesHibaFaja::Irasvedett,
                "{faja:?}"
            );
        }
    }

    #[test]
    fn a_megtelt_lemez_a_probafajltol_a_mentesi_hibaig_931() -> Result<(), String> {
        // a próbafájl nyitása megtelt lemezzel bukik: a mentés lemezhiba jelzést kap, nem
        // írásvédett mappát, és próbafájl sem marad a mappában (#931)
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-tele")?;
        let hiba = mappa_ellenorzese_nyitoval(&alap.0, |_| {
            Err(std::io::Error::from(std::io::ErrorKind::StorageFull))
        });
        assert_eq!(hiba.map_err(|hiba| hiba.faja), Err(MentesHibaFaja::Lemez));
        let maradek = std::fs::read_dir(&alap.0)
            .map_err(|h| h.to_string())?
            .count();
        assert_eq!(maradek, 0, "próbafájl maradt");
        Ok(())
    }

    #[test]
    fn a_nem_sorosithato_ini_lemezhiba_az_elutasitott_szoveg_nem_931() {
        use std::io::{Error, ErrorKind};
        // a PicasaPy `IniSaveError`-ja a lemezhiba ablakát nyitja
        let ini = Error::new(ErrorKind::InvalidData, pr_ini::IniError::LengthOverflow);
        assert_eq!(MentesHiba::irasi(ini).faja, MentesHibaFaja::Lemez);
        let szoveg = Error::new(ErrorKind::InvalidData, "a mentett text érték hibás");
        assert_eq!(MentesHiba::irasi(szoveg).faja, MentesHibaFaja::Egyeb);
    }
}
