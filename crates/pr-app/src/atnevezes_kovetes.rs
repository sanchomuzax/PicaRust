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

/// Két eltűnt kép nem lehet ugyanannak az új fájlnak az elődje: ilyenkor egyik sem párosul.
fn egyertelmuek(parok: &mut Vec<(PathBuf, PathBuf)>) {
    let ujak: Vec<PathBuf> = parok.iter().map(|(_, uj)| uj.clone()).collect();
    parok.retain(|(_, uj)| ujak.iter().filter(|masik| *masik == uj).count() == 1);
}

impl Allapot {
    /// A képlista cseréje után (`self.fotok` már az új) átvezeti az átnevezett fájlok
    /// adatait, és visszaadja a nézett és a horgonykép mai útvonalát.
    pub(super) fn atnevezeseket_kovet(
        &mut self,
        regi_fotok: &[Foto],
        utak: [Option<PathBuf>; 2],
    ) -> [Option<PathBuf>; 2] {
        let mut atnevezettek: Vec<(PathBuf, PathBuf)> = Vec::new();
        let regi_utak: HashSet<&Path> = regi_fotok.iter().map(|foto| foto.ut.as_path()).collect();
        let uj_szulok: HashSet<Option<&Path>> = self
            .fotok
            .iter()
            .filter(|foto| !regi_utak.contains(foto.ut.as_path()))
            .map(|foto| foto.ut.parent())
            .collect();
        if !uj_szulok.is_empty() {
            let uj_utak: HashSet<&Path> = self.fotok.iter().map(|foto| foto.ut.as_path()).collect();
            for foto in regi_fotok {
                let regi = foto.ut.as_path();
                if uj_utak.contains(regi) || !uj_szulok.contains(&regi.parent()) {
                    continue;
                }
                if let Some(uj) = utod(regi, regi_fotok, &self.fotok) {
                    atnevezettek.push((regi.to_path_buf(), uj));
                }
            }
        }
        egyertelmuek(&mut atnevezettek);
        for (regi, uj) in &atnevezettek {
            self.utat_atir(regi, uj);
        }
        utak.map(|ut| {
            let regi = ut?;
            let uj = atnevezettek
                .iter()
                .find(|(r, _)| *r == regi)
                .map(|(_, u)| u.clone());
            Some(uj.unwrap_or(regi))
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

    /// A lefutott mentés függő szerkesztését veszi ki. A képet közben átnevezhették, a régi néven
    /// pedig új kép állhat, ezért a sorszám azonosít, nem az útvonal.
    pub(crate) fn szerkesztes_mentese_befejezodott(&mut self, sorszam: u64, sikeres: bool) {
        if sikeres {
            self.fuggoben_szerkesztesek
                .retain(|_, (fuggo, _, _)| *fuggo != sorszam);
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

    fn foto(ut: &str, meret: u64, mtime_ns: i128) -> Foto {
        Foto {
            ut: PathBuf::from(ut),
            meret,
            mtime_ns,
        }
    }

    #[test]
    fn az_utod_ugyanabban_a_mappaban_az_egyetlen_azonos_meretu_uj_fajl() {
        let regi = [foto("/a/egy.jpg", 1, 5), foto("/a/ket.jpg", 1, 5)];
        let uj = [foto("/a/ket.jpg", 1, 5), foto("/a/uj.jpg", 1, 5)];
        let talalt = utod(Path::new("/a/egy.jpg"), &regi, &uj);
        assert_eq!(talalt, Some(PathBuf::from("/a/uj.jpg")));
        // megmaradt kép, más mappa, más méret vagy más módosítási idő: nincs átnevezés
        assert_eq!(utod(Path::new("/a/ket.jpg"), &regi, &uj), None);
        for masik in [
            foto("/b/uj.jpg", 1, 5),
            foto("/a/uj.jpg", 2, 5),
            foto("/a/uj.jpg", 1, 6),
        ] {
            assert_eq!(utod(Path::new("/a/egy.jpg"), &regi, &[masik]), None);
        }
        // az eltérő módosítási idejű másik új fájl nem akadályozza a párosítást
        let vegyes = [foto("/a/uj.jpg", 1, 5), foto("/a/mas.jpg", 1, 6)];
        assert_eq!(
            utod(Path::new("/a/egy.jpg"), &regi, &vegyes),
            Some(PathBuf::from("/a/uj.jpg"))
        );
    }

    #[test]
    fn ket_eltunt_kep_nem_kaphatja_ugyanazt_az_uj_nevet() {
        let par = |regi: &str, uj: &str| (PathBuf::from(regi), PathBuf::from(uj));
        let mut parok = vec![
            par("/a/egy.jpg", "/a/uj.jpg"),
            par("/a/ket.jpg", "/a/uj.jpg"),
            par("/a/harom.jpg", "/a/masik.jpg"),
        ];
        egyertelmuek(&mut parok);
        assert_eq!(parok, [par("/a/harom.jpg", "/a/masik.jpg")]);
    }

    #[test]
    fn ket_jeloltnel_nincs_parositas() {
        let regi = [foto("/a/egy.jpg", 1, 5)];
        let uj = [foto("/a/uj.jpg", 1, 5), foto("/a/masolat.jpg", 1, 5)];
        assert_eq!(utod(Path::new("/a/egy.jpg"), &regi, &uj), None);
    }
}
