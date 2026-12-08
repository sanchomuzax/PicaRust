//! A Mappakezelő Slint-felülete és a háttérben végzett beállításműveletek (#360).

use std::cell::RefCell;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use pr_scan::mappakezelo::{
    save_folder_manager, set_scan_state, MappakezeloMentesiTerv, ScanAllapot,
};
use pr_scan::scanlist::{read_scan_list, write_scan_list, ScanList};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::mappakezelo_megerosites::{
    allapot_azonositobol, Kulcs, Mentes, Munkamenet, Tarolt, Valasz,
};
use crate::munkasok::Mappa;
use crate::{naplo, AppWindow, MappakezeloSor};

const FIGYELT_FAJL: &str = "watchedfolders.txt";
const SCANLIST_FAJL: &str = "scanlist.txt";
const ARCKIZARAS_FAJL: &str = "frexcludefolders.txt";
const SIRKOVEK_FAJL: &str = "mappakezelo_sirkovek.txt";
const ELMENITES_FAJL: &str = "mappakezelo_elnemites.txt";

struct BetoltottAdat {
    figyelt: Vec<String>,
    arckizart: Vec<String>,
    scanlista: ScanList,
    sirkovek: Vec<String>,
    elnemitott: Vec<Kulcs>,
    sorok: Vec<SorAdat>,
    arcos_mappak: Vec<String>,
}

#[derive(Clone)]
struct SorAdat {
    nev: String,
    ut: String,
    melyseg: i32,
    van_gyerek: bool,
}

enum Uzenet {
    Betoltve(Result<BetoltottAdat, String>),
    Mentes(Result<MentesUtan, String>),
    Beolvasva(Vec<Mappa>),
}

struct MentesUtan {
    figyelt: Vec<String>,
    arckizart: Vec<String>,
    scanlista: ScanList,
    sirkovek: Vec<String>,
    elnemitott: Vec<Kulcs>,
}

pub(super) enum Valtozas {
    Beallitasok(Vec<String>, Vec<String>),
    BeolvasottMappak(Vec<Mappa>),
}

pub(crate) struct Kezelo {
    gyoker: PathBuf,
    gyorstar: PathBuf,
    kuldo: Sender<Uzenet>,
    fogado: Receiver<Uzenet>,
    munkamenet: Option<Munkamenet>,
    elozomenet: Option<Munkamenet>,
    figyelt: Vec<String>,
    arckizart: Vec<String>,
    scanlista: ScanList,
    sirkovek: Vec<String>,
    elnemitott: Vec<Kulcs>,
    sorok: Vec<SorAdat>,
    arcos_mappak: Vec<String>,
    kijelolt: String,
    nyitva: bool,
    betoltes: bool,
    betoltes_hiba: String,
    mentes_folyamatban: bool,
    jelolo: bool,
}

impl Kezelo {
    pub(crate) fn idozito(
        app: &AppWindow,
        gyoker: PathBuf,
        gyorstar: PathBuf,
        mut frissit: impl FnMut(&AppWindow, Vec<Valtozas>) + 'static,
    ) -> Timer {
        let kezelo = Self::bekot(app, gyoker, gyorstar);
        let gyenge = app.as_weak();
        let idozito = Timer::default();
        idozito.start(TimerMode::Repeated, Duration::from_millis(15), move || {
            if let Some(app) = gyenge.upgrade() {
                frissit(&app, kezelo.borrow_mut().utem(&app));
            }
        });
        idozito
    }

