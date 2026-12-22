//! Az első indítás párbeszédének tesztjei (#410): a teljes ablak a `Kezelo`-vel, valódi egér- és
//! billentyűeseményekkel, a saját próba-home mappáival. A billentyűk viselkedése a futó
//! PicasaPyn mért: az Esc bezár, az Enter és a nyilak nem tesznek semmit, a Tab a két választás
//! és a gomb között jár körbe, a szóköz választ, a külső kattintás nem zár.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel, SharedString};

use super::super::Kezelo;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::elso_inditas::tesztek::Probahely;
use crate::elso_inditas::{Kornyezet, FIGYELT_FAJL};
use crate::feladat::Sorban;
use crate::ures_allapot::tesztek::probaablak;
use crate::{AppWindow, ElsoInditasAllapot, MenuAllapot};

type Eredmeny = Result<(), String>;

const SZELES: usize = 1000;
const MAGAS: usize = 680;
const HATARIDO: Duration = Duration::from_secs(60);
const KIHAGYAS: &str = pr_scan::elso_inditas::KIHAGYAS_BEALLITAS_KULCSA;

#[derive(Debug, Clone)]
struct Elem {
    nev: String,
    x: f32,
    y: f32,
    szelesseg: f32,
    magassag: f32,
}

/// A próba-gép: home a három szűk mappával és egy negyedikkel, mindegyikben egy-egy kép.
struct Gep {
    hely: Probahely,
    home: PathBuf,
    gyorstar: PathBuf,
}

fn kepet_ir(ut: &Path) -> Eredmeny {
    image::RgbImage::from_pixel(8, 8, image::Rgb([90, 120, 150]))
        .save_with_format(ut, image::ImageFormat::Png)
        .map_err(|h| h.to_string())
}

impl Gep {
    fn uj(nev: &str) -> Result<Self, String> {
        let hely = Probahely::uj(nev)?;
        let home = hely.mappa("home")?;
        for mappa in ["Documents", "Pictures", "Desktop", "Egyeb"] {
            let ut = hely.mappa(&format!("home/{mappa}"))?;
            kepet_ir(&ut.join("kep.png"))?;
        }
        let gyorstar = hely.mappa("gyorstar")?;
        Ok(Self {
            hely,
            home,
            gyorstar,
        })
    }

    fn mappa(&self, nev: &str) -> String {
        self.home.join(nev).to_string_lossy().into_owned()
    }

    fn szuk(&self) -> Vec<String> {
        ["Documents", "Pictures", "Desktop"]
            .map(|nev| self.mappa(nev))
            .to_vec()
    }

    fn figyelt(&self) -> Option<Vec<String>> {
        let bajtok = std::fs::read(self.gyorstar.join(FIGYELT_FAJL)).ok()?;
        pr_scan::watched::read_watched_folders(&bajtok).ok()
    }

    fn kihagyas(&self) -> Option<String> {
        beallitas_tar::ertek(&self.gyorstar, KIHAGYAS)
    }

    /// A home minden bejegyzése: a program ide nem írhat.
    fn keptar_lenyomata(&self) -> Result<BTreeSet<PathBuf>, String> {
        let mut ki = BTreeSet::new();
        let mut sor = vec![self.home.clone()];
        while let Some(mappa) = sor.pop() {
            for bejegyzes in std::fs::read_dir(mappa).map_err(|h| h.to_string())? {
                let ut = bejegyzes.map_err(|h| h.to_string())?.path();
                if ut.is_dir() {
                    sor.push(ut.clone());
                }
                ki.insert(ut);
            }
        }
        Ok(ki)
    }
}

struct Pad {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    elemek: Rc<RefCell<Vec<Elem>>>,
    felderito_szal: Arc<Mutex<Option<ThreadId>>>,
}

impl Pad {
    /// Indulás `--gyoker` nélkül, a próba-gép adataival.
    fn indit(gep: &Gep) -> Result<Self, String> {
        Self::gyokerrel(gep, gep.hely.ut().join("nincs-megadva"), false)
    }

