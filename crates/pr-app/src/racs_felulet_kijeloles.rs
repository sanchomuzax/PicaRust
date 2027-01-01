//! A rács kijelölő parancsai: kattintás, csillagozottak, minden kép, megfordítás, és az ezek
//! alapjául szolgáló csoport.

use crate::elrendezes;
use crate::kijeloles::CsoportTartomany;
use crate::AppWindow;

use super::csoport::{csoport_sorbol, csoport_tartomany, mappa_a_kepnel};
use super::Kezelo;

impl Kezelo {
    /// A képkattintás a kijelölésen. Keresés közben a Shift-tartomány a látott sorrendet
    /// követi, mert az ott eltér az azonosítókétól (#935).
    pub(super) fn kattintast_alkalmaz(
        &mut self,
        id: usize,
        ctrl: bool,
        shift: bool,
        csoport: Option<CsoportTartomany>,
    ) {
        let latott = {
            let allapot = self.allapot.borrow();
            let horgony = self.kijeloles.horgony().or(self.kijeloles.kurzor());
            horgony
                .filter(|_| shift && allapot.szurt())
                .and_then(|horgony| allapot.latszo_tartomany(horgony, id))
        };
        match latott {
            Some((idk, veg)) => self.kijeloles.tartomanyt_jelol(idk, veg),
            None => self.kijeloles.kattintas(id, ctrl, shift, csoport),
        }
    }

    /// Keresés közben a tömeges kijelölés listája is a látott sorrendben áll (#935).
    fn latott_sorrendbe(&mut self) {
        let allapot = self.allapot.borrow();
        if allapot.szurt() {
            self.kijeloles.latott_sorrendbe(|id| allapot.foto_helye(id));
        }
    }

    /// A fejléc ☆ gombja a PicasaPy `selectStarred()` szerint (paraméter nélkül hívódik): a
    /// csoportot a kijelölés vagy a mostani mappa adja, nem a megnyomott fejléc. Ha a csoportban
    /// nincs csillagos kép, a kijelölés üres lesz, mint a PicasaPyban.
    pub(super) fn csillagozottak_kijelolese(&mut self, app: &AppWindow) {
        let Some(mappa) = self.kijelolesi_csoport(app) else {
            return;
        };
        let idk = self.allapot.borrow().csillagos_idk_csoportban(mappa);
        let van_csillagos = !idk.is_empty();
        self.kijeloles.kijelol_listat(idk);
        self.latott_sorrendbe();
        if van_csillagos {
            self.valassz_mappat_gorgetes_nelkul(app, mappa);
        }
        self.kijeloles_frissites(app);
    }

    /// A PicasaPy `_currentGroup()` sorrendje: a kurzor csoportja, ennek híján a mostani
    /// (oldalsávban választott) mappa, végül a rács első csoportja.
    pub(super) fn kijelolesi_csoport(&self, app: &AppWindow) -> Option<usize> {
        let aktiv_mappa = self.aktiv_mappa_index(app);
        let allapot = self.allapot.borrow();
        // szűrés közben a találat nélküli mappa nincs a rácsban, ezért nem lehet célpont
        let a_racsban = |mappa: &usize| !allapot.racs_szurt() || allapot.fejlec_db(*mappa) > 0;
        self.kijeloles
            .kurzor()
            .and_then(|sor| mappa_a_kepnel(&allapot, sor))
            .or_else(|| aktiv_mappa.filter(a_racsban))
            .or_else(|| (0..allapot.mappak.len()).find(a_racsban))
    }

    pub(crate) fn valassz_mappat_gorgetes_nelkul(&self, app: &AppWindow, mappa: usize) {
        let Some(ut) = self.allapot.borrow().mappa_utja(mappa) else {
            return;
        };
        self.oldalsav_kezelo.borrow_mut().kijelol(app, &ut);
    }

