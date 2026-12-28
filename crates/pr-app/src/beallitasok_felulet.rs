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

/// A futó mappaválasztó: egyszerre egy lehet, a válaszáig az újranyitott ablak sem indít újat.
struct Tallozas {
    /// Melyik megnyitásban indult.
    sorszam: u64,
    /// Az OK-val elfogadott értékek: ekkor a később érkező mappa is mentődik.
    elfogadott: Option<BeallitasErtekek>,
    /// A saját ablakát Mégsével vagy Esc-kel zárták be: a válasz eldobandó.
    elvetve: bool,
}

/// A nyitott ablak alapértékei: ehhez képest dől el, mit írt át a felhasználó.
#[derive(Default)]
struct Munkamenet {
    /// Minden megnyitás, elfogadás és elvetés lépteti; a korábbi háttérválasz ettől elavul.
    sorszam: u64,
    alap: Option<BeallitasErtekek>,
    tallozas: Option<Tallozas>,
    /// A megnyitás után, késve érkezett mappa: a megnyitás régi olvasása nem írhatja felül.
    kesoi_cel: Option<String>,
    /// A legutóbb tallózott mappa és a feloldott útja: a mező a választottat mutatja, az OK a
    /// feloldottat menti (PicasaPy `setDefaultDestination`).
    feloldott_cel: Option<(String, String)>,
}

type MunkamenetRc = Rc<RefCell<Munkamenet>>;

/// A háttérben beolvasott értékek.
struct Frissites {
    sorszam: u64,
    ertekek: BeallitasErtekek,
    rendszer_utotag: String,
}

/// A választott mappa és a linkek nélküli útja.
struct TallozottMappa {
    valasztott: PathBuf,
    feloldott: PathBuf,
}

type TallozasValasz = Result<Option<TallozottMappa>, String>;