    fn gyokerrel(gep: &Gep, gyoker: PathBuf, megadva: bool) -> Result<Self, String> {
        let (ablak, app) = probaablak()?;
        let (ki, be) = mpsc::channel();
        let (arc_ki, _) = mpsc::channel();
        let parancssori = megadva.then(|| gyoker.clone());
        let mut kezelo = Kezelo::uj(
            &app,
            gyoker,
            Arc::new(Sorban::uj()),
            (ki, be),
            arc_ki,
            (
                Some(gep.gyorstar.clone()),
                Some(BeallitasIro::indit(gep.gyorstar.clone())),
            ),
            "none",
        );
        crate::menusor_felulet::bekot(&app);
        let elemek = Rc::new(RefCell::new(Vec::new()));
        let jegyzet = Rc::clone(&elemek);
        app.global::<ElsoInditasAllapot>().on_megjelent(
            move |nev: SharedString, x, y, szelesseg, magassag| {
                jegyzet.borrow_mut().push(Elem {
                    nev: nev.into(),
                    x,
                    y,
                    szelesseg,
                    magassag,
                });
            },
        );
        app.global::<MenuAllapot>().set_jelentsen(true);
        let felderito_szal = Arc::new(Mutex::new(None));
        let szal = Arc::clone(&felderito_szal);
        let kornyezet = Kornyezet::proba(&gep.home);
        kezelo.indulj(&app, &gep.gyorstar, parancssori, move || {
            *szal.lock().unwrap_or_else(PoisonError::into_inner) =
                Some(std::thread::current().id());
            kornyezet
        });
        Ok(Self {
            ablak,
            app,
            kezelo,
            elemek,
            felderito_szal,
        })
    }

    fn rajz(&mut self) -> Vec<Rgb8Pixel> {
        self.rajz_magassaggal(MAGAS)
    }

    fn rajz_magassaggal(&mut self, magassag: usize) -> Vec<Rgb8Pixel> {
        self.ablak
            .set_size(PhysicalSize::new(SZELES as u32, magassag as u32));
        self.kezelo.utem(&self.app);
        slint::platform::update_timers_and_animations();
        let mut puffer = vec![Rgb8Pixel::default(); SZELES * magassag];
        self.ablak.request_redraw();
        self.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, SZELES);
        });
        std::thread::sleep(Duration::from_millis(3));
        slint::platform::update_timers_and_animations();
        puffer
    }

    fn varj(&mut self, mire: &str, feltetel: impl Fn(&Self) -> bool) -> Eredmeny {
        let kezdet = Instant::now();
        loop {
            self.rajz();
            if feltetel(self) {
                return Ok(());
            }
            if kezdet.elapsed() > HATARIDO {
                return Err(format!("időtúllépés: {mire}"));
            }
        }
    }

    fn parbeszed(&self) -> ElsoInditasAllapot<'_> {
        self.app.global::<ElsoInditasAllapot>()
    }

    fn megnyilasig(&mut self) -> Eredmeny {
        self.varj("a párbeszéd megnyílása", |p| {
            p.parbeszed().get_nyitva() && p.elem("folytatas").is_ok()
        })?;
        // a második rajz után a feliratokból számolt helyek véglegesek
        self.rajz();
        Ok(())
    }

    fn kepekig(&mut self, db: usize) -> Eredmeny {
        self.varj("a képek megjelenése", |p| {
            p.kezelo.kesz_az_indulas() && p.kezelo.fotok_szama() == db
        })
    }

    fn elem(&self, nev: &str) -> Result<Elem, String> {
        self.elemek
            .borrow()
            .iter()
            .rev()
            .find(|e| e.nev == nev)
            .cloned()
            .ok_or_else(|| format!("nem rajzolódott ki: {nev}"))
    }

    fn kattint(&mut self, x: f32, y: f32) {
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        self.rajz();
    }

    fn elemre_kattint(&mut self, nev: &str) -> Eredmeny {
        let elem = self.elem(nev)?;
        self.kattint(elem.x + elem.szelesseg / 2.0, elem.y + elem.magassag / 2.0);
        Ok(())
    }

    fn leut(&mut self, szoveg: impl Into<SharedString>) {
        let text: SharedString = szoveg.into();
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
        self.rajz();
    }

    fn shift_tab(&mut self) {
        let shift: SharedString = Key::Shift.into();
        self.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: shift.clone(),
        });
        self.leut(Key::Backtab);
        self.app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: shift });
    }
}

#[path = "elso_inditas_felulet_625_meres.rs"]
mod meres_625;