    pub(super) fn minden_kijeloles(&mut self, app: &AppWindow) {
        let aktiv_mappa = self.aktiv_mappa_index(app);
        let allapot = self.allapot.borrow();
        // szűrés közben a találat nélküli mappa nincs a rácsban, ezért nem lehet célpont
        let a_racsban = |mappa: &usize| !allapot.racs_szurt() || allapot.fejlec_db(*mappa) > 0;
        let mappa_csoportja = |mappa: usize| {
            allapot
                .mappak
                .get(mappa)
                .map(|adat| csoport_tartomany(adat.tartomany.elso, adat.tartomany.db))
        };
        let csoport = aktiv_mappa
            .filter(a_racsban)
            .and_then(mappa_csoportja)
            .or_else(|| {
                self.kijeloles
                    .kurzor()
                    .and_then(|sor| csoport_sorbol(&allapot, sor))
            })
            .or_else(|| {
                (0..allapot.mappak.len())
                    .find(a_racsban)
                    .and_then(mappa_csoportja)
            });
        self.kijeloles
            .minden_kijeloles(allapot.fotok.len(), csoport);
        drop(allapot);
        self.latott_sorrendbe();
        self.kijeloles_frissites(app);
    }

    pub(super) fn kijeloles_megforditasa(&mut self, app: &AppWindow) {
        let aktiv_mappa = self.aktiv_mappa_index(app);
        let allapot = self.allapot.borrow();
        let a_racsban = |mappa: &usize| !allapot.racs_szurt() || allapot.fejlec_db(*mappa) > 0;
        let mappa_csoportja = |mappa: usize| {
            allapot
                .mappak
                .get(mappa)
                .map(|adat| csoport_tartomany(adat.tartomany.elso, adat.tartomany.db))
        };
        let csoport = aktiv_mappa
            .filter(a_racsban)
            .and_then(mappa_csoportja)
            .or_else(|| {
                self.kijeloles
                    .kurzor()
                    .and_then(|sor| csoport_sorbol(&allapot, sor))
            })
            .or_else(|| {
                (0..allapot.mappak.len())
                    .find(a_racsban)
                    .and_then(mappa_csoportja)
            });
        self.kijeloles
            .megfordit_kijelolest(allapot.fotok.len(), csoport);
        drop(allapot);
        self.latott_sorrendbe();
        self.kijeloles_frissites(app);
    }

    /// A rács billentyűi a PicasaPy `LightboxFeed.qml` szerint (#1023): a nyilak a kurzor
    /// csoportján belül léptetnek, a lépés a csoport szélén megáll, Shift mellett egyenként
    /// adnak a kijelöléshez; a Home és az End a csoport szélére ugrik, Shift mellett a horgonytól
    /// bővít, horgony nélkül az egész csoportot jelöli; a lapozó billentyűk egy képernyőnyit
    /// görgetik a rácsot, a kijelölés nem mozdul. Kijelölés nélkül a nyíl a képfolyam első
    /// képére lép.
    pub(super) fn racs_billentyu(&mut self, app: &AppWindow, billentyu: &str, shift: bool) {
        use slint::platform::Key;
        let kulcs = |k: Key| billentyu == slint::SharedString::from(k).as_str();
        if kulcs(Key::PageUp) || kulcs(Key::PageDown) {
            self.lapoz(app, kulcs(Key::PageDown));
            return;
        }
        let szelre = kulcs(Key::Home) || kulcs(Key::End);
        let kurzor = self
            .kijeloles
            .kurzor()
            .filter(|&id| self.allapot.borrow().foto_helye(id).is_some());
        if kurzor.is_none() && !szelre {
            // üres képtárban, vagy amíg a beolvasás tart, nincs mit kijelölni
            let elso = {
                let allapot = self.allapot.borrow();
                allapot
                    .foto_a_helyen(0)
                    .filter(|&id| id < allapot.fotok.len())
            };
            if let Some(elso) = elso {
                self.kijeloles.kijelol_listat(vec![elso]);
                self.billentyu_utan(app, elso);
            }
            return;
        }
        let Some(mappa) = self.kijelolesi_csoport(app) else {
            return;
        };
        let (idk, oszlop) = {
            let allapot = self.allapot.borrow();
            let idk = if allapot.racs_szurt() {
                allapot.szurt_csoport_idk(mappa).to_vec()
            } else {
                allapot.mappak.get(mappa).map_or_else(Vec::new, |adat| {
                    (adat.tartomany.elso..adat.tartomany.elso + adat.tartomany.db).collect()
                })
            };
            (idk, allapot.oszlop.max(1))
        };
        let Some(utolso) = idk.len().checked_sub(1) else {
            return;
        };
        let helye = |keresett: Option<usize>| {
            keresett.and_then(|keresett| idk.iter().position(|&id| id == keresett))
        };
        let h: usize = helye(kurzor).unwrap_or(0);
        let cel = if kulcs(Key::Home) {
            0
        } else if kulcs(Key::End) {
            utolso
        } else if kulcs(Key::LeftArrow) {
            h.saturating_sub(1)
        } else if kulcs(Key::RightArrow) {
            (h + 1).min(utolso)
        } else if kulcs(Key::UpArrow) {
            h.checked_sub(oszlop).unwrap_or(h)
        } else if h / oszlop < utolso / oszlop {
            (h + oszlop).min(utolso)
        } else {
            h
        };
        if shift && szelre {
            let horgony = helye(self.kijeloles.horgony().or(kurzor));
            let (tol, ig) = horgony.map_or((0, utolso), |h| (h.min(cel), h.max(cel)));
            // a horgony a helyén marad: ha nem volt, ez a művelet sem tesz le (PicasaPy)
            self.kijeloles.kijelol_allapotot(
                idk[tol..=ig].to_vec(),
                Some(idk[cel]),
                self.kijeloles.horgony(),
            );
        } else if shift {
            // a kijelölés a látott sorrendben marad, keresés közben is (#935)
            let mut sorok = self.kijeloles.kijelolt().to_vec();
            if !sorok.contains(&idk[cel]) {
                sorok.push(idk[cel]);
            }
            let allapot = self.allapot.borrow();
            sorok.sort_by_key(|&id| allapot.foto_helye(id));
            drop(allapot);
            self.kijeloles.tartomanyt_jelol(sorok, idk[cel]);
        } else {
            self.kijeloles.kijelol_listat(vec![idk[cel]]);
        }
        self.billentyu_utan(app, idk[cel]);
    }

