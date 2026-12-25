//! A Duplikátum-kereső Slint-felülete és háttérszál-kezelése (#630, PicasaPy
//! `app/dedup_controller.py` és `DedupDialog.qml`).
//!
//! A felület szála itt sem nyúl a lemezhez: a fájlméret-, SHA-256-, dHash-számítás, a kép-
//! dekódolás, az áthelyezés és a kukába törlés is külön háttérszálon fut.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use slint::{ComponentHandle, Image, ModelRc, SharedString, VecModel};

use crate::duplikatum::{HasonloCsoport, KeresesFazis, PontosCsoport};
use crate::felulet::konyvtar_valtozas::KizarasSzuro;
use crate::felulet_generalt::{DuplikatumAllapot, DuplikatumCsoport};
use crate::kijeloles::Kijeloles;
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::tipusok::Foto;
use crate::AppWindow;

#[path = "duplikatum_hatter.rs"]
mod hatter;
#[path = "duplikatum_nev.rs"]
mod nev;
#[path = "duplikatum_sorok.rs"]
mod sorok;
#[path = "duplikatum_torles.rs"]
mod torles;
#[cfg(test)]
use hatter::keres_hatterszalon;
use hatter::{
    belyegkepek_adagokban, keres_hatterszalon_szurovel, muvelet_hatterszalon, vedett_belyegek,
    vedett_kereses, vedett_muvelet, HatokorCel, HatterUzenet, KepAdat, MuveletMunka,
};
pub(crate) use hatter::{mappak_csereje, FrissMappa};
use nev::RovidNevek;
use sorok::kijeloles_felirata;

/// A PicasaPy figyelmeztetése kettőnél kevesebb kijelölt képnél (`DedupDialog.qml`).
const KEVES_KIJELOLT: &str = "Jelölj ki legalább két képet a rácsban, vagy válassz másik hatókört.";

/// A PicasaPy hibaüzenete kiválasztott mappa nélkül (`dedup_controller.py`, `scanFolder`).
const NINCS_MAPPA: &str = "Válassz mappát, amelyben duplikátumokat keresünk.";

struct CsoportAllapot {
    /// Hasonló csoportnál a legnagyobb távolság, bájtra azonosnál `None`.
    tavolsag: Option<u32>,
    kivalasztott: usize,
    utak: Vec<PathBuf>,
}

#[derive(Clone)]
struct MuveletKerelem {
    megtartando: PathBuf,
    torlendok: Vec<PathBuf>,
    kukaba: bool,
    gyorstar: Option<PathBuf>,
}

impl MuveletKerelem {
    /// Igaz, ha a kérés ugyanannak a csoportnak szól: a dupla kattintás második fele.
    fn ugyanaz_a_csoport(&self, utak: &[PathBuf]) -> bool {
        utak.len() == self.torlendok.len() + 1
            && utak
                .iter()
                .all(|ut| *ut == self.megtartando || self.torlendok.contains(ut))
    }
}

impl CsoportAllapot {
    /// A csoport felirata a mostani darabszámmal; részleges feloldás után is a látható képeket számolja.
    fn cim(&self) -> String {
        let darab = self.utak.len();
        match self.tavolsag {
            None => format!("Pontos duplikátumok ({darab} kép)"),
            Some(tavolsag) => format!("Hasonló képek ({darab}, távolság: {tavolsag})"),
        }
    }
}

/// A párbeszéd visszahívásai; a főablak ütemében dolgozzuk fel őket.
pub(crate) enum DuplikatumEsemeny {
    Nyitas,
    Hatokor(i32),
    Kereses,
    Megse,
    Megtartando(i32, i32),
    Mappaba(i32),
    Kukaba(i32),
    Bezaras,
}

