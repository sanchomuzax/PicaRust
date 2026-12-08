//! A Slint-ablak összekötése a könyvtárral és a háttérszálakkal.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Image, ModelRc, VecModel};

use crate::beallitas::Beallitas;
use crate::beallitas_tar::BeallitasIro;
use crate::feladat::Sorban;
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::munkasok::{self, ArcSzamlalo, Eredmeny, Foto, InduloAdat, Mappa, Munka};
use crate::racsmodell::{kep_slintbe, Allapot, RacsModell};
use crate::valtozas_alkalmaz;
use crate::{kijeloles::Kijeloles, mappakezelo_felulet::Valtozas};
use crate::{naplo, AppWindow, MappaElem};

#[path = "racs_felulet.rs"]
mod racs_felulet;
use racs_felulet::FeluletiEsemeny;
#[path = "oldalsav_felulet.rs"]
mod oldalsav_felulet;
use oldalsav_felulet::OldalsavKezelo;

#[path = "kereses_felulet.rs"]
mod kereses_felulet;
use kereses_felulet::KeresesKezelo;

/// Az indításkori 1000-230 képpontos rácshoz; az első ütem a valódi szélességre igazít.
const KEZDO_OSZLOP: usize = 4;
const MAX_MAPPANKENTI_UTEM: usize = 32;
const MAX_KEPENKENTI_UTEM: usize = 256;

#[derive(Default)]
struct InduloAllapot {
    kesz: bool,
    hiba: Option<String>,
    arc_kesz_kulcsok: HashSet<String>,
}

struct InduloMuvelet {
    mappak: Vec<Mappa>,
    ismert_almappak: HashSet<PathBuf>,
    figyelot_indit: bool,
}

impl InduloAllapot {
    /// A háttérből kapott induló üzenetből kiszámítja a felület teendőit.
    fn kezeld(&mut self, gyoker: &Path, eredmeny: Result<InduloAdat, String>) -> InduloMuvelet {
        let (mappak, arc_kesz_kulcsok, hiba) = match eredmeny {
            Ok(adat) => (adat.mappak, adat.arc_kesz_kulcsok, None),
            Err(hiba) => (Vec::new(), HashSet::new(), Some(hiba)),
        };
        self.kesz = true;
        self.hiba = hiba;
        self.arc_kesz_kulcsok = arc_kesz_kulcsok;
        let ismert_almappak = ismert_almappak(gyoker, &mappak);
        InduloMuvelet {
            mappak,
            ismert_almappak,
            figyelot_indit: true,
        }
    }

    fn allapotszoveg(&self) -> Option<String> {
        self.hiba
            .as_ref()
            .map(|hiba| format!("A képtár betöltése nem sikerült: {hiba}"))
    }

    fn sikeres_mappabetoltes(&mut self) {
        self.hiba = None;
    }

    fn darabszamos_allapotszoveg(
        &self,
        kepek: usize,
        mappak: usize,
        varakozo: usize,
        arc_kesz: usize,
        arc_osszes: usize,
    ) -> String {
        format!(
            "{kepek} kép, {mappak} mappa   várakozó bélyegkép: {varakozo}   arckeresés: {arc_kesz}/{arc_osszes}"
        )
    }
}

struct UtemezettMappa {
    mappa: Mappa,
    teljes_kep_db: usize,
}

impl UtemezettMappa {
    fn uj(mappa: Mappa) -> Self {
        let teljes_kep_db = mappa.fotok.len();
        Self {
            mappa,
            teljes_kep_db,
        }
    }
}

#[derive(Default)]
struct NyilvantartasEredmeny {
    uj_fejlecek: Vec<(String, usize)>,
    uj_munkak: Vec<(usize, Foto)>,
    arcra_kuldo: Vec<Foto>,
    regi_sor_db: usize,
    uj_sorok: Option<(usize, usize)>,
}

