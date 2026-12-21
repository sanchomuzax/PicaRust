//! Az importálás panel felületi vezérlője (#629): a modell (`importalas.rs`), a háttérszálak
//! (`importalas_felulet_munkas.rs`) és a `Slint` felület (`ui/importalas.slint`) összekötése.
//!
//! Semmilyen lemez- vagy dekódolási művelet nem fut a felület szálán.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use slint::{ComponentHandle, Image, ModelRc, Rgb8Pixel, SharedPixelBuffer, SharedString, VecModel};

use crate::beallitas_tar::BeallitasIro;
use crate::importalas::{
    Elnevezes, Forras, ForrasLista, ImportMod, ImportPanel, ImportParancs, Keres, MasolasUtan,
    Meghajto,
};
use crate::importalas_felulet_beallitas::{format_sebesseg, mai_datum_szoveg, ImportBeallitasok};
use crate::importalas_felulet_eszkozok::{
    rendszer_meghajtok, rendszer_tobb_fajl_valaszto, MappaValaszto, MeghajtoFelderito,
    TobbFajlValaszto,
};
use crate::importalas_felulet_munkas::{
    beolvas_forrast, dekodol_kep_dobozba, konyvtar_fajlok_meretbol, rendszermappak_alap,
    vegrehajt_importot, BeolvasasiEredmeny, ImportMasolando, ImportMunkaEsemeny,
    ImportVegrehajtasiKerelem,
};
use crate::felulet_generalt::{ImportElonezetElem, ImportalasAllapot};
use crate::picasa_atvetel_felulet::konyvtarvalaszto;
use crate::racsmodell::Allapot;
use crate::AppWindow;

use super::oldalsav_felulet::OldalsavKezelo;
use super::racs_felulet::FeluletiEsemeny;

#[path = "importalas_felulet_kezelok.rs"]
mod kezelok;

const BELYEG_DOBOZ: u32 = 144;
const NAGY_KEP_DOBOZ: u32 = 800;

pub(crate) struct ImportalasKezelo {
    belso: Rc<RefCell<ImportalasBelso>>,
}

pub(super) struct ImportalasBelso {
    pub(super) gyoker: PathBuf,
    pub(super) gyorstar: Option<PathBuf>,
    pub(super) iro: Option<Rc<BeallitasIro>>,
    pub(super) allapot: Rc<RefCell<Allapot>>,
    pub(super) oldalsav: Rc<RefCell<OldalsavKezelo>>,
    pub(super) felulet_ki: Sender<FeluletiEsemeny>,
    pub(super) ki: Sender<ImportMunkaEsemeny>,
    pub(super) be: Receiver<ImportMunkaEsemeny>,
    pub(super) panel: ImportPanel,
    pub(super) cel: String,
    pub(super) elnevezes: Elnevezes,
    pub(super) kezi_mappanev: String,
    pub(super) masolas_utan: MasolasUtan,
    pub(super) beallitas: ImportBeallitasok,
    pub(super) meghajtok: Vec<Meghajto>,
    pub(super) forras_lista: ForrasLista,
    pub(super) datum_mappak: HashMap<String, String>,
    pub(super) torlendo_fajlok: Vec<PathBuf>,
    pub(super) belyegek: HashMap<String, Image>,
    pub(super) nagy_kep_ut: Option<(String, u8)>,
    pub(super) nagy_kep: Option<Image>,
    pub(super) fuggo_parancs: Option<ImportParancs>,
    pub(super) beolvasas_fut: bool,
    pub(super) importalas_fut: bool,
    pub(super) beolvasas_gen: u64,
    pub(super) dekod_gen: u64,
    pub(super) import_gen: u64,
    pub(super) kesz_db: usize,
    pub(super) osszes_db: usize,
    pub(super) haladas_szoveg: String,
    pub(super) utolso_masolt: i32,
    pub(super) utolso_hibas: i32,
    pub(super) hiba_szoveg: String,
    pub(super) beallitas_betoltve: bool,
    pub(super) forras_mappa_valaszto: MappaValaszto,
    pub(super) forras_fajl_valaszto: TobbFajlValaszto,
    pub(super) cel_mappa_valaszto: MappaValaszto,
    pub(super) meghajto_felderito: MeghajtoFelderito,
}

