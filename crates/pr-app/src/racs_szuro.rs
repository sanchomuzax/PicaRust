//! A rács szűkítése (#355): keresés vagy szűrőgomb közben a rács csak a találatokat mutatja,
//! ugyanazzal a mappánkénti elrendezéssel. A képek azonosítója nem változik: szűrés közben a
//! képsorok a látszó képek listájának helyeire mutatnak.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::Allapot;
use crate::elrendezes::{self, SorTipus, Tartomany};

/// A rács érvényes szűrése. Szűrés nélkül a két lista üres, és a hely maga az azonosító.
#[derive(Default)]
pub(super) struct Szures {
    talalatok: Option<HashSet<PathBuf>>,
    /// Az összes keresési találat száma, mappára szűkítve is ennyi marad (#1115).
    osszes_talalat_db: usize,
    rejtettek: HashSet<PathBuf>,
    /// Azok a rejtettek, amelyeket a kép saját `hidden` jelzője rejt, nem a mappájuk.
    sajat_rejtettek: HashSet<PathBuf>,
    /// Az előző teljes rejtettmappa-lista, amiből az azonnali rácsváltozás különbsége számolható.
    rejtett_mappak: HashSet<PathBuf>,
    rejtettek_latszanak: bool,
    /// A bezárt gyűjtemények mappái: a képeik egyik nézetben sem látszanak.
    zart: HashSet<PathBuf>,
    /// A látszó képek azonosítói mappánként egymás után. Keresés és szűrőgomb közben a mappán
    /// belül a fájlnév bájtsorrendje áll (PicasaPy `ORDER BY f.path, p.name`), különben a
    /// könyvtáré.
    lathato: Vec<usize>,
    /// Azonosítónként a hely a `lathato` listában; `None`, ha a kép nem látszik.
    helyek: Vec<Option<usize>>,
    /// Mappánként a látszó képek helye a `lathato` listában.
    mappankent: Vec<Tartomany>,
    /// A nézett kép utoljára látszó sorszáma a látszó listában.
    nezo_sorszam: Option<usize>,
    /// A filmszalag közepén álló fénykép azonosítója, amíg a nézett kép szűrt.
    nezo_horgony_id: Option<usize>,
    /// A nézett fényképet szűrő rejti, ezért a nagy kép még a korábbi maradt.
    nezo_rejtett: bool,
}

impl Allapot {
    /// Kiüríti a memóriában tartott bélyegképeket és függő kéréseket (#874).
    pub(crate) fn belyegkep_memoria_urites(&mut self) {
        self.kepek.clear();
        self.kep_sorrend.clear();
        self.kert.clear();
    }

    #[cfg(test)]
    pub(crate) fn belyegkep_memoria_db(&self) -> usize {
        self.kepek.len()
    }

    /// Explicit megnyitásnál a választott képre állítja a filmszalag horgonyát. Kiszűrt kép
    /// megnyitásakor (átnevezés keresés közben) a korábbi sorszám marad, különben a sáv kiürülne.
    pub(super) fn nezo_megnyitas(&mut self, id: usize) {
        let hely = self.foto_helye(id);
        self.szures.nezo_sorszam = hely.or(self.szures.nezo_sorszam);
        self.szures.nezo_horgony_id = hely.map(|_| id);
        self.szures.nezo_rejtett = false;
    }

    /// A rács a megadott útvonalú képekre szűkül; `None` a teljes képtár.
    pub(crate) fn szurd(&mut self, talalatok: Option<HashSet<PathBuf>>) {
        self.szures.osszes_talalat_db = talalatok.as_ref().map_or(0, HashSet::len);
        self.szures.talalatok = talalatok;
        self.valtozat += 1;
        self.elrendez();
    }

    pub(crate) fn szurt(&self) -> bool {
        self.szures.talalatok.is_some()
    }

    /// Az összes keresési találat száma, mappára szűkítve is (#1002, #1115): a keresés
    /// mentésének kérdése mindig ezt számolja, nem a látható részt.
    pub(crate) fn talalat_db(&self) -> usize {
        self.szures.osszes_talalat_db
    }

    /// A szűkítés előtti összes találatszám rögzítése a szűkített rács mellé (#1115).
    pub(crate) fn talalat_db_beallit(&mut self, db: usize) {
        self.szures.osszes_talalat_db = db;
    }

