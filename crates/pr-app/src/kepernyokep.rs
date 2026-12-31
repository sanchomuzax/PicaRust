//! A főablak képernyőképének elkészítése megjelenítő nélkül, és PNG-összevetés.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
#[cfg(test)]
use std::sync::Mutex;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use image::{ImageFormat, RgbImage};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, PlatformError, Rgb8Pixel};

use crate::beallitas::{Beallitas, KepernyokepBeallitas};
use crate::belyeg_szerkesztes::{self, Szerkesztesek};
use crate::feladat::Sorban;
use crate::felulet::Kezelo;
use crate::munkasok::{self, Eredmeny, Munka};
use crate::{naplo, AppWindow, DiavetitesAllapot, IdorendAllapot};

// a terhelt windowsos CI-gépen 15 másodperc kevés volt az induló képtárhoz
const VARAKOZAS: Duration = Duration::from_secs(60);

/// A PicasaPy felületi referenciájának mappája, környezeti felülírással.
#[cfg(test)]
pub(crate) fn picasapy_referencia_mappa(
    keszlet: &str,
    generator: &str,
    kornyezeti_valtozo: Option<&str>,
) -> Result<PathBuf, String> {
    let mappa = kornyezeti_valtozo
        .and_then(std::env::var_os)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("referencia")
                .join(keszlet)
        });
    if !mappa.is_dir() {
        return Err(format!(
            "Hiányzik a PicasaPy-referencia '{keszlet}': {}. Előállítás: crates/pr-app/tests/{generator}",
            mappa.display()
        ));
    }
    Ok(mappa)
}

/// Egy készlet szükséges fájlját ellenőrzi, és hiány esetén megnevezi a mérőszkriptet.
#[cfg(test)]
pub(crate) fn referencia_mappabol(
    mappa: &Path,
    keszlet: &str,
    fajl: &str,
    generator: &str,
) -> Result<PathBuf, String> {
    let ut = mappa.join(fajl);
    if !ut.is_file() {
        return Err(format!(
            "Hiányzik a PicasaPy-referencia '{keszlet}/{fajl}': {}. Előállítás: crates/pr-app/tests/{generator}",
            ut.display()
        ));
    }
    Ok(ut)
}

thread_local! {
    static PLATFORM_TELEPITVE: Cell<bool> = const { Cell::new(false) };
    static KOVETKEZO_ABLAK: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

#[cfg(test)]
static TESZT_ALLAPOT_SZOVEGEK: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());
#[cfg(test)]
static TESZT_MAPPAKEZELO_UTVONALAK: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());

#[cfg(test)]
fn teszt_allapotszoveg(kimenet: &Path) -> Option<String> {
    let mut szovegek = TESZT_ALLAPOT_SZOVEGEK
        .lock()
        .unwrap_or_else(|hiba| hiba.into_inner());
    let index = szovegek.iter().position(|(ut, _)| ut == kimenet)?;
    Some(szovegek.swap_remove(index).1)
}

#[cfg(test)]
pub(crate) fn teszt_mappakezelo_utvonal(kimenet: &Path) -> Option<String> {
    let mut utak = TESZT_MAPPAKEZELO_UTVONALAK
        .lock()
        .unwrap_or_else(|hiba| hiba.into_inner());
    let index = utak.iter().position(|(ut, _)| ut == kimenet)?;
    Some(utak.swap_remove(index).1)
}

struct KepernyokepPlatform;

