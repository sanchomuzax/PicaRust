//! A rács kijelölési, billentyű- és méreteseményei.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::Instant;

use slint::{ComponentHandle, Model, ModelRc};

use crate::beallitas::{MAX_BELYEGMERET, MIN_BELYEGMERET};
use crate::beallitas_tar::tarolt_cella_meret;
use crate::elrendezes;
use crate::kijeloles::CsoportTartomany;
use crate::racsmodell::{Allapot, RacsModell};
use crate::AppWindow;

use super::{mappa_rendezes_felulet as rendezes, rejtett_kepek_felulet as rejtett};
use super::{munkasok, Kezelo};

#[path = "racs_felulet_csoport.rs"]
mod csoport;
#[path = "racs_felulet_esemeny.rs"]
mod esemeny;
#[path = "racs_felulet_kijeloles.rs"]
mod kijeloles_parancs;
#[path = "racs_lasszo.rs"]
mod lasszo;
#[path = "racs_nagyito_felulet.rs"]
mod nagyito;
#[path = "racs_felulet_talca.rs"]
mod talca;
#[cfg(test)]
#[path = "racs_felulet_tulajdonsag_905.rs"]
mod tulajdonsag_905;
#[path = "racs_felulet_vagolap.rs"]
pub(super) mod vagolap;
pub(super) use csoport::mappa_valasztasa;
use csoport::{album_ugras, csoport_tartomany, mappa_a_kepnel};
pub(crate) use esemeny::{konyvtar_szelere, FelosztasTartomany, FeluletiEsemeny, Ujraolvasas};

/// A rácsot a modellhez köti a látható sorablak két kérdésével együtt: melyik az első látható sor,
/// és milyen magas a lista. A képernyőkép-mód a többi eseményt nem köti be, ezt igen.
pub(super) fn modellt_beallit(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    modell: &Rc<RacsModell>,
) {
    app.set_sorok(ModelRc::from(Rc::clone(modell)));
    app.global::<crate::AthelyezesAllapot>()
        .set_foto_utak(ModelRc::new(vagolap::FotoUtak(Rc::clone(allapot))));
    // rajzolás közben senki nem írja az állapotot; ha mégis, a lista eleje látszik
    let a = Rc::clone(allapot);
    app.on_racs_elso_sor(move |gorgetes, kepsor, _sor_db| {
        a.try_borrow().map_or(0, |a| {
            i32::try_from(a.elso_lathato(gorgetes, kepsor)).unwrap_or(0)
        })
    });
    let a = Rc::clone(allapot);
    app.on_racs_lista_magassag(move |kepsor, _sor_db| {
        a.try_borrow().map_or(0.0, |a| a.lista_magassag(kepsor))
    });
}
/// A rács eseményeit köti be (kattintás, Összes kijelölése, méretcsúszka, Ctrl+Home, Ctrl+End).
pub(super) fn bekot_visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    super::athelyezes_felulet::bekot(app, felulet_ki);
    nagyito::bekot(app, allapot);
    lasszo::bekot(app, felulet_ki);
    let kep_ki = felulet_ki.clone();
    app.on_kep_kattintas(move |id, ctrl, shift| {
        let _ = kep_ki.send(FeluletiEsemeny::KepKattintas(id as usize, ctrl, shift));
    });
    let billentyu_ki = felulet_ki.clone();
    app.on_racs_billentyu(move |billentyu, shift| {
        let _ = billentyu_ki.send(FeluletiEsemeny::RacsBillentyu(billentyu.into(), shift));
    });
    let minden_ki = felulet_ki.clone();
    app.on_minden_kijeloles(move || {
        let _ = minden_ki.send(FeluletiEsemeny::MindenKijeloles);
    });
    let torles_ki = felulet_ki.clone();
    app.on_kijeloles_torles(move || {
        let _ = torles_ki.send(FeluletiEsemeny::KijelolesTorlese);
    });
    let megforditas_ki = felulet_ki.clone();
    app.on_kijeloles_megfordit(move || {
        let _ = megforditas_ki.send(FeluletiEsemeny::KijelolesMegforditasa);
    });
    let idorend = app.global::<crate::IdorendAllapot>();
    let album_ki = felulet_ki.clone();
    idorend.on_album_mutatas(move |token, kep| {
        let _ = album_ki.send(FeluletiEsemeny::AlbumValasztva(token.into()));
        let _ = album_ki.send(FeluletiEsemeny::KepUtKijeloles(kep.into()));
    });
    let mappa_ki = felulet_ki.clone();
    idorend.on_mappa_albumbol(move |mappa| {
        let mappa = String::from(mappa);
        let _ = mappa_ki.send(FeluletiEsemeny::MappaUtValasztva(mappa.clone()));
        let _ = mappa_ki.send(FeluletiEsemeny::MappaElsoKepe(mappa));
    });
    let meret_ki = felulet_ki.clone();
    app.on_cella_meret_valtozott(move |meret| {
        let _ = meret_ki.send(FeluletiEsemeny::CellaMeret(meret));
    });
    let (gyenge, a) = (app.as_weak(), Rc::clone(allapot));
    app.on_konyvtar_szele(move |vegere| {
        let Some(app) = gyenge.upgrade() else { return };
        app.set_racs_felhasznalo_gorgetett(true);
        konyvtar_szelere(&app, &a, vegere);
    });
    let (gyenge, a) = (app.as_weak(), Rc::clone(allapot));
    app.on_album_ugras(move |lefele| {
        let Some(app) = gyenge.upgrade() else { return };
        album_ugras(&app, &a, lefele);
    });
    let leiras_ki = felulet_ki.clone();
    app.on_leiras_szerkesztve(move |mappa, szoveg| {
        if let Ok(mappa) = usize::try_from(mappa) {
            let _ = leiras_ki.send(FeluletiEsemeny::LeirasSzerkesztve(mappa, szoveg.into()));
        }
    });
    let csillag_ki = felulet_ki.clone();
    app.on_fejlec_csillagozottak(move || {
        let _ = csillag_ki.send(FeluletiEsemeny::CsillagozottakKijelolese);
    });
    let figyelmezteto = app.global::<crate::FigyelmeztetoAllapot>();
    let (elrejt_ki, elvet_ki) = (felulet_ki.clone(), felulet_ki.clone());
    figyelmezteto.on_serult_elrejt(move || {
        drop(elrejt_ki.send(FeluletiEsemeny::SerultKepekElrejtese));
    });
    figyelmezteto.on_serult_elvet(move || {
        drop(elvet_ki.send(FeluletiEsemeny::SerultKepekElvetese));
    });
}

