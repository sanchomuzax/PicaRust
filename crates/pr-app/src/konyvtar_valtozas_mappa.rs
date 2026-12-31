//! A mappa törlése, eltávolítása, bélyegképfrissítése és névcímke-keresése utáni képtár, rács és
//! oldalsáv (#942, #986). A lemezműveletek háttérszálon futnak, a felület csak az eredményüket
//! alkalmazza.

#[cfg(test)]
use std::collections::HashMap;
use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::{Mutex, OnceLock, PoisonError};

use pr_scan::Valtozasok;
use slint::ComponentHandle;

use super::super::racs_felulet::{FeluletiEsemeny, Ujraolvasas};
use super::Kezelo;
use crate::mappa_f5::F5Or;
use crate::mappa_muveletek::{eltavolitas_mentese, MappaEsemeny, Mentett, TorlesiHiba};
use crate::munkasok::{Eredmeny, Mappa};
use crate::{AppWindow, TarsitasAllapot};

impl Kezelo {
    pub(crate) fn mappa_esemeny(&mut self, app: &AppWindow, esemeny: MappaEsemeny) {
        match esemeny {
            MappaEsemeny::Torles(ut, kuka) => self.mappatorlest_indit(ut, kuka),
            MappaEsemeny::Torolve(ut, Ok(())) => {
                // a figyelő a törölt figyelt gyökeret olvashatatlanként megtartaná
                self.figyelo_olvasas.torolt_mappat_jegyez(ut.clone());
                self.oldalsav_kezelo.borrow_mut().sajat_torles_kesz(&ut);
                self.mappa_eltunt(app, &ut);
            }
            MappaEsemeny::Torolve(ut, Err(hiba)) => {
                hibat_mutat(app, &hiba.szoveg);
                self.oldalsav_kezelo.borrow_mut().sajat_torles_vege(&ut);
                if hiba.eltunt {
                    self.oldalsav_kezelo.borrow_mut().sajat_torles_kesz(&ut);
                    self.figyelo_olvasas.torolt_mappat_jegyez(ut.clone());
                    self.mappa_eltunt(app, &ut);
                } else {
                    self.belyegeket_torol(&ut, true, false);
                }
            }
            MappaEsemeny::Eltavolitva(_, Err(hiba)) => hibat_mutat(app, &hiba),
            MappaEsemeny::Eltavolitas(ut) => self.eltavolitast_indit(app, ut),
            MappaEsemeny::RejtettMappak(mappak) => {
                let mappak: std::collections::HashSet<_> = mappak.into_iter().collect();
                let (rejtettek, sajat) = self
                    .allapot
                    .borrow_mut()
                    .rejtett_utakat_mappa_alapjan(&mappak);
                self.racs_rejtett_adatai(app, rejtettek, sajat);
            }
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
            MappaEsemeny::BelyegFrissites(ut) => self.belyegeket_torol(&ut, false, false),
            MappaEsemeny::Nevcimkek(ut) => self.mappa_nevcimke_keresese(&ut),
            MappaEsemeny::TeljesFrissites => {
                if self.gyorstar.is_none() {
                    self.teljes_frissitest_indit(app);
                } else if let Some(aktiv) = self
                    .oldalsav_kezelo
                    .borrow()
                    .modell
                    .aktiv_ut()
                    .map(PathBuf::from)
                {
                    self.belyegeket_torol(&aktiv, false, true);
                } else {
                    self.teljes_frissitest_indit(app);
                }
            }
            MappaEsemeny::TeljesBelyegekTorolve(ut) => {
                self.mappa_ujraolvasas_indit_teljes(ut);
            }
            // a frissítés nem törlés: a leválasztott meghajtó mappája a listán marad
            MappaEsemeny::BelyegekTorolve(ut) => self.mappa_ujraolvasas_indit(ut, None),
            MappaEsemeny::Ujraolvasas(ut) => {
                let indulhat = self.athelyezes.f5.kerd(ut);
                self.f5_olvasast_indit(indulhat);
            }
            MappaEsemeny::UjraolvasasVege => {
                let indulhat = self.athelyezes.f5.kesz();
                self.f5_olvasast_indit(indulhat);
            }
            MappaEsemeny::Ujraolvasva(ut, valtozasok, friss) => {
                self.mappa_ujraolvasva(app, &ut, valtozasok, friss, true);
            }
            MappaEsemeny::KepernyofelvetelUjraolvasva(ut, valtozasok, friss, leirasok) => {
                self.mappa_ujraolvasva(app, &ut, valtozasok, friss, false);
                self.egy_eredmeny(app, self.leirasokat_kiegeszit(*leirasok));
            }
            MappaEsemeny::UjraolvasvaTeljes(ut, valtozasok, friss) => {
                self.mappa_ujraolvasva(app, &ut, valtozasok, friss, true);
                self.teljes_frissitest_indit(app);
            }
            MappaEsemeny::ReszfaUjraolvasas(ut) => self.mappa_reszfa_ujraolvasas_indit(ut),
        }
    }