impl ImportalasKezelo {
    pub(crate) fn uj(
        app: &AppWindow,
        gyoker: PathBuf,
        gyorstar: Option<PathBuf>,
        iro: Option<Rc<BeallitasIro>>,
        allapot: Rc<RefCell<Allapot>>,
        oldalsav: Rc<RefCell<OldalsavKezelo>>,
        felulet_ki: Sender<FeluletiEsemeny>,
    ) -> Self {
        let belso = Self::belso_letrehoz(gyoker, gyorstar, iro, allapot, oldalsav, felulet_ki);
        kezelok::bekot_visszahivasokat(app, &belso);
        Self { belso }
    }

    fn belso_letrehoz(
        gyoker: PathBuf,
        gyorstar: Option<PathBuf>,
        iro: Option<Rc<BeallitasIro>>,
        allapot: Rc<RefCell<Allapot>>,
        oldalsav: Rc<RefCell<OldalsavKezelo>>,
        felulet_ki: Sender<FeluletiEsemeny>,
    ) -> Rc<RefCell<ImportalasBelso>> {
        let (ki, be) = mpsc::channel();
        let forras_mappa_valaszto: MappaValaszto = Arc::new(|cim| konyvtarvalaszto("", cim));
        let cel_mappa_valaszto: MappaValaszto = Arc::new(|cim| konyvtarvalaszto("", cim));
        let forras_fajl_valaszto: TobbFajlValaszto = Arc::new(rendszer_tobb_fajl_valaszto);
        let meghajto_felderito: MeghajtoFelderito = Arc::new(rendszer_meghajtok);

        Rc::new(RefCell::new(ImportalasBelso {
            gyoker,
            gyorstar,
            iro,
            allapot,
            oldalsav,
            felulet_ki,
            ki,
            be,
            panel: ImportPanel::uj(true),
            cel: String::new(),
            elnevezes: Elnevezes::default(),
            kezi_mappanev: String::new(),
            masolas_utan: MasolasUtan::default(),
            beallitas: ImportBeallitasok::default(),
            meghajtok: Vec::new(),
            forras_lista: ForrasLista::uj(&[], &[], &[]),
            datum_mappak: HashMap::new(),
            torlendo_fajlok: Vec::new(),
            belyegek: HashMap::new(),
            nagy_kep_ut: None,
            nagy_kep: None,
            fuggo_parancs: None,
            beolvasas_fut: false,
            importalas_fut: false,
            beolvasas_gen: 0,
            dekod_gen: 0,
            import_gen: 0,
            kesz_db: 0,
            osszes_db: 0,
            haladas_szoveg: String::new(),
            utolso_masolt: -1,
            utolso_hibas: -1,
            hiba_szoveg: String::new(),
            beallitas_betoltve: false,
            forras_mappa_valaszto,
            forras_fajl_valaszto,
            cel_mappa_valaszto,
            meghajto_felderito,
        }))
    }

    pub(crate) fn utem(&self, app: &AppWindow) {
        let mut valtozott = false;
        loop {
            let esemeny = match self.belso.borrow().be.try_recv() {
                Ok(e) => e,
                Err(_) => break,
            };
            valtozott = true;
            let mut b = self.belso.borrow_mut();
            b.esemenyt_kezel(esemeny);
        }
        if valtozott {
            self.belso.borrow().tukroz(app);
        }
    }

    #[cfg(test)]
    pub(crate) fn ures(
        allapot: Rc<RefCell<Allapot>>,
        oldalsav: Rc<RefCell<OldalsavKezelo>>,
        felulet_ki: Sender<FeluletiEsemeny>,
    ) -> Self {
        Self {
            belso: Self::belso_letrehoz(PathBuf::new(), None, None, allapot, oldalsav, felulet_ki),
        }
    }

