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
use crate::felulet_generalt::{AppWindow, BeallitasokAllapot, EszkoztippAllapot, HibasavAllapot};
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
    /// Az éppen futó mappaválasztóhoz tartozó nyitási sorszám.
    fuggoben_tallozas: Option<u64>,
    /// Nyitott mappaválasztó mellett elfogadott OK adatai, hogy a későbbi mappa ne vesszen el.
    fuggoben_ok: Option<(u64, BeallitasErtekek)>,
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
#[derive(Clone)]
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

fn ut_alatta_e(cel: &str, gyoker: &str, windows_e: bool) -> bool {
    let cel_norm = crate::picasa_atvetel_felulet::normalizal_utvonal(cel, windows_e);
    let gyoker_norm = crate::picasa_atvetel_felulet::normalizal_utvonal(gyoker, windows_e);
    if cel_norm.is_empty() || gyoker_norm.is_empty() {
        return false;
    }
    crate::mappakezelo_utvonalak::windows_alatt(&cel_norm, &gyoker_norm)
        .unwrap_or_else(|| PathBuf::from(&cel_norm).starts_with(&gyoker_norm))
}

pub(super) fn importcel_figyelendo_e(
    cel: &str,
    figyelt: &[String],
    windows_e: bool,
    halozati_e: impl Fn(&std::path::Path) -> bool,
    mappa_e: impl Fn(&std::path::Path) -> bool,
) -> bool {
    if cel.trim().is_empty() {
        return false;
    }
    let cel_ut = PathBuf::from(cel);
    if halozati_e(&cel_ut) || !mappa_e(&cel_ut) {
        return false;
    }
    !figyelt
        .iter()
        .any(|gyoker| ut_alatta_e(cel, gyoker, windows_e))
}

/// Az új importálási cél a figyelt mappák közé kerül (PicasaPy `watchImportDestination`);
/// a már figyelt, illetve figyelt mappa alatti cél nem kerül be újra.
fn importcel_figyelese(figyeles: Figyeles, cel: String) {
    std::thread::spawn(move || {
        let cel_ut = PathBuf::from(&cel);
        let figyelt =
            beallitas_tar::figyelt_gyokerek_beolvas(&figyeles.gyorstar, &figyeles.fo_gyoker);
        if !importcel_figyelendo_e(
            &cel,
            &figyelt,
            cfg!(windows),
            pr_index::halozati_utvonal_e,
            |ut| ut.is_dir(),
        ) {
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
    bekot_mentes(app, &munkamenet, iro.clone(), hatasok.clone());
    bekot_elvetes(app, &munkamenet, iro.clone());
    Orzo {
        _idozito: valaszok_idozitoje(app, munkamenet, tallozas_be, ujratolt_be, iro, hatasok),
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
            b.set_fuggoben_tallozas(false);
            m.alap = Some(BeallitasErtekek::allapotbol(&b));
            m.fuggoben_tallozas = None;
            m.fuggoben_ok = None;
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
            let sorszam = {
                let mut m = munkamenet.borrow_mut();
                if m.fuggoben_tallozas == Some(m.sorszam) {
                    return;
                }
                m.fuggoben_tallozas = Some(m.sorszam);
                m.sorszam
            };
            b.set_fuggoben_tallozas(true);
            let kiindulo = b.get_p_import_cel().to_string();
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
            let aktualis_sorszam = m.sorszam;
            m.fuggoben_ok = (m.fuggoben_tallozas == Some(aktualis_sorszam))
                .then(|| (aktualis_sorszam, uj.clone()));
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
            let b = app.global::<BeallitasokAllapot>();
            b.set_fuggoben_tallozas(false);
            let ful = b.get_utolso_ful();
            let regi = {
                let mut m = munkamenet.borrow_mut();
                m.sorszam += 1;
                m.fuggoben_tallozas = None;
                m.fuggoben_ok = None;
                m.alap.take()
            };
            if let (Some(iro), Some(regi)) = (&iro, regi) {
                if ful != regi.utolso_ful {
                    iro.ment(vec![ful_kulcs(ful)]);
                }
            }
        });
}

fn kesoi_tallozas_alkalmazasa(
    app: &AppWindow,
    b: &BeallitasokAllapot<'_>,
    iro: Option<&Rc<BeallitasIro>>,
    hatasok: &Hatasok,
    mentett_uj: &BeallitasErtekek,
    ut: PathBuf,
) {
    let cel = ut.to_string_lossy().into_owned();
    if cel.contains(['\n', '\r']) || cel == mentett_uj.import_cel {
        return;
    }
    b.set_import_cel(cel.clone().into());
    b.set_p_import_cel(cel.clone().into());
    if let Some(iro) = iro {
        iro.ment(vec![(
            crate::importalas_felulet_beallitas::KULCS_ALAP_CEL,
            crate::mappalista_nezet::TaroltErtek::Szoveg(cel.clone()),
        )]);
    }
    hatasok
        .importalas
        .beallitasok_frissitese(app, &cel, mentett_uj.masodpeldany);
    if !cel.is_empty() {
        if let Some(figyeles) = hatasok.figyeles.clone() {
            importcel_figyelese(figyeles, cel);
        }
    }
}

fn valaszok_idozitoje(
    app: &AppWindow,
    munkamenet: MunkamenetRc,
    tallozas_be: Receiver<TallozasValasz>,
    ujratolt_be: Receiver<Frissites>,
    iro: Option<Rc<BeallitasIro>>,
    hatasok: Hatasok,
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
                let (aktualis, fuggoben_ok) = {
                    let mut m = munkamenet.borrow_mut();
                    if m.fuggoben_tallozas == Some(sorszam) {
                        m.fuggoben_tallozas = None;
                        b.set_fuggoben_tallozas(false);
                    }
                    let ok_adat = if m
                        .fuggoben_ok
                        .as_ref()
                        .is_some_and(|(ok_s, _)| *ok_s == sorszam)
                    {
                        m.fuggoben_ok.take().map(|(_, uj)| uj)
                    } else {
                        None
                    };
                    (sorszam == m.sorszam, ok_adat)
                };
                if aktualis {
                    match eredmeny {
                        Ok(Some(ut)) => {
                            b.set_p_import_cel(ut.to_string_lossy().into_owned().into());
                        }
                        Ok(None) => {}
                        Err(hiba) => app
                            .global::<HibasavAllapot>()
                            .set_szoveg(format!("A mappa tallózása nem sikerült: {hiba}").into()),
                    }
                } else if let Some(mentett_uj) = fuggoben_ok {
                    match eredmeny {
                        Ok(Some(ut)) => kesoi_tallozas_alkalmazasa(
                            &app,
                            &b,
                            iro.as_ref(),
                            &hatasok,
                            &mentett_uj,
                            ut,
                        ),
                        Ok(None) => {}
                        Err(hiba) => app
                            .global::<HibasavAllapot>()
                            .set_szoveg(format!("A mappa tallózása nem sikerült: {hiba}").into()),
                    }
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
#[cfg(test)]
#[path = "beallitasok_maradek_tesztek.rs"]
mod beallitasok_maradek_tesztek;
