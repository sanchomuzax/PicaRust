//! Az Időrend nézet bekötésének tesztjei (#375): valódi egér- és billentyűeseményekkel, a
//! menüsor próbapadján. A kártyák sorrendjét és feliratát a kész modellel vetik össze, a
//! kirajzolt kártyát pedig a képernyő képpontjaival.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{mpsc, Arc};

use pr_index::mappa_rendezes::MappaRendezesiSor;
use pr_thumbs::belyegkep::Pixelek;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, Rgb8Pixel};

use super::probapad::{Proba, MAGAS, SZELES};
use crate::albumlista::{self, AlbumLista};
use crate::feladat::Sorban;
use crate::idorend::IdorendDatum;
use crate::idorend::{IdorendModell, Szupercsoportok};
use crate::idorend_felulet::{bekot, ora, Mappaforras, MENUPONT};
use crate::idorend_kartyak::tartalom;
use crate::munkasok::Munka;
use crate::racsmodell::Allapot;
use crate::tipusok::{Foto, Mappa};
use crate::{AppWindow, IdorendAllapot, MenuAllapot};

/// A próbapad mappái szándékosan nem dátumsorrendben: név, dátum, a bélyegképek színe.
const MAPPAK: [(&str, Option<&str>, [u8; 3]); 5] = [
    ("nyaralas", Some("2025-06-14T10:00:00"), [220, 30, 30]),
    ("kert", Some("2024-03-02T09:00:00"), [30, 200, 30]),
    ("ejszaka", None, [30, 30, 220]),
    ("tel", Some("2025-01-20"), [230, 220, 20]),
    ("osz", Some("2026-10-06T12:00:00"), [220, 30, 220]),
];

/// A várt időrend: a dátum nélküli kártya a lista végén.
const IDORENDBEN: [(&str, &str); 5] = [
    ("kert", "Március 2024"),
    ("tel", "Január 2025"),
    ("nyaralas", "Június 2025"),
    ("osz", "Október 2026"),
    ("ejszaka", ""),
];

#[derive(Default)]
struct Forras {
    sorok: Vec<MappaRendezesiSor>,
    albumok: AlbumLista,
    most: Option<IdorendDatum>,
    mutatott: Vec<String>,
    megnyitott: Vec<String>,
    albumban: bool,
}

impl Mappaforras for Forras {
    fn mappa_sorok(&self) -> &[MappaRendezesiSor] {
        &self.sorok
    }

    fn albumlista(&self) -> &AlbumLista {
        &self.albumok
    }

    fn most(&self) -> Option<IdorendDatum> {
        self.most
    }

    fn albumban(&self) -> bool {
        self.albumban
    }

    fn mappa_megnyitva(&mut self, _app: &AppWindow, ut: &str) {
        self.megnyitott.push(ut.to_string());
    }

    fn mappat_mutat(&mut self, _app: &AppWindow, _allapot: &Rc<RefCell<Allapot>>, ut: &str) {
        self.mutatott.push(ut.to_string());
    }
}

struct Pad {
    proba: Proba,
    allapot: Rc<RefCell<Allapot>>,
    forras: Rc<RefCell<Forras>>,
    munkak: Arc<Sorban<Munka>>,
    /// A rács kijelölő kattintásai: kép, Ctrl, Shift.
    kattintott: Rc<RefCell<Vec<(i32, bool, bool)>>>,
    kijeloles_torlesek: Rc<Cell<usize>>,
}

fn mappa_utja(nev: &str) -> PathBuf {
    PathBuf::from("keptar").join(nev)
}

/// A PicasaPy lapja 480 egység magas; ennyi képpont egy egység a próbaablakban.
fn egyseg() -> f32 {
    MAGAS as f32 / 480.0
}

/// A kezelősáv gombjai a PicasaPy `TimelinePanel.qml` helyein (középpontok).
fn kilepes_gomb() -> (f32, f32) {
    (29.0 * egyseg(), 419.5 * egyseg())
}