/// A Nézet menü feliratmód-parancsait a rács eseménysorába teszi, a többit a mappanézet kezeli.
pub(super) fn bekot_nezet_menu(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    oldalsav_kezelo: &Rc<RefCell<super::oldalsav_felulet::OldalsavKezelo>>,
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    let (gyenge, allapot, oldalsav, felirat_ki) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(oldalsav_kezelo),
        felulet_ki.clone(),
    );
    app.on_nezet_menu_valasztva(move |azonosito| {
        let Some(app) = gyenge.upgrade() else { return };
        let azonosito = azonosito.as_str();
        let mod_ertek = crate::belyegfelirat::menu_mod(azonosito).unwrap_or(azonosito);
        if crate::belyegfelirat::MODOK.contains(&mod_ertek) {
            oldalsav.borrow_mut().felirat_mod_felhasznaloi_valtas = true;
            let _ = felirat_ki.send(FeluletiEsemeny::BelyegfeliratMod(mod_ertek.to_owned()));
        } else if super::mappasorrend::rendezo_tetel(azonosito) {
            let _ = felirat_ki.send(FeluletiEsemeny::BelyegfeliratMod(azonosito.into()));
        } else if azonosito == "menuViewHidden" {
            let _ = felirat_ki.send(FeluletiEsemeny::RejtettKepekKapcsolo);
        } else {
            super::oldalsav_felulet::nezet_menu_valasztas(&app, &allapot, &oldalsav, azonosito);
        }
    });
    let hidden = app.global::<crate::felulet_generalt::RejtettJelszoAllapot>();
    let kezeles_ki = felulet_ki.clone();
    hidden.on_kezeles_kerve(move || {
        let _ = kezeles_ki.send(FeluletiEsemeny::RejtettJelszoKezelesKerve);
    });
    let jelszo_ki = felulet_ki.clone();
    hidden.on_bekuldes(move |jelszo| {
        let _ = jelszo_ki.send(FeluletiEsemeny::RejtettJelszoBekuldes(jelszo.into()));
    });
    let csere_ki = felulet_ki.clone();
    hidden.on_csere_kerve(move || {
        let _ = csere_ki.send(FeluletiEsemeny::RejtettJelszoCsereKerve);
    });
    let torles_ki = felulet_ki.clone();
    hidden.on_torles_kerve(move || {
        let _ = torles_ki.send(FeluletiEsemeny::RejtettJelszoTorlesKerve);
    });
    let megse_ki = felulet_ki.clone();
    hidden.on_megse_kert(move || {
        let _ = megse_ki.send(FeluletiEsemeny::RejtettJelszoMegse);
    });
    let tulajdonsag = app.global::<crate::TulajdonsagAllapot>();
    let tulajdonsag_ki = felulet_ki.clone();
    tulajdonsag.on_kapcsol(move || {
        let _ = tulajdonsag_ki.send(FeluletiEsemeny::TulajdonsagokKapcsol);
    });
    let cimke = app.global::<crate::felulet_generalt::CimkePanelAllapot>();
    let cimke_ki = felulet_ki.clone();
    cimke.on_panel_kapcsol(move || {
        let _ = cimke_ki.send(FeluletiEsemeny::CimkePanelKapcsol);
    });
    let cimke_ki = felulet_ki.clone();
    cimke.on_bekuldes(move || {
        let _ = cimke_ki.send(FeluletiEsemeny::CimkeBekuldes);
    });
    let cimke_ki = felulet_ki.clone();
    cimke.on_hozzaadas(move |cimke| {
        let _ = cimke_ki.send(FeluletiEsemeny::CimkeHozzaadas(cimke.into()));
    });
    let cimke_ki = felulet_ki.clone();
    cimke.on_eltavolitas(move |cimke| {
        let _ = cimke_ki.send(FeluletiEsemeny::CimkeEltavolitas(cimke.into()));
    });
    let cimke_ki = felulet_ki.clone();
    cimke.on_ures_ablak_bezar(move || {
        let _ = cimke_ki.send(FeluletiEsemeny::CimkePanelUresBezar);
    });
    let cimke_ki = felulet_ki.clone();
    cimke.on_gyorscimke(move |index| {
        if let Ok(index) = usize::try_from(index) {
            let _ = cimke_ki.send(FeluletiEsemeny::CimkeGyorscimke(index));
        }
    });
}