    pub(crate) fn racs_szurt(&self) -> bool {
        self.szures.talalatok.is_some()
            || !self.szures.zart.is_empty()
            || (!self.szures.rejtettek_latszanak && !self.szures.rejtettek.is_empty())
    }

    /// Igaz, ha a bezárt mappák köre változott.
    pub(crate) fn zart_mappak_beallit(&mut self, zart: HashSet<PathBuf>) -> bool {
        if self.szures.zart == zart {
            return false;
        }
        self.szures.zart = zart;
        self.valtozat += 1;
        self.elrendez();
        true
    }

    #[cfg(test)]
    pub(crate) fn rejtettek_beallit(&mut self, rejtettek: HashSet<PathBuf>) {
        self.rejtett_adatok_beallit(rejtettek.clone(), rejtettek);
    }

    /// Az összes rejtett kép, és közülük azok, amelyeket a saját jelzőjük rejt.
    pub(crate) fn rejtett_adatok_beallit(
        &mut self,
        rejtettek: HashSet<PathBuf>,
        sajat_rejtettek: HashSet<PathBuf>,
    ) -> bool {
        if self.szures.rejtettek == rejtettek && self.szures.sajat_rejtettek == sajat_rejtettek {
            return false;
        }
        self.szures.rejtettek = rejtettek;
        self.szures.sajat_rejtettek = sajat_rejtettek;
        self.valtozat += 1;
        self.elrendez();
        true
    }

    /// Saját elrejtés (pl. sérült kép) azonnali átvezetése a rácsszűrőn (#987).
    pub(crate) fn sajat_rejtett_hozzaad(&mut self, utak: &[PathBuf]) -> bool {
        let mut valtozott = false;
        for ut in utak {
            valtozott |= self.szures.rejtettek.insert(ut.clone());
            valtozott |= self.szures.sajat_rejtettek.insert(ut.clone());
        }
        if valtozott {
            self.valtozat += 1;
            self.elrendez();
        }
        valtozott
    }

    pub(crate) fn rejtett_mappak_beallit(&mut self, mappak: HashSet<PathBuf>) {
        self.szures.rejtett_mappak = mappak;
    }

    /// A rejtett mappák azonnali felületi hatása; a mappák `.picasa.ini`-je ettől még külön íródik.
    pub(crate) fn rejtett_utakat_mappa_alapjan(
        &mut self,
        mappak: &HashSet<PathBuf>,
    ) -> (HashSet<PathBuf>, HashSet<PathBuf>) {
        let sajat = self.szures.sajat_rejtettek.clone();
        let korabbi = std::mem::replace(&mut self.szures.rejtett_mappak, mappak.clone());
        let elrejtett = mappak.difference(&korabbi).collect::<HashSet<_>>();
        let megjelenitett = korabbi.difference(mappak).collect::<HashSet<_>>();
        let mut rejtettek = self.szures.rejtettek.clone();
        rejtettek.retain(|ut| {
            sajat.contains(ut)
                || !megjelenitett
                    .iter()
                    .any(|mappa| ut.parent() == Some(mappa.as_path()))
        });
        rejtettek.extend(
            self.fotok
                .iter()
                .filter(|foto| {
                    elrejtett
                        .iter()
                        .any(|mappa| foto.ut.parent() == Some(mappa.as_path()))
                })
                .map(|foto| foto.ut.clone()),
        );
        (rejtettek, sajat)
    }

    #[cfg(test)]
    pub(crate) fn rejtett_e(&self, ut: &Path) -> bool {
        self.szures.rejtettek.contains(ut)
    }

    /// A cella halványítása: a PicasaPy csak a kép saját jelzőjét nézi, a rejtett mappáét nem.
    pub(super) fn halvany_e(&self, ut: &Path) -> bool {
        self.szures.sajat_rejtettek.contains(ut)
    }

    pub(crate) fn rejtettek_latszanak(&mut self, latszanak: bool) {
        if self.szures.rejtettek_latszanak == latszanak {
            return;
        }
        self.szures.rejtettek_latszanak = latszanak;
        self.valtozat += 1;
        self.elrendez();
    }