fn elozo_gomb() -> (f32, f32) {
    (SZELES as f32 / 2.0 - 57.0 * egyseg(), 420.0 * egyseg())
}

fn lejatszas_gomb() -> (f32, f32) {
    (SZELES as f32 / 2.0, 420.0 * egyseg())
}

fn kovetkezo_gomb() -> (f32, f32) {
    (SZELES as f32 / 2.0 + 55.0 * egyseg(), 420.0 * egyseg())
}

/// A dátumsáv egy pontja: 244 egység széles, középen.
fn savon(arany: f32) -> (f32, f32) {
    (
        SZELES as f32 / 2.0 + (arany * 244.0 - 122.0) * egyseg(),
        466.0 * egyseg(),
    )
}

/// A fókuszban álló kártya közepe (a PicasaPy görbéjén x=0,666 és y=0,747).
const FOKUSZ: (usize, usize) = (666, 508);

impl Pad {
    fn uj() -> Result<Self, String> {
        Self::mappakkal(&MAPPAK)
    }

    fn mappakkal(mappak: &[(&str, Option<&str>, [u8; 3])]) -> Result<Self, String> {
        Self::mappakkal_es_keppel(mappak, 2)
    }

    fn mappakkal_es_keppel(
        mappak: &[(&str, Option<&str>, [u8; 3])],
        kep_per_mappa: usize,
    ) -> Result<Self, String> {
        let proba = Proba::uj()?;
        let munkak = Arc::new(Sorban::uj());
        let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::clone(&munkak))));
        let mut sorok = Vec::new();
        for (nev, datum, _) in mappak {
            let ut = mappa_utja(nev);
            let fotok: Vec<Foto> = (1..=kep_per_mappa)
                .map(|i| Foto {
                    ut: ut.join(format!("{i}.jpg")),
                    meret: i as u64,
                    mtime_ns: 0,
                })
                .collect();
            let db = fotok.len();
            allapot.borrow_mut().hozzaad(
                Mappa {
                    ut: ut.clone(),
                    nev: (*nev).to_string(),
                    fotok,
                },
                db,
            );
            sorok.push(MappaRendezesiSor {
                nev: (*nev).to_string(),
                ut: ut.to_string_lossy().into_owned(),
                kep_db: u64::try_from(db).unwrap_or(0),
                datum: datum.map(str::to_string),
                osszmeret: 0,
                utolso_valtozas: 0,
                kategoria: None,
            });
        }
        let forras = Rc::new(RefCell::new(Forras {
            sorok,
            albumok: albumlista::osszeallit(&[], 0),
            most: None,
            mutatott: Vec::new(),
            megnyitott: Vec::new(),
            albumban: false,
        }));
        bekot(&proba.app, &allapot, &forras);
        let (ki, _be) = mpsc::channel();
        let _dia = crate::diavetites_felulet::bekot(&proba.app, &allapot, None, &ki);
        let kattintott = Rc::new(RefCell::new(Vec::new()));
        let jegyzet = Rc::clone(&kattintott);
        proba.app.on_kep_kattintas(move |id, ctrl, shift| {
            jegyzet.borrow_mut().push((id, ctrl, shift));
        });
        let kijeloles_torlesek = Rc::new(Cell::new(0));
        let torles = Rc::clone(&kijeloles_torlesek);
        proba.app.on_kijeloles_torles(move || {
            torles.set(torles.get() + 1);
        });
        Ok(Self {
            proba,
            allapot,
            forras,
            munkak,
            kattintott,
            kijeloles_torlesek,
        })
    }

    fn felulet(&self) -> IdorendAllapot<'_> {
        self.proba.app.global::<IdorendAllapot>()
    }

    fn nyitva(&self) -> bool {
        self.felulet().get_nyitva()
    }

    fn kijelolt(&self) -> i32 {
        self.felulet().get_kijelolt()
    }

    /// A Nézet ▸ Időrend tételre kattint.
    fn menubol_nyit(&self) -> Result<(), String> {
        let sorok = self.proba.menut_nyit(2)?;
        let tetel = self.proba.keresd(&sorok, MENUPONT)?;
        self.proba.sorra_kattint(&tetel);
        self.proba.rajz();
        Ok(())
    }

    fn nyitva_varva(&self) -> Result<(), String> {
        self.menubol_nyit()?;
        if !self.nyitva() {
            return Err("a menüpont nem nyitotta meg az Időrendet".to_string());
        }
        Ok(())
    }

    /// Teljes képernyős könyvtárban nincs menüsor (#1001): a tétel kattintás nélkül választódik.
    fn teljes_kepernyorol_nyit(&self) -> Result<(), String> {
        self.proba.app.window().set_fullscreen(true);
        self.proba
            .app
            .global::<MenuAllapot>()
            .invoke_valaszt(MENUPONT.into());
        self.proba.rajz();
        if !self.nyitva() {
            return Err("a menütétel nem nyitotta meg az Időrendet".to_string());
        }
        Ok(())
    }

    fn kattint(&self, (x, y): (f32, f32)) {
        self.proba.kattint(x, y);
    }

    fn gorget(&self, delta_y: f32) {
        self.proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(500.0, 200.0),
                delta_x: 0.0,
                delta_y,
            });
        self.proba.rajz();
    }

    fn lenyom(&self, (x, y): (f32, f32)) {
        self.proba.mutat(x, y);
        self.proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerPressed {
                position: LogicalPosition::new(x, y),
                button: PointerEventButton::Left,
            });
        self.proba.rajz();
    }

    fn mozgat(&self, (x, y): (f32, f32)) {
        self.proba.mutat(x, y);
        self.proba.rajz();
    }

    fn felenged(&self, (x, y): (f32, f32)) {
        self.proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerReleased {
                position: LogicalPosition::new(x, y),
                button: PointerEventButton::Left,
            });
        self.proba.rajz();
    }

    fn huz(&self, honnan: (f32, f32), hova: (f32, f32)) {
        self.lenyom(honnan);
        self.mozgat(hova);
        self.felenged(hova);
    }

    /// Minden mappa bélyegképe megérkezik a háttérből, egyszínűen.
    fn kepek_megjonnek(&self) -> Result<(), String> {
        let mut allapot = self.allapot.borrow_mut();
        let fotok = allapot.fotok.clone();
        for (id, foto) in fotok.iter().enumerate() {
            let (_, _, szin) = MAPPAK
                .get(id / 2)
                .ok_or_else(|| format!("nincs színe a képnek: {id}"))?;
            let pixelek = Pixelek {
                szel: 16,
                mag: 16,
                rgb: szin.repeat(16 * 16),
            };
            allapot.kep_erkezett(id, foto, Some(pixelek));
        }
        Ok(())
    }

    /// A körhinta mozgásának és átúszásának végére lépteti az órát.
    fn beall(&self) {
        for _ in 0..2 {
            ora::leptet(5.0);
            self.felulet().invoke_utem();
        }
        self.proba.rajz();
    }

    /// Billentyű, majd a mozgás vége.
    fn lep(&self, billentyu: &str) -> Result<(), String> {
        self.proba.billentyuzik(billentyu)?;
        self.beall();
        Ok(())
    }

    /// Megvárja a hiányzó bélyegképeket figyelő ütemet.
    fn var(&self) -> Vec<Rgb8Pixel> {
        std::thread::sleep(std::time::Duration::from_millis(150));
        self.proba.rajz();
        self.proba.rajz()
    }

    fn fokusz_szine(&self) -> Result<[u8; 3], String> {
        let rajz = self.proba.rajz();
        let pont = rajz
            .get(FOKUSZ.1 * SZELES + FOKUSZ.0)
            .ok_or("a fókuszpont kilóg a rajzból")?;
        Ok([pont.r, pont.g, pont.b])
    }

    fn modell(&self) -> Result<IdorendModell, String> {
        let db = self.allapot.borrow().fotok.len();
        IdorendModell::uj(
            db,
            tartalom(
                &self.forras.borrow().sorok,
                &self.forras.borrow().albumok,
                None,
            )
            .forrasok,
            &Szupercsoportok::repository_bol([]),
        )
        .map_err(|hiba| hiba.to_string())
    }
}

