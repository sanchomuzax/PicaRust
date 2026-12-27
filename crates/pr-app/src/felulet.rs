//! A Slint-ablak összekötése a könyvtárral és a háttérszálakkal.

use slint::{ComponentHandle, VecModel};
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{
    mpsc::{self, Receiver, Sender},
    Arc,
};
use std::time::{Duration, Instant};
use std::{cell::RefCell, rc::Rc};

use crate::elso_inditas::Kornyezet;
use crate::feladat::Sorban;
use crate::kijeloles::Kijeloles;
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::munkasok::{self, ArcSzamlalo, Eredmeny, Foto, Mappa, Munka};
use crate::racsmodell::{Allapot, RacsModell};
use crate::{beallitas::Beallitas, beallitas_tar::BeallitasIro};
use crate::{naplo, AppWindow, HibasavAllapot, MappaElem};

#[path = "racs_felulet.rs"]
pub(crate) mod racs_felulet;
use racs_felulet::FeluletiEsemeny;
#[path = "oldalsav_felulet.rs"]
pub(crate) mod oldalsav_felulet;
use oldalsav_felulet::OldalsavKezelo;

#[path = "elso_inditas_felulet.rs"]
pub(crate) mod elso_inditas_felulet;
#[path = "kereses_felulet.rs"]
pub(crate) mod kereses_felulet;
use kereses_felulet::KeresesKezelo;
#[path = "felulet_diavetites_varas.rs"]
mod diavetites_varas;
#[path = "konyvtar_valtozas.rs"]
pub(crate) mod konyvtar_valtozas;
#[path = "mappa_rendezes_felulet.rs"]
pub(crate) mod mappa_rendezes_felulet;
#[path = "rejtett_kepek_felulet.rs"]
pub(crate) mod rejtett_kepek_felulet;

#[path = "allapotsor.rs"]
mod allapotsor;
#[path = "athelyezes_felulet.rs"]
pub(crate) mod athelyezes_felulet;
#[path = "felulet_indulo.rs"]
pub(crate) mod felulet_indulo;
#[path = "importalas_felulet.rs"]
pub(crate) mod importalas_felulet;
use felulet_indulo::{kovetkezo_mappa_utem, InduloAllapot, UtemezettMappa};
#[path = "belyegkep_felulet.rs"]
mod belyegkep_felulet;
#[path = "effektus_vagolap_felulet.rs"]
pub(crate) mod effektus_vagolap_felulet;
#[path = "felulet_ertesito.rs"]
mod felulet_ertesito;
#[path = "idobelyeg_felulet.rs"]
pub(crate) mod idobelyeg_felulet;
#[path = "nezo_felulet.rs"]
mod nezo_felulet;
/// Az indításkori 1000-230 képpontos rácshoz; az első ütem a valódi szélességre igazít.
const KEZDO_OSZLOP: usize = 4;
const MAX_MAPPANKENTI_UTEM: usize = 32;
const MAX_KEPENKENTI_UTEM: usize = 256;

/// Amit az ablak időzítője tart a kezében.
pub(crate) struct Kezelo {
    pub(crate) allapot: Rc<RefCell<Allapot>>,
    pub(crate) rejtett_jelszo: Rc<RefCell<crate::gyujtemeny_jelszo::GyujtemenyAllapot>>,
    pub(crate) rejtett_parbeszed: Option<crate::gyujtemeny_jelszo::JelszoParbeszed>,
    pub(crate) rejtett_beallitas_betoltve: bool,
    pub(crate) modell: Rc<RacsModell>,
    pub(crate) oldalsav_kezelo: Rc<RefCell<OldalsavKezelo>>,
    be: Receiver<Eredmeny>,
    pub(crate) eredmeny_ki: Sender<Eredmeny>,
    pub(crate) munkak: Arc<Sorban<Munka>>,
    pub(crate) gyoker: PathBuf,
    pub(crate) gyorstar: Option<PathBuf>,
    /// Az induló kérdés, amíg a beolvasás el nem indult.
    elso_inditas: Option<elso_inditas_felulet::ElsoInditas>,
    /// Parancssori gyökérnél csak az olvasódik, a mentett figyelt mappák nem (PicasaPy).
    csak_gyoker: bool,
    pub(crate) indulo: InduloAllapot,
    mappa_sor: VecDeque<UtemezettMappa>,
    arc_ki: Sender<Foto>,
    arc_szamlalo: Arc<ArcSzamlalo>,
    sav: allapotsor::Sav,
    kijeloles: Kijeloles,
    pub(crate) szerkeszto: Rc<RefCell<crate::szerkeszto::Szerkeszto>>,
    pub(crate) szerkeszto_munkas: Option<crate::szerkeszto_munkas::SzerkesztoMunkas>,
    meretfigyelo: nezo_felulet::NezoMeretFigyelo,
    pub(crate) felulet_ki: Sender<FeluletiEsemeny>,
    felulet_be: Receiver<FeluletiEsemeny>,
    figyelot_indito_mappak: Option<Vec<Mappa>>,
    figyelo_ismert_almappak: HashSet<PathBuf>,
    figyelo_olvasas: Arc<crate::ures_allapot::OlvasasJelzo>,
    /// A legutóbbi kizárás feloldott mappái (#535).
    kizaras: Option<munkasok::picasa::KizartMappak>,
    kereses: Rc<RefCell<KeresesKezelo>>,
    diavetites: Rc<RefCell<crate::diavetites_felulet::DiavetitesKezelo>>,
    leiras_iro: munkasok::LeirasIro,
    athelyezes: athelyezes_felulet::AthelyezesKezelo,
    pub(crate) importalas: importalas_felulet::ImportalasKezelo,
    pub(crate) duplikatum: crate::duplikatum_felulet::DuplikatumKezelo,
    tulajdonsag: crate::tulajdonsag_felulet::TulajdonsagFelulet,
    pub(crate) idobelyeg: idobelyeg_felulet::IdobelyegKezelo,
}

