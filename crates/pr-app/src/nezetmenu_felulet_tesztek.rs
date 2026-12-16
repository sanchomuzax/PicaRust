//! A Nézet ▸ Mappanézet menü 13 tételének viselkedése valódi egérkattintással (#342):
//! a teszt a hasáb fejlécének menügombját, majd a tételt nyomja meg, és a felület állapotát
//! olvassa.

use pr_index::Index;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{LogicalPosition, Model, Rgb8Pixel};

use super::mappalista_felulet_tesztek::{rajz, teszt_mappa, TesztGyorstar};
use super::*;
use crate::mappalista_nezet::RendszerMappak;
use crate::ures_allapot::tesztek::probaablak;
use crate::NezetMenuAllapot;

// a menü tételeinek közepe az `oldalsav.slint` elrendezése szerint, a 29 képpontos menüsor alatt;
// a menügomb a hasáb Mappák fejlécének jobb szélén van
const NEZET_GOMB_X: f32 = 218.0;
const LAPOS: (f32, f32) = (334.0, 67.0);
pub(super) const FA: (f32, f32) = (334.0, 90.0);
const DATUM: (f32, f32) = (334.0, 115.0);
const VALTOZAS: (f32, f32) = (334.0, 138.0);
const MERET: (f32, f32) = (334.0, 161.0);
const NEV: (f32, f32) = (334.0, 184.0);
const FORDITOTT: (f32, f32) = (334.0, 207.0);
const GYORSMENU: (f32, f32) = (334.0, 232.0);
const INDEXKEPEK: (f32, f32) = (334.0, 257.0);
const EGYSZERUSITETT: (f32, f32) = (334.0, 280.0);
const ASZTAL: (f32, f32) = (563.0, 240.0);
const DOKUMENTUMOK: (f32, f32) = (563.0, 263.0);
const KEPEK: (f32, f32) = (563.0, 286.0);
const SAJATGEP: (f32, f32) = (563.0, 311.0);

/// A mappasorok a fejléc alatt, 22 képpontonként; a lista alja az állapotsor teteje.
const LISTA_ALJA: usize = 656;
const SOR_MAGASSAG: f32 = 22.0;
const KIJELOLES: Rgb8Pixel = Rgb8Pixel {
    r: 0x25,
    g: 0x64,
    b: 0x8b,
};

// 2020-09-13, 2022-03-01, 2023-07-01, 2024-05-01, 2025-01-15
const T2020: i128 = 1_600_000_000_000_000_000;
const T2022: i128 = 1_646_092_800_000_000_000;
const T2023: i128 = 1_688_169_600_000_000_000;
const T2024: i128 = 1_714_521_600_000_000_000;
const T2025: i128 = 1_736_899_200_000_000_000;

/// A nézetmenü gombja: a Mappák fejléce az Albumok szakasz alatt van (#362).
pub(super) fn nezet_gomb_pontja(app: &AppWindow) -> (f32, f32) {
    (NEZET_GOMB_X, app.get_mappafejlec_y() + 11.0)
}

struct Proba {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    _gyorstar: TesztGyorstar,
}

/// A felületnek a menü által változtatható állapota.
#[derive(Debug, PartialEq)]
struct Pillanat {
    fa: bool,
    fejlec: String,
    menu: NezetMenuAllapot,
    sorok: Vec<(String, i32, i32, bool, bool)>,
    aktiv: i32,
    racs_gorgetes: f32,
}

/// Négy képes mappa, mindegyik rendezés más sorrendet ad; az Asztalon nincs kép.
fn alap_mappak() -> Vec<Mappa> {
    vec![
        teszt_mappa("/teszt/keptar/zeta", vec![(60, T2022), (40, T2025)]),
        teszt_mappa("/teszt/keptar/alpha/egy", vec![(500, T2024)]),
        teszt_mappa("/teszt/keptar/beta/ketto", vec![(200, T2023), (50, T2023)]),
        teszt_mappa("/teszt/Kepek/nyar", vec![(300, T2020)]),
    ]
}