#[test]
fn a_menupontra_teljes_kepernyon_megnyilik() -> Result<(), String> {
    let pad = Pad::uj()?;
    assert!(!pad.nyitva());
    assert!(!pad.proba.app.window().is_fullscreen());
    pad.menubol_nyit()?;
    assert!(pad.nyitva(), "a menüpont nem nyitotta meg");
    assert!(pad.proba.app.window().is_fullscreen());
    assert_eq!(pad.kijelolt(), 0);
    assert_eq!(pad.felulet().get_nev(), "kert");
    assert_eq!(pad.proba.nyitott(), -1, "a menü nyitva maradt");
    // a sötétszürke fedőkép a menüsort is eltakarja
    let rajz = pad.proba.rajz();
    assert_eq!(rajz[5 * SZELES + 5], Rgb8Pixel::new(138, 138, 138));
    Ok(())
}

#[test]
fn a_ctrl_5_megnyitja_es_ujra_lenyomva_bezarja() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.proba.billentyuzik("Ctrl+5")?;
    assert!(pad.nyitva(), "a Ctrl+5 nem nyitotta meg");
    pad.proba.billentyuzik("Ctrl+5")?;
    assert!(!pad.nyitva(), "a második Ctrl+5 nem zárta be");
    assert_eq!(pad.proba.visszak.get(), 0);
    Ok(())
}

