//! Egy ini írásának nyoma a kulcsszintű visszagörgetéshez (#873). Mérce a PicasaPy
//! `edit/save_ini.py` `_restore_photo_ini_values` függvénye: csak a saját, az írás óta is
//! változatlan kulcsaink állnak vissza, a közben érkezett idegen módosítás megmarad.

use std::io;
use std::path::PathBuf;

use pr_ini::iras::{betolt_vagy_ures, dokumentum_frissit, visszaallit};
use pr_ini::{IniDocument, IniError};

/// A műveletek által érinthető kulcsok.
const KULCSOK: [&str; 8] = [
    "filters",
    "redo",
    "backuphash",
    "moddate",
    "text",
    "textactive",
    "rotate",
    "flipped",
];

pub(super) fn szakasz_ertek(dok: &IniDocument, nev: &str, kulcs: &str) -> Option<String> {
    dok.section(nev)
        .and_then(|szakasz| szakasz.get(kulcs))
        .map(str::to_owned)
}

pub(super) struct IniNyom {
    ut: PathBuf,
    szakasz: String,
    letezett: bool,
    elotte: IniDocument,
    kiirt: Option<IniDocument>,
}

impl IniNyom {
    /// Az ini előzetes olvasása: olvasási hiba még a kép cseréje előtt derüljön ki.
    pub(super) fn olvas(ut: PathBuf, szakasz: &str) -> io::Result<Self> {
        let letezett = ut.is_file();
        let elotte = betolt_vagy_ures(&ut)?;
        Ok(Self {
            ut,
            szakasz: szakasz.to_owned(),
            letezett,
            elotte,
            kiirt: None,
        })
    }

    /// A művelet előtti érték.
    pub(super) fn ertek(&self, kulcs: &str) -> Option<String> {
        szakasz_ertek(&self.elotte, &self.szakasz, kulcs)
    }

    /// Írás, az előtte lemezen lévő tartalom feljegyzésével.
    pub(super) fn frissit(
        &mut self,
        mut modosit: impl FnMut(&IniDocument) -> Result<IniDocument, IniError>,
    ) -> io::Result<()> {
        let mut proba = None;
        // a PicasaPy is `.bak` másolattal ír (`update_document(..., backup=True)`)
        let eredmeny = dokumentum_frissit(&self.ut, true, |dok| {
            let uj = modosit(dok)?;
            proba = Some((dok.clone(), uj.clone()));
            Ok(uj)
        });
        let Some((elotte, uj)) = proba else {
            return eredmeny.map(drop);
        };
        // a hiba a csere után is jöhet: ha a lemezen a miénk áll, visszaállítandó
        let megirta = eredmeny.is_ok()
            || betolt_vagy_ures(&self.ut)
                .is_ok_and(|mostani| mostani.serialize().ok() == uj.serialize().ok());
        if megirta {
            self.elotte = elotte;
            self.kiirt = Some(uj);
        }
        eredmeny.map(drop)
    }

    /// A saját írás visszavonása; ha nem írtunk, nincs teendő.
    pub(super) fn visszaallit(&self) -> io::Result<()> {
        let Some(kiirt) = &self.kiirt else {
            return Ok(());
        };
        let hibas = |hiba| io::Error::new(io::ErrorKind::InvalidData, hiba);
        let mostani = betolt_vagy_ures(&self.ut)?;
        if mostani.serialize().map_err(hibas)? == kiirt.serialize().map_err(hibas)? {
            let elotte = self.elotte.serialize().map_err(hibas)?;
            return visszaallit(&self.ut, self.letezett.then_some(elotte.as_slice()));
        }
        let nev = self.szakasz.as_str();
        dokumentum_frissit(&self.ut, false, |dok| {
            KULCSOK.iter().try_fold(dok.clone(), |uj, kulcs| {
                let irt = szakasz_ertek(kiirt, nev, kulcs);
                let regi = szakasz_ertek(&self.elotte, nev, kulcs);
                if regi == irt || szakasz_ertek(&uj, nev, kulcs) != irt {
                    return Ok(uj);
                }
                match regi {
                    Some(regi) => uj.ertek_beallitva(nev, kulcs, &regi),
                    None => uj.kulcs_torolve(nev, kulcs),
                }
            })
        })
        .map(drop)
    }
}