impl Kezelo {
    pub(crate) fn uj_kepernyokephez(
        app: &AppWindow,
        gyoker: PathBuf,
        munkak: Arc<Sorban<Munka>>,
        eredmeny_ki: Sender<Eredmeny>,
        be: Receiver<Eredmeny>,
        arc_ki: Sender<Foto>,
        felirat_mod: &str,
    ) -> Self {
        // a képernyőkép-mód nem ment beállítást, ezért nincs írója
        Self::uj(
            app,
            gyoker,
            munkak,
            (eredmeny_ki, be),
            arc_ki,
            (None, None),
            felirat_mod,
        )
    }

    /// A képernyőkép explicit kapcsolója megelőzi az elmentett feliratmódot.
    pub(crate) fn felirat_mod_kapcsolo_megadva(&mut self) {
        self.oldalsav_kezelo
            .borrow_mut()
            .felirat_mod_felhasznaloi_valtas = true;
    }

    /// Az üres modelleket az ablakhoz köti; a tartalom a háttérszálak eredményeivel érkezik.
    fn uj(
        app: &AppWindow,
        gyoker: PathBuf,
        munkak: Arc<Sorban<Munka>>,
        (eredmeny_ki, be): (Sender<Eredmeny>, Receiver<Eredmeny>),
        arc_ki: Sender<Foto>,
        (gyorstar, iro): (Option<PathBuf>, Option<BeallitasIro>),
        felirat_mod: &str,
    ) -> Self {
        let allapot = Rc::new(RefCell::new(Allapot::uj(KEZDO_OSZLOP, Arc::clone(&munkak))));
        allapot.borrow_mut().felirat_mod_beallit(felirat_mod);
        app.set_belyegfelirat_mod(felirat_mod.into());
        let modell = Rc::new(RacsModell::uj(Rc::clone(&allapot)));
        let lista = Rc::new(VecModel::<MappaElem>::default());
        racs_felulet::modellt_beallit(app, &allapot, &modell);
        app.set_min_belyegmeret(f32::from(crate::beallitas::MIN_BELYEGMERET));
        app.set_max_belyegmeret(f32::from(crate::beallitas::MAX_BELYEGMERET));
        app.set_ures_racs_felirat(crate::ures_allapot::URES_RACS_FELIRAT.into());
        app.set_racs_sor_magassag(allapot.borrow().sor_magassag());
        app.set_cella_meret(f32::from(allapot.borrow().cella_meret()));
        let (szerkeszto, szerkeszto_munkas) = nezo_felulet::indit_szerkesztot(app, &eredmeny_ki);
        let (felulet_ki, felulet_be) = mpsc::channel();
        let oldalsav_kezelo = Rc::new(RefCell::new(OldalsavKezelo::uj(
            &TaroltBeallitas::default(),
            lista,
            RendszerMappak::default(),
            Vec::new(),
            iro,
        )));
        oldalsav_kezelo.borrow().kot_app(app);
        oldalsav_kezelo
            .borrow_mut()
            .olvasatlan_torlot_kot(gyorstar.as_deref(), &eredmeny_ki);
        crate::idorend_felulet::bekot(app, &allapot, &oldalsav_kezelo);
        let diavetites =
            crate::diavetites_felulet::bekot(app, &allapot, Some(&oldalsav_kezelo), &eredmeny_ki);
        let kereses = KeresesKezelo::uj(app, Rc::clone(&allapot), Rc::clone(&modell));
        let leiras_iro = munkasok::LeirasIro::indit(eredmeny_ki.clone());
        let importalas = importalas_felulet::ImportalasKezelo::uj(
            app,
            gyoker.clone(),
            gyorstar.clone(),
            oldalsav_kezelo.borrow().iro.clone(),
            Rc::clone(&allapot),
            Rc::clone(&oldalsav_kezelo),
            felulet_ki.clone(),
        );
        oldalsav_kezelo.borrow_mut().import_varakozas = Some(importalas.kilepo_varakozas());
        Self {
            allapot,
            rejtett_jelszo: Rc::default(),
            rejtett_parbeszed: None,
            rejtett_beallitas_betoltve: false,
            modell,
            oldalsav_kezelo,
            be,
            tulajdonsag: crate::tulajdonsag_felulet::TulajdonsagFelulet::indit(eredmeny_ki.clone()),
            eredmeny_ki,
            munkak,
            gyoker,
            gyorstar: gyorstar.clone(),
            elso_inditas: None,
            csak_gyoker: false,
            indulo: InduloAllapot::default(),
            mappa_sor: VecDeque::new(),
            arc_ki,
            arc_szamlalo: Arc::default(),
            sav: Default::default(),
            kijeloles: Kijeloles::uj(),
            szerkeszto,
            szerkeszto_munkas,
            meretfigyelo: Default::default(),
            felulet_ki,
            felulet_be,
            figyelot_indito_mappak: None,
            figyelo_ismert_almappak: HashSet::new(),
            figyelo_olvasas: Arc::default(),
            kizaras: None,
            kereses: Rc::new(RefCell::new(kereses)),
            diavetites,
            leiras_iro,
            athelyezes: athelyezes_felulet::AthelyezesKezelo::valodi(),
            importalas,
            duplikatum: crate::duplikatum_felulet::DuplikatumKezelo::uj(app),
            idobelyeg: idobelyeg_felulet::IdobelyegKezelo::uj(app, gyorstar),
        }
    }
    pub(crate) fn eredmeny_kuldo(&self) -> &Sender<Eredmeny> {
        &self.eredmeny_ki
    }
    pub(crate) fn kesz_az_indulas(&self) -> bool {
        self.indulo.kesz && self.mappa_sor.is_empty()
    }
    pub(crate) fn mappak_szama(&self) -> usize {
        self.allapot.borrow().mappak.len()
    }
    pub(crate) fn fotok_szama(&self) -> usize {
        self.allapot.borrow().fotok.len()
    }
    pub(crate) fn kepernyokep_utem(&mut self, app: &AppWindow) {
        self.eredmenyek(app);
        let ut_mappak = kovetkezo_mappa_utem(&mut self.mappa_sor);
        if !ut_mappak.is_empty() {
            self.felvesz(app, ut_mappak);
        }
        self.racs_utem(app);
    }

