//! A keresősáv felületi tesztjei (#355): valódi billentyű- és egéresemény, valódi index és a
//! keresés valódi háttérszála, a menüsor (#350) bekötésével együtt, mint az ablakban.

use std::path::Path;
use std::time::{Duration, Instant};

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, SharedString};

use super::super::mappalista_felulet_tesztek::{rajz, TesztGyorstar};
use super::*;
use crate::felulet_generalt::{KeresoAllapot, MenuAllapot};
use crate::mappalista_nezet::RendszerMappak;
use crate::ures_allapot::tesztek::probaablak;

// Az 1000 px-es próbaablak eszköztárának közepe a 29 px-es menüsor alatt.
const MEZO: (f32, f32) = (700.0, 46.5);
const CSILLAG: (f32, f32) = (409.0, 46.5);
const ARC: (f32, f32) = (434.0, 46.5);
const VIDEO: (f32, f32) = (459.0, 46.5);

const FOMENU: (f32, f32) = (12.0, 14.0);
// a gomb a Mappák fejlécében van, amelyet az Albumok szakasz tol lejjebb (#362)
const NEZETMENU_GOMB_X: f32 = 218.0;
const VARAKOZAS: Duration = Duration::from_secs(15);

#[path = "billentyu_1001_tesztek.rs"]
mod billentyu_1001; // a kereső, a teljes képernyő, a jobb fiók és az F5 (#1001)

#[path = "kereses_kijeloles_tesztek.rs"]
mod kijelolessel;

#[path = "racs_billentyu_kep_tesztek.rs"]
mod racs_billentyu_kep;

#[path = "kereses_picasa_tesztek.rs"]
mod picasa;

#[path = "kereses_opciok_tesztek.rs"]
mod opciok;

#[path = "eszkozok_1002_tesztek.rs"]
mod eszkozok_1002;
#[path = "eszkozok_1002_kep_tesztek.rs"]
mod eszkozok_1002_kep;
#[path = "kereses_masodpeldany_menu_tesztek.rs"]
mod masodpeldany_menu;

#[path = "kereses_szinindex_tesztek.rs"]
mod szinindex_sav;

#[path = "kereses_mentes_760_tesztek.rs"]
mod maradek_760;

#[path = "kereses_albumelem_1115_tesztek.rs"]
mod albumelem_1115;

/// A szűretlen rács a PicasaPy mappanézetének sorrendjében (#935): mappánként kisbetű-független
/// névsor. A keresés és a gombszűrő találatai mappánként fájlnév (bájt) szerint állnak.
const MIND: [&str; 6] = [
    "kutya.png",
    "tenger-este.png",
    "Árvíz.png",
    "balaton.mp4",
    "hegy.png",
    "Tenger-reggel.png",
];

/// A próbaképtár öt azonos képe: a másodpéldány-nézet ezeket mutatja (a videó nem az).
const MASODPELDANYOK: [&str; 5] = [
    "kutya.png",
    "tenger-este.png",
    "Árvíz.png",
    "Tenger-reggel.png",
    "hegy.png",
];

struct Proba {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    keptar: PathBuf,
    _mappa: TesztGyorstar,
}

fn kepet_ir(ut: &Path, szin: [u8; 3]) -> Result<(), String> {
    image::RgbImage::from_pixel(48, 36, image::Rgb(szin))
        .save_with_format(ut, image::ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())
}

/// A `nyaralas` mappa alap ini-je.
const NYARALAS_INI: &str =
    "[Tenger-reggel.png]\r\nstar=yes\r\n[hegy.png]\r\nstar=yes\r\ncaption=naplemente\r\n";

/// Két mappa: a névben és a `.picasa.ini` csillagjában eltérő képek és egy videó.
fn keptarat_ir(keptar: &Path, nyaralas_ini: &str) -> Result<(), String> {
    let csalad = keptar.join("csalad");
    let nyaralas = keptar.join("nyaralas");
    for mappa in [&csalad, &nyaralas] {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    }
    for ut in [
        csalad.join("kutya.png"),
        csalad.join("tenger-este.png"),
        csalad.join("Árvíz.png"),
        nyaralas.join("Tenger-reggel.png"),
        nyaralas.join("hegy.png"),
    ] {
        kepet_ir(&ut, [40, 90, 160])?;
    }
    std::fs::write(nyaralas.join("balaton.mp4"), b"nem valodi video")
        .map_err(|hiba| hiba.to_string())?;
    std::fs::write(nyaralas.join(".picasa.ini"), nyaralas_ini).map_err(|hiba| hiba.to_string())
}

