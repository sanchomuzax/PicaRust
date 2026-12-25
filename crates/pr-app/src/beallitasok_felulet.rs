//! A Beállítások párbeszéd (#874) bekötése: megnyitás, Tallózás, mentés, elvetés és élő hatások.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use slint::ComponentHandle;

use crate::beallitas_ertekek::{ful_kulcs, BeallitasErtekek};
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet::importalas_felulet::ImportalasKezelo;
use crate::felulet::oldalsav_felulet::{kuldd_borito_munkakat, OldalsavKezelo};
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::felulet_generalt::{
    AppWindow, BeallitasokAllapot, EszkoztippAllapot, HibasavAllapot,
};
use crate::munkasok::InduloBeallitas;
use crate::naplo;
use crate::racsmodell::{Allapot, RacsModell};

pub(crate) type MappaValaszto = Arc<dyn Fn(&str) -> Result<Option<PathBuf>, String> + Send + Sync>;

/// Ennyit vár az újraolvasás a sorban álló mentésekre.
const OLVASAS_VARAKOZAS: Duration = Duration::from_secs(5);

/// Életben tartja a háttérválaszokat figyelő Slint időzítőt.
pub(crate) struct Orzo {
    _idozito: slint::Timer,
}

/// A nyitott ablak alapértékei: ehhez képest dől el, mit írt át a felhasználó.
#[derive(Default)]
struct Munkamenet {
    /// Minden megnyitás, elfogadás és elvetés lépteti; a korábbi háttérválasz ettől elavul.
    sorszam: u64,
    alap: Option<BeallitasErtekek>,
}

type MunkamenetRc = Rc<RefCell<Munkamenet>>;

/// A háttérben beolvasott értékek.
struct Frissites {
    sorszam: u64,
    ertekek: BeallitasErtekek,
    rendszer_utotag: String,
}

type TallozasValasz = (u64, Result<Option<PathBuf>, String>);

/// A figyelt mappa felvételéhez szükséges adatok.
#[derive(Clone)]
struct Figyeles {
    gyorstar: PathBuf,
    fo_gyoker: PathBuf,
    felulet_ki: Sender<FeluletiEsemeny>,
}

/// Az elfogadás élő hatásainak címzettjei.
struct Hatasok {
    allapot: Rc<RefCell<Allapot>>,
    oldalsav: Rc<RefCell<OldalsavKezelo>>,
    modell: Rc<RacsModell>,
    importalas: ImportalasKezelo,
    figyeles: Option<Figyeles>,
}

impl Hatasok {
    fn alkalmaz(&self, app: &AppWindow, uj: &BeallitasErtekek, regi: &BeallitasErtekek) {
        app.set_nezo_egy_kattintas_kilepes(uj.egy_kattintas);
        kapcsolok_alkalmazasa(app, uj.segedjelolesek, uj.effektusok);
        let uj_cel = uj.import_cel != regi.import_cel;
        if uj_cel || uj.masodpeldany != regi.masodpeldany {
            self.importalas
                .beallitasok_frissitese(app, &uj.import_cel, uj.masodpeldany);
        }
        if uj.gyorsitotar {
            self.allapot.borrow_mut().belyegkep_memoria_urites();
            self.oldalsav.borrow_mut().boritok_uritese();
            self.modell.ujraepit();
            self.oldalsav.borrow().szinkronizal(app);
            // a látható mappaborítók újra bekerülnek a munkasorba
            kuldd_borito_munkakat(&self.allapot, &self.oldalsav);
        }
        if uj_cel && !uj.import_cel.is_empty() {
            if let Some(figyeles) = self.figyeles.clone() {
                importcel_figyelese(figyeles, uj.import_cel.clone());
            }
        }
    }
}

/// Az új importálási cél a figyelt mappák közé kerül (PicasaPy `watchImportDestination`);
/// a már figyelt, illetve figyelt mappa alatti cél nem kerül be újra.
fn importcel_figyelese(figyeles: Figyeles, cel: String) {
    std::thread::spawn(move || {
        let cel_ut = PathBuf::from(&cel);
        let figyelt =
            beallitas_tar::figyelt_gyokerek_beolvas(&figyeles.gyorstar, &figyeles.fo_gyoker);
        if figyelt.iter().any(|gyoker| cel_ut.starts_with(gyoker)) {
            return;
        }
        match crate::picasa_atvetel_felulet::figyelt_mappak_mentese(
            &figyeles.fo_gyoker,
            &figyeles.gyorstar,
            &[cel],
        ) {
            // bezárt programnál nincs, akinek jelenteni
            Ok(_) => drop(
                figyeles
                    .felulet_ki
                    .send(FeluletiEsemeny::ImportUtaniUjratoltes(
                        figyeles.gyorstar,
                        vec![cel_ut],
                    )),
            ),
            Err(ok) => naplo(&format!("az importálási cél figyelése nem menthető: {ok}")),
        }
    });
}

