//! A Beállítások párbeszéd (#874) bekötése: megnyitás, Tallózás, mentés, elvetés és élő hatások.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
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
    cel_ki: Sender<CelUzenet>,
    cel_szal: Option<JoinHandle<()>>,
}

impl Drop for Orzo {
    fn drop(&mut self) {
        // a sorban álló cél mentései még lefutnak, csak utána áll le a szál
        drop(self.cel_ki.send(CelUzenet::Leall));
        if let Some(szal) = self.cel_szal.take() {
            if szal.join().is_err() {
                naplo("az importálási cél mentő szála elszállt");
            }
        }
    }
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
    /// A sorban álló cél kérései eredeti alakja (#1100): a megnyitás régi
    /// olvasása nem írhatja felül a még mentésre váró célt.
    fuggo_celok: Vec<String>,
}

/// Miért nem menthető a választott célmappa (#1100).
#[derive(Clone, Copy)]
enum CelHiba {
    NemLetezo,
    NemUtf8,
    Sortoreses,
}

/// Egy célmappa-kérés az egyetlen háttérszál sorában (#1100).
struct CelKeres {
    eredeti: String,
    /// A kéréskori mentett érték: csak az első kérésnél mag, utána a szál
    /// a saját legutóbb mentett értékéhez hasonlít.
    regi: String,
    masodpeldany: bool,
}

enum CelUzenet {
    Keres(CelKeres),
    Leall,
}

/// Az importálási célmappa háttérbeli feloldás válasza (#1100).
struct FeloldottCel {
    /// A választott alak.
    eredeti: String,
    /// A legutóbb mentett érték a kérés előtt: sikertelen esetben ez marad.
    regi: String,
    /// A végleges alak: feloldva, vagy sikertelen esetben a régi.
    vegso: String,
    hiba: Option<CelHiba>,
    /// A figyelés csak eltérő feloldott célnál indul (PicasaPy).
    figyelendo: bool,
    masodpeldany: bool,
}

type MunkamenetRc = Rc<RefCell<Munkamenet>>;

/// A háttérben beolvasott értékek.
struct Frissites {
    sorszam: u64,
    ertekek: BeallitasErtekek,
    rendszer_utotag: String,
}

type TallozasValasz = Result<Option<PathBuf>, String>;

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
    /// A feloldás válaszok küldő oldala (#1100).
    cel_ki: Sender<CelUzenet>,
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
        // az új cél figyelése a feloldása után indul, a feloldott alakkal (#1100)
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

/// A célmappa feloldása és mentése egyetlen háttérszálon, sorban (#1100),
/// ahogy a PicasaPy `setDefaultDestination` teszi: helyi és hálózati útnál is
/// előbb a mappa létét ellenőrzi, majd a mutatott mappát menti. Ugyanez a szál
/// hasonlít a legutóbb mentett értékhez, így a második OK nem veszti el az
/// elsőt, és nincs elavult régi érték. Sikertelen feloldáskor semmi nem
/// mentődik, a régi érték marad.
fn cel_mento_szal(
    be: Receiver<CelUzenet>,
    ki: Sender<FeloldottCel>,
    iro: Option<BeallitasIro>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut legutobb: Option<String> = None;
        for uzenet in be {
            let CelUzenet::Keres(keres) = uzenet else {
                break;
            };
            let regi = legutobb.clone().unwrap_or_else(|| keres.regi.clone());
            let (vegso, hiba) = if keres.eredeti.is_empty() {
                (String::new(), None)
            } else {
                match crate::munkasok::figyelt_gyokerek::feloldott_szoveg(std::path::Path::new(
                    &keres.eredeti,
                )) {
                    Ok(feloldott) if sortoreses_e(&feloldott) => {
                        (regi.clone(), Some(CelHiba::Sortoreses))
                    }
                    Ok(feloldott) => (feloldott, None),
                    Err(true) => (regi.clone(), Some(CelHiba::NemUtf8)),
                    Err(false) => (regi.clone(), Some(CelHiba::NemLetezo)),
                }
            };
            let figyelendo = hiba.is_none() && !vegso.is_empty() && vegso != regi;
            if hiba.is_none() && vegso != regi {
                if let Some(iro) = &iro {
                    iro.ment(vec![(
                        crate::importalas_felulet_beallitas::KULCS_ALAP_CEL,
                        crate::mappalista_nezet::TaroltErtek::Szoveg(vegso.clone()),
                    )]);
                    // kilépéskor az őrző ezt a szálat várja be, a mentéssel együtt
                    if !iro.varj_hataridovel(OLVASAS_VARAKOZAS) {
                        naplo("az importálási cél mentése nem ért véget időben");
                    }
                }
            }
            if hiba.is_none() {
                legutobb = Some(vegso.clone());
            } else if legutobb.is_none() {
                legutobb = Some(regi.clone());
            }
            // bezárt programnál nincs, akinek jelenteni
            drop(ki.send(FeloldottCel {
                eredeti: keres.eredeti,
                regi,
                vegso,
                hiba,
                figyelendo,
                masodpeldany: keres.masodpeldany,
            }));
        }
    })
}