impl Proba {
    fn belyegkep_kattintasi_pont(&self, oszlop: usize) -> (f32, f32) {
        let meret = self.app.get_cella_meret();
        let cella_szel =
            crate::elrendezes::cella_kiosztott_szelesseg(self.app.get_racs_szelesseg(), meret);
        let fejlec = self.kezelo.allapot.borrow().fejlec_magassag();
        (
            272.0 + oszlop as f32 * cella_szel + cella_szel / 2.0,
            90.0 + fejlec + 8.0 + meret / 2.0,
        )
    }

    fn utolso_mappa_gorgetese(&self) -> Result<f32, String> {
        let allapot = self.kezelo.allapot.borrow();
        let mappa = crate::elrendezes::utolso_mappa(&allapot.sorok)
            .ok_or("nincs látható mappa a rácsban")?;
        let sor = crate::elrendezes::mappa_sora(&allapot.sorok, mappa)
            .ok_or("nincs fejlécsor a látható mappához")?;
        Ok(crate::elrendezes::gorgetes_sorhoz_fejleccel(
            &allapot.sorok,
            sor,
            self.app.get_racs_magassag(),
            allapot.sor_magassag(),
            allapot.fejlec_magassag(),
        ))
    }

    fn uj(nev: &str) -> Result<Self, String> {
        Self::uj_tovabbi(nev, &[])
    }

    /// Az ablak indításának útja: keresősáv, menüsor, induló beolvasás indexfrissítéssel.
    /// A `tovabbi` képek a próbaképtár mellé kerülnek (`mappa/név.png`).
    fn uj_tovabbi(nev: &str, tovabbi: &[&str]) -> Result<Self, String> {
        Self::uj_belso(nev, tovabbi, false, NYARALAS_INI)
    }

    fn uj_szerzovel(nev: &str) -> Result<Self, String> {
        Self::uj_belso(nev, &[], true, NYARALAS_INI)
    }

    /// A próbaképtár a `nyaralas` mappa megadott ini-jével, még az indexelés előtt.
    fn uj_inivel(nev: &str, ini: &str) -> Result<Self, String> {
        Self::uj_belso(nev, &[], false, ini)
    }

    fn uj_belso(nev: &str, tovabbi: &[&str], szerzo: bool, ini: &str) -> Result<Self, String> {
        let mappa = TesztGyorstar::uj(nev)?;
        let keptar = mappa.0.join("keptar");
        let gyorstar = mappa.0.join("gyorstar");
        keptarat_ir(&keptar, ini)?;
        for kep in tovabbi {
            let ut = keptar.join(kep);
            if let Some(szulo) = ut.parent() {
                std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
            }
            kepet_ir(&ut, [40, 90, 160])?;
        }
        if szerzo {
            std::fs::write(keptar.join("nyaralas").join("szerzo.jpg"), szerzos_jpeg()?)
                .map_err(|hiba| hiba.to_string())?;
        }
        crate::athelyezes::tesztek::datumozas_utvonal_szerint(&keptar)?;
        let (ablak, app) = probaablak()?;
        let mut kezelo = Kezelo::teszt_uj(
            &app,
            keptar.clone(),
            gyorstar.clone(),
            RendszerMappak::default(),
            Vec::new(),
        );
        kezelo.inditsd_a_keresot(&app, &gyorstar);
        crate::menusor_felulet::bekot_kilepessel(&app, || {});
        munkasok::indit_indulo_beolvasas_nezetre(
            keptar.clone(),
            gyorstar.clone(),
            gyorstar.join("arcok.tsv"),
            kezelo.eredmeny_kuldo().clone(),
        );
        kezelo.varj_indulora(&app, VARAKOZAS)?;
        kezelo.utem(&app);
        rajz(&ablak);
        Ok(Self {
            ablak,
            app,
            kezelo,
            keptar,
            _mappa: mappa,
        })
    }