/// Induláskor a háttérben beolvasott `beallitasok.ini` értékeket alkalmazza a felületre.
pub(crate) fn indulo_beallitas_alkalmazasa(app: &AppWindow, indulo: &InduloBeallitas) {
    let ertekek = BeallitasErtekek::taroltbol(&indulo.tarolt, &indulo.rendszer_mappak);
    ertekek.allapotra(app);
    kapcsolok_alkalmazasa(app, ertekek.segedjelolesek, ertekek.effektusok);
}

fn kapcsolok_alkalmazasa(app: &AppWindow, segedjelolesek: bool, effektusok: bool) {
    let tipp = app.global::<EszkoztippAllapot>();
    tipp.set_engedelyezve(segedjelolesek);
    tipp.set_effektusok_engedelyezve(effektusok);
}

/// Beköti a Beállítások ablakot a főablak `Kezelo`-jére.
pub(crate) fn bekot_kezelo(app: &AppWindow, kezelo: &crate::felulet::Kezelo) -> Orzo {
    let valaszto: MappaValaszto = Arc::new(|kiindulo| {
        crate::picasa_atvetel_felulet::konyvtarvalaszto(kiindulo, "Importált képek mentési helye")
    });
    bekot_kezelo_valasztoval(app, kezelo, valaszto)
}

/// A `bekot_kezelo` a megadott mappaválasztóval (a próbák a saját választójukat adják).
pub(crate) fn bekot_kezelo_valasztoval(
    app: &AppWindow,
    kezelo: &crate::felulet::Kezelo,
    valaszto: MappaValaszto,
) -> Orzo {
    let iro = kezelo.oldalsav_kezelo.borrow().iro.clone();
    let munkamenet = MunkamenetRc::default();
    let (tallozas_ki, tallozas_be) = mpsc::channel::<TallozasValasz>();
    let (ujratolt_ki, ujratolt_be) = mpsc::channel::<Frissites>();
    bekot_megnyitas(
        app,
        &munkamenet,
        (kezelo.gyorstar.clone(), iro.clone()),
        ujratolt_ki,
    );
    bekot_tallozas(app, &munkamenet, valaszto, tallozas_ki);
    let figyeles = kezelo.gyorstar.clone().map(|gyorstar| Figyeles {
        gyorstar,
        fo_gyoker: kezelo.gyoker.clone(),
        felulet_ki: kezelo.felulet_ki.clone(),
    });
    let hatasok = Hatasok {
        allapot: Rc::clone(&kezelo.allapot),
        oldalsav: Rc::clone(&kezelo.oldalsav_kezelo),
        modell: Rc::clone(&kezelo.modell),
        importalas: kezelo.importalas.clone(),
        figyeles,
    };
    bekot_mentes(app, &munkamenet, iro.clone(), hatasok);
    bekot_elvetes(app, &munkamenet, iro);
    Orzo {
        _idozito: valaszok_idozitoje(app, munkamenet, tallozas_be, ujratolt_be),
    }
}

/// Nyitáskor háttérszálon frissít, hogy a közben (a törlés vagy az import párbeszédében)
/// történt módosítások is látszódjanak.
fn bekot_megnyitas(
    app: &AppWindow,
    munkamenet: &MunkamenetRc,
    (gyorstar, iro): (Option<PathBuf>, Option<Rc<BeallitasIro>>),
    ki: Sender<Frissites>,
) {
    let gyenge = app.as_weak();
    let munkamenet = Rc::clone(munkamenet);
    app.global::<BeallitasokAllapot>().on_megnyilt(move || {
        let Some(app) = gyenge.upgrade() else {
            return;
        };
        let sorszam = {
            let mut m = munkamenet.borrow_mut();
            m.sorszam += 1;
            let b = app.global::<BeallitasokAllapot>();
            m.alap = Some(BeallitasErtekek::allapotbol(&b));
            m.sorszam
        };
        let Some(ut) = gyorstar.clone() else {
            return;
        };
        let iro = iro.as_deref().map(BeallitasIro::masolat);
        let ki = ki.clone();
        std::thread::spawn(move || {
            // a sorban álló mentés előtti olvasás a régi értéket hozná vissza
            if iro.is_some_and(|iro| !iro.varj_hataridovel(OLVASAS_VARAKOZAS)) {
                return;
            }
            let tarolt = beallitas_tar::beolvas(&ut);
            let rendszer = beallitas_tar::rendszermappak_feloldasa();
            // bezárt programnál nincs, akinek küldeni
            drop(ki.send(Frissites {
                sorszam,
                ertekek: BeallitasErtekek::taroltbol(&tarolt, &rendszer),
                rendszer_utotag: crate::beallitas_nyelv::rendszer_utotag(),
            }));
        });
    });
}