    pub(crate) fn frissit_allapotsort(&self, app: &AppWindow) {
        self.allapotsor(app);
    }

    pub(crate) fn valassz_mappat(&self, app: &AppWindow, mappa: usize) {
        let Some(ut) = self.allapot.borrow().mappa_utja(mappa) else {
            return;
        };
        self.oldalsav_kezelo.borrow_mut().mappat_nyit(app, &ut);
        racs_felulet::mappa_valasztasa(app, &self.allapot, mappa);
    }

    /// Az oldalsáv borítóit a háttérsor tölti be; képernyőkép-módban nincs bélyegkép-szál.
    pub(crate) fn borito_munkak(&self) -> Vec<Munka> {
        oldalsav_felulet::borito_munkak_allapotbol(&self.allapot, &self.oldalsav_kezelo)
    }

    fn kuldd_borito_munkakat(&self) {
        oldalsav_felulet::kuldd_borito_munkakat(&self.allapot, &self.oldalsav_kezelo);
    }

    pub(crate) fn varj_indulora(
        &mut self,
        app: &AppWindow,
        hatarido: Duration,
    ) -> Result<(), String> {
        let veg = Instant::now() + hatarido;
        while !self.kesz_az_indulas() {
            if !self.indulo.kesz {
                let maradek = veg.saturating_duration_since(Instant::now());
                if maradek.is_zero() {
                    return Err("az induló képtár beolvasása időtúllépéssel leállt".to_string());
                }
                let elso = self
                    .be
                    .recv_timeout(maradek)
                    .map_err(|h| format!("nem érkezett meg az induló képtár: {h}"))?;
                self.egy_eredmeny(app, elso);
            }
            self.kepernyokep_utem(app);
        }
        Ok(())
    }