    pub(crate) fn bekot(app: &AppWindow, gyoker: PathBuf, gyorstar: PathBuf) -> Rc<RefCell<Self>> {
        let (kuldo, fogado) = mpsc::channel();
        let kezelo = Rc::new(RefCell::new(Self {
            gyoker,
            gyorstar,
            kuldo,
            fogado,
            munkamenet: None,
            elozomenet: None,
            figyelt: Vec::new(),
            arckizart: Vec::new(),
            scanlista: ScanList::default(),
            sirkovek: Vec::new(),
            elnemitott: Vec::new(),
            sorok: Vec::new(),
            arcos_mappak: Vec::new(),
            kijelolt: String::new(),
            nyitva: false,
            betoltes: false,
            betoltes_hiba: String::new(),
            mentes_folyamatban: false,
            jelolo: false,
        }));

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_kerve(move || {
            if let Some(app) = gyenge.upgrade() {
                ok.borrow_mut().megnyit(&app);
            }
        });

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_mappa_valasztva(move |ut| {
            if let Some(app) = gyenge.upgrade() {
                ok.borrow_mut().mappa_valasztva(&app, ut.as_str());
            }
        });

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_allapot_valasztva(move |azonosito| {
            if let Some(app) = gyenge.upgrade() {
                ok.borrow_mut().allapot_valasztva(&app, azonosito.as_str());
            }
        });

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_arc_valasztva(move |bekapcsolva| {
            if let Some(app) = gyenge.upgrade() {
                ok.borrow_mut().arc_valasztva(&app, bekapcsolva);
            }
        });

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_ok(move || {
            if let Some(app) = gyenge.upgrade() {
                ok.borrow_mut().ok(&app);
            }
        });

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_megse(move || {
            if let Some(app) = gyenge.upgrade() {
                ok.borrow_mut().megse(&app);
            }
        });

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_sugo(move || {
            if let Some(app) = gyenge.upgrade() {
                ok.borrow_mut().sugo(&app);
            }
        });

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_esc(move || {
            if let Some(app) = gyenge.upgrade() {
                ok.borrow_mut().esc(&app);
            }
        });

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_modal_valasz(move |valasz, nema| {
            if let Some(app) = gyenge.upgrade() {
                ok.borrow_mut().modal_valasz(&app, valasz, nema);
            }
        });

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_modal_jelolo_valasztva(move || {
            if let Some(app) = gyenge.upgrade() {
                let mut ok = ok.borrow_mut();
                ok.jelolo = !ok.jelolo;
                ok.frissit_felulet(&app);
            }
        });

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_modal_bezar(move || {
            if let Some(app) = gyenge.upgrade() {
                ok.borrow_mut().modal_bezar(&app);
            }
        });

        kezelo
    }

    fn megnyit(&mut self, app: &AppWindow) {
        if self.nyitva || self.betoltes {
            return;
        }
        self.nyitva = true;
        self.betoltes = true;
        self.betoltes_hiba.clear();
        self.mentes_folyamatban = false;
        self.sorok.clear();
        self.frissit_felulet(app);
        let gyoker = self.gyoker.clone();
        let gyorstar = self.gyorstar.clone();
        let kuldo = self.kuldo.clone();
        thread::spawn(move || {
            let adat = betolt(&gyoker, &gyorstar);
            let _ = kuldo.send(Uzenet::Betoltve(adat));
        });
    }

    fn mappa_valasztva(&mut self, app: &AppWindow, ut: &str) {
        if self.mentes_folyamatban || !self.nyitva || ut.is_empty() {
            return;
        }
        self.kijelolt = ut.to_owned();
        self.frissit_felulet(app);
    }

    fn allapot_valasztva(&mut self, app: &AppWindow, azonosito: &str) {
        let Some(allapot) = allapot_azonositobol(azonosito) else {
            return;
        };
        let Some(munkamenet) = self.munkamenet.as_ref() else {
            return;
        };
        let uj = munkamenet.valassz(&self.kijelolt, allapot);
        self.munkamenet = Some(uj);
        self.jelolo = false;
        self.frissit_felulet(app);
    }

    fn arc_valasztva(&mut self, app: &AppWindow, bekapcsolva: bool) {
        let Some(munkamenet) = self.munkamenet.as_ref() else {
            return;
        };
        let tarolt = tarolt_allapot(&self.scanlista, &self.kijelolt);
        self.munkamenet = Some(munkamenet.arckapcsolo(
            &self.kijelolt,
            bekapcsolva,
            tarolt.as_ref().map(|(gyoker, allapot)| Tarolt {
                gyoker,
                allapot: *allapot,
            }),
        ));
        self.frissit_felulet(app);
    }

    fn ok(&mut self, app: &AppWindow) {
        let Some(regi) = self.munkamenet.clone() else {
            return;
        };
        let (uj, mentes) = regi.ok(&self.arcos_mappak);
        self.munkamenet = Some(uj);
        if let Some(mentes) = mentes {
            self.mentes_indit(app, regi, mentes);
        } else {
            self.frissit_felulet(app);
        }
    }

    fn modal_valasz(&mut self, app: &AppWindow, valasz: i32, nema: bool) {
        let Some(regi) = self.munkamenet.clone() else {
            return;
        };
        let valasz = match valasz {
            0 => Valasz::Igen,
            1 => Valasz::Nem,
            _ => Valasz::Elvetes,
        };
        let eredmeny = regi.valaszol(valasz, nema);
        if let Some(kulcs) = eredmeny.elnemitando {
            if !self.elnemitott.contains(&kulcs) {
                self.elnemitott.push(kulcs);
            }
        }
        self.munkamenet = Some(eredmeny.munkamenet);
        if let Some(mentes) = eredmeny.mentes {
            self.mentes_indit(app, regi, mentes);
        } else {
            self.frissit_felulet(app);
        }
    }

