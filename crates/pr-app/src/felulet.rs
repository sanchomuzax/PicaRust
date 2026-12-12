//! A Slint-ablak összekötése a könyvtárral és a háttérszálakkal.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::{
    mpsc::{self, Receiver, Sender},
    Arc,
};
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Image, VecModel};

use crate::beallitas::Beallitas;
use crate::beallitas_tar::BeallitasIro;
use crate::elso_inditas::Kornyezet;
use crate::feladat::Sorban;
use crate::kijeloles::Kijeloles;
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::munkasok::{self, ArcSzamlalo, Eredmeny, Foto, InduloAdat, Mappa, Munka};
use crate::racsmodell::{kep_slintbe, Allapot, RacsModell};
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
mod konyvtar_valtozas;

#[path = "allapotsor.rs"]
mod allapotsor;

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
        let ismert_almappak = konyvtar_valtozas::ismert_almappak(gyoker, &mappak);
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
        // a régi utolsó sor akkor is változik, ha új mappa került alá: csoportközt kap
        let megvaltozott_regi_sor = regi_sorok.checked_sub(1).filter(|sor| {
            allapot.sorok.get(*sor) != regi_utolso_sor.as_ref()
                || crate::elrendezes::koz_utana(&allapot.sorok, *sor)
        });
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
    pub(crate) allapot: Rc<RefCell<Allapot>>,
    pub(crate) rejtett_jelszo: Rc<RefCell<crate::gyujtemeny_jelszo::GyujtemenyAllapot>>,
    modell: Rc<RacsModell>,
    oldalsav_kezelo: Rc<RefCell<OldalsavKezelo>>,
    be: Receiver<Eredmeny>,
    eredmeny_ki: Sender<Eredmeny>,
    munkak: Arc<Sorban<Munka>>,
    gyoker: PathBuf,
    gyorstar: Option<PathBuf>,
    /// Az induló kérdés, amíg a beolvasás el nem indult.
    elso_inditas: Option<elso_inditas_felulet::ElsoInditas>,
    /// Parancssori gyökérnél csak az olvasódik, a mentett figyelt mappák nem (PicasaPy).
    csak_gyoker: bool,
    indulo: InduloAllapot,
    mappa_sor: VecDeque<UtemezettMappa>,
    arc_ki: Sender<Foto>,
    arc_szamlalo: Arc<ArcSzamlalo>,
    sav: allapotsor::Sav,
    kijeloles: Kijeloles,
    felulet_ki: Sender<FeluletiEsemeny>,
    felulet_be: Receiver<FeluletiEsemeny>,
    figyelot_indito_mappak: Option<Vec<Mappa>>,
    figyelo_ismert_almappak: HashSet<PathBuf>,
    figyelo_olvasas: Arc<crate::ures_allapot::OlvasasJelzo>,
    kereses: Rc<RefCell<KeresesKezelo>>,
    diavetites: Rc<RefCell<crate::diavetites_felulet::DiavetitesKezelo>>,
    leiras_iro: munkasok::LeirasIro,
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
        let (felulet_ki, felulet_be) = mpsc::channel();
        let oldalsav_kezelo = Rc::new(RefCell::new(OldalsavKezelo::uj(
            &TaroltBeallitas::default(),
            lista,
            RendszerMappak::default(),
            Vec::new(),
            iro,
        )));
        oldalsav_kezelo.borrow().kot_app(app);
        crate::idorend_felulet::bekot(app, &allapot, &oldalsav_kezelo);
        let diavetites =
            crate::diavetites_felulet::bekot(app, &allapot, Some(&oldalsav_kezelo), &eredmeny_ki);
        let kereses = KeresesKezelo::uj(app, Rc::clone(&allapot), Rc::clone(&modell));
        let leiras_iro = munkasok::LeirasIro::indit(eredmeny_ki.clone());
        Self {
            allapot,
            rejtett_jelszo: Rc::default(),
            modell,
            oldalsav_kezelo,
            be,
            eredmeny_ki,
            munkak,
            gyoker,
            gyorstar,
            elso_inditas: None,
            csak_gyoker: false,
            indulo: InduloAllapot::default(),
            mappa_sor: VecDeque::new(),
            arc_ki,
            arc_szamlalo: Arc::default(),
            sav: Default::default(),
            kijeloles: Kijeloles::uj(),
            felulet_ki,
            felulet_be,
            figyelot_indito_mappak: None,
            figyelo_ismert_almappak: HashSet::new(),
            figyelo_olvasas: Arc::default(),
            kereses: Rc::new(RefCell::new(kereses)),
            diavetites,
            leiras_iro,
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
        let megnyitotta = racs_felulet::kep_megnyitasa(app, &self.allapot, id, &self.eredmeny_ki);
        if megnyitotta {
            allapotsor::esemenykori_frissites(
                app,
                &self.allapot.borrow(),
                &self.sav.prioritas(),
                &[],
            );
        }
        megnyitotta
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
    fn felvesz(&mut self, app: &AppWindow, mappak: Vec<UtemezettMappa>) {
        if self.oldalsav_kezelo.borrow().albumok.aktiv_e() {
            self.felvesz_album_mellett(app, mappak);
            return;
        }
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

    pub(crate) fn utem(&mut self, app: &AppWindow) {
        self.elso_inditas_utem(app);
        self.eredmenyek(app);
        self.feluleti_esemenyek(app);
        let ut_mappak = kovetkezo_mappa_utem(&mut self.mappa_sor);
        if !ut_mappak.is_empty() {
            self.felvesz(app, ut_mappak);
        }
        self.figyelot_indit();
        self.racs_utem(app);
        self.allapotsor_utem(app, Instant::now());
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
                let (sor, borito) = oldalsav_felulet::belyegkep_erkezett(
                    &self.allapot,
                    &self.oldalsav_kezelo,
                    id,
                    &foto,
                    kep,
                );
                erintett.extend(sor);
                return borito;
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
            Eredmeny::Csillagok { kepek } => self.csillagok_beallit(kepek),
            Eredmeny::MappaLeirasok { leirasok } => {
                let sorok = self.allapot.borrow_mut().leirasok_beallit(leirasok);
                erintett.extend(sorok);
            }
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
            Eredmeny::AlbumAdat(lista, forras) => self.album_adat_erkezett(app, lista, forras),
            Eredmeny::Nagy { id, foto, kep } => {
                let allapot = self.allapot.borrow();
                if allapot.nezett == Some(id) && allapot.fotok.get(id) == Some(&foto) {
                    if let Some(kep) = kep {
                        app.set_nezo_kep(kep_slintbe(&kep));
                    }
                }
            }
            Eredmeny::DiavetitesKep { ut, kep } => {
                self.diavetites.borrow_mut().kep_erkezett(app, &ut, kep);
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
            Eredmeny::MappakUjratoltes(mappak) => {
                let regiek = self.allapot.borrow().konyvtar_pillanatkep();
                munkasok::picasa::indit_mappak_osszevetese(
                    regiek,
                    mappak,
                    self.eredmeny_ki.clone(),
                );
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
        self.figyelo_olvasas = match figyelt_gyorstar {
            Some(gyorstar) => munkasok::figyelt_gyokerek::indit_mappafigyelot_figyelt_gyokerekkel(
                self.gyoker.clone(),
                gyorstar,
                ismert,
                mappak,
                self.eredmeny_ki.clone(),
                albumok,
            ),
            None => munkasok::indit_mappafigyelo(
                self.gyoker.clone(),
                ismert,
                mappak,
                self.eredmeny_ki.clone(),
                albumok,
            ),
        };
    }

    /// Az induló beolvasást a választott gyökerekkel indítja; a lemezt a háttérszál olvassa. A
    /// figyelt gyökerek egyetlen forrása a mentett lista (`watchedfolders.txt`, #360), az első
    /// választott mappa a fő gyökér; gyökér nélkül (Esc) üres a képtár.
    fn olvasd_be(&mut self, gyorstar: &Path, gyokerek: &[PathBuf], csak_gyoker: bool) {
        self.gyoker = gyokerek.first().cloned().unwrap_or_default();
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
    kezelo.allapotsor(&app);
    // csak létező parancssori gyökérrel indul azonnal a beolvasás, különben az első indítás
    // kérdése után
    kezelo.indulj(
        &app,
        &beallitas.gyorstar,
        beallitas.gyoker_megadva.then(|| beallitas.gyoker.clone()),
        Kornyezet::rendszer,
    );

    visszahivasok(
        &app,
        &kezelo.allapot,
        &kezelo.oldalsav_kezelo,
        &eredmeny_ki,
        &kezelo.felulet_ki,
        kezelo.sav.prioritas(),
    );
    kezelo.inditsd_a_keresot(&app, &beallitas.gyorstar);
    crate::menusor_felulet::bekot(&app);
    let _picasa_atvetel = crate::picasa_atvetel_felulet::bekot(
        &app,
        beallitas.gyoker.clone(),
        beallitas.gyorstar.clone(),
        kezelo.oldalsav_kezelo.borrow().iro.clone(),
        Rc::clone(&kezelo.rejtett_jelszo),
        picasa_ujratoltes_kerese(kezelo.felulet_ki.clone(), beallitas.gyorstar.clone()),
    );
    let _tarsitas =
        crate::megnyitas_ezzel_felulet::bekot(&app, &kezelo.allapot, &beallitas.gyorstar);

    let kilepo_iro = kezelo.oldalsav_kezelo.borrow().iro.clone();
    let _idozito = crate::mappakezelo_felulet::Kezelo::idozito(&app, beallitas, kezelo);
    naplo("ablak indul");
    app.run()?;
    // a Kilépés menüpont bezárási esemény nélkül állítja le az eseményhurkot
    oldalsav_felulet::varj_beallitas_mentesre(kilepo_iro.as_deref());
    naplo("ablak bezarva");
    Ok(())
}

/// A Picasa-átvétel mentése után a képtár újraolvasását kéri a felület eseménysorától.
fn picasa_ujratoltes_kerese(
    felulet_ki: Sender<FeluletiEsemeny>,
    gyorstar: PathBuf,
) -> impl Fn() + 'static {
    move || {
        let _ = felulet_ki.send(FeluletiEsemeny::PicasaMappakUjratoltese(gyorstar.clone()));
    }
}

fn visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    oldalsav_kezelo: &Rc<RefCell<OldalsavKezelo>>,
    ki: &Sender<Eredmeny>,
    felulet_ki: &Sender<FeluletiEsemeny>,
    prioritas: allapotsor::StatusPrioritas,
) {
    oldalsav_felulet::bekot_visszahivasok(app, allapot, oldalsav_kezelo, felulet_ki);
    racs_felulet::bekot_visszahivasok(app, allapot, felulet_ki);

    racs_felulet::bekot_nezet_menu(app, allapot, oldalsav_kezelo, felulet_ki);

    let (gyenge, a, nyitas_ki, nyitas_prioritas) = (
        app.as_weak(),
        Rc::clone(allapot),
        ki.clone(),
        Rc::clone(&prioritas),
    );
    app.on_kep_megnyitva(move |id| {
        let Some(app) = gyenge.upgrade() else { return };
        if racs_felulet::kep_megnyitasa(&app, &a, id as usize, &nyitas_ki) {
            allapotsor::esemenykori_frissites(&app, &a.borrow(), &nyitas_prioritas, &[]);
        }
    });

    let (gyenge, a, lapozas_ki, lapoz_prioritas) = (
        app.as_weak(),
        Rc::clone(allapot),
        ki.clone(),
        Rc::clone(&prioritas),
    );
    app.on_lapozas(move |irany| {
        let Some(app) = gyenge.upgrade() else { return };
        if racs_felulet::nezo_lapozasa(&app, &a, irany, &lapozas_ki) {
            allapotsor::esemenykori_frissites(&app, &a.borrow(), &lapoz_prioritas, &[]);
        }
    });

    let (gyenge, a, esc_ki, zar_prioritas) = (
        app.as_weak(),
        Rc::clone(allapot),
        felulet_ki.clone(),
        prioritas,
    );
    app.on_vissza(move || {
        let Some(app) = gyenge.upgrade() else { return };
        // nyitott néző nélkül ez az Esc a könyvtárban: a kijelölést törli
        let nezo_nyitva = app.get_nezo_nyitva();
        let (ut, kijelolt): (Option<PathBuf>, Vec<usize>) = if nezo_nyitva {
            let mut allapot = a.borrow_mut();
            let ut = allapot
                .nezett
                .and_then(|id| allapot.fotok.get(id))
                .map(|foto| foto.ut.clone());
            allapot.nezett = None;
            let kijelolt = ut
                .as_ref()
                .and_then(|ut| allapot.fotok.iter().position(|foto| &foto.ut == ut))
                .into_iter()
                .collect();
            (ut, kijelolt)
        } else {
            a.borrow_mut().nezett = None;
            (None, Vec::new())
        };
        if nezo_nyitva {
            app.set_nezo_nyitva(false);
            app.set_nezo_kep(Image::default());
            allapotsor::esemenykori_frissites(&app, &a.borrow(), &zar_prioritas, &kijelolt);
            let _ = esc_ki.send(FeluletiEsemeny::NezoBezarva(ut));
        } else {
            let _ = esc_ki.send(FeluletiEsemeny::KijelolesTorlese);
            app.set_nezo_nyitva(false);
            app.set_nezo_kep(Image::default());
        }
    });
}

#[cfg(test)]
#[path = "felulet_ures_racs_tesztek.rs"]
mod ures_racs_tesztek;

#[cfg(test)]
#[path = "felulet_racs_tesztek.rs"]
mod racs_tesztek;

#[cfg(test)]
#[path = "talca_csuszka_tesztek.rs"]
mod talca_csuszka_tesztek;

#[cfg(test)]
#[path = "felulet_feliratmod_tesztek.rs"]
mod feliratmod_tesztek;

#[cfg(test)]
#[path = "racs_fejlec_tesztek.rs"]
mod racs_fejlec_tesztek;

#[cfg(test)]
#[path = "mappalista_felulet_tesztek.rs"]
pub(crate) mod mappalista_felulet_tesztek;

#[cfg(test)]
#[path = "nezetmenu_felulet_tesztek.rs"]
mod nezetmenu_felulet_tesztek;

#[cfg(test)]
#[path = "menusor_oldalsav_tesztek.rs"]
mod menusor_oldalsav_tesztek;

#[cfg(test)]
#[path = "felulet_tesztek.rs"]
mod tesztek;