/// A figyelt mappa felvételéhez szükséges adatok.
#[derive(Clone)]
struct Figyeles {
    gyorstar: PathBuf,
    fo_gyoker: PathBuf,
    felulet_ki: Sender<FeluletiEsemeny>,
    iro: Option<Rc<BeallitasIro>>,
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

/// A sortörés a beállításfájlban új sort kezdene: ilyen célmappa sehova nem juthat el (#874).
fn sortoreses_e(cel: &str) -> bool {
    cel.contains(['\n', '\r'])
}

fn sortores_jelzese(app: &AppWindow) {
    app.global::<HibasavAllapot>().set_szoveg(
        "A mappa neve sortörést tartalmaz, ezért nem lehet az importált képek mentési helye."
            .into(),
    );
}

fn tallozas_hibaja(app: &AppWindow, hiba: &str) {
    app.global::<HibasavAllapot>()
        .set_szoveg(format!("A mappa tallózása nem sikerült: {hiba}").into());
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

/// A figyelt mappák közé felveendő alak: a linket a mutatott mappára oldja fel, mint a PicasaPy
/// (`normalize_path`, majd `is_network_path`); a hálózati utat meg sem érinti. Háttérszálon hívandó.
pub(super) fn importcel_celja(
    cel: &str,
    figyelt: &[String],
    windows_e: bool,
    halozati_e: impl Fn(&std::path::Path) -> bool,
    feloldo: impl Fn(&std::path::Path) -> PathBuf,
    mappa_e: impl Fn(&std::path::Path) -> bool,
) -> Option<String> {
    let cel_ut = std::path::Path::new(cel);
    if cel.trim().is_empty() || halozati_e(cel_ut) {
        return None;
    }
    let feloldott = feloldo(cel_ut).to_string_lossy().into_owned();
    // a linkként figyelt gyökér alatti cél is már figyelt: a gyökerek feloldott alakja is számít
    let feloldott_gyokerek: Vec<String> = figyelt
        .iter()
        .map(std::path::Path::new)
        .filter(|gyoker| !halozati_e(gyoker))
        .map(|gyoker| feloldo(gyoker).to_string_lossy().into_owned())
        .collect();
    let figyelt = [figyelt, &feloldott_gyokerek].concat();
    importcel_figyelendo_e(&feloldott, &figyelt, windows_e, halozati_e, mappa_e)
        .then_some(feloldott)
}

/// Az új importálási cél a figyelt mappák közé kerül (PicasaPy `watchImportDestination`);
/// a már figyelt, illetve figyelt mappa alatti cél nem kerül be újra.
fn importcel_figyelese(figyeles: Figyeles, cel: String) {
    let iro = figyeles.iro.as_deref().map(BeallitasIro::masolat);
    let Figyeles {
        gyorstar,
        fo_gyoker,
        felulet_ki,
        ..
    } = figyeles;
    std::thread::spawn(move || {
        // a mappák újraolvasása a beállításokat is beolvassa: a sorban álló mentés előtt a
        // régi értékeket hozná vissza
        if iro.is_some_and(|iro| !iro.varj_hataridovel(OLVASAS_VARAKOZAS)) {
            naplo("az importálási cél figyelése a beállítások mentése előtt indul");
        }
        let figyelt = beallitas_tar::figyelt_gyokerek_beolvas(&gyorstar, &fo_gyoker);
        let Some(cel) = importcel_celja(
            &cel,
            &figyelt,
            cfg!(windows),
            pr_index::halozati_utvonal_e,
            crate::munkasok::figyelt_gyokerek::feloldott_utvonal,
            |ut| ut.is_dir(),
        ) else {
            return;
        };
        let cel_ut = PathBuf::from(&cel);
        match crate::picasa_atvetel_felulet::figyelt_mappak_mentese(&fo_gyoker, &gyorstar, &[cel]) {
            // bezárt programnál nincs, akinek jelenteni
            Ok(_) => drop(felulet_ki.send(FeluletiEsemeny::ImportUtaniUjratoltes(
                gyorstar,
                vec![cel_ut],
            ))),
            Err(ok) => naplo(&format!("az importálási cél figyelése nem menthető: {ok}")),
        }
    });
}

/// Induláskor a háttérben beolvasott `beallitasok.ini` értékeket alkalmazza a felületre. A
/// mappák későbbi újraolvasásának értékei kimaradnak: egy közben elfogadott módosításnál
/// régebbiek lehetnek, és a nyitott ablak OK gombja visszamentené őket (#874).
pub(crate) fn indulo_beallitas_alkalmazasa(app: &AppWindow, indulo: &InduloBeallitas) {
    let b = app.global::<BeallitasokAllapot>();
    if b.get_betoltve() {
        return;
    }
    b.set_betoltve(true);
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
        iro: iro.clone(),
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
            b.set_fuggoben_tallozas(m.tallozas.is_some());
            m.alap = Some(BeallitasErtekek::allapotbol(&b));
            m.kesoi_cel = None;
            m.feloldott_cel = None;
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
            {
                let mut m = munkamenet.borrow_mut();
                if m.tallozas.is_some() {
                    return;
                }
                m.tallozas = Some(Tallozas {
                    sorszam: m.sorszam,
                    elfogadott: None,
                    elvetve: false,
                });
            }
            b.set_fuggoben_tallozas(true);
            let kiindulo = b.get_p_import_cel().to_string();
            let valaszto = Arc::clone(&valaszto);
            let ki = ki.clone();
            std::thread::spawn(move || {
                // a feloldás a lemezt olvassa, ezért itt, a háttérszálon fut
                let valasz = valaszto(&kiindulo).map(|ut| {
                    ut.map(|valasztott| TallozottMappa {
                        feloldott: crate::munkasok::figyelt_gyokerek::feloldott_utvonal(
                            &valasztott,
                        ),
                        valasztott,
                    })
                });
                drop(ki.send(valasz));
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
        let mut uj = BeallitasErtekek::allapotbol(&b);
        b.set_gyorsitotar(false);
        b.set_p_gyorsitotar(false);
        let (megnyitas, regi) = {
            let mut m = munkamenet.borrow_mut();
            let megnyitas = m.sorszam;
            m.sorszam += 1;
            (megnyitas, m.alap.take())
        };
        let Some(regi) = regi else {
            return;
        };
        let feloldott_cel = munkamenet.borrow_mut().feloldott_cel.take();
        if let Some((_, feloldott)) = feloldott_cel.filter(|(ut, _)| *ut == uj.import_cel) {
            b.set_import_cel(feloldott.as_str().into());
            b.set_p_import_cel(feloldott.as_str().into());
            uj.import_cel = feloldott;
        }
        if sortoreses_e(&uj.import_cel) {
            uj.import_cel.clone_from(&regi.import_cel);
            b.set_import_cel(regi.import_cel.as_str().into());
            b.set_p_import_cel(regi.import_cel.as_str().into());
            sortores_jelzese(&app);
        }
        if let Some(t) = munkamenet.borrow_mut().tallozas.as_mut() {
            // a még nyitott választó mappája a legutóbb elfogadott értékekre érvényes
            if !t.elvetve && (t.sorszam == megnyitas || t.elfogadott.is_some()) {
                t.elfogadott = Some(uj.clone());
            }
        }
        // előbb a mentés áll sorba: az élő hatások újraolvasása már ezt várja meg
        if let Some(iro) = &iro {
            iro.ment(uj.valtozasok(&regi));
        }
        hatasok.alkalmaz(&app, &uj, &regi);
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
                let megnyitas = m.sorszam;
                m.sorszam += 1;
                if let Some(t) = m.tallozas.as_mut().filter(|t| t.sorszam == megnyitas) {
                    t.elvetve = true;
                }
                m.alap.take()
            };
            if let (Some(iro), Some(regi)) = (&iro, regi) {
                if ful != regi.utolso_ful {
                    iro.ment(vec![ful_kulcs(ful)]);
                }
            }
        });
}

/// Az OK után (akár újranyitott ablakba) érkező mappa mentése és hatása.
fn kesoi_tallozas_alkalmazasa(
    app: &AppWindow,
    munkamenet: &MunkamenetRc,
    iro: Option<&Rc<BeallitasIro>>,
    hatasok: &Hatasok,
    mentett_uj: &BeallitasErtekek,
    cel: String,
) {
    if cel == mentett_uj.import_cel {
        return;
    }
    {
        // az újranyitott ablak alapértéke és a még úton lévő olvasása is az új mappát kapja
        let mut m = munkamenet.borrow_mut();
        if let Some(alap) = m.alap.as_mut() {
            alap.import_cel.clone_from(&cel);
        }
        m.kesoi_cel = Some(cel.clone());
    }
    let b = app.global::<BeallitasokAllapot>();
    b.set_import_cel(cel.as_str().into());
    b.set_p_import_cel(cel.as_str().into());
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

/// A mappaválasztó válasza: a nyitva maradt ablak piszkozatába, elfogadás után a mentésbe kerül.
fn tallozas_valasza(
    app: &AppWindow,
    munkamenet: &MunkamenetRc,
    iro: Option<&Rc<BeallitasIro>>,
    hatasok: &Hatasok,
    valasz: TallozasValasz,
) {
    let (tallozas, ugyanaz_az_ablak) = {
        let mut m = munkamenet.borrow_mut();
        let Some(tallozas) = m.tallozas.take() else {
            return;
        };
        let ugyanaz = tallozas.sorszam == m.sorszam;
        (tallozas, ugyanaz)
    };
    let b = app.global::<BeallitasokAllapot>();
    b.set_fuggoben_tallozas(false);
    if tallozas.elvetve {
        return;
    }
    let (valasztott, cel) = match valasz {
        Ok(Some(ut)) => (
            ut.valasztott.to_string_lossy().into_owned(),
            ut.feloldott.to_string_lossy().into_owned(),
        ),
        Ok(None) => return,
        Err(hiba) => return tallozas_hibaja(app, &hiba),
    };
    if sortoreses_e(&valasztott) || sortoreses_e(&cel) {
        sortores_jelzese(app);
    } else if ugyanaz_az_ablak {
        b.set_p_import_cel(valasztott.as_str().into());
        munkamenet.borrow_mut().feloldott_cel = Some((valasztott, cel));
    } else if let Some(mentett_uj) = tallozas.elfogadott {
        kesoi_tallozas_alkalmazasa(app, munkamenet, iro, hatasok, &mentett_uj, cel);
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
            while let Ok(valasz) = tallozas_be.try_recv() {
                tallozas_valasza(&app, &munkamenet, iro.as_ref(), &hatasok, valasz);
            }
            let b = app.global::<BeallitasokAllapot>();
            while let Ok(mut friss) = ujratolt_be.try_recv() {
                b.set_rendszer_utotag(friss.rendszer_utotag.into());
                let elozo = {
                    let mut m = munkamenet.borrow_mut();
                    if friss.sorszam != m.sorszam {
                        continue;
                    }
                    if let Some(cel) = &m.kesoi_cel {
                        friss.ertekek.import_cel.clone_from(cel);
                    }
                    m.alap.replace(friss.ertekek.clone())
                };
                if let Some(elozo) = elozo {
                    friss.ertekek.frissit_nem_szerkesztettet(&app, &elozo);
                }
            }
        },
    );
    idozito
}

#[cfg(test)]
#[path = "beallitasok_874_kornyezet.rs"]
mod beallitasok_874_kornyezet;
#[cfg(test)]
#[path = "beallitasok_874_tesztek.rs"]
mod beallitasok_874_tesztek;
#[cfg(test)]
#[path = "beallitasok_felulet_tesztek.rs"]
mod beallitasok_felulet_tesztek;
#[cfg(test)]
#[path = "beallitasok_hibak_tesztek.rs"]
mod beallitasok_hibak_tesztek;
#[cfg(test)]
#[path = "beallitasok_maradek_tesztek.rs"]
mod beallitasok_maradek_tesztek;
#[cfg(test)]
#[path = "nezo_kilepes_874_tesztek.rs"]
mod nezo_kilepes_874_tesztek;