/// A Duplikátum-kereső párbeszéd állapota a főablak ütemezőjében.
pub(crate) struct DuplikatumKezelo {
    generacio: u64,
    keres_folyamatban: bool,
    muvelet_folyamatban: bool,
    futo_muvelet: Option<MuveletKerelem>,
    varakozo_muveletek: VecDeque<MuveletKerelem>,
    megszakit: Option<Arc<AtomicBool>>,
    belyeg_megszakit: Option<Arc<AtomicBool>>,
    gyorstar: Option<PathBuf>,
    kulcsok: HashMap<PathBuf, (i128, u64)>,
    esemeny_be: Receiver<DuplikatumEsemeny>,
    hatter_ki: Sender<HatterUzenet>,
    hatter_be: Receiver<HatterUzenet>,
    csoportok: Vec<CsoportAllapot>,
    /// A felület csoportok listája helyben frissül: a modell cseréje a sorok görgetését is
    /// visszaugrana az elejére.
    slint_csoportok: Rc<VecModel<DuplikatumCsoport>>,
    belyegek: HashMap<PathBuf, Image>,
    /// A futó keresés alatt feloldott képek: a keresés még láthatta őket, az eredményéből
    /// kimaradnak.
    kereses_alatt_feloldott: HashSet<PathBuf>,
    rovid_nevek: RovidNevek,
    /// A feloldás által érintett mappák, amíg a főablak át nem veszi őket.
    frissek: Vec<FrissMappa>,
    /// A Lomtár nélküli meghajtón várakozó végleges törlés válasza.
    vegleges_torles_valasz: Rc<RefCell<Option<Sender<bool>>>>,
    #[cfg(test)]
    teszt_kuka: Option<PathBuf>,
}

impl DuplikatumKezelo {
    /// A párbeszéd állapota; a visszahívásait is ez köti be.
    pub(crate) fn uj(app: &AppWindow) -> Self {
        let (esemeny_ki, esemeny_be) = mpsc::channel();
        let vegleges_torles_valasz = Rc::new(RefCell::new(None));
        bekot(app, &esemeny_ki, &vegleges_torles_valasz);
        let (hatter_ki, hatter_be) = mpsc::channel();
        let slint_csoportok = Rc::new(VecModel::default());
        app.global::<DuplikatumAllapot>()
            .set_csoportok(ModelRc::from(Rc::clone(&slint_csoportok)));
        Self {
            generacio: 0,
            keres_folyamatban: false,
            muvelet_folyamatban: false,
            futo_muvelet: None,
            varakozo_muveletek: VecDeque::new(),
            megszakit: None,
            belyeg_megszakit: None,
            gyorstar: None,
            kulcsok: HashMap::new(),
            esemeny_be,
            hatter_ki,
            hatter_be,
            csoportok: Vec::new(),
            slint_csoportok,
            belyegek: HashMap::new(),
            kereses_alatt_feloldott: HashSet::new(),
            rovid_nevek: RovidNevek::default(),
            frissek: Vec::new(),
            vegleges_torles_valasz,
            #[cfg(test)]
            teszt_kuka: None,
        }
    }

    pub(crate) fn kovetkezo_esemeny(&self) -> Option<DuplikatumEsemeny> {
        self.esemeny_be.try_recv().ok()
    }
}

#[cfg(test)]
impl DuplikatumKezelo {
    pub(crate) fn teszt_kuka_beallit(&mut self, kuka: Option<PathBuf>) {
        self.teszt_kuka = kuka;
    }
}

/// A Slint `DuplikatumAllapot` visszahívásainak bekötése a párbeszéd eseménysorába.
fn bekot(
    app: &AppWindow,
    esemeny_ki: &Sender<DuplikatumEsemeny>,
    vegleges_torles_valasz: &Rc<RefCell<Option<Sender<bool>>>>,
) {
    let g = app.global::<DuplikatumAllapot>();
    let ki = esemeny_ki.clone();
    g.on_nyitas_kerve(move || {
        let _ = ki.send(DuplikatumEsemeny::Nyitas);
    });
    let ki = esemeny_ki.clone();
    g.on_hatokor_valtozott(move |idx| {
        let _ = ki.send(DuplikatumEsemeny::Hatokor(idx));
    });
    let ki = esemeny_ki.clone();
    g.on_kereses_kerve(move || {
        let _ = ki.send(DuplikatumEsemeny::Kereses);
    });
    let ki = esemeny_ki.clone();
    g.on_megse_kerve(move || {
        let _ = ki.send(DuplikatumEsemeny::Megse);
    });
    let ki = esemeny_ki.clone();
    g.on_megtartando_kivalasztva(move |csoport, tag| {
        let _ = ki.send(DuplikatumEsemeny::Megtartando(csoport, tag));
    });
    let ki = esemeny_ki.clone();
    g.on_duplikatumok_mappaba_kerve(move |csoport| {
        let _ = ki.send(DuplikatumEsemeny::Mappaba(csoport));
    });
    let ki = esemeny_ki.clone();
    g.on_lomtari_torles_kerve(move |csoport| {
        let _ = ki.send(DuplikatumEsemeny::Kukaba(csoport));
    });
    torles::bekot(app, vegleges_torles_valasz);
    let ki = esemeny_ki.clone();
    g.on_bezaras_kerve(move || {
        let _ = ki.send(DuplikatumEsemeny::Bezaras);
    });
}

