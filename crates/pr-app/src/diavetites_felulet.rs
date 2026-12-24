//! A teljes képernyős diavetítés Slint-bekötése (#403).
//!
//! A főablakból (Ctrl+4, Nézet ▸ Diavetítés, Mappa/Album ▸ Diavetítés megtekintése) és az
//! Időrendből indul. A lemezdekódolás kizárólag háttérszálon (`munkasok::diavetites_kep`) fut,
//! a felület szála csak a memóriában lévő képeket és a kész pixeleket kezeli.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;

use slint::{ComponentHandle, Image, ModelRc, SharedString, VecModel};

use crate::diavetites::{
    cimkartya_szurkitve, forgatott_pixelek, DiaElem, DiavetitesModell, KapcsolasEredmeny,
    LepesEredmeny, ATMENETEK,
};
use crate::diavetites_atmenet::{ora, AtmenetAllapot};
use crate::diavetites_ikonok;
use crate::diavetites_kijelzo::{self, KiadottKep};
use crate::felulet::kereses_felulet::ikonok as kereses_ikonok;
use crate::felulet::oldalsav_felulet::OldalsavKezelo;
use crate::munkasok::{self, Eredmeny, SzovegBetoltes};
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::{AppWindow, DiavetitesAllapot, IdorendAllapot, SzovegBlokkAdat};
use pr_thumbs::belyegkep::Pixelek;

/// Ennyi nagy felbontású kép marad a vetítő memóriájában.
const MAX_DIA_GYORSTAR: usize = 16;
const EGER_KUSZOB_NEGYZET: f32 = 2500.0;
const EGER_RESET_MP: f64 = 0.5;

/// A diavetítés Slint-vezérlője.
pub(crate) struct DiavetitesKezelo {
    app: slint::Weak<AppWindow>,
    allapot: Rc<RefCell<Allapot>>,
    oldalsav: Option<Rc<RefCell<OldalsavKezelo>>>,
    eredmeny_ki: Sender<Eredmeny>,
    modell: DiavetitesModell,
    volt_teljes_kepernyo: bool,
    kepek: HashMap<PathBuf, Pixelek>,
    /// A képek mentett feliratblokkjai útvonal szerint (#724).
    blokkok: HashMap<PathBuf, Vec<SzovegBlokkAdat>>,
    kep_sorrend: VecDeque<PathBuf>,
    kiadott: KiadottKep,
    kert: HashSet<PathBuf>,
    /// Nem dekódolható képek: amíg a dia az aktuális vagy a következő, nem kérjük újra (#441).
    hibas: HashSet<PathBuf>,
    atmenet: Option<AtmenetAllapot>,
    elozo_mozgas: Option<(f32, f32, f64)>,
}

impl DiavetitesKezelo {
    fn uj(
        app: &AppWindow,
        allapot: Rc<RefCell<Allapot>>,
        oldalsav: Option<Rc<RefCell<OldalsavKezelo>>>,
        eredmeny_ki: Sender<Eredmeny>,
    ) -> Self {
        Self {
            app: app.as_weak(),
            allapot,
            oldalsav,
            eredmeny_ki,
            modell: DiavetitesModell::uj(),
            volt_teljes_kepernyo: false,
            kepek: HashMap::new(),
            blokkok: HashMap::new(),
            kep_sorrend: VecDeque::new(),
            kiadott: KiadottKep::default(),
            kert: HashSet::new(),
            hibas: HashSet::new(),
            atmenet: None,
            elozo_mozgas: None,
        }
    }

    /// Van-e még meg nem érkezett dekódolási válasz (a tesztek erre várnak).
    #[cfg(test)]
    pub(crate) fn dekodolas_folyamatban(&self) -> bool {
        !self.kert.is_empty()
    }