    #[cfg(test)]
    pub(crate) fn teszthez_beallit(
        &self,
        gyoker: PathBuf,
        gyorstar: Option<PathBuf>,
        forras_mappa_valaszto: Option<MappaValaszto>,
        forras_fajl_valaszto: Option<TobbFajlValaszto>,
        cel_mappa_valaszto: Option<MappaValaszto>,
        meghajto_felderito: Option<MeghajtoFelderito>,
    ) {
        let mut b = self.belso.borrow_mut();
        b.gyoker = gyoker;
        b.gyorstar = gyorstar;
        if let Some(v) = forras_mappa_valaszto {
            b.forras_mappa_valaszto = v;
        }
        if let Some(v) = forras_fajl_valaszto {
            b.forras_fajl_valaszto = v;
        }
        if let Some(v) = cel_mappa_valaszto {
            b.cel_mappa_valaszto = v;
        }
        if let Some(v) = meghajto_felderito {
            b.meghajto_felderito = v;
        }
    }

    #[cfg(test)]
    pub(crate) fn teszthez_forrast_beallit(
        &self,
        app: &AppWindow,
        forras: Forras,
        cel: Option<&str>,
    ) {
        let mut b = self.belso.borrow_mut();
        if let Some(cel_ut) = cel {
            b.cel_beallit(cel_ut);
        }
        b.forrast_valaszt(forras);
        b.tukroz(app);
    }

    #[cfg(test)]
    pub(crate) fn teszthez_celt_beallit(&self, app: &AppWindow, cel: &str) {
        let mut b = self.belso.borrow_mut();
        b.cel_beallit(cel);
        b.tukroz(app);
    }
}

impl ImportalasBelso {
    pub(super) fn cel_beallit(&mut self, cel: &str) {
        self.cel = cel.to_owned();
        self.panel = self.panel.with_cel(cel);
    }

    pub(super) fn elnevezes_beallit(&mut self, elnevezes: Elnevezes) {
        self.elnevezes = elnevezes;
        self.panel = self.panel.with_elnevezes(elnevezes);
    }

    pub(super) fn mappanev_beallit(&mut self, mappanev: &str) {
        self.kezi_mappanev = mappanev.to_owned();
        self.panel = self.panel.with_mappanev(mappanev);
    }

    pub(super) fn masolas_utan_beallit(&mut self, masolas_utan: MasolasUtan) {
        self.masolas_utan = masolas_utan;
        self.panel = self.panel.with_masolas_utan(masolas_utan);
    }

    pub(super) fn nyitas(&mut self, app: &AppWindow) {
        app.global::<ImportalasAllapot>().set_nyitva(true);
        self.beallitas_betoltve = false;
        let ki = self.ki.clone();
        let gyorstar = self.gyorstar.clone();
        let felderito = Arc::clone(&self.meghajto_felderito);
        std::thread::spawn(move || {
            let rendszermappak = rendszermappak_alap();
            let beallitas = gyorstar
                .as_deref()
                .map(|g| ImportBeallitasok::beolvas(g, &rendszermappak))
                .unwrap_or_default();
            let meghajtok = felderito();
            let _ = ki.send(ImportMunkaEsemeny::BeallitasBetoltve {
                beallitas,
                meghajtok,
            });
        });
        self.tukroz(app);
    }

    pub(super) fn meghajtok_frissitese(&self) {
        let ki = self.ki.clone();
        let felderito = Arc::clone(&self.meghajto_felderito);
        std::thread::spawn(move || {
            let meghajtok = felderito();
            let _ = ki.send(ImportMunkaEsemeny::MeghajtokFrissitve { meghajtok });
        });
    }

    pub(super) fn forrast_valaszt(&mut self, forras: Forras) {
        self.belyegek.clear();
        self.nagy_kep_ut = None;
        self.nagy_kep = None;
        self.datum_mappak.clear();
        self.torlendo_fajlok.clear();
        self.hiba_szoveg.clear();

        if matches!(forras, Forras::Mappa(_) | Forras::Elozmeny(_)) {
            if let Some(ut) = forras.utvonal_szoveg() {
                self.beallitas.jegyez_forrast(&ut, self.iro.as_ref());
            }
        }
        self.panel = self.panel.with_forras(forras.clone());
        self.beolvasas_fut = !matches!(forras, Forras::Nincs);
        if self.beolvasas_fut {
            self.indit_beolvasast();
        }
    }