    /// Felveszi a mappákat, és sorba teszi a bélyegkép- és arckereső munkát.
    fn felvesz(&mut self, app: &AppWindow, mappak: Vec<UtemezettMappa>) {
        let mappak = self.kizartak_nelkul(mappak);
        if self.oldalsav_kezelo.borrow().albumok.aktiv_e() {
            self.felvesz_album_mellett(app, mappak);
            return;
        }
        let felvetel = self
            .indulo
            .regisztral_mappakat(&mut self.allapot.borrow_mut(), mappak);
        nezo_felulet::filmszalag_frissites(app, &self.allapot);
        let _ = &felvetel.uj_fejlecek;
        for foto in felvetel.arcra_kuldo {
            self.arc_szamlalo.osszes.fetch_add(1, Ordering::SeqCst);
            // az arckereső szál a program végéig él
            if self.arc_ki.send(foto).is_err() {
                naplo("az arckereso szal leallt");
            }
        }
        self.munkak
            .hatter(felvetel.uj_munkak.into_iter().map(|(id, foto)| Munka {
                id,
                foto,
                mutat: false,
            }));
        self.kuldd_borito_munkakat();
        if let Some((elso_erintett_sor, erintett_sor_db)) = felvetel.uj_sorok {
            let vegso_erintett_sor = elso_erintett_sor + erintett_sor_db;
            let regi_sor_vege = vegso_erintett_sor.min(felvetel.regi_sor_db);
            for sor in elso_erintett_sor..regi_sor_vege {
                self.modell.sor_valtozott(sor);
            }
            if vegso_erintett_sor > felvetel.regi_sor_db {
                self.modell.sorok_hozzaadva(
                    felvetel.regi_sor_db,
                    vegso_erintett_sor - felvetel.regi_sor_db,
                );
            }
        }
    }

    pub(crate) fn utem(&mut self, app: &AppWindow) {
        self.elso_inditas_utem(app);
        self.eredmenyek(app);
        self.importalas.utem(app);
        self.feluleti_esemenyek(app);
        if let Some(munkas) = &self.szerkeszto_munkas {
            crate::effekt_csempek::utem(app, &self.szerkeszto, &self.allapot, &munkas.csempek);
        }
        let ut_mappak = kovetkezo_mappa_utem(&mut self.mappa_sor);
        if !ut_mappak.is_empty() {
            self.felvesz(app, ut_mappak);
        }
        self.figyelot_indit();
        self.duplikatum_utem(app);
        self.idobelyeg_utem(app);
        self.ertesito_utem(app);
        // Az új üres album sora a bal oldalra kerül, és megnyílik (#602).
        if let Some((az, nev)) = self.athelyezes_utem(app) {
            self.kereses_torlese(app);
            let (mut ok, mut a) = (self.oldalsav_kezelo.borrow_mut(), self.allapot.borrow_mut());
            ok.albumok.albumlista.uj_ures_album(az.clone(), nev);
            ok.albumok
                .album_valasztas(app, &mut a, &mut self.kijeloles, &self.modell, &az);
            drop((a, ok));
            self.kijeloles_kozzetetele(app);
        }
        self.racs_utem(app);
        // a rácsütem után: az átméretezés igazítása ne írja felül a fejléchez görgetést (#735)
        let (allapot, betoltes_kesz) = (Rc::clone(&self.allapot), self.kesz_az_indulas());
        self.oldalsav_kezelo
            .borrow_mut()
            .visszaallitas(app, &allapot, betoltes_kesz);
        let aktiv = self
            .oldalsav_kezelo
            .borrow()
            .modell
            .aktiv_ut()
            .map(PathBuf::from);
        self.figyelo_olvasas.aktiv_mappa_beallit(aktiv);
        self.allapotsor_utem(app, Instant::now());
        nezo_felulet::meretfigyelo_utem(self, app);
        crate::szoveg_betuk::utem(app);
    }