    /// A háttérszálról megérkezett teljes felbontású kép átvétele.
    pub(crate) fn kep_erkezett(&mut self, app: &AppWindow, ut: &Path, kep: Option<Pixelek>) {
        self.kert.remove(ut);
        if kep.is_none() && self.modell.nyitva() {
            self.hibas.insert(ut.to_path_buf());
        }
        if let Some(pixelek) = kep {
            self.kiadott.elavult(ut);
            if !self.kepek.contains_key(ut) {
                self.kep_sorrend.push_back(ut.to_path_buf());
            }
            self.kepek.insert(ut.to_path_buf(), pixelek);
            while self.kep_sorrend.len() > MAX_DIA_GYORSTAR {
                if let Some(regi) = self.kep_sorrend.pop_front() {
                    self.kepek.remove(&regi);
                }
            }
        }
        if !self.modell.nyitva() {
            return;
        }
        if self.modell.aktualis_dia().is_some_and(|d| d.ut == ut) {
            self.aktualis_kep_frissit(app);
        }
    }

    /// A dia mentett feliratblokkjai a háttérszálról (#724).
    pub(crate) fn szoveg_erkezett(&mut self, app: &AppWindow, ut: &Path, betoltes: SzovegBetoltes) {
        self.blokkok
            .insert(ut.to_path_buf(), blokk_adatok(&betoltes));
        if self.modell.aktualis_dia().is_some_and(|d| d.ut == ut) {
            self.blokkok_kiir(app, ut);
        }
    }

    pub(crate) fn nyitva(&self) -> bool {
        self.modell.nyitva()
    }

    fn blokkok_kiir(&self, app: &AppWindow, ut: &Path) {
        let blokkok = self.blokkok.get(ut).cloned().unwrap_or_default();
        app.global::<DiavetitesAllapot>()
            .set_blokkok(ModelRc::new(VecModel::from(blokkok)));
    }

    fn app(&self) -> Option<AppWindow> {
        self.app.upgrade()
    }

    fn indits_normal(&mut self) {
        let Some(app) = self.app() else { return };
        if self.modell.nyitva() {
            return;
        }
        let (diak, kezdo) = self.konyvtari_diak(&app);
        let volt = app.window().is_fullscreen();
        self.indit(&app, diak, kezdo, false, String::new(), volt);
    }

    fn indits_idorendbol(&mut self, azonosito: &str, nev: &str, volt_teljes_kepernyo: bool) {
        let Some(app) = self.app() else { return };
        let diak = self.gyujtemeny_diai(azonosito);
        self.indit(&app, diak, 0, true, nev.to_string(), volt_teljes_kepernyo);
    }

    fn indit(
        &mut self,
        app: &AppWindow,
        diak: Vec<DiaElem>,
        kezdo: usize,
        idorendbol: bool,
        nev: String,
        volt: bool,
    ) {
        if diak.is_empty() {
            return;
        }
        self.volt_teljes_kepernyo = volt;
        app.window().set_fullscreen(true);
        if !self.modell.indit(diak, kezdo, idorendbol, idorendbol, nev) {
            app.window().set_fullscreen(volt);
            return;
        }
        self.atmenet = None;
        self.elozo_mozgas = None;
        self.felulet_szinkronizal(app, true);
    }

    fn konyvtari_diak(&self, app: &AppWindow) -> (Vec<DiaElem>, usize) {
        let Ok(allapot) = self.allapot.try_borrow() else {
            return (Vec::new(), 0);
        };
        let azonositok: Vec<usize> = if allapot.racs_szurt() {
            (0..allapot.lathato_db())
                .filter_map(|hely| allapot.foto_a_helyen(hely))
                .collect()
        } else {
            (0..allapot.fotok.len()).collect()
        };
        let kivalasztott_id = if app.get_nezo_nyitva() {
            allapot.nezett
        } else {
            allapot.kijelolt_elso()
        };
        let mut kezdo = 0;
        let diak: Vec<DiaElem> = azonositok
            .into_iter()
            .enumerate()
            .filter_map(|(poz, id)| {
                let foto = allapot.fotok.get(id)?;
                if Some(id) == kivalasztott_id {
                    kezdo = poz;
                }
                Some(dia_elem(&allapot, Some(id), foto.ut.clone()))
            })
            .collect();
        (diak, kezdo)
    }