/// Az induló beállítások között érkező feliratmódot is a rácsra alkalmazza.
pub(super) fn alkalmaz_indulo_beallitas(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    indulo: crate::munkasok::InduloBeallitas,
) {
    let rejtett_beallitas = (
        indulo.tarolt.rejtettek_latszanak.clone(),
        indulo.tarolt.rejtett_jelszo_lenyomat.clone(),
    );
    let szin_mru = indulo.tarolt.szin_mru.clone();
    let mod_ertek = indulo.tarolt.felirat_mod.clone();
    let cella_meret = tarolt_cella_meret(indulo.tarolt.cella_meret.as_deref());
    super::nezo_felulet::enter_beallitas_alkalmazasa(app, &indulo);
    crate::beallitasok_felulet::indulo_beallitas_alkalmazasa(app, &indulo);
    super::nezo_felulet::felirat_atvetel_kihagyva_beallit(&indulo.tarolt);
    let felhasznaloi_valtas = kezelo
        .oldalsav_kezelo
        .borrow()
        .felirat_mod_felhasznaloi_valtas;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_indulo_beallitas(app, indulo);
    super::nezo_felulet::param_recent_szin_beallit(app, &szin_mru);
    if !felhasznaloi_valtas {
        if let Some(mod_ertek) = mod_ertek {
            kezelo.belyegfelirat_mod_beallit(app, &mod_ertek, false);
        }
    }
    if kezelo.allapot.borrow().mentett_cella_meret.is_none() {
        kezelo.allapot.borrow_mut().mentett_cella_meret = Some(cella_meret);
        app.set_cella_meret(f32::from(cella_meret));
        kezelo.atmeretezes(app);
    }
    rejtett::indulo_beallitas(kezelo, app, rejtett_beallitas);
}

/// A rácsban megnyitott kép előnézetét azonnal, a teljes képet háttérben kéri.
pub(crate) fn kep_megnyitasa(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    id: usize,
    ki: &Sender<munkasok::Eredmeny>,
) -> bool {
    let (foto, elonezet, megnyitas_sorszam, fuggoben_levo_szerkesztes) = {
        let mut allapot = allapot.borrow_mut();
        let Some((foto, elonezet)) = allapot.megnyit(id) else {
            return false;
        };
        let megnyitas_sorszam = allapot.nagy_kep_sorszam_novel();
        let fuggoben_levo_szerkesztes = allapot.fuggoben_levo_szerkesztes(&foto.ut);
        (foto, elonezet, megnyitas_sorszam, fuggoben_levo_szerkesztes)
    };
    app.set_nezo_cim(foto.ut.display().to_string().into());
    // az előnézet a rács már elforgatott bélyegképe: a forgatás a nagy képpel jön (#683)
    app.set_nezo_forgatas(0);
    crate::nezo_felirat::elonezet_latszik(app, true);
    app.set_nezo_kep(elonezet.unwrap_or_default());
    app.set_nezo_aktualis_video(super::nezo_felulet::foto_video_e(&foto));
    if !app.get_nezo_nyitva() {
        app.set_nezo_nyitva(true);
    }
    crate::hisztogram::megnyitott_kep_betoltese(
        id,
        megnyitas_sorszam,
        foto,
        fuggoben_levo_szerkesztes,
        ki.clone(),
    );
    true
}

impl Kezelo {
    /// A háttérből érkező csillagállapotot átadja a rács modelljének.
    pub(super) fn csillagok_beallit(&mut self, kepek: HashSet<PathBuf>) {
        if self.allapot.borrow_mut().csillagok_beallit(kepek) {
            self.modell.ujraepit();
        }
    }

    /// A rács teendői egy időzítőütemben: a keresés, az üres rács üzenete, az Esc-nek szóló
    /// kijelölésjelzés és az oszlopszám.
    pub(super) fn racs_utem(&mut self, app: &AppWindow) {
        self.atnevezes_utem(app);
        // a keresés utáni visszagörgetés erre a jelzőre vár
        app.set_racs_tartalom(self.allapot.borrow().teljes_magassag());
        self.kereso_utem(app);
        app.set_ures_racs_uzenet(crate::ures_allapot::uzenet_latszik(
            self.indulo.kesz,
            self.mappa_sor.len(),
            self.figyelo_olvasas.olvas(Instant::now()),
            self.allapot.borrow().lathato_db(),
        ));
        let van = !self.kijeloles.kijelolt().is_empty();
        app.set_van_kijeloles(van);
        // nyitott nézőben a PicasaPy tálcagombja tiltott (`TrayActionArea.qml`)
        app.global::<crate::AthelyezesAllapot>()
            .set_export_engedelyezett(van && !app.get_nezo_nyitva());
        if let Some(gyorstar) = self.gyorstar.as_deref() {
            let allapot = self.allapot.borrow();
            self.tulajdonsag
                .frissit(app, &allapot, self.kijeloles.kijelolt(), gyorstar);
        }
        self.atmeretezes(app);
    }

