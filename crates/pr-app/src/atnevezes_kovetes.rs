//! Az átnevezett kép ugyanaz a fotó (#718): a bejárás egy eltűnt és egy új útvonalat ad. Ez a
//! modul párosítja őket, hogy a néző ne „másik fotóként” bánjon a fájllal.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::Allapot;
use crate::munkasok::Foto;

/// Az észlelt átnevezések (régi, új) sorban; a függő adatok ezeken követik az útvonalukat.
#[derive(Default)]
pub(super) struct Atnevezesek(Vec<(PathBuf, PathBuf)>);

/// A `regi` utódja: ugyanabban a mappában az egyetlen, korábban nem látott, azonos méretű és
/// idejű fájl. Több jelöltnél nincs párosítás.
fn utod(regi: &Path, regi_fotok: &[Foto], uj_fotok: &[Foto]) -> Option<PathBuf> {
    if uj_fotok.iter().any(|foto| foto.ut == regi) {
        return None;
    }
    let eredeti = regi_fotok.iter().find(|foto| foto.ut == regi)?;
    let ismert: HashSet<&Path> = regi_fotok.iter().map(|foto| foto.ut.as_path()).collect();
    let mut jeloltek = uj_fotok.iter().filter(|foto| {
        foto.meret == eredeti.meret
            && foto.mtime_ns == eredeti.mtime_ns
            && foto.ut.parent() == regi.parent()
            && !ismert.contains(foto.ut.as_path())
    });
    let jelolt = jeloltek.next()?;
    jeloltek.next().is_none().then(|| jelolt.ut.clone())
}

impl Allapot {
    /// A képlista cseréje után (`self.fotok` már az új) átvezeti a nézett és a horgonykép
    /// átnevezését, és a mai útvonalukat adja vissza.
    pub(super) fn atnevezeseket_kovet(
        &mut self,
        regi_fotok: &[Foto],
        utak: [Option<PathBuf>; 2],
    ) -> [Option<PathBuf>; 2] {
        utak.map(|ut| {
            let regi = ut?;
            let Some(uj) = utod(&regi, regi_fotok, &self.fotok) else {
                return Some(regi);
            };
            self.utat_atir(&regi, &uj);
            Some(uj)
        })
    }

    /// Az útvonalhoz kötött adatokat a fájl új nevére írja át.
    fn utat_atir(&mut self, regi: &Path, uj: &Path) {
        let par = (regi.to_path_buf(), uj.to_path_buf());
        // a nézett kép és a horgony lehet ugyanaz: egy átnevezés egyszer kerül a sorba
        if self.atnevezesek.0.last() != Some(&par) {
            self.atnevezesek.0.push(par);
        }
        for halmaz in [&mut self.csillagos_kepek, &mut self.szerkesztett_kepek] {
            if halmaz.remove(regi) {
                halmaz.insert(uj.to_path_buf());
            }
        }
        if let Some(adat) = self.felirat_adatok.remove(regi.as_os_str()) {
            self.felirat_adatok.insert(uj.as_os_str().to_owned(), adat);
        }
        if let Some(mentes) = self.fuggoben_szerkesztesek.remove(regi) {
            self.fuggoben_szerkesztesek.insert(uj.to_path_buf(), mentes);
        }
        self.rejtett_utat_atir(regi, uj);
    }

    pub(crate) fn szerkesztes_mentese_befejezodott(
        &mut self,
        ut: &std::path::Path,
        sorszam: u64,
        sikeres: bool,
    ) {
        if !sikeres {
            return;
        }
        // a régi néven azóta új kép állhat: a sorszám dönti el, melyiké a mentés
        for ut in [ut.to_path_buf(), self.mai_ut(ut.to_path_buf(), 0)] {
            let fuggo = self.fuggoben_szerkesztesek.get(&ut);
            if fuggo.is_some_and(|(aktualis, _, _)| *aktualis == sorszam) {
                self.fuggoben_szerkesztesek.remove(&ut);
                return;
            }
        }
    }

    /// Az eddig észlelt átnevezések száma; a függő adat ehhez viszonyítva kéri a mai útvonalát.
    pub(crate) fn atnevezesek_szama(&self) -> usize {
        self.atnevezesek.0.len()
    }

    /// Az `ettol` sorszám óta történt átnevezések után érvényes útvonal.
    pub(crate) fn mai_ut(&self, ut: PathBuf, ettol: usize) -> PathBuf {
        self.atnevezesek.0.iter().skip(ettol).fold(
            ut,
            |ut, (regi, uj)| {
                if *regi == ut {
                    uj.clone()
                } else {
                    ut
                }
            },
        )
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn foto(ut: &str, meret: u64) -> Foto {
        Foto {
            ut: PathBuf::from(ut),
            meret,
            mtime_ns: 5,
        }
    }

    #[test]
    fn az_utod_ugyanabban_a_mappaban_az_egyetlen_azonos_meretu_uj_fajl() {
        let regi = [foto("/a/egy.jpg", 1), foto("/a/ket.jpg", 1)];
        let uj = [foto("/a/ket.jpg", 1), foto("/a/uj.jpg", 1)];
        let talalt = utod(Path::new("/a/egy.jpg"), &regi, &uj);
        assert_eq!(talalt, Some(PathBuf::from("/a/uj.jpg")));
        // megmaradt kép, más mappa vagy más méret: nincs átnevezés
        assert_eq!(utod(Path::new("/a/ket.jpg"), &regi, &uj), None);
        for masik in [foto("/b/uj.jpg", 1), foto("/a/uj.jpg", 2)] {
            assert_eq!(utod(Path::new("/a/egy.jpg"), &regi, &[masik]), None);
        }
    }

    #[test]
    fn ket_jeloltnel_nincs_parositas() {
        let regi = [foto("/a/egy.jpg", 1)];
        let uj = [foto("/a/uj.jpg", 1), foto("/a/masolat.jpg", 1)];
        assert_eq!(utod(Path::new("/a/egy.jpg"), &regi, &uj), None);
    }
}