    fn rejtett_e(&self, ut: &Path) -> bool {
        self.oldalsav
            .as_ref()
            .and_then(|o| o.try_borrow().ok())
            .is_some_and(|ok| {
                ok.albumok
                    .albumlista
                    .rejtett_idorendben(ut, ok.albumok.rejtettek_latszanak_e())
            })
    }

    fn gyujtemeny_diai(&self, azonosito: &str) -> Vec<DiaElem> {
        let Ok(allapot) = self.allapot.try_borrow() else {
            return Vec::new();
        };
        if let Some(ut) = azonosito.strip_prefix("folder:") {
            if let Some(mappa_idx) = allapot.mappa_index_ut(ut) {
                let m = &allapot.mappak[mappa_idx];
                return (m.tartomany.elso..m.tartomany.elso + m.tartomany.db)
                    .filter_map(|id| {
                        let foto = allapot.fotok.get(id)?;
                        (!self.rejtett_e(&foto.ut))
                            .then(|| dia_elem(&allapot, Some(id), foto.ut.clone()))
                    })
                    .collect();
            }
            if let Some(ok) = self.oldalsav.as_ref().and_then(|o| o.try_borrow().ok()) {
                if let Some(felretett) = ok.albumok.felretett() {
                    let latszanak = ok.albumok.rejtettek_latszanak_e();
                    return felretett
                        .mappa_fotok(Path::new(ut))
                        .into_iter()
                        .filter(|foto| {
                            !ok.albumok
                                .albumlista
                                .rejtett_idorendben(&foto.ut, latszanak)
                        })
                        .map(|foto| dia_elem(&allapot, None, foto.ut))
                        .collect();
                }
            }
        } else if let Some(token) = azonosito.strip_prefix("album:") {
            if let Some(ok) = self.oldalsav.as_ref().and_then(|o| o.try_borrow().ok()) {
                let latszanak = ok.albumok.rejtettek_latszanak_e();
                return ok
                    .albumok
                    .albumlista
                    .tagok(token, latszanak)
                    .into_iter()
                    .filter(|ut| !ok.albumok.albumlista.rejtett_idorendben(ut, latszanak))
                    .map(|ut| dia_elem(&allapot, allapot.fotok.iter().position(|f| f.ut == ut), ut))
                    .collect();
            }
        }
        Vec::new()
    }

    fn kilepes(&mut self) {
        if !self.modell.nyitva() {
            return;
        }
        let Some(app) = self.app() else { return };
        let idorendbol = self.modell.idorendbol();
        let grid_id = self.modell.aktualis_dia().and_then(|d| d.grid_id);
        self.modell.leallit();
        self.atmenet = None;
        self.elozo_mozgas = None;
        // a következő indítás a sérült képeket is újra megpróbálja
        self.hibas.clear();
        self.kiadott.torol();

        let idorend = app.global::<IdorendAllapot>();
        idorend.set_zarodik(false);
        idorend.set_jelenet(Image::default());
        // `MainSlideshow.qml` `exitSlideshow`: teljes képernyős előzményből is ablakos lesz.
        app.window().set_fullscreen(false);

        let felulet = app.global::<DiavetitesAllapot>();
        felulet.set_nyitva(false);
        felulet.set_lejatszik(false);
        felulet.set_idorendbol(false);
        felulet.set_lista_vegen(false);
        felulet.set_vezerlok_latszanak(false);
        felulet.set_elrejtes_idozito_fut(false);
        felulet.set_atmenet_fut(false);
        felulet.set_cimkartya_feluszas(false);
        felulet.set_gyujtemeny_nev(SharedString::default());
        felulet.set_kep(Image::default());
        felulet.set_elozo_kep(Image::default());
        felulet.set_nagyitas_ertek(0.0);

        if !idorendbol {
            if let Some(id) = grid_id {
                if app.get_nezo_nyitva() {
                    let mar_kiadott = self
                        .allapot
                        .try_borrow()
                        .is_ok_and(|allapot| allapot.nezett == Some(id));
                    if !mar_kiadott {
                        crate::nezo_eszkuz::diavetitesbol_kep_megnyitva(&app, id);
                    }
                } else {
                    app.invoke_kep_kattintas(id as i32, false, false);
                }
            }
        }
    }