impl Proba {
    fn uj(nev: &str, mappak: Vec<Mappa>, figyelt: &[&str]) -> Result<Self, String> {
        let gyorstar = TesztGyorstar::uj(nev)?;
        let (ablak, app) = probaablak()?;
        // a gyökér minden próbamappa őse, különben a mappafigyelő kivenné a kívül esőket
        let mut kezelo = Kezelo::teszt_uj(
            &app,
            PathBuf::from("/teszt"),
            gyorstar.0.clone(),
            RendszerMappak {
                desktop: Some("/teszt/Asztal".to_owned()),
                mydocs: Some("/teszt/Dokumentumok".to_owned()),
                mypics: Some("/teszt/Kepek".to_owned()),
            },
            figyelt.iter().map(|&ut| ut.to_owned()).collect(),
        );
        kezelo.teszt_betolt(&app, mappak)?;
        let proba = Self {
            ablak,
            app,
            kezelo,
            _gyorstar: gyorstar,
        };
        rajz(&proba.ablak);
        Ok(proba)
    }

    fn kattint(&mut self, pont: (f32, f32)) {
        rajz(&self.ablak);
        self.egerkattintas(pont);
        rajz(&self.ablak);
    }

    /// Két gyors kattintás ugyanoda. Közben nincs rajzolás: a hibakereső fordítás
    /// szoftveres rajzolása hosszabb lehet a dupla kattintás 500 ms-os ablakánál.
    fn dupla_kattint(&mut self, pont: (f32, f32)) {
        rajz(&self.ablak);
        self.egerkattintas(pont);
        self.egerkattintas(pont);
        rajz(&self.ablak);
    }

    /// Egy lenyomás és felengedés: a görgethető lista a lenyomást késleltetve adja
    /// tovább, ezért a felengedés előtt a késleltetés lejár.
    fn egerkattintas(&mut self, (x, y): (f32, f32)) {
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        std::thread::sleep(Duration::from_millis(120));
        slint::platform::update_timers_and_animations();
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
        self.kezelo.utem(&self.app);
    }

    fn lista_teteje(&self) -> usize {
        (self.app.get_mappafejlec_y() + SOR_MAGASSAG).round() as usize
    }

    fn menu(&mut self, tetel: (f32, f32)) {
        let gomb = nezet_gomb_pontja(&self.app);
        self.kattint(gomb);
        self.kattint(tetel);
    }

    fn gyorsmappa(&mut self, tetel: (f32, f32)) {
        let gomb = nezet_gomb_pontja(&self.app);
        self.kattint(gomb);
        self.kattint(GYORSMENU);
        self.kattint(tetel);
    }

    fn elemek(&self) -> Vec<MappaElem> {
        let lista = self.kezelo.oldalsav_lista();
        (0..lista.row_count())
            .filter_map(|i| lista.row_data(i))
            .collect()
    }

    fn nevek(&self) -> Vec<String> {
        self.elemek().iter().map(|e| e.nev.to_string()).collect()
    }

    fn mappa_nevek(&self) -> Vec<String> {
        self.elemek()
            .iter()
            .filter(|e| e.fajta == "folder")
            .map(|e| e.nev.to_string())
            .collect()
    }

    fn sor_helye(&self, nev: &str) -> Result<usize, String> {
        self.nevek()
            .iter()
            .position(|n| n == nev)
            .ok_or_else(|| format!("nincs ilyen sor: {nev} ({:?})", self.nevek()))
    }

    /// A kijelölt sor útvonala, ha van kijelölés.
    fn kijelolt_ut(&self) -> Option<String> {
        let index = usize::try_from(self.app.get_aktiv_mappa()).ok()?;
        self.elemek().get(index).map(|e| e.ut.to_string())
    }

