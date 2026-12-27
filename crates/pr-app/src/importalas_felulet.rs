//! Az importálás panel felületi vezérlője (#629): a modell (`importalas.rs`), a háttérszálak
//! (`importalas_felulet_munkas.rs`) és a `Slint` felület (`ui/importalas.slint`) összekötése.
//!
//! Semmilyen lemez- vagy dekódolási művelet nem fut a felület szálán.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use slint::{ComponentHandle, Image};

use crate::beallitas_tar::BeallitasIro;
use crate::felulet_generalt::ImportalasAllapot;
use crate::importalas::{
    Elnevezes, Forras, ImportMod, ImportPanel, ImportParancs, Keres, MasolasUtan, Meghajto,
};
use crate::importalas_felulet_beallitas::{
    format_sebesseg, mai_datum_szoveg, ImportBeallitasok, MediaSzuro,
};
use crate::importalas_felulet_eszkozok::{
    rendszer_meghajtok, rendszer_tobb_fajl_valaszto, MappaValaszto, MeghajtoFelderito,
    TobbFajlValaszto,
};
#[cfg(not(test))]
use crate::importalas_felulet_munkas::vegrehajt_importot_megszakithato;
use crate::importalas_felulet_munkas::{
    beolvas_forrast, dekodol_kep_dobozba, konyvtar_fajlok_meretbol, rendszermappak_alap,
    szabad_bajt, BeolvasasiEredmeny, ImportMasolando, ImportMunkaEsemeny, ImportVarakozas,
    ImportVegrehajtasiKerelem,
};
#[cfg(test)]
use crate::importalas_felulet_munkas::{vegrehajt_importot_horoggal, MasolasReszHorog};
use crate::picasa_atvetel_felulet::konyvtarvalaszto;
use crate::racsmodell::Allapot;
use crate::AppWindow;

use super::oldalsav_felulet::OldalsavKezelo;

#[path = "importalas_felulet_tukrozes.rs"]
mod tukrozes;
use super::racs_felulet::FeluletiEsemeny;

#[path = "importalas_felulet_kezelok.rs"]
pub(super) mod kezelok;
#[path = "importalas_felulet_munkasor.rs"]
mod munkasor;
pub(crate) use kezelok::{bezarasi_keres, bezarast_visszatart, kilepest_visszatart};

#[cfg(test)]
#[path = "importalas_felulet_billentyu_tesztek.rs"]
mod billentyu_tesztek;
#[cfg(test)]
#[path = "importalas_felulet_lelet_tesztek.rs"]
mod lelet_tesztek;
#[cfg(test)]
#[path = "importalas_felulet_tesztek.rs"]
mod tesztek;
#[cfg(test)]
#[path = "importalas_777_tesztek.rs"]
mod tesztek_777;
#[cfg(test)]
#[path = "importalas_felulet_zaro_tesztek.rs"]
mod zaro_tesztek;

const BELYEG_DOBOZ: u32 = 144;
const NAGY_KEP_DOBOZ: u32 = 800;
/// Ennyi bélyegkép dekódolása futhat egyszerre.
const BELYEG_SZALAK: usize = 3;
/// A törlés megerősítésének címe a PicasaPy paneljén (`ImportSourceDialog.qml` `removeConfirm`).
const MEGEROSITES_CIME: &str = "Importálás forrásból";

/// Amit a felhasználó a panel megnyitása óta maga választott: ezeket a háttérből később megérkező
/// mentett beállítás nem írja felül.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Erintett {
    pub(super) cel: bool,
    pub(super) elnevezes: bool,
    pub(super) masolas_utan: bool,
    pub(super) kizaras: bool,
    pub(super) meret: bool,
}

