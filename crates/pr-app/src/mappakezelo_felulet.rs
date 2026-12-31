//! A Mappakezelő Slint-felülete és a főablakba kötése (#360). A lemezműveletek a
//! `mappakezelo_tar.rs` fájlban vannak, és háttérszálon futnak.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use pr_scan::mappakezelo::{set_scan_state, ScanAllapot};
use pr_scan::scanlist::ScanList;
use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};

use crate::beallitas::Beallitas;
use crate::mappakezelo_megerosites::{
    allapot_azonositobol, Kerelem, Kulcs, Mentes, Munkamenet, Tarolt, Valasz, Vezerlohivas,
};
use crate::munkasok::Mappa;
use crate::{naplo, AppWindow, MappakezeloFigyelt, MappakezeloSor};

#[path = "mappakezelo_fa.rs"]
mod fa;
#[path = "mappakezelo_gyokerek.rs"]
mod gyokerek;
#[cfg(any(windows, test))]
#[path = "mappakezelo_meghajtok.rs"]
mod meghajtok;
#[path = "mappakezelo_tar.rs"]
mod tar;
use fa::{fat_megorizve, lathato_sorok, Ugras};
use tar::{betolt, mentes_vegrehajtasa, ujakat_beolvas, BetoltottAdat, MentesUtan, SorAdat};

/// A PicasaPy "The setting could not be saved." szövegének magyar alakja; alá a hiba kerül,
/// ahogy a PicasaPy hibasávja a Mappakezelő mentésénél a hiba szövegét mutatja.
const MENTESI_HIBA: &str = "A beállítást nem sikerült menteni.";

enum Uzenet {
    Betoltve(Result<BetoltottAdat, String>),
    Mentes(Result<MentesUtan, String>),
    Beolvasva(Vec<Mappa>),
    GyerekekBetoltve(String, Vec<SorAdat>),
}

pub(super) enum Valtozas {
    /// A Mappakezelő megnyitásakor betöltött gyökerek és kizárások.
    Betoltve(Vec<String>, Vec<String>, Vec<String>),
    /// Az OK után mentett figyelt mappák, kizárt gyökerek és befoglaló bejegyzések.
    Beallitasok(Vec<String>, Vec<String>, Vec<String>),
    BeolvasottMappak(Vec<Mappa>),
}

pub(crate) struct Kezelo {
    gyoker: PathBuf,
    gyorstar: PathBuf,
    fa_gyokerek: Option<Vec<PathBuf>>,
    kuldo: Sender<Uzenet>,
    fogado: Receiver<Uzenet>,
    munkamenet: Option<Munkamenet>,
    elozomenet: Option<Munkamenet>,
    figyelt: Vec<String>,
    arckizart: Vec<String>,
    scanlista: ScanList,
    scanlista_betolteskor: ScanList,
    kizart_gyokerek: Vec<String>,
    elnemitott: Vec<Kulcs>,
    elnemitott_visszaallitas: Option<Vec<Kulcs>>,
    sorok: Vec<SorAdat>,
    arcos_mappak: Vec<String>,
    ismert_gyokerek: Vec<gyokerek::IsmertGyoker>,
    hianyzo_figyelt: Vec<String>,
    kijelolt: String,
    /// A kiemelés a figyelt mappák listájában van (amíg a fa a sorhoz nem ér), nem a fában.
    kijelolt_a_listaban: bool,
    ugras: Ugras,
    nyitva: bool,
    betoltes: bool,
    varakozas_szoveg: String,
    mentes_folyamatban: bool,
    mentesi_hiba: String,
    jelolo: bool,
    /// A párbeszéd listái végig ugyanazok a modellek: a sorelemek (és a rajtuk futó
    /// kattintás) túlélik a frissítést.
    sor_modell: Rc<VecModel<MappakezeloSor>>,
    figyelt_modell: Rc<VecModel<MappakezeloFigyelt>>,
    /// Hányszor épült újra a párbeszéd sormodellje (a próbák méréséhez).
    #[cfg(test)]
    sor_epitesek: std::cell::Cell<usize>,
}