/// Cél kérése sorba tétele (#1100).
fn cel_kerese(
    hatasok: &Hatasok,
    munkamenet: &MunkamenetRc,
    eredeti: String,
    regi: String,
    masodpeldany: bool,
) {
    munkamenet.borrow_mut().fuggo_celok.push(eredeti.clone());
    if hatasok
        .cel_ki
        .send(CelUzenet::Keres(CelKeres {
            eredeti,
            regi,
            masodpeldany,
        }))
        .is_err()
    {
        naplo("az importálási cél mentő szála leállt");
    }
}

/// A feloldott importálási célmappa élő hatása (#1100): a célmező, az
/// importálás célja és a figyelés is a feloldott alakot kapja. Sikertelen
/// feloldáskor a régi érték marad mindenhol, mint a PicasaPyban, a nem
/// UTF-8 és a sortöréses alak üzenetet is kap.
fn feloldott_cel_alkalmazasa(
    app: &AppWindow,
    munkamenet: &MunkamenetRc,
    hatasok: &Hatasok,
    valasz: FeloldottCel,
) {
    match valasz.hiba {
        Some(CelHiba::Sortoreses) => sortores_jelzese(app),
        Some(CelHiba::NemUtf8) => {
            tallozas_hibaja(app, "a mappa neve nem menthető szövegként");
        }
        Some(CelHiba::NemLetezo) | None => {}
    }
    {
        let mut m = munkamenet.borrow_mut();
        if let Some(hely) = m.fuggo_celok.iter().position(|cel| *cel == valasz.eredeti) {
            m.fuggo_celok.remove(hely);
        }
        if let Some(alap) = m.alap.as_mut() {
            alap.import_cel.clone_from(&valasz.vegso);
        }
        if m.kesoi_cel.as_deref() == Some(valasz.eredeti.as_str()) {
            m.kesoi_cel = Some(valasz.vegso.clone());
        }
    }
    let b = app.global::<BeallitasokAllapot>();
    b.set_import_cel(valasz.vegso.as_str().into());
    let piszkozat = b.get_p_import_cel();
    if piszkozat.as_str() == valasz.eredeti || piszkozat.as_str() == valasz.regi {
        b.set_p_import_cel(valasz.vegso.as_str().into());
    }
    hatasok
        .importalas
        .beallitasok_frissitese(app, &valasz.vegso, valasz.masodpeldany);
    if valasz.figyelendo {
        if let Some(figyeles) = hatasok.figyeles.clone() {
            importcel_figyelese(figyeles, valasz.vegso);
        }
    }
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
    let (feloldas_ki, feloldas_be) = mpsc::channel::<FeloldottCel>();
    let (cel_ki, cel_be) = mpsc::channel::<CelUzenet>();
    let cel_szal = cel_mento_szal(
        cel_be,
        feloldas_ki,
        iro.as_deref().map(BeallitasIro::masolat),
    );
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
        cel_ki: cel_ki.clone(),
    };
    bekot_mentes(app, &munkamenet, iro.clone(), hatasok.clone());
    bekot_elvetes(app, &munkamenet, iro.clone());
    Orzo {
        _idozito: valaszok_idozitoje(
            app,
            munkamenet,
            tallozas_be,
            ujratolt_be,
            feloldas_be,
            hatasok,
        ),
        cel_ki,
        cel_szal: Some(cel_szal),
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
                drop(ki.send(valaszto(&kiindulo)));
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
        // az importálási célmappa kulcsa a soros háttérszálon mentődik, a
        // feloldott alakkal (#1100); a többi kulcs azonnal sorba áll
        let cel_valtozott = uj.import_cel != regi.import_cel;
        let mut valtozasok = uj.valtozasok(&regi);
        if cel_valtozott {
            valtozasok
                .retain(|(kulcs, _)| *kulcs != crate::importalas_felulet_beallitas::KULCS_ALAP_CEL);
        }
        // előbb a mentés áll sorba: az élő hatások újraolvasása már ezt várja meg
        if let Some(iro) = &iro {
            iro.ment(valtozasok);
        }
        hatasok.alkalmaz(&app, &uj, &regi);
        if cel_valtozott {
            cel_kerese(
                &hatasok,
                &munkamenet,
                uj.import_cel.clone(),
                regi.import_cel.clone(),
                uj.masodpeldany,
            );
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
    hatasok
        .importalas
        .beallitasok_frissitese(app, &cel, mentett_uj.masodpeldany);
    // a mentés és a figyelés a feloldás után, a feloldott alakkal történik (#1100)
    cel_kerese(
        hatasok,
        munkamenet,
        cel,
        mentett_uj.import_cel.clone(),
        mentett_uj.masodpeldany,
    );
}

/// A mappaválasztó válasza: a nyitva maradt ablak piszkozatába, elfogadás után a mentésbe kerül.
fn tallozas_valasza(
    app: &AppWindow,
    munkamenet: &MunkamenetRc,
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
    let valasztott = match valasz {
        // a nem UTF-8 választott út nem menthető szövegként
        Ok(Some(ut)) => match ut.to_str() {
            Some(ut) => ut.to_owned(),
            None => return tallozas_hibaja(app, "a mappa neve nem menthető szövegként"),
        },
        Ok(None) => return,
        Err(hiba) => return tallozas_hibaja(app, &hiba),
    };
    if sortoreses_e(&valasztott) {
        sortores_jelzese(app);
    } else if ugyanaz_az_ablak {
        b.set_p_import_cel(valasztott.as_str().into());
    } else if let Some(mentett_uj) = tallozas.elfogadott {
        kesoi_tallozas_alkalmazasa(app, munkamenet, hatasok, &mentett_uj, valasztott);
    }
}

fn valaszok_idozitoje(
    app: &AppWindow,
    munkamenet: MunkamenetRc,
    tallozas_be: Receiver<TallozasValasz>,
    ujratolt_be: Receiver<Frissites>,
    feloldas_be: Receiver<FeloldottCel>,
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
                tallozas_valasza(&app, &munkamenet, &hatasok, valasz);
            }
            while let Ok(valasz) = feloldas_be.try_recv() {
                feloldott_cel_alkalmazasa(&app, &munkamenet, &hatasok, valasz);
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
                    // a feloldás alatt álló cél még nincs mentve: a régi olvasás nem írhatja felül
                    if let Some(cel) = m.fuggo_celok.last() {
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
#[path = "beallitasok_1100_tesztek.rs"]
mod beallitasok_1100_tesztek;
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