    fn dia_kep(&mut self, dia: &DiaElem) -> Option<Image> {
        if let Some(pix) = self.kepek.get(&dia.ut) {
            let keszit = || kep_slintbe(&forgatott_pixelek(pix, dia.forgatas));
            return Some(self.kiadott.kep(&dia.ut, dia.forgatas, keszit));
        }
        self.kepet_ker(&dia.ut);
        // A PicasaPy-ban a sérült dia fekete: a rács bélyegképe és helyőrzője sem látszik.
        if self.hibas.contains(&dia.ut) {
            return None;
        }
        let Ok(mut allapot) = self.allapot.try_borrow_mut() else {
            return None;
        };
        if allapot.belyegkep_hibas(&dia.ut) {
            return None;
        }
        let id = dia
            .grid_id
            .filter(|&id| allapot.fotok.get(id).is_some_and(|f| f.ut == dia.ut))
            .or_else(|| allapot.fotok.iter().position(|f| f.ut == dia.ut))?;
        let cella = allapot.cella(id);
        if !cella.van {
            return None;
        }
        if dia.forgatas == 0 {
            return Some(cella.kep);
        }
        let Some(rgb) = cella.kep.to_rgb8() else {
            return Some(cella.kep);
        };
        let pix = Pixelek {
            szel: rgb.width(),
            mag: rgb.height(),
            rgb: rgb.as_bytes().to_vec(),
        };
        Some(kep_slintbe(&forgatott_pixelek(&pix, dia.forgatas)))
    }

    /// Egy képet egyszerre egyszer kérünk, a sikertelent pedig nem kérjük újra.
    fn kepet_ker(&mut self, ut: &Path) {
        if !self.hibas.contains(ut) && self.kert.insert(ut.to_path_buf()) {
            munkasok::diavetites_kep(ut.to_path_buf(), self.eredmeny_ki.clone());
            // A mentett felirat blokkjai külön szálon jönnek (#724).
            let (ut, ki) = (ut.to_path_buf(), self.eredmeny_ki.clone());
            std::thread::spawn(move || {
                let betoltes = dia_szoveg(&ut);
                let _ = ki.send(Eredmeny::SzovegBetoltes { foto: ut, betoltes });
            });
        }
    }

    fn kovetkezo_ut(&self) -> Option<PathBuf> {
        let most = self.modell.aktualis_index()?;
        let kov = self.modell.kovetkezo_index(most, 1)?;
        self.modell.diak_ut(kov).map(PathBuf::from)
    }

    fn elobetolt(&mut self) {
        let Some(ut) = self.kovetkezo_ut() else {
            return;
        };
        if !self.kepek.contains_key(&ut) {
            self.kepet_ker(&ut);
        }
    }

    fn aktualis_kep_frissit(&mut self, app: &AppWindow) {
        let Some(dia) = self.modell.aktualis_dia().cloned() else {
            return;
        };
        // A PicasaPy a forrás újbóli beállításakor próbálja újra: ami már se nem látszik, se
        // nem a következő, azt a visszatéréskor megint dekódoljuk.
        let kovetkezo = self.kovetkezo_ut();
        self.hibas
            .retain(|ut| *ut == dia.ut || Some(ut) == kovetkezo.as_ref());
        let kep = self.dia_kep(&dia).unwrap_or_default();
        app.global::<DiavetitesAllapot>().set_kep(kep);
        self.blokkok_kiir(app, &dia.ut);
        self.elobetolt();
    }