    /// Nem rejtett, és nincs zárt gyűjteményben: a keresés a darabszámával sem árulhatja el.
    fn megmutathato(&self, ut: &Path) -> bool {
        (self.szures.rejtettek_latszanak || !self.szures.rejtettek.contains(ut))
            && !ut
                .parent()
                .is_some_and(|szulo| self.szures.zart.contains(szulo))
    }

    /// A találatok közül a megmutathatók száma, a rács szűkítésétől függetlenül (#1115).
    pub(crate) fn megmutathato_db(&self, talalatok: &HashSet<PathBuf>) -> usize {
        self.fotok
            .iter()
            .filter(|foto| talalatok.contains(&foto.ut) && self.megmutathato(&foto.ut))
            .count()
    }

    /// A rácsban látszó képek száma.
    pub(crate) fn lathato_db(&self) -> usize {
        if self.racs_szurt() {
            self.szures.lathato.len()
        } else {
            self.fotok.len()
        }
    }

    pub(super) fn elrendez(&mut self) {
        self.sorok = self.sorok_oszlopra(self.oszlop);
    }

    /// A sorok a megadott oszlopszámmal; szűrés közben a találat nélküli mappa kimarad.
    pub(super) fn sorok_oszlopra(&mut self, oszlop: usize) -> Vec<SorTipus> {
        if !self.racs_szurt() {
            return elrendezes::sorok(&self.tartomanyok(), oszlop);
        }
        let mut lathato = Vec::new();
        let mut mappankent = Vec::with_capacity(self.mappak.len());
        for mappa in &self.mappak {
            let Tartomany { elso, db } = mappa.tartomany;
            let eddig = lathato.len();
            lathato.extend((elso..elso + db).filter(|id| {
                self.fotok.get(*id).is_some_and(|foto| {
                    self.szures
                        .talalatok
                        .as_ref()
                        .is_none_or(|talalatok| talalatok.contains(&foto.ut))
                        && self.megmutathato(&foto.ut)
                })
            }));
            if self.szures.talalatok.is_some() {
                // a találatokat a mappa kézi sorrendje nem rendezi (PicasaPy `is_active`, #935)
                lathato[eddig..]
                    .sort_by_key(|&id| self.fotok.get(id).map(|foto| foto.ut.file_name()));
            }
            mappankent.push(Tartomany {
                elso: eddig,
                db: lathato.len() - eddig,
            });
        }
        let mut helyek = vec![None; self.fotok.len()];
        for (hely, &id) in lathato.iter().enumerate() {
            if let Some(cel) = helyek.get_mut(id) {
                *cel = Some(hely);
            }
        }
        self.szures.helyek = helyek;
        let mut sorok = elrendezes::sorok(&mappankent, oszlop);
        sorok.retain(|sor| match sor {
            SorTipus::Fejlec { mappa } => mappankent.get(*mappa).is_some_and(|t| t.db > 0),
            SorTipus::Kepek { .. } => true,
        });
        self.szures.lathato = lathato;
        self.szures.mappankent = mappankent;
        sorok
    }

    /// A rács egy helyén álló kép azonosítója.
    pub(crate) fn foto_a_helyen(&self, hely: usize) -> Option<usize> {
        if self.racs_szurt() {
            self.szures.lathato.get(hely).copied()
        } else {
            (hely < self.fotok.len()).then_some(hely)
        }
    }

    /// A kép helye a rácsban; `None`, ha a szűrés elrejti.
    pub(crate) fn foto_helye(&self, id: usize) -> Option<usize> {
        if self.racs_szurt() {
            self.szures.helyek.get(id).copied().flatten()
        } else {
            (id < self.fotok.len()).then_some(id)
        }
    }

    /// Keresés közben a Shift-tartomány a látott sorrendet követi: a horgonytól a kattintott
    /// képig, a horgony mappájának látszó képeire vágva. Visszaadja a tartományt és a végét.
    pub(crate) fn latszo_tartomany(
        &self,
        horgony: usize,
        cel: usize,
    ) -> Option<(Vec<usize>, usize)> {
        let (mappa, adat) = self.mappak.iter().enumerate().find(|(_, m)| {
            (m.tartomany.elso..m.tartomany.elso + m.tartomany.db).contains(&horgony)
        })?;
        let latszo = self.szurt_csoport_idk(mappa);
        let helye = |keresett: usize| latszo.iter().position(|&id| id == keresett);
        let tol = helye(horgony)?;
        let ig = if cel < adat.tartomany.elso {
            0
        } else if cel >= adat.tartomany.elso + adat.tartomany.db {
            latszo.len().checked_sub(1)?
        } else {
            helye(cel)?
        };
        let veg = *latszo.get(ig)?;
        Some((latszo.get(tol.min(ig)..=tol.max(ig))?.to_vec(), veg))
    }