impl InduloAllapot {
    fn regisztral_mappakat(
        &mut self,
        allapot: &mut Allapot,
        mappak: Vec<UtemezettMappa>,
    ) -> NyilvantartasEredmeny {
        let regi_sorok = allapot.sorok.len();
        let regi_utolso_sor = allapot.sorok.last().cloned();
        let volt_mappa = !mappak.is_empty();
        let mut eredmeny = NyilvantartasEredmeny {
            regi_sor_db: regi_sorok,
            ..NyilvantartasEredmeny::default()
        };
        for utemezett in mappak {
            let UtemezettMappa {
                mappa,
                teljes_kep_db,
            } = utemezett;
            let nev = mappa.nev.clone();
            let (uj_mappa, ujak) = allapot.hozzaad(mappa, teljes_kep_db);
            if uj_mappa {
                eredmeny.uj_fejlecek.push((nev, teljes_kep_db));
            }
            eredmeny.arcra_kuldo.extend(
                ujak.iter()
                    .filter(|(_, foto)| {
                        !munkasok::arckeresesbol_kimarad(foto, &self.arc_kesz_kulcsok)
                    })
                    .map(|(_, foto)| foto.clone()),
            );
            eredmeny.uj_munkak.extend(ujak);
        }
        if volt_mappa {
            self.sikeres_mappabetoltes();
        }
        let megvaltozott_regi_sor = regi_sorok
            .checked_sub(1)
            .filter(|sor| allapot.sorok.get(*sor) != regi_utolso_sor.as_ref());
        let elso_erintett_sor = megvaltozott_regi_sor.unwrap_or(regi_sorok);
        let sor_db = allapot.sorok.len();
        if sor_db > elso_erintett_sor {
            eredmeny.uj_sorok = Some((elso_erintett_sor, sor_db - elso_erintett_sor));
        }
        eredmeny
    }
}