    fn eredmenyek(&mut self, app: &AppWindow) {
        let mut erintett = BTreeSet::new();
        let mut uj_mappak = Vec::new();
        let mut borito_valtozott = false;
        while let Ok(eredmeny) = self.be.try_recv() {
            borito_valtozott |=
                self.feldolgoz_eredmenyt(app, eredmeny, &mut erintett, &mut uj_mappak);
        }
        self.lezar_eredmenyeket(app, borito_valtozott, erintett, uj_mappak);
    }

    fn egy_eredmeny(&mut self, app: &AppWindow, eredmeny: Eredmeny) {
        let mut erintett = BTreeSet::new();
        let mut uj_mappak = Vec::new();
        let borito = self.feldolgoz_eredmenyt(app, eredmeny, &mut erintett, &mut uj_mappak);
        self.lezar_eredmenyeket(app, borito, erintett, uj_mappak);
    }

    fn lezar_eredmenyeket(
        &mut self,
        app: &AppWindow,
        borito_valtozott: bool,
        erintett: BTreeSet<usize>,
        uj_mappak: Vec<Mappa>,
    ) {
        if borito_valtozott {
            self.oldalsav_kezelo.borrow().szinkronizal(app);
        }
        for sor in erintett {
            self.modell.sor_valtozott(sor);
        }
        self.mappa_sor
            .extend(uj_mappak.into_iter().map(UtemezettMappa::uj));
    }