    /// Megjegyzi a filmszalag középső képét; szűrőváltáskor az azonosítóját őrzi.
    pub(crate) fn nezo_helyet_jegyez(&mut self) {
        let Some(id) = self.nezett else { return };
        if let Some(hely) = self.foto_helye(id) {
            if self.szures.nezo_rejtett {
                if let Some(horgony_hely) = self
                    .szures
                    .nezo_horgony_id
                    .and_then(|horgony| self.foto_helye(horgony))
                {
                    self.szures.nezo_sorszam = Some(horgony_hely);
                    return;
                }
                self.szures.nezo_rejtett = false;
            }
            self.szures.nezo_sorszam = Some(hely);
            self.szures.nezo_horgony_id = Some(id);
        } else if let Some(horgony_hely) = self
            .szures
            .nezo_horgony_id
            .and_then(|horgony| self.foto_helye(horgony))
        {
            self.szures.nezo_sorszam = Some(horgony_hely);
        } else if let Some(hely) = self.szures.nezo_sorszam {
            self.szures.nezo_horgony_id = self.foto_a_helyen(hely);
            self.szures.nezo_rejtett = self.szures.nezo_horgony_id.is_some();
        }
    }

    /// A néző helye a látszó listában: a stabil horgonyé vagy a nézett képé.
    pub(crate) fn nezo_helye(&self) -> Option<usize> {
        let id = self.nezett?;
        if self.szures.nezo_rejtett {
            self.szures
                .nezo_horgony_id
                .and_then(|horgony| self.foto_helye(horgony))
                .or(self.szures.nezo_sorszam)
        } else {
            self.foto_helye(id).or(self.szures.nezo_sorszam)
        }
    }

    /// Az a kép, amelyre a filmszalag, a nyilak, az állapotsor és a törlés támaszkodik.
    pub(crate) fn nezo_horgony(&self) -> Option<usize> {
        self.nezett?;
        self.szures
            .nezo_horgony_id
            .filter(|&id| self.foto_helye(id).is_some())
            .or_else(|| self.foto_a_helyen(self.nezo_helye()?))
    }

    /// A filmszalag közepén álló kép sorszáma, amíg a nézett kép szűrt; egyébként nincs.
    pub(crate) fn nezo_rejtett_hely(&self) -> Option<usize> {
        self.szures
            .nezo_rejtett
            .then(|| self.nezo_helye())
            .flatten()
    }

    /// A PicasaPy a lista változása után a sáv közepén álló képet azonosító szerint keresi meg, és
    /// a nagy kép akkor vált rá, ha a sorszáma eltolódott (futó PicasaPy-ban mérve, #718). A
    /// visszaadott azonosító az újratöltendő kép.
    pub(crate) fn nezo_eltolt_horgonyra_valt(&mut self, regi_hely: Option<usize>) -> Option<usize> {
        let regi_hely = regi_hely?;
        let horgony = self
            .szures
            .nezo_horgony_id
            .filter(|_| self.szures.nezo_rejtett)?;
        let uj_hely = self.foto_helye(horgony)?;
        if uj_hely == regi_hely {
            return None;
        }
        self.szures.nezo_sorszam = Some(uj_hely);
        self.szures.nezo_rejtett = false;
        let valtott = (self.nezett != Some(horgony)).then_some(horgony);
        self.nezett = Some(horgony);
        valtott
    }

    /// A horgonykép útja a képlista cseréje előtt, hogy utána is követhető legyen.
    pub(super) fn horgony_utja(&mut self) -> Option<PathBuf> {
        self.nezo_helyet_jegyez();
        self.nezo_celkep_ut()
    }

    /// A néző képre ható parancsainak közös célképe: a filmszalag közepén álló kép (PicasaPy
    /// `currentIndex`), rejtett nézett képnél is.
    pub(crate) fn nezo_celkep_ut(&self) -> Option<PathBuf> {
        Some(self.fotok.get(self.nezo_horgony()?)?.ut.clone())
    }

