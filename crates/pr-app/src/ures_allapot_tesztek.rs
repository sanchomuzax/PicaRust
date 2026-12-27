//! A rács üres állapotának tesztjei: a szabály, az olvasásjelző és a Slint-elem.
//! A `Kezelo`-n átmenő állapotátmeneteket a `felulet_ures_racs_tesztek.rs` méri.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Clipboard, Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, PlatformError, Rgb8Pixel};

use super::{uzenet_latszik, OlvasasJelzo};
use crate::AppWindow;

const FELIRAT: &str = super::URES_RACS_FELIRAT;

#[test]
fn ures_racson_befejezett_betoltes_utan_latszik() {
    assert!(uzenet_latszik(true, 0, false, 0));
}

#[test]
fn betoltes_kozben_nem_latszik() {
    // a rács ilyenkor is üres, de a mondat hazudna
    assert!(!uzenet_latszik(false, 0, false, 0), "induló beolvasás");
    assert!(!uzenet_latszik(true, 1, false, 0), "várakozó mappa");
    assert!(!uzenet_latszik(true, 0, true, 0), "olvas a figyelő");
}

#[test]
fn nem_ures_racson_nem_latszik() {
    for elemszam in [1, 2, usize::MAX] {
        assert!(
            !uzenet_latszik(true, 0, false, elemszam),
            "elemszám: {elemszam}"
        );
    }
}

#[test]
fn a_figyelo_olvasasa_300_ms_tol_szamit() {
    let jelzo = OlvasasJelzo::default();
    let kezdet = Instant::now();
    assert!(!jelzo.olvas(kezdet), "olvasás nélkül");

    let olvasas = jelzo.indul(kezdet);
    assert!(!jelzo.olvas(kezdet + Duration::from_millis(299)));
    drop(olvasas);
    // a rövid olvasás nyom nélkül ér véget: a másodpercenkénti bejárás nem villogtat
    assert!(!jelzo.olvas(kezdet + Duration::from_millis(299)));

    let _olvasas = jelzo.indul(kezdet);
    assert!(jelzo.olvas(kezdet + Duration::from_millis(300)));
}

#[test]
fn a_visszaallitott_mappa_kikerul_a_torolt_utak_kozul() -> Result<(), String> {
    let munkafa = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let mappa = munkafa
        .join(".tmp")
        .join(format!("pr-942-visszaallitott-{}", std::process::id()));
    let jelzo = OlvasasJelzo::default();
    jelzo.torolt_mappat_jegyez(mappa.clone());
    assert_eq!(
        jelzo.torolt_mappak().as_slice(),
        std::slice::from_ref(&mappa)
    );

    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let visszaallitott = jelzo.torolt_mappak();
    let _ = std::fs::remove_dir_all(&mappa);

    assert!(visszaallitott.is_empty(), "a visszaállított út nem törölt");
    Ok(())
}

#[test]
fn a_hosszu_olvasas_vege_utan_meg_egy_lekerdezesig_tart() {
    let jelzo = OlvasasJelzo::default();
    let kezdet = Instant::now();
    let kesobb = kezdet + Duration::from_secs(5);

    let olvasas = jelzo.indul(kezdet);
    assert!(jelzo.olvas(kesobb));
    drop(olvasas);

    // az eredmény ekkor még a csatornában várhat: a felület előbb feldolgozza
    assert!(jelzo.olvas(kesobb), "az átadás kimaradt");
    assert!(!jelzo.olvas(kesobb), "a befejezett olvasás beragadt");
}

#[test]
fn a_slint_elem_a_picasapy_feliratat_es_betumeretet_hasznalja() {
    let elem = include_str!("../ui/racs.slint")
        .split_once("ures-racs-szoveg := Text {")
        .and_then(|(_, utana)| utana.split_once('}'))
        .map(|(elem, _)| elem)
        .unwrap_or_default();

    assert!(
        elem.contains("text: root.ures-racs-felirat;"),
        "a felirat nem a modellből érkezik: {elem:?}"
    );
    // a PicasaPy `font.pointSize: 18` megfelelője; a 18px ennél kisebb lenne
    assert!(
        elem.contains("font-size: 18pt;"),
        "nem 18 pontos a betű: {elem:?}"
    );
}

const SZELES: usize = 1000;
const MAGAS: usize = 680;
/// A rács területe az `app.slint` szerint: bal, fent, jobb, lent.
const RACS: (usize, usize, usize, usize) = (272, 90, 994, 549);