    /// Az adott mappa még nem vizsgált képei új kézi arckeresést kapnak. A további kihagyásokról
    /// (videó, kizárt mappa, azonosított arc) az arckereső szál dönt, mert lemezt olvas hozzájuk.
    /// A menükérés szándékosan megőrzi az induló háttérsort, míg a PicasaPy ezt a következő
    /// szinkronig eldobja.
    fn mappa_nevcimke_keresese(&self, ut: &Path) {
        let fotok = self
            .sorban_allokkal(self.teljes_konyvtar())
            .into_iter()
            .filter(|mappa| mappa.ut.as_path() == ut)
            .flat_map(|mappa| mappa.fotok)
            .filter(|foto| {
                !crate::munkasok::arckeresesbol_kimarad(foto, &self.indulo.arc_kesz_kulcsok)
            })
            .collect();
        self.arc_szamlalo.kezi_keres(fotok);
    }

    /// A mappa az almappáival együtt lekerül a képtárról, a rácsról és az oldalsávról.
    fn mappa_eltunt(&mut self, app: &AppWindow, ut: &Path) {
        let aktiv = self
            .oldalsav_kezelo
            .borrow()
            .modell
            .aktiv_ut()
            .filter(|aktiv| Path::new(aktiv).starts_with(ut))
            .map(str::to_owned);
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
        if let Some(aktiv) = aktiv {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            oldalsav.modell.kijelol_utat(&aktiv);
            oldalsav.szinkronizal(app);
        }
    }

    fn f5_olvasast_indit(&self, indulhat: Option<PathBuf>) {
        if let Some(ut) = indulhat {
            self.mappa_ujraolvasas_indit(ut, Some(F5Or(self.felulet_ki.clone())));
        }
    }