    fn felulet_szinkronizal(&mut self, app: &AppWindow, elrejtes_ujraindit: bool) {
        let felulet = app.global::<DiavetitesAllapot>();
        felulet.set_nyitva(self.modell.nyitva());
        felulet.set_lejatszik(self.modell.lejatszik());
        felulet.set_idorendbol(self.modell.idorendbol());
        felulet.set_lista_vegen(self.modell.lista_vegen());
        felulet.set_vezerlok_latszanak(self.modell.vezerlok_latszanak());
        felulet.set_space_szunet(self.modell.space_szunet_vezerlok());
        felulet.set_masodperc(i32::from(self.modell.masodperc()));
        felulet.set_atmenet_index(self.modell.atmenet_index() as i32);
        felulet.set_felirat_mod(self.modell.felirat_mod().into());
        felulet.set_felirat(self.modell.aktualis_felirat().into());
        felulet.set_aktualis_index(self.modell.aktualis_index().map_or(-1, |i| i as i32));
        felulet.set_darab(self.modell.diak_szama() as i32);
        felulet.set_nagyitas_ertek(self.modell.nagyitas());
        felulet.set_gyujtemeny_nev(self.modell.gyujtemeny_nev().into());
        felulet.set_cimkartya_feluszas(self.modell.cimkartya_feluszas());

        let csillagos = self
            .modell
            .aktualis_dia()
            .is_some_and(|d| self.allapot.try_borrow().is_ok_and(|a| a.csillag_e(&d.ut)));
        felulet.set_csillagos(csillagos);

        if elrejtes_ujraindit
            && self.modell.vezerlok_latszanak()
            && !self.modell.space_szunet_vezerlok()
        {
            felulet.set_elrejtes_idozito_fut(false);
            felulet.set_elrejtes_idozito_fut(true);
        } else if !self.modell.vezerlok_latszanak() || self.modell.space_szunet_vezerlok() {
            felulet.set_elrejtes_idozito_fut(false);
        }

        self.aktualis_kep_frissit(app);
    }

    fn atmenetet_indit(&mut self, app: &AppWindow, elozo_kep: Image, cimkartya: bool) {
        let kulcs = if cimkartya {
            "dissolve"
        } else {
            self.modell.atmenet_kulcs()
        };
        self.atmenet = AtmenetAllapot::indit(
            app,
            kulcs,
            elozo_kep,
            self.modell.masodperc(),
            self.modell.idorendbol(),
            cimkartya,
        );
    }

    fn atmenet_utem(&mut self) {
        let Some(app) = self.app() else { return };
        let Some(allapot) = self.atmenet.as_ref() else {
            app.global::<DiavetitesAllapot>().set_atmenet_fut(false);
            return;
        };
        if allapot.utem(&app, self.modell.masodperc()) {
            let cimkartya = allapot.cimkartya;
            self.atmenet = None;
            if cimkartya {
                self.modell.cimkartya_feluszas_vege();
            }
        }
    }

    fn lepes_idozito(&mut self) {
        let Some(app) = self.app() else { return };
        if !self.modell.nyitva() || !self.modell.lejatszik() {
            return;
        }
        let elozo_kep = app.global::<DiavetitesAllapot>().get_kep();
        match self.modell.leptet_automatikusan() {
            LepesEredmeny::Valtott(_) => {
                self.felulet_szinkronizal(&app, false);
                self.atmenetet_indit(&app, elozo_kep, false);
            }
            LepesEredmeny::ListaVege => self.felulet_szinkronizal(&app, false),
            LepesEredmeny::Leallt => self.kilepes(),
        }
    }

    fn elozo(&mut self) {
        self.leptet(-1)
    }

    fn kovetkezo(&mut self) {
        self.leptet(1)
    }

    fn leptet(&mut self, irany: isize) {
        let Some(app) = self.app() else { return };
        if !self.modell.nyitva() {
            return;
        }
        let elozo_kep = app.global::<DiavetitesAllapot>().get_kep();
        if self.modell.leptet_kezileg(irany).is_some() {
            self.felulet_szinkronizal(&app, false);
            self.atmenetet_indit(&app, elozo_kep, false);
        }
    }

    fn cimkartya_kep(&self, elozo_kep: &Image) -> Image {
        if let Some(pix) = self.modell.aktualis_dia().and_then(|d| {
            self.kepek
                .get(&d.ut)
                .map(|p| forgatott_pixelek(p, d.forgatas))
        }) {
            return kep_slintbe(&cimkartya_szurkitve(&pix));
        }
        if let Some(rgb) = elozo_kep.to_rgb8() {
            let pix = Pixelek {
                szel: rgb.width(),
                mag: rgb.height(),
                rgb: rgb.as_bytes().to_vec(),
            };
            return kep_slintbe(&cimkartya_szurkitve(&pix));
        }
        elozo_kep.clone()
    }