    pub(super) fn indit_beolvasast(&mut self) {
        self.beolvasas_gen = self.beolvasas_gen.wrapping_add(1);
        self.dekod_gen = self.dekod_gen.wrapping_add(1);
        let gen = self.beolvasas_gen;
        let forras = self.panel.forras().clone();
        if matches!(forras, Forras::Nincs) {
            return;
        }
        self.beolvasas_fut = true;
        self.hiba_szoveg.clear();

        let szuro = self.beallitas.szuro;
        let eltolas = self.oldalsav.borrow().albumok.albumlista.helyi_eltolas_mp();
        let betoltott_utak: Vec<PathBuf> = self
            .allapot
            .borrow()
            .fotok
            .iter()
            .map(|f| f.ut.clone())
            .collect();
        let gyorstar = self.gyorstar.clone();
        let ki = self.ki.clone();

        std::thread::spawn(move || {
            let konyvtar_meretek =
                konyvtar_fajlok_meretbol(&betoltott_utak, gyorstar.as_deref());
            let eredmeny = beolvas_forrast(&forras, szuro, eltolas, &konyvtar_meretek);
            let _ = ki.send(ImportMunkaEsemeny::BeolvasasKesz {
                generacio: gen,
                eredmeny,
            });
        });
    }

    pub(super) fn belyeg_dekodolast_indit(&mut self, ut: String, forgatas: u8) {
        let kulcs = format!("{ut}@{}", forgatas % 4);
        if self.belyegek.contains_key(&kulcs) {
            return;
        }
        let gen = self.dekod_gen;
        let ki = self.ki.clone();
        std::thread::spawn(move || {
            if let Some((szel, mag, rgb)) =
                dekodol_kep_dobozba(Path::new(&ut), BELYEG_DOBOZ, forgatas)
            {
                let _ = ki.send(ImportMunkaEsemeny::BelyegDekodolva {
                    generacio: gen,
                    utvonal: ut,
                    forgatas,
                    szel,
                    mag,
                    rgb,
                });
            }
        });
    }

    pub(super) fn nagy_kep_dekodolast_indit(&mut self) {
        let Some(kep) = self.panel.elonezet().aktualis() else {
            self.nagy_kep_ut = None;
            self.nagy_kep = None;
            return;
        };
        let ut = kep.utvonal().to_owned();
        let forgatas = kep.forgatas();
        if self.nagy_kep_ut.as_ref() == Some(&(ut.clone(), forgatas)) && self.nagy_kep.is_some() {
            return;
        }
        self.nagy_kep_ut = Some((ut.clone(), forgatas));
        self.nagy_kep = None;
        let gen = self.dekod_gen;
        let ki = self.ki.clone();
        std::thread::spawn(move || {
            if let Some((szel, mag, rgb)) =
                dekodol_kep_dobozba(Path::new(&ut), NAGY_KEP_DOBOZ, forgatas)
            {
                let _ = ki.send(ImportMunkaEsemeny::NagyKepDekodolva {
                    generacio: gen,
                    utvonal: ut,
                    forgatas,
                    szel,
                    mag,
                    rgb,
                });
            }
        });
    }