impl DuplikatumKezelo {
    /// A főablak időzítőjében átveszi a háttérszálról érkező haladás- és eredményüzeneteket.
    pub(crate) fn utem(&mut self, app: &AppWindow) {
        while let Ok(uzenet) = self.hatter_be.try_recv() {
            match uzenet {
                HatterUzenet::Haladas {
                    generacio,
                    fazis,
                    kesz,
                    osszes,
                } => {
                    if generacio != self.generacio || !self.keres_folyamatban {
                        continue;
                    }
                    let g = app.global::<DuplikatumAllapot>();
                    g.set_haladas_szoveg(haladas_felirat(fazis, kesz, osszes).into());
                    let arany = if osszes == 0 {
                        0.0
                    } else {
                        (kesz as f32 / osszes as f32).clamp(0.0, 1.0)
                    };
                    g.set_haladas_arany(arany);
                }
                HatterUzenet::KeresesKesz {
                    generacio,
                    pontos,
                    hasonlo,
                    megszakitva,
                    hiba,
                    belyegek,
                } => {
                    if generacio != self.generacio {
                        continue;
                    }
                    self.keres_folyamatban = false;
                    self.megszakit = None;
                    let kozben_feloldott = std::mem::take(&mut self.kereses_alatt_feloldott);
                    let g = app.global::<DuplikatumAllapot>();
                    g.set_keres_folyamatban(false);
                    g.set_haladas_szoveg(SharedString::default());
                    g.set_haladas_arany(0.0);

                    if let Some(szoveg) = hiba {
                        g.set_hiba_szoveg(szoveg.into());
                        self.hianyzo_belyegek_inditasa();
                        continue;
                    }
                    if megszakitva {
                        self.hianyzo_belyegek_inditasa();
                        continue;
                    }

                    self.belyegek = belyegek
                        .into_iter()
                        .map(|(ut, px)| (ut, kep_slintbe(&px)))
                        .collect();
                    // a meglévő fájlokra a háttérszál szűrt; itt csak a memória dönt
                    self.csoportok = csoportok_osszeallitasa(pontos, hasonlo);
                    if !kozben_feloldott.is_empty() {
                        self.feloldottak_kivetele(&kozben_feloldott);
                    }
                    self.slint_csoportok_frissit(app);
                    break;
                }
                HatterUzenet::Belyegek {
                    generacio,
                    belyegek,
                } => {
                    if generacio != self.generacio {
                        continue;
                    }
                    let ujak: HashMap<PathBuf, Image> = belyegek
                        .into_iter()
                        .map(|(ut, px)| (ut, kep_slintbe(&px)))
                        .collect();
                    self.belyegek_beirasa(app, &ujak);
                    self.belyegek.extend(ujak);
                }
                HatterUzenet::VeglegesTorlesKerdes { valasz } => {
                    if self.vegleges_torles_valasz.borrow().is_some() {
                        let _ = valasz.send(false);
                    } else {
                        *self.vegleges_torles_valasz.borrow_mut() = Some(valasz);
                    }
                }
                HatterUzenet::MuveletKesz {
                    feloldott,
                    hibak,
                    frissek,
                } => {
                    // a lemez már megváltozott: ez az ablak állapotától függetlenül érvényes
                    self.muvelet_folyamatban = false;
                    self.futo_muvelet = None;
                    self.frissek
                        .retain(|(ut, _)| !frissek.iter().any(|(uj, _)| uj == ut));
                    self.frissek.extend(frissek);
                    if !feloldott.is_empty() {
                        self.feloldottak_kivetele(&feloldott);
                        self.slint_csoportok_frissit(app);
                        // a futó keresés még a feloldás előtti állapotot láthatta
                        if self.keres_folyamatban {
                            self.kereses_alatt_feloldott
                                .extend(feloldott.iter().cloned());
                        }
                    }
                    // a hiba közben indított új keresés alatt is kiíródik, ahogy a PicasaPy
                    // `operationFailed` jelzése
                    if let Some(utolso_hiba) = hibak.last() {
                        app.global::<DuplikatumAllapot>()
                            .set_hiba_szoveg(utolso_hiba.clone().into());
                    }
                    let mut eltunt = None;
                    self.varakozo_muveletek.retain_mut(|kerelem| {
                        kerelem.torlendok.retain(|ut| !feloldott.contains(ut));
                        if feloldott.contains(&kerelem.megtartando) {
                            eltunt = Some(kerelem.megtartando.clone());
                            return false;
                        }
                        !kerelem.torlendok.is_empty()
                    });
                    // a most lezárult művelet saját hibája fontosabb
                    if let Some(ut) = eltunt.filter(|_| hibak.is_empty()) {
                        app.global::<DuplikatumAllapot>().set_hiba_szoveg(
                            format!(
                                "A megtartandó fájl nem található, a csoport változatlan maradt: {}",
                                ut.display()
                            )
                            .into(),
                        );
                    }
                    if let Some(kerelem) = self.varakozo_muveletek.pop_front() {
                        self.muvelet_szal_inditasa(app, kerelem);
                    }
                }
            }
        }
        torles::kerdes_mutat(app, &self.vegleges_torles_valasz);
    }