impl Platform for KepernyokepPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        KOVETKEZO_ABLAK.with(|hely| {
            hely.borrow_mut()
                .take()
                .map(|ablak| ablak as Rc<dyn WindowAdapter>)
                .ok_or_else(|| PlatformError::Other("nincs előkészített képernyőkép-ablak".into()))
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KepernyokepCel {
    pub gyoker: PathBuf,
    pub gyorstar: PathBuf,
    pub kimenet: PathBuf,
    pub szelesseg: u32,
    pub magassag: u32,
    pub aktiv_mappa: Option<usize>,
    pub allapot: Option<String>,
    pub nezo_id: Option<usize>,
    pub kereses: Option<String>,
    pub kijelolt: Option<usize>,
    pub cella_meret: u16,
    pub felirat_mod: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KepElteres {
    pub szelesseg: u32,
    pub magassag: u32,
    pub osszes_pixel: usize,
    pub eltero_pixel: usize,
    pub max_csatorna_kulonbseg: u8,
    pub osszes_csatorna_elteres: u64,
}

/// A PicasaPy offscreen képméréseinek verziózott referenciaképe.
impl KepElteres {
    pub fn eltero_arany(&self) -> f64 {
        if self.osszes_pixel == 0 {
            return 0.0;
        }
        self.eltero_pixel as f64 / self.osszes_pixel as f64
    }

    pub fn egyezik(&self, max_eltero_arany: f64) -> bool {
        self.eltero_arany() <= max_eltero_arany
    }

    pub fn atlagos_elteres(&self) -> f64 {
        if self.osszes_pixel == 0 {
            return 0.0;
        }
        self.osszes_csatorna_elteres as f64 / (self.osszes_pixel as f64 * 3.0)
    }
}

#[cfg(test)]
pub(crate) fn picasapy_referencia_fajl(relativ: &str) -> Result<PathBuf, String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let ut = gyoker.join("crates/pr-app/referencia").join(relativ);
    if !ut.is_file() {
        return Err(format!("hiányzó PicasaPy-referencia: {relativ}"));
    }
    Ok(ut)
}

pub fn futtat(beallitas: &Beallitas, cel: &KepernyokepBeallitas) -> Result<(), String> {
    let teljes_cel = KepernyokepCel {
        gyoker: beallitas.gyoker.clone(),
        gyorstar: beallitas.gyorstar.clone(),
        kimenet: cel.kimenet.clone(),
        szelesseg: cel.szelesseg,
        magassag: cel.magassag,
        aktiv_mappa: cel.aktiv_mappa,
        allapot: cel.allapot.clone(),
        nezo_id: cel.nezo_id,
        kereses: cel.kereses.clone(),
        kijelolt: cel.kijelolt,
        cella_meret: cel.cella_meret,
        felirat_mod: cel.felirat_mod.clone(),
    };
    keszit_menuvel_belso(
        &teljes_cel,
        beallitas.kepernyokep_menu.as_deref(),
        beallitas.felirat_mod_kapcsolo,
        beallitas.kepernyokep_mappakezelo,
        0,
        0,
        false,
    )
}

pub fn keszit(cel: &KepernyokepCel) -> Result<(), String> {
    keszit_menuvel(cel, None)
}

/// A képernyőkép a megnevezett fő- vagy helyi menüt nyitva (a `--menu` kapcsoló).
pub fn keszit_menuvel(cel: &KepernyokepCel, menu: Option<&str>) -> Result<(), String> {
    keszit_menuvel_belso(cel, menu, false, false, 0, 0, false)
}

#[cfg(test)]
pub(crate) fn keszit_rejtett_jelszo_kapu(cel: &KepernyokepCel) -> Result<(), String> {
    keszit_menuvel_belso(cel, None, false, false, 0, 0, true)
}

struct ElokeszitettAblak {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    munkak: Arc<Sorban<Munka>>,
    tarsitas: crate::megnyitas_ezzel_felulet::Orzo,
    _beallitasok: crate::beallitasok_felulet::Orzo,
}

#[cfg(test)]
pub(crate) fn keszit_rejtett_fejlec_menu_es_beallitas(
    cel: &KepernyokepCel,
    menu_kimenet: &Path,
    beallitas_kimenet: &Path,
) -> Result<(u32, u32), String> {
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, Model};

    if cel.szelesseg == 0 || cel.magassag == 0 {
        return Err(format!(
            "érvénytelen képernyőkép-méret: {}x{}",
            cel.szelesseg, cel.magassag
        ));
    }
    let ElokeszitettAblak {
        ablak,
        app,
        mut kezelo,
        ..
    } = elokeszit_ablakot(cel, false)?;
    kezelo.bekot_nezet_menut(&app);
    let lista = kezelo.oldalsav_lista();
    let sor = (0..lista.row_count())
        .find(|&index| {
            lista
                .row_data(index)
                .is_some_and(|elem| elem.fajta == "hidden" && elem.nev == "Rejtett mappák")
        })
        .ok_or("hiányzik a hidden fajtájú Rejtett mappák fejléc")?;
    let y = app.get_mappafejlec_y() + 33.0 + 22.0 * sor as f32 + app.get_oldalsav_gorgetes();
    let hely = LogicalPosition::new(60.0, y);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: hely,
        button: PointerEventButton::Right,
    });
    kezelo.kepernyokep_utem(&app);
    // A mutató elmozdítása, hogy ne maradjon kijelölt sor a menüképben.
    ablak.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(
            (cel.szelesseg.saturating_sub(10)) as f32,
            (cel.magassag.saturating_sub(10)) as f32,
        ),
    });
    let menu_puffer = rajzol_pufferbe(&ablak, cel.szelesseg, cel.magassag);
    pngt_ment(menu_kimenet, cel.szelesseg, cel.magassag, &menu_puffer)?;

    let helyi = app.global::<crate::HelyiMenuAllapot>();
    let menu_allapot = app.global::<crate::MenuAllapot>();
    if menu_allapot.get_nyitott() != helyi.get_jel() {
        return Err("a jobb kattintás nem nyitott helyi menüt".to_owned());
    }
    let panel = usize::try_from(helyi.get_panel())
        .map_err(|_| "hiányzik a helyi menü panelindexe".to_owned())?;
    let menupont_sor = menu_allapot
        .get_panelek()
        .row_data(panel)
        .and_then(|adat| {
            adat.tetelek
                .iter()
                .position(|tetel| tetel.azonosito == "collectionMenuPassword")
        })
        .ok_or("hiányzik a collectionMenuPassword menüpont")?;
    let menu_x = helyi.get_x();
    let menu_y = helyi.get_y();
    let tetel_hely = LogicalPosition::new(
        menu_x + 101.0,
        menu_y + 1.0 + 29.0 * (menupont_sor as f32 + 0.5),
    );
    ablak.dispatch_event(WindowEvent::PointerMoved {
        position: tetel_hely,
    });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: tetel_hely,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: tetel_hely,
        button: PointerEventButton::Left,
    });
    let hatarido = Instant::now() + VARAKOZAS;
    while !app
        .global::<crate::felulet_generalt::RejtettJelszoAllapot>()
        .get_nyitva()
        && Instant::now() < hatarido
    {
        kezelo.utem(&app);
        let _ = rajzol_pufferbe(&ablak, cel.szelesseg, cel.magassag);
        std::thread::sleep(Duration::from_millis(10));
    }
    if !app
        .global::<crate::felulet_generalt::RejtettJelszoAllapot>()
        .get_nyitva()
    {
        return Err("a collectionMenuPassword nem nyitotta meg a jelszópárbeszédet".to_owned());
    }
    let beallitas_puffer = rajzol_pufferbe(&ablak, cel.szelesseg, cel.magassag);
    pngt_ment(
        beallitas_kimenet,
        cel.szelesseg,
        cel.magassag,
        &beallitas_puffer,
    )?;
    Ok((menu_x.round() as u32, menu_y.round() as u32))
}