    /// Egy háttéreredmény feldolgozása; igaz, ha az oldalsávban látszó borító változott.
    fn feldolgoz_eredmenyt(
        &mut self,
        app: &AppWindow,
        eredmeny: Eredmeny,
        erintett: &mut BTreeSet<usize>,
        uj_mappak: &mut Vec<Mappa>,
    ) -> bool {
        let Some(eredmeny) = nezo_felulet::feldolgoz_eredmenyt(
            app,
            &self.allapot,
            &self.szerkeszto,
            self.szerkeszto_munkas.as_ref(),
            eredmeny,
        ) else {
            return false;
        };
        match eredmeny {
            Eredmeny::Belyegkep {
                id,
                foto,
                kep,
                szerkesztett,
            } => {
                return belyegkep_felulet::feldolgoz(
                    self,
                    app,
                    id,
                    foto,
                    kep,
                    szerkesztett,
                    erintett,
                );
            }
            Eredmeny::InduloBeallitas(indulo) => {
                racs_felulet::alkalmaz_indulo_beallitas(self, app, indulo);
                self.kuldd_borito_munkakat();
            }
            Eredmeny::NezetAdat { rendezesi_sorok } => {
                self.oldalsav_kezelo
                    .borrow_mut()
                    .alkalmaz_nezet_adat(app, rendezesi_sorok);
            }
            Eredmeny::AllapotAdatok { adatok, kerelmek } => {
                self.allapot_adatok_erkeztek(app, adatok, kerelmek);
            }
            eredmeny @ Eredmeny::Tulajdonsagok { .. } => self.tulajdonsag.eredmeny(app, eredmeny),
            Eredmeny::Csillagok { kepek } => self.csillagok_beallit(kepek),
            Eredmeny::MappaLeirasok {
                leirasok,
                kategoriak,
            } => erintett.extend(self.mappa_inik_erkeztek(app, leirasok, kategoriak)),
            Eredmeny::MappaLeirasMentve { mappa, eredmeny } => {
                self.leiras_iro.befejezve();
                let szoveg = match eredmeny {
                    Ok(szoveg) => Some(szoveg),
                    Err(hiba) => {
                        naplo(&format!("mappaleiras-mentesi hiba: {hiba}"));
                        // a PicasaPy `jelentsdAzIrasiHibat` szerint a felületen is látszik
                        let ini = mappa.join(".picasa.ini");
                        app.global::<HibasavAllapot>()
                            .set_szoveg(format!("{}: {hiba}", ini.display()).into());
                        None
                    }
                };
                let sorok = self
                    .allapot
                    .borrow_mut()
                    .mappa_leiras_frissit(&mappa, szoveg);
                erintett.extend(sorok);
            }
            Eredmeny::AlbumAdat(lista, forras) => {
                self.album_adat_erkezett(app, lista, forras, true)
            }
            Eredmeny::AlbumAdatIndexNelkul(lista) => {
                self.album_adat_erkezett(app, lista, None, false)
            }
            Eredmeny::OlvasatlanMappak(mappak) => self.olvasatlan_mappak_erkeztek(app, mappak),
            Eredmeny::RejtettMappak(Ok(adatok)) => {
                rejtett_kepek_felulet::adatok_erkeztek(self, app, adatok);
            }
            Eredmeny::RejtettMappak(Err(hiba)) => {
                naplo(&format!("rejtett mappák újraolvasási hiba: {hiba}"));
            }
            Eredmeny::RejtettJelszo(valasz) => {
                rejtett_kepek_felulet::jelszo_valasz(self, app, valasz);
            }
            Eredmeny::RejtettJelszoCsere(parbeszed) => {
                rejtett_kepek_felulet::csere_valasz(self, app, parbeszed);
            }
            Eredmeny::FeliratMentes(mentes) => erintett.extend(
                nezo_felulet::kepalairas::mentes_kesz(app, &self.allapot, mentes),
            ),
            Eredmeny::Nagy { .. }
            | Eredmeny::NagyHisztogram { .. }
            | Eredmeny::SzerkesztoKep { .. }
            | Eredmeny::SzerkesztettGorbe { .. }
            | Eredmeny::KameraAdat { .. }
            | Eredmeny::SzerkesztoMentes { .. }
            | Eredmeny::VagasJavaslatok { .. }
            | Eredmeny::VorosszemAuto { .. }
            | Eredmeny::VagasEgyeniAranyok { .. }
            | Eredmeny::SzovegBetoltes { .. }
            | Eredmeny::EffektCsempe(_) => {}
            Eredmeny::SzerkesztoMinta {
                id,
                foto,
                alap,
                generacio,
                minta,
                param_index,
            } => {
                let valasz = nezo_felulet::MintaValasz {
                    id,
                    foto,
                    alap,
                    generacio,
                    minta,
                };
                if let Some(index) = param_index {
                    nezo_felulet::param_minta_erkezett(
                        app,
                        &self.allapot,
                        &self.szerkeszto,
                        self.szerkeszto_munkas.as_ref(),
                        valasz,
                        index,
                        self.oldalsav_kezelo.borrow().iro.as_deref(),
                    );
                } else {
                    nezo_felulet::minta_erkezett(
                        app,
                        &self.allapot,
                        &self.szerkeszto,
                        self.szerkeszto_munkas.as_ref(),
                        valasz,
                    );
                }
            }
            Eredmeny::DiavetitesKep { ut, generacio, kep } => {
                self.diavetites
                    .borrow_mut()
                    .kep_erkezett(app, &ut, generacio, kep);
            }
            Eredmeny::Indulo(eredmeny) => {
                let teendok = self.indulo.kezeld(&self.gyoker, eredmeny);
                if teendok.figyelot_indit {
                    self.figyelot_indito_mappak = Some(teendok.mappak.clone());
                    self.figyelo_ismert_almappak = teendok.ismert_almappak;
                }
                self.oldalsav_kezelo
                    .borrow_mut()
                    .indulo_mappak_ha_nincs_adat(app, &teendok.mappak);
                uj_mappak.extend(teendok.mappak);
            }
            Eredmeny::Valtozasok { valtozasok, mappak } => {
                self.valtozasok_erkeztek(app, valtozasok, mappak);
            }
            Eredmeny::AktivMappaEltunt(ut) => {
                self.oldalsav_kezelo
                    .borrow_mut()
                    .aktiv_ha_meg_az_elenged(app, &ut);
            }
            Eredmeny::MappakUjratoltes(mappak) => self.mappak_ujratoltese(mappak),
            Eredmeny::Kizaras(kizaras) => self.kizaras_erkezett(app, kizaras),
            Eredmeny::OlvasottraAllitva(eredmeny) => {
                self.oldalsav_kezelo
                    .borrow_mut()
                    .olvasottra_allitva(&eredmeny);
            }
            Eredmeny::Kereses { sorszam, talalat } => self.keresesi_valasz(app, sorszam, talalat),
            Eredmeny::Szinindex(jel) => self.szinindex_jel(app, jel),
        }
        false
    }

    fn figyelot_indit(&mut self) {
        if !self.mappa_sor.is_empty() {
            return;
        }
        let Some(mappak) = self.figyelot_indito_mappak.take() else {
            return;
        };
        let albumok = self.oldalsav_kezelo.borrow_mut().albumok.forras_atadasa();
        let ismert = std::mem::take(&mut self.figyelo_ismert_almappak);
        let figyelt_gyorstar = self.gyorstar.clone().filter(|_| !self.csak_gyoker);
        self.figyelo_olvasas = oldalsav_felulet::indit_mappafigyelot(
            self.gyoker.clone(),
            figyelt_gyorstar,
            self.gyorstar.clone(),
            ismert,
            mappak,
            self.eredmeny_ki.clone(),
            albumok,
        );
    }