    /// Az oldalsáv és a nézet követi a billentyűvel mozgatott kurzort.
    fn billentyu_utan(&mut self, app: &AppWindow, id: usize) {
        let mappa = mappa_a_kepnel(&self.allapot.borrow(), id);
        if let Some(mappa) = mappa {
            self.valassz_mappat_gorgetes_nelkul(app, mappa);
        }
        self.kijeloles_frissites(app);
        // induláskor a később érkező tartalom sem ugorhat vissza a fejlécre (#735)
        app.set_racs_felhasznalo_gorgetett(true);
        self.kurzorhoz_gorget(app, id);
    }

    /// Egy képernyőnyi görgetés egész sorokkal; a rács szélén nem történik semmi.
    fn lapoz(&self, app: &AppWindow, lefele: bool) {
        let (lepes, vege) = {
            let allapot = self.allapot.borrow();
            let (lathato, sor) = (app.get_racs_magassag(), allapot.sor_magassag());
            (
                (lathato / sor).floor().max(1.0) * sor,
                (lathato - allapot.teljes_magassag()).min(0.0),
            )
        };
        let mostani = app.get_gorgetes();
        let uj = (mostani + if lefele { -lepes } else { lepes }).clamp(vege, 0.0);
        if uj != mostani {
            app.set_racs_felhasznalo_gorgetett(true);
            app.set_gorgetes(uj);
        }
    }

    /// A nézet csak annyit mozdul, hogy a kurzor sora látszik a nézetben, ahogy a PicasaPy `scrollToRow`.
    pub(crate) fn kurzorhoz_gorget(&self, app: &AppWindow, id: usize) {
        let a = self.allapot.borrow();
        let Some(sor) = a
            .foto_helye(id)
            .and_then(|hely| elrendezes::foto_sora(&a.sorok, hely))
        else {
            return;
        };
        let teteje =
            elrendezes::sor_teteje_fejleccel(&a.sorok, sor, a.sor_magassag(), a.fejlec_magassag());
        let alja = teteje + a.sor_magassag();
        let felso = -app.get_gorgetes();
        let magassag = app.get_racs_magassag();
        let uj = if teteje < felso {
            -teteje
        } else if alja > felso + magassag {
            magassag - alja
        } else {
            return;
        };
        let vege = (magassag - a.teljes_magassag()).min(0.0);
        drop(a);
        app.set_gorgetes(uj.clamp(vege, 0.0));
    }
}

#[cfg(test)]
mod billentyu_tesztek {
    use slint::platform::{Key, WindowEvent};
    use slint::ComponentHandle;

    use crate::felulet::racs_tesztek::Proba;
    use crate::felulet_generalt::{
        BeallitasokAllapot, MappaMuveletAllapot, MappaParbeszedFajta, MenuAllapot,
    };