    /// Igaz, ha a kijelölés színe a mappalista látható területén ténylegesen kirajzolódik.
    fn kijeloles_latszik(&self) -> bool {
        let kep = rajz(&self.ablak);
        let szeles = self.ablak.size().width as usize;
        (self.lista_teteje()..LISTA_ALJA).any(|y| kep[y * szeles + 2] == KIJELOLES)
    }

    /// A `nev` sorának közepe `x` vízszintes helyen, görgetés nélküli listánál.
    fn sor_pontja(&self, nev: &str, x: f32) -> Result<(f32, f32), String> {
        let index = u16::try_from(self.sor_helye(nev)?).map_err(|h| h.to_string())?;
        let y = self.lista_teteje() as f32 + f32::from(index) * SOR_MAGASSAG + SOR_MAGASSAG / 2.0;
        Ok((x, y))
    }

    /// A fa nyilának vízszintes közepe az adott sorban.
    fn nyil_pontja(&self, nev: &str) -> Result<(f32, f32), String> {
        let index = self.sor_helye(nev)?;
        let melyseg = self.elemek()[index].melyseg;
        let melyseg = u16::try_from(melyseg).map_err(|h| h.to_string())?;
        self.sor_pontja(nev, 12.0 + f32::from(melyseg) * 17.0)
    }

    /// Igaz, ha a téglalapban van a sor hátterétől eltérő képpont: a jel kirajzolódott.
    /// A hátteret soronként a `minta_x` oszlop adja (a fejléc háttere átmenetes).
    fn van_rajzolat(&self, minta_x: usize, x: std::ops::Range<usize>, teto: usize) -> bool {
        let kep = rajz(&self.ablak);
        let szeles = self.ablak.size().width as usize;
        (teto + 1..teto + 21).any(|y| {
            x.clone()
                .any(|x| kep[y * szeles + x] != kep[y * szeles + minta_x])
        })
    }

    fn pillanat(&self) -> Pillanat {
        Pillanat {
            fa: self.app.get_fa_nezet(),
            fejlec: self.app.get_mappafejlec().to_string(),
            menu: self.app.get_nezet_menu(),
            sorok: self
                .elemek()
                .iter()
                .map(|e| (e.nev.to_string(), e.db, e.melyseg, e.kibontva, e.van_borito))
                .collect(),
            aktiv: self.app.get_aktiv_mappa(),
            racs_gorgetes: self.app.get_gorgetes(),
        }
    }
}

#[test]
fn a_ket_nezetmod_tetele_atvaltja_az_oldalsavot_a_rogzitett_fejlecekkel() -> Result<(), String> {
    let mut p = Proba::uj("nezetmod", alap_mappak(), &[])?;
    assert_eq!(p.app.get_mappafejlec().as_str(), "Alapértelmezett nézet");

    p.menu(FA);
    assert!(p.app.get_fa_nezet());
    assert_eq!(p.app.get_mappafejlec().as_str(), "Sajátgép");
    let menu = p.app.get_nezet_menu();
    assert!(menu.tree_pipa && !menu.flat_pipa);
    assert_eq!(p.elemek()[0].fajta.as_str(), "root");
    assert!(
        !p.app.get_nezet_menu_nyitva(),
        "a választás bezárja a menüt"
    );

    p.menu(LAPOS);
    assert!(!p.app.get_fa_nezet());
    assert_eq!(p.app.get_mappafejlec().as_str(), "Alapértelmezett nézet");
    let menu = p.app.get_nezet_menu();
    assert!(menu.flat_pipa && !menu.tree_pipa);
    assert!(p
        .elemek()
        .iter()
        .all(|e| e.fajta != "root" && e.melyseg == 0));
    Ok(())
}

