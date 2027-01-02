//! A Beállítások párbeszéd (#874) bekötése: megnyitás, Tallózás, mentés, elvetés és élő hatások.
use crate::beallitas_ertekek::{beallitas_fajltipusok, ful_kulcs, BeallitasErtekek};
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet::importalas_felulet::ImportalasKezelo;
use crate::felulet::oldalsav_felulet::{kuldd_borito_munkakat, OldalsavKezelo};
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::felulet_generalt::{AppWindow, BeallitasokAllapot, EszkoztippAllapot, HibasavAllapot};
use crate::munkasok::InduloBeallitas;
use crate::naplo;
use crate::racsmodell::{Allapot, RacsModell};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;
pub(crate) type MappaValaszto = Arc<dyn Fn(&str) -> Result<Option<PathBuf>, String> + Send + Sync>;
/// Ennyit vár az újraolvasás a sorban álló mentésekre.
const OLVASAS_VARAKOZAS: Duration = Duration::from_secs(5);
/// Életben tartja a háttérválaszokat figyelő Slint időzítőt.
pub(crate) struct Orzo {
    _idozito: slint::Timer,
    /// Eldobáskor (kilépés) korlátos ideig bevárja a függő célmentést (#1100).
    _cel_mento: CelMento,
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
    /// A megnyitás után késve érkezett, érvényessé lett vagy még függő cél: a megnyitás régi
    /// olvasása nem írhatja felül.
    kesoi_cel: Option<String>,
    /// A sorban álló célkérések választott alakjai, kérési sorrendben (#1100).
    fuggo_celok: VecDeque<String>,
    /// A felhasználó ebben az ablakban tallózott célt: a feloldás válasza nem írja át (#1100).
    cel_valasztva: bool,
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
    felulet_ki: Sender<FeluletiEsemeny>,
    oldalsav: Rc<RefCell<OldalsavKezelo>>,
    modell: Rc<RacsModell>,
    importalas: ImportalasKezelo,
    figyeles: Option<Figyeles>,
    /// A célmappa-kérések küldő oldala (#1100).
    cel_kero: CelKero,
}
impl Hatasok {
    fn alkalmaz(&self, app: &AppWindow, uj: &BeallitasErtekek, regi: &BeallitasErtekek) {
        app.set_nezo_egy_kattintas_kilepes(uj.egy_kattintas);
        kapcsolok_alkalmazasa(app, uj.segedjelolesek, uj.effektusok);
        // az importáló célja és a figyelés csak a feloldás válaszával változik (#1100)
        if uj.masodpeldany != regi.masodpeldany {
            self.importalas
                .masodpeldany_frissitese(app, uj.masodpeldany);
        }
        if uj.fajltipusok != regi.fajltipusok {
            self.fajltipusok_alkalmazasa(app, uj.fajltipusok);
        }
        if uj.gyorsitotar {
            self.allapot.borrow_mut().belyegkep_memoria_urites();
            self.oldalsav.borrow_mut().boritok_uritese();
            self.modell.ujraepit();
            self.oldalsav.borrow().szinkronizal(app);
            // a látható mappaborítók újra bekerülnek a munkasorba
            kuldd_borito_munkakat(&self.allapot, &self.oldalsav);
        }
    }
    /// A kapcsolók élő hatása (#1003): azonnali szűrés, újraolvasás nélkül.
    fn fajltipusok_alkalmazasa(&self, app: &AppWindow, engedelyezett: [bool; 10]) {
        let kikapcsolt = beallitas_fajltipusok::kikapcsoltak(engedelyezett);
        let uj_nezet = self
            .allapot
            .borrow_mut()
            .fajltipusok_beallit(kikapcsolt.clone());
        let oldalsav_valt = self.oldalsav.borrow_mut().fajltipusok_beallit(kikapcsolt);
        // a kijelölés és a néző útvonal szerint követi a képeket (#1003)
        let regi_utak: Vec<_> = self
            .allapot
            .borrow()
            .fotok
            .iter()
            .map(|f| f.ut.clone())
            .collect();
        let nezo_ut = uj_nezet
            .flatten()
            .and_then(|id| self.allapot.borrow().fotok.get(id).map(|f| f.ut.clone()));
        // a nyitott albumnézet is újraépül, visszakapcsoláskor sem hiányos (#1003)
        if let Some(nezet) = self.oldalsav.borrow().albumok.nezet() {
            let _ = self
                .allapot
                .borrow_mut()
                .alkalmaz_valtozasok(&nezet, &pr_scan::Valtozasok::default());
        }
        if uj_nezet.is_none() && !oldalsav_valt {
            return;
        }
        // a borító nem szűr fájltípus szerint, ezért nem ürül és nem kérődik újra (#1003)
        self.modell.ujraepit();
        self.oldalsav.borrow().szinkronizal(app);
        let uj_utak: Vec<_> = self
            .allapot
            .borrow()
            .fotok
            .iter()
            .map(|f| f.ut.clone())
            .collect();
        // a kiszűrt kép nem maradhat kijelölve, a filmszalag is frissül
        let _ = self
            .felulet_ki
            .send(FeluletiEsemeny::FajltipusSzuresValtozott(
                nezo_ut, regi_utak, uj_utak,
            ));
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
    crate::racs_elonezet_felulet::indulo_beallitas(app, indulo.tarolt.opciok.elonezet.as_deref());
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
    let feloldo: CelFeloldo = Arc::new(crate::munkasok::figyelt_gyokerek::feloldott_szoveg);
    bekot_kezelo_feloldoval(app, kezelo, valaszto, feloldo)
}
/// A `bekot_kezelo_valasztoval` a megadott célfeloldóval (a próbák ezzel tartják függőben).
pub(crate) fn bekot_kezelo_feloldoval(
    app: &AppWindow,
    kezelo: &crate::felulet::Kezelo,
    valaszto: MappaValaszto,
    feloldo: CelFeloldo,
) -> Orzo {
    let iro = kezelo.oldalsav_kezelo.borrow().iro.clone();
    let munkamenet = MunkamenetRc::default();
    let (tallozas_ki, tallozas_be) = mpsc::channel::<TallozasValasz>();
    let (ujratolt_ki, ujratolt_be) = mpsc::channel::<Frissites>();
    let (cel_mento, feloldas_be) =
        CelMento::indit(iro.as_deref().map(BeallitasIro::masolat), feloldo);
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
        felulet_ki: kezelo.felulet_ki.clone(),
        oldalsav: Rc::clone(&kezelo.oldalsav_kezelo),
        modell: Rc::clone(&kezelo.modell),
        importalas: kezelo.importalas.clone(),
        figyeles,
        cel_kero: cel_mento.kero(),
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
        _cel_mento: cel_mento,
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
            m.alap = Some(BeallitasErtekek::allapotbol(&app));
            // a függő cél még nincs mentve: a megnyitás olvasása nem hozhatja vissza a régit
            m.kesoi_cel = m.fuggo_celok.back().cloned();
            m.cel_valasztva = false;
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
        let mut uj = BeallitasErtekek::allapotbol(&app);
        b.set_gyorsitotar(false);
        b.set_p_gyorsitotar(false);
        let (megnyitas, regi) = {
            let mut m = munkamenet.borrow_mut();
            let megnyitas = m.sorszam;
            m.sorszam += 1;
            m.cel_valasztva = false;
            (megnyitas, m.alap.take())
        };
        let Some(regi) = regi else {
            return;
        };
        // üres és sortöréses cél nem megy tovább, a régi marad (PicasaPy: üres úttal nem ment)
        let sortores = sortoreses_e(&uj.import_cel);
        if sortores || uj.import_cel.is_empty() {
            uj.import_cel.clone_from(&regi.import_cel);
            b.set_import_cel(regi.import_cel.as_str().into());
            b.set_p_import_cel(regi.import_cel.as_str().into());
        }
        if sortores {
            sortores_jelzese(&app);
        }
        if let Some(t) = munkamenet.borrow_mut().tallozas.as_mut() {
            // a még nyitott választó mappája a legutóbb elfogadott értékekre érvényes
            if !t.elvetve && (t.sorszam == megnyitas || t.elfogadott.is_some()) {
                t.elfogadott = Some(uj.clone());
            }
        }
        // az importálási célmappát a soros háttérszál menti, feloldva (#1100); a többi kulcs
        // azonnal sorba áll
        let mut valtozasok = uj.valtozasok(&regi);
        valtozasok
            .retain(|(kulcs, _)| *kulcs != crate::importalas_felulet_beallitas::KULCS_ALAP_CEL);
        // előbb a mentés áll sorba: az élő hatások újraolvasása már ezt várja meg
        if let Some(iro) = &iro {
            iro.ment(valtozasok);
        }
        hatasok.alkalmaz(&app, &uj, &regi);
        if uj.import_cel != regi.import_cel {
            hatasok
                .cel_kero
                .kerj(&munkamenet, uj.import_cel.clone(), regi.import_cel.clone());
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
    if cel.is_empty() || cel == mentett_uj.import_cel {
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
    // az importáló, a mentés és a figyelés a feloldás válaszával, a feloldott alakot kapja
    hatasok
        .cel_kero
        .kerj(munkamenet, cel, mentett_uj.import_cel.clone());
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
        munkamenet.borrow_mut().cel_valasztva = true;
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
    // már betöltött kapcsoló után csak a későbbi változás hat (#1003)
    let mut alkalmazott_fajltipusok = app
        .global::<BeallitasokAllapot>()
        .get_betoltve()
        .then(|| BeallitasErtekek::allapotbol(app).fajltipusok);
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
                cel::valasz_alkalmazasa(&app, &munkamenet, &hatasok, valasz);
            }
            let b = app.global::<BeallitasokAllapot>();
            if b.get_betoltve() {
                // a mentett kapcsolók késve érkezve is szűrnek (#1003)
                let fajltipusok = BeallitasErtekek::allapotbol(&app).fajltipusok;
                if alkalmazott_fajltipusok != Some(fajltipusok) {
                    alkalmazott_fajltipusok = Some(fajltipusok);
                    hatasok.fajltipusok_alkalmazasa(&app, fajltipusok);
                }
            }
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
#[path = "beallitasok_cel.rs"]
mod cel;
pub(crate) use cel::CelFeloldo;
use cel::{CelKero, CelMento, FeloldottCel};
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
#[path = "beallitasok_fajltipusok_tesztek.rs"]
mod fajltipusok_tesztek;
#[cfg(test)]
#[path = "level_beallitas_tesztek.rs"]
mod level_beallitas_tesztek;
#[cfg(test)]
#[path = "nezo_kilepes_874_tesztek.rs"]
mod nezo_kilepes_874_tesztek;