    fn mentes_indit(&mut self, app: &AppWindow, regi: Munkamenet, mentes: Mentes) {
        let figyelt = regi.figyelt_lista().to_vec();
        let terv = mentes.terv(&figyelt);
        let mut scanlista = self.scanlista.clone();
        let mut beolvasandok = Vec::new();
        for hivas in mentes.hivasok() {
            match hivas {
                crate::mappakezelo_megerosites::Vezerlohivas::Allapot(ut, allapot) => {
                    let _ = set_scan_state(&mut scanlista, ut, *allapot);
                }
                crate::mappakezelo_megerosites::Vezerlohivas::EgyszerBeolvas(ut)
                | crate::mappakezelo_megerosites::Vezerlohivas::Figyel(ut) => {
                    let ut = PathBuf::from(ut);
                    if !ut.starts_with(&self.gyoker) {
                        beolvasandok.push(ut);
                    }
                }
                _ => {}
            }
        }
        beolvasandok.sort();
        beolvasandok.dedup();
        let kuldo = self.kuldo.clone();
        let gyorstar = self.gyorstar.clone();
        let regi_sirkovek = self.sirkovek.clone();
        let elnemitott = self.elnemitott.clone();
        self.elozomenet = Some(regi);
        self.mentes_folyamatban = true;
        self.betoltes = true;
        self.betoltes_hiba = "A beállítások mentése folyamatban van".to_owned();
        self.frissit_felulet(app);
        thread::spawn(move || {
            let eredmeny =
                mentes_vegrehajtasa(&gyorstar, terv, scanlista, regi_sirkovek, elnemitott);
            match eredmeny {
                Ok(adat) => {
                    let _ = kuldo.send(Uzenet::Mentes(Ok(adat)));
                }
                Err(hiba) => {
                    let _ = kuldo.send(Uzenet::Mentes(Err(hiba)));
                    return;
                }
            }
            if !beolvasandok.is_empty() {
                let mut mappak = Vec::new();
                for gyoker in beolvasandok {
                    mappak.extend(pr_scan::fa_beolvas(&gyoker));
                }
                mappak.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
                mappak.dedup_by(|bal, jobb| bal.ut == jobb.ut);
                let _ = kuldo.send(Uzenet::Beolvasva(mappak));
            }
        });
    }

    fn megse(&mut self, app: &AppWindow) {
        if self.mentes_folyamatban {
            return;
        }
        if let Some(munkamenet) = self.munkamenet.as_ref() {
            self.munkamenet = Some(munkamenet.megse());
        }
        self.nyitva = false;
        self.betoltes = false;
        self.frissit_felulet(app);
    }

    fn sugo(&mut self, app: &AppWindow) {
        if let Some(munkamenet) = self.munkamenet.as_ref() {
            self.munkamenet = Some(munkamenet.sugo_megnyit());
        }
        self.frissit_felulet(app);
    }

    fn esc(&mut self, app: &AppWindow) {
        if self.mentes_folyamatban {
            return;
        }
        if let Some(munkamenet) = self.munkamenet.as_ref() {
            let uj = munkamenet.esc();
            self.nyitva = uj.nyitva();
            self.munkamenet = Some(uj);
        } else {
            self.nyitva = false;
        }
        self.frissit_felulet(app);
    }

    fn modal_bezar(&mut self, app: &AppWindow) {
        if let Some(munkamenet) = self.munkamenet.as_ref() {
            self.munkamenet = Some(if munkamenet.sugo_nyitva() {
                munkamenet.sugo_bezar()
            } else {
                munkamenet.ertesites_valaszol()
            });
        }
        self.frissit_felulet(app);
    }