#[test]
fn elso_indulaskor_a_parbeszed_a_picasapy_felirataival_jon_es_nem_olvas_kepet() -> Eredmeny {
    let gep = Gep::uj("feliratok")?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;

    let p = pad.parbeszed();
    assert_eq!(p.get_cim(), "PicaRust");
    assert_eq!(
        p.get_kerdes(),
        "A PicaRust készen áll arra, hogy képeket keressen a számítógépen"
    );
    assert_eq!(
        p.get_elso_felirat(),
        "Keresés csak a Dokumentumok és a Képek mappában, valamint az asztalon"
    );
    assert_eq!(
        p.get_elso_reszlet(),
        "Akkor válassza ezt az opciót, ha csak ezekben a mappákban tárolja képeit."
    );
    assert_eq!(
        p.get_masodik_felirat(),
        "Képek keresése a teljes számítógépen"
    );
    assert_eq!(
        p.get_masodik_reszlet(),
        "Akkor válassza ezt az opciót, ha különböző mappákban tárolja a képeket a \
         számítógépen, különösen akkor, ha a képek egynél több meghajtón találhatók."
    );
    assert_eq!(
        p.get_megnyugtatas(),
        "Miközben a program képeket keres, soha nem másolja vagy helyezi őket új helyre. Az \
         Eszközök menüből elérhető Mappakezelő eszközzel megadhatja, hogy a PicaRust mely \
         mappákat jelenítse meg"
    );
    assert_eq!(p.get_folytatas_felirat(), "Folytatás");
    assert_eq!(p.get_hatokor(), gep.szuk().join("\n").as_str());
    assert!(!p.get_szeles(), "alapból a szűk választás áll");
    // a PicasaPy 1000x680-as ablakában mért helyek; ami a betűtől függ, az viszonyként szerepel
    let ablak = pad.elem("ablak")?;
    assert_eq!((ablak.x, ablak.szelesseg), (194.0, 612.0));
    assert_eq!(ablak.y, ((680.0 - 40.0 - ablak.magassag) / 2.0).ceil());
    assert_eq!(pad.elem("cim")?.y, ablak.y, "a cím a párbeszéd tetején áll");
    for nev in ["elso", "masodik"] {
        let radio = pad.elem(nev)?;
        assert_eq!((radio.x, radio.magassag), (200.0, 29.0), "{nev}");
    }
    // a gomb szélesebb betűnél a felirathoz nyúlik (Open Sansszal 80 képpont); a jobb széle áll
    let gomb = pad.elem("folytatas")?;
    assert!(
        (gomb.x + gomb.szelesseg - 800.0).abs() < 0.5 && gomb.szelesseg >= 80.0,
        "{gomb:?}"
    );
    assert_eq!(gomb.magassag, 25.0, "{gomb:?}");
    assert!(
        (gomb.y + gomb.magassag + 6.0 - ablak.y - ablak.magassag).abs() < 0.5,
        "{gomb:?} {ablak:?}"
    );

    for _ in 0..20 {
        pad.rajz();
    }
    assert_eq!(pad.kezelo.fotok_szama(), 0, "döntés előtt nincs beolvasás");
    assert_eq!(gep.figyelt(), None);
    assert_eq!(gep.kihagyas(), None);
    Ok(())
}

#[test]
fn a_felderites_nem_a_felulet_szalan_fut() -> Eredmeny {
    let gep = Gep::uj("szal")?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;

    let szal = *pad
        .felderito_szal
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    assert!(szal.is_some_and(|szal| szal != std::thread::current().id()));
    Ok(())
}

#[test]
fn a_folytatas_a_harom_mappat_veszi_fel_es_azokat_figyeli() -> Eredmeny {
    let gep = Gep::uj("szuk")?;
    let elotte = gep.keptar_lenyomata()?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;

    pad.elemre_kattint("folytatas")?;

    assert!(!pad.parbeszed().get_nyitva());
    pad.kepekig(3)?;
    assert_eq!(gep.figyelt(), Some(gep.szuk()));
    pad.varj("a kihagyás mentése", |_| {
        gep.kihagyas().as_deref() == Some("true")
    })?;
    assert_eq!(gep.keptar_lenyomata()?, elotte, "a képtárba nem ír");

    // a figyelő minden felvett mappát jár: a második gyökér új képe is megjelenik
    kepet_ir(&gep.home.join("Pictures").join("uj.png"))?;
    pad.kepekig(4)
}