    fn lejatszas_kapcsol(&mut self) {
        let Some(app) = self.app() else { return };
        if !self.modell.nyitva() {
            return;
        }
        let elozo_kep = app.global::<DiavetitesAllapot>().get_kep();
        match self.modell.lejatszas_kapcsol() {
            // A PicasaPy kártyaképe sérült fotónál üres: nincs mit felúsztatni (#441).
            KapcsolasEredmeny::CimkartyaFeluszas
                if self
                    .modell
                    .aktualis_dia()
                    .is_some_and(|d| self.hibas.contains(&d.ut)) =>
            {
                self.modell.cimkartya_feluszas_vege();
                self.felulet_szinkronizal(&app, false);
            }
            KapcsolasEredmeny::CimkartyaFeluszas => {
                let szurke = self.cimkartya_kep(&elozo_kep);
                self.felulet_szinkronizal(&app, false);
                self.atmenetet_indit(&app, szurke, true);
            }
            KapcsolasEredmeny::Folytatva(LepesEredmeny::Valtott(_)) => {
                self.felulet_szinkronizal(&app, false);
                self.atmenetet_indit(&app, elozo_kep, false);
            }
            KapcsolasEredmeny::Folytatva(LepesEredmeny::Leallt) => self.kilepes(),
            KapcsolasEredmeny::Folytatva(LepesEredmeny::ListaVege)
            | KapcsolasEredmeny::AllapotValtozott => self.felulet_szinkronizal(&app, false),
        }
    }

    fn ido_valtozott(&mut self, mp: i32) {
        let Some(app) = self.app() else { return };
        if u8::try_from(mp).is_ok_and(|mp| self.modell.ido_beallit(mp)) {
            self.felulet_szinkronizal(&app, false);
        }
    }

    fn atmenet_valasztva(&mut self, index: i32) {
        let Some(app) = self.app() else { return };
        if usize::try_from(index).is_ok_and(|idx| self.modell.atmenet_valaszt(idx)) {
            self.felulet_szinkronizal(&app, false);
        }
    }

    fn felirat_mod_leptet(&mut self) {
        let Some(app) = self.app() else { return };
        self.modell.felirat_mod_leptet();
        self.felulet_szinkronizal(&app, false);
    }

    fn csillag_kapcsol(&mut self) {
        let Some(app) = self.app() else { return };
        let Some(ut) = self.modell.aktualis_dia().map(|d| d.ut.clone()) else {
            return;
        };
        if let Ok(mut allapot) = self.allapot.try_borrow_mut() {
            allapot.csillag_kapcsol(&ut);
        }
        self.felulet_szinkronizal(&app, false);
    }

    fn forgatas(&mut self, delta: i32) {
        let Some(app) = self.app() else { return };
        if self.modell.forgat_aktualis(delta).is_some() {
            self.aktualis_kep_frissit(&app);
        }
    }

    fn eger_mozdult(&mut self, x: f32, y: f32) {
        let Some(app) = self.app() else { return };
        if !self.modell.nyitva() {
            return;
        }
        let most = ora::most();
        let kuszob_felett = match self.elozo_mozgas {
            Some((rx, ry, t)) if (most - t) <= EGER_RESET_MP => {
                let dx = x - rx;
                let dy = y - ry;
                if dx * dx + dy * dy > EGER_KUSZOB_NEGYZET {
                    self.elozo_mozgas = Some((x, y, most));
                    true
                } else {
                    self.elozo_mozgas = Some((rx, ry, most));
                    false
                }
            }
            _ => {
                self.elozo_mozgas = Some((x, y, most));
                false
            }
        };
        if kuszob_felett || self.modell.vezerlok_latszanak() {
            self.modell.set_vezerlok_latszanak(true);
            let felulet = app.global::<DiavetitesAllapot>();
            felulet.set_vezerlok_latszanak(true);
            if !self.modell.space_szunet_vezerlok() {
                felulet.set_elrejtes_idozito_fut(false);
                felulet.set_elrejtes_idozito_fut(true);
            }
        }
    }