#[derive(Clone)]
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
    pub(super) szuro: MediaSzuro,
    pub(super) erintett: Erintett,
    pub(super) meghajtok: Vec<Meghajto>,
    pub(super) datum_mappak: HashMap<String, String>,
    pub(super) torlendo_fajlok: Vec<PathBuf>,
    pub(super) belyegek_alap: HashMap<String, image::RgbImage>,
    pub(super) belyegek: HashMap<String, Image>,
    pub(super) elozo_belyegek: HashMap<String, Image>,
    pub(super) nagy_kep_alap: Option<(String, image::RgbImage)>,
    pub(super) nagy_kep_kerve: Option<String>,
    pub(super) nagy_kep_ut: Option<(String, u8)>,
    pub(super) nagy_kep: Option<Image>,
    pub(super) importalt_gyokerek: Vec<PathBuf>,
    pub(super) import_varakozas: ImportVarakozas,
    pub(super) import_megszakit: Option<Arc<AtomicBool>>,
    pub(super) bezaras_import_utan: bool,
    pub(super) bezaras_utan_kilep: bool,
    pub(super) fuggo_parancs: Option<ImportParancs>,
    pub(super) beolvasas_fut: bool,
    pub(super) importalas_fut: bool,
    pub(super) beolvasas_gen: u64,
    pub(super) dekod_gen: u64,
    belyeg_sor: munkasor::Munkasor,
    nagy_kep_sor: munkasor::Munkasor,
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
    #[cfg(test)]
    pub(super) masolas_resz_horog: Option<MasolasReszHorog>,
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
        let forras_mappa_valaszto: MappaValaszto = Arc::new(konyvtarvalaszto);
        let cel_mappa_valaszto: MappaValaszto = Arc::new(konyvtarvalaszto);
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
            szuro: MediaSzuro::KepekEsFilmek,
            erintett: Erintett::default(),
            meghajtok: Vec::new(),
            datum_mappak: HashMap::new(),
            torlendo_fajlok: Vec::new(),
            belyegek_alap: HashMap::new(),
            belyegek: HashMap::new(),
            elozo_belyegek: HashMap::new(),
            nagy_kep_alap: None,
            nagy_kep_kerve: None,
            nagy_kep_ut: None,
            nagy_kep: None,
            importalt_gyokerek: Vec::new(),
            import_varakozas: ImportVarakozas::default(),
            import_megszakit: None,
            bezaras_import_utan: false,
            bezaras_utan_kilep: false,
            fuggo_parancs: None,
            beolvasas_fut: false,
            importalas_fut: false,
            beolvasas_gen: 0,
            dekod_gen: 0,
            belyeg_sor: munkasor::Munkasor::uj(BELYEG_SZALAK),
            nagy_kep_sor: munkasor::Munkasor::uj(1),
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
            #[cfg(test)]
            masolas_resz_horog: None,
        }))
    }

    /// Az induló beolvasás főgyökere: a célmappa figyelése ehhez a képtárhoz íródik.
    pub(crate) fn gyokeret_beallit(&self, gyoker: &Path) { self.belso.borrow_mut().gyoker = gyoker.to_path_buf(); }
    pub(crate) fn importalt_gyokerek(&self, uj: Option<Vec<PathBuf>>) -> Vec<PathBuf> {
        let mut belso = self.belso.borrow_mut();
        if let Some(uj) = uj {
            belso.importalt_gyokerek = uj;
        }
        belso.importalt_gyokerek.clone()
    }
    pub(crate) fn kilepo_varakozas(&self) -> ImportVarakozas { self.belso.borrow().import_varakozas.clone() }

    pub(crate) fn utem(&self, app: &AppWindow) {
        let mut valtozott = false;
        let kilep = {
            let mut b = self.belso.borrow_mut();
            while let Ok(esemeny) = b.be.try_recv() {
                valtozott = true;
                b.esemenyt_kezel(esemeny);
            }
            if valtozott {
                b.tukroz(app);
            }
            let kilep = b.bezaras_utan_kilep;
            b.bezaras_utan_kilep = false;
            kilep
        };
        if kilep {
            app.global::<ImportalasAllapot>().set_nyitva(false);
            app.window()
                .dispatch_event(slint::platform::WindowEvent::CloseRequested);
            app.global::<ImportalasAllapot>().invoke_foablak_kilepes();
        }
    }

    #[cfg(test)]
    pub(crate) fn ures(
        allapot: &Rc<RefCell<Allapot>>,
        oldalsav: &Rc<RefCell<OldalsavKezelo>>,
        felulet_ki: &Sender<FeluletiEsemeny>,
    ) -> Self {
        Self {
            belso: Self::belso_letrehoz(
                PathBuf::new(),
                None,
                None,
                Rc::clone(allapot),
                Rc::clone(oldalsav),
                felulet_ki.clone(),
            ),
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
    pub(crate) fn teszthez_irot_beallit(&self, iro: &Rc<BeallitasIro>) {
        self.belso.borrow_mut().iro = Some(Rc::clone(iro));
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
            b.celt_valaszt(cel_ut);
        }
        b.forrast_valaszt(forras);
        b.tukroz(app);
    }

    #[cfg(test)]
    pub(crate) fn teszthez_beallitas_betoltve(&self) -> bool {
        self.belso.borrow().beallitas_betoltve
    }

    #[cfg(test)]
    pub(crate) fn teszthez_celt_beallit(&self, app: &AppWindow, cel: &str) {
        let mut b = self.belso.borrow_mut();
        b.celt_valaszt(cel);
        b.tukroz(app);
    }

    #[cfg(test)]
    pub(crate) fn teszthez_masolas_horgot_beallit(&self, horog: Option<MasolasReszHorog>) {
        self.belso.borrow_mut().masolas_resz_horog = horog;
    }

    #[cfg(test)]
    pub(crate) fn teszthez_valasztasok(&self) -> (Elnevezes, MasolasUtan) {
        let b = self.belso.borrow();
        (b.elnevezes, b.masolas_utan)
    }

    /// A Beállítások ablakból érkező új alapértelmezett célmappa és másodpéldány-szűrés alkalmazása (#874).
    pub(crate) fn beallitasok_frissitese(
        &self,
        app: &AppWindow,
        alap_cel: &str,
        auto_kizaras: bool,
    ) {
        let mut b = self.belso.borrow_mut();
        b.beallitas.alap_cel = alap_cel.to_owned();
        b.beallitas.auto_kizaras = auto_kizaras;
        if !b.erintett.cel {
            b.cel_beallit(alap_cel);
        }
        let uj_elonezet = b.panel.elonezet().with_auto_kizaras(auto_kizaras);
        let cel = b.cel.clone();
        b.panel = if matches!(b.panel.forras(), Forras::Nincs) {
            ImportPanel::uj(auto_kizaras)
                .with_elnevezes(b.elnevezes)
                .with_masolas_utan(b.masolas_utan)
                .with_cel(&cel)
                .with_mappanev(&b.kezi_mappanev)
        } else {
            b.panel.with_elonezet(uj_elonezet)
        };
        b.tukroz(app);
    }
}