#[test]
fn a_negy_rendezo_tetel_es_a_forditas_a_modell_sorrendjet_adja() -> Result<(), String> {
    let mut p = Proba::uj("rendezes", alap_mappak(), &[])?;
    // a rács görgetése rendezéskor megmarad (picasa-mappanezet.md 4.4)
    p.app.set_gorgetes(-100.0);

    p.menu(NEV);
    assert!(p.app.get_nezet_menu().sort_name_pipa);
    assert_eq!(p.nevek(), ["egy", "ketto", "nyar", "zeta"]);

    p.menu(MERET);
    assert!(p.app.get_nezet_menu().sort_size_pipa);
    assert!(!p.app.get_nezet_menu().sort_name_pipa);
    assert_eq!(p.nevek(), ["egy", "nyar", "ketto", "zeta"]);

    p.menu(VALTOZAS);
    assert!(p.app.get_nezet_menu().sort_recent_pipa);
    assert_eq!(p.mappa_nevek(), ["zeta", "egy", "ketto", "nyar"]);
    assert!(p.nevek().iter().any(|n| n.starts_with("Frissítve ")));

    p.menu(DATUM);
    assert!(p.app.get_nezet_menu().sort_date_pipa);
    assert_eq!(
        p.nevek(),
        ["egy", "2023", "ketto", "2022", "zeta", "2020", "nyar"]
    );

    p.menu(FORDITOTT);
    assert!(p.app.get_nezet_menu().sort_reverse_pipa);
    assert_eq!(p.mappa_nevek(), ["nyar", "zeta", "ketto", "egy"]);
    p.menu(FORDITOTT);
    assert!(!p.app.get_nezet_menu().sort_reverse_pipa);
    assert_eq!(p.mappa_nevek(), ["egy", "ketto", "zeta", "nyar"]);

    assert_eq!(p.app.get_gorgetes(), -100.0);
    Ok(())
}

#[test]
fn az_indexkep_tetel_a_pipat_es_a_boritokat_kapcsolja() -> Result<(), String> {
    let mut p = Proba::uj("indexkep", alap_mappak(), &[])?;
    {
        let mut ok = p.kezelo.oldalsav_kezelo.borrow_mut();
        ok.borito_erkezett("/teszt/keptar/zeta".to_owned(), Image::default());
        ok.szinkronizal(&p.app);
    }
    let van_borito = |p: &Proba| p.elemek().iter().any(|e| e.van_borito);
    let elobb = (p.app.get_nezet_menu().album_thumbs_pipa, van_borito(&p));
    assert_eq!(elobb.0, elobb.1, "a borító a pipát követi");

    p.menu(INDEXKEPEK);
    assert_eq!(p.app.get_nezet_menu().album_thumbs_pipa, !elobb.0);
    assert_eq!(van_borito(&p), !elobb.1);

    p.menu(INDEXKEPEK);
    assert_eq!(p.app.get_nezet_menu().album_thumbs_pipa, elobb.0);
    assert_eq!(van_borito(&p), elobb.1);
    Ok(())
}

#[test]
fn az_egyszerusitett_tetel_a_figyelt_agakra_es_a_rendszermappakra_szukit() -> Result<(), String> {
    let mut p = Proba::uj("egyszeru", alap_mappak(), &["/teszt/keptar/beta"])?;
    p.menu(FA);
    assert!(p.nevek().iter().any(|n| n == "keptar"));

    p.menu(EGYSZERUSITETT);
    assert!(p.app.get_nezet_menu().simplified_pipa);
    assert_eq!(p.app.get_mappafejlec().as_str(), "Sajátgép");
    // a felső szint számít: a teljes fában kinyitott ág (Kepek) itt is nyitva marad
    let felso_szint: Vec<String> = p
        .elemek()
        .iter()
        .filter(|e| e.melyseg <= 1)
        .map(|e| e.nev.to_string())
        .collect();
    assert_eq!(
        felso_szint,
        ["Sajátgép", "beta/ketto", "Kepek", "Dokumentumok", "Asztal"]
    );

    p.menu(EGYSZERUSITETT);
    assert!(!p.app.get_nezet_menu().simplified_pipa);
    assert!(p.nevek().iter().any(|n| n == "keptar"));
    Ok(())
}