#[test]
fn a_masodik_valasztas_a_teljes_sajat_mappat_olvassa_be() -> Eredmeny {
    let gep = Gep::uj("szeles")?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;

    pad.elemre_kattint("masodik")?;
    assert!(pad.parbeszed().get_szeles());
    assert_eq!(
        pad.parbeszed().get_hatokor(),
        gep.home.to_string_lossy().as_ref()
    );
    pad.elemre_kattint("elso")?;
    assert!(!pad.parbeszed().get_szeles());
    pad.elemre_kattint("masodik")?;
    pad.rajz();
    pad.elemre_kattint("folytatas")?;

    pad.kepekig(4)?;
    assert_eq!(
        gep.figyelt(),
        Some(vec![gep.home.to_string_lossy().into_owned()])
    );
    Ok(())
}

/// A bezárás után semmi nincs elmentve, és a következő indulás ugyanazokból a fájlokból dönt.
/// A beállításíró háttérszálának előbb ad időt, hogy egy téves mentés is látszódjon.
fn semmi_nem_mentodott(pad: &mut Pad, gep: &Gep, migracio: bool) -> Eredmeny {
    for _ in 0..40 {
        pad.rajz();
    }
    super::super::oldalsav_felulet::varj_beallitas_mentesre(
        pad.kezelo.oldalsav_kezelo.borrow().iro.as_deref(),
    );
    assert_eq!(gep.figyelt(), None);
    assert_eq!(gep.kihagyas(), None);
    let kornyezet = Kornyezet::proba(&gep.home);
    match crate::elso_inditas::terv(&gep.gyorstar, &kornyezet) {
        crate::elso_inditas::Terv::Kerdezz(kerdes) => assert_eq!(kerdes.migracio, migracio),
        egyeb => return Err(format!("nem kérdez újra: {egyeb:?}")),
    }
    Ok(())
}

// PicasaPy `InitialScanDialog.qml`: `closePolicy: Popup.CloseOnEscape`, elutasítás-kezelő nélkül.
// A mappafelvétel és az átvétel csak az `acceptChoice`-ban van, a program fut tovább.
#[test]
fn az_esc_nem_vesz_fel_semmit_es_a_kovetkezo_indulaskor_ujra_kerdez() -> Eredmeny {
    let gep = Gep::uj("esc")?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;

    // a külső kattintás után is a párbeszédé a billentyű
    pad.kattint(60.0, 400.0);
    pad.leut(Key::Escape);

    assert!(!pad.parbeszed().get_nyitva());
    pad.kepekig(0)?;
    semmi_nem_mentodott(&mut pad, &gep, false)?;
    assert!(
        !pad.parbeszed().get_nyitva(),
        "ebben a futásban nem jön vissza"
    );
    Ok(())
}

#[test]
fn az_esc_a_frissites_masodik_lepeseben_sem_vesz_fel_semmit() -> Eredmeny {
    let gep = Gep::uj("esc-migracio")?;
    gep.hely
        .mappa("home/.wine/drive_c/users/a/AppData/Local/Google/Picasa2")?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;
    pad.elemre_kattint("folytatas")?;
    assert!(pad.parbeszed().get_nyitva());

    pad.leut(Key::Escape);

    assert!(!pad.parbeszed().get_nyitva());
    pad.kepekig(0)?;
    semmi_nem_mentodott(&mut pad, &gep, true)
}

#[test]
fn az_ablak_bezarasa_nyitott_parbeszednel_semmit_nem_ment() -> Eredmeny {
    let gep = Gep::uj("ablakbezaras")?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;

    pad.app.window().dispatch_event(WindowEvent::CloseRequested);

    semmi_nem_mentodott(&mut pad, &gep, false)?;
    assert_eq!(
        pad.kezelo.fotok_szama(),
        0,
        "a bezárás nem indít beolvasást"
    );
    Ok(())
}

#[test]
fn a_kulso_kattintas_nem_zar_es_a_menusor_sem_kap_egeret() -> Eredmeny {
    let gep = Gep::uj("modalis")?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;

    pad.kattint(60.0, 400.0);
    pad.kattint(14.0, 14.0);
    // a magyarázó szöveg nem választ
    pad.elemre_kattint("masodik-reszlet")?;

    assert!(pad.parbeszed().get_nyitva());
    assert!(!pad.parbeszed().get_szeles());
    assert_eq!(pad.app.global::<MenuAllapot>().get_nyitott(), -1);
    Ok(())
}