fn bekot_tallozas(
    app: &AppWindow,
    munkamenet: &MunkamenetRc,
    valaszto: MappaValaszto,
    ki: Sender<TallozasValasz>,
) {
    let gyenge = app.as_weak();
    let munkamenet = Rc::clone(munkamenet);
    app.global::<BeallitasokAllapot>()
        .on_tallozas_kerve(move || {
            let Some(app) = gyenge.upgrade() else {
                return;
            };
            let b = app.global::<BeallitasokAllapot>();
            if b.get_fuggoben_tallozas() {
                return;
            }
            b.set_fuggoben_tallozas(true);
            let kiindulo = b.get_p_import_cel().to_string();
            let sorszam = munkamenet.borrow().sorszam;
            let valaszto = Arc::clone(&valaszto);
            let ki = ki.clone();
            std::thread::spawn(move || {
                drop(ki.send((sorszam, valaszto(&kiindulo))));
            });
        });
}

/// OK: az élő hatások, majd csak a módosított kulcsok mentése.
fn bekot_mentes(
    app: &AppWindow,
    munkamenet: &MunkamenetRc,
    iro: Option<Rc<BeallitasIro>>,
    hatasok: Hatasok,
) {
    let gyenge = app.as_weak();
    let munkamenet = Rc::clone(munkamenet);
    app.global::<BeallitasokAllapot>().on_mentes_kerve(move || {
        let Some(app) = gyenge.upgrade() else {
            return;
        };
        let b = app.global::<BeallitasokAllapot>();
        let uj = BeallitasErtekek::allapotbol(&b);
        b.set_gyorsitotar(false);
        b.set_p_gyorsitotar(false);
        let regi = {
            let mut m = munkamenet.borrow_mut();
            m.sorszam += 1;
            m.alap.take()
        };
        let Some(regi) = regi else {
            return;
        };
        hatasok.alkalmaz(&app, &uj, &regi);
        if let Some(iro) = &iro {
            iro.ment(uj.valtozasok(&regi));
        }
    });
}

/// Mégse és Esc: a piszkozat elvész, a legutóbbi fül megmarad (PicasaPy `saveLastTab`).
fn bekot_elvetes(app: &AppWindow, munkamenet: &MunkamenetRc, iro: Option<Rc<BeallitasIro>>) {
    let gyenge = app.as_weak();
    let munkamenet = Rc::clone(munkamenet);
    app.global::<BeallitasokAllapot>()
        .on_elvetes_kerve(move || {
            let Some(app) = gyenge.upgrade() else {
                return;
            };
            let ful = app.global::<BeallitasokAllapot>().get_utolso_ful();
            let regi = {
                let mut m = munkamenet.borrow_mut();
                m.sorszam += 1;
                m.alap.take()
            };
            if let (Some(iro), Some(regi)) = (&iro, regi) {
                if ful != regi.utolso_ful {
                    iro.ment(vec![ful_kulcs(ful)]);
                }
            }
        });
}

fn valaszok_idozitoje(
    app: &AppWindow,
    munkamenet: MunkamenetRc,
    tallozas_be: Receiver<TallozasValasz>,
    ujratolt_be: Receiver<Frissites>,
) -> slint::Timer {
    let gyenge = app.as_weak();
    let idozito = slint::Timer::default();
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(20),
        move || {
            let Some(app) = gyenge.upgrade() else {
                return;
            };
            let b = app.global::<BeallitasokAllapot>();
            while let Ok((sorszam, eredmeny)) = tallozas_be.try_recv() {
                b.set_fuggoben_tallozas(false);
                if sorszam != munkamenet.borrow().sorszam {
                    continue;
                }
                match eredmeny {
                    Ok(Some(ut)) => b.set_p_import_cel(ut.to_string_lossy().into_owned().into()),
                    Ok(None) => {}
                    Err(hiba) => app
                        .global::<HibasavAllapot>()
                        .set_szoveg(format!("A mappa tallózása nem sikerült: {hiba}").into()),
                }
            }
            while let Ok(friss) = ujratolt_be.try_recv() {
                b.set_rendszer_utotag(friss.rendszer_utotag.into());
                if friss.sorszam != munkamenet.borrow().sorszam {
                    continue;
                }
                let elozo = munkamenet.borrow_mut().alap.replace(friss.ertekek.clone());
                if let Some(elozo) = elozo {
                    friss.ertekek.frissit_nem_szerkesztettet(&app, &elozo);
                }
            }
        },
    );
    idozito
}

#[cfg(test)]
#[path = "beallitasok_felulet_tesztek.rs"]
mod beallitasok_felulet_tesztek;
#[cfg(test)]
#[path = "beallitasok_hibak_tesztek.rs"]
mod beallitasok_hibak_tesztek;