    fn hianyzo_belyegek_inditasa(&mut self) {
        let utak: Vec<PathBuf> = self
            .csoportok
            .iter()
            .flat_map(|c| &c.utak)
            .filter(|ut| !self.belyegek.contains_key(*ut))
            .cloned()
            .collect();
        if utak.is_empty() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.belyeg_megszakit = Some(Arc::clone(&stop));
        let (generacio, kuldo) = (self.generacio, self.hatter_ki.clone());
        let (gyorstar, kulcsok) = (self.gyorstar.clone(), self.kulcsok.clone());
        let _ = thread::spawn(move || {
            vedett_belyegek(|| {
                belyegkepek_adagokban(
                    &utak,
                    &kulcsok,
                    gyorstar.as_deref(),
                    || stop.load(Ordering::Relaxed),
                    |belyegek| {
                        let _ = kuldo.send(HatterUzenet::Belyegek {
                            generacio,
                            belyegek,
                        });
                    },
                );
            });
        });
    }

    /// A feloldás óta még át nem vett mappák.
    pub(crate) fn frissek_atvetele(&mut self) -> Vec<FrissMappa> {
        std::mem::take(&mut self.frissek)
    }

    /// A párbeszéd megnyitása az aktuális kijelölés számával.
    pub(crate) fn nyitas(&mut self, app: &AppWindow, allapot: &Allapot, kijeloles: &Kijeloles) {
        self.leallit();
        self.generacio = self.generacio.wrapping_add(1);
        // az előző megnyitás sorban álló kérése nem érheti el az új keresést
        self.varakozo_muveletek.clear();
        self.csoportok.clear();
        self.belyegek.clear();

        let kijelolt_db = kijelolt_fotok(allapot, kijeloles).count();
        let kezdo_hatokor = if kijelolt_db >= 2 { 0 } else { 1 };

        let g = app.global::<DuplikatumAllapot>();
        g.set_kijeloles_felirat(kijeloles_felirata(kijelolt_db).into());
        g.set_hatokor_index(kezdo_hatokor);
        g.set_keres_folyamatban(false);
        g.set_haladas_szoveg(SharedString::default());
        g.set_haladas_arany(0.0);
        g.set_hiba_szoveg(SharedString::default());
        self.slint_csoportok_frissit(app);
        g.set_nyitva(true);
    }

    /// Hatókör-váltás kezelése.
    pub(crate) fn hatokor_valtozott(&mut self, app: &AppWindow, index: i32) {
        let g = app.global::<DuplikatumAllapot>();
        g.set_hatokor_index(index);
    }

    /// Keresés indítása háttérszálon a kiválasztott hatókörön.
    #[cfg(test)]
    pub(crate) fn kereses_inditasa(
        &mut self,
        app: &AppWindow,
        allapot: &Allapot,
        kijeloles: &Kijeloles,
        utolso_mappa: Option<&Path>,
        gyorstar: Option<&Path>,
    ) {
        self.kereses_inditasa_szurovel(app, allapot, kijeloles, utolso_mappa, None, gyorstar);
    }