#[test]
fn a_gyorsmappa_tetelei_a_cel_sorat_mutatjak_es_jelolik_ki() -> Result<(), String> {
    let mut mappak = alap_mappak();
    mappak.push(teszt_mappa("/teszt/Asztal/fotok", vec![(10, T2020)]));
    mappak.push(teszt_mappa("/teszt/Dokumentumok/iratok", vec![(10, T2020)]));
    let mut p = Proba::uj("gyorsmappa", mappak, &[])?;

    for (tetel, ut, nev) in [
        (ASZTAL, "/teszt/Asztal", "Asztal"),
        (DOKUMENTUMOK, "/teszt/Dokumentumok", "Dokumentumok"),
        (KEPEK, "/teszt/Kepek", "Kepek"),
    ] {
        p.gyorsmappa(tetel);
        assert!(p.app.get_fa_nezet(), "{nev}");
        assert_eq!(p.app.get_mappafejlec().as_str(), nev);
        assert_eq!(p.kijelolt_ut().as_deref(), Some(ut), "{nev}");
        assert!(p.kijeloles_latszik(), "{nev}: nem látszik a kijelölt sor");
        let menu = p.app.get_nezet_menu();
        let pipak = [
            menu.shortcut_desktop_pipa,
            menu.shortcut_mydocs_pipa,
            menu.shortcut_mypics_pipa,
            menu.shortcut_mycomputer_pipa,
        ];
        assert_eq!(pipak.iter().filter(|&&pipa| pipa).count(), 1, "{nev}");
    }

    p.gyorsmappa(SAJATGEP);
    assert_eq!(p.app.get_mappafejlec().as_str(), "Sajátgép");
    let menu = p.app.get_nezet_menu();
    assert!(menu.shortcut_mycomputer_pipa && !menu.shortcut_mypics_pipa);
    Ok(())
}

#[test]
fn egyszerusitett_modban_a_gyorsmappa_sora_hosszu_listaban_is_latszik() -> Result<(), String> {
    let mappak = (0..40)
        .map(|i| teszt_mappa(&format!("/teszt/keptar/m{i:02}"), vec![(1, T2022)]))
        .collect();
    let mut p = Proba::uj("hosszu", mappak, &["/teszt/keptar"])?;
    p.menu(FA);
    p.menu(EGYSZERUSITETT);

    // képek nélküli gyorsmappa: a Dokumentumok mindig választható
    p.gyorsmappa(DOKUMENTUMOK);
    assert!(p.app.get_nezet_menu().simplified_pipa);
    assert_eq!(p.kijelolt_ut().as_deref(), Some("/teszt/Dokumentumok"));
    assert!(
        p.sor_helye("Dokumentumok")? > 28,
        "a sor a látható rész alatt van"
    );
    assert!(p.kijeloles_latszik(), "a lista nem görgetett a célsorhoz");
    Ok(())
}

#[test]
fn a_tiltott_tetel_kattintasa_semmit_nem_valtoztat() -> Result<(), String> {
    let mut p = Proba::uj("tiltott", alap_mappak(), &[])?;
    let pont = p.sor_pontja("zeta", 60.0)?;
    p.kattint(pont);
    p.app.set_gorgetes(-100.0);
    let elotte = p.pillanat();

    // az Asztalon nincs kép: a tétel tiltott
    assert!(!elotte.menu.shortcut_desktop_aktiv);
    p.gyorsmappa(ASZTAL);
    assert_eq!(p.pillanat(), elotte);
    assert!(
        p.app.get_nezet_menu_nyitva(),
        "a tiltott tétel nem zár menüt"
    );
    // más úton (parancsként) érkezve sem hat
    p.app
        .invoke_nezet_menu_valasztva("menuViewShortcutDesktop".into());
    assert_eq!(p.pillanat(), elotte);
    p.app.set_nezet_menu_nyitva(false);

    // fanézetben az indexképek kapcsolója tiltott
    p.menu(FA);
    let elotte = p.pillanat();
    assert!(!elotte.menu.album_thumbs_aktiv);
    p.menu(INDEXKEPEK);
    assert_eq!(p.pillanat(), elotte);
    p.app
        .invoke_nezet_menu_valasztva("menuViewAlbumThumbnails".into());
    assert_eq!(p.pillanat(), elotte);
    Ok(())
}

