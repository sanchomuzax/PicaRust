//! A program saját átnevezése és a késve, a régi néven kikötött felirat (#922).
//!
//! A feliratíró és az átnevezés két háttérszál: ha a mentés a fájl átnevezése után ér a lemezre,
//! a felirat a régi nevű ini-szakaszban marad. Ezt csak a saját átnevező párbeszéd párjai hozzák
//! át az új névre; más program átnevezése után a PicasaPy az ini-t nem írja át.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Weak;

use pr_ini::iras::{dokumentum_frissit, kulon_szakaszok, szakasz_atvitel, van_szakasz};

use super::{felirat_mentese, FeliratIro};

/// A késve kiírt feliratok és a saját átnevezések összepárosítása.
#[derive(Default)]
pub(crate) struct FeliratKoveto {
    /// Az átvitel a feliratíró sorában fut, így frissebb mentést nem előz meg, a program bezárása
    /// pedig megvárja. Gyenge hivatkozás: az író élettartama továbbra is a sávé.
    iro: Weak<FeliratIro>,
    /// A párbeszédben átnevezés alatt álló képek.
    folyamatban: HashSet<PathBuf>,
    /// A saját átnevezések (régi, új) párjai sorban.
    sajat: Vec<(PathBuf, PathBuf)>,
    /// Az eltűnt fájlra kiírt feliratok, amelyekhez az átnevezés eredménye még nem jött meg.
    varakozok: HashMap<PathBuf, String>,
}

impl FeliratKoveto {
    pub(crate) fn iro_beallit(&mut self, iro: Weak<FeliratIro>) {
        self.iro = iro;
    }

    /// A párbeszéd ezeket a képeket nevezi át; a róluk korábban tárolt párok elavultak.
    pub(crate) fn atnevezes_indul(&mut self, utak: &[PathBuf]) {
        self.folyamatban = utak.iter().cloned().collect();
        // ami még várakozik, az egy korábbi, eredmény nélkül zárt párbeszédé
        self.varakozok.clear();
        self.sajat.retain(|(regi, _)| !utak.contains(regi));
    }

    /// A párbeszéd eredménye: a ténylegesen átnevezett (régi, új) párok.
    pub(crate) fn atnevezes_kesz(&mut self, parok: &[(PathBuf, PathBuf)]) {
        self.sajat.extend_from_slice(parok);
        self.folyamatban.clear();
        for (regi, szoveg) in std::mem::take(&mut self.varakozok) {
            self.atvisz(regi, szoveg);
        }
    }

    /// Egy sikeres mentés után. `eltunt`: az írás idején a fájl már nem állt a helyén. `latott`:
    /// a mappafigyelés által a mentés kéréséig észlelt átnevezések.
    pub(crate) fn mentes_lefutott(
        &mut self,
        ut: &Path,
        szoveg: &str,
        eltunt: bool,
        latott: &[(PathBuf, PathBuf)],
    ) {
        self.varakozok.remove(ut);
        if !eltunt {
            return;
        }
        // ha a kéréskor a lista már az átnevezés utáni volt, a régi néven másik kép állt
        let elment = latott
            .iter()
            .rev()
            .find(|(regi, uj)| regi == ut || uj == ut)
            .is_some_and(|(regi, _)| regi == ut);
        if elment {
            return;
        }
        if self.folyamatban.contains(ut) {
            self.varakozok.insert(ut.to_path_buf(), szoveg.to_owned());
        } else {
            self.atvisz(ut.to_path_buf(), szoveg.to_owned());
        }
    }

    /// Csak a saját átnevezés visz át: pár nélkül nincs teendő.
    fn atvisz(&self, regi: PathBuf, szoveg: String) {
        let uj = self.sajat.iter().fold(
            regi.clone(),
            |ut, (r, u)| {
                if *r == ut {
                    u.clone()
                } else {
                    ut
                }
            },
        );
        if uj == regi {
            return;
        }
        if !self
            .iro
            .upgrade()
            .is_some_and(|iro| iro.atvisz(regi, uj, szoveg))
        {
            crate::naplo("a felirat átvitele nem indult el: a feliratíró szál nem fut");
        }
    }
}

/// A régi néven kikötött felirat áthozása az új névre; a feliratíró szálán fut. A mentés az új
/// néven megismétlődik, így JPEG-nél a képbe is bekerül, ahonnan a program először olvas. Ha az
/// új néven már áll szakasz (a `rename.py` ezt nem írja felül), a régi szakasz többi kulcsa a
/// helyén marad, csak a késve kiírt felirat és jele kerül ki belőle.
pub(super) fn felirat_atvitele(regi: &Path, uj: &Path, szoveg: &str) -> io::Result<()> {
    let (Some(mappa), Some(regi_nev), Some(uj_nev)) =
        (regi.parent(), regi.file_name(), uj.file_name())
    else {
        return Ok(());
    };
    if uj.parent() != Some(mappa) || !uj.exists() {
        return Ok(());
    }
    // a nem UTF-8 név szakasza nem alakítható át csendben
    let (Some(regi_nev), Some(uj_nev)) = (regi_nev.to_str(), uj_nev.to_str()) else {
        return Err(io::Error::other(
            "a nem UTF-8 nevű kép felirata nem vihető át",
        ));
    };
    let ini = mappa.join(".picasa.ini");
    // ha a régi néven már másik fájl áll, annak a szakaszához nem nyúlunk
    let regi_szabad = !regi.exists();
    if regi_szabad && !van_szakasz(&ini, uj_nev)? {
        szakasz_atvitel(&ini, &ini, regi_nev, uj_nev).map_err(io::Error::other)?;
    }
    felirat_mentese(uj, szoveg)?;
    // csak betűt váltó névnél a két név ugyanaz a szakasz: azt nem takarítjuk
    let takaritando = regi_szabad && kulon_szakaszok(&ini, regi_nev, uj_nev)?;
    if takaritando || szoveg.is_empty() {
        dokumentum_frissit(&ini, true, |dokumentum| {
            let mut kesz = dokumentum.clone();
            // az IPTC-törlés az ini régi feliratát nem veszi ki, anélkül az visszajönne
            if szoveg.is_empty() {
                kesz = kesz.kulcs_torolve(uj_nev, "caption")?;
            }
            if takaritando {
                kesz = kesz
                    .kulcs_torolve(regi_nev, "caption")?
                    .kulcs_torolve(regi_nev, "backuphash")?;
            }
            Ok(kesz)
        })?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "kepalairas_atvitel_tesztek.rs"]
mod tesztek;