    pub(crate) fn kepernyokep_allapot(
        &mut self,
        app: &AppWindow,
        kijelolt: Option<usize>,
        cella_meret: u16,
    ) -> Result<(), String> {
        app.set_cella_meret(f32::from(cella_meret));
        self.atmeretezes(app);
        let Some(id) = kijelolt else { return Ok(()) };
        if id >= self.allapot.borrow().fotok.len() {
            return Err(format!("hibás --kijelolt index: {id}"));
        }
        let (mappa, csoport) = {
            let allapot = self.allapot.borrow();
            let mappa = mappa_a_kepnel(&allapot, id);
            let csoport = mappa.and_then(|mappa| {
                let tartomany = allapot.mappak[mappa].tartomany;
                CsoportTartomany::uj(tartomany.elso, tartomany.elso + tartomany.db - 1)
            });
            (mappa, csoport)
        };
        self.kijeloles.kattintas(id, false, false, csoport);
        if let Some(mappa) = mappa {
            self.valassz_mappat_gorgetes_nelkul(app, mappa);
        }
        self.kijeloles_frissites(app);
        Ok(())
    }

    pub(super) fn feluleti_esemenyek(&mut self, app: &AppWindow) {
        self.varakozok_uteme(app);
        while let Ok(esemeny) = self.felulet_be.try_recv() {
            self.sav.bevitel(Instant::now());
            let kijeloles_elotte = self
                .van_atnevezes_pillanatkep()
                .then(|| self.kijeloles.clone());
            if self.mappa_mozgas_elutasit(app, &esemeny) {
                continue;
            }
            match esemeny {
                FeluletiEsemeny::MappaValasztva(mappa) => {
                    self.regi_kijeloles_elengedese(app, mappa);
                    self.valassz_mappat(app, mappa);
                }
                FeluletiEsemeny::MappaSzukites(ut) => self.mappara_szukit(app, &ut),
                FeluletiEsemeny::MappaUtValasztva(ut) => {
                    self.kereses.borrow_mut().kilepes_gorgetes_nelkul(app);
                    {
                        let mut ok = self.oldalsav_kezelo.borrow_mut();
                        let mut a = self.allapot.borrow_mut();
                        ok.albumok.vissza_konyvtarba(
                            app,
                            &mut a,
                            &mut self.kijeloles,
                            &self.modell,
                        );
                    }
                    let mappa = self.allapot.borrow().mappa_index_ut(&ut);
                    if let Some(mappa) = mappa {
                        self.kijeloles.mappa_valtas();
                        self.kijeloles_frissites(app);
                        self.valassz_mappat(app, mappa);
                    }
                }
                FeluletiEsemeny::AlbumValasztva(token) => {
                    self.kereses_torlese(app);
                    let mut ok = self.oldalsav_kezelo.borrow_mut();
                    let mut a = self.allapot.borrow_mut();
                    ok.albumok.album_valasztas(
                        app,
                        &mut a,
                        &mut self.kijeloles,
                        &self.modell,
                        &token,
                    );
                    drop((a, ok));
                    // az album-váltás törli a kijelölést, a kép helyi menüje is ezt lássa
                    self.kijeloles_kozzetetele(app);
                }
                FeluletiEsemeny::KepKattintas(id, ctrl, shift) => {
                    self.kep_kattintasa(app, id, ctrl, shift);
                }
                FeluletiEsemeny::RacsBillentyu(billentyu, shift) => {
                    self.racs_billentyu(app, &billentyu, shift);
                }
                FeluletiEsemeny::Lasszo(keret) => self.lasszo(app, keret),
                FeluletiEsemeny::KepUtKijeloles(ut) => {
                    let cel = std::path::Path::new(&ut);
                    let id = self.allapot.borrow().fotok.iter().position(|f| f.ut == cel);
                    if let Some(id) = id {
                        self.kep_kattintasa(app, id, false, false);
                    }
                }
                FeluletiEsemeny::MappaElsoKepe(ut) => {
                    let id = {
                        let a = self.allapot.borrow();
                        a.mappa_index_ut(&ut)
                            .and_then(|index| a.mappak.get(index))
                            .map(|mappa| mappa.tartomany)
                            // a szűrt vagy rejtett kép nem jelölhető ki
                            .and_then(|t| {
                                (t.elso..t.elso + t.db).find(|id| a.foto_helye(*id).is_some())
                            })
                    };
                    if let Some(id) = id {
                        self.kep_kattintasa(app, id, false, false);
                    }
                }
                FeluletiEsemeny::BelyegfeliratMod(ertek) => self.felirat_vagy_rendezes(app, &ertek),
                FeluletiEsemeny::MindenKijeloles => self.minden_kijeloles(app),
                FeluletiEsemeny::KijelolesMegforditasa => self.kijeloles_megforditasa(app),
                FeluletiEsemeny::KijelolesTorlese => {
                    // ugyanaz a törlés, mint mappaváltáskor
                    self.kijeloles.mappa_valtas();
                    self.kijeloles_frissites(app);
                }
                FeluletiEsemeny::CellaMeret(meret) => {
                    let meret = crate::beallitas_tar::kerekitett_cella_meret(meret);
                    app.set_cella_meret(f32::from(meret));
                    self.atmeretezes(app);
                    // a csúszka már átállította a tulajdonságot, a mentetthez mérünk
                    if self.allapot.borrow().mentett_cella_meret != Some(meret) {
                        self.allapot.borrow_mut().mentett_cella_meret = Some(meret);
                        if let Some(iro) = &self.oldalsav_kezelo.borrow().iro {
                            iro.cella_meretet_ment(meret);
                        }
                    }
                }
                FeluletiEsemeny::PicasaMappakUjratoltese(gyorstar) => {
                    munkasok::picasa::indit_mappak_ujratoltes_gyokerekkel(
                        self.gyoker.clone(),
                        gyorstar,
                        self.eredmeny_ki.clone(),
                        false,
                        self.importalas.importalt_gyokerek(None),
                    );
                }
                FeluletiEsemeny::MappaRendezesKesz(olvasott) => {
                    rendezes::rendezes_kesz(self, app, olvasott);
                }
                FeluletiEsemeny::MappaRendezesHiba(uzenet) => rendezes::hiba(app, uzenet),
                FeluletiEsemeny::AlbumRendezesKesz(token, sorrend, hiba) => {
                    rendezes::album_rendezes_kesz(self, app, &token, &sorrend, hiba);
                }
                FeluletiEsemeny::ImportUtaniUjratoltes(gyorstar, uj_gyokerek) => {
                    // a húzás hozzáad a felvett gyökerekhez, nem cseréli őket (#1020)
                    let gyokerek = crate::huzas_felvetel::gyokerek_hozzaad(
                        self.importalas.importalt_gyokerek(None),
                        &uj_gyokerek,
                    );
                    let importalt_gyokerek = self.importalas.importalt_gyokerek(Some(gyokerek));
                    munkasok::picasa::indit_mappak_ujratoltes_gyokerekkel(
                        self.gyoker.clone(),
                        gyorstar,
                        self.eredmeny_ki.clone(),
                        self.csak_gyoker,
                        importalt_gyokerek,
                    );
                }
                FeluletiEsemeny::LeirasSzerkesztve(mappa, szoveg) => {
                    let ut = self.allapot.borrow().mappa_ut(mappa);
                    if let Some(ut) = ut {
                        self.leiras_iro.ment(ut, szoveg);
                    }
                }
                FeluletiEsemeny::CsillagozottakKijelolese => self.csillagozottak_kijelolese(app),
                FeluletiEsemeny::CsillagValtozott(uj) => self.csillag_valtozott(app, &uj),
                FeluletiEsemeny::AthelyezesKerelem(id, cel) => {
                    let utak = self.huzott_utak(id);
                    self.athelyezes.kerelem(utak, cel);
                }
                FeluletiEsemeny::KeziSorrendKerelem(id, x, y) => {
                    self.kezi_sorrend_keres(app, id, x, y);
                }
                FeluletiEsemeny::AthelyezesValasz(kod) => self.athelyezes_valasz(app, kod),
                FeluletiEsemeny::MappaTulajdonsagKerelem(ut) => self.mappa_tulajdonsag_nyitas(ut),
                FeluletiEsemeny::FajlmuveletKerelem(kod) => {
                    vagolap::fajlmuvelet_keres(self, app, kod)
                }
                FeluletiEsemeny::RendszerVagolapKeres => {
                    vagolap::menu_olvasas_inditasa(self, app);
                    vagolap::szovegjelzo_frissitese(app, &self.felulet_ki);
                }
                FeluletiEsemeny::SzovegVagolapOlvasva(ut, szoveg, masolas) => {
                    vagolap::szoveg_vagolap_olvasva(app, &ut, szoveg, masolas)
                }
                FeluletiEsemeny::SzovegVagolapIrva(irt, eredmeny) => {
                    vagolap::szoveg_vagolap_irva(self, app, &irt, eredmeny);
                    vagolap::szovegjelzo_frissitese(app, &self.felulet_ki);
                }
                FeluletiEsemeny::TorlesKesz(utak) => self.torles_kesz_es_sor(app, utak),
                FeluletiEsemeny::AthelyezesUjMappaba(album) => self.uj_mappaba(app, album),
                FeluletiEsemeny::AtnevezesKerelem => self.atnevezes_nyitas(app),
                FeluletiEsemeny::MappaAthelyezesKerelem(ut) => {
                    self.mappa_athelyezes_kerelem(app, ut, false)
                }
                esemeny @ (FeluletiEsemeny::TorlesKerelem(_)
                | FeluletiEsemeny::AthelyezesKerelemUtak(..)
                | FeluletiEsemeny::AtnevezesKerelemUtak(_)
                | FeluletiEsemeny::ExportalasKerelemUtak(_)
                | FeluletiEsemeny::UjMappabaUtak(..)
                | FeluletiEsemeny::TalcaUjAlbumUtak(..)
                | FeluletiEsemeny::KepmenuUjAlbumUtak(..)
                | FeluletiEsemeny::CsillagozasKerelem(..)
                | FeluletiEsemeny::CsoportosKerelem(..)
                | FeluletiEsemeny::NezoEffektKerelem(..)
                | FeluletiEsemeny::TalcaCsillagUtak(_)
                | FeluletiEsemeny::AlbumhozAdUtak(..)
                | FeluletiEsemeny::AlbumbolKivetelKerelem(..)
                | FeluletiEsemeny::AlbumbolKivetelUtak(..)
                | FeluletiEsemeny::HatterkepKerelemUt(_)) => {
                    self.varakozo_indit(app, esemeny);
                }
                FeluletiEsemeny::SorbanAlltAlbumbolKivesz(token, utak) => {
                    if !self.albumbol(token, utak) {
                        self.varakozo_iras_kesz();
                    }
                }
                FeluletiEsemeny::SorbanAlltIrasKesz => self.varakozo_iras_kesz(),
                FeluletiEsemeny::SorbanAlltTorlesKesz => self.varakozo_torles_kesz(),
                FeluletiEsemeny::SorbanAlltTorlesVissza(utak) => {
                    self.sorban_allt_torles_vissza(app, utak)
                }
                FeluletiEsemeny::SorbanAlltMappaElmaradt => {}
                FeluletiEsemeny::ExportalasKerelem => self.exportalas_nyitas(app),
                FeluletiEsemeny::Talca(esemeny) => self.talca_esemeny(app, esemeny),
                FeluletiEsemeny::SerultKepekElrejtese => {
                    let irok = &mut self.athelyezes.irok;
                    self.serult.elrejt(app, &self.eredmeny_ki, irok);
                }
                FeluletiEsemeny::SerultKepekElvetese => self.serult.elvet(app),
                FeluletiEsemeny::HatterkepKerelem => self.hatterkep_keres(app),
                FeluletiEsemeny::HatterkepValasz(elfogadva) => {
                    self.hatterkep_valasz(app, elfogadva)
                }
                FeluletiEsemeny::ExportalasValasz(kod) => {
                    self.athelyezes
                        .export_valasz(app, kod, self.gyorstar.as_deref())
                }
                FeluletiEsemeny::AthelyezesZeneTallozas => self.athelyezes.zene_tallozas(app),
                FeluletiEsemeny::MappaUjraolvasas(ut, ki) => self.ujraolvasast_ker(ut, ki),
                FeluletiEsemeny::AlbumMenu(e) => self.album_menu_esemeny(app, e),
                FeluletiEsemeny::Gyujtemeny(e) => self.gyujtemeny_esemeny(app, e),
                FeluletiEsemeny::ImportalasKerelem => self.importalas.nyitas(app),
                FeluletiEsemeny::Mappa(e) => self.mappa_esemeny_es_sor(app, e),
                FeluletiEsemeny::SorokValtoztak(sorok) => {
                    for sor in sorok {
                        self.modell.sor_valtozott(sor);
                    }
                }
                FeluletiEsemeny::EffektusSorokValtoztak(sorok, utak) => {
                    self.effektus_sorok_valtoztak(app, sorok, &utak);
                }
                FeluletiEsemeny::RejtettKepekKapcsolo => rejtett::kapcsolo(self, app),
                FeluletiEsemeny::RejtettJelszoKezelesKerve => {
                    rejtett::jelszo_kezeles_kerese(self, app);
                }
                FeluletiEsemeny::RejtettJelszoImport => {
                    rejtett::zarj_importalt_jelszoval(self, app);
                }
                FeluletiEsemeny::RejtettJelszoBekuldes(jelszo) => {
                    rejtett::jelszo_bekuldese(self, app, &jelszo);
                }
                FeluletiEsemeny::RejtettJelszoCsereKerve => rejtett::csere_kerese(self, app),
                FeluletiEsemeny::RejtettJelszoTorlesKerve => rejtett::torles_kerese(self, app),
                FeluletiEsemeny::RejtettJelszoMegse => rejtett::megse(self, app),
                FeluletiEsemeny::TulajdonsagokKapcsol => {
                    let Some(gyorstar) = self.gyorstar.as_deref() else {
                        continue;
                    };
                    let allapot = self.allapot.borrow();
                    self.tulajdonsag
                        .kapcsol(app, &allapot, self.kijeloles.kijelolt(), gyorstar);
                }
                FeluletiEsemeny::CimkePanelKapcsol => {
                    if self.tulajdonsag.cimkek.is_none() {
                        self.tulajdonsag.cimkek = Some(
                            crate::cimkepanel_felulet::CimkePanelFelulet::indit(
                                self.eredmeny_ki.clone(),
                            ),
                        );
                    }
                    if let Some(cimkek) = &mut self.tulajdonsag.cimkek {
                        cimkek.panel_kapcsol(app);
                    }
                }
                FeluletiEsemeny::CimkeBekuldes => {
                    if let Some(cimkek) = &mut self.tulajdonsag.cimkek {
                        cimkek.bekuldes(app);
                    }
                }
                FeluletiEsemeny::CimkeHozzaadas(cimke) => {
                    if let Some(cimkek) = &mut self.tulajdonsag.cimkek {
                        cimkek.hozzaadas(app, cimke);
                    }
                }
                FeluletiEsemeny::CimkeEltavolitas(cimke) => {
                    if let Some(cimkek) = &mut self.tulajdonsag.cimkek {
                        cimkek.eltavolitas(app, cimke);
                    }
                }
                FeluletiEsemeny::CimkePanelUresBezar => {
                    if let Some(cimkek) = &mut self.tulajdonsag.cimkek {
                        cimkek.ures_bezar(app);
                    }
                }
                FeluletiEsemeny::CimkeGyorscimke(index) => {
                    if let Some(cimkek) = &mut self.tulajdonsag.cimkek {
                        cimkek.gyorscimke(index);
                    }
                }
            }
            if kijeloles_elotte.is_some_and(|elotte| elotte != self.kijeloles) {
                self.csere_utani_kijeloles_elvetese();
            }
        }
    }

