//! Az átnevezett kép ugyanaz a fotó (#718): a bejárás egy eltűnt és egy új útvonalat ad. Ez a
//! modul párosítja őket, hogy a néző ne „másik fotóként” bánjon a fájllal.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Weak;

use super::Allapot;
use crate::athelyezes::mappa::atirt_ut;
use crate::kepalairas_mentes::atvitel::FeliratKoveto;
use crate::kepalairas_mentes::{FeliratIro, Keres};
use crate::munkasok::Foto;

/// Az észlelt átnevezések (régi, új) sorban; a függő adatok ezeken követik az útvonalukat.
/// Mellettük a saját átnevezés és a késve kiírt felirat párosítása (#922).
#[derive(Default)]
pub(super) struct Atnevezesek {
    parok: Vec<(PathBuf, PathBuf)>,
    felirat: FeliratKoveto,
}

/// Az átnevezett képek (régi, új) párjai: egy eltűnt kép utódja ugyanabban a mappában az egyetlen
/// új, azonos méretű és idejű fájl. Több jelöltnél, vagy ha két eltűnt képnek ugyanaz volna az
/// utódja, nincs párosítás. A lista hosszával arányos idejű: tömeges átnevezés után is fut.
fn atnevezettek(regi_fotok: &[Foto], uj_fotok: &[Foto]) -> Vec<(PathBuf, PathBuf)> {
    fn utak(fotok: &[Foto]) -> HashSet<&Path> {
        fotok.iter().map(|foto| foto.ut.as_path()).collect()
    }
    fn kulcs(foto: &Foto) -> (Option<&Path>, u64, i128) {
        (foto.ut.parent(), foto.meret, foto.mtime_ns)
    }
    let (regi_utak, uj_utak) = (utak(regi_fotok), utak(uj_fotok));
    let mut ujak: HashMap<_, Vec<&Path>> = HashMap::new();
    for foto in uj_fotok {
        if !regi_utak.contains(foto.ut.as_path()) {
            ujak.entry(kulcs(foto)).or_default().push(&foto.ut);
        }
    }
    if ujak.is_empty() {
        return Vec::new();
    }
    let eltuntek: Vec<&Foto> = regi_fotok
        .iter()
        .filter(|foto| !uj_utak.contains(foto.ut.as_path()))
        .collect();
    let mut eltunt_db: HashMap<_, usize> = HashMap::new();
    for foto in &eltuntek {
        *eltunt_db.entry(kulcs(foto)).or_default() += 1;
    }
    eltuntek
        .into_iter()
        .filter(|foto| eltunt_db.get(&kulcs(foto)) == Some(&1))
        .filter_map(|foto| match ujak.get(&kulcs(foto))?.as_slice() {
            [uj] => Some((foto.ut.clone(), uj.to_path_buf())),
            _ => None,
        })
        .collect()
}