impl ImportalasBelso {
    pub(super) fn cel_beallit(&mut self, cel: &str) {
        self.cel = cel.to_owned();
        self.panel = self.panel.with_cel(cel);
    }

    /// A felhasználó maga választott célt (tallózás, korábbi célmappa).
    pub(super) fn celt_valaszt(&mut self, cel: &str) {
        self.erintett.cel = true;
        self.cel_beallit(cel);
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
        // nyitott panelnél csak a meghajtólista frissül (PicasaPy `open()`), a beírt értékek maradnak
        if app.global::<ImportalasAllapot>().get_nyitva() {
            self.meghajtok_frissitese();
            return;
        }
        app.global::<ImportalasAllapot>().set_nyitva(true);
        self.beallitas_betoltve = false;
        // Megnyitáskor a cél az alapértelmezett helyre áll vissza (PicasaPy `open()`); a tárolt
        // érték a háttérből érkezik, addig az utoljára ismert látszik.
        self.erintett = Erintett::default();
        let alap_cel = self.beallitas.alap_cel.clone();
        self.cel_beallit(&alap_cel);
        let ki = self.ki.clone();
        let gyorstar = self.gyorstar.clone();
        let felderito = Arc::clone(&self.meghajto_felderito);
        let ismert_meghajtok = self.meghajtok.clone();
        std::thread::spawn(move || {
            let rendszermappak = rendszermappak_alap();
            let beallitas = gyorstar
                .as_deref()
                .map(|g| ImportBeallitasok::beolvas(g, &rendszermappak))
                .unwrap_or_default();
            // A meghajtók felderítése másodpercekig tarthat: a beállítások nem várnak rá, különben
            // a későn érkező mentett értékek felülírnák, amit a felhasználó közben választott.
            let _ = ki.send(ImportMunkaEsemeny::BeallitasBetoltve {
                beallitas,
                meghajtok: ismert_meghajtok,
            });
            let _ = ki.send(ImportMunkaEsemeny::MeghajtokFrissitve {
                meghajtok: felderito(),
            });
        });
        self.tukroz(app);
    }