    pub(crate) fn utem(&mut self, app: &AppWindow) -> Vec<Valtozas> {
        let mut valtozasok = Vec::new();
        while let Ok(uzenet) = self.fogado.try_recv() {
            match uzenet {
                Uzenet::Betoltve(Ok(adat)) => {
                    self.figyelt = adat.figyelt;
                    self.arckizart = adat.arckizart;
                    self.scanlista = adat.scanlista;
                    self.sirkovek = adat.sirkovek;
                    self.elnemitott = adat.elnemitott;
                    self.sorok = adat.sorok;
                    self.arcos_mappak = adat.arcos_mappak;
                    self.kijelolt = self
                        .figyelt
                        .first()
                        .cloned()
                        .unwrap_or_else(|| normalizalt(&self.gyoker));
                    self.munkamenet = Some(match self.munkamenet.as_ref() {
                        Some(regi) => regi.ujranyit(&self.figyelt, &self.arckizart),
                        None => Munkamenet::nyit(&self.figyelt, &self.arckizart, &self.elnemitott),
                    });
                    self.betoltes = false;
                    self.betoltes_hiba.clear();
                    valtozasok.push(Valtozas::Beallitasok(
                        self.figyelt.clone(),
                        self.scanlista.excluded.clone(),
                    ));
                }
                Uzenet::Betoltve(Err(hiba)) => {
                    self.betoltes = false;
                    self.betoltes_hiba = hiba;
                }
                Uzenet::Mentes(Ok(adat)) => {
                    self.figyelt = adat.figyelt;
                    self.arckizart = adat.arckizart;
                    self.scanlista = adat.scanlista;
                    self.sirkovek = adat.sirkovek;
                    self.elnemitott = adat.elnemitott;
                    self.elozomenet = None;
                    self.mentes_folyamatban = false;
                    self.betoltes = false;
                    self.nyitva = false;
                    self.munkamenet = None;
                    valtozasok.push(Valtozas::Beallitasok(
                        self.figyelt.clone(),
                        self.scanlista.excluded.clone(),
                    ));
                }
                Uzenet::Mentes(Err(hiba)) => {
                    naplo(&format!("mappakezelo-mentesi hiba: {hiba}"));
                    self.munkamenet = self.elozomenet.take();
                    self.mentes_folyamatban = false;
                    self.betoltes = false;
                    self.betoltes_hiba = format!("A beállítások mentése nem sikerült: {hiba}");
                }
                Uzenet::Beolvasva(mappak) => {
                    valtozasok.push(Valtozas::BeolvasottMappak(mappak));
                }
            }
        }
        self.frissit_felulet(app);
        valtozasok
    }

    fn frissit_felulet(&self, app: &AppWindow) {
        let modellsorok = self
            .sorok
            .iter()
            .map(|sor| {
                let allapot = self.munkamenet.as_ref().map_or(ScanAllapot::Egyszer, |m| {
                    let tarolt = tarolt_allapot(&self.scanlista, &sor.ut);
                    m.allapot(
                        &sor.ut,
                        tarolt.as_ref().map(|(gyoker, allapot)| Tarolt {
                            gyoker,
                            allapot: *allapot,
                        }),
                    )
                });
                MappakezeloSor {
                    nev: sor.nev.clone().into(),
                    ut: sor.ut.clone().into(),
                    melyseg: sor.melyseg,
                    allapot: crate::mappakezelo_megerosites::allapot_azonosito(allapot).into(),
                    van_gyerek: sor.van_gyerek,
                }
            })
            .collect::<Vec<_>>();
        let figyelt: Vec<SharedString> = self
            .munkamenet
            .as_ref()
            .map_or(self.figyelt.as_slice(), Munkamenet::figyelt_lista)
            .iter()
            .map(|ut| ut.as_str().into())
            .collect();
        let kijelolt_allapot = self.munkamenet.as_ref().map_or(ScanAllapot::Egyszer, |m| {
            let tarolt = tarolt_allapot(&self.scanlista, &self.kijelolt);
            m.allapot(
                &self.kijelolt,
                tarolt.as_ref().map(|(gyoker, allapot)| Tarolt {
                    gyoker,
                    allapot: *allapot,
                }),
            )
        });
        let arckapcsolva = self
            .munkamenet
            .as_ref()
            .is_none_or(|m| !m.arc_kizart(&self.kijelolt));
        let (modal_tipus, modal_cim, modal_szoveg, modal_van_megse, modal_igen, modal_nem) =
            self.modal_adatok();
        app.set_mappakezelo_nyitva(self.nyitva);
        app.set_mappakezelo_sorok(ModelRc::new(VecModel::from(modellsorok)));
        app.set_mappakezelo_figyelt(ModelRc::new(VecModel::from(figyelt)));
        app.set_mappakezelo_betoltes(self.betoltes);
        app.set_mappakezelo_betoltes_hiba(self.betoltes_hiba.clone().into());
        app.set_mappakezelo_kijelolt_utvonal(self.kijelolt.clone().into());
        app.set_mappakezelo_kijelolt_allapot(
            crate::mappakezelo_megerosites::allapot_azonosito(kijelolt_allapot).into(),
        );
        app.set_mappakezelo_arc_bekapcsolva(arckapcsolva);
        app.set_mappakezelo_modal_tipus(modal_tipus);
        app.set_mappakezelo_modal_cim(modal_cim.into());
        app.set_mappakezelo_modal_szoveg(modal_szoveg.into());
        app.set_mappakezelo_modal_igen(modal_igen.into());
        app.set_mappakezelo_modal_nem(modal_nem.into());
        app.set_mappakezelo_modal_van_megse(modal_van_megse);
        app.set_mappakezelo_modal_jelolo_lathato(modal_tipus == 1);
        app.set_mappakezelo_modal_jelolo(self.jelolo);
        app.set_mappakezelo_sugo_szoveg(crate::mappakezelo_megerosites::SUGO_SZOVEG.magyar.into());
    }

