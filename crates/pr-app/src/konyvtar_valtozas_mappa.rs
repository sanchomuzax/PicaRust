//! A mappa törlése, eltávolítása és bélyegképfrissítése utáni képtár, rács és oldalsáv (#942). A
//! lemezműveletek háttérszálon futnak, a felület csak az eredményüket alkalmazza.

use std::path::{Path, PathBuf};

use pr_scan::Valtozasok;
use slint::ComponentHandle;

use super::super::racs_felulet::FeluletiEsemeny;
use super::Kezelo;
use crate::mappa_muveletek::{eltavolitas_mentese, MappaEsemeny, Mentett};
use crate::{AppWindow, TarsitasAllapot};

impl Kezelo {
    pub(crate) fn mappa_esemeny(&mut self, app: &AppWindow, esemeny: MappaEsemeny) {
        match esemeny {
            MappaEsemeny::Torolve(ut, Ok(())) => {
                // a figyelő a törölt figyelt gyökeret olvashatatlanként megtartaná
                self.figyelo_olvasas.torolt_mappat_jegyez(ut.clone());
                self.mappa_eltunt(app, &ut);
            }
            MappaEsemeny::Torolve(_, Err(hiba)) | MappaEsemeny::Eltavolitva(_, Err(hiba)) => {
                hibat_mutat(app, &hiba);
            }
            MappaEsemeny::Eltavolitas(ut) => self.eltavolitast_indit(app, ut),
            MappaEsemeny::Eltavolitva(ut, Ok(mentett)) => {
                let Mentett {
                    figyelt,
                    kizart,
                    befoglalo,
                } = mentett;
                self.oldalsav_kezelo
                    .borrow_mut()
                    .mappakezelo_beallitas_atvetele(figyelt, kizart, befoglalo);
                self.mappa_eltunt(app, &ut);
            }
            MappaEsemeny::BelyegFrissites(ut) => self.belyegeket_torol(&ut),
            MappaEsemeny::BelyegekTorolve(utak) => {
                let valtozasok = Valtozasok {
                    modosult_kepek: utak,
                    ..Valtozasok::default()
                };
                let betoltott = self.teljes_konyvtar();
                let teljes = self.sorban_allokkal(betoltott.clone());
                self.konyvtarat_cserel(app, &valtozasok, teljes, Some(&betoltott));
            }
        }
    }

    /// A mappa az almappáival együtt lekerül a képtárról, a rácsról és az oldalsávról.
    fn mappa_eltunt(&mut self, app: &AppWindow, ut: &Path) {
        let mut betoltott = self.teljes_konyvtar();
        let mut teljes = self.sorban_allokkal(betoltott.clone());
        let mut valtozasok = Valtozasok::default();
        for mappa in teljes.iter().filter(|mappa| mappa.ut.starts_with(ut)) {
            valtozasok.megszunt_mappak.push(mappa.ut.clone());
            valtozasok
                .megszunt_kepek
                .extend(mappa.fotok.iter().map(|foto| foto.ut.clone()));
        }
        self.mappa_sor
            .retain(|utemezett| !utemezett.mappa.ut.starts_with(ut));
        teljes.retain(|mappa| !mappa.ut.starts_with(ut));
        betoltott.retain(|mappa| !mappa.ut.starts_with(ut));
        self.konyvtarat_cserel(app, &valtozasok, teljes, Some(&betoltott));
        self.kijeloles.kijelol_listat(Vec::new());
        self.kijeloles_frissites(app);
    }

    fn eltavolitast_indit(&self, app: &AppWindow, ut: PathBuf) {
        let Some(gyorstar) = self.gyorstar.clone() else {
            hibat_mutat(app, "Az eltávolítás nem menthető: nincs adatmappa.");
            return;
        };
        let (gyoker, ki) = (self.gyoker.clone(), self.felulet_ki.clone());
        std::thread::spawn(move || {
            let eredmeny = eltavolitas_mentese(&gyorstar, &gyoker, &ut);
            // a fogadó csak a program bezárásakor hiányzik
            drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::Eltavolitva(
                ut, eredmeny,
            ))));
        });
    }

    /// A mappa képeinek gyorstárazott bélyegképei háttérszálon törlődnek, utána a rács újrakéri.
    fn belyegeket_torol(&self, ut: &Path) {
        let Some(gyorstar) = self.gyorstar.clone() else {
            return;
        };
        let utak: Vec<PathBuf> = self
            .teljes_konyvtar()
            .into_iter()
            .filter(|mappa| mappa.ut == ut)
            .flat_map(|mappa| mappa.fotok.into_iter().map(|foto| foto.ut))
            .collect();
        let ki = self.felulet_ki.clone();
        std::thread::spawn(move || {
            for kep in &utak {
                crate::belyeg_szerkesztes::elavult_belyegek_torlese(kep, &gyorstar);
            }
            drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::BelyegekTorolve(utak))));
        });
    }
}

fn hibat_mutat(app: &AppWindow, uzenet: &str) {
    let ablak = app.global::<TarsitasAllapot>();
    ablak.set_hiba_cim(crate::megnyitas_ezzel::HIBAABLAK_CIM.magyar.into());
    ablak.set_hiba(uzenet.into());
}