    pub(super) fn indit_import_parancsot(&mut self, parancs: ImportParancs) {
        self.beallitas.ment_valasztasokat(
            parancs.elnevezes(),
            parancs.masolas_utan(),
            self.iro.as_ref(),
        );
        self.beallitas
            .jegyez_celt(parancs.cel(), self.iro.as_ref());

        self.import_gen = self.import_gen.wrapping_add(1);
        let gen = self.import_gen;
        let mai_datum =
            mai_datum_szoveg(self.oldalsav.borrow().albumok.albumlista.helyi_eltolas_mp());
        let tetelek: Vec<ImportMasolando> = parancs
            .tetelek()
            .iter()
            .map(|t| ImportMasolando {
                forras: PathBuf::from(t.utvonal()),
                datum_mappa: self
                    .datum_mappak
                    .get(t.utvonal())
                    .cloned()
                    .unwrap_or_else(|| "Ismeretlen dátum".to_owned()),
                forgatas: t.forgatas(),
                csillagos: t.csillag(),
            })
            .collect();

        self.importalas_fut = true;
        self.panel = self.panel.with_folyamatban(true);
        self.kesz_db = 0;
        self.osszes_db = tetelek.len();
        self.haladas_szoveg = format!("0 / {} importálva", self.osszes_db);
        self.hiba_szoveg.clear();

        let kerelem = ImportVegrehajtasiKerelem {
            generacio: gen,
            fo_gyoker: self.gyoker.clone(),
            gyorstar: self.gyorstar.clone(),
            cel_gyoker: PathBuf::from(parancs.cel()),
            elnevezes: parancs.elnevezes(),
            kezi_mappanev: parancs.mappanev().to_owned(),
            mai_datum,
            atmeretezes_hatar: self.beallitas.atmeretezes_hatar,
            masolas_utan: parancs.masolas_utan(),
            forras_torolheto: self.panel.torolheto_forras(),
            tetelek,
            torlendo_fajlok: self.torlendo_fajlok.clone(),
        };
        let ki = self.ki.clone();
        std::thread::spawn(move || {
            vegrehajt_importot(&kerelem, &ki);
        });
    }

    pub(super) fn megerosites_mutat(&mut self, mod_: ImportMod, app: &AppWindow) {
        let allapot = app.global::<ImportalasAllapot>();
        match self.panel.keres(mod_) {
            Keres::Tiltott => {}
            Keres::Indul(parancs) => {
                self.fuggo_parancs = None;
                self.indit_import_parancsot(parancs);
            }
            Keres::Kerdez { kerdes, parancs } => {
                self.fuggo_parancs = Some(parancs);
                allapot.set_megerosites_cim(kerdes.cim.magyar.into());
                allapot.set_megerosites_uzenet(kerdes.uzenet.magyar.into());
                allapot.set_megerosites_igen(kerdes.igen.magyar.into());
                allapot.set_megerosites_nyitva(true);
            }
        }
    }