    fn elrejtes_lejart(&mut self) {
        let Some(app) = self.app() else { return };
        if self.modell.space_szunet_vezerlok() {
            return;
        }
        self.modell.set_vezerlok_latszanak(false);
        let felulet = app.global::<DiavetitesAllapot>();
        felulet.set_vezerlok_latszanak(false);
        felulet.set_elrejtes_idozito_fut(false);
    }

    fn elrejtes_ujraindit(&mut self) {
        let Some(app) = self.app() else { return };
        if self.modell.vezerlok_latszanak() && !self.modell.space_szunet_vezerlok() {
            let felulet = app.global::<DiavetitesAllapot>();
            felulet.set_elrejtes_idozito_fut(false);
            felulet.set_elrejtes_idozito_fut(true);
        }
    }

    fn billentyu(&mut self, szoveg: &str, ctrl: bool, _shift: bool, alt: bool) {
        use slint::platform::Key;
        let egy = |k: Key| SharedString::from(k).as_str() == szoveg;
        if egy(Key::Escape) {
            self.kilepes();
        } else if szoveg == " " && !ctrl && !alt {
            self.lejatszas_kapcsol();
        } else if egy(Key::RightArrow) || egy(Key::DownArrow) {
            self.kovetkezo();
        } else if egy(Key::LeftArrow) || egy(Key::UpArrow) {
            self.elozo();
        } else if egy(Key::Pause) && self.modell.lejatszik() {
            self.lejatszas_kapcsol();
        } else if !ctrl && !alt {
            let mut chars = szoveg.chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                if c.is_ascii_digit() {
                    let mp = if c == '0' { 1 } else { (c as u8 - b'0') as i32 };
                    self.ido_valtozott(mp);
                }
            }
        }
    }
}

/// Beköti a diavetítés visszahívásait és ikonjait a főablakba.
fn dia_elem(allapot: &Allapot, grid_id: Option<usize>, ut: PathBuf) -> DiaElem {
    DiaElem {
        grid_id,
        felirat: allapot.felirat_utja(&ut),
        ut,
        forgatas: 0,
    }
}