    /// Keresés indítása háttérszálon a láthatósági kizárás szűrésével.
    pub(crate) fn kereses_inditasa_szurovel(
        &mut self,
        app: &AppWindow,
        allapot: &Allapot,
        kijeloles: &Kijeloles,
        utolso_mappa: Option<&Path>,
        kizaras: Option<KizarasSzuro>,
        gyorstar: Option<&Path>,
    ) {
        if self.keres_folyamatban {
            return;
        }
        let g = app.global::<DuplikatumAllapot>();
        let hatokor_idx = g.get_hatokor_index();
        if hatokor_idx == 0 && kijelolt_fotok(allapot, kijeloles).count() < 2 {
            g.set_hiba_szoveg(KEVES_KIJELOLT.into());
            return;
        }
        let allapot_kepek: Vec<KepAdat> = allapot.fotok.iter().map(kepadat).collect();
        self.kulcsok = allapot_kepek
            .iter()
            .map(|k| (k.ut.clone(), (k.mtime_ns, k.meret)))
            .collect();
        let cel = match hatokor_idx {
            0 => HatokorCel::Kijeloles(kijelolt_fotok(allapot, kijeloles).map(kepadat).collect()),
            2 => HatokorCel::TeljesKonyvtar(allapot_kepek),
            _ => {
                let Some(mappa) = utolso_mappa.filter(|mappa| !mappa.as_os_str().is_empty()) else {
                    g.set_hiba_szoveg(NINCS_MAPPA.into());
                    return;
                };
                HatokorCel::Mappa(mappa.to_path_buf(), allapot_kepek)
            }
        };
        if let Some(regi) = self.belyeg_megszakit.take() {
            regi.store(true, Ordering::SeqCst);
        }
        self.gyorstar = gyorstar.map(Path::to_path_buf);
        self.generacio = self.generacio.wrapping_add(1);
        let generacio = self.generacio;
        let stop = Arc::new(AtomicBool::new(false));
        self.megszakit = Some(Arc::clone(&stop));
        let belyeg_stop = Arc::new(AtomicBool::new(false));
        self.belyeg_megszakit = Some(Arc::clone(&belyeg_stop));
        let leallitok = hatter::Leallitok {
            kereses: stop,
            belyegek: belyeg_stop,
        };
        self.kereses_alatt_feloldott.clear();
        // a korábbi találatok az új eredményig maradnak, a Mégse így nem veszti el őket
        self.keres_folyamatban = true;

        g.set_keres_folyamatban(true);
        g.set_haladas_szoveg("Keresés…".into());
        g.set_haladas_arany(0.0);
        g.set_hiba_szoveg(SharedString::default());

        let rejtettek = app
            .global::<crate::felulet_generalt::RejtettJelszoAllapot>()
            .get_rejtettek_latszanak();
        let gyorstar = gyorstar.map(Path::to_path_buf);
        let kuldo = self.hatter_ki.clone();

        let inditas = thread::Builder::new()
            .name("picarust-duplikatum-kereso".to_owned())
            .spawn(move || {
                let vege = kuldo.clone();
                vedett_kereses(generacio, &vege, || {
                    keres_hatterszalon_szurovel(
                        generacio, cel, rejtettek, kizaras, gyorstar, leallitok, kuldo,
                    );
                });
            });
        if let Err(hiba) = inditas {
            self.keresoszal_nem_indult(app, &hiba);
        }
    }

    /// Ha a háttérszál el sem indul, üzenet sem jön róla: a jelzőt és a hibát itt kell beállítani.
    fn keresoszal_nem_indult(&mut self, app: &AppWindow, hiba: &std::io::Error) {
        self.leallit();
        let g = app.global::<DuplikatumAllapot>();
        g.set_keres_folyamatban(false);
        g.set_haladas_szoveg(SharedString::default());
        g.set_hiba_szoveg(format!("A keresés nem indítható el: {hiba}").into());
    }

    fn muveletszal_nem_indult(&mut self, app: &AppWindow, hiba: &std::io::Error) {
        self.muvelet_folyamatban = false;
        self.futo_muvelet = None;
        app.global::<DuplikatumAllapot>()
            .set_hiba_szoveg(format!("A művelet nem indítható el: {hiba}").into());
    }