fn elokeszit_ablakot(
    cel: &KepernyokepCel,
    felirat_mod_kapcsolo: bool,
) -> Result<ElokeszitettAblak, String> {
    let (ablak, app) = ablakot_nyit(cel.szelesseg, cel.magassag)?;
    crate::menusor_felulet::bekot(&app);
    let munkak = Arc::new(Sorban::uj());
    let (eredmeny_ki, eredmeny_be) = mpsc::channel();
    let (arc_ki, _arc_be) = mpsc::channel();

    let mut kezelo = Kezelo::uj_kepernyokephez(
        &app,
        cel.gyoker.clone(),
        Arc::clone(&munkak),
        eredmeny_ki.clone(),
        eredmeny_be,
        arc_ki,
        &cel.felirat_mod,
    );
    if felirat_mod_kapcsolo {
        kezelo.felirat_mod_kapcsolo_megadva();
    }
    // a néző képe itt is a képterület méretére készül, ahogy a programban (#627)
    crate::nezo_kijelzo::bekot(&app);
    crate::szoveg_betuk::bekot_rajzolo(&app);
    let tarsitas =
        crate::megnyitas_ezzel_felulet::bekot_kepernyokephez(&app, &kezelo.allapot, &cel.gyorstar);
    let beallitasok = crate::beallitasok_felulet::bekot_kezelo(&app, &kezelo);
    kezelo.inditsd_a_keresot(&app, &cel.gyorstar);
    kezelo.frissit_allapotsort(&app);
    // a tárolt nézetbeállítás (fanézet, rendezés) a képen is érvényes, mint az ablakban
    munkasok::indit_indulo_beolvasas_nezetre(
        cel.gyoker.clone(),
        cel.gyorstar.clone(),
        cel.gyorstar.join("arcok.tsv"),
        eredmeny_ki,
    );

    kezelo.varj_indulora(&app, VARAKOZAS)?;
    // A rács állapota és az oldalsáv borítói ugyanazon a friss képen jelennek meg.
    for munka in kezelo.borito_munkak() {
        belyegkepet_kuld(&kezelo, munka, &cel.gyorstar);
    }
    kezelo.kepernyokep_allapot(&app, cel.kijelolt, cel.cella_meret)?;
    // Az első rajz kiszámítja a rács látható szélességét, a következő ütem igazítja az oszlopokat.
    let _ = rajzol_pufferbe(&ablak, cel.szelesseg, cel.magassag);
    kezelo.kepernyokep_utem(&app);
    let _ = rajzol_pufferbe(&ablak, cel.szelesseg, cel.magassag);
    surgos_belyegkepeket_tolt(
        &ablak,
        &app,
        &mut kezelo,
        &munkak,
        &cel.gyorstar,
        cel.szelesseg,
        cel.magassag,
    );
    Ok(ElokeszitettAblak {
        ablak,
        app,
        kezelo,
        munkak,
        tarsitas,
        _beallitasok: beallitasok,
    })
}