#[test]
fn a_nyilbillentyuk_lapoznak_es_a_szeleken_megallnak() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    for (billentyu, vart) in [
        ("Left", 0),
        ("Right", 1),
        ("Right", 2),
        ("Left", 1),
        ("Right", 2),
        ("Right", 3),
        ("Right", 4),
        ("Right", 4),
    ] {
        pad.lep(billentyu)?;
        assert_eq!(pad.kijelolt(), vart, "{billentyu}");
    }
    // a fel és a le ugyanaz, mint a bal és a jobb
    pad.proba.leut(slint::platform::Key::UpArrow.into());
    pad.beall();
    assert_eq!(pad.kijelolt(), 3);
    pad.proba.leut(slint::platform::Key::DownArrow.into());
    pad.beall();
    assert_eq!(pad.kijelolt(), 4);
    Ok(())
}

#[test]
fn a_lapozogombok_es_a_gorgo_lapoz() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    pad.kattint(kovetkezo_gomb());
    pad.kattint(kovetkezo_gomb());
    pad.beall();
    assert_eq!(pad.kijelolt(), 2);
    pad.kattint(elozo_gomb());
    pad.beall();
    assert_eq!(pad.kijelolt(), 1);
    pad.gorget(60.0);
    pad.beall();
    assert_eq!(pad.kijelolt(), 2);
    pad.gorget(-60.0);
    pad.beall();
    assert_eq!(pad.kijelolt(), 1);
    Ok(())
}

#[test]
fn a_kartyak_sorrendje_es_felirata_a_modelle() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    let modell = pad.modell()?;
    let nevek: Vec<&str> = modell.kartyak().iter().map(|k| k.nev()).collect();
    assert_eq!(nevek, IDORENDBEN.map(|(nev, _)| nev));
    for (sorszam, (nev, felirat)) in IDORENDBEN.iter().enumerate() {
        assert_eq!(pad.kijelolt(), sorszam as i32);
        assert_eq!(pad.felulet().get_nev(), *nev);
        assert_eq!(pad.felulet().get_datum(), *felirat);
        assert_eq!(pad.felulet().get_elso_datum(), "Március 2024");
        assert_eq!(pad.felulet().get_utolso_datum(), "Október 2026");
        pad.lep("Right")?;
    }
    assert!(
        pad.felulet().get_pontok().row_count() > 1,
        "a dátumsávon nincsenek pontok"
    );
    Ok(())
}