    /// Az `or` az olvasás végéig él: az eredmény elküldése után dobódik el.
    fn mappa_ujraolvasas_indit(&self, ut: PathBuf, or: Option<F5Or>) {
        let Some(gyorstar) = self.gyorstar.clone() else {
            return;
        };
        let elozo_resz = self
            .sorban_allokkal(self.teljes_konyvtar())
            .into_iter()
            .filter(|mappa| mappa.ut.starts_with(&ut))
            .collect();
        let ki = self.felulet_ki.clone();
        crate::munkasok::picasa::indit_mappa_ujraolvasas(
            ut,
            self.gyoker.clone(),
            gyorstar,
            elozo_resz,
            move |ut, valtozasok, friss| {
                // a fogadó csak a program bezárásakor hiányzik
                drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::Ujraolvasva(
                    ut, valtozasok, friss,
                ))));
                drop(or);
            },
        );
    }

    pub(crate) fn ujraolvasast_ker(&mut self, ut: PathBuf, ki: Ujraolvasas) {
        match ki {
            Ujraolvasas::Figyelo => self.figyelo_olvasas.ujraolvasast_ker(ut),
            Ujraolvasas::Kepernyofelvetel => self.kepernyofelvetel_mappa_ujraolvasas_indit(ut),
        }
    }

    /// Egy mappa leírásai a többi mappa ismert leírásával kiegészítve: a beállítás a teljes
    /// listát cseréli, így a többi leírás eltűnne (#1017).
    fn leirasokat_kiegeszit(&self, eredmeny: Eredmeny) -> Eredmeny {
        let Eredmeny::MappaLeirasok {
            leirasok,
            kategoriak,
        } = eredmeny
        else {
            return eredmeny;
        };
        let allapot = self.allapot.borrow();
        let regiek = allapot.leirasok().iter();
        let leirasok = regiek
            .filter(|(ut, _)| !kategoriak.ertekek.contains_key(*ut))
            .map(|(ut, szoveg)| (ut.clone(), szoveg.clone()))
            .chain(leirasok)
            .collect();
        Eredmeny::MappaLeirasok {
            leirasok,
            kategoriak,
        }
    }

    /// A képernyőfelvétel kéri a saját mappája egyszeri beolvasását, az egyéb gyökereket nem.
    fn kepernyofelvetel_mappa_ujraolvasas_indit(&self, ut: PathBuf) {
        let elozo_resz = self
            .sorban_allokkal(self.teljes_konyvtar())
            .into_iter()
            .filter(|mappa| mappa.ut.starts_with(&ut))
            .collect();
        let ki = self.felulet_ki.clone();
        let index_ut = self.gyorstar.as_ref();
        crate::munkasok::picasa::indit_kepernyofelvetel_mappa_ujraolvasasa(
            ut,
            index_ut.map(|mappa| mappa.join(crate::munkasok::INDEX_FAJL)),
            elozo_resz,
            move |ut, valtozasok, friss, leirasok| {
                drop(ki.send(FeluletiEsemeny::Mappa(
                    MappaEsemeny::KepernyofelvetelUjraolvasva(
                        ut,
                        valtozasok,
                        friss,
                        Box::new(leirasok),
                    ),
                )));
            },
        );
    }

    /// Parancssori gyökérnél csak az olvasódik újra, a PicasaPy `rescan` (`_roots`) szerint.
    fn teljes_frissitest_indit(&self, app: &AppWindow) {
        let Some(gyorstar) = self.gyorstar.clone() else {
            hibat_mutat(app, "A képtár nem olvasható újra: nincs adatmappa.");
            return;
        };
        if !self.csak_gyoker {
            drop(
                self.felulet_ki
                    .send(FeluletiEsemeny::PicasaMappakUjratoltese(gyorstar)),
            );
            return;
        }
        crate::munkasok::picasa::indit_mappak_ujratoltes_gyokerekkel(
            self.gyoker.clone(),
            gyorstar,
            self.eredmeny_ki.clone(),
            true,
            self.importalas.importalt_gyokerek(None),
        );
    }

    fn mappa_ujraolvasas_indit_teljes(&self, ut: PathBuf) {
        let Some(gyorstar) = self.gyorstar.clone() else {
            return;
        };
        let elozo_resz = self
            .sorban_allokkal(self.teljes_konyvtar())
            .into_iter()
            .filter(|mappa| mappa.ut.starts_with(&ut))
            .collect();
        let ki = self.felulet_ki.clone();
        crate::munkasok::picasa::indit_mappa_ujraolvasas(
            ut,
            self.gyoker.clone(),
            gyorstar,
            elozo_resz,
            move |ut, valtozasok, friss| {
                drop(
                    ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::UjraolvasvaTeljes(
                        ut, valtozasok, friss,
                    ))),
                );
            },
        );
    }

    fn mappa_reszfa_ujraolvasas_indit(&self, ut: PathBuf) {
        let Some(gyorstar) = self.gyorstar.clone() else {
            return;
        };
        let elozo_resz = self
            .sorban_allokkal(self.teljes_konyvtar())
            .into_iter()
            .filter(|mappa| mappa.ut.starts_with(&ut))
            .collect();
        let ki = self.felulet_ki.clone();
        crate::munkasok::picasa::indit_mappa_reszfa_ujraolvasas(
            ut,
            self.gyoker.clone(),
            gyorstar,
            elozo_resz,
            move |ut, valtozasok, friss| {
                drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::Ujraolvasva(
                    ut, valtozasok, friss,
                ))));
            },
        );
    }

    /// Az újraolvasott mappa a mostani képtárba kerül, a betöltés sorában állók is megmaradnak.
    fn mappa_ujraolvasva(
        &mut self,
        app: &AppWindow,
        ut: &Path,
        valtozasok: Valtozasok,
        friss: Vec<Mappa>,
        kizaras_alkalmazasa: bool,
    ) {
        #[cfg(test)]
        teszt_mappa_ujraolvasast_jegyez(ut);
        let (valtozasok, friss) = if kizaras_alkalmazasa {
            let Some((valtozasok, friss)) = self.kizaras_szuro().bejarasbol(valtozasok, friss)
            else {
                return;
            };
            (valtozasok, friss)
        } else {
            (valtozasok, friss)
        };
        self.mappa_sor
            .retain(|utemezett| !utemezett.mappa.ut.starts_with(ut));
        let mut betoltott = mappat_illeszt(self.teljes_konyvtar(), ut, friss);
        // betöltés közben a sor darabjai még hátravannak: a rendezés a sor kiürülése után fut
        if self.mappa_sor.is_empty() {
            self.mappak_racsrendben(&mut betoltott);
        } else {
            self.racs_rendezest_ker();
        }
        let teljes = self.sorban_allokkal(betoltott.clone());
        self.nezot_megtartva_cserel(app, &valtozasok, teljes, Some(&betoltott));
    }

    /// A kilépés megvárja: félbeszakadt lomtárba helyezés nem maradhat (#942).
    fn mappatorlest_indit(&mut self, ut: PathBuf, kuka: Option<PathBuf>) {
        self.oldalsav_kezelo.borrow_mut().sajat_torles_indul(&ut);
        let ki = self.felulet_ki.clone();
        self.athelyezes.irok.felvesz(std::thread::spawn(move || {
            let eredmeny = crate::lomtar::mappa_kukaba(&ut, kuka.as_deref())
                .map(|_| ())
                .map_err(|hiba| TorlesiHiba::uj(&ut, format!("{hiba}: {}", ut.display())));
            // a fogadó csak a program bezárásakor hiányzik
            drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::Torolve(ut, eredmeny))));
        }));
    }

    fn eltavolitast_indit(&mut self, app: &AppWindow, ut: PathBuf) {
        let Some(gyorstar) = self.gyorstar.clone() else {
            hibat_mutat(app, "Az eltávolítás nem menthető: nincs adatmappa.");
            return;
        };
        let (gyoker, ki) = (self.gyoker.clone(), self.felulet_ki.clone());
        self.athelyezes.irok.felvesz(std::thread::spawn(move || {
            let eredmeny = eltavolitas_mentese(&gyorstar, &gyoker, &ut);
            // a fogadó csak a program bezárásakor hiányzik
            drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::Eltavolitva(
                ut, eredmeny,
            ))));
        }));
    }

    /// A mappa képeinek gyorstárazott bélyegképei háttérszálon törlődnek, utána a rács újrakéri.
    fn belyegeket_torol(&self, ut: &Path, teljes_reszfa: bool, teljes_frissites: bool) {
        let Some(gyorstar) = self.gyorstar.clone() else {
            return;
        };
        let utak: Vec<PathBuf> = self
            .teljes_konyvtar()
            .into_iter()
            .filter(|mappa| {
                if teljes_reszfa {
                    mappa.ut.starts_with(ut)
                } else {
                    mappa.ut == ut
                }
            })
            .flat_map(|mappa| mappa.fotok.into_iter().map(|foto| foto.ut))
            .collect();
        let ki = self.felulet_ki.clone();
        let mappa = ut.to_path_buf();
        std::thread::spawn(move || {
            // Olvashatatlan vagy leválasztott mappánál a régi bélyegkép marad.
            let bejaras = (mappa.is_dir()
                && !pr_scan::levalasztottnak_latszik(&mappa)
                && std::fs::read_dir(&mappa).is_ok())
            .then(|| pr_scan::fa_beolvas_hibaval(&mappa));
            if let Some(bejaras) = bejaras {
                for kep in &utak {
                    let kep_mappaja_olvashatatlan = bejaras
                        .olvashatatlan_mappak
                        .iter()
                        .any(|olvashatatlan| kep.starts_with(olvashatatlan));
                    if !bejaras.olvashatatlan_kepek.contains(kep) && !kep_mappaja_olvashatatlan {
                        crate::belyeg_szerkesztes::elavult_belyegek_torlese(kep, &gyorstar);
                    }
                }
            }
            let esemeny = if teljes_frissites {
                MappaEsemeny::TeljesBelyegekTorolve(mappa)
            } else if teljes_reszfa {
                MappaEsemeny::ReszfaUjraolvasas(mappa)
            } else {
                MappaEsemeny::BelyegekTorolve(mappa)
            };
            drop(ki.send(FeluletiEsemeny::Mappa(esemeny)));
        });
    }
}