#[test]
fn a_nyil_csak_az_agat_csukja_es_nyitja_a_kijelolest_nem() -> Result<(), String> {
    let mut p = Proba::uj("nyil", alap_mappak(), &[])?;
    p.menu(FA);
    // a sor nevére kattintva a mappa kijelölt lesz
    let pont = p.sor_pontja("keptar", 120.0)?;
    p.kattint(pont);
    assert_eq!(p.kijelolt_ut().as_deref(), Some("/teszt/keptar"));
    p.app.set_gorgetes(-100.0);
    let sorok_elotte = p.nevek();

    let nyil = p.nyil_pontja("teszt")?;
    p.kattint(nyil);
    // #352: a teljes fa elején a rendszermappák állnak, az ágcsukás ezeket nem érinti.
    assert_eq!(
        p.nevek(),
        [
            "Sajátgép",
            "Kepek",
            "nyar",
            "Dokumentumok",
            "Asztal",
            "/",
            "teszt"
        ],
        "az ág becsukódott"
    );
    assert_eq!(p.kijelolt_ut(), None, "a rejtett kijelölés nem ugrik át");
    assert_eq!(p.app.get_gorgetes(), -100.0);

    p.kattint(nyil);
    assert_eq!(p.nevek(), sorok_elotte, "az ág visszanyílt");
    assert_eq!(p.kijelolt_ut().as_deref(), Some("/teszt/keptar"));
    assert_eq!(p.app.get_gorgetes(), -100.0);
    Ok(())
}

#[test]
fn a_sor_dupla_kattintasa_kijelol_es_az_agat_is_kapcsolja() -> Result<(), String> {
    let mut p = Proba::uj("dupla", alap_mappak(), &[])?;
    p.menu(FA);
    let elotte = p.nevek();
    let pont = p.sor_pontja("keptar", 120.0)?;
    p.dupla_kattint(pont);
    assert_eq!(p.kijelolt_ut().as_deref(), Some("/teszt/keptar"));
    assert_ne!(p.nevek(), elotte, "a dupla kattintás nem kapcsolta az ágat");
    Ok(())
}

#[test]
fn a_csukott_allapot_nyilai_is_kirajzolodnak() -> Result<(), String> {
    let mut p = Proba::uj("nyiljel", alap_mappak(), &[])?;
    p.menu(FA);
    let nyil = p.nyil_pontja("teszt")?;
    p.kattint(nyil);
    let fejlec_y = p.app.get_mappafejlec_y();
    // a `teszt` sorának nyila a 2. mélységben
    let teto = p.lista_teteje() + p.sor_helye("teszt")? * SOR_MAGASSAG as usize;
    assert!(
        p.van_rajzolat(2, 40..52, teto),
        "nincs nyíl a csukott ág előtt"
    );

    p.kattint((60.0, fejlec_y + 11.0));
    assert!(p.app.get_mappak_csukva());
    assert!(
        p.van_rajzolat(2, 4..16, fejlec_y.round() as usize),
        "nincs nyíl a csukott fejlécen"
    );

    let gomb = nezet_gomb_pontja(&p.app);
    p.kattint(gomb);
    assert!(
        p.van_rajzolat(200, 459..471, 221),
        "nincs nyíl az almenüt nyitó tételen"
    );
    Ok(())
}

#[test]
fn a_gorgetett_oldalsav_a_borito_erkezesekor_nem_ugrik_vissza() -> Result<(), String> {
    let mappak = (0..40)
        .map(|i| teszt_mappa(&format!("/teszt/keptar/m{i:02}"), vec![(1, T2022)]))
        .collect();
    let mut p = Proba::uj("gorgetett", mappak, &[])?;
    p.app.set_oldalsav_gorgetes(-220.0);
    rajz(&p.ablak);
    {
        let mut ok = p.kezelo.oldalsav_kezelo.borrow_mut();
        ok.borito_erkezett("/teszt/keptar/m00".to_owned(), Image::default());
        ok.szinkronizal(&p.app);
    }
    p.kezelo.utem(&p.app);
    rajz(&p.ablak);
    assert_eq!(p.app.get_oldalsav_gorgetes(), -220.0);
    Ok(())
}