#[test]
fn a_fokuszban_a_kivalasztott_mappa_kepe_latszik() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    // a képek még nem érkeztek meg: a kártyakeret szürke helyőrzője látszik
    assert_eq!(pad.fokusz_szine()?, [119, 119, 119]);
    pad.kepek_megjonnek()?;
    pad.var();
    assert_eq!(pad.fokusz_szine()?, [30, 200, 30], "kert");
    pad.lep("Right")?;
    pad.var();
    assert_eq!(pad.fokusz_szine()?, [230, 220, 20], "tel");
    Ok(())
}

#[test]
fn a_boritokepeket_a_hattersorbol_keri_a_kivalasztottat_elsonek() -> Result<(), String> {
    let pad = Pad::uj()?;
    while pad.munkak.kivesz_surgos().is_some() {}
    pad.nyitva_varva()?;
    let mut kertek = Vec::new();
    while let Some(munka) = pad.munkak.kivesz_surgos() {
        assert!(munka.mutat);
        kertek.push(munka.foto.ut);
    }
    assert_eq!(kertek.len(), 10, "mind a tíz kép kell: {kertek:?}");
    assert!(
        kertek[0].starts_with(mappa_utja("kert")),
        "elsőnek a fókuszban álló mappa képe kell: {kertek:?}"
    );
    Ok(())
}

#[test]
fn a_datumsav_huzasa_a_modell_szerint_lapoz() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    for arany in [1.0_f32, 0.0, 0.2] {
        let mut modell = pad.modell()?;
        modell.huzas(f64::from(arany));
        modell.felengedes();
        pad.huz(savon(0.5), savon(arany));
        pad.beall();
        assert_eq!(
            Some(pad.kijelolt() as usize),
            modell.kijelolt_index(),
            "arány: {arany}"
        );
    }
    Ok(())
}

#[test]
fn a_datumsav_huvelyke_kerek() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    let rajz = pad.proba.rajz();
    // a hüvelyk befoglaló négyzetének sarka a korongon kívül van: ott a sáv háttere látszik
    assert_eq!(rajz[671 * SZELES + 334], Rgb8Pixel::new(186, 186, 186));
    assert_ne!(rajz[655 * SZELES + 323], Rgb8Pixel::new(186, 186, 186));
    Ok(())
}

#[test]
fn a_kartyara_kattintva_odalapoz() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    // a fókusz utáni kártya a görbén x=0,823 és y=0,736
    pad.kattint((825.0, 500.0));
    pad.beall();
    assert_eq!(pad.kijelolt(), 1);
    // az üres háttér nem lapoz
    pad.kattint((900.0, 60.0));
    pad.beall();
    assert_eq!(pad.kijelolt(), 1);
    Ok(())
}

#[test]
fn az_esc_kilep_es_a_kivalasztott_mappara_visz() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    pad.lep("Right")?;
    pad.proba.billentyuzik("Esc")?;
    assert!(!pad.nyitva());
    assert!(!pad.proba.app.window().is_fullscreen());
    assert_eq!(
        pad.forras.borrow().mutatott,
        [mappa_utja("tel").to_string_lossy().into_owned()]
    );
    // a mappa megnyitása törli az olvasatlan jelölést (#502)
    assert_eq!(
        pad.forras.borrow().megnyitott,
        [mappa_utja("tel").to_string_lossy().into_owned()]
    );
    // a mappa első képe kijelölve, mint a PicasaPyban
    assert_eq!(*pad.kattintott.borrow(), [(6, false, false)]);
    assert_eq!(
        pad.proba.visszak.get(),
        0,
        "az Esc a könyvtárhoz is eljutott"
    );
    Ok(())
}