    /// Az átnevezett rejtett kép az új néven is rejtett marad.
    pub(super) fn rejtett_utat_atir(&mut self, regi: &Path, uj: &Path) {
        let szures = &mut self.szures;
        for halmaz in [&mut szures.rejtettek, &mut szures.sajat_rejtettek] {
            if halmaz.remove(regi) {
                halmaz.insert(uj.to_path_buf());
            }
        }
    }

    /// A képlista cseréje után a horgony ugyanazon a képen marad. Ha a nézett kép eltűnt, csak
    /// látható kép léphet a helyére; ha nincs ilyen, nincs nézett kép (a nagy kép látszik tovább),
    /// így a később érkező sem nyílik meg magától (#718).
    pub(super) fn nezot_igazit(
        &mut self,
        eltunt: bool,
        uj_horgony: Option<usize>,
        regi_hely: Option<usize>,
    ) {
        if !self.racs_szurt() {
            // szűretlen rácsban a horgony a nézett kép; a csere előtti azonosító elavult
            self.szures.nezo_horgony_id = None;
            self.szures.nezo_rejtett = false;
            return;
        }
        let horgony = uj_horgony
            .filter(|&id| self.foto_helye(id).is_some())
            .or_else(|| {
                self.szures.nezo_horgony_id = None;
                self.foto_a_helyen(self.szures.nezo_sorszam?)
            });
        self.szures.nezo_horgony_id = horgony;
        // a kép nélkül maradt sorszám is megmarad, mint a PicasaPy `currentIndex`-e: a sáv üres
        if let Some(id) = horgony {
            self.szures.nezo_sorszam = self.foto_helye(id);
        }
        let kiszurt = self.nezett.is_some_and(|id| self.foto_helye(id).is_none());
        if kiszurt {
            // kiszűrt nézett képnél a sorszám későbbi eltolódása a nagy képet is váltja
            self.szures.nezo_rejtett = horgony.is_some();
        }
        // a törölt kép sorszámán egy másik, látszó kép állhat: az sem maradhat a nagy kép
        if eltunt && self.nezett.is_some() {
            self.nezett = horgony;
            self.szures.nezo_rejtett = false;
        }
        self.nezo_eltolt_horgonyra_valt(regi_hely);
    }

    /// A mappa fejlécébe írt képszám: szűrés közben a találatoké.
    pub(crate) fn fejlec_db(&self, mappa: usize) -> usize {
        let teljes = self.mappak.get(mappa).map_or(0, |m| m.teljes_db);
        if !self.racs_szurt() {
            return teljes;
        }
        self.szures.mappankent.get(mappa).map_or(0, |t| t.db)
    }

    /// Szűrés közben egy mappa látható képazonosítói.
    pub(crate) fn szurt_csoport_idk(&self, mappa: usize) -> &[usize] {
        let Some(t) = self.szures.mappankent.get(mappa) else {
            return &[];
        };
        self.szures
            .lathato
            .get(t.elso..t.elso + t.db)
            .unwrap_or(&[])
    }
}

#[cfg(test)]
mod tesztek {
    use std::collections::HashSet;
    use std::path::PathBuf;
    use std::sync::Arc;

    use super::*;
    use crate::feladat::Sorban;
    use crate::tipusok::{Foto, Mappa};
    use pr_scan::Valtozasok;
    use pr_thumbs::belyegkep::Pixelek;
    use slint::Model;

    fn mappa(nev: &str, fotok: &[&str]) -> Mappa {
        Mappa {
            ut: nev.into(),
            nev: nev.to_string(),
            fotok: fotok
                .iter()
                .map(|foto| Foto {
                    ut: PathBuf::from(nev).join(foto),
                    meret: 1,
                    mtime_ns: 1,
                })
                .collect(),
        }
    }

    fn utak(utak: &[&str]) -> Option<HashSet<PathBuf>> {
        Some(utak.iter().map(PathBuf::from).collect())
    }