    fn modal_adatok(&self) -> (i32, String, String, bool, String, String) {
        let Some(munkamenet) = self.munkamenet.as_ref() else {
            return (
                0,
                String::new(),
                String::new(),
                false,
                "Igen".into(),
                "Nem".into(),
            );
        };
        if munkamenet.sugo_nyitva() {
            return (
                3,
                crate::mappakezelo_megerosites::SUGO_CIM.magyar.to_owned(),
                String::new(),
                false,
                "Igen".into(),
                "Nem".into(),
            );
        }
        if let Some(kerdes) = munkamenet.kerdes() {
            return (
                1,
                "Megerősítés".into(),
                kerdes.szoveg().magyar.to_owned(),
                kerdes.gombok().len() == 3,
                kerdes.gombok()[0].felirat.magyar.to_owned(),
                kerdes.gombok()[1].felirat.magyar.to_owned(),
            );
        }
        if let Some(ertesites) = munkamenet.ertesites() {
            return (
                2,
                "Figyelmeztetés".into(),
                ertesites.uzenet().magyar,
                false,
                "OK".into(),
                "Nem".into(),
            );
        }
        (
            0,
            String::new(),
            String::new(),
            false,
            "Igen".into(),
            "Nem".into(),
        )
    }
}

fn betolt(gyoker: &Path, gyorstar: &Path) -> Result<BetoltottAdat, String> {
    let figyelt = crate::beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker)
        .into_iter()
        .map(|ut| normalizalt(Path::new(&ut)))
        .collect();
    let arckizar_ut = gyorstar.join(ARCKIZARAS_FAJL);
    let arckizart = fs::read(&arckizar_ut)
        .ok()
        .and_then(|bajtok| pr_scan::exclude::read_exclude_folders(&bajtok).ok())
        .unwrap_or_default()
        .iter()
        .map(|ut| normalizalt(Path::new(ut)))
        .collect();
    let scanlista = fs::read(gyorstar.join(SCANLIST_FAJL))
        .ok()
        .and_then(|bajtok| read_scan_list(&bajtok).ok())
        .unwrap_or_default();
    let sirkovek = listat_olvas(&gyorstar.join(SIRKOVEK_FAJL));
    let elnemitott = listat_olvas(&gyorstar.join(ELMENITES_FAJL))
        .iter()
        .filter_map(|nev| Kulcs::azonositobol(nev))
        .collect();
    let mut sorok = Vec::new();
    let mut arcos_mappak = Vec::new();
    let mut latott = HashSet::new();
    let mut verem = vec![(gyoker.to_path_buf(), 0usize)];
    while let Some((ut, melyseg)) = verem.pop() {
        let normal = fs::canonicalize(&ut).unwrap_or_else(|_| ut.clone());
        if !latott.insert(normal.clone()) {
            continue;
        }
        let nev = if melyseg == 0 {
            normal
                .file_name()
                .map(|resz| resz.to_string_lossy().into_owned())
                .filter(|nev| !nev.is_empty())
                .unwrap_or_else(|| normal.display().to_string())
        } else {
            normal
                .file_name()
                .map(|resz| resz.to_string_lossy().into_owned())
                .unwrap_or_else(|| normal.display().to_string())
        };
        let gyerekek = pr_scan::almappak(&normal);
        if tartalmaz_arcadatot(&normal) {
            arcos_mappak.push(normal.to_string_lossy().into_owned());
        }
        sorok.push(SorAdat {
            nev,
            ut: normal.to_string_lossy().into_owned(),
            melyseg: i32::try_from(melyseg).unwrap_or(i32::MAX),
            van_gyerek: !gyerekek.is_empty(),
        });
        for gyerek in gyerekek.into_iter().rev() {
            verem.push((gyerek, melyseg.saturating_add(1)));
        }
    }
    Ok(BetoltottAdat {
        figyelt,
        arckizart,
        scanlista,
        sirkovek,
        elnemitott,
        sorok,
        arcos_mappak,
    })
}