/// A háttérszálak eredményére várás felső korlátja a felületi próbákban. Nem az elvárt idő:
/// a próbák az eseményre várnak, és az érkezésekor azonnal továbbmennek. A korlát csak a
/// terhelt gép késését fedi, és megóv a végtelen várakozástól.
pub(crate) const HATTERVARAS_FELSO_KORLAT: Duration = Duration::from_secs(30);

/// A próbaplatform órája. Alapból a valódi idővel jár; a `ProbaOra` megállíthatja és kézzel
/// léptetheti, így az időzítős (késleltetett) viselkedés a falióra nélkül, terhelés alatt is
/// ugyanúgy mérhető. Az óra mindig monoton, ahogy a Slint megköveteli.
#[derive(Clone, Copy)]
struct OraAllapot {
    /// A próbaóra értéke a `horgony` pillanatában.
    alap: Duration,
    /// A valódi idő, amelytől a próbaóra jár.
    horgony: Instant,
    /// Igaz, ha az óra áll: ilyenkor az `alap` az értéke.
    all: bool,
}

thread_local! {
    static ORA: Cell<OraAllapot> = Cell::new(OraAllapot {
        alap: Duration::ZERO,
        horgony: Instant::now(),
        all: false,
    });
}

fn ora_most() -> Duration {
    let ora = ORA.get();
    if ora.all {
        ora.alap
    } else {
        ora.alap + ora.horgony.elapsed()
    }
}

thread_local! {
    /// A próbaplatform vágólapja: a Kivágás, a Másolás és a Beillesztés hatása így mérhető.
    static VAGOLAP: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// A próbaplatform vágólapjára szöveget tesz, mintha a felhasználó másolta volna.
pub(crate) fn vagolap_ir(szoveg: Option<&str>) {
    VAGOLAP.with(|vagolap| *vagolap.borrow_mut() = szoveg.map(str::to_owned));
}

/// A próbaplatform vágólapjának mostani szövege.
pub(crate) fn vagolap_olvas() -> Option<String> {
    VAGOLAP.with(|vagolap| vagolap.borrow().clone())
}

/// Megállítja a próbaplatform óráját; a `leptet` vagy az eldobás újra járatja.
pub(crate) struct ProbaOra;

impl ProbaOra {
    pub(crate) fn megallit() -> Self {
        ORA.set(OraAllapot {
            alap: ora_most(),
            all: true,
            ..ORA.get()
        });
        Self
    }

    /// Előreléptet, lefuttatja a lejárt időzítőket, majd újra járatja az órát.
    pub(crate) fn leptet(self, ido: Duration) {
        self.tovabb(ido);
    }

    /// Mint a `leptet`, de az óra állva marad: az ismétlő időzítőkhöz kis lépésekben.
    pub(crate) fn tovabb(&self, ido: Duration) {
        ORA.set(OraAllapot {
            alap: ora_most() + ido,
            ..ORA.get()
        });
        slint::platform::update_timers_and_animations();
    }
}

impl Drop for ProbaOra {
    fn drop(&mut self) {
        ORA.set(OraAllapot {
            alap: ora_most(),
            horgony: Instant::now(),
            all: false,
        });
    }
}

/// Kijelző nélküli Slint-platform: egyetlen, memóriába rajzoló ablak.
struct Proba(Rc<MinimalSoftwareWindow>);

impl Platform for Proba {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }

    fn duration_since_start(&self) -> Duration {
        ora_most()
    }

    fn set_clipboard_text(&self, szoveg: &str, vagolap: Clipboard) {
        if vagolap == Clipboard::DefaultClipboard {
            vagolap_ir(Some(szoveg));
        }
    }

    fn clipboard_text(&self, vagolap: Clipboard) -> Option<String> {
        (vagolap == Clipboard::DefaultClipboard)
            .then(vagolap_olvas)
            .flatten()
    }
}

/// A program ablaka kijelző nélkül; a platform a hívó tesztszálra érvényes.
pub(crate) fn probaablak() -> Result<(Rc<MinimalSoftwareWindow>, AppWindow), String> {
    let ablak = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Proba(ablak.clone()))).map_err(|h| h.to_string())?;
    let app = AppWindow::new().map_err(|h| h.to_string())?;
    app.set_min_belyegmeret(f32::from(crate::beallitas::MIN_BELYEGMERET));
    app.set_max_belyegmeret(f32::from(crate::beallitas::MAX_BELYEGMERET));
    app.set_ures_racs_felirat(super::URES_RACS_FELIRAT.into());
    app.show().map_err(|h| h.to_string())?;
    ablak.set_size(PhysicalSize::new(SZELES as u32, MAGAS as u32));
    Ok((ablak, app))
}