    #[test]
    fn az_elrejtett_mappa_csak_a_kozvetlen_kepeit_rejti_el() {
        let mut allapot = allapot();
        allapot.hozzaad(mappa("a/b", &["gyerek.jpg"]), 1);
        let mappak = [PathBuf::from("a")].into();

        let (rejtettek, sajat) = allapot.rejtett_utakat_mappa_alapjan(&mappak);

        assert_eq!(
            rejtettek,
            ["a/1", "a/2", "a/3"]
                .into_iter()
                .map(PathBuf::from)
                .collect()
        );
        assert!(sajat.is_empty());
    }

    #[test]
    fn mappa_l3l4_album_nezetbol_az_elotte_rejtett_mappa_is_megmarad() {
        let mut allapot = Allapot::uj(1, Arc::new(Sorban::uj()));
        allapot.hozzaad(mappa("rejtett", &["korabbi.jpg"]), 1);
        allapot.hozzaad(mappa("album", &["album.jpg"]), 1);
        let regi = PathBuf::from("rejtett/korabbi.jpg");
        allapot.rejtett_adatok_beallit([regi.clone()].into(), HashSet::new());
        allapot.rejtett_mappak_beallit([PathBuf::from("rejtett")].into());
        allapot.alkalmaz_valtozasok(&[mappa("album", &["album.jpg"])], &Valtozasok::default());

        let uj_mappak = [PathBuf::from("rejtett"), PathBuf::from("album")].into();
        let (rejtettek, sajat) = allapot.rejtett_utakat_mappa_alapjan(&uj_mappak);

        assert_eq!(rejtettek, [regi, PathBuf::from("album/album.jpg")].into());
        assert!(sajat.is_empty());
    }

    /// Három mappa, két oszlop: az azonosítók 0..=2, 3, 4..=5.
    fn allapot() -> Allapot {
        let mut allapot = Allapot::uj(2, Arc::new(Sorban::uj()));
        for m in [
            mappa("a", &["1", "2", "3"]),
            mappa("b", &["4"]),
            mappa("c", &["5", "6"]),
        ] {
            let db = m.fotok.len();
            allapot.hozzaad(m, db);
        }
        allapot
    }