    fn kattint(&mut self, (x, y): (f32, f32)) {
        rajz(&self.ablak);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
    }

    fn billentyu(&mut self, text: SharedString) {
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
        slint::platform::update_timers_and_animations();
    }

    fn gepel(&mut self, szoveg: &str) {
        for jel in szoveg.chars() {
            self.billentyu(jel.to_string().into());
        }
    }

    fn esc(&mut self) {
        self.billentyu(Key::Escape.into());
    }

    fn ctrl(&mut self, billentyu: Key) {
        let ctrl = SharedString::from(Key::Control);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        self.billentyu(billentyu.into());
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    }

    fn nyitott_fomenu(&self) -> i32 {
        self.app.global::<MenuAllapot>().get_nyitott()
    }

    fn alacsony_ablak(&mut self) {
        self.ablak.set_size(slint::PhysicalSize::new(1000, 450));
        rajz(&self.ablak);
    }

    fn mezo(&self) -> String {
        self.app.global::<KeresoAllapot>().get_szoveg().to_string()
    }

    /// A rácsban látszó képek neve, abban a sorrendben, ahogy a felület modellje adja.
    fn lathato(&self) -> Vec<String> {
        let sorok = self.app.get_sorok();
        let mut azonositok = Vec::new();
        for sor in (0..sorok.row_count()).filter_map(|i| sorok.row_data(i)) {
            azonositok.extend(
                (0..sor.cellak.row_count())
                    .filter_map(|c| sor.cellak.row_data(c))
                    .map(|cella| cella.id),
            );
        }
        let allapot = self.kezelo.allapot.borrow();
        azonositok
            .into_iter()
            .filter_map(|id| allapot.fotok.get(usize::try_from(id).ok()?))
            .filter_map(|foto| foto.ut.file_name())
            .map(|nev| nev.to_string_lossy().into_owned())
            .collect()
    }

    fn fejlecek(&self) -> Vec<String> {
        let sorok = self.app.get_sorok();
        (0..sorok.row_count())
            .filter_map(|i| sorok.row_data(i))
            .filter(|sor| sor.fejlec)
            .map(|sor| sor.cim.to_string())
            .collect()
    }

