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
use crate::munkasok::Eredmeny;
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::{AppWindow, DiavetitesAllapot, IdorendAllapot, MenuAllapot};
use pr_thumbs::belyegkep::Pixelek;

const EGER_KUSZOB_NEGYZET: f32 = 2500.0;
const EGER_RESET_MP: f64 = 0.5;

#[path = "diavetites_iras.rs"]
mod iras;
#[path = "diavetites_kepek.rs"]
mod kepek;

pub(crate) use iras::IrasEredmeny;

/// A diavetítés Slint-vezérlője.
pub(crate) struct DiavetitesKezelo {
    app: slint::Weak<AppWindow>,
    allapot: Rc<RefCell<Allapot>>,
    oldalsav: Option<Rc<RefCell<OldalsavKezelo>>>,
    eredmeny_ki: Sender<Eredmeny>,
    iro: iras::HatterIro,
    modell: DiavetitesModell,
    volt_teljes_kepernyo: bool,
    kepek: HashMap<PathBuf, Pixelek>,
    kep_sorrend: VecDeque<PathBuf>,
    kiadott: KiadottKep,
    /// A folyamatban lévő dekódolások, a kéréskori forgatáskorszakkal.
    kert: HashMap<PathBuf, u64>,
    /// A vetítés sorszáma: a korábbi vetítés későn érkező képe eldobható (#724).
    generacio: u64,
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
            eredmeny_ki: eredmeny_ki.clone(),
            iro: iras::HatterIro::uj(eredmeny_ki),
            modell: DiavetitesModell::uj(),
            volt_teljes_kepernyo: false,
            kepek: HashMap::new(),
            kep_sorrend: VecDeque::new(),
            kiadott: KiadottKep::default(),
            kert: HashMap::new(),
            generacio: 0,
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

    fn indits_normal(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if self.modell.nyitva() {
            return;
        }
        let (diak, kezdo) = self.konyvtari_diak(&app);
        if diak.is_empty() {
            return;
        }
        self.indits_konyvtarbol(&app, diak, kezdo);
    }