#[cfg(test)]
pub(crate) fn keszit_diavetitessel(
    cel: &KepernyokepCel,
    felirat_lepesek: usize,
    dia_lepesek: usize,
) -> Result<(), String> {
    keszit_menuvel_belso(
        cel,
        Some("menuViewSlideshow"),
        false,
        false,
        felirat_lepesek,
        dia_lepesek,
        false,
    )
}

fn keszit_menuvel_belso(
    cel: &KepernyokepCel,
    menu: Option<&str>,
    felirat_mod_kapcsolo: bool,
    mappakezelo: bool,
    felirat_lepesek: usize,
    dia_lepesek: usize,
    rejtett_jelszo_kapu: bool,
) -> Result<(), String> {
    if cel.szelesseg == 0 || cel.magassag == 0 {
        return Err(format!(
            "érvénytelen képernyőkép-méret: {}x{}",
            cel.szelesseg, cel.magassag
        ));
    }

    let ElokeszitettAblak {
        ablak,
        app,
        mut kezelo,
        munkak,
        tarsitas,
        _beallitasok,
    } = elokeszit_ablakot(cel, felirat_mod_kapcsolo)?;

    if let Some(szoveg) = &cel.kereses {
        // az ütem jelzi a keresőnek, hogy az indulás kész, ezért a keresés utána indulhat
        kezelo.keress(&app, szoveg);
        kezelo.varj_keresesre(&app, VARAKOZAS)?;
        let _ = rajzol_pufferbe(&ablak, cel.szelesseg, cel.magassag);
        surgos_belyegkepeket_tolt(
            &ablak,
            &app,
            &mut kezelo,
            &munkak,
            &cel.gyorstar,
            cel.szelesseg,
            cel.magassag,
        );
    }

    if let Some(mappa) = cel.aktiv_mappa {
        if mappa >= kezelo.mappak_szama() {
            return Err(format!(
                "nincs ilyen sorszámú mappa: {mappa} (összesen: {})",
                kezelo.mappak_szama()
            ));
        }
        kezelo.valassz_mappat(&app, mappa);
        let _ = rajzol_pufferbe(&ablak, cel.szelesseg, cel.magassag);
        surgos_belyegkepeket_tolt(
            &ablak,
            &app,
            &mut kezelo,
            &munkak,
            &cel.gyorstar,
            cel.szelesseg,
            cel.magassag,
        );
    }

    if let Some(id) = cel.nezo_id {
        kezelo.bekot_kepalairast(&app);
        if id >= kezelo.fotok_szama() || !kezelo.nyiss_nezot(&app, id) {
            return Err(format!(
                "nincs ilyen sorszámú kép a nézőhöz: {id} (összesen: {})",
                kezelo.fotok_szama()
            ));
        }
        kezelo.varj_nagy_kepre(&app, VARAKOZAS)?;
    }

    kezelo.frissit_allapotsort(&app);
    if let Some(allapot) = &cel.allapot {
        app.set_allapot(allapot.as_str().into());
    }
    if menu == Some(crate::idorend_felulet::MENUPONT) {
        // az Időrend a borítóit a sürgős sorból kéri; megérkezésük után újrarajzol
        app.global::<IdorendAllapot>().invoke_kapcsol();
        surgos_belyegkepeket_tolt(
            &ablak,
            &app,
            &mut kezelo,
            &munkak,
            &cel.gyorstar,
            cel.szelesseg,
            cel.magassag,
        );
        app.global::<IdorendAllapot>().invoke_frissites();
    } else if menu == Some("menuViewSlideshow") {
        let dia = app.global::<DiavetitesAllapot>();
        dia.invoke_indits();
        if dia.get_nyitva() {
            let _ = kezelo.varj_diavetites_kepre(&app, VARAKOZAS);
            dia.invoke_billentyu(" ".into(), false, false, false);
            for _ in 0..felirat_lepesek {
                dia.invoke_felirat_mod_leptet();
            }
            if dia_lepesek > 0 {
                dia.invoke_atmenet_valasztva(0);
                for _ in 0..dia_lepesek {
                    dia.invoke_kovetkezo();
                }
                let _ = kezelo.varj_diavetites_kepre(&app, VARAKOZAS);
            }
        }
    } else if menu == Some("menuCreatePoster") {
        // a Poszter-párbeszéd a rács fölött (#929)
        app.global::<crate::PoszterAllapot>().set_nyitva(true);
    } else if let Some(menu) = menu {
        let rajzol = || {
            let _ = rajzol_pufferbe(&ablak, cel.szelesseg, cel.magassag);
        };
        if !crate::picasa_atvetel_felulet::kepernyokep_dialogus_minta(&app, menu)
            && !crate::megnyitas_ezzel_felulet::mintanyitas(&app, &tarsitas, menu, rajzol)?
            && !crate::helyimenu_felulet::mintanyitas(&app, menu)
        {
            crate::menusor_felulet::nyisd(&app, menu)?;
        }
    }

    if rejtett_jelszo_kapu {
        crate::felulet::rejtett_kepek_felulet::kapcsolo(&mut kezelo, &app);
    }

    let mappakezelo_kezelo = if mappakezelo {
        let kezelo = crate::mappakezelo_felulet::Kezelo::bekot(
            &app,
            cel.gyoker.clone(),
            cel.gyorstar.clone(),
        );
        app.invoke_mappakezelo_kerve();
        let hatarido = Instant::now() + VARAKOZAS;
        while app.get_mappakezelo_betoltes() && Instant::now() < hatarido {
            slint::platform::update_timers_and_animations();
            let _ = kezelo.borrow_mut().utem(&app);
            let _ = rajzol_pufferbe(&ablak, cel.szelesseg, cel.magassag);
            std::thread::sleep(Duration::from_millis(5));
        }
        if app.get_mappakezelo_betoltes() {
            return Err("a Mappakezelő adatainak betöltése időtúllépéssel leállt".to_owned());
        }
        #[cfg(test)]
        TESZT_MAPPAKEZELO_UTVONALAK
            .lock()
            .unwrap_or_else(|hiba| hiba.into_inner())
            .push((
                cel.kimenet.clone(),
                app.get_mappakezelo_kijelolt_utvonal().to_string(),
            ));
        Some(kezelo)
    } else {
        None
    };

    #[cfg(test)]
    TESZT_ALLAPOT_SZOVEGEK
        .lock()
        .unwrap_or_else(|hiba| hiba.into_inner())
        .push((cel.kimenet.clone(), app.get_allapot().to_string()));

    let puffer = rajzol_pufferbe(&ablak, cel.szelesseg, cel.magassag);
    let _ = mappakezelo_kezelo;
    pngt_ment(&cel.kimenet, cel.szelesseg, cel.magassag, &puffer)
}