    fn esemenyt_kezel(&mut self, esemeny: ImportMunkaEsemeny) {
        match esemeny {
            ImportMunkaEsemeny::BeallitasBetoltve {
                beallitas,
                meghajtok,
            } => {
                self.beallitas_betoltve = true;
                self.meghajtok = meghajtok;
                self.forras_lista = ForrasLista::uj(&self.meghajtok, &[], &[]);
                let auto_kizaras = beallitas.auto_kizaras;
                let alap_cel = beallitas.alap_cel.clone();
                let elnevezes = beallitas.elnevezes;
                let masolas_utan = beallitas.masolas_utan;
                self.beallitas = beallitas;

                if self.cel.is_empty() && !alap_cel.is_empty() {
                    self.cel = alap_cel;
                }
                self.elnevezes = elnevezes;
                self.masolas_utan = masolas_utan;

                let uj_elonezet = self.panel.elonezet().with_auto_kizaras(auto_kizaras);
                let mut uj = if matches!(self.panel.forras(), Forras::Nincs) {
                    ImportPanel::uj(auto_kizaras)
                } else {
                    self.panel.with_elonezet(uj_elonezet)
                };
                uj = uj
                    .with_elnevezes(self.elnevezes)
                    .with_masolas_utan(self.masolas_utan)
                    .with_cel(&self.cel)
                    .with_mappanev(&self.kezi_mappanev);
                self.panel = uj;
                if matches!(self.panel.forras(), Forras::Nincs) {
                    self.beolvasas_fut = false;
                }
            }
            ImportMunkaEsemeny::MeghajtokFrissitve { meghajtok } => {
                self.meghajtok = meghajtok;
                self.forras_lista = ForrasLista::uj(&self.meghajtok, &[], &[]);
            }
            ImportMunkaEsemeny::BeolvasasKesz { generacio, eredmeny } => {
                if generacio != self.beolvasas_gen {
                    return;
                }
                self.beolvasas_fut = false;
                match eredmeny {
                    Ok(BeolvasasiEredmeny {
                        tetelek,
                        idegen,
                        torlendo_fajlok,
                    }) => {
                        let jeloltek = BeolvasasiEredmeny {
                            tetelek: tetelek.clone(),
                            idegen,
                            torlendo_fajlok: Vec::new(),
                        }
                        .jeloltek();
                        self.datum_mappak = tetelek
                            .iter()
                            .map(|t| {
                                (
                                    t.utvonal.to_string_lossy().into_owned(),
                                    t.datum_mappa.clone(),
                                )
                            })
                            .collect();
                        self.torlendo_fajlok = torlendo_fajlok;
                        self.panel = self.panel.with_beolvasas(&jeloltek, idegen);
                        let utak: Vec<String> = self
                            .panel
                            .elonezet()
                            .kepek()
                            .iter()
                            .map(|k| k.utvonal().to_owned())
                            .collect();
                        for ut in utak {
                            self.belyeg_dekodolast_indit(ut, 0);
                        }
                        self.nagy_kep_dekodolast_indit();
                    }
                    Err(hiba) => {
                        self.hiba_szoveg = hiba.clone();
                        self.panel = self.panel.with_beolvasasi_hiba(&hiba);
                    }
                }
            }
            ImportMunkaEsemeny::BelyegDekodolva {
                generacio,
                utvonal,
                forgatas,
                szel,
                mag,
                rgb,
            } => {
                if generacio == self.dekod_gen {
                    if let Some(kep) = rgb_bol_kep(szel, mag, &rgb) {
                        self.belyegek
                            .insert(format!("{utvonal}@{}", forgatas % 4), kep);
                    }
                }
            }
            ImportMunkaEsemeny::NagyKepDekodolva {
                generacio,
                utvonal,
                forgatas,
                szel,
                mag,
                rgb,
            } => {
                if generacio == self.dekod_gen
                    && self.nagy_kep_ut.as_ref() == Some(&(utvonal, forgatas))
                {
                    self.nagy_kep = rgb_bol_kep(szel, mag, &rgb);
                }
            }
            ImportMunkaEsemeny::ImportHalad {
                generacio,
                kesz,
                osszes,
                bajt_per_mp,
            } => {
                if generacio != self.import_gen {
                    return;
                }
                self.kesz_db = kesz;
                self.osszes_db = osszes;
                self.haladas_szoveg = if bajt_per_mp > 0.0 {
                    format!(
                        "{kesz} / {osszes} importálva ({}/mp)",
                        format_sebesseg(bajt_per_mp)
                    )
                } else {
                    format!("{kesz} / {osszes} importálva")
                };
            }
            ImportMunkaEsemeny::ImportKesz {
                generacio,
                masolt,
                hibas,
                hiba_reszletek,
                gyoker_frissitve,
            } => {
                if generacio != self.import_gen {
                    return;
                }
                self.importalas_fut = false;
                self.panel = self.panel.with_folyamatban(false);
                self.utolso_masolt = masolt as i32;
                self.utolso_hibas = hibas as i32;
                if !hiba_reszletek.is_empty() {
                    self.hiba_szoveg = hiba_reszletek.join("\n");
                }
                if gyoker_frissitve {
                    if let Some(ref gyorstar) = self.gyorstar {
                        let _ = self
                            .felulet_ki
                            .send(FeluletiEsemeny::PicasaMappakUjratoltese(gyorstar.clone()));
                    }
                }
            }
            ImportMunkaEsemeny::TallozottForrasMappa(eredmeny) => match eredmeny {
                Ok(Some(ut)) => {
                    self.forrast_valaszt(Forras::Mappa(ut.to_string_lossy().into_owned()));
                }
                Ok(None) => {}
                Err(hiba) => self.hiba_szoveg = hiba,
            },
            ImportMunkaEsemeny::TallozottForrasFajlok(eredmeny) => match eredmeny {
                Ok(utak) if !utak.is_empty() => {
                    let lista: Vec<String> = utak
                        .into_iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect();
                    self.forrast_valaszt(Forras::Fajlok(lista));
                }
                Ok(_) => {}
                Err(hiba) => self.hiba_szoveg = hiba,
            },
            ImportMunkaEsemeny::TallozottCelMappa(eredmeny) => match eredmeny {
                Ok(Some(ut)) => {
                    let sz = ut.to_string_lossy().into_owned();
                    self.cel_beallit(&sz);
                }
                Ok(None) => {}
                Err(hiba) => self.hiba_szoveg = hiba,
            },
        }
    }