#[test]
fn teljes_faban_a_kep_nelkuli_gyorsmappa_sora_es_kijelolese_megjelenik() -> Result<(), String> {
    let mut p = Proba::uj("teljes_gyorsmappa", alap_mappak(), &[])?;
    p.menu(FA);
    assert!(!p.app.get_nezet_menu().simplified_pipa);
    assert!(
        p.nevek().iter().any(|n| n == "Dokumentumok"),
        "a kép nélküli Dokumentumok sora hiányzik a teljes fából: {:?}",
        p.nevek()
    );
    assert!(
        p.nevek().iter().any(|n| n == "Asztal"),
        "a kép nélküli Asztal sora hiányzik a teljes fából: {:?}",
        p.nevek()
    );

    p.gyorsmappa(DOKUMENTUMOK);
    assert!(p.app.get_fa_nezet());
    assert!(!p.app.get_nezet_menu().simplified_pipa);
    assert_eq!(p.app.get_mappafejlec().as_str(), "Dokumentumok");
    assert_eq!(p.kijelolt_ut().as_deref(), Some("/teszt/Dokumentumok"));
    assert!(p.kijeloles_latszik(), "a gyorsmappa kijelölése nem látszik");
    Ok(())
}

/// A bezárás egy módosító kölcsönzés alatt is érkezhet (egy visszahívás közben): ettől a
/// program nem pánikolhat, és a mentést akkor is meg kell várnia.
#[test]
fn a_bezaras_modosito_kolcsonzes_alatt_sem_panikol_es_megvarja_a_mentest() -> Result<(), String> {
    let p = Proba::uj("bezaras_kolcsonzes", alap_mappak(), &[])?;
    if let Some(iro) = &p.kezelo.oldalsav_kezelo.borrow().iro {
        iro.kesleltet(Duration::from_millis(500));
    }
    // rajzolás nélkül, hogy a lassú írás a bezáráskor még biztosan folyamatban legyen
    p.app.invoke_nezet_menu_valasztva("menuViewTreeView".into());
    {
        let _zar = p.kezelo.oldalsav_kezelo.borrow_mut();
        p.app.window().dispatch_event(WindowEvent::CloseRequested);
    }
    let tarolt = crate::beallitas_tar::beolvas(&p._gyorstar.0);
    assert_eq!(tarolt.fa_nezet.as_deref(), Some("true"));
    Ok(())
}

/// A bezárási esemény és az eseményhurok utáni hívás együtt sem várhat tovább a 2 mp-es
/// határnál: elakadt írónál csak az első vár.
#[test]
fn elakadt_ironal_a_kilepes_egyszer_var_legfeljebb_ket_masodpercig() -> Result<(), String> {
    let p = Proba::uj("egyszer_var", alap_mappak(), &[])?;
    let iro = p
        .kezelo
        .oldalsav_kezelo
        .borrow()
        .iro
        .clone()
        .ok_or("nincs beállításíró")?;
    iro.kesleltet(Duration::from_secs(4));
    p.app.invoke_nezet_menu_valasztva("menuViewTreeView".into());

    let kezdet = Instant::now();
    p.app.window().dispatch_event(WindowEvent::CloseRequested);
    let bezaras = kezdet.elapsed();
    // ezt hívja a `futtat` az eseményhurok vége után
    oldalsav_felulet::varj_beallitas_mentesre(Some(&iro));
    let osszesen = kezdet.elapsed();

    assert!(
        bezaras >= Duration::from_millis(1900),
        "a bezárás nem várt a határidőig: {bezaras:?}"
    );
    assert!(
        osszesen < Duration::from_millis(3000),
        "a kilépés másodszor is várt: {osszesen:?}"
    );
    // a háttérszál még befejezi az írást, mielőtt a próbamappa törlődik
    iro.kivar();
    Ok(())
}