    /// Az induló beolvasás a választott gyökereket használja; a lemezt háttérszál olvassa. A
    /// figyeltek forrása a `watchedfolders.txt` (#360), gyökér nélkül (Esc) üres a képtár.
    pub(crate) fn olvasd_be(&mut self, gyorstar: &Path, gyokerek: &[PathBuf], csak_gyoker: bool) {
        self.gyoker = gyokerek.first().cloned().unwrap_or_default();
        self.gyorstar = Some(gyorstar.to_path_buf());
        self.idobelyeg.gyorstar_beallit(self.gyorstar.clone());
        self.importalas.gyokeret_beallit(&self.gyoker);
        self.csak_gyoker = csak_gyoker;
        munkasok::indit_indulo_beolvasas_csak_gyokerrel(
            self.gyoker.clone(),
            gyorstar.to_path_buf(),
            gyorstar.join("arcok.tsv"),
            self.eredmeny_ki.clone(),
            csak_gyoker,
        );
    }
}

pub fn futtat(beallitas: &Beallitas) -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;

    let munkak = Arc::new(Sorban::uj());
    let (eredmeny_ki, eredmeny_be) = mpsc::channel();
    let magok = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2);
    naplo(&format!("belyegkep-szalak: {magok}"));
    munkasok::indit_belyegkep_szalak(magok, &munkak, &eredmeny_ki, &beallitas.gyorstar);

    let arc_szamlalo = Arc::new(ArcSzamlalo::default());
    let arc_ki = munkasok::indit_arckereso(
        beallitas.modell.clone(),
        beallitas.gyorstar.join("arcok.tsv"),
        Arc::clone(&arc_szamlalo),
    );

    let mut kezelo = Kezelo::uj(
        &app,
        beallitas.gyoker.clone(),
        munkak,
        (eredmeny_ki.clone(), eredmeny_be),
        arc_ki,
        (
            Some(beallitas.gyorstar.clone()),
            Some(BeallitasIro::indit(beallitas.gyorstar.clone())),
        ),
        &beallitas.felirat_mod,
    );
    kezelo.arc_szamlalo = arc_szamlalo;
    if let Some(munkas) = &kezelo.szerkeszto_munkas {
        munkas.program_beallitasa(beallitas.modell.clone(), &beallitas.gyorstar);
    }
    kezelo.allapotsor(&app);
    // azonnali beolvasás csak létező parancssori gyökérrel, különben az első indítás kérdése után
    kezelo.indulj(
        &app,
        &beallitas.gyorstar,
        beallitas.gyoker_megadva.then(|| beallitas.gyoker.clone()),
        Kornyezet::rendszer,
    );

    let _mentes = visszahivasok(
        &app,
        &kezelo.allapot,
        &kezelo.oldalsav_kezelo,
        &eredmeny_ki,
        &kezelo.felulet_ki,
        kezelo.sav.prioritas(),
        (&kezelo.szerkeszto, kezelo.szerkeszto_munkas.clone()),
    );
    nezo_felulet::egyeni_aranyok_betoltese(beallitas.gyorstar.clone(), eredmeny_ki.clone());
    kezelo.inditsd_a_keresot(&app, &beallitas.gyorstar);
    crate::menusor_felulet::bekot(&app);
    let _effektus = effektus_vagolap_felulet::bekot(&app, &kezelo);
    crate::figyelmezteto_felulet::bekot(&app, &kezelo.allapot, &beallitas.gyorstar);
    let _beallitasok = crate::beallitasok_felulet::bekot_kezelo(&app, &kezelo);
    let _poszter = crate::poszter_felulet::bekot_kezelo(&app, &kezelo);
    let _picasa_atvetel = crate::picasa_atvetel_felulet::bekot(
        &app,
        beallitas.gyoker.clone(),
        beallitas.gyorstar.clone(),
        kezelo.oldalsav_kezelo.borrow().iro.clone(),
        Rc::clone(&kezelo.rejtett_jelszo),
        {
            let ki = kezelo.felulet_ki.clone();
            move || drop(ki.send(FeluletiEsemeny::RejtettJelszoImport))
        },
        picasa_ujratoltes_kerese(kezelo.felulet_ki.clone(), beallitas.gyorstar.clone()),
    );
    let (ki, tar) = (kezelo.felulet_ki.clone(), beallitas.gyorstar.clone());
    let oldalsav = Rc::clone(&kezelo.oldalsav_kezelo);
    let _mappa_rendezes = mappa_rendezes_felulet::bekot(ki.clone(), tar.clone(), Some(oldalsav));
    let iro = kezelo.oldalsav_kezelo.borrow().iro.clone();
    let _lemezen = crate::lemezen_megkeres_felulet::bekot(&app, &kezelo.allapot, ki, tar, iro);
    let _tarsitas =
        crate::megnyitas_ezzel_felulet::bekot(&app, &kezelo.allapot, &beallitas.gyorstar);
    let (kilepo_iro, kilepo_torles) = kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    let kilepo_szerkeszto_munkas = kezelo.szerkeszto_munkas.clone();
    let kilepo_import_varakozas = kezelo.importalas.kilepo_varakozas();
    let _datumiras = kezelo.idobelyeg.lezaro();
    let _idozito = crate::mappakezelo_felulet::Kezelo::idozito(&app, beallitas, kezelo);
    naplo("ablak indul");
    importalas_felulet::kezelok::esemenyhurokkal_kilepes_importtal(
        // a bezáráskor még a mezőben álló képaláírás is lemezre megy (#610)
        || {
            app.run()
                .inspect(|()| app.global::<crate::KepalairasAllapot>().invoke_lezaras())
        },
        kilepo_iro.as_deref(),
        kilepo_torles.as_ref(),
        kilepo_szerkeszto_munkas.as_ref(),
        Some(&kilepo_import_varakozas),
    )?;
    naplo("ablak bezarva");
    Ok(())
}