fn mentes_vegrehajtasa(
    gyorstar: &Path,
    terv: MappakezeloMentesiTerv,
    scanlista: ScanList,
    regi_sirkovek: Vec<String>,
    elnemitott: Vec<Kulcs>,
) -> Result<MentesUtan, String> {
    let mut vegso_sirkovek = regi_sirkovek;
    for sirkov in &terv.tombstones {
        if !vegso_sirkovek.contains(sirkov) {
            vegso_sirkovek.push(sirkov.clone());
        }
    }
    let scan_bajtok = write_scan_list(&scanlista.scanned, &scanlista.excluded, &scanlista.included);
    let sirkov_bajtok = pr_scan::watched::write_watched_folders(&vegso_sirkovek);
    let elnemitott_bajtok = elnemitott
        .iter()
        .map(|kulcs| kulcs.azonosito().to_owned())
        .collect::<Vec<_>>();
    save_folder_manager(
        &terv,
        |bajtok| atomikus_kiiras(gyorstar, FIGYELT_FAJL, bajtok),
        |_| atomikus_kiiras(gyorstar, SIRKOVEK_FAJL, &sirkov_bajtok),
        |bajtok| atomikus_kiiras(gyorstar, ARCKIZARAS_FAJL, bajtok),
        || {
            atomikus_kiiras(gyorstar, SCANLIST_FAJL, &scan_bajtok)?;
            atomikus_kiiras(
                gyorstar,
                ELMENITES_FAJL,
                &pr_scan::watched::write_watched_folders(&elnemitott_bajtok),
            )
        },
    )?;
    Ok(MentesUtan {
        figyelt: terv.watched,
        arckizart: terv.faces_excluded,
        scanlista,
        sirkovek: vegso_sirkovek,
        elnemitott,
    })
}

fn atomikus_kiiras(gyorstar: &Path, nev: &str, bajtok: &[u8]) -> Result<(), String> {
    fs::create_dir_all(gyorstar).map_err(|hiba| hiba.to_string())?;
    let cel = gyorstar.join(nev);
    let ideiglenes = gyorstar.join(format!("{nev}.tmp.{}", std::process::id()));
    fs::write(&ideiglenes, bajtok).map_err(|hiba| hiba.to_string())?;
    fs::rename(&ideiglenes, &cel).map_err(|hiba| hiba.to_string())
}

fn tarolt_allapot(scanlista: &ScanList, ut: &str) -> Option<(String, ScanAllapot)> {
    let bejegyzesek = scanlista
        .included
        .iter()
        .map(|gyoker| (gyoker, ScanAllapot::Mindig))
        .chain(
            scanlista
                .scanned
                .iter()
                .map(|gyoker| (gyoker, ScanAllapot::Egyszer)),
        )
        .chain(
            scanlista
                .excluded
                .iter()
                .map(|gyoker| (gyoker, ScanAllapot::Kizar)),
        );
    bejegyzesek
        .filter(|(gyoker, _)| Path::new(ut).starts_with(gyoker))
        .max_by_key(|(gyoker, _)| Path::new(gyoker).components().count())
        .map(|(gyoker, allapot)| (gyoker.clone(), allapot))
}

fn tartalmaz_arcadatot(ut: &Path) -> bool {
    [".picasa.ini", "Picasa.ini"].iter().any(|nev| {
        fs::read_to_string(ut.join(nev)).is_ok_and(|tartalom| {
            tartalom.lines().any(|sor| {
                sor.trim_start()
                    .strip_prefix("faces=")
                    .is_some_and(|ertek| !ertek.trim().is_empty())
            })
        })
    })
}

fn listat_olvas(ut: &Path) -> Vec<String> {
    fs::read(ut)
        .ok()
        .and_then(|bajtok| pr_scan::watched::read_watched_folders(&bajtok).ok())
        .unwrap_or_default()
}

fn normalizalt(ut: &Path) -> String {
    fs::canonicalize(ut)
        .unwrap_or_else(|_| ut.to_path_buf())
        .to_string_lossy()
        .into_owned()
}