/// Amit az ablak időzítője tart a kezében.
pub(crate) struct Kezelo {
    allapot: Rc<RefCell<Allapot>>,
    modell: Rc<RacsModell>,
    oldalsav_kezelo: Rc<RefCell<OldalsavKezelo>>,
    be: Receiver<Eredmeny>,
    eredmeny_ki: Sender<Eredmeny>,
    munkak: Arc<Sorban<Munka>>,
    gyoker: PathBuf,
    indulo: InduloAllapot,
    mappa_sor: VecDeque<UtemezettMappa>,
    arc_ki: Sender<Foto>,
    arc_szamlalo: Arc<ArcSzamlalo>,
    utolso_allapotsor: Instant,
    kijeloles: Kijeloles,
    felulet_ki: Sender<FeluletiEsemeny>,
    felulet_be: Receiver<FeluletiEsemeny>,
    figyelot_indito_mappak: Option<Vec<Mappa>>,
    figyelo_ismert_almappak: HashSet<PathBuf>,
    figyelo_olvasas: Arc<crate::ures_allapot::OlvasasJelzo>,
    kereses: Rc<RefCell<KeresesKezelo>>,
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
            None,
            felirat_mod,
        )
    }

    /// Az üres modelleket az ablakhoz köti; a tartalom a háttérszálak eredményeivel érkezik.
    fn uj(
        app: &AppWindow,
        gyoker: PathBuf,
        munkak: Arc<Sorban<Munka>>,
        (eredmeny_ki, be): (Sender<Eredmeny>, Receiver<Eredmeny>),
        arc_ki: Sender<Foto>,
        iro: Option<BeallitasIro>,
        felirat_mod: &str,
    ) -> Self {
        let allapot = Rc::new(RefCell::new(Allapot::uj(KEZDO_OSZLOP, Arc::clone(&munkak))));
        allapot.borrow_mut().felirat_mod_beallit(felirat_mod);
        let modell = Rc::new(RacsModell::uj(Rc::clone(&allapot)));
        let lista = Rc::new(VecModel::<MappaElem>::default());
        app.set_sorok(ModelRc::from(Rc::clone(&modell)));
        app.set_mappak(ModelRc::from(Rc::clone(&lista)));
        app.set_min_belyegmeret(f32::from(crate::beallitas::MIN_BELYEGMERET));
        app.set_max_belyegmeret(f32::from(crate::beallitas::MAX_BELYEGMERET));
        app.set_ures_racs_felirat(crate::ures_allapot::URES_RACS_FELIRAT.into());
        app.set_racs_sor_magassag(allapot.borrow().sor_magassag());
        app.set_cella_meret(f32::from(allapot.borrow().cella_meret()));
        let (felulet_ki, felulet_be) = mpsc::channel();
        let oldalsav_kezelo = Rc::new(RefCell::new(OldalsavKezelo::uj(
            &TaroltBeallitas::default(),
            lista,
            RendszerMappak::default(),
            Vec::new(),
            iro,
        )));
        oldalsav_kezelo.borrow().szinkronizal(app);
        let kereses = KeresesKezelo::uj(app, Rc::clone(&allapot), Rc::clone(&modell));
        Self {
            allapot,
            modell,
            oldalsav_kezelo,
            be,
            eredmeny_ki,
            munkak,
            gyoker,
            indulo: InduloAllapot::default(),
            mappa_sor: VecDeque::new(),
            arc_ki,
            arc_szamlalo: Arc::default(),
            utolso_allapotsor: Instant::now(),
            kijeloles: Kijeloles::uj(),
            felulet_ki,
            felulet_be,
            figyelot_indito_mappak: None,
            figyelo_ismert_almappak: HashSet::new(),
            figyelo_olvasas: Arc::default(),
            kereses: Rc::new(RefCell::new(kereses)),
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
            self.felvesz(ut_mappak);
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
        self.oldalsav_kezelo.borrow_mut().kijelol(app, &ut);
        racs_felulet::mappa_valasztasa(app, &self.allapot, mappa);
    }

    /// Az oldalsáv borítóihoz kellő képek. Az ablakban a háttérsor tölti be őket, a
    /// képernyőkép-módnak viszont nincsenek bélyegkép-szálai.
    pub(crate) fn borito_munkak(&self) -> Vec<Munka> {
        oldalsav_felulet::borito_munkak_allapotbol(&self.allapot, &self.oldalsav_kezelo)
    }

    fn kuldd_borito_munkakat(&self) {
        oldalsav_felulet::kuldd_borito_munkakat(&self.allapot, &self.oldalsav_kezelo);
    }

    pub(crate) fn nyiss_nezot(&self, app: &AppWindow, id: usize) -> bool {
        kep_megnyitasa(app, &self.allapot, id, &self.eredmeny_ki)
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

    pub(crate) fn varj_nagy_kepre(
        &mut self,
        app: &AppWindow,
        hatarido: Duration,
    ) -> Result<(), String> {
        let veg = Instant::now() + hatarido;
        loop {
            let maradek = veg.saturating_duration_since(Instant::now());
            if maradek.is_zero() {
                return Err("a megnyitott nagy kép betöltése időtúllépéssel leállt".to_string());
            }
            let eredmeny = self
                .be
                .recv_timeout(maradek)
                .map_err(|h| format!("a megnyitott nagy kép nem érkezett meg: {h}"))?;
            let nagy_erkezett = matches!(eredmeny, Eredmeny::Nagy { .. });
            self.egy_eredmeny(app, eredmeny);
            self.kepernyokep_utem(app);
            if nagy_erkezett {
                return Ok(());
            }
        }
    }
    /// Felveszi a mappákat, és sorba teszi a bélyegkép- és arckereső munkát.
    fn felvesz(&mut self, mappak: Vec<UtemezettMappa>) {
        let felvetel = self
            .indulo
            .regisztral_mappakat(&mut self.allapot.borrow_mut(), mappak);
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

    pub(crate) fn mappakezelo_valtozas(&mut self, app: &AppWindow, valtozas: Valtozas) {
        let mappak = self
            .oldalsav_kezelo
            .borrow_mut()
            .alkalmaz_mappakezelo_valtozas(app, valtozas);
        if let Some(mappak) = mappak {
            self.felvesz(mappak.into_iter().map(UtemezettMappa::uj).collect());
        }
    }

    fn utem(&mut self, app: &AppWindow) {
        self.eredmenyek(app);
        self.feluleti_esemenyek(app);
        let ut_mappak = kovetkezo_mappa_utem(&mut self.mappa_sor);
        if !ut_mappak.is_empty() {
            self.felvesz(ut_mappak);
        }
        self.figyelot_indit();
        self.racs_utem(app);
        if self.utolso_allapotsor.elapsed() >= Duration::from_millis(500) {
            self.utolso_allapotsor = Instant::now();
            self.allapotsor(app);
        }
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
        match eredmeny {
            Eredmeny::Belyegkep { id, foto, kep } => {
                let van_kep = kep.is_some();
                let borito = {
                    let mut allapot = self.allapot.borrow_mut();
                    erintett.extend(allapot.kep_erkezett(id, &foto, kep));
                    van_kep
                        .then(|| allapot.borito_frissites(id, &foto))
                        .flatten()
                };
                return borito.is_some_and(|(ut, kep)| {
                    self.oldalsav_kezelo.borrow_mut().borito_erkezett(ut, kep)
                });
            }
            Eredmeny::InduloBeallitas(indulo) => {
                self.oldalsav_kezelo
                    .borrow_mut()
                    .alkalmaz_indulo_beallitas(app, indulo);
                self.kuldd_borito_munkakat();
            }
            Eredmeny::NezetAdat { rendezesi_sorok } => {
                self.oldalsav_kezelo
                    .borrow_mut()
                    .alkalmaz_nezet_adat(app, rendezesi_sorok);
            }
            Eredmeny::Nagy { id, foto, kep } => {
                let allapot = self.allapot.borrow();
                if allapot.nezett == Some(id) && allapot.fotok.get(id) == Some(&foto) {
                    if let Some(kep) = kep {
                        app.set_nezo_kep(kep_slintbe(&kep));
                    }
                }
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
                self.mappa_sor.clear();
                if !mappak.is_empty() {
                    self.indulo.sikeres_mappabetoltes();
                }
                let alkalmazas = {
                    let mut allapot = self.allapot.borrow_mut();
                    valtozas_alkalmaz::alkalmaz(
                        &mut allapot,
                        &mut self.kijeloles,
                        &valtozasok,
                        &mappak,
                    )
                };
                let kijeloles_sorai = self
                    .allapot
                    .borrow_mut()
                    .kijeloles_frissit(self.kijeloles.kijelolt());
                self.kijeloles_kozzetetele(app);
                self.oldalsav_kezelo
                    .borrow_mut()
                    .alkalmaz_mappak(app, &mappak);
                if alkalmazas.racs_frissult {
                    self.modell.ujraepit();
                    crate::helyimenu_felulet::zarj(app); // a megjelölt sorszám elavulhatott
                } else {
                    for sor in kijeloles_sorai {
                        self.modell.sor_valtozott(sor);
                    }
                }
                match valtozas_alkalmaz::feluleti_nezo_dontes(
                    &alkalmazas.nezo,
                    app.get_nezo_nyitva(),
                ) {
                    valtozas_alkalmaz::NezoTeendo::NemTeendo => {}
                    valtozas_alkalmaz::NezoTeendo::Ujratoltes => {
                        if let valtozas_alkalmaz::NezoEredmeny::Ujratoltendo { id, foto } =
                            &alkalmazas.nezo
                        {
                            app.set_nezo_cim(foto.ut.display().to_string().into());
                            app.set_nezo_kep(Image::default());
                            munkasok::nagy_kep(*id, foto.clone(), self.eredmeny_ki.clone());
                        }
                    }
                    valtozas_alkalmaz::NezoTeendo::Kiurites => {
                        app.set_nezo_cim(String::new().into());
                        app.set_nezo_kep(Image::default());
                    }
                }
                for munka in &alkalmazas.munkak {
                    let foto = &munka.foto;
                    if !munkasok::arckeresesbol_kimarad(foto, &self.indulo.arc_kesz_kulcsok) {
                        self.arc_szamlalo.osszes.fetch_add(1, Ordering::SeqCst);
                        let _ = self.arc_ki.send(foto.clone());
                    }
                }
                self.munkak.hatter(alkalmazas.munkak);
                if alkalmazas.racs_frissult {
                    self.kuldd_borito_munkakat();
                }
                self.kereses.borrow_mut().mappak_valtoztak(mappak);
            }
            Eredmeny::Kereses { sorszam, talalat } => {
                self.keresesi_valasz(app, sorszam, talalat);
            }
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
        self.figyelo_olvasas = munkasok::indit_mappafigyelo(
            self.gyoker.clone(),
            std::mem::take(&mut self.figyelo_ismert_almappak),
            mappak,
            self.eredmeny_ki.clone(),
        );
    }

    fn allapotsor(&self, app: &AppWindow) {
        let kereses_hiba = self.kereses.borrow().hibaszoveg();
        if let Some(szoveg) = self.indulo.allapotszoveg().or(kereses_hiba) {
            app.set_allapot(szoveg.into());
            return;
        }
        if !self.indulo.kesz {
            app.set_allapot("Képtár betöltése...".into());
            return;
        }
        let (kepek, mappak) = {
            let a = self.allapot.borrow();
            (a.fotok.len(), a.mappak.len())
        };
        let szoveg = self.indulo.darabszamos_allapotszoveg(
            kepek,
            mappak,
            self.munkak.hossz(),
            self.arc_szamlalo.kesz.load(Ordering::SeqCst),
            self.arc_szamlalo.osszes.load(Ordering::SeqCst),
        );
        // változatlan érték nem rajzoltat újra
        app.set_allapot(szoveg.into());
    }
}

/// A gyökér közvetlen almappái, amelyek alatt a mappák már ismertek.
fn ismert_almappak(gyoker: &Path, mappak: &[Mappa]) -> HashSet<PathBuf> {
    mappak
        .iter()
        .filter_map(|m| m.ut.strip_prefix(gyoker).ok())
        .filter_map(|r| r.components().next())
        .map(|c| gyoker.join(c))
        .collect()
}

fn kovetkezo_mappa_utem(mappak: &mut VecDeque<UtemezettMappa>) -> Vec<UtemezettMappa> {
    let mut utem = Vec::new();
    let mut kep_db = 0;
    while utem.len() < MAX_MAPPANKENTI_UTEM {
        let Some(mut kovetkezo) = mappak.pop_front() else {
            break;
        };
        let hatralevo = kovetkezo.mappa.fotok.len();
        let szabad = MAX_KEPENKENTI_UTEM.saturating_sub(kep_db);
        if hatralevo > szabad && szabad > 0 {
            let folytatas = kovetkezo.mappa.fotok.split_off(szabad);
            mappak.push_front(UtemezettMappa {
                mappa: Mappa {
                    ut: kovetkezo.mappa.ut.clone(),
                    nev: kovetkezo.mappa.nev.clone(),
                    fotok: folytatas,
                },
                teljes_kep_db: kovetkezo.teljes_kep_db,
            });
            utem.push(kovetkezo);
            break;
        }
        kep_db += hatralevo;
        utem.push(kovetkezo);
        if kep_db >= MAX_KEPENKENTI_UTEM {
            break;
        }
    }
    utem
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
    let arcnaplo_ut = beallitas.gyorstar.join("arcok.tsv");
    let arc_ki = munkasok::indit_arckereso(
        beallitas.modell.clone(),
        arcnaplo_ut.clone(),
        Arc::clone(&arc_szamlalo),
    );

    let mut kezelo = Kezelo::uj(
        &app,
        beallitas.gyoker.clone(),
        munkak,
        (eredmeny_ki.clone(), eredmeny_be),
        arc_ki,
        Some(BeallitasIro::indit(beallitas.gyorstar.clone())),
        &beallitas.felirat_mod,
    );
    kezelo.arc_szamlalo = arc_szamlalo;
    kezelo.allapotsor(&app);
    munkasok::indit_indulo_beolvasas_nezetre(
        beallitas.gyoker.clone(),
        beallitas.gyorstar.clone(),
        arcnaplo_ut,
        eredmeny_ki.clone(),
    );

    visszahivasok(
        &app,
        &kezelo.allapot,
        &kezelo.oldalsav_kezelo,
        &eredmeny_ki,
        &kezelo.felulet_ki,
    );
    kezelo.inditsd_a_keresot(&app, &beallitas.gyorstar);
    crate::menusor_felulet::bekot(&app);
<<<<<<< HEAD
    let _idozito = crate::mappakezelo_felulet::Kezelo::idozito(
        &app,
        beallitas.gyoker.clone(),
        beallitas.gyorstar.clone(),
        move |app, valtozasok| {
            for valtozas in valtozasok {
                kezelo.mappakezelo_valtozas(app, valtozas);
            }
            kezelo.utem(app);
        },
    );
=======

    let kilepo_iro = kezelo.oldalsav_kezelo.borrow().iro.clone();

    let idozito = Timer::default();
    let gyenge = app.as_weak();
    idozito.start(TimerMode::Repeated, Duration::from_millis(15), move || {
        if let Some(app) = gyenge.upgrade() {
            kezelo.utem(&app);
        }
    });
>>>>>>> origin/main
    naplo("ablak indul");
    app.run()?;
    // a Kilépés menüpont bezárási esemény nélkül állítja le az eseményhurkot
    oldalsav_felulet::varj_beallitas_mentesre(kilepo_iro.as_deref());
    naplo("ablak bezarva");
    Ok(())
}

fn kep_megnyitasa(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    id: usize,
    ki: &Sender<Eredmeny>,
) -> bool {
    let Some((foto, elonezet)) = allapot.borrow_mut().megnyit(id) else {
        return false;
    };
    // a bélyegkép azonnal látszik, a nagy kép a dekódolás után váltja le
    app.set_nezo_cim(foto.ut.display().to_string().into());
    app.set_nezo_kep(elonezet.unwrap_or_default());
    app.set_nezo_nyitva(true);
    munkasok::nagy_kep(id, foto, ki.clone());
    true
}

fn visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    oldalsav_kezelo: &Rc<RefCell<OldalsavKezelo>>,
    ki: &Sender<Eredmeny>,
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    oldalsav_felulet::bekot_visszahivasok(app, allapot, oldalsav_kezelo, felulet_ki);

    racs_felulet::bekot_visszahivasok(app, felulet_ki);

    let (gyenge, a, ok) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(oldalsav_kezelo),
    );
    app.on_nezet_menu_valasztva(move |azonosito| {
        let Some(app) = gyenge.upgrade() else { return };
        oldalsav_felulet::nezet_menu_valasztas(&app, &a, &ok, azonosito.as_str());
    });

    let (gyenge, a) = (app.as_weak(), Rc::clone(allapot));
    app.on_konyvtar_szele(move |vegere| {
        let Some(app) = gyenge.upgrade() else { return };
        racs_felulet::konyvtar_szelere(&app, &a, vegere);
    });

    let (gyenge, a, ki) = (app.as_weak(), Rc::clone(allapot), ki.clone());
    app.on_kep_megnyitva(move |id| {
        let Some(app) = gyenge.upgrade() else { return };
        kep_megnyitasa(&app, &a, id as usize, &ki);
    });

    let (gyenge, a, esc_ki) = (app.as_weak(), Rc::clone(allapot), felulet_ki.clone());
    app.on_vissza(move || {
        let Some(app) = gyenge.upgrade() else { return };
        // nyitott néző nélkül ez az Esc a könyvtárban: a kijelölést törli
        if !app.get_nezo_nyitva() {
            let _ = esc_ki.send(FeluletiEsemeny::KijelolesTorlese);
        }
        a.borrow_mut().nezett = None;
        app.set_nezo_nyitva(false);
        app.set_nezo_kep(Image::default());
    });
}

#[cfg(test)]
#[path = "felulet_ures_racs_tesztek.rs"]
mod ures_racs_tesztek;

#[cfg(test)]
#[path = "felulet_racs_tesztek.rs"]
mod racs_tesztek;

#[cfg(test)]
#[path = "mappalista_felulet_tesztek.rs"]
mod mappalista_felulet_tesztek;

#[cfg(test)]
#[path = "nezetmenu_felulet_tesztek.rs"]
mod nezetmenu_felulet_tesztek;

#[cfg(test)]
#[path = "menusor_oldalsav_tesztek.rs"]
mod menusor_oldalsav_tesztek;

#[cfg(test)]
#[path = "felulet_tesztek.rs"]
mod tesztek;