pub(crate) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    oldalsav: Option<&Rc<RefCell<OldalsavKezelo>>>,
    eredmeny_ki: &Sender<Eredmeny>,
) -> Rc<RefCell<DiavetitesKezelo>> {
    let felulet = app.global::<DiavetitesAllapot>();
    let nevek: Vec<SharedString> = ATMENETEK.iter().map(|(_, nev)| (*nev).into()).collect();
    felulet.set_atmenetek(ModelRc::new(VecModel::from(nevek)));
    felulet.set_bezar_ikon(diavetites_ikonok::bezar_x());
    felulet.set_forgat_balra_ikon(diavetites_ikonok::forgat_balra());
    felulet.set_forgat_jobbra_ikon(diavetites_ikonok::forgat_jobbra());
    felulet.set_elozo_ikon(diavetites_ikonok::elozo());
    felulet.set_lejatszas_ikon(diavetites_ikonok::lejatszas());
    felulet.set_szunet_ikon(diavetites_ikonok::szunet());
    felulet.set_kovetkezo_ikon(diavetites_ikonok::kovetkezo());
    felulet.set_csillag_feher_ikon(diavetites_ikonok::csillag_gomb(false));
    felulet.set_csillag_sarga_ikon(diavetites_ikonok::csillag_gomb(true));
    felulet.set_nyil_le_ikon(diavetites_ikonok::nyil_le());
    felulet.set_nagyito_ikon(kereses_ikonok::nagyito());
    felulet.set_hosszu_kotojel_ikon(diavetites_ikonok::hosszu_kotojel());
    diavetites_kijelzo::bekot(&felulet);

    let kezelo = Rc::new(RefCell::new(DiavetitesKezelo::uj(
        app,
        Rc::clone(allapot),
        oldalsav.map(Rc::clone),
        eredmeny_ki.clone(),
    )));

    macro_rules! kot {
        ($on:ident, $met:ident) => {{
            let k = Rc::clone(&kezelo);
            felulet.$on(move || k.borrow_mut().$met());
        }};
    }
    macro_rules! kot1 {
        ($on:ident, $met:ident) => {{
            let k = Rc::clone(&kezelo);
            felulet.$on(move |ertek| k.borrow_mut().$met(ertek));
        }};
    }
    kot!(on_indits, indits_normal);
    let k = Rc::clone(&kezelo);
    felulet.on_idorend_indits(move |azonosito, nev, volt_teljes| {
        k.borrow_mut()
            .indits_idorendbol(&azonosito, &nev, volt_teljes);
    });
    kot!(on_kilepes, kilepes);
    kot!(on_lejatszas_kapcsol, lejatszas_kapcsol);
    kot!(on_kep_kattintva, lejatszas_kapcsol);
    kot!(on_elozo, elozo);
    kot!(on_kovetkezo, kovetkezo);
    kot1!(on_ido_valtozott, ido_valtozott);
    kot1!(on_atmenet_valasztva, atmenet_valasztva);
    kot!(on_felirat_mod_leptet, felirat_mod_leptet);
    kot!(on_csillag_kapcsol, csillag_kapcsol);
    kot1!(on_forgatas, forgatas);
    let k = Rc::clone(&kezelo);
    felulet.on_eger_mozdult(move |x, y| k.borrow_mut().eger_mozdult(x, y));
    kot!(on_lepes_idozito, lepes_idozito);
    kot!(on_elrejtes_lejart, elrejtes_lejart);
    kot!(on_elrejtes_ujraindit, elrejtes_ujraindit);
    kot!(on_atmenet_utem, atmenet_utem);
    let k = Rc::clone(&kezelo);
    felulet.on_billentyu(move |szoveg, ctrl, shift, alt| {
        k.borrow_mut().billentyu(&szoveg, ctrl, shift, alt);
    });

    kezelo
}

/// A dia mentett feliratblokkjai az ini-ből, háttérszálról (#724).
fn dia_szoveg(ut: &Path) -> SzovegBetoltes {
    use pr_render::lanc::szoveg::{aktiv_ertelmezese, SzovegErtek};
    let mut b = SzovegBetoltes {
        blokkok: Vec::new(),
        aktiv: false,
        hibas: false,
        felirat: String::new(),
    };
    let Some((mappa, nev)) = ut.parent().zip(ut.file_name()) else {
        return b;
    };
    let Ok(dokumentum) = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")) else {
        b.hibas = true;
        return b;
    };
    let Some(szakasz) = dokumentum.section(&nev.to_string_lossy()) else {
        return b;
    };
    match szakasz.get("text").map(SzovegErtek::ertelmez) {
        Some(SzovegErtek::Blokkok(blokkok)) => b.blokkok = blokkok,
        Some(SzovegErtek::Hibas(_)) => b.hibas = true,
        None => {}
    }
    b.aktiv = aktiv_ertelmezese(szakasz.get("textactive"));
    b.felirat = szakasz.get("caption").unwrap_or_default().to_owned();
    b
}

fn blokk_adatok(betoltes: &SzovegBetoltes) -> Vec<SzovegBlokkAdat> {
    if !betoltes.aktiv {
        return Vec::new();
    }
    let szin = |rgb: u32| slint::Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
    betoltes
        .blokkok
        .iter()
        .map(|blokk| SzovegBlokkAdat {
            tartalom: blokk.tartalom.clone().into(),
            betutipus: blokk.rajzolt_betutipus().into(),
            x: blokk.x as f32,
            y: blokk.y as f32,
            meret: (blokk.meret * 360.0) as f32,
            felkover: blokk.felkover(),
            dolt: blokk.dolt(),
            alahuzott: blokk.alahuzott(),
            igazitas: blokk.igazitas() as i32,
            kitolto: szin(blokk.kitolto_argb & 0xff_ffff),
            korvonal: szin(blokk.korvonal_argb & 0xff_ffff),
            csak_korvonal: blokk.elrendezes & 0xff == 1,
        })
        .collect()
}