    fn meghajtok_frissitese(&self) {
        let (ki, felderito) = (self.ki.clone(), Arc::clone(&self.meghajto_felderito));
        std::thread::spawn(move || {
            let meghajtok = felderito();
            let _ = ki.send(ImportMunkaEsemeny::MeghajtokFrissitve { meghajtok });
        });
    }

    pub(super) fn forrast_valaszt(&mut self, forras: Forras) {
        // a nyitott megerősítés az előző forrás fájljaira szólt: az új forrásra nem fogadható el
        self.fuggo_parancs = None;
        self.belyegek_alap.clear();
        self.belyegek.clear();
        self.elozo_belyegek.clear();
        self.nagy_kep_alap = None;
        self.nagy_kep_kerve = None;
        self.nagy_kep_ut = None;
        self.nagy_kep = None;
        self.datum_mappak.clear();
        self.torlendo_fajlok.clear();
        self.hiba_szoveg.clear();
        // az előző importálás eredménysora nem maradhat az új forrás mellett (PicasaPy)
        self.utolso_masolt = -1;
        self.utolso_hibas = -1;

        self.panel = self.panel.with_forras(forras.clone());
        self.beolvasas_fut = !matches!(forras, Forras::Nincs);
        if self.beolvasas_fut {
            self.indit_beolvasast();
        }
    }