    /// A rács sorai úgy, ahogy a felület megkapja: fejléc címmel, képsor azonosítókkal.
    fn sorok(allapot: &mut Allapot) -> Vec<String> {
        (0..allapot.sorok.len())
            .filter_map(|i| allapot.sor_adat(i))
            .map(|sor| {
                if sor.fejlec {
                    return sor.cim.to_string();
                }
                (0..sor.cellak.row_count())
                    .filter_map(|c| sor.cellak.row_data(c))
                    .map(|cella| cella.id.to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }

    #[test]
    fn a_fejlecsor_a_mappa_nevet_datumat_es_a_csoportkozt_viszi() {
        let mut allapot = allapot();
        let datum = (PathBuf::from("b"), "2026. január 2., péntek".to_owned());
        let datumok: std::collections::HashMap<_, _> = [datum].into_iter().collect();
        let fejlec_b = allapot.datumok_beallit(datumok.clone());
        assert_eq!(fejlec_b.len(), 1);
        assert!(allapot.datumok_beallit(datumok).is_empty());
        let sorok: Vec<_> = (0..allapot.sorok.len())
            .filter_map(|i| allapot.sor_adat(i))
            .collect();
        let fejlecek: Vec<(String, String)> = sorok
            .iter()
            .filter(|sor| sor.fejlec)
            .map(|sor| (sor.nev.to_string(), sor.datum.to_string()))
            .collect();
        assert_eq!(
            fejlecek,
            [
                ("a".to_owned(), String::new()),
                ("b".to_owned(), "2026. január 2., péntek".to_owned()),
                ("c".to_owned(), String::new()),
            ]
        );
        // térköz csak a következő fejléc előtti sor alatt van, a lista végén nincs
        let kozok: Vec<bool> = sorok.iter().map(|sor| sor.koz).collect();
        let vart: Vec<bool> = (0..sorok.len())
            .map(|i| sorok.get(i + 1).is_some_and(|sor| sor.fejlec))
            .collect();
        assert_eq!(kozok, vart);
        assert_eq!(kozok.iter().filter(|koz| **koz).count(), 2);
    }

    #[test]
    fn a_szurt_racs_a_talalatokat_mappankent_mutatja_az_ures_mappat_elhagyja() {
        let mut allapot = allapot();
        allapot.szurd(utak(&["a/1", "a/3", "c/6"]));

        assert_eq!(sorok(&mut allapot), ["a (2)", "0 2", "c (1)", "5"]);
        assert_eq!(allapot.lathato_db(), 3);
        // a fejléc sorszáma a mappáé marad: az oldalsávról ugrás a helyes mappára visz
        assert_eq!(elrendezes::mappa_sora(&allapot.sorok, 2), Some(2));
        assert_eq!(elrendezes::mappa_sora(&allapot.sorok, 1), None);

        allapot.szurd(None);
        assert_eq!(
            sorok(&mut allapot),
            ["a (3)", "0 1", "2", "b (1)", "3", "c (2)", "4 5"]
        );
        assert_eq!(allapot.lathato_db(), 6);
    }

    #[test]
    fn a_belyegkep_a_szurt_racs_soraba_erkezik_a_rejtett_kep_nem_frissit_sort() {
        let mut allapot = allapot();
        allapot.szurd(utak(&["c/6"]));
        let kep = || {
            Some(Pixelek {
                szel: 1,
                mag: 1,
                rgb: vec![0; 3],
            })
        };
        let lathato = allapot.fotok[5].clone();
        let rejtett = allapot.fotok[0].clone();

        assert_eq!(allapot.kep_erkezett(5, &lathato, kep()), Some(1));
        assert_eq!(allapot.kep_erkezett(0, &rejtett, kep()), None);
    }

    #[test]
    fn szurt_racsban_a_kijeloles_a_kep_latszo_sorat_frissiti() {
        let mut allapot = allapot();
        allapot.szurd(utak(&["c/6"]));

        // az 5-ös azonosítójú kép a szűrt rács 0. helye, az 1. sorban
        assert_eq!(allapot.kijeloles_frissit(&[5]), [1]);
        // a rejtett kép egyetlen sort sem érint
        assert_eq!(allapot.kijeloles_frissit(&[5, 0]), Vec::<usize>::new());
    }

    #[test]
    fn a_szures_az_atrendezest_es_a_mappavaltozast_is_tuleli() {
        let mut allapot = allapot();
        allapot.szurd(utak(&["a/1", "a/2", "a/3", "c/5"]));

        allapot.atrendez(4, 0);
        assert_eq!(sorok(&mut allapot), ["a (3)", "0 1 2", "c (1)", "4"]);

        // új kép kerül az elejére: a szűrés útvonal szerint követi a képeket
        allapot.alkalmaz_valtozasok(
            &[mappa("a", &["0", "1", "2", "3"]), mappa("c", &["5"])],
            &Valtozasok::default(),
        );
        assert_eq!(sorok(&mut allapot), ["a (3)", "1 2 3", "c (1)", "4"]);
    }

    /// A nézett kép törlése után a következő látszó kép jön, a rejtett sosem (#718).
    #[test]
    fn a_nezett_kep_torlese_utan_nem_rejtett_kep_kovetkezik() {
        let mut allapot = allapot();
        allapot.rejtettek_beallit([PathBuf::from("a/2"), PathBuf::from("c/6")].into());
        allapot.nezett = Some(0);
        let mappak = [mappa("a", &["2", "3"]), mappa("b", &["4"])];
        let utolso = mappa("c", &["5", "6"]);
        let ujak = [&mappak[..], &[utolso][..]].concat();
        allapot.alkalmaz_valtozasok(&ujak, &Valtozasok::default());
        let nezett = |allapot: &Allapot| {
            let foto = allapot.nezett.and_then(|id| allapot.fotok.get(id));
            foto.map(|foto| foto.ut.clone())
        };
        assert_eq!(nezett(&allapot), Some(PathBuf::from("a/3")));

        // az utolsó látszó kép után csak rejtett áll: nincs mire lépni
        allapot.nezett = Some(3);
        assert_eq!(nezett(&allapot), Some(PathBuf::from("c/5")));
        let ujak = [&mappak[..], &[mappa("c", &["6"])][..]].concat();
        allapot.alkalmaz_valtozasok(&ujak, &Valtozasok::default());
        assert_eq!(nezett(&allapot), None);
        assert_eq!(allapot.nezo_horgony(), None);
    }

    /// Az elrejtett nézett kép horgonya a könyvtár változása után is ugyanaz a kép; a nagy kép
    /// akkor vált rá, ha a horgony sorszáma eltolódik (futó PicasaPy-ban mérve, #718).
    #[test]
    fn az_elrejtett_nezett_kep_horgonya_koveti_a_konyvtar_valtozasat() {
        let mut allapot = allapot();
        allapot.nezett = Some(1);
        allapot.nezo_helyet_jegyez();
        allapot.rejtettek_beallit([PathBuf::from("a/2")].into());
        assert_eq!(allapot.nezo_horgony(), Some(2));

        // a horgony mögé érkező kép nem cseréli le a nézettet
        let vegen = [
            mappa("a", &["1", "2", "3"]),
            mappa("b", &["4"]),
            mappa("c", &["5", "6", "7"]),
        ];
        allapot.alkalmaz_valtozasok(&vegen, &Valtozasok::default());
        assert_eq!(allapot.nezett, Some(1), "a nézett kép nem változik");

        // elé érkezve a horgony sorszáma eltolódik: a horgonykép lesz a nézett
        let elol = [
            mappa("a", &["0", "1", "2", "3"]),
            mappa("b", &["4"]),
            mappa("c", &["5", "6", "7"]),
        ];
        allapot.alkalmaz_valtozasok(&elol, &Valtozasok::default());
        assert_eq!(allapot.nezett, Some(3), "a horgonykép a nézett");
        assert_eq!(
            allapot.nezo_horgony(),
            Some(3),
            "a horgony másik képre ugrott"
        );
    }

    /// Szűretlen rácsban a horgony mindig a nézett kép, a könyvtár változása után is: erre hat a
    /// törlés és ezt írja az állapotsor (#718).
    #[test]
    fn szuretlen_racsban_a_horgony_a_konyvtar_valtozasa_utan_is_a_nezett_kep() {
        let mut allapot = allapot();
        allapot.nezett = Some(1);
        allapot.nezo_helyet_jegyez();
        allapot.alkalmaz_valtozasok(
            &[
                mappa("a", &["0", "1", "2", "3"]),
                mappa("b", &["4"]),
                mappa("c", &["5", "6"]),
            ],
            &Valtozasok::default(),
        );
        assert_eq!(allapot.nezett, Some(2), "a nézett kép ugyanaz a fotó");
        assert_eq!(allapot.nezo_horgony(), Some(2), "a horgony elavult helyen");
    }

    #[test]
    fn a_racs_szurt_es_a_talalatok_rejtettekkel_egyutt_helyesen_szur() {
        let mut allapot = allapot();
        assert!(!allapot.racs_szurt());

        let rejtettek: HashSet<PathBuf> = [PathBuf::from("a/2"), PathBuf::from("b/4")].into();
        let valtozat_elotti = allapot.valtozat;
        allapot.rejtettek_beallit(rejtettek.clone());
        assert!(allapot.valtozat > valtozat_elotti);
        let valtozat_ism = allapot.valtozat;
        allapot.rejtettek_beallit(rejtettek);
        assert_eq!(allapot.valtozat, valtozat_ism);

        // Rejtettek elrejtve, keresés nélkül.
        assert!(allapot.racs_szurt());
        assert!(!allapot.szurt());
        assert_eq!(sorok(&mut allapot), ["a (2)", "0 2", "c (2)", "4 5"]);

        // Keresés és rejtettek szűrése együtt.
        allapot.szurd(utak(&["a/1", "a/2", "b/4", "c/5"]));
        assert!(allapot.racs_szurt());
        assert!(allapot.szurt());
        assert_eq!(sorok(&mut allapot), ["a (1)", "0", "c (1)", "4"]);

        // Rejtettek bekapcsolása a keresés mellett is láthatóvá teszi őket.
        allapot.rejtettek_latszanak(true);
        assert!(allapot.racs_szurt());
        assert_eq!(
            sorok(&mut allapot),
            ["a (2)", "0 1", "b (1)", "3", "c (1)", "4"]
        );

        // Keresés törlése + rejtettek látszanak -> teljes, szűretlen rács.
        allapot.szurd(None);
        assert!(!allapot.racs_szurt());
        assert!(!allapot.szurt());
        assert_eq!(allapot.lathato_db(), 6);
    }
}