#[test]
fn a_billentyuzet_a_picasapy_szerint_jarja_es_valasztja_a_vezerloket() -> Eredmeny {
    let gep = Gep::uj("billentyu")?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;
    assert_eq!(pad.parbeszed().get_fokusz(), -1);

    for billentyu in [
        Key::Return.into(),
        SharedString::from(" "),
        Key::DownArrow.into(),
    ] {
        pad.leut(billentyu);
    }
    assert!(pad.parbeszed().get_nyitva() && !pad.parbeszed().get_szeles());

    let mut jaras = Vec::new();
    for _ in 0..4 {
        pad.leut(Key::Tab);
        jaras.push(pad.parbeszed().get_fokusz());
    }
    assert_eq!(jaras, [0, 1, 2, 0]);
    pad.shift_tab();
    assert_eq!(pad.parbeszed().get_fokusz(), 2);
    pad.shift_tab();
    assert_eq!(pad.parbeszed().get_fokusz(), 1);

    pad.leut(" ");
    assert!(pad.parbeszed().get_szeles());
    pad.shift_tab();
    pad.leut(" ");
    assert!(!pad.parbeszed().get_szeles());
    pad.leut(Key::Tab);
    pad.leut(Key::Tab);
    pad.leut(Key::Return);
    assert!(pad.parbeszed().get_nyitva(), "az Enter a gombon sem zár");
    pad.leut(" ");

    assert!(!pad.parbeszed().get_nyitva());
    pad.kepekig(3)?;
    assert_eq!(gep.figyelt(), Some(gep.szuk()));
    Ok(())
}

#[test]
fn korabbi_telepitesnel_a_frissites_ketlepcsos() -> Eredmeny {
    let gep = Gep::uj("migracio")?;
    gep.hely
        .mappa("home/.wine/drive_c/users/a/AppData/Local/Google/Picasa2Albums")?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;

    assert_eq!(
        pad.parbeszed().get_kerdes(),
        "A Picasa egyik régebbi verziója van a számítógépre telepítve. Frissíti a meglévő \
         képtárat, vagy újrakeresi a képeket a számítógépen?"
    );
    assert_eq!(
        pad.parbeszed().get_elso_felirat(),
        "A meglévő képtár frissítése"
    );
    assert_eq!(
        pad.parbeszed().get_masodik_felirat(),
        "Képek ismételt keresése a saját gépen"
    );
    assert_eq!(
        pad.parbeszed().get_elso_reszlet(),
        "Akkor válassza ezt az opciót, ha a Picasa 1-es verziójában kulcsszavakat vagy egyéni \
         albumokat használ, és ezeket a Picasa 3-as verziójában is meg szeretné őrizni."
    );
    assert!(pad
        .parbeszed()
        .get_masodik_reszlet()
        .starts_with("Akkor válassza ezt az opciót, ha szélesebb körű keresést"));
    assert_eq!(pad.parbeszed().get_hatokor(), "", "itt nincs hatókör-lista");

    pad.elemre_kattint("folytatas")?;
    assert!(pad.parbeszed().get_nyitva(), "a párbeszéd átvált");
    assert_eq!(
        pad.parbeszed().get_kerdes(),
        "A PicaRust készen áll arra, hogy képeket keressen a számítógépen"
    );
    assert_eq!(gep.figyelt(), None, "az első lépés még nem vesz fel semmit");

    pad.rajz();
    pad.elemre_kattint("folytatas")?;
    assert!(!pad.parbeszed().get_nyitva());
    pad.kepekig(3)?;
    assert_eq!(gep.figyelt(), Some(gep.szuk()));
    Ok(())
}

#[test]
fn figyelt_mappaval_nincs_parbeszed_es_azt_olvassa() -> Eredmeny {
    let gep = Gep::uj("masodik-indulas")?;
    std::fs::write(
        gep.gyorstar.join(FIGYELT_FAJL),
        format!("{}\n", gep.mappa("Egyeb")),
    )
    .map_err(|h| h.to_string())?;
    let mut pad = Pad::indit(&gep)?;

    pad.kepekig(1)?;
    assert!(!pad.parbeszed().get_nyitva());
    Ok(())
}