impl Allapot {
    /// A képlista cseréje után (`self.fotok` már az új) átvezeti az átnevezett fájlok
    /// adatait, és visszaadja a nézett és a horgonykép mai útvonalát.
    pub(super) fn atnevezeseket_kovet(
        &mut self,
        regi_fotok: &[Foto],
        utak: [Option<PathBuf>; 2],
    ) -> [Option<PathBuf>; 2] {
        let atnevezettek = atnevezettek(regi_fotok, &self.fotok);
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

    /// Az áthelyezett mappa (#937) képei ugyanazok a fotók az új útvonalon: a betöltött
    /// bélyegkép, a kijelölés és az útvonalhoz kötött adatok megmaradnak.
    pub(crate) fn mappat_atir(&mut self, regi: &Path, uj: &Path) {
        let parok: Vec<(usize, PathBuf)> = self
            .fotok
            .iter()
            .enumerate()
            .filter_map(|(id, foto)| atirt_ut(&foto.ut, regi, uj).map(|cel| (id, cel)))
            .collect();
        for (id, cel) in parok {
            let Some(foto) = self.fotok.get_mut(id) else {
                continue;
            };
            let korabbi = std::mem::replace(&mut foto.ut, cel.clone());
            self.utat_atir(&korabbi, &cel);
        }
        // a szűrt vagy másik nézet miatt láthatatlan képek útvonalai is kövessék a mappát
        self.csillagos_kepek = std::mem::take(&mut self.csillagos_kepek)
            .into_iter()
            .map(|ut| atirt_ut(&ut, regi, uj).unwrap_or(ut))
            .collect();
        self.szerkesztett_kepek = std::mem::take(&mut self.szerkesztett_kepek)
            .into_iter()
            .map(|ut| atirt_ut(&ut, regi, uj).unwrap_or(ut))
            .collect();
        self.felirat_adatok = std::mem::take(&mut self.felirat_adatok)
            .into_iter()
            .map(|(kulcs, adat)| {
                let uj_kulcs =
                    atirt_ut(Path::new(&kulcs), regi, uj).map_or(kulcs, PathBuf::into_os_string);
                (uj_kulcs, adat)
            })
            .collect();
        self.fuggoben_szerkesztesek = std::mem::take(&mut self.fuggoben_szerkesztesek)
            .into_iter()
            .map(|(ut, ertek)| (atirt_ut(&ut, regi, uj).unwrap_or(ut), ertek))
            .collect();
        // a mappafejlécek dátuma és leírása mappaútvonal szerint áll
        for terkep in [&mut self.datumok, &mut self.leirasok] {
            *terkep = std::mem::take(terkep)
                .into_iter()
                .map(|(ut, ertek)| (atirt_ut(&ut, regi, uj).unwrap_or(ut), ertek))
                .collect();
        }
    }

    /// Az útvonalhoz kötött adatokat a fájl új nevére írja át.
    fn utat_atir(&mut self, regi: &Path, uj: &Path) {
        let par = (regi.to_path_buf(), uj.to_path_buf());
        // a nézett kép és a horgony lehet ugyanaz: egy átnevezés egyszer kerül a sorba
        if self.atnevezesek.parok.last() != Some(&par) {
            self.atnevezesek.parok.push(par);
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
        self.gyorsnezo_utat_atir(regi, uj);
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
        self.atnevezesek.parok.len()
    }

    /// Az `ettol` sorszám óta történt átnevezések után érvényes útvonal.
    pub(crate) fn mai_ut(&self, ut: PathBuf, ettol: usize) -> PathBuf {
        self.atnevezesek
            .parok
            .iter()
            .skip(ettol)
            .fold(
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

    pub(crate) fn felirat_iro_beallit(&mut self, iro: Weak<FeliratIro>) {
        self.atnevezesek.felirat.iro_beallit(iro);
    }

    /// Az átnevező párbeszéd ezeket a képeket nevezi át.
    pub(crate) fn sajat_atnevezes_indul(&mut self, utak: &[PathBuf]) {
        self.atnevezesek.felirat.atnevezes_indul(utak);
    }

    /// Az átnevező párbeszéd ténylegesen átnevezett (régi, új) párjai.
    pub(crate) fn sajat_atnevezes_kesz(&mut self, parok: &[(PathBuf, PathBuf)]) {
        self.atnevezesek.felirat.atnevezes_kesz(parok);
    }

    /// Egy sikeres feliratmentés: ha a saját átnevezés miatt a régi néven kötött ki, az új
    /// névre megy át. Más program átnevezése után az ini nem íródik át (PicasaPy, mérve).
    pub(crate) fn felirat_kiirva(&mut self, keres: &Keres, eltunt: bool) {
        let kereskor = keres.ettol.min(self.atnevezesek.parok.len());
        let Atnevezesek { parok, felirat } = &mut self.atnevezesek;
        felirat.mentes_lefutott(&keres.ut, &keres.szoveg, eltunt, &parok[..kereskor]);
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

    fn par(regi: &str, uj: &str) -> (PathBuf, PathBuf) {
        (PathBuf::from(regi), PathBuf::from(uj))
    }

    #[test]
    fn az_utod_ugyanabban_a_mappaban_az_egyetlen_azonos_meretu_uj_fajl() {
        let regi = [foto("/a/egy.jpg", 1, 5), foto("/a/ket.jpg", 1, 5)];
        let uj = [foto("/a/ket.jpg", 1, 5), foto("/a/uj.jpg", 1, 5)];
        let vart = [par("/a/egy.jpg", "/a/uj.jpg")];
        assert_eq!(atnevezettek(&regi, &uj), vart);
        // más mappa, más méret vagy más módosítási idő: törlés és független új fájl, nem átnevezés
        for masik in [
            foto("/b/uj.jpg", 1, 5),
            foto("/a/uj.jpg", 2, 5),
            foto("/a/uj.jpg", 1, 6),
        ] {
            let uj = [foto("/a/ket.jpg", 1, 5), masik];
            assert_eq!(atnevezettek(&regi, &uj), []);
        }
        // az eltérő módosítási idejű másik új fájl nem akadályozza a párosítást
        let vegyes = [
            foto("/a/ket.jpg", 1, 5),
            foto("/a/uj.jpg", 1, 5),
            foto("/a/mas.jpg", 1, 6),
        ];
        assert_eq!(atnevezettek(&regi, &vegyes), vart);
    }

    #[test]
    fn ket_eltunt_kep_nem_kaphatja_ugyanazt_az_uj_nevet() {
        let regi = [
            foto("/a/egy.jpg", 1, 5),
            foto("/a/ket.jpg", 1, 5),
            foto("/a/harom.jpg", 2, 5),
        ];
        let uj = [foto("/a/uj.jpg", 1, 5), foto("/a/masik.jpg", 2, 5)];
        let vart = [par("/a/harom.jpg", "/a/masik.jpg")];
        assert_eq!(atnevezettek(&regi, &uj), vart);
    }

    #[test]
    fn az_athelyezett_mappa_adatai_az_uj_utra_allnak() {
        let mut allapot = Allapot::uj(4, std::sync::Arc::new(crate::feladat::Sorban::uj()));
        let (regi, uj) = (Path::new("/a/nyar"), Path::new("/b/nyar"));
        allapot.fotok = vec![
            foto("/a/nyar/al/egy.jpg", 1, 5),
            foto("/a/nyar 2/ket.jpg", 1, 5),
        ];
        allapot.csillagos_kepek.insert("/a/nyar/al/egy.jpg".into());
        allapot.datumok.insert(regi.to_path_buf(), "2024".into());

        allapot.mappat_atir(regi, uj);

        assert_eq!(allapot.fotok[0].ut, Path::new("/b/nyar/al/egy.jpg"));
        assert_eq!(allapot.fotok[1].ut, Path::new("/a/nyar 2/ket.jpg"));
        assert!(allapot
            .csillagos_kepek
            .contains(Path::new("/b/nyar/al/egy.jpg")));
        assert_eq!(allapot.csillagos_kepek.len(), 1);
        assert!(allapot.datumok.contains_key(uj));
    }

    #[test]
    fn ket_jeloltnel_nincs_parositas() {
        let regi = [foto("/a/egy.jpg", 1, 5)];
        let uj = [foto("/a/uj.jpg", 1, 5), foto("/a/masolat.jpg", 1, 5)];
        assert_eq!(atnevezettek(&regi, &uj), []);
    }

    #[test]
    fn minden_atnevezett_kep_a_sajat_uj_nevet_kapja() {
        let lista = |elotag: &str| -> Vec<Foto> {
            (0..20_000)
                .map(|i| foto(&format!("/a/{elotag}{i}.jpg"), i, 5))
                .collect()
        };
        let parok = atnevezettek(&lista("regi"), &lista("uj"));
        assert_eq!(parok.len(), 20_000);
        for (i, kapott) in parok.iter().enumerate() {
            assert_eq!(
                *kapott,
                par(&format!("/a/regi{i}.jpg"), &format!("/a/uj{i}.jpg")),
                "a {i}. pár"
            );
        }
    }
}