fn ablakot_nyit(szel: u32, mag: u32) -> Result<(Rc<MinimalSoftwareWindow>, AppWindow), String> {
    let ablak = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    KOVETKEZO_ABLAK.with(|hely| {
        *hely.borrow_mut() = Some(Rc::clone(&ablak));
    });
    if !PLATFORM_TELEPITVE.get() {
        if let Err(hiba) = slint::platform::set_platform(Box::new(KepernyokepPlatform)) {
            KOVETKEZO_ABLAK.with(|hely| {
                hely.borrow_mut().take();
            });
            return Err(format!(
                "a Slint szoftveres megjelenítő nem állítható be: {hiba}"
            ));
        }
        PLATFORM_TELEPITVE.set(true);
    }
    let app = AppWindow::new().map_err(|h| h.to_string())?;
    app.show().map_err(|h| h.to_string())?;
    ablak.set_size(PhysicalSize::new(szel, mag));
    Ok((ablak, app))
}

fn rajzol_pufferbe(ablak: &MinimalSoftwareWindow, szel: u32, mag: u32) -> Vec<Rgb8Pixel> {
    let szeles = szel as usize;
    let mut puffer = vec![Rgb8Pixel::default(); szeles * (mag as usize)];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szeles);
    });
    puffer
}

pub(crate) fn surgos_belyegkepeket_tolt(
    ablak: &MinimalSoftwareWindow,
    app: &AppWindow,
    kezelo: &mut Kezelo,
    munkak: &Arc<Sorban<Munka>>,
    gyorstar: &Path,
    szel: u32,
    mag: u32,
) {
    for _ in 0..64 {
        let mut volt = false;
        while let Some(munka) = munkak.kivesz_surgos() {
            volt = true;
            belyegkepet_kuld(kezelo, munka, gyorstar);
        }
        if !volt {
            break;
        }
        kezelo.kepernyokep_utem(app);
        let _ = rajzol_pufferbe(ablak, szel, mag);
    }
}