    /// A húzott képek útjai: a teljes kijelölés, ha a lenyomott kép is benne van.
    pub(super) fn huzott_utak(&self, lenyomott: usize) -> Vec<PathBuf> {
        let mut idk = self.kijeloles.kijelolt().to_vec();
        if !idk.contains(&lenyomott) {
            return Vec::new();
        }
        let allapot = self.allapot.borrow();
        // a látott sorrend: keresés közben ez eltér az azonosítókétól (#935)
        idk.sort_unstable_by_key(|&id| allapot.foto_helye(id));
        idk.iter()
            .filter_map(|&id| allapot.fotok.get(id).map(|foto| foto.ut.clone()))
            .collect()
    }

    /// A húzott kijelölés kézi sorrendje (#970): `priority=` vagy `albumorder=`.
    fn kezi_sorrend_keres(&self, app: &AppWindow, lenyomott: usize, x: f32, y: f32) {
        let Some(cel) = rendezes::racs_cel(app, &self.allapot.borrow(), x, y) else {
            return;
        };
        let utak = self.huzott_utak(lenyomott);
        let lathato = {
            let allapot = self.allapot.borrow();
            let (lathato, helyek) = rendezes::huzott_helyek(&allapot, &utak);
            if rendezes::sajat_helyere_ejtes(&helyek, cel.and_then(|id| allapot.foto_helye(id))) {
                return;
            }
            lathato
        };
        if self.oldalsav_kezelo.borrow().albumok.felretett().is_some() {
            let token = app.get_aktiv_album().to_string();
            let (jelenlegi, cel_ut) = {
                let oldalsav = self.oldalsav_kezelo.borrow();
                let jelenlegi = oldalsav.albumok.albumlista.tagok(&token, true);
                let cel_ut =
                    cel.and_then(|id| self.allapot.borrow().fotok.get(id).map(|f| f.ut.clone()));
                (jelenlegi, cel_ut)
            };
            if !token.starts_with(']') {
                rendezes::album_kezi_indit(token, jelenlegi, utak, cel_ut);
            }
            return;
        }
        let Some(mappa) = utak.first().and_then(|ut| ut.parent()).map(PathBuf::from) else {
            return;
        };
        if utak.iter().any(|ut| ut.parent() != Some(mappa.as_path())) {
            return;
        }
        let cel_nev = cel.and_then(|id| {
            let allapot = self.allapot.borrow();
            let foto = allapot.fotok.get(id)?;
            // másik mappa képére vagy vége fölött ejtve a blokk a forrásmappa végére kerül, ahogy a PicasaPy -1 célja
            (foto.ut.parent() == Some(mappa.as_path()))
                .then(|| {
                    foto.ut
                        .file_name()
                        .map(|nev| nev.to_string_lossy().into_owned())
                })
                .flatten()
        });
        let mozgatott: Vec<String> = utak
            .iter()
            .filter_map(|ut| ut.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        let lathato = lathato
            .iter()
            .filter(|ut| ut.parent() == Some(mappa.as_path()))
            .filter_map(|ut| ut.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        rendezes::kezi_indit(mappa, mozgatott, cel_nev, lathato);
    }

    fn kep_kattintasa(&mut self, app: &AppWindow, id: usize, ctrl: bool, shift: bool) {
        let (mappa, kattintott_csoport, horgony_csoport, horgony_mappa, foto_db) = {
            let allapot = self.allapot.borrow();
            let mappa = mappa_a_kepnel(&allapot, id);
            let horgony = self.kijeloles.horgony().or(self.kijeloles.kurzor());
            let csoport = |sor: usize| {
                allapot.mappak.iter().find_map(|adat| {
                    (sor >= adat.tartomany.elso && sor < adat.tartomany.elso + adat.tartomany.db)
                        .then(|| {
                            CsoportTartomany::uj(
                                adat.tartomany.elso,
                                adat.tartomany.elso + adat.tartomany.db - 1,
                            )
                        })
                        .flatten()
                })
            };
            (
                mappa,
                csoport(id),
                horgony.and_then(csoport),
                horgony.and_then(|index| mappa_a_kepnel(&allapot, index)),
                allapot.fotok.len(),
            )
        };
        if id >= foto_db {
            return;
        }
        // induláskor a képkattintás után a hátralévő tartalom már nem ugorhat a fejlécre (#735)
        app.set_racs_felhasznalo_gorgetett(true);
        if !self.kijeloles.kijelolt().is_empty()
            && self.kijeloles.mappa_valtas_szukseges(kattintott_csoport)
        {
            self.kijeloles.mappa_valtas();
        }
        // A PicasaPy LightboxFeedSelection.qml applyThumbClick (164-173) a levágott végpontra
        // állítja a kurzort, ezért mappahatáron a horgonymappa marad aktív.
        self.kattintast_alkalmaz(
            id,
            ctrl,
            shift,
            if shift {
                horgony_csoport.or(kattintott_csoport)
            } else {
                kattintott_csoport
            },
        );
        let aktiv_mappa = shift.then_some(horgony_mappa).flatten().or(mappa);
        if let Some(mappa) = aktiv_mappa {
            self.valassz_mappat_gorgetes_nelkul(app, mappa);
        }
        self.kijeloles_frissites(app);
    }

    fn aktiv_mappa_index(&self, app: &AppWindow) -> Option<usize> {
        let sor = usize::try_from(app.get_aktiv_mappa()).ok()?;
        let ut = self
            .oldalsav_kezelo
            .borrow()
            .lista
            .row_data(sor)?
            .ut
            .to_string();
        let allapot = self.allapot.borrow();
        // album-nézetben egy mappa több szakaszban is állhat: a kurzoré az elsőbbség
        self.kijeloles
            .kurzor()
            .and_then(|id| mappa_a_kepnel(&allapot, id))
            .filter(|&mappa| allapot.mappa_utja(mappa).as_ref() == Some(&ut))
            .or_else(|| allapot.mappa_index_ut(&ut))
    }

    /// Mappaváltáskor a kijelölés megszűnik (PicasaPy `MainLibrarySelectionState.qml`).
    pub(super) fn regi_kijeloles_elengedese(&mut self, app: &AppWindow, mappa: usize) {
        let uj = self.mappa_csoport(mappa);
        if !self.kijeloles.kijelolt().is_empty() && self.kijeloles.mappa_valtas_szukseges(uj) {
            self.kijeloles.mappa_valtas();
            self.kijeloles_frissites(app);
        }
    }

    fn mappa_csoport(&self, mappa: usize) -> Option<CsoportTartomany> {
        self.allapot
            .borrow()
            .mappak
            .get(mappa)
            .map(|adat| csoport_tartomany(adat.tartomany.elso, adat.tartomany.db))
    }

    pub(super) fn kijeloles_frissites(&mut self, app: &AppWindow) {
        // a szűrés által elrejtett kép nem maradhat kijelölve
        let allapot = self.allapot.borrow();
        if allapot.racs_szurt() {
            self.kijeloles.szukit(|id| allapot.foto_helye(id).is_some());
        }
        drop(allapot);
        let erintett = self
            .allapot
            .borrow_mut()
            .kijeloles_frissit(self.kijeloles.kijelolt());
        for sor in erintett {
            self.modell.sor_valtozott(sor);
        }
        self.kijeloles_kozzetetele(app);
    }

    pub(super) fn atmeretezes(&mut self, app: &AppWindow) {
        let szelesseg = app.get_racs_szelesseg();
        let meret =
            app.get_cella_meret()
                .round()
                .clamp(f32::from(MIN_BELYEGMERET), f32::from(MAX_BELYEGMERET)) as u16;
        let meret_f32 = f32::from(meret);
        if app.get_cella_meret() != meret_f32 {
            app.set_cella_meret(meret_f32);
        }
        let sor_magassag = self.allapot.borrow().sor_magassag_merettel(meret_f32);
        app.set_racs_sor_magassag(sor_magassag);
        let oszlop = elrendezes::oszlopok_merettel(szelesseg, meret_f32);
        let (eddigi_oszlop, eddigi_meret) = {
            let a = self.allapot.borrow();
            (a.oszlop, a.cella_meret())
        };
        if szelesseg <= 0.0 || (oszlop == eddigi_oszlop && meret == eddigi_meret) {
            return;
        }
        let gorgetes = self.allapot.borrow_mut().atmeretez_gorgetes(
            meret,
            oszlop,
            app.get_gorgetes(),
            app.get_racs_magassag(),
            sor_magassag,
        );
        self.modell.ujraepit();
        app.set_gorgetes(gorgetes);
    }
}