#[test]
fn a_bezaras_megvarja_az_olvasatlan_torleset_foglalt_indexsornal() -> Result<(), String> {
    let p = Proba::uj("olvasatlan_torles_bezaras", alap_mappak(), &[])?;
    let mappa = PathBuf::from("/teszt/keptar/zeta");
    let index_ut = p._gyorstar.0.join(crate::munkasok::INDEX_FAJL);
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&alap_mappak())
        .map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(&mappa)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_betoltese(&HashSet::from([mappa.clone()]));

    let (zar_kesz_ki, zar_kesz_be) = std::sync::mpsc::channel();
    let (felold_ki, felold_be) = std::sync::mpsc::channel();
    let index_zarolo = std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var();
        let _ = zar_kesz_ki.send(());
        let _ = felold_be.recv();
    });
    zar_kesz_be
        .recv_timeout(Duration::from_secs(2))
        .map_err(|hiba| format!("az indexsor zárolása nem indult el: {hiba}"))?;

    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    let feloldo = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        let _ = felold_ki.send(());
    });
    p.app.window().dispatch_event(WindowEvent::CloseRequested);
    let maradt = Index::megnyit(&index_ut)
        .and_then(|index| index.olvasatlan_mappak())
        .map_err(|hiba| hiba.to_string())?;
    feloldo
        .join()
        .map_err(|_| "az indexsor feloldó szála pánikolt")?;
    index_zarolo
        .join()
        .map_err(|_| "az indexsort zároló szál pánikolt")?;

    assert!(
        !maradt.contains(&mappa),
        "a bezárás előtt nem fejeződött be az indexbeli olvasatlan-törlés"
    );
    Ok(())
}

#[test]
fn beallitas_mentes_azonnali_bezaraskor_es_ujrainditaskor_megmarad() -> Result<(), String> {
    let uj_gyorstar = TesztGyorstar::uj("azonnali_ujra")?;
    {
        let mut p = Proba::uj("azonnali_bezaras", alap_mappak(), &[])?;
        let gyorstar_ut = p._gyorstar.0.clone();
        let gomb = nezet_gomb_pontja(&p.app);
        p.kattint(gomb);
        if let Some(iro) = &p.kezelo.oldalsav_kezelo.borrow().iro {
            iro.kesleltet(Duration::from_millis(600));
        }
        p.kattint(FA);
        p.app.window().dispatch_event(WindowEvent::CloseRequested);
        let tarolt = crate::beallitas_tar::beolvas(&gyorstar_ut);
        assert_eq!(
            tarolt.fa_nezet.as_deref(),
            Some("true"),
            "a bezárási esemény nem várta meg a beállítás mentését"
        );
        std::fs::copy(
            gyorstar_ut.join(crate::beallitas_tar::BEALLITAS_FAJL),
            uj_gyorstar.0.join(crate::beallitas_tar::BEALLITAS_FAJL),
        )
        .map_err(|h| h.to_string())?;
    }

    let gyorstar_masodik = uj_gyorstar.0.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let (_ablak2, app2) = probaablak()?;
        let kezelo2 = Kezelo::teszt_uj(
            &app2,
            PathBuf::from("/teszt"),
            gyorstar_masodik,
            RendszerMappak {
                desktop: Some("/teszt/Asztal".to_owned()),
                mydocs: Some("/teszt/Dokumentumok".to_owned()),
                mypics: Some("/teszt/Kepek".to_owned()),
            },
            Vec::new(),
        );
        assert!(app2.get_fa_nezet());
        assert!(app2.get_nezet_menu().tree_pipa);
        drop(kezelo2);
        Ok(())
    })
    .join()
    .map_err(|_| "az újraindítási tesztszál pánikolt".to_owned())??;
    Ok(())
}