fn belyegkepet_kuld(kezelo: &Kezelo, munka: Munka, gyorstar: &Path) {
    // itt nincs háttérszál: a kép a szerkesztéseivel együtt helyben készül el (#549)
    let szerkesztes = Szerkesztesek::uj().olvas(&munka.foto.ut);
    let kep = belyeg_szerkesztes::belyegkep_szerkesztve(&munka.foto, gyorstar, &szerkesztes, naplo)
        .map_err(|h| naplo(&format!("belyegkep-hiba: {h}")))
        .ok();
    let _ = kezelo.eredmeny_kuldo().send(Eredmeny::Belyegkep {
        id: munka.id,
        foto: munka.foto,
        kep,
        szerkesztett: szerkesztes.van_szerkesztese(),
    });
}

fn pngt_ment(ut: &Path, szel: u32, mag: u32, puffer: &[Rgb8Pixel]) -> Result<(), String> {
    if let Some(szulo) = ut.parent().filter(|m| !m.as_os_str().is_empty()) {
        std::fs::create_dir_all(szulo)
            .map_err(|h| format!("{} mappája nem hozható létre: {h}", ut.display()))?;
    }
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let kep = RgbImage::from_raw(szel, mag, nyers)
        .ok_or_else(|| "a kirajzolt puffer mérete nem egyezik a kért mérettel".to_string())?;
    kep.save_with_format(ut, ImageFormat::Png)
        .map_err(|h| format!("{} mentése sikertelen: {h}", ut.display()))
}