#[cfg(test)]
static TESZT_MAPPA_UJRAOLVASASOK: OnceLock<Mutex<HashMap<PathBuf, usize>>> = OnceLock::new();

/// Az alkalmazott újraolvasások száma mappánként, a próbáknak.
#[cfg(test)]
pub(crate) fn teszt_mappa_ujraolvasas_db(ut: &Path) -> usize {
    TESZT_MAPPA_UJRAOLVASASOK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(ut)
        .copied()
        .unwrap_or_default()
}

#[cfg(test)]
fn teszt_mappa_ujraolvasast_jegyez(ut: &Path) {
    let mut szamlalo = TESZT_MAPPA_UJRAOLVASASOK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    *szamlalo.entry(ut.to_path_buf()).or_default() += 1;
}

/// Az `ut` alatti mappák helyére a `friss` lista kerül. Az utolsó mappa az utolsó marad: a
/// betöltés sora a még hiányzó képeit ahhoz fűzi.
fn mappat_illeszt(mut mappak: Vec<Mappa>, ut: &Path, friss: Vec<Mappa>) -> Vec<Mappa> {
    let regi_hely = mappak.iter().position(|mappa| mappa.ut.starts_with(ut));
    mappak.retain(|mappa| !mappa.ut.starts_with(ut));
    let hely = regi_hely.unwrap_or_else(|| {
        let utolso = mappak.len().saturating_sub(1);
        let nagyobb = mappak.iter().position(|mappa| mappa.ut.as_path() > ut);
        nagyobb.unwrap_or(utolso)
    });
    let hely = hely.min(mappak.len());
    mappak.splice(hely..hely, friss);
    mappak
}

fn hibat_mutat(app: &AppWindow, uzenet: &str) {
    let ablak = app.global::<TarsitasAllapot>();
    ablak.set_hiba_cim(crate::megnyitas_ezzel::HIBAABLAK_CIM.magyar.into());
    ablak.set_hiba(uzenet.into());
}