    fn shift_billentyu(proba: &mut Proba, billentyu: Key) {
        modositott(proba, Key::Shift, billentyu);
    }

    fn modositott(proba: &mut Proba, modosito: Key, billentyu: Key) {
        let ablak = proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: modosito.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: billentyu.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: billentyu.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: modosito.into(),
        });
        proba.kezelo.utem(&proba.app);
    }

    #[test]
    fn a_masodik_mappaban_a_lepes_nem_hagyja_el_a_mappat() -> Result<(), String> {
        let mut proba = Proba::ket_mappas()?;
        proba.kep_kattintas(6, &[])?;
        for billentyu in [Key::LeftArrow, Key::UpArrow, Key::Home] {
            proba.billentyu(billentyu);
            assert_eq!(proba.kijelolt(), [6]);
        }
        proba.billentyu(Key::End);
        assert_eq!(proba.kijelolt(), [7]);
        shift_billentyu(&mut proba, Key::LeftArrow);
        shift_billentyu(&mut proba, Key::LeftArrow);
        assert_eq!(proba.kijelolt(), [6, 7]);
        shift_billentyu(&mut proba, Key::Home);
        assert_eq!(proba.kijelolt(), [6, 7]);
        Ok(())
    }

    #[test]
    fn kijeloles_nelkul_a_nyil_a_kepfolyam_elso_kepere_az_end_a_mostani_mappa_vegere_lep(
    ) -> Result<(), String> {
        let mut proba = Proba::ket_mappas()?;
        for (billentyu, vart) in [(Key::DownArrow, 0), (Key::End, 7), (Key::Home, 6)] {
            proba.kezelo.kijeloles = crate::kijeloles::Kijeloles::uj();
            proba
                .kezelo
                .oldalsav_kezelo
                .borrow_mut()
                .kijelol(&proba.app, "masodik");
            proba.billentyu(billentyu);
            assert_eq!(proba.kijelolt(), [vart]);
        }
        Ok(())
    }

    #[test]
    fn a_ctrl_es_balra_az_elozo_kepet_jeloli() -> Result<(), String> {
        let mut proba = Proba::ket_mappas()?;
        proba.kep_kattintas(2, &[])?;
        modositott(&mut proba, Key::Control, Key::LeftArrow);
        assert_eq!(proba.kijelolt(), [1]);
        Ok(())
    }

    #[test]
    fn a_kijeloles_torlese_minden_kepet_elenged() -> Result<(), String> {
        let mut proba = Proba::ket_mappas()?;
        proba.kep_kattintas(0, &[])?;
        proba.kep_kattintas(1, &[Key::Control])?;
        assert_eq!(proba.kijelolt(), [0, 1]);
        proba.app.invoke_kijeloles_torles();
        proba.kezelo.utem(&proba.app);
        assert_eq!(proba.kijelolt(), Vec::<usize>::new());
        assert_eq!(proba.app.get_kijelolt_db(), 0);
        Ok(())
    }

    #[test]
    fn nyitott_parbeszed_mogott_a_kijeloles_nem_mozdul() -> Result<(), String> {
        let mut proba = Proba::ket_mappas()?;
        proba.kep_kattintas(2, &[])?;
        proba
            .app
            .global::<MappaMuveletAllapot>()
            .set_parbeszed(MappaParbeszedFajta::Torles);
        // egy másik ablak bezárása a főablaknak adja vissza a billentyűket
        for nyitva in [true, false] {
            proba.app.global::<BeallitasokAllapot>().set_nyitva(nyitva);
            slint::platform::update_timers_and_animations();
        }
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kijelolt(), [2]);
        // ellenpróba: a párbeszéd bezárása után ugyanez a nyíl már léptet
        proba
            .app
            .global::<MappaMuveletAllapot>()
            .set_parbeszed(MappaParbeszedFajta::Nincs);
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kijelolt(), [3]);
        Ok(())
    }

    /// Igaz, ha a kép teljes sora a rács látható részében áll.
    fn latszik(proba: &Proba, id: usize) -> bool {
        let allapot = proba.kezelo.allapot.borrow();
        let Some(sor) = allapot
            .foto_helye(id)
            .and_then(|hely| crate::elrendezes::foto_sora(&allapot.sorok, hely))
        else {
            return false;
        };
        let magas = allapot.sor_magassag();
        let teteje = crate::elrendezes::sor_teteje(&allapot.sorok, sor, magas);
        let felso = -proba.app.get_gorgetes();
        teteje >= felso - 0.5 && teteje + magas <= felso + proba.app.get_racs_magassag() + 0.5
    }

    #[test]
    fn ures_keptarban_a_nyil_nem_jelol_ki_semmit() -> Result<(), String> {
        let mut proba = Proba::ket_mappas()?;
        {
            let mut allapot = proba.kezelo.allapot.borrow_mut();
            allapot.fotok.clear();
            allapot.mappak.clear();
            allapot.sorok.clear();
        }
        proba.app.set_racs_felhasznalo_gorgetett(false);
        for billentyu in [Key::RightArrow, Key::DownArrow, Key::Home, Key::PageDown] {
            proba.billentyu(billentyu);
            assert_eq!(proba.kijelolt(), Vec::<usize>::new());
            assert_eq!(proba.app.get_kijelolt_db(), 0);
        }
        assert!(!proba.app.get_racs_felhasznalo_gorgetett());
        Ok(())
    }

    #[test]
    fn mezoben_menuben_es_nezoben_a_nyil_nem_a_racsot_mozgatja() -> Result<(), String> {
        let mut proba = Proba::ket_mappas()?;
        proba.kep_kattintas(1, &[])?;
        proba.app.global::<MenuAllapot>().set_nyitott(0);
        proba.billentyu(Key::DownArrow);
        assert_eq!(proba.kijelolt(), [1], "nyitott menü");
        proba.app.global::<MenuAllapot>().set_nyitott(-1);
        proba.app.set_nezo_nyitva(true);
        proba.billentyu(Key::DownArrow);
        assert_eq!(proba.kijelolt(), [1], "nyitott néző");
        proba.app.set_nezo_nyitva(false);
        proba.billentyu(Key::DownArrow);
        assert_eq!(proba.kijelolt(), [5], "ellenpróba: a rács lép");
        // a keresőmezőben a nyíl a szövegkurzoré
        proba.kattint(780.0, 48.0, &[]);
        proba.billentyu(Key::LeftArrow);
        proba.billentyu(Key::Home);
        assert_eq!(proba.kijelolt(), [5], "keresőmező");
        Ok(())
    }

    #[test]
    fn soronkent_lepve_a_kurzor_sora_mindig_latszik() -> Result<(), String> {
        let mut proba = Proba::hosszu_mappa()?;
        proba.kep_kattintas(0, &[])?;
        for (billentyu, shift) in [(Key::DownArrow, false), (Key::UpArrow, true)] {
            for _ in 0..12 {
                if shift {
                    shift_billentyu(&mut proba, billentyu);
                } else {
                    proba.billentyu(billentyu);
                }
                let kurzor = proba.kezelo.kijeloles.kurzor().ok_or("nincs kurzor")?;
                assert!(latszik(&proba, kurzor), "a(z) {kurzor}. kép nem látszik");
            }
        }
        assert_eq!(proba.kezelo.kijeloles.kurzor(), Some(proba.kijelolt()[0]));
        Ok(())
    }

    #[test]
    fn a_billentyus_lepes_utan_a_tartalom_mar_nem_ugrik_a_fejlecre() -> Result<(), String> {
        let mut proba = Proba::ket_mappas()?;
        proba.app.set_racs_felhasznalo_gorgetett(false);
        proba.billentyu(Key::RightArrow);
        assert!(proba.app.get_racs_felhasznalo_gorgetett());
        Ok(())
    }

    #[test]
    fn a_nyilak_a_csoporton_belul_leptetnek_es_a_szelen_megallnak() -> Result<(), String> {
        let mut proba = Proba::ket_mappas()?;
        // kijelölés nélkül az első képre lép, ahogy a PicasaPy
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kijelolt(), [0]);
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kijelolt(), [1]);
        proba.billentyu(Key::DownArrow);
        assert_eq!(proba.kijelolt(), [5]);
        // az utolsó sorban a lefelé nyíl helyben marad
        proba.billentyu(Key::DownArrow);
        assert_eq!(proba.kijelolt(), [5]);
        proba.billentyu(Key::LeftArrow);
        assert_eq!(proba.kijelolt(), [4]);
        proba.billentyu(Key::UpArrow);
        assert_eq!(proba.kijelolt(), [0]);
        proba.billentyu(Key::LeftArrow);
        assert_eq!(proba.kijelolt(), [0]);
        // az End a csoport utolsó képe, a jobbra nyíl nem lép a következő mappába
        proba.billentyu(Key::End);
        assert_eq!(proba.kijelolt(), [5]);
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kijelolt(), [5]);
        proba.billentyu(Key::Home);
        assert_eq!(proba.kijelolt(), [0]);
        Ok(())
    }

    #[test]
    fn a_shift_nyil_egyesenkent_bovit_es_nem_zsugorit() -> Result<(), String> {
        let mut proba = Proba::uj(680)?;
        proba.kep_kattintas(1, &[])?;
        shift_billentyu(&mut proba, Key::RightArrow);
        assert_eq!(proba.kijelolt(), [1, 2]);
        shift_billentyu(&mut proba, Key::DownArrow);
        assert_eq!(proba.kijelolt(), [1, 2, 5]);
        // visszafelé lépve a bővítés nem zsugorít, a kurzor lép
        shift_billentyu(&mut proba, Key::LeftArrow);
        assert_eq!(proba.kijelolt(), [1, 2, 4, 5]);
        Ok(())
    }

    #[test]
    fn a_shift_home_es_end_a_horgonytol_bovit() -> Result<(), String> {
        let mut proba = Proba::uj(680)?;
        proba.kep_kattintas(2, &[])?;
        shift_billentyu(&mut proba, Key::End);
        assert_eq!(proba.kijelolt(), [2, 3, 4, 5]);
        shift_billentyu(&mut proba, Key::Home);
        assert_eq!(proba.kijelolt(), [0, 1, 2]);
        Ok(())
    }

    #[test]
    fn horgony_nelkul_a_shift_end_az_egesz_csoportot_jeloli() -> Result<(), String> {
        let mut proba = Proba::uj(680)?;
        shift_billentyu(&mut proba, Key::End);
        assert_eq!(proba.kijelolt(), [0, 1, 2, 3, 4, 5]);
        Ok(())
    }

    #[test]
    fn a_lapozok_csak_gorgetnek_a_kijeloles_nem_mozdul() -> Result<(), String> {
        let mut proba = Proba::hosszu_mappa()?;
        proba.kep_kattintas(0, &[])?;
        // a kattintás segédje a kép sorához görget, a próba a rács tetejéről indul
        proba.app.set_gorgetes(0.0);
        let (sor, vege) = {
            let allapot = proba.kezelo.allapot.borrow();
            let lathato = proba.app.get_racs_magassag();
            (allapot.sor_magassag(), lathato - allapot.teljes_magassag())
        };
        let lepes = (proba.app.get_racs_magassag() / sor).floor() * sor;
        proba.billentyu(Key::PageDown);
        assert_eq!(proba.app.get_gorgetes(), (-lepes).max(vege));
        assert_eq!(proba.kijelolt(), [0]);
        // a rács alján a további lapozás nem mozdít
        for _ in 0..20 {
            proba.billentyu(Key::PageDown);
        }
        assert_eq!(proba.app.get_gorgetes(), vege);
        proba.app.set_gorgetes((-lepes).max(vege));
        proba.billentyu(Key::PageUp);
        assert_eq!(proba.app.get_gorgetes(), 0.0);
        // a Ctrl a lapozást nem tiltja (PicasaPy)
        modositott(&mut proba, Key::Control, Key::PageDown);
        assert_eq!(proba.app.get_gorgetes(), (-lepes).max(vege));
        modositott(&mut proba, Key::Control, Key::PageUp);
        assert_eq!(proba.app.get_gorgetes(), 0.0);
        assert_eq!(proba.kijelolt(), [0]);
        Ok(())
    }

    #[test]
    fn az_end_a_csoport_vegere_ugrik_es_a_nezet_koveti() -> Result<(), String> {
        let mut proba = Proba::hosszu_mappa()?;
        proba.kep_kattintas(0, &[])?;
        proba.billentyu(Key::End);
        assert_eq!(proba.kijelolt(), [41]);
        let vege = proba.app.get_racs_magassag() - proba.kezelo.allapot.borrow().teljes_magassag();
        assert_eq!(proba.app.get_gorgetes(), vege);
        proba.billentyu(Key::Home);
        assert_eq!(proba.kijelolt(), [0]);
        assert!(latszik(&proba, 0), "a Home után az első kép nem látszik");
        Ok(())
    }
}