pub fn kepek_osszevetese(
    elso: &RgbImage,
    masodik: &RgbImage,
    csatorna_kuszob: u8,
) -> Result<KepElteres, String> {
    let (szel_a, mag_a) = elso.dimensions();
    let (szel_b, mag_b) = masodik.dimensions();
    if (szel_a, mag_a) != (szel_b, mag_b) {
        return Err(format!(
            "eltérő képméret: {szel_a}x{mag_a} != {szel_b}x{mag_b}"
        ));
    }

    let mut eltero_pixel = 0usize;
    let mut max_csatorna_kulonbseg = 0u8;
    let mut osszes_csatorna_elteres = 0u64;
    for (a, b) in elso.pixels().zip(masodik.pixels()) {
        let dr = a.0[0].abs_diff(b.0[0]);
        let dg = a.0[1].abs_diff(b.0[1]);
        let db = a.0[2].abs_diff(b.0[2]);
        let max_px = dr.max(dg).max(db);
        max_csatorna_kulonbseg = max_csatorna_kulonbseg.max(max_px);
        osszes_csatorna_elteres += u64::from(dr) + u64::from(dg) + u64::from(db);
        if max_px > csatorna_kuszob {
            eltero_pixel += 1;
        }
    }

    Ok(KepElteres {
        szelesseg: szel_a,
        magassag: mag_a,
        osszes_pixel: (szel_a as usize) * (mag_a as usize),
        eltero_pixel,
        max_csatorna_kulonbseg,
        osszes_csatorna_elteres,
    })
}

pub fn png_osszevetese(
    elso_ut: &Path,
    masodik_ut: &Path,
    csatorna_kuszob: u8,
) -> Result<KepElteres, String> {
    let elso = image::open(elso_ut)
        .map_err(|h| format!("{} nem olvasható: {h}", elso_ut.display()))?
        .into_rgb8();
    let masodik = image::open(masodik_ut)
        .map_err(|h| format!("{} nem olvasható: {h}", masodik_ut.display()))?
        .into_rgb8();
    kepek_osszevetese(&elso, &masodik, csatorna_kuszob)
}

#[cfg(test)]
#[path = "beallitasok_kepernyokep_tesztek.rs"]
mod beallitasok_tesztek;
#[cfg(test)]
#[path = "duplikatum_kepernyokep_tesztek.rs"]
mod duplikatum_tesztek;
#[cfg(test)]
#[path = "importalas_kepernyokep_tesztek.rs"]
mod importalas_meres_tesztek;
#[cfg(test)]
#[path = "oldalsav_elerhetetlen_kepernyokep_tesztek.rs"]
mod oldalsav_elerhetetlen_1021_kep_tesztek;
#[cfg(test)]
#[path = "oldalsav_olvasatlan_kepernyokep_tesztek.rs"]
pub(crate) mod oldalsav_olvasatlan_tesztek;
#[cfg(test)]
#[path = "picasa_atvetel_kepernyokep_tesztek.rs"]
mod picasa_atvetel_meres_tesztek;
#[cfg(test)]
#[path = "racs_kepernyokep_tesztek.rs"]
pub(crate) mod racs_tesztek;
#[cfg(test)]
#[path = "kepernyokep_tesztek.rs"]
mod tesztek;
#[cfg(test)]
#[path = "tulajdonsag_905_kep_tesztek.rs"]
mod tulajdonsag_905_kep;