    pub(super) fn tukroz(&self, app: &AppWindow) {
        let allapot = app.global::<ImportalasAllapot>();
        let van_forras = !matches!(self.panel.forras(), Forras::Nincs);
        allapot.set_van_forras(van_forras);
        let forras_szoveg = match self.panel.forras() {
            Forras::Nincs => "Egyik sem".to_owned(),
            Forras::Mappa(u) | Forras::Elozmeny(u) => u.clone(),
            f => f
                .utvonal_szoveg()
                .or_else(|| f.felirat_magyar())
                .unwrap_or_else(|| "Egyik sem".to_owned()),
        };
        allapot.set_forras_utvonal(forras_szoveg.into());
        allapot.set_forras_torolheto(self.panel.torolheto_forras());

        let elozmeny_forras: Vec<SharedString> = self
            .beallitas
            .elozmeny_forrasok
            .iter()
            .map(SharedString::from)
            .collect();
        allapot.set_elozmeny_forrasok(ModelRc::new(VecModel::from(elozmeny_forras)));

        let meghajto_feliratok: Vec<SharedString> = self
            .meghajtok
            .iter()
            .filter_map(|m| Forras::Meghajto(m.clone()).felirat_magyar())
            .map(SharedString::from)
            .collect();
        allapot.set_meghajto_feliratok(ModelRc::new(VecModel::from(meghajto_feliratok)));

        allapot.set_szuro_index(self.beallitas.szuro.indexre());
        allapot.set_masodpeldany_kizarva(self.panel.elonezet().auto_kizaras());
        let kepek = self.panel.elonezet().kepek();
        let masodpeldany_db = kepek.iter().filter(|k| k.masodpeldany()).count();
        let bevont_db = kepek.iter().filter(|k| !k.kizart()).count();
        allapot.set_masodpeldany_db(masodpeldany_db as i32);
        allapot.set_beolvasas_fut(self.beolvasas_fut);
        allapot.set_talalt_db(kepek.len() as i32);
        allapot.set_bevont_db(bevont_db as i32);
        allapot.set_kijelolt_db(self.panel.elonezet().kijelolt_darab() as i32);

        let gombok = self.panel.gombok();
        allapot.set_kijelolt_bevont_db(gombok.kijelolt_darab as i32);
        allapot.set_all_engedelyezett(gombok.import_all);
        allapot.set_selected_engedelyezett(gombok.import_selected);

        let hiba_szoveg = self.panel.hiba().unwrap_or(self.hiba_szoveg.as_str());
        allapot.set_van_hiba(!hiba_szoveg.is_empty());
        allapot.set_hiba_szoveg(hiba_szoveg.into());

        let elemek: Vec<ImportElonezetElem> = kepek
            .iter()
            .map(|k| {
                let kulcs = format!("{}@{}", k.utvonal(), k.forgatas() % 4);
                let belyeg = self.belyegek.get(&kulcs).cloned();
                ImportElonezetElem {
                    utvonal: k.utvonal().into(),
                    van_belyeg: belyeg.is_some(),
                    belyeg: belyeg.unwrap_or_default(),
                    masodpeldany: k.masodpeldany(),
                    kizart: k.kizart(),
                    kijelolt: k.kijelolt(),
                    forgatas: i32::from(k.forgatas()),
                    csillagos: k.csillag(),
                }
            })
            .collect();
        allapot.set_kepek(ModelRc::new(VecModel::from(elemek)));

        let aktualis_index = self.panel.elonezet().aktualis_sorszam();
        allapot.set_aktualis_index(aktualis_index as i32);
        if let Some(aktualis) = self.panel.elonezet().aktualis() {
            let kulcs = format!("{}@{}", aktualis.utvonal(), aktualis.forgatas() % 4);
            let nagy = self
                .nagy_kep
                .as_ref()
                .filter(|_| {
                    self.nagy_kep_ut
                        .as_ref()
                        .is_some_and(|(u, f)| u == aktualis.utvonal() && *f == aktualis.forgatas())
                })
                .or_else(|| self.belyegek.get(&kulcs))
                .cloned();
            allapot.set_van_nagy_kep(nagy.is_some());
            allapot.set_nagy_kep(nagy.unwrap_or_default());
            allapot.set_nagy_forgatas(i32::from(aktualis.forgatas()));
            allapot.set_nagy_csillagos(aktualis.csillag());
            allapot.set_nagy_kizart(aktualis.kizart());
            allapot.set_nagy_utvonal(aktualis.utvonal().into());
        } else {
            allapot.set_van_nagy_kep(false);
            allapot.set_nagy_kep(Image::default());
            allapot.set_nagy_forgatas(0);
            allapot.set_nagy_csillagos(false);
            allapot.set_nagy_kizart(false);
            allapot.set_nagy_utvonal("".into());
        }

        let cel_szoveg = if self.cel.is_empty() {
            "Egyik sem".to_owned()
        } else {
            self.cel.clone()
        };
        allapot.set_cel_utvonal(cel_szoveg.into());

        let cel_lista: Vec<SharedString> = self
            .beallitas
            .cel_lista()
            .into_iter()
            .map(SharedString::from)
            .collect();
        allapot.set_elozmeny_celok(ModelRc::new(VecModel::from(cel_lista)));
        allapot.set_meret_index(self.beallitas.meret_index());

        let mod_index = match self.elnevezes {
            Elnevezes::Kezi => 0,
            Elnevezes::Datum => 1,
            Elnevezes::Ma => 2,
        };
        allapot.set_elnevezes_mod(mod_index);
        allapot.set_kezi_mappanev(self.kezi_mappanev.as_str().into());
        let mai = mai_datum_szoveg(self.oldalsav.borrow().albumok.albumlista.helyi_eltolas_mp());
        allapot.set_mai_datum_cimke(format!("{mai} (ma)").into());
        allapot.set_tipp_szoveg(self.panel.tipp().magyar().into());

        let utan_index = match self.panel.ervenyes_masolas_utan() {
            MasolasUtan::Marad => 0,
            MasolasUtan::MasoltTorlese => 1,
            MasolasUtan::MindTorlese => 2,
        };
        allapot.set_masolas_utan(utan_index);

        allapot.set_importalas_fut(self.importalas_fut);
        allapot.set_kesz_db(self.kesz_db as i32);
        allapot.set_osszes_db(self.osszes_db as i32);
        allapot.set_haladas_szoveg(self.haladas_szoveg.as_str().into());
        allapot.set_utolso_masolt(self.utolso_masolt);
        allapot.set_utolso_hibas(self.utolso_hibas);

        if self.fuggo_parancs.is_none() {
            allapot.set_megerosites_nyitva(false);
        }
    }
}

fn rgb_bol_kep(szel: u32, mag: u32, rgb: &[u8]) -> Option<Image> {
    let mut puffer = SharedPixelBuffer::<Rgb8Pixel>::new(szel, mag);
    let cel = puffer.make_mut_bytes();
    if cel.len() != rgb.len() {
        return None;
    }
    cel.copy_from_slice(rgb);
    Some(Image::from_rgb8(puffer))
}