fn rajz(ablak: &MinimalSoftwareWindow) -> Vec<Rgb8Pixel> {
    let mut puffer = vec![Rgb8Pixel::default(); SZELES * MAGAS];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, SZELES);
    });
    puffer
}

/// A két rajz eltérő képpontjait befoglaló téglalap: bal, fent, jobb, lent.
fn elteres(egyik: &[Rgb8Pixel], masik: &[Rgb8Pixel]) -> Option<(usize, usize, usize, usize)> {
    egyik
        .iter()
        .zip(masik)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| (i % SZELES, i / SZELES))
        .fold(None, |eddig, (x, y)| {
            let (bal, fent, jobb, lent) = eddig.unwrap_or((x, y, x, y));
            Some((bal.min(x), fent.min(y), jobb.max(x), lent.max(y)))
        })
}

/// Igaz, ha a rács belseje (a széli görgetősávok nélkül) teljesen fehér.
fn racs_belseje_ures(kep: &[Rgb8Pixel]) -> bool {
    let (bal, fent, jobb, lent) = RACS;
    (fent + 20..lent - 20)
        .flat_map(|y| (bal + 20..jobb - 20).map(move |x| y * SZELES + x))
        .all(|i| kep[i] == Rgb8Pixel::new(255, 255, 255))
}

#[test]
fn a_felulet_alapbol_rejti_es_a_racs_kozepen_irja_ki() -> Result<(), String> {
    let (ablak, app) = probaablak()?;

    let alap = rajz(&ablak);
    assert!(racs_belseje_ures(&alap), "az üzenet alapból is látszik");

    // viszonyítás: ugyanaz a mondat az állapotsor 12 px-es betűjével
    app.set_allapot(FELIRAT.into());
    let (a_bal, _, a_jobb, _) = elteres(&alap, &rajz(&ablak))
        .ok_or_else(|| "az állapotsor szövege nem jelent meg".to_string())?;
    app.set_allapot("".into());

    app.set_ures_racs_uzenet(true);
    let latszo = rajz(&ablak);
    let (bal, fent, jobb, lent) =
        elteres(&alap, &latszo).ok_or_else(|| "az üzenet nem jelent meg".to_string())?;
    let hol = format!("befoglaló: {bal},{fent} - {jobb},{lent}");
    assert!(bal > RACS.0 && jobb < RACS.2, "kilóg a rácsból; {hol}");
    assert!(lent - fent < 40, "nem egyetlen sor; {hol}");
    assert!(
        (bal + jobb).abs_diff(RACS.0 + RACS.2) <= 12,
        "vízszintesen nincs középen; {hol}"
    );
    assert!(
        (fent + lent).abs_diff(RACS.1 + RACS.3) <= 16,
        "függőlegesen nincs középen; {hol}"
    );
    // A 18 pont 24 px, a 12 px-es alap kétszerese; 18 px-nél csak a másfélszerese volna.
    // A viszonyszám (1,75 és 2,25 között) nem függ a gép betűkészletétől.
    let (szeles, alap_szeles) = (jobb - bal + 1, a_jobb - a_bal + 1);
    assert!(
        (alap_szeles * 7..=alap_szeles * 9).contains(&(szeles * 4)),
        "a felirat nem 18 pontos: {szeles} képpont széles, 12 px-es betűvel {alap_szeles}"
    );

    app.set_ures_racs_uzenet(false);
    assert!(
        racs_belseje_ures(&rajz(&ablak)),
        "az üzenet nem tűnik el, ha a tulajdonság hamis"
    );
    Ok(())
}

#[test]
fn a_megallitott_ora_alatt_az_idozito_nem_jar_le_a_faliora_szerint() -> Result<(), String> {
    let (_ablak, _app) = probaablak()?;
    let lejart = Rc::new(Cell::new(false));
    let idozito = slint::Timer::default();
    let ora = ProbaOra::megallit();
    let lejart_cb = Rc::clone(&lejart);
    idozito.start(
        slint::TimerMode::SingleShot,
        Duration::from_millis(400),
        move || lejart_cb.set(true),
    );

    // a falióra túlhalad a késleltetésen, a megállított próbaóra nem
    std::thread::sleep(Duration::from_millis(450));
    slint::platform::update_timers_and_animations();
    assert!(!lejart.get(), "a megállított óra alatt lejárt az időzítő");

    ora.leptet(Duration::from_millis(400));
    assert!(lejart.get(), "a léptetett óra után nem járt le az időzítő");

    // a visszaindított óra monoton marad
    slint::platform::update_timers_and_animations();
    Ok(())
}
