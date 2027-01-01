//! A Slint-ablak összekötése a könyvtárral és a háttérszálakkal.
use crate::beallitas_tar::BeallitasIro;
use crate::feladat::Sorban;
use crate::kijeloles::Kijeloles;
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::munkasok::{self, ArcSzamlalo, Eredmeny, Foto, Mappa, Munka};
use crate::racsmodell::{Allapot, RacsModell};
use crate::{naplo, AppWindow, HibasavAllapot, MappaElem};
use slint::{ComponentHandle, VecModel};
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{
    mpsc::{self, Receiver, Sender},
    Arc,
};
use std::time::{Duration, Instant};
use std::{cell::RefCell, rc::Rc};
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
#[path = "albumtagsag_felulet.rs"]
pub(crate) mod albumtagsag_felulet;
#[path = "allapotsor.rs"]
mod allapotsor;
#[path = "eszkozok_felulet.rs"]
pub(crate) mod eszkozok_felulet;
pub(crate) use allapotsor::talca_info;
#[path = "athelyezes_felulet.rs"]
pub(crate) mod athelyezes_felulet;
#[path = "felulet_diavetites_varas.rs"]
mod diavetites_varas;
#[path = "felulet_indulo.rs"]
pub(crate) mod felulet_indulo;
#[path = "importalas_felulet.rs"]
pub(crate) mod importalas_felulet;
#[path = "konyvtar_valtozas.rs"]
pub(crate) mod konyvtar_valtozas;
#[path = "mappa_rendezes_felulet.rs"]
pub(crate) mod mappa_rendezes_felulet;
#[path = "felulet_mappasorrend.rs"]
mod mappasorrend;
use mappasorrend::RacsSorrend;
#[path = "rejtett_kepek_felulet.rs"]
pub(crate) mod rejtett_kepek_felulet;
use felulet_indulo::{kovetkezo_mappa_utem, InduloAllapot, UtemezettMappa};
#[path = "belyegkep_felulet.rs"]
mod belyegkep_felulet;
#[path = "csoportos_szerkesztes_felulet.rs"]
pub(crate) mod csoportos_szerkesztes_felulet;
#[path = "effektus_vagolap_felulet.rs"]
pub(crate) mod effektus_vagolap_felulet;
#[path = "felulet_ertesito.rs"]
mod felulet_ertesito;
#[path = "felulet_futtat.rs"]
mod futtatas;
#[path = "gyorsnezo_indulas.rs"]
mod gyorsnezo_indulas;
#[path = "idobelyeg_felulet.rs"]
pub(crate) mod idobelyeg_felulet;
#[path = "nezo_felulet.rs"]
mod nezo_felulet;
pub(crate) use futtatas::futtat;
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
    pub(crate) gyorsinditas: gyorsnezo_indulas::Gyorsinditas,
    pub(crate) gyorstar: Option<PathBuf>,
    /// Az induló kérdés, amíg a beolvasás el nem indult.
    elso_inditas: Option<elso_inditas_felulet::ElsoInditas>,
    /// Parancssori gyökérnél csak az olvasódik, a mentett figyelt mappák nem (PicasaPy).
    csak_gyoker: bool,
    pub(crate) indulo: InduloAllapot,
    mappa_sor: VecDeque<UtemezettMappa>,
    racs_sorrend: RacsSorrend,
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
    serult: belyegkep_felulet::SerultFigyelo,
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
        oldalsav_kezelo
            .borrow_mut()
            .gyujtemeny_gyorstar_beallit(gyorstar.clone());
        oldalsav_kezelo.borrow().kot_app(app);
        oldalsav_kezelo
            .borrow_mut()
            .olvasatlan_torlot_kot(gyorstar.as_deref(), &eredmeny_ki);
        crate::idorend_felulet::bekot(app, &allapot, &oldalsav_kezelo);
        let diavetites =
            crate::diavetites_felulet::bekot(app, &allapot, Some(&oldalsav_kezelo), &eredmeny_ki);
        let kereses = KeresesKezelo::uj_oldalsavval(app, &allapot, &modell, &oldalsav_kezelo);
        let leiras_iro = munkasok::LeirasIro::indit(eredmeny_ki.clone());
        let iro = oldalsav_kezelo.borrow().iro.clone();
        albumtagsag_felulet::bekot(app, Rc::clone(&allapot), felulet_ki.clone(), iro);
        let athelyezes = athelyezes_felulet::AthelyezesKezelo::valodi();
        eszkozok_felulet::bekot(app, Rc::clone(&allapot), athelyezes.irok.clone());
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
            gyorsinditas: Default::default(),
            gyorstar: gyorstar.clone(),
            elso_inditas: None,
            csak_gyoker: false,
            indulo: InduloAllapot::default(),
            mappa_sor: VecDeque::new(),
            racs_sorrend: RacsSorrend::default(),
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
            athelyezes,
            importalas,
            duplikatum: crate::duplikatum_felulet::DuplikatumKezelo::uj(app),
            idobelyeg: idobelyeg_felulet::IdobelyegKezelo::uj(app, gyorstar),
            serult: belyegkep_felulet::SerultFigyelo::default(),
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
        let legalabb = Duration::from_secs(if cfg!(test) { 90 } else { 0 }); // lassú CI-gépre
        let veg = Instant::now() + hatarido.max(legalabb);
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
            self.arc_szamlalo.hatterbe(foto, &self.arc_ki);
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
        crate::helyimenu_felulet::utem(app);
        self.elso_inditas_utem(app);
        // a kattintás a látott listára szól: a háttér átrendezése előtt hajtódik végre (#1105)
        self.feluleti_esemenyek(app);
        eszkozok_felulet::mentes_vege(self, app); // a mentés saját vége (#1002)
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
        self.vart_racs_rendezes(app);
        self.figyelot_indit();
        self.duplikatum_utem(app);
        self.idobelyeg_utem(app);
        self.ertesito_utem(app);
        // Az új üres album sora a bal oldalra kerül, és megnyílik (#602).
        if let Some((az, nev)) = self.athelyezes_utem(app) {
            self.kereses_torlese(app);
            let (mut ok, mut a) = (self.oldalsav_kezelo.borrow_mut(), self.allapot.borrow_mut());
            ok.albumok.albumlista.uj_ures_album(az.clone(), nev);
            // a tálcáról indított album a képeivel nyílik meg (#967)
            let tagok = self.athelyezes.uj_album_tagjai();
            ok.albumok.albumlista.tagokat_felvesz(&az, &tagok);
            ok.albumok
                .album_valasztas(app, &mut a, &mut self.kijeloles, &self.modell, &az);
            drop((a, ok));
            self.talca_mappak_ujraolvasasa(&tagok);
            self.kijeloles_kozzetetele(app);
        }
        // a kész felosztás új mappája megnyílik, ahogy a PicasaPy-ban (#1000)
        self.felosztas_cel_utem(app);
        if let Some((token, utak)) = self.athelyezes.album_beillesztes_kivesz() {
            let talalatok = self
                .oldalsav_kezelo
                .borrow()
                .albumok
                .felretett()
                .map(|konyvtar| konyvtar.konyvtari_kepek(&utak))
                .unwrap_or_default();
            if talalatok.is_empty() {
                app.global::<HibasavAllapot>()
                    .set_szoveg("Nincs beilleszthető fájl a vágólapon.".into());
            } else {
                self.talca_albumhoz_vagolapbol(token, talalatok);
            }
        }
        let felbemaradt = std::mem::take(&mut self.athelyezes.felbemaradt_album);
        self.talca_mappak_ujraolvasasa(&felbemaradt);
        self.racs_utem(app);
        self.gyorsnezo_utem(app);
        crate::keptalca::felulet::utem(app);
        self.serult.utem(app);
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
        if let Some(cimkek) = &mut self.tulajdonsag.cimkek {
            cimkek.frissit(app, &self.allapot.borrow(), self.kijeloles.kijelolt());
        }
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
            Eredmeny::CimkePanel(valasz) => {
                if let Some(cimkek) = &mut self.tulajdonsag.cimkek {
                    let (sorok, utak) = cimkek.eredmeny(
                        app,
                        &mut self.allapot.borrow_mut(),
                        valasz,
                    );
                    erintett.extend(sorok);
                    for ut in utak {
                        self.kereses.borrow_mut().kep_szovege_valtozott(ut);
                    }
                }
            }
            Eredmeny::Csillagok { kepek } => {
                self.csillagok_beallit(kepek);
                crate::keptalca::felulet::adatok_frissultek(app);
            }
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
                // a figyelő frissítése külső ini-módosítást is hozhat: a keresés fusson újra
                let frissites = forras.is_none();
                self.album_adat_erkezett(app, lista, forras, true);
                if frissites {
                    self.kereses.borrow_mut().ujrakeres();
                }
            }
            Eredmeny::AlbumAdatIndexNelkul(lista) => {
                self.album_adat_erkezett(app, lista, None, false)
            }
            Eredmeny::OlvasatlanMappak(mappak) => self.olvasatlan_mappak_erkeztek(app, mappak),
            Eredmeny::ElerhetetlenMappak(mappak) => self.elerhetetlen_mappak_erkeztek(app, &mappak),
            Eredmeny::EltuntFigyeltGyokerek(gyokerek) => {
                // piros hibasáv a gyökér nevével, csak változáskor (#1261)
                let sav = app.global::<HibasavAllapot>();
                sav.set_ertesites_szoveg(Default::default());
                sav.set_szoveg(munkasok::eltunt_gyokerek_szovege(&gyokerek).into());
            }
            Eredmeny::FigyeltRendezes(rendezes) => self.figyelt_rendezes(app, rendezes),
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
            Eredmeny::FeliratMentes(mentes) => {
                let mentett = mentes.eredmeny.is_ok().then(|| mentes.keres.ut.clone());
                erintett.extend(nezo_felulet::kepalairas::mentes_kesz(
                    app,
                    &self.allapot,
                    mentes,
                ));
                // a mentett felirat azonnal kereshető legyen, ini-ben és a kép fájljában is
                if let Some(foto) = mentett {
                    self.kereses.borrow_mut().kep_szovege_valtozott(foto);
                }
            }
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
            Eredmeny::DiavetitesIras(valasz) => {
                belyegkep_felulet::diavetites_modositva(self, app, &valasz, erintett);
                self.diavetites.borrow_mut().iras_megjott(app, &valasz);
            }
            Eredmeny::Serult(uzenet) => belyegkep_felulet::serult_uzenet(self, app, uzenet),
            Eredmeny::Indulo(eredmeny) => {
                let teendok = self.indulo.kezeld(&self.gyoker, eredmeny);
                if teendok.figyelot_indit {
                    self.figyelot_indito_mappak = Some(teendok.mappak.clone());
                    self.figyelo_ismert_almappak = teendok.ismert_almappak;
                }
                self.oldalsav_kezelo
                    .borrow_mut()
                    .indulo_mappak_ha_nincs_adat(app, &teendok.mappak);
                // a rács induláskor is a mappalista rendezését követi (#1112)
                let mut indulo_mappak = teendok.mappak;
                self.mappak_racsrendben(&mut indulo_mappak);
                uj_mappak.extend(indulo_mappak);
            }
            Eredmeny::Valtozasok { valtozasok, mappak } => {
                self.valtozasok_erkeztek(app, valtozasok, mappak);
            }
            Eredmeny::MappaDatumok(sorok) => self.mappadatumok_erkeztek(app, &sorok),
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
    crate::keptalca::felulet::bekot(app, allapot, oldalsav_kezelo, felulet_ki);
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
impl Kezelo {
    pub(crate) fn teszt_feluleti_esemeny(&self) -> Option<FeluletiEsemeny> {
        self.felulet_be.try_recv().ok()
    }
}
#[cfg(test)]
#[path = "felulet_feliratmod_tesztek.rs"]
mod feliratmod_tesztek;
#[cfg(test)]
#[path = "gyorsnezo_932_felulet_tesztek.rs"]
mod gyorsnezo_932_felulet_tesztek;
#[cfg(test)]
#[path = "gyorsnezo_932_leleti_tesztek.rs"]
mod gyorsnezo_932_leleti_tesztek;
#[cfg(test)]
#[path = "gyorsnezo_indulas_tesztek.rs"]
mod gyorsnezo_indulas_tesztek;
#[cfg(test)]
#[path = "keptalca_kep_tesztek.rs"]
mod keptalca_kep_tesztek;
#[cfg(test)]
#[path = "keptalca_felulet_tesztek.rs"]
mod keptalca_tesztek;
#[cfg(test)]
#[path = "mappalista_felulet_tesztek.rs"]
pub(crate) mod mappalista_felulet_tesztek;
#[cfg(test)]
#[path = "menusor_legutobbi_tesztek.rs"]
mod menusor_legutobbi_tesztek;
#[cfg(test)]
#[path = "menusor_oldalsav_tesztek.rs"]
mod menusor_oldalsav_tesztek;
#[cfg(test)]
#[path = "nezetmenu_felulet_tesztek.rs"]
mod nezetmenu_felulet_tesztek;
#[cfg(test)]
#[path = "oldalsav_olvasatlan_felulet_tesztek.rs"]
mod oldalsav_olvasatlan_felulet_tesztek;
#[cfg(test)]
#[path = "racs_fejlec_tesztek.rs"]
mod racs_fejlec_tesztek;
#[cfg(test)]
#[path = "racs_nagyito_kep_tesztek.rs"]
mod racs_nagyito_kep_tesztek;
#[cfg(test)]
#[path = "racs_nagyito_tesztek.rs"]
mod racs_nagyito_tesztek;
#[cfg(test)]
#[path = "felulet_racs_tesztek.rs"]
pub(crate) mod racs_tesztek;
#[cfg(test)]
#[path = "talca_csuszka_tesztek.rs"]
mod talca_csuszka_tesztek;
#[cfg(test)]
#[path = "felulet_tesztek.rs"]
mod tesztek;
#[cfg(test)]
#[path = "felulet_ures_racs_tesztek.rs"]
mod ures_racs_tesztek;