impl Kezelo {
    /// A főablak 15 ms-os időzítője: előbb a Mappakezelő háttéreredményei, aztán a főablak
    /// üteme.
    pub(crate) fn idozito(
        app: &AppWindow,
        beallitas: &Beallitas,
        mut racs: crate::felulet::Kezelo,
    ) -> Timer {
        let kezelo = Self::bekot(app, beallitas.gyoker.clone(), beallitas.gyorstar.clone());
        let gyenge = app.as_weak();
        let idozito = Timer::default();
        idozito.start(TimerMode::Repeated, Duration::from_millis(15), move || {
            if let Some(app) = gyenge.upgrade() {
                // a kölcsönzés a főablak műveletei előtt lejár
                let valtozasok = kezelo.borrow_mut().utem(&app);
                for valtozas in valtozasok {
                    racs.mappakezelo_valtozas(&app, valtozas);
                }
                racs.utem(&app);
            }
        });
        idozito
    }

    pub(crate) fn bekot(app: &AppWindow, gyoker: PathBuf, gyorstar: PathBuf) -> Rc<RefCell<Self>> {
        Self::bekot_belso(app, gyoker, gyorstar, None)
    }

    #[cfg(test)]
    pub(crate) fn bekot_tesztgyokerekkel(
        app: &AppWindow,
        gyoker: PathBuf,
        gyorstar: PathBuf,
        fa_gyokerek: Vec<PathBuf>,
    ) -> Rc<RefCell<Self>> {
        Self::bekot_belso(app, gyoker, gyorstar, Some(fa_gyokerek))
    }