    /// A mappafejléc Lejátszás gombja: a rács képei a mappa első látható képétől, játszó
    /// állapotban, címkártya nélkül; a mappa után a következővel folytatódik (PicasaPy
    /// `LightboxFeedGroup.qml` `onPlayRequested`, `MainSlideshow.qml` `photosModel`).
    fn indits_mappabol(&mut self, mappa_ut: &str) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if self.modell.nyitva() || mappa_ut.is_empty() {
            return;
        }
        let (diak, _) = self.konyvtari_diak(&app);
        let mappa = Path::new(mappa_ut);
        let Some(kezdo) = diak.iter().position(|dia| dia.ut.parent() == Some(mappa)) else {
            return;
        };
        self.indits_konyvtarbol(&app, diak, kezdo);
    }

    fn indits_konyvtarbol(&mut self, app: &AppWindow, diak: Vec<DiaElem>, kezdo: usize) {
        self.volt_teljes_kepernyo = app.window().is_fullscreen();
        app.window().set_fullscreen(true);
        if !self.modell.indit(diak, kezdo, false, false, String::new()) {
            app.window().set_fullscreen(self.volt_teljes_kepernyo);
            return;
        }
        self.generacio = self.generacio.wrapping_add(1);
        (self.atmenet, self.elozo_mozgas) = (None, None);
        self.felulet_szinkronizal(app, true);
    }

    fn indits_idorendbol(&mut self, azonosito: &str, nev: &str, volt_teljes_kepernyo: bool) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let diak = self.gyujtemeny_diai(azonosito);
        if diak.is_empty() {
            return;
        }
        self.volt_teljes_kepernyo = volt_teljes_kepernyo;
        app.window().set_fullscreen(true);
        if !self.modell.indit(diak, 0, true, true, nev.to_string()) {
            app.window().set_fullscreen(volt_teljes_kepernyo);
            return;
        }
        self.generacio = self.generacio.wrapping_add(1);
        (self.atmenet, self.elozo_mozgas) = (None, None);
        self.felulet_szinkronizal(&app, true);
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
            allapot.nezo_horgony()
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
                Some(DiaElem {
                    grid_id: Some(id),
                    ut: foto.ut.clone(),
                    felirat: allapot.felirat_utja(&foto.ut),
                    forgatas: 0,
                })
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
                        (!self.rejtett_e(&foto.ut)).then(|| DiaElem {
                            grid_id: Some(id),
                            ut: foto.ut.clone(),
                            felirat: allapot.felirat_utja(&foto.ut),
                            forgatas: 0,
                        })
                    })
                    .collect();
            }
            if let Some(oldalsav) = &self.oldalsav {
                if let Ok(ok) = oldalsav.try_borrow() {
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
                            .map(|foto| DiaElem {
                                grid_id: None,
                                felirat: allapot.felirat_utja(&foto.ut),
                                ut: foto.ut,
                                forgatas: 0,
                            })
                            .collect();
                    }
                }
            }
        } else if let Some(token) = azonosito.strip_prefix("album:") {
            if let Some(oldalsav) = &self.oldalsav {
                if let Ok(ok) = oldalsav.try_borrow() {
                    let latszanak = ok.albumok.rejtettek_latszanak_e();
                    return ok
                        .albumok
                        .albumlista
                        .tagok(token, latszanak)
                        .into_iter()
                        .filter(|ut| !ok.albumok.albumlista.rejtett_idorendben(ut, latszanak))
                        .map(|ut| DiaElem {
                            grid_id: allapot.fotok.iter().position(|f| f.ut == ut),
                            felirat: allapot.felirat_utja(&ut),
                            ut,
                            forgatas: 0,
                        })
                        .collect();
                }
            }
        }
        Vec::new()
    }

    fn kilepes(&mut self) {
        if !self.modell.nyitva() {
            return;
        }
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let idorendbol = self.modell.idorendbol();
        let grid_id = self.modell.aktualis_dia().and_then(|d| d.grid_id);
        self.modell.leallit();
        (self.atmenet, self.elozo_mozgas) = (None, None);
        // a következő indítás a sérült képeket is újra megpróbálja
        self.hibas.clear();
        self.kiadott.torol();
        // szerkesztés után a régi dia ne a gyorstárból jöjjön (#724)
        (self.kepek, self.kep_sorrend, self.kert) = Default::default();
        self.generacio = self.generacio.wrapping_add(1);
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
                    let mar_kiadott = self.allapot.try_borrow().is_ok_and(|allapot| {
                        allapot.nezett == Some(id) || allapot.nezo_horgony() == Some(id)
                    });
                    if !mar_kiadott {
                        crate::nezo_eszkuz::diavetitesbol_kep_megnyitva(&app, id);
                    }
                } else {
                    app.invoke_kep_kattintas(id as i32, false, false);
                }
            }
        }
    }

    /// A dia saját képe; amíg nincs meg, a dia üres. A PicasaPy diavetítése sem mutat helyette
    /// semmit, a rács bélyegképe pedig még a szerkesztés előtti állapotot mutathatná (#724).
    fn dia_kep(&mut self, dia: &DiaElem) -> Option<Image> {
        if let Some(pix) = self.kepek.get(&dia.ut) {
            let keszit = || kep_slintbe(&forgatott_pixelek(pix, dia.forgatas));
            return Some(self.kiadott.kep(&dia.ut, dia.forgatas, keszit));
        }
        self.kepet_ker(&dia.ut);
        None
    }

    /// Megvan-e már a vetített dia képe, vagy kiderült, hogy nem nyitható meg.
    pub(crate) fn aktualis_dia_keszen(&self) -> bool {
        self.modell
            .aktualis_dia()
            .is_none_or(|d| self.kepek.contains_key(&d.ut) || self.hibas.contains(&d.ut))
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
            .and_then(|d| self.allapot.try_borrow().ok().map(|a| a.csillag_e(&d.ut)))
            .unwrap_or(false);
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
        let Some(app) = self.app.upgrade() else {
            return;
        };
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
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if !self.modell.nyitva() || !self.modell.lejatszik() {
            return;
        }
        let elozo_kep = app.global::<DiavetitesAllapot>().get_kep();
        match self.modell.leptet_automatikusan() {
            LepesEredmeny::Valtott(_) => {
                self.felulet_szinkronizal(&app, false);
                self.atmenetet_indit(&app, elozo_kep, false);
            }
            LepesEredmeny::ListaVege => {
                self.felulet_szinkronizal(&app, false);
            }
            LepesEredmeny::Leallt => {
                self.kilepes();
            }
        }
    }

    fn elozo(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if !self.modell.nyitva() {
            return;
        }
        let elozo_kep = app.global::<DiavetitesAllapot>().get_kep();
        if self.modell.leptet_kezileg(-1).is_some() {
            self.felulet_szinkronizal(&app, false);
            self.atmenetet_indit(&app, elozo_kep, false);
        }
    }

    fn kovetkezo(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if !self.modell.nyitva() {
            return;
        }
        let elozo_kep = app.global::<DiavetitesAllapot>().get_kep();
        if self.modell.leptet_kezileg(1).is_some() {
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
        let Some(app) = self.app.upgrade() else {
            return;
        };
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
            KapcsolasEredmeny::Folytatva(LepesEredmeny::Leallt) => {
                self.kilepes();
            }
            KapcsolasEredmeny::Folytatva(LepesEredmeny::ListaVege)
            | KapcsolasEredmeny::AllapotValtozott => {
                self.felulet_szinkronizal(&app, false);
            }
        }
    }

    fn ido_valtozott(&mut self, mp: i32) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let Ok(mp_u8) = u8::try_from(mp) else {
            return;
        };
        if self.modell.ido_beallit(mp_u8) {
            self.felulet_szinkronizal(&app, false);
        }
    }

    fn atmenet_valasztva(&mut self, index: i32) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let Ok(idx) = usize::try_from(index) else {
            return;
        };
        if self.modell.atmenet_valaszt(idx) {
            self.felulet_szinkronizal(&app, false);
        }
    }

    fn felirat_mod_leptet(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        self.modell.felirat_mod_leptet();
        self.felulet_szinkronizal(&app, false);
    }

    fn csillag_kapcsol(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let Some(ut) = self.modell.aktualis_dia().map(|d| d.ut.clone()) else {
            return;
        };
        let lemez = self.csillag_most(&ut);
        self.csillag_atvaltas(&ut);
        match self.iro.kuld(iras::IrasKeres::Csillag { ut: ut.clone() }) {
            Ok(()) => self.iro.csillag_indul(&ut, lemez),
            Err(hiba) => {
                app.global::<crate::HibasavAllapot>()
                    .set_szoveg(hiba.into());
                self.csillag_atvaltas(&ut);
            }
        }
        self.felulet_szinkronizal(&app, false);
    }

    fn forgatas(&mut self, delta: i32) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if self.modell.forgat_aktualis(delta).is_none() {
            return;
        }
        let Some(ut) = self.modell.aktualis_dia().map(|d| d.ut.clone()) else {
            return;
        };
        let generacio = self.generacio;
        let keres = iras::IrasKeres::Forgatas {
            ut: ut.clone(),
            delta,
            generacio,
        };
        if let Err(hiba) = self.iro.kuld(keres) {
            app.global::<crate::HibasavAllapot>()
                .set_szoveg(hiba.into());
            self.modell.forgat_ut(&ut, -delta);
        }
        self.aktualis_kep_frissit(&app);
    }

    fn eger_mozdult(&mut self, x: f32, y: f32) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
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
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if self.modell.space_szunet_vezerlok() {
            return;
        }
        self.modell.set_vezerlok_latszanak(false);
        let felulet = app.global::<DiavetitesAllapot>();
        felulet.set_vezerlok_latszanak(false);
        felulet.set_elrejtes_idozito_fut(false);
    }

    fn elrejtes_ujraindit(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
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
        } else if szoveg == " " {
            if !ctrl && !alt {
                self.lejatszas_kapcsol();
            }
        } else if egy(Key::RightArrow) || egy(Key::DownArrow) {
            self.kovetkezo();
        } else if egy(Key::LeftArrow) || egy(Key::UpArrow) {
            self.elozo();
        } else if egy(Key::Pause) {
            if self.modell.lejatszik() {
                self.lejatszas_kapcsol();
            }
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

    let k = Rc::clone(&kezelo);
    felulet.on_indits(move || k.borrow_mut().indits_normal());

    let k = Rc::clone(&kezelo);
    felulet.on_mappa_indits(move |mappa_ut| k.borrow_mut().indits_mappabol(&mappa_ut));

    let k = Rc::clone(&kezelo);
    felulet.on_idorend_indits(move |azonosito, nev, volt_teljes| {
        k.borrow_mut()
            .indits_idorendbol(&azonosito, &nev, volt_teljes);
    });

    let k = Rc::clone(&kezelo);
    felulet.on_kilepes(move || k.borrow_mut().kilepes());

    let k = Rc::clone(&kezelo);
    felulet.on_lejatszas_kapcsol(move || k.borrow_mut().lejatszas_kapcsol());

    let k = Rc::clone(&kezelo);
    felulet.on_kep_kattintva(move || k.borrow_mut().lejatszas_kapcsol());

    let k = Rc::clone(&kezelo);
    felulet.on_elozo(move || k.borrow_mut().elozo());

    let k = Rc::clone(&kezelo);
    felulet.on_kovetkezo(move || k.borrow_mut().kovetkezo());

    let k = Rc::clone(&kezelo);
    felulet.on_ido_valtozott(move |mp| k.borrow_mut().ido_valtozott(mp));

    let k = Rc::clone(&kezelo);
    felulet.on_atmenet_valasztva(move |idx| k.borrow_mut().atmenet_valasztva(idx));

    let k = Rc::clone(&kezelo);
    felulet.on_felirat_mod_leptet(move || k.borrow_mut().felirat_mod_leptet());

    let k = Rc::clone(&kezelo);
    felulet.on_csillag_kapcsol(move || k.borrow_mut().csillag_kapcsol());

    let k = Rc::clone(&kezelo);
    felulet.on_forgatas(move |delta| k.borrow_mut().forgatas(delta));

    let k = Rc::clone(&kezelo);
    felulet.on_eger_mozdult(move |x, y| k.borrow_mut().eger_mozdult(x, y));

    let k = Rc::clone(&kezelo);
    felulet.on_lepes_idozito(move || k.borrow_mut().lepes_idozito());

    let k = Rc::clone(&kezelo);
    felulet.on_elrejtes_lejart(move || k.borrow_mut().elrejtes_lejart());

    let k = Rc::clone(&kezelo);
    felulet.on_elrejtes_ujraindit(move || k.borrow_mut().elrejtes_ujraindit());

    let k = Rc::clone(&kezelo);
    felulet.on_atmenet_utem(move || k.borrow_mut().atmenet_utem());

    let k = Rc::clone(&kezelo);
    let gyenge = app.as_weak();
    felulet.on_billentyu(move |szoveg, ctrl, shift, alt| {
        // a két tükröző billentyű vetítés alatt is él, mint a PicasaPy-ban: a menüsor oldja fel
        let tukrozo = matches!(szoveg.to_ascii_lowercase().as_str(), "h" | "v");
        if ctrl && shift && !alt && tukrozo {
            if let Some(app) = gyenge.upgrade() {
                app.global::<MenuAllapot>()
                    .invoke_billentyu(szoveg, ctrl, shift, alt, false);
            }
            return;
        }
        k.borrow_mut().billentyu(&szoveg, ctrl, shift, alt);
    });

    kezelo
}