#[test]
fn megadott_gyokerrel_nincs_parbeszed_es_azt_olvassa() -> Eredmeny {
    let gep = Gep::uj("megadott")?;
    let mut pad = Pad::gyokerrel(&gep, gep.home.join("Egyeb"), true)?;

    pad.kepekig(1)?;
    assert!(!pad.parbeszed().get_nyitva());
    assert_eq!(gep.figyelt(), None);
    Ok(())
}

#[test]
fn nem_letezo_parancssori_mappanal_a_kerdes_megjelenik() -> Eredmeny {
    let gep = Gep::uj("nincs-gyoker")?;
    let mut pad = Pad::gyokerrel(&gep, gep.home.join("nincs-ilyen"), true)?;

    // a PicasaPy figyelmen kívül hagyja a nem létező útvonalat, és a kérdés a figyelt mappák
    // híján megjelenik; döntés előtt nincs beolvasás
    pad.megnyilasig()?;
    for _ in 0..20 {
        pad.rajz();
    }
    assert!(pad.parbeszed().get_nyitva());
    assert_eq!(pad.kezelo.fotok_szama(), 0, "döntés előtt nincs beolvasás");
    assert_eq!(gep.figyelt(), None);

    // a kérdés ettől ugyanúgy működik: a Folytatás a három szűk mappát veszi fel
    pad.elemre_kattint("folytatas")?;
    pad.kepekig(3)?;
    assert_eq!(gep.figyelt(), Some(gep.szuk()));
    Ok(())
}

#[test]
fn fajl_a_parancssori_gyoker_helyen_nem_mappa_ezert_a_kerdes_megjelenik() -> Eredmeny {
    let gep = Gep::uj("fajl-gyoker")?;
    let mut pad = Pad::gyokerrel(&gep, gep.home.join("Egyeb").join("kep.png"), true)?;

    pad.megnyilasig()?;
    assert!(pad.parbeszed().get_nyitva());
    assert_eq!(pad.kezelo.fotok_szama(), 0);
    Ok(())
}

#[test]
fn nem_letezo_parancssori_mappa_mellett_a_mentett_mappak_jonnek_kerdes_nelkul() -> Eredmeny {
    let gep = Gep::uj("nincs-gyoker-figyelt")?;
    std::fs::write(
        gep.gyorstar.join(FIGYELT_FAJL),
        format!("{}\n", gep.mappa("Egyeb")),
    )
    .map_err(|h| h.to_string())?;
    let mut pad = Pad::gyokerrel(&gep, gep.home.join("nincs-ilyen"), true)?;

    pad.kepekig(1)?;
    assert!(!pad.parbeszed().get_nyitva());
    Ok(())
}

#[test]
fn letezo_parancssori_mappa_a_mentett_mappak_helyett_jon_kerdes_nelkul() -> Eredmeny {
    let gep = Gep::uj("megadott-figyelt")?;
    std::fs::write(
        gep.gyorstar.join(FIGYELT_FAJL),
        format!("{}\n", gep.mappa("Documents")),
    )
    .map_err(|h| h.to_string())?;
    let mut pad = Pad::gyokerrel(&gep, gep.home.join("Egyeb"), true)?;

    // PicasaPy `_resolve_roots`: a parancssori gyökér a mentett mappák helyett jön, egyetlen kép
    // van (az Egyeb mappáé); a mappafigyelő sem veszi be a mentett Documents mappát
    pad.kepekig(1)?;
    for _ in 0..40 {
        pad.rajz();
    }
    assert_eq!(pad.kezelo.fotok_szama(), 1);
    assert!(!pad.parbeszed().get_nyitva());
    assert_eq!(gep.figyelt(), Some(vec![gep.mappa("Documents")]));
    Ok(())
}

/// A Picasa-átvétel felülete az ablakra kötve, a próba-gép adatmappájával.
fn atvetel_bekotve(pad: &Pad, gep: &Gep) -> crate::picasa_atvetel_felulet::Kezelo {
    crate::picasa_atvetel_felulet::teszthez_bekot(
        &pad.app,
        gep.gyorstar.clone(),
        None,
        crate::picasa_atvetel::KeresesiKornyezet::default(),
        crate::picasa_atvetel::UtvonalLekepzes::Azonos,
    )
}