#[test]
fn az_albumnezetbol_kilepve_is_megnyitottnak_szamit_a_mappa() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.forras.borrow_mut().albumban = true;
    pad.nyitva_varva()?;
    pad.lep("Right")?;
    pad.proba.billentyuzik("Esc")?;
    assert!(!pad.nyitva());
    // az albumnézet saját ága viszi a mappára, de a jelölés itt is törlődik
    assert!(pad.forras.borrow().mutatott.is_empty());
    assert_eq!(
        pad.forras.borrow().megnyitott,
        [mappa_utja("tel").to_string_lossy().into_owned()]
    );
    Ok(())
}

#[test]
fn a_kilepes_gomb_is_visszavisz_es_a_teljes_kepernyo_megmarad() -> Result<(), String> {
    let pad = Pad::uj()?;
    // aki eleve teljes képernyőn volt, az ott is marad
    pad.teljes_kepernyorol_nyit()?;
    pad.kattint(kilepes_gomb());
    assert!(!pad.nyitva());
    assert!(pad.proba.app.window().is_fullscreen());
    assert_eq!(pad.forras.borrow().mutatott.len(), 1);
    Ok(())
}

#[test]
fn kilepes_utan_az_esemenyek_nem_hatnak_az_idorendre() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    pad.lep("Right")?;
    pad.proba.billentyuzik("Esc")?;
    let kijelolt = pad.kijelolt();
    for billentyu in ["Right", "Left", "Right"] {
        pad.proba.billentyuzik(billentyu)?;
    }
    pad.gorget(60.0);
    pad.kattint(kovetkezo_gomb());
    pad.kattint(kilepes_gomb());
    pad.huz(savon(0.0), savon(1.0));
    pad.felulet().invoke_lapozas(1);
    pad.felulet().invoke_frissites();
    assert!(!pad.nyitva());
    assert_eq!(pad.kijelolt(), kijelolt);
    assert_eq!(pad.forras.borrow().mutatott.len(), 1);
    // a billentyűk megint a könyvtáré
    pad.proba.billentyuzik("Ctrl+End")?;
    assert_eq!(*pad.proba.konyvtar_szelek.borrow(), [true]);
    Ok(())
}

#[test]
fn nyitva_a_konyvtar_nem_kap_billentyut_es_kattintast() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    let elotte = pad.proba.lenyomat();
    for billentyu in ["Ctrl+End", "Ctrl+Home", "Ctrl+A", "Enter"] {
        pad.proba.billentyuzik(billentyu)?;
    }
    // az oldalsáv első mappasora és a menüsor Fájl címe alatta van
    pad.kattint((60.0, 62.0));
    pad.proba.sorra_kattint(&pad.proba.cimek[0].clone());
    assert_eq!(pad.proba.lenyomat(), elotte);
    assert_eq!(pad.proba.nyitott(), -1);
    assert!(pad.nyitva());
    Ok(())
}

#[test]
fn a_jelenet_koveti_az_ablak_meretet() -> Result<(), String> {
    let pad = Pad::uj()?;
    // megérkezett képekkel nincs ütem, amely véletlenül pótolná az újrarajzolást
    pad.kepek_megjonnek()?;
    // a rendszer a teljes képernyős átméretezést a nézet elemeinek létrejötte előtt is hozhatja
    pad.felulet().invoke_kapcsol();
    for (szel, mag) in [(800, 600), (1000, 680)] {
        pad.proba
            .ablak
            .set_size(slint::PhysicalSize::new(szel, mag));
        pad.var();
        let meret = pad.felulet().get_jelenet().size();
        assert_eq!((meret.width, meret.height), (szel, mag));
    }
    Ok(())
}