    /// Futó keresés megszakítása.
    pub(crate) fn megse(&mut self) {
        if self.keres_folyamatban {
            if let Some(stop) = &self.megszakit {
                stop.store(true, Ordering::SeqCst);
            }
        }
    }

    /// Megtartandó bélyegkép kiválasztása egy csoporton belül.
    pub(crate) fn megtartando(&mut self, app: &AppWindow, csoport_idx: i32, kep_idx: i32) {
        let (Ok(ci), Ok(ki)) = (usize::try_from(csoport_idx), usize::try_from(kep_idx)) else {
            return;
        };
        // az elindított kérés a régi választással fut le: közben a keret sem ugorhat át
        if self
            .csoportok
            .get(ci)
            .is_none_or(|csoport| self.mar_kert(csoport))
        {
            return;
        }
        let Some(csoport) = self.csoportok.get_mut(ci) else {
            return;
        };
        if ki < csoport.utak.len() {
            csoport.kivalasztott = ki;
            self.slint_csoportok_frissit(app);
        }
    }

    /// A csoport többi tagjának áthelyezése a forrásmappa `Duplikátumok` alkönyvtárába.
    pub(crate) fn duplikatumok_mappaba(
        &mut self,
        app: &AppWindow,
        csoport_idx: i32,
        gyorstar: Option<&Path>,
    ) {
        self.muvelet_inditasa(app, csoport_idx, gyorstar, false);
    }

    /// A csoport többi tagjának áthelyezése a Kukába / Lomtárba.
    pub(crate) fn lomtarba(&mut self, app: &AppWindow, csoport_idx: i32, gyorstar: Option<&Path>) {
        self.muvelet_inditasa(app, csoport_idx, gyorstar, true);
    }

    /// Párbeszéd bezárása és az eredmény-erőforrások elengedése.
    pub(crate) fn bezaras(&mut self, app: &AppWindow) {
        torles::megszakit(app, &self.vegleges_torles_valasz);
        self.leallit();
        self.generacio = self.generacio.wrapping_add(1);
        // a bezárt párbeszéd sorban álló kérése később sem hajtódik végre
        self.varakozo_muveletek.clear();
        self.csoportok.clear();
        self.belyegek.clear();
        self.rovid_nevek.urit();
        let g = app.global::<DuplikatumAllapot>();
        g.set_nyitva(false);
        g.set_keres_folyamatban(false);
        g.set_haladas_szoveg(SharedString::default());
        g.set_haladas_arany(0.0);
        g.set_hiba_szoveg(SharedString::default());
        self.slint_csoportok_frissit(app);
    }

    fn leallit(&mut self) {
        for stop in [self.megszakit.take(), self.belyeg_megszakit.take()]
            .into_iter()
            .flatten()
        {
            stop.store(true, Ordering::SeqCst);
        }
        self.keres_folyamatban = false;
        self.kereses_alatt_feloldott.clear();
    }

    /// Igaz, ha a csoport művelete már fut vagy sorban áll.
    fn mar_kert(&self, csoport: &CsoportAllapot) -> bool {
        self.futo_muvelet
            .iter()
            .chain(&self.varakozo_muveletek)
            .any(|kerelem| kerelem.ugyanaz_a_csoport(&csoport.utak))
    }

    fn muvelet_inditasa(
        &mut self,
        app: &AppWindow,
        csoport_idx: i32,
        gyorstar: Option<&Path>,
        kukaba: bool,
    ) {
        let Ok(ci) = usize::try_from(csoport_idx) else {
            return;
        };
        let Some(csoport) = self.csoportok.get(ci) else {
            return;
        };
        let Some(megtartando) = csoport.utak.get(csoport.kivalasztott) else {
            return;
        };
        // a csoport a művelet végéig a listában áll: az ismételt kattintás nem új kérés
        if self.mar_kert(csoport) {
            return;
        }
        let torlendok: Vec<PathBuf> = csoport
            .utak
            .iter()
            .filter(|ut| *ut != megtartando)
            .cloned()
            .collect();
        if torlendok.is_empty() {
            return;
        }
        let kerelem = MuveletKerelem {
            megtartando: megtartando.clone(),
            torlendok,
            kukaba,
            gyorstar: gyorstar.map(Path::to_path_buf),
        };
        if self.muvelet_folyamatban {
            self.varakozo_muveletek.push_back(kerelem);
            return;
        }
        self.muvelet_szal_inditasa(app, kerelem);
    }