// PicasaPy `MainWindowDialogStack.qml`: az `InitialScanDialog` bezárása után a migrációs ág
// `discoveryController.openImportDialog()`-gal nyitja az átvételi ajánlatot (#333).
#[test]
fn a_frissites_valasztasa_utan_az_atvetel_ajanlata_megnyilik() -> Eredmeny {
    let gep = Gep::uj("atvetel-nyitva")?;
    gep.hely
        .mappa("home/.wine/drive_c/users/a/AppData/Local/Google/Picasa2")?;
    let mut pad = Pad::indit(&gep)?;
    let _atvetel = atvetel_bekotve(&pad, &gep);
    pad.megnyilasig()?;
    assert!(!pad.app.get_picasa_dialog_open());

    pad.elemre_kattint("folytatas")?;
    assert!(
        !pad.app.get_picasa_dialog_open(),
        "az első lépés még nem kér átvételt"
    );
    pad.rajz();
    pad.elemre_kattint("folytatas")?;

    assert!(!pad.parbeszed().get_nyitva());
    // PicasaPy: előbb a választás mentése, csak utána az ajánlat; különben a két mentés a figyelt
    // mappák fájlján felülírhatná egymást. A mentés kész-üzenete előtt az ajánlat zárva van.
    pad.varj("az ajánlat megnyílása", |p| {
        p.app.get_picasa_dialog_open()
    })?;
    assert_eq!(
        gep.figyelt(),
        Some(gep.szuk()),
        "az ajánlat a választás mentése előtt nyílt meg"
    );
    assert_eq!(pad.app.get_picasa_dialog_mode().as_str(), "ajanlat");
    pad.kepekig(3)?;
    assert_eq!(gep.figyelt(), Some(gep.szuk()));
    Ok(())
}

// Az ajánlat és az első indítás mentése ugyanazt a figyelt mappa fájlt írja, ezért az ajánlat
// csak a választás mentése után nyílhat (PicasaPy: `applyInitialScan`, majd `importRequested`).
#[test]
fn az_ajanlat_a_valasztas_mentese_utan_nyilik_es_a_mentett_mappak_megmaradnak() -> Eredmeny {
    let gep = Gep::uj("atvetel-sorrend")?;
    gep.hely
        .mappa("home/.wine/drive_c/users/a/AppData/Local/Google/Picasa2")?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;
    let latott: Rc<RefCell<Vec<Option<Vec<String>>>>> = Rc::default();
    let (jegyzet, gyorstar_ut) = (Rc::clone(&latott), gep.gyorstar.clone());
    pad.app.on_picasa_offer_requested(move || {
        let bajtok = std::fs::read(gyorstar_ut.join(FIGYELT_FAJL)).ok();
        let lista = bajtok.and_then(|b| pr_scan::watched::read_watched_folders(&b).ok());
        jegyzet.borrow_mut().push(lista);
    });

    pad.elemre_kattint("folytatas")?;
    pad.rajz();
    pad.elemre_kattint("folytatas")?;
    pad.varj("az ajánlat kérése", |_| !latott.borrow().is_empty())?;

    assert_eq!(
        *latott.borrow(),
        [Some(gep.szuk())],
        "az ajánlat egyszer, a választás mentése után kért"
    );
    Ok(())
}

#[test]
fn az_ujrakeresest_valasztva_nincs_atvetel() -> Eredmeny {
    let gep = Gep::uj("atvetel-ujrakeres")?;
    gep.hely
        .mappa("home/.wine/drive_c/users/a/AppData/Local/Google/Picasa2")?;
    let mut pad = Pad::indit(&gep)?;
    let _atvetel = atvetel_bekotve(&pad, &gep);
    pad.megnyilasig()?;

    // a migrációs lépés „újrakeresés” választása a teljes gépet veszi, átvétel nélkül
    pad.elemre_kattint("masodik")?;
    pad.elemre_kattint("folytatas")?;

    assert!(!pad.parbeszed().get_nyitva());
    pad.kepekig(4)?;
    assert!(!pad.app.get_picasa_dialog_open());
    Ok(())
}

#[test]
fn korabbi_telepites_nelkul_nincs_atvetel() -> Eredmeny {
    let gep = Gep::uj("atvetel-nincs")?;
    let mut pad = Pad::indit(&gep)?;
    let _atvetel = atvetel_bekotve(&pad, &gep);
    pad.megnyilasig()?;

    pad.elemre_kattint("folytatas")?;

    pad.kepekig(3)?;
    assert!(!pad.app.get_picasa_dialog_open());
    Ok(())
}

#[path = "elso_inditas_kep_tesztek.rs"]
mod kep;