#[test]
fn kep_nelkul_uzenetet_mutat_es_nem_nyilik_meg() -> Result<(), String> {
    // a futó PicasaPy üres képtárnál Ctrl+5-re nem nyit nézetet, csak a borostyán sávot mutatja
    // (`MainTimeline.qml` `toggleTimeline`, `test_idorend_7323.py`);
    // egy tesztben csak egy ablak lehet, ezért a billentyű és a menü ugyanazon megy
    const BEZARAS: (f32, f32) = (730.0, 79.0);
    let pad = Pad::mappakkal(&[])?;
    pad.proba.billentyuzik("Ctrl+5")?;
    assert!(!pad.nyitva());
    assert!(!pad.felulet().get_uzenet().is_empty());
    let rajz = pad.proba.rajz();
    assert_eq!(rajz[63 * SZELES + 240], Rgb8Pixel::new(0xb7, 0x79, 0x1f));
    // a sáv maga nem zár, csak a Bezárás gombja
    pad.kattint((300.0, 79.0));
    assert!(!pad.felulet().get_uzenet().is_empty());
    pad.kattint(BEZARAS);
    assert_eq!(pad.felulet().get_uzenet(), "");
    pad.menubol_nyit()?;
    assert!(!pad.nyitva());
    assert!(!pad.proba.app.window().is_fullscreen());
    // a PicasaPy üzenete szó szerint
    assert_eq!(
        pad.felulet().get_uzenet(),
        "A művelet elvégzéséhez a képtálcán elemeknek kell lenniük."
    );
    pad.kattint(BEZARAS);
    assert_eq!(pad.felulet().get_uzenet(), "");
    Ok(())
}

#[test]
fn a_nezoben_sem_a_menupont_sem_a_billentyu_nem_nyit() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.proba.app.set_nezo_nyitva(true);
    pad.proba.rajz();
    pad.menubol_nyit()?;
    assert!(!pad.nyitva(), "a tiltott menüpont megnyitotta");
    pad.proba.billentyuzik("Esc")?;
    pad.proba.app.set_nezo_nyitva(true);
    pad.proba.billentyuzik("Ctrl+5")?;
    assert!(!pad.nyitva(), "a Ctrl+5 a nézőből megnyitotta");
    Ok(())
}

#[test]
fn a_kepernyokep_mod_nyitva_rajzolja_az_idorendet() -> Result<(), String> {
    let alap = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("picarust-idorend-{}", std::process::id()));
    let mappa = alap.join("keptar").join("egy");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    image::RgbImage::from_pixel(120, 180, image::Rgb([20, 180, 70]))
        .save(mappa.join("a.png"))
        .map_err(|h| h.to_string())?;
    let cel = crate::kepernyokep::KepernyokepCel {
        gyoker: alap.join("keptar"),
        gyorstar: alap.join("gyorstar"),
        kimenet: alap.join("idorend.png"),
        szelesseg: SZELES as u32,
        magassag: MAGAS as u32,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: crate::belyegfelirat::ALAPMOD.to_string(),
    };
    let eredmeny = std::thread::spawn(move || {
        crate::kepernyokep::keszit_menuvel(&cel, Some(MENUPONT))
            .and_then(|()| image::open(&cel.kimenet).map_err(|h| h.to_string()))
    })
    .join()
    .map_err(|_| "a képernyőkép-készítő tesztszál pánikolt".to_string());
    std::fs::remove_dir_all(&alap).map_err(|h| h.to_string())?;

    let kep = eredmeny??.into_rgb8();
    assert_eq!(*kep.get_pixel(5, 5), image::Rgb([138, 138, 138]));
    let image::Rgb([r, g, b]) = *kep.get_pixel(FOKUSZ.0 as u32, FOKUSZ.1 as u32);
    assert!(
        g > 140 && r < 80 && b < 120,
        "a fókuszban nem a mappa képe látszik: ({r}, {g}, {b})"
    );
    Ok(())
}

#[path = "idorend_viselkedes_tesztek.rs"]
mod viselkedes;

#[path = "idorend_mozgas_felulet_tesztek.rs"]
mod mozgasa;