/// A Picasa-átvétel mentése után a képtár újraolvasását kéri a felület eseménysorától.
pub(crate) fn picasa_ujratoltes_kerese(
    felulet_ki: Sender<FeluletiEsemeny>,
    gyorstar: PathBuf,
) -> impl Fn() + 'static {
    move || drop(felulet_ki.send(FeluletiEsemeny::PicasaMappakUjratoltese(gyorstar.clone())))
}

fn visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    oldalsav_kezelo: &Rc<RefCell<OldalsavKezelo>>,
    ki: &Sender<Eredmeny>,
    felulet_ki: &Sender<FeluletiEsemeny>,
    prioritas: allapotsor::StatusPrioritas,
    szerkeszto: (
        &Rc<RefCell<crate::szerkeszto::Szerkeszto>>,
        Option<crate::szerkeszto_munkas::SzerkesztoMunkas>,
    ),
) -> crate::mentes_eredeti_felulet::Orzok {
    let (szerkeszto, szerkeszto_munkas) = szerkeszto;
    oldalsav_felulet::bekot_visszahivasok(
        app,
        allapot,
        oldalsav_kezelo,
        felulet_ki,
        szerkeszto_munkas.clone(),
    );
    racs_felulet::bekot_visszahivasok(app, allapot, felulet_ki);
    racs_felulet::bekot_nezet_menu(app, allapot, oldalsav_kezelo, felulet_ki);
    let iro = oldalsav_kezelo.borrow().iro.clone();
    nezo_felulet::bekot_visszahivasok(
        app,
        allapot,
        ki,
        felulet_ki,
        &prioritas,
        (szerkeszto, szerkeszto_munkas.clone(), iro.clone()),
    );
    crate::mentes_eredeti_felulet::bekot(app, allapot, (iro, szerkeszto_munkas, felulet_ki.clone()))
}

#[cfg(test)]
#[path = "felulet_feliratmod_tesztek.rs"]
mod feliratmod_tesztek;
#[cfg(test)]
#[path = "mappalista_felulet_tesztek.rs"]
pub(crate) mod mappalista_felulet_tesztek;
#[cfg(test)]
#[path = "oldalsav_olvasatlan_felulet_tesztek.rs"]
mod oldalsav_olvasatlan_felulet_tesztek;
#[cfg(test)]
#[path = "racs_fejlec_tesztek.rs"]
mod racs_fejlec_tesztek;
#[cfg(test)]
#[path = "felulet_racs_tesztek.rs"]
pub(crate) mod racs_tesztek;
#[cfg(test)]
#[path = "talca_csuszka_tesztek.rs"]
mod talca_csuszka_tesztek;
#[cfg(test)]
#[path = "felulet_ures_racs_tesztek.rs"]
mod ures_racs_tesztek;

#[cfg(test)]
#[path = "menusor_oldalsav_tesztek.rs"]
mod menusor_oldalsav_tesztek;
#[cfg(test)]
#[path = "nezetmenu_felulet_tesztek.rs"]
mod nezetmenu_felulet_tesztek;
#[cfg(test)]
#[path = "felulet_tesztek.rs"]
mod tesztek;