    /// A futó kereséshez nem nyúl: a PicasaPy `moveGroup` és `deleteGroup` sem állítja le.
    fn muvelet_szal_inditasa(&mut self, app: &AppWindow, kerelem: MuveletKerelem) {
        self.muvelet_folyamatban = true;
        self.futo_muvelet = Some(kerelem.clone());
        let MuveletKerelem {
            megtartando,
            torlendok,
            kukaba,
            gyorstar,
        } = kerelem;
        let kuldo = self.hatter_ki.clone();
        #[cfg(test)]
        let teszt_kuka = self.teszt_kuka.clone();

        let inditas = thread::Builder::new()
            .name("picarust-duplikatum-muvelet".to_owned())
            .spawn(move || {
                #[cfg(test)]
                let teszt_kuka = teszt_kuka;
                #[cfg(not(test))]
                let teszt_kuka: Option<PathBuf> = None;
                let vege = kuldo.clone();
                vedett_muvelet(&vege, || {
                    muvelet_hatterszalon(MuveletMunka {
                        megtartando,
                        torlendok,
                        kukaba,
                        teszt_kuka,
                        gyorstar,
                        kuldo,
                    });
                });
            });
        if let Err(hiba) = inditas {
            self.muveletszal_nem_indult(app, &hiba);
        }
    }

    fn feloldottak_kivetele(&mut self, feloldott: &HashSet<PathBuf>) {
        let mut marado = Vec::with_capacity(self.csoportok.len());
        for mut csoport in std::mem::take(&mut self.csoportok) {
            let valasztott = csoport.utak.get(csoport.kivalasztott).cloned();
            csoport.utak.retain(|ut| !feloldott.contains(ut));
            if csoport.utak.len() >= 2 {
                // a művelet alatt kiválasztott megtartandó kép a helyén marad: a többi törlése
                // különben épp azt vinné el
                csoport.kivalasztott = valasztott
                    .and_then(|valasztott| csoport.utak.iter().position(|ut| *ut == valasztott))
                    .unwrap_or(0);
                marado.push(csoport);
            }
        }
        self.csoportok = marado;
    }
}
fn kijelolt_fotok<'a>(
    allapot: &'a Allapot,
    kijeloles: &'a Kijeloles,
) -> impl Iterator<Item = &'a Foto> {
    kijeloles
        .kijelolt()
        .iter()
        .filter_map(|&id| allapot.fotok.get(id))
}

fn kepadat(foto: &Foto) -> KepAdat {
    KepAdat {
        ut: foto.ut.clone(),
        mtime_ns: foto.mtime_ns,
        meret: foto.meret,
    }
}

fn haladas_felirat(fazis: KeresesFazis, kesz: usize, osszes: usize) -> String {
    let cimke = match fazis {
        KeresesFazis::Pontos => "Fájlok összehasonlítása…",
        KeresesFazis::Phash => "Képek elemzése…",
    };
    if osszes > 0 {
        format!("{cimke} {kesz} / {osszes}")
    } else {
        cimke.to_owned()
    }
}

fn csoportok_osszeallitasa(
    pontos: Vec<PontosCsoport>,
    hasonlo: Vec<HasonloCsoport>,
) -> Vec<CsoportAllapot> {
    let mut lista = Vec::with_capacity(pontos.len() + hasonlo.len());
    for g in pontos {
        lista.push(CsoportAllapot {
            tavolsag: None,
            kivalasztott: 0,
            utak: g.utak,
        });
    }
    for g in hasonlo {
        lista.push(CsoportAllapot {
            tavolsag: Some(g.max_tavolsag),
            kivalasztott: 0,
            utak: g.utak,
        });
    }
    lista
}

#[cfg(test)]
#[path = "duplikatum_felulet_belso_tesztek.rs"]
mod belso_tesztek;
#[cfg(test)]
#[path = "duplikatum_elhelyezes_tesztek.rs"]
pub(crate) mod elhelyezes;
#[cfg(test)]
#[path = "duplikatum_felulet_javito_tesztek.rs"]
mod javito_tesztek;
#[cfg(test)]
#[path = "duplikatum_690_tesztek.rs"]
mod tesztek_690;