    /// Addig ütemez, amíg a rács a várt képeket mutatja.
    fn var(&mut self, vart: &[&str]) -> Result<(), String> {
        let veg = Instant::now() + VARAKOZAS;
        loop {
            self.kezelo.utem(&self.app);
            if self.lathato() == vart {
                return Ok(());
            }
            if Instant::now() > veg {
                return Err(format!(
                    "a rács nem ezt mutatja: {vart:?}, hanem ezt: {:?}",
                    self.lathato()
                ));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Megvárja a folyamatban lévő keresés válaszát.
    fn kivar(&mut self) -> Result<(), String> {
        self.kezelo.varj_keresesre(&self.app, VARAKOZAS)?;
        self.kezelo.utem(&self.app);
        Ok(())
    }

    fn gombok(&self) -> (bool, bool, bool) {
        let allapot = self.app.global::<KeresoAllapot>();
        (
            allapot.get_csillag_aktiv(),
            allapot.get_arc_aktiv(),
            allapot.get_video_aktiv(),
        )
    }
}

/// JPEG EXIF szerző, szerzői jog és felvételi dátum mezővel (#1061).
fn szerzos_jpeg() -> Result<Vec<u8>, String> {
    let mut kep = Vec::new();
    image::RgbImage::from_pixel(48, 36, image::Rgb([40, 90, 160]))
        .write_to(
            &mut std::io::Cursor::new(&mut kep),
            image::ImageFormat::Jpeg,
        )
        .map_err(|hiba| hiba.to_string())?;
    let mezok: [(u16, &[u8]); 3] = [
        (306, b"2019:03:01 09:15:00\0"),
        (315, b"Diego Delso\0"),
        (33_432, b"CC-BY-SA 4.0\0"),
    ];
    let mut tiff = b"II*\0\x08\0\0\0".to_vec();
    tiff.extend_from_slice(&(mezok.len() as u16).to_le_bytes());
    let mut eltolas = 8 + 2 + mezok.len() * 12 + 4;
    for (cimke, adat) in &mezok {
        tiff.extend_from_slice(&cimke.to_le_bytes());
        tiff.extend_from_slice(&2_u16.to_le_bytes());
        tiff.extend_from_slice(&(adat.len() as u32).to_le_bytes());
        tiff.extend_from_slice(&(eltolas as u32).to_le_bytes());
        eltolas += adat.len();
    }
    tiff.extend_from_slice(&0_u32.to_le_bytes());
    for (_, adat) in &mezok {
        tiff.extend_from_slice(adat);
    }
    let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe1];
    jpeg.extend_from_slice(&((tiff.len() + 8) as u16).to_be_bytes());
    jpeg.extend_from_slice(b"Exif\0\0");
    jpeg.extend_from_slice(&tiff);
    jpeg.extend_from_slice(&kep[2..]);
    Ok(jpeg)
}

#[test]
fn a_keresomezo_szerzore_jogra_es_teljes_datumra_talal() -> Result<(), String> {
    let mut p = Proba::uj_szerzovel("szerzokereses")?;
    p.kattint(MEZO);
    // a szerző neve csak az EXIF-ben áll, a fájlnévben és a feliratban nem
    p.gepel("delso");
    p.var(&["szerzo.jpg"])?;
    p.esc();
    p.kattint(MEZO);
    p.gepel("2019:03:01");
    p.var(&["szerzo.jpg"])?;
    p.esc();
    p.kattint(MEZO);
    // a szerzői jog szava is talál a keresőmezőben
    p.gepel("sa");
    p.var(&["szerzo.jpg"])?;
    p.esc();
    p.kattint(MEZO);
    // a teljes dátum kizáró esete: más napra nincs találat
    p.gepel("2019:03:02");
    p.var(&[])?;
    p.esc();
    p.kattint(MEZO);
    // a címke: előtag nem szűkít a címkékre, a feliratot is találja
    p.gepel("címke:naplemente");
    p.var(&["hegy.png"])?;
    Ok(())
}

#[test]
fn gepeles_valodi_billentyuvel_szukit_a_kiurites_visszaallit() -> Result<(), String> {
    let mut p = Proba::uj("gepeles")?;
    p.var(&MIND)?;
    assert_eq!(p.fejlecek(), ["csalad (3)", "nyaralas (3)"]);

    p.kattint(MEZO);
    p.gepel("tenger");
    assert_eq!(p.mezo(), "tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    assert_eq!(p.fejlecek(), ["csalad (1)", "nyaralas (1)"]);
    assert_eq!(p.app.global::<KeresoAllapot>().get_jelzes(), 1);

    for _ in 0.."tenger".len() {
        p.billentyu(Key::Backspace.into());
    }
    assert_eq!(p.mezo(), "");
    p.var(&MIND)?;
    assert_eq!(p.fejlecek(), ["csalad (3)", "nyaralas (3)"]);
    assert_eq!(p.app.global::<KeresoAllapot>().get_jelzes(), 0);
    Ok(())
}

#[test]
fn a_keresomezo_feliratban_talal_es_a_mentett_felirat_utan_frissul() -> Result<(), String> {
    let mut p = Proba::uj("feliratkereses")?;
    p.var(&MIND)?;
    p.kattint(MEZO);
    // a felirat csak az ini-ben áll, a fájlnévben nem szerepel
    p.gepel("naplemente");
    assert_eq!(p.mezo(), "naplemente");
    p.var(&["hegy.png"])?;

    // a mentett új felirat a látszó keresést is újrafuttatja
    let kep = p.keptar.join("nyaralas").join("hegy.png");
    // a valódi úton: a feliratíró szál ment, a felület a mentés üzenetéből értesül
    let iro = crate::kepalairas_mentes::FeliratIro::indit(p.kezelo.eredmeny_kuldo().clone());
    assert!(iro.ment(crate::kepalairas_mentes::Keres {
        sorszam: 1,
        ut: kep,
        ettol: 0,
        szoveg: "holdfeny".to_owned(),
    }));
    drop(iro);
    p.var(&[])?;
    for _ in 0.."naplemente".len() {
        p.billentyu(Key::Backspace.into());
    }
    p.gepel("holdfeny");
    p.var(&["hegy.png"])?;
    Ok(())
}

#[test]
fn a_kereses_ekezet_es_kisbetu_erzeketlen_es_az_ures_talalatot_jelzi() -> Result<(), String> {
    let mut p = Proba::uj("ekezet")?;
    p.kattint(MEZO);
    p.gepel("ARVIZ");
    p.var(&["Árvíz.png"])?;
    assert_eq!(p.fejlecek(), ["csalad (1)"]);

    p.gepel("zzz");
    p.var(&[])?;
    assert!(p.fejlecek().is_empty());
    assert_eq!(p.app.global::<KeresoAllapot>().get_jelzes(), 2);
    assert!(
        p.app.get_ures_racs_uzenet(),
        "üres találatnál a rács közepén látszik az üzenet"
    );
    Ok(())
}

#[test]
fn az_esc_es_a_torlogomb_a_teljes_racsot_adja_vissza() -> Result<(), String> {
    let mut p = Proba::uj("esc")?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;

    p.esc();
    assert_eq!(p.mezo(), "");
    p.var(&MIND)?;

    p.gepel("hegy");
    p.var(&["hegy.png"])?;
    let opciok_gomb_x = p.app.get_keresesi_opcio_gomb_x();
    let opciok_gomb_y = p.app.get_keresesi_opcio_gomb_y();
    p.kattint((opciok_gomb_x + 22.0, opciok_gomb_y));
    assert_eq!(p.mezo(), "");
    p.var(&MIND)?;
    Ok(())
}

#[test]
fn a_gombok_valodi_egerrel_a_modell_szerint_kapcsolnak() -> Result<(), String> {
    let mut p = Proba::uj("gombok")?;

    p.kattint(CSILLAG);
    assert_eq!(p.gombok(), (true, false, false));
    p.var(&["Tenger-reggel.png", "hegy.png"])?;

    // egy másik gomb leváltja az előzőt
    p.kattint(VIDEO);
    assert_eq!(p.gombok(), (false, false, true));
    p.var(&["balaton.mp4"])?;

    // az arcgomb is működik: ebben a képtárban nincs bejelölt arc
    p.kattint(ARC);
    assert_eq!(p.gombok(), (false, true, false));
    p.var(&[])?;

    // a bekapcsolt gomb újabb lenyomása kikapcsol
    p.kattint(ARC);
    assert_eq!(p.gombok(), (false, false, false));
    p.var(&MIND)?;
    Ok(())
}

#[test]
fn a_gomb_a_kereses_talalatait_szukiti_es_az_esc_mindkettot_torli() -> Result<(), String> {
    let mut p = Proba::uj("metszet")?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.kattint(CSILLAG);
    p.var(&["Tenger-reggel.png"])?;

    // kiürített mezőnél a gomb saját nézete marad
    for _ in 0.."tenger".len() {
        p.billentyu(Key::Backspace.into());
    }
    p.var(&["Tenger-reggel.png", "hegy.png"])?;

    // a gomb nem veszi el a mező fókuszát: a gépelés folytatható
    p.gepel("hegy");
    p.var(&["hegy.png"])?;
    p.esc();
    assert_eq!(p.mezo(), "");
    assert_eq!(p.gombok(), (false, false, false));
    p.var(&MIND)?;
    Ok(())
}

#[test]
fn az_esc_a_racson_is_kilep_a_szuresbol() -> Result<(), String> {
    let mut p = Proba::uj("racs-esc")?;
    // a fókusz nem a keresőmezőben van
    p.kattint(CSILLAG);
    p.var(&["Tenger-reggel.png", "hegy.png"])?;
    p.esc();
    assert_eq!(p.gombok(), (false, false, false));
    p.var(&MIND)?;
    Ok(())
}

#[test]
fn nyitott_nezoben_az_esc_a_nezot_zarja_es_a_kereses_marad() -> Result<(), String> {
    let mut p = Proba::uj("nezo")?;
    p.kattint(MEZO);
    p.gepel("hegy");
    p.var(&["hegy.png"])?;

    let id = p
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .position(|foto| foto.ut.ends_with("hegy.png"))
        .ok_or_else(|| "nincs meg a kép".to_string())?;
    assert!(p.kezelo.nyiss_nezot(&p.app, id));
    slint::platform::update_timers_and_animations();
    p.esc();

    assert!(!p.app.get_nezo_nyitva(), "az Esc a nézőt zárja be");
    assert_eq!(p.mezo(), "hegy");
    p.var(&["hegy.png"])?;
    Ok(())
}

#[test]
fn a_keresomezobol_nyitott_menunel_az_esc_a_menut_zarja_es_a_kereses_marad() -> Result<(), String> {
    let mut p = Proba::uj("menuk")?;
    p.kattint(MEZO);
    p.gepel("hegy");
    p.var(&["hegy.png"])?;

    // a bal oldalsáv nézetmenüje
    let nezetmenu_gomb = (NEZETMENU_GOMB_X, p.app.get_mappafejlec_y() + 11.0);
    p.kattint(nezetmenu_gomb);
    assert!(p.app.get_nezet_menu_nyitva(), "a nézetmenü nem nyílt le");
    p.esc();
    assert!(!p.app.get_nezet_menu_nyitva(), "az Esc a nézetmenüt zárja");
    assert_eq!(p.mezo(), "hegy");

    // a menüsor főmenüje
    p.kattint(MEZO);
    p.kattint(FOMENU);
    assert!(p.nyitott_fomenu() >= 0, "a főmenü nem nyílt le");
    p.esc();
    assert_eq!(p.nyitott_fomenu(), -1, "az Esc a főmenüt zárja");
    assert_eq!(p.mezo(), "hegy");
    p.var(&["hegy.png"])?;
    Ok(())
}

#[test]
fn kereses_utan_a_belyegkepre_kattintva_a_gyorsbillentyuk_ujra_elnek() -> Result<(), String> {
    let mut p = Proba::uj("fokusz")?;
    p.var(&MIND)?;
    p.alacsony_ablak();

    // a keresőmezőben a Ctrl+End a szövegé: a rács nem mozdul
    p.kattint(MEZO);
    p.ctrl(Key::End);
    assert_eq!(p.app.get_gorgetes(), 0.0);

    // a bélyegképre kattintás visszaadja a billentyűket a könyvtárnak
    let belyegkep = p.belyegkep_kattintasi_pont(0);
    p.kattint(belyegkep);
    p.ctrl(Key::End);
    assert_eq!(p.app.get_gorgetes(), p.utolso_mappa_gorgetese()?);
    Ok(())
}

#[test]
fn szures_kozben_a_ctrl_end_az_utolso_talalatos_mappahoz_gorget() -> Result<(), String> {
    let mut p = Proba::uj_tovabbi("szurt-veg", &["zoo/zebra.png"])?;
    p.alacsony_ablak();
    // a szó fókusz nélkül kerül a mezőbe, így a billentyű a könyvtáré marad
    p.kezelo.keress(&p.app, "tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    rajz(&p.ablak);

    p.ctrl(Key::End);
    // a harmadik mappában nincs találat: az utolsó látszó mappa fejléce jön felülre
    assert_eq!(p.app.get_gorgetes(), p.utolso_mappa_gorgetese()?);
    Ok(())
}

#[test]
fn szures_kozben_a_shift_nyil_a_latott_sorrendben_bovit() -> Result<(), String> {
    let mut p = Proba::uj("szurt-nyil")?;
    p.kattint(CSILLAG);
    p.var(&["Tenger-reggel.png", "hegy.png"])?;
    rajz(&p.ablak);

    p.billentyu(Key::RightArrow.into());
    p.kezelo.utem(&p.app);
    assert_eq!(p.kezelo.kijeloles.kijelolt(), [5]);
    let ablak = p.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Shift.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::RightArrow.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Shift.into(),
    });
    p.kezelo.utem(&p.app);
    // a hegy.png azonosítója kisebb, mégis a második: a találatok sorrendje számít
    assert_eq!(p.kezelo.kijeloles.kijelolt(), [5, 4]);
    Ok(())
}

#[test]
fn a_billentyu_kezeloje_nem_var_az_indexre_a_valasz_uzenetben_erkezik() -> Result<(), String> {
    let mut p = Proba::uj("hatter")?;
    p.var(&MIND)?;
    p.kattint(MEZO);
    p.gepel("hegy");
    // ütem nélkül a rács még a régi: a lekérdezés nem a billentyű kezelőjében történt
    assert_eq!(p.lathato(), MIND);
    p.var(&["hegy.png"])?;
    Ok(())
}

#[test]
fn a_mappa_valtozasa_utan_a_kereses_az_uj_kepet_is_megtalalja() -> Result<(), String> {
    let mut p = Proba::uj("valtozas")?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;

    kepet_ir(&p.keptar.join("nyaralas/tenger-uj.png"), [200, 30, 30])?;
    // a mappafigyelő másodpercenként jár be
    p.var(&["tenger-este.png", "Tenger-reggel.png", "tenger-uj.png"])?;
    assert_eq!(p.fejlecek(), ["csalad (1)", "nyaralas (2)"]);
    Ok(())
}

#[test]
fn a_kereses_utan_a_racs_a_korabbi_helyere_gorget_vissza() -> Result<(), String> {
    let mut p = Proba::uj("gorgetes")?;
    p.var(&MIND)?;
    // alacsony ablak, hogy a teljes rács görgethető legyen
    p.alacsony_ablak();
    p.app.set_gorgetes(-200.0);
    rajz(&p.ablak);

    p.kattint(MEZO);
    p.gepel("hegy");
    p.var(&["hegy.png"])?;
    assert_eq!(p.app.get_gorgetes(), 0.0);
    rajz(&p.ablak);

    // mint az eseményhurokban: billentyű, rajzolás, időzítőütem, változáskezelők, rajzolás
    p.esc();
    rajz(&p.ablak);
    p.kivar()?;
    slint::platform::update_timers_and_animations();
    rajz(&p.ablak);
    assert_eq!(p.app.get_gorgetes(), -200.0);
    Ok(())
}

#[test]
fn a_keresosav_ikonjai_kirajzolodnak() -> Result<(), String> {
    let p = Proba::uj("ikonok")?;
    let kep = rajz(&p.ablak);
    let szeles = p.ablak.size().width as usize;
    let rajzolat = |kozep: (f32, f32)| {
        let (x, y) = (kozep.0 as usize, kozep.1 as usize);
        let hatter = kep[(y - 9) * szeles + x - 10];
        (y - 7..y + 7).any(|y| (x - 7..x + 7).any(|x| kep[y * szeles + x] != hatter))
    };
    assert!(rajzolat(CSILLAG), "a csillag nem rajzolódott ki");
    assert!(rajzolat(ARC), "az arc nem rajzolódott ki");
    assert!(rajzolat(VIDEO), "a videó jele nem rajzolódott ki");
    Ok(())
}

#[test]
fn a_felulet_szalan_nincs_index_lekerdezes() {
    let felulet_szala = [
        ("felulet.rs", include_str!("felulet.rs")),
        ("felulet_futtat.rs", include_str!("felulet_futtat.rs")),
        ("nezo_felulet.rs", include_str!("nezo_felulet.rs")),
        ("kereses_felulet.rs", include_str!("kereses_felulet.rs")),
        ("kereses_ikonok.rs", include_str!("kereses_ikonok.rs")),
        ("kereses_szinindex.rs", include_str!("kereses_szinindex.rs")),
        ("racsmodell.rs", include_str!("racsmodell.rs")),
        ("racs_szuro.rs", include_str!("racs_szuro.rs")),
    ];
    for (nev, forras) in felulet_szala {
        let forras = forras
            .split_once("#[cfg(test)]")
            .map_or(forras, |(forras, _)| forras);
        for tiltott in [
            "Index::",
            "use pr_index::Index",
            "use pr_index::{",
            ".keres(",
            "kepek_bongeszeshez",
            "rusqlite",
        ] {
            assert!(!forras.contains(tiltott), "{nev}: {tiltott}");
        }
    }
    // a lekérdező modul egyetlen belépője a saját szálát indítja
    let szal = include_str!("kereso_szal.rs");
    assert!(szal.contains("std::thread::spawn"));
    assert!(szal.contains(".keres("));
    assert!(
        include_str!("felulet_futtat.rs")
            .contains("kezelo.inditsd_a_keresot(app, &beallitas.gyorstar)"),
        "a program indulása kösse be a keresőt"
    );
}