    fn bekot_belso(
        app: &AppWindow,
        gyoker: PathBuf,
        gyorstar: PathBuf,
        fa_gyokerek: Option<Vec<PathBuf>>,
    ) -> Rc<RefCell<Self>> {
        let (kuldo, fogado) = mpsc::channel();
        let kezelo = Rc::new(RefCell::new(Self {
            gyoker,
            gyorstar,
            fa_gyokerek,
            kuldo,
            fogado,
            munkamenet: None,
            elozomenet: None,
            figyelt: Vec::new(),
            arckizart: Vec::new(),
            scanlista: ScanList::default(),
            scanlista_betolteskor: ScanList::default(),
            kizart_gyokerek: Vec::new(),
            elnemitott: Vec::new(),
            elnemitott_visszaallitas: None,
            sorok: Vec::new(),
            arcos_mappak: Vec::new(),
            ismert_gyokerek: Vec::new(),
            hianyzo_figyelt: Vec::new(),
            kijelolt: String::new(),
            kijelolt_a_listaban: false,
            ugras: Ugras::default(),
            nyitva: false,
            betoltes: false,
            varakozas_szoveg: String::new(),
            mentes_folyamatban: false,
            mentesi_hiba: String::new(),
            jelolo: false,
            sor_modell: Rc::default(),
            figyelt_modell: Rc::default(),
            #[cfg(test)]
            sor_epitesek: std::cell::Cell::default(),
        }));
        app.set_mappakezelo_sorok(ModelRc::from(Rc::clone(&kezelo.borrow().sor_modell)));
        app.set_mappakezelo_figyelt(ModelRc::from(Rc::clone(&kezelo.borrow().figyelt_modell)));

        let gyenge = app.as_weak();
        let ok = Rc::clone(&kezelo);
        app.on_mappakezelo_hiba_bezar(move || {
            if let Some(app) = gyenge.upgrade() {
                let mut ok = ok.borrow_mut();
                ok.mentesi_hiba.clear();
                ok.frissit_felulet(&app);
            }
        });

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
        app.on_mappakezelo_mappa_nyitva(move |ut| {
            if let Some(app) = gyenge.upgrade() {
                ok.borrow_mut().mappa_nyitas(&app, ut.as_str());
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

        fa::bekot(app, &kezelo);
        kezelo
    }

    fn megnyit(&mut self, app: &AppWindow) {
        if self.nyitva || self.betoltes {
            return;
        }
        self.nyitva = true;
        self.betoltes = true;
        self.varakozas_szoveg.clear();
        self.mentesi_hiba.clear();
        self.mentes_folyamatban = false;
        self.ugras = Ugras::default();
        self.kijelolt_a_listaban = false;
        self.frissit_felulet(app);
        let gyoker = self.gyoker.clone();
        let gyorstar = self.gyorstar.clone();
        let fa_gyokerek = self.fa_gyokerek.clone();
        let kuldo = self.kuldo.clone();
        thread::spawn(move || {
            let adat = betolt(&gyoker, &gyorstar, fa_gyokerek.as_deref());
            let _ = kuldo.send(Uzenet::Betoltve(adat));
        });
    }

    fn mappa_valasztva(&mut self, app: &AppWindow, ut: &str) {
        if self.mentes_folyamatban || !self.nyitva || ut.is_empty() {
            return;
        }
        self.kijelolt = ut.to_owned();
        self.kijelolt_a_listaban = false;
        self.ugras = Ugras::default();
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
        let tarolt = tarolt_allapot(&self.scanlista, &self.kizart_gyokerek, &self.kijelolt);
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
        self.jelolo = false;
        if let Some(mentes) = mentes {
            self.mentes_indit(app, regi, mentes);
        } else {
            self.munkamenet = Some(uj);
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
        self.jelolo = false;
        if eredmeny.mentes.is_some() && eredmeny.elnemitando.is_some() {
            self.elnemitott_visszaallitas = Some(self.elnemitott.clone());
        }
        if let Some(kulcs) = eredmeny.elnemitando {
            if !self.elnemitott.contains(&kulcs) {
                self.elnemitott.push(kulcs);
            }
        }
        if let Some(mentes) = eredmeny.mentes {
            // sikertelen mentés után a párbeszéd a megválaszolt kérdés nélkül folytatódik
            let folytatas = regi.valaszol(Valasz::Elvetes, false).munkamenet;
            self.munkamenet = Some(folytatas.clone());
            self.mentes_indit(app, folytatas, mentes);
        } else {
            self.munkamenet = Some(eredmeny.munkamenet);
            self.frissit_felulet(app);
        }
    }

    fn mentes_indit(&mut self, app: &AppWindow, regi: Munkamenet, mentes: Mentes) {
        let figyelt = regi.figyelt_lista().to_vec();
        let korabban_kizart = self.scanlista.excluded.clone();
        let terv = mentes.terv(&figyelt);
        let mut scanlista = self.scanlista.clone();
        let scanlista_betolteskor = self.scanlista_betolteskor.clone();
        let mut kerelmek = Vec::new();
        for hivas in mentes.hivasok() {
            match hivas {
                Vezerlohivas::Allapot(ut, allapot) => {
                    let _ = set_scan_state(&mut scanlista, ut, *allapot);
                }
                Vezerlohivas::EgyszerBeolvas(ut) => {
                    kerelmek.push((Kerelem::EgyszeriKereses, ut.clone()));
                }
                Vezerlohivas::Figyel(ut) => kerelmek.push((Kerelem::Figyeles, ut.clone())),
                _ => {}
            }
        }
        let kuldo = self.kuldo.clone();
        let gyoker = self.gyoker.clone();
        let gyorstar = self.gyorstar.clone();
        let elnemitott = self.elnemitott.clone();
        self.elozomenet = Some(regi);
        self.mentes_folyamatban = true;
        self.betoltes = true;
        self.varakozas_szoveg = "A beállítások mentése folyamatban van".to_owned();
        self.mentesi_hiba.clear();
        self.frissit_felulet(app);
        thread::spawn(move || {
            let eredmeny = mentes_vegrehajtasa(
                &gyoker,
                &gyorstar,
                terv,
                &kerelmek,
                scanlista_betolteskor,
                scanlista,
                elnemitott,
            )
            .map(|adat| adat.befoglalokkal(&gyoker));
            // sikertelen mentés után nincs beolvasás
            let utana = eredmeny.as_ref().ok().map(|adat| {
                (
                    adat.elutasitasok.clone(),
                    adat.kihagyottak.clone(),
                    adat.scanlista.excluded.clone(),
                    korabban_kizart,
                )
            });
            let _ = kuldo.send(Uzenet::Mentes(eredmeny));
            if let Some((elutasitasok, kihagyottak, kizart, korabban_kizart)) = utana {
                let mappak = ujakat_beolvas(
                    &kerelmek,
                    &elutasitasok,
                    &kihagyottak,
                    &gyoker,
                    &kizart,
                    &korabban_kizart,
                );
                if !mappak.is_empty() {
                    let _ = kuldo.send(Uzenet::Beolvasva(mappak));
                }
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
        self.mentesi_hiba.clear();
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
        self.jelolo = false;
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
        self.jelolo = false;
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
        let mut erkezett = false;
        while let Ok(uzenet) = self.fogado.try_recv() {
            erkezett = true;
            match uzenet {
                Uzenet::Betoltve(Ok(adat)) => {
                    self.figyelt = adat.figyelt;
                    self.arckizart = adat.arckizart;
                    self.scanlista = adat.scanlista;
                    self.scanlista_betolteskor = self.scanlista.clone();
                    self.kizart_gyokerek = adat.kizart_gyokerek;
                    self.elnemitott = adat.elnemitott;
                    // mint a PicasaPy megtartott ablakában: a kinyitott ágak és a kijelölés
                    // az újranyitást is túlélik
                    self.sorok = fat_megorizve(&self.sorok, adat.sorok);
                    self.arcos_mappak = adat.arcos_mappak;
                    self.ismert_gyokerek = adat.ismert_gyokerek;
                    self.hianyzo_figyelt = adat.hianyzo_figyelt;
                    if self.kijelolt.is_empty() {
                        self.kijelolt = adat.kezdo_kijeloles;
                    }
                    self.munkamenet = Some(match self.munkamenet.as_ref() {
                        Some(regi) => regi.ujranyit(&self.figyelt, &self.arckizart),
                        None => Munkamenet::nyit(&self.figyelt, &self.arckizart, &self.elnemitott),
                    });
                    self.betoltes = false;
                    self.varakozas_szoveg.clear();
                    valtozasok.push(Valtozas::Betoltve(
                        self.figyelt.clone(),
                        adat.lathatosag_kizart,
                        adat.befoglalo_gyokerek,
                    ));
                }
                Uzenet::Betoltve(Err(hiba)) => {
                    naplo(&format!("mappakezelo-betoltesi hiba: {hiba}"));
                    self.betoltes = false;
                    self.mentesi_hiba = hiba;
                }
                Uzenet::Mentes(Ok(adat)) => {
                    self.figyelt = adat.figyelt;
                    self.arckizart = adat.arckizart;
                    self.scanlista = adat.scanlista;
                    self.scanlista_betolteskor = self.scanlista.clone();
                    self.kizart_gyokerek = adat.kizart_gyokerek;
                    self.elnemitott = adat.elnemitott;
                    self.elnemitott_visszaallitas = None;
                    self.elozomenet = None;
                    self.mentes_folyamatban = false;
                    self.betoltes = false;
                    self.nyitva = false;
                    // a mentés közbeni elutasítás a következő megnyitáskor látszik (#335)
                    self.munkamenet = self.munkamenet.take().map(|menet| {
                        adat.elutasitasok
                            .into_iter()
                            .fold(menet, |menet, ok| menet.mentesi_elutasitas(ok))
                    });
                    valtozasok.push(Valtozas::Beallitasok(
                        self.figyelt.clone(),
                        adat.lathatosag_kizart,
                        adat.befoglalo_gyokerek,
                    ));
                }
                Uzenet::Mentes(Err(hiba)) => {
                    naplo(&format!("mappakezelo-mentesi hiba: {hiba}"));
                    self.munkamenet = self.elozomenet.take();
                    if let Some(elnemitott) = self.elnemitott_visszaallitas.take() {
                        self.elnemitott = elnemitott;
                    }
                    self.mentes_folyamatban = false;
                    self.betoltes = false;
                    self.mentesi_hiba = format!("{MENTESI_HIBA}\n{hiba}");
                }
                Uzenet::Beolvasva(mappak) => {
                    valtozasok.push(Valtozas::BeolvasottMappak(mappak));
                }
                Uzenet::GyerekekBetoltve(ut, gyerekek) => self.gyerekek_erkeztek(&ut, gyerekek),
            }
        }
        if erkezett {
            self.frissit_felulet(app);
        }
        self.gorgetes_lep(app);
        valtozasok
    }

    #[cfg(test)]
    pub(crate) fn sor_epitesek(&self) -> usize {
        self.sor_epitesek.get()
    }

    #[cfg(test)]
    pub(crate) fn elnemitott_test(&self) -> &[Kulcs] {
        &self.elnemitott
    }

    fn listakat_frissit(&self) {
        #[cfg(test)]
        self.sor_epitesek.set(self.sor_epitesek.get() + 1);
        let sorok = lathato_sorok(&self.sorok)
            .iter()
            .map(|sor| MappakezeloSor {
                nev: sor.nev.clone().into(),
                ut: sor.ut.clone().into(),
                ikon: sor.ikon.into(),
                melyseg: sor.melyseg,
                allapot: crate::mappakezelo_megerosites::allapot_azonosito(self.allapota(&sor.ut))
                    .into(),
                nyitva: sor.nyitva,
                betoltes: sor.betoltes,
                arc_kizart: self
                    .munkamenet
                    .as_ref()
                    .is_some_and(|menet| menet.arc_kizart(&sor.ut)),
                van_gyerek: sor.van_gyerek,
            })
            .collect();
        modellt_frissit(&self.sor_modell, sorok);
        let figyelt = self
            .munkamenet
            .as_ref()
            .map_or(self.figyelt.as_slice(), Munkamenet::figyelt_lista);
        modellt_frissit(
            &self.figyelt_modell,
            gyokerek::figyelt_sorok(figyelt, &self.ismert_gyokerek, &self.hianyzo_figyelt),
        );
    }

    fn allapota(&self, ut: &str) -> ScanAllapot {
        self.munkamenet
            .as_ref()
            .map_or(ScanAllapot::Egyszer, |menet| {
                let tarolt = tarolt_allapot(&self.scanlista, &self.kizart_gyokerek, ut);
                menet.allapot(
                    ut,
                    tarolt.as_ref().map(|(gyoker, allapot)| Tarolt {
                        gyoker,
                        allapot: *allapot,
                    }),
                )
            })
    }

    fn frissit_felulet(&self, app: &AppWindow) {
        app.set_mappakezelo_nyitva(self.nyitva);
        if !self.nyitva {
            return;
        }
        self.listakat_frissit();
        let kijelolt_allapot = self.allapota(&self.kijelolt);
        let arckapcsolva = self
            .munkamenet
            .as_ref()
            .is_none_or(|m| !m.arc_kizart(&self.kijelolt));
        let arc_aktiv = self.munkamenet.as_ref().is_some_and(|menet| {
            let tarolt = tarolt_allapot(&self.scanlista, &self.kizart_gyokerek, &self.kijelolt);
            menet.arckapcsolo_elerheto(
                &self.kijelolt,
                tarolt.as_ref().map(|(gyoker, allapot)| Tarolt {
                    gyoker,
                    allapot: *allapot,
                }),
            )
        });
        let (modal_tipus, modal_cim, modal_szoveg, modal_van_megse, modal_igen, modal_nem) =
            self.modal_adatok();
        app.set_mappakezelo_betoltes(self.betoltes);
        app.set_mappakezelo_varakozas_szoveg(self.varakozas_szoveg.clone().into());
        app.set_mappakezelo_mentesi_hiba(self.mentesi_hiba.clone().into());
        app.set_mappakezelo_kijelolt_utvonal(self.kijelolt.clone().into());
        app.set_mappakezelo_kijelolt_a_listaban(self.kijelolt_a_listaban);
        app.set_mappakezelo_kijelolt_allapot(
            crate::mappakezelo_megerosites::allapot_azonosito(kijelolt_allapot).into(),
        );
        app.set_mappakezelo_arc_bekapcsolva(arckapcsolva);
        app.set_mappakezelo_arc_aktiv(arc_aktiv);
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

/// Azonos hossznál csak a megváltozott sorokat írja át: a teljes csere eldobná a sorelemeket,
/// és velük a folyamatban lévő kattintást is.
fn modellt_frissit<T: Clone + PartialEq + 'static>(modell: &VecModel<T>, elemek: Vec<T>) {
    if elemek.len() != modell.row_count() {
        modell.set_vec(elemek);
        return;
    }
    for (index, elem) in elemek.into_iter().enumerate() {
        if modell.row_data(index).as_ref() != Some(&elem) {
            modell.set_row_data(index, elem);
        }
    }
}

fn tarolt_allapot(
    scanlista: &ScanList,
    kizart_gyokerek: &[String],
    ut: &str,
) -> Option<(String, ScanAllapot)> {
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
            kizart_gyokerek
                .iter()
                .map(|gyoker| (gyoker, ScanAllapot::Kizar)),
        );
    let mut talalatok: Vec<_> = bejegyzesek
        .filter(|(gyoker, _)| gyokerek::utvonal_alatt(ut, gyoker))
        .collect();
    talalatok.sort_by_key(|(gyoker, _)| gyokerek::utvonal_melyseg(gyoker));
    // az örökölt „egyszer" nem takarja el a közbeeső kizárást (#747)
    let orokolt = talalatok.last().is_some_and(|(gyoker, allapot)| {
        *allapot == ScanAllapot::Egyszer && !gyokerek::utvonal_alatt(gyoker, ut)
    });
    if orokolt && talalatok.len() > 1 {
        talalatok.pop();
    }
    talalatok
        .pop()
        .map(|(gyoker, allapot)| (gyoker.clone(), allapot))
}

#[cfg(test)]
#[path = "mappakezelo_felulet_windows_662_tesztek.rs"]
mod windows_662_tesztek;