    pub(super) fn indit_beolvasast(&mut self) {
        self.beolvasas_gen = self.beolvasas_gen.wrapping_add(1);
        self.dekod_gen = self.dekod_gen.wrapping_add(1);
        self.belyeg_sor.urit();
        self.nagy_kep_sor.urit();
        let gen = self.beolvasas_gen;
        let forras = self.panel.forras().clone();
        if matches!(forras, Forras::Nincs) {
            return;
        }
        self.beolvasas_fut = true;
        self.hiba_szoveg.clear();

        let szuro = self.szuro;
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
            let konyvtar_meretek = konyvtar_fajlok_meretbol(&betoltott_utak, gyorstar.as_deref());
            let eredmeny = beolvas_forrast(&forras, szuro, eltolas, &konyvtar_meretek);
            let _ = ki.send(ImportMunkaEsemeny::BeolvasasKesz {
                generacio: gen,
                eredmeny,
            });
        });
    }

    pub(super) fn indit_import_parancsot(&mut self, parancs: ImportParancs) {
        self.beallitas.ment_valasztasokat(
            parancs.elnevezes(),
            parancs.masolas_utan(),
            self.iro.as_ref(),
        );
        self.beallitas.jegyez_celt(parancs.cel(), self.iro.as_ref());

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
            szabad_hely: szabad_bajt,
        };
        let ki = self.ki.clone();
        let or = self.import_varakozas.feliratkozik();
        let megszakit = Arc::new(AtomicBool::new(false));
        self.import_megszakit = Some(Arc::clone(&megszakit));
        #[cfg(test)]
        let horog = self.masolas_resz_horog.clone();
        std::thread::spawn(move || {
            let _or = or;
            #[cfg(not(test))]
            vegrehajt_importot_megszakithato(&kerelem, &ki, &megszakit);
            #[cfg(test)]
            vegrehajt_importot_horoggal(&kerelem, &ki, &megszakit, horog.as_deref());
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
                allapot.set_megerosites_cim(MEGEROSITES_CIME.into());
                let uzenet = crate::programnev::felirat(&kerdes.uzenet.magyar);
                allapot.set_megerosites_uzenet(uzenet.into());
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
                // Amit a felhasználó a betöltés alatt maga választott, azt a későn érkező mentett
                // érték nem írja felül.
                let mut beallitas = beallitas;
                if self.erintett.kizaras {
                    beallitas.auto_kizaras = self.panel.elonezet().auto_kizaras();
                }
                if self.erintett.meret {
                    beallitas.atmeretezes_hatar = self.beallitas.atmeretezes_hatar;
                }
                if !self.erintett.cel {
                    self.cel.clone_from(&beallitas.alap_cel);
                }
                if !self.erintett.elnevezes {
                    self.elnevezes = beallitas.elnevezes;
                }
                if !self.erintett.masolas_utan {
                    self.masolas_utan = beallitas.masolas_utan;
                }
                let auto_kizaras = beallitas.auto_kizaras;
                self.beallitas = beallitas;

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
            }
            ImportMunkaEsemeny::BeolvasasKesz {
                generacio,
                eredmeny,
            } => {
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
                        // a forrás csak sikeres beolvasás után kerül a korábbi források közé
                        // (PicasaPy `_apply_scan`), a hibás mappa nem
                        let forras_ut = match self.panel.forras() {
                            Forras::Mappa(ut) | Forras::Elozmeny(ut) => Some(ut.clone()),
                            meghajto @ Forras::Meghajto(_) => meghajto.utvonal_szoveg(),
                            _ => None,
                        };
                        if let Some(ut) = forras_ut {
                            self.beallitas.jegyez_forrast(&ut, self.iro.as_ref());
                        }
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
                szel,
                mag,
                rgb,
            } => self.belyeg_erkezett(generacio, utvonal, szel, mag, rgb),
            ImportMunkaEsemeny::NagyKepDekodolva {
                generacio,
                utvonal,
                szel,
                mag,
                rgb,
            } => self.nagy_kep_erkezett(generacio, utvonal, szel, mag, rgb),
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
                        "{kesz} / {osszes} importálva, {}/mp",
                        format_sebesseg(bajt_per_mp)
                    )
                } else {
                    format!("{kesz} / {osszes} importálva")
                };
            }
            ImportMunkaEsemeny::ImportKesz {
                generacio,
                cel_gyoker,
                masolt,
                hibas,
                hiba_reszletek,
                gyoker_frissitve,
            } => {
                if generacio != self.import_gen {
                    return;
                }
                self.importalas_fut = false;
                self.import_megszakit = None;
                self.panel = self.panel.with_folyamatban(false);
                self.utolso_masolt = masolt as i32;
                self.utolso_hibas = hibas as i32;
                if !hiba_reszletek.is_empty() {
                    self.hiba_szoveg = hiba_reszletek.join("\n");
                }
                if masolt > 0 && !self.importalt_gyokerek.contains(&cel_gyoker) {
                    self.importalt_gyokerek.push(cel_gyoker);
                }
                if gyoker_frissitve {
                    if let Some(ref gyorstar) = self.gyorstar {
                        let _ = self.felulet_ki.send(FeluletiEsemeny::ImportUtaniUjratoltes(
                            gyorstar.clone(),
                            self.importalt_gyokerek.clone(),
                        ));
                    }
                }
                let volt_keres = self.bezaras_import_utan;
                self.bezaras_import_utan = false;
                if volt_keres && masolt > 0 && hibas == 0 {
                    self.bezaras_utan_kilep = true;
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
                    self.celt_valaszt(&sz);
                }
                Ok(None) => {}
                Err(hiba) => self.hiba_szoveg = hiba,
            },
        }
    }
}
