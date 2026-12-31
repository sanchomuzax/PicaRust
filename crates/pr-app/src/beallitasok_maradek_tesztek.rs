//! A #874 Beállítások hátralévő pontjainak és ellenpróbáinak tesztjei.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};

use super::beallitasok_felulet_tesztek::{
    billentyu, kattint, ures_rendszer_mappak, varj_feltetelre, varj_ini_feltetelre,
    DialogGeometria, MunkaMappa,
};
use super::{bekot_kezelo, bekot_kezelo_valasztoval, Orzo};
use crate::beallitas_tar;
use crate::felulet::Kezelo;
use crate::felulet_generalt::{
    AppWindow, BeallitasokAllapot, HibasavAllapot, ImportalasAllapot, MentesiCella,
};
use crate::menusor_felulet::{bekot as menu_bekot, vegrehajt, Parancs};
use crate::ures_allapot::tesztek::{probaablak, ProbaOra};

fn rajzol(ablak: &MinimalSoftwareWindow, szel: usize, mag: usize) -> Vec<Rgb8Pixel> {
    let mut kep = vec![Rgb8Pixel::default(); szel * mag];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut kep, szel);
    });
    kep
}

fn dupla_kattint(ablak: &MinimalSoftwareWindow, (x, y): (f32, f32)) {
    kattint(ablak, (x, y));
    kattint(ablak, (x, y));
}

fn szoveg_billentyu(ablak: &MinimalSoftwareWindow, szoveg: &str, shift: bool) {
    let shift_szoveg: SharedString = Key::Shift.into();
    if shift {
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: shift_szoveg.clone(),
        });
    }
    let text: SharedString = szoveg.into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text });
    if shift {
        ablak.dispatch_event(WindowEvent::KeyReleased { text: shift_szoveg });
    }
}

fn billentyu_modositoval(ablak: &MinimalSoftwareWindow, k: Key, shift: bool) {
    let text: SharedString = k.into();
    szoveg_billentyu(ablak, text.as_str(), shift);
}

fn nezo_keppont(ablak: &MinimalSoftwareWindow) -> (f32, f32) {
    let meret = ablak.size();
    let w = meret.width as f32;
    let h = meret.height as f32;
    // A képterület a nezo_szerkeszto.slint szerint: x >= 294, y >= 60+29=89, szel = w - 308
    (
        294.0 + (w - 308.0) / 2.0,
        89.0 + (h - 29.0 - 105.0 - 90.0) / 2.0,
    )
}

fn valasztott_mappak(gyorstar: &Path) -> Vec<PathBuf> {
    fs::read(gyorstar.join("watchedfolders.txt"))
        .ok()
        .and_then(|bajtok| pr_scan::watched::read_watched_folders(&bajtok).ok())
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

/// Amíg ez áll a rendszer-utótagban, a megnyitás háttérolvasása még nem érkezett meg.
const MEG_OLVAS: &str = "még olvas";

struct ProbaKornyezet {
    munka: MunkaMappa,
    keptar: PathBuf,
    gyorstar: PathBuf,
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    orzo: Orzo,
}

impl ProbaKornyezet {
    fn uj(nev: &str, ini: &str) -> Result<Self, String> {
        let munka = MunkaMappa::uj(nev)?;
        let keptar = munka.0.join("Kepek");
        let gyorstar = munka.0.join("gyorstar");
        fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
        fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        fs::write(gyorstar.join("beallitasok.ini"), ini).map_err(|h| h.to_string())?;
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let kezelo = Kezelo::teszt_uj(
            &app,
            keptar.clone(),
            gyorstar.clone(),
            ures_rendszer_mappak(),
            Vec::new(),
        );
        menu_bekot(&app);
        let orzo = bekot_kezelo(&app, &kezelo);
        Ok(Self {
            munka,
            keptar,
            gyorstar,
            ablak,
            app,
            kezelo,
            orzo,
        })
    }

    fn nyit(&mut self) {
        // a rendszer-utótagot a háttérben futó olvasás írja felül: addig várunk, nem rögzített ideig
        self.app
            .global::<BeallitasokAllapot>()
            .set_rendszer_utotag(MEG_OLVAS.into());
        vegrehajt(&self.app, Parancs::Beallitasok, &|| {});
        let hatar = Instant::now() + Duration::from_secs(30);
        while Instant::now() < hatar
            && self
                .app
                .global::<BeallitasokAllapot>()
                .get_rendszer_utotag()
                == MEG_OLVAS
        {
            self.porget(Duration::from_millis(15));
        }
        self.porget(Duration::from_millis(50));
    }

    /// A felület időzítőit és a háttérszálak válaszait dolgozza fel `ideig`.
    fn porget(&mut self, ideig: Duration) {
        let hatar = Instant::now() + ideig;
        while Instant::now() < hatar {
            slint::platform::update_timers_and_animations();
            self.kezelo.utem(&self.app);
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

/// 1. pont: Egykattintásos kilépés a nézőből képen és videón valódi egérkattintással.
#[test]
fn egykattintasos_kilepes_kepre_es_videora_valodi_kattintassal() -> Result<(), String> {
    let mut p = ProbaKornyezet::uj("egykattintas", "")?;
    let album = p.keptar.join("Album");
    fs::create_dir_all(&album).map_err(|h| h.to_string())?;
    let kep_ut = album.join("a.png");
    let video_ut = album.join("b.mp4");
    image::RgbImage::from_pixel(8, 8, image::Rgb([120, 140, 160]))
        .save_with_format(&kep_ut, image::ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    fs::write(&video_ut, b"mp4").map_err(|h| h.to_string())?;
    let mappak = pr_scan::fa_beolvas(&p.keptar);
    p.kezelo.teszt_betolt_figyelo_nelkul(&p.app, mappak)?;
    let pont = nezo_keppont(&p.ablak);

    // Kikapcsolt beállítás mellett a képre adott kattintás nem zárja be a nézőt
    assert!(p.kezelo.nyiss_nezot(&p.app, 0));
    rajzol(&p.ablak, 1000, 680);
    {
        let ora = ProbaOra::megallit();
        kattint(&p.ablak, pont);
        ora.leptet(Duration::from_millis(500));
    }
    assert!(
        p.app.get_nezo_nyitva(),
        "kikapcsolva a képre kattintás bezárta a nézőt"
    );

    // Kikapcsolva a videóra adott dupla kattintás zárja be (VideoExitGestureArea)
    assert!(p.kezelo.nyiss_nezot(&p.app, 1));
    assert!(p.app.get_nezo_aktualis_video());
    rajzol(&p.ablak, 1000, 680);
    {
        let ora = ProbaOra::megallit();
        kattint(&p.ablak, pont);
        ora.leptet(Duration::from_millis(500));
    }
    assert!(
        p.app.get_nezo_nyitva(),
        "kikapcsolva az egyetlen kattintás bezárta a videónézőt"
    );
    dupla_kattint(&p.ablak, pont);
    p.kezelo.utem(&p.app);
    assert!(
        !p.app.get_nezo_nyitva(),
        "kikapcsolva a dupla kattintás sem zárta be a videónézőt"
    );

    // Bekapcsolás a Beállítások ablakon keresztül
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.jelolo(54.0));
    kattint(&p.ablak, geo.ok());
    assert!(p.app.get_nezo_egy_kattintas_kilepes());

    // Állóképen az egyetlen kattintás a dupla kattintási idő előtt még nem, utána bezárja
    assert!(p.kezelo.nyiss_nezot(&p.app, 0));
    assert!(!p.app.get_nezo_aktualis_video());
    rajzol(&p.ablak, 1000, 680);
    {
        let ora = ProbaOra::megallit();
        kattint(&p.ablak, pont);
        ora.leptet(Duration::from_millis(150));
        assert!(
            p.app.get_nezo_nyitva(),
            "a dupla kattintási idő előtt bezárta a nézőt"
        );
    }
    {
        let ora = ProbaOra::megallit();
        ora.leptet(Duration::from_millis(300));
    }
    p.kezelo.utem(&p.app);
    assert!(
        !p.app.get_nezo_nyitva(),
        "a dupla kattintási idő lejárta után sem zárta be a képre adott kattintás"
    );

    // Kiegyenesítés eszközben nem zár be az egyetlen kattintás
    assert!(p.kezelo.nyiss_nezot(&p.app, 0));
    let mut sz = p.app.get_szerkeszto_allapot();
    sz.aktiv_eszkoz = "tilt".into();
    p.app.set_szerkeszto_allapot(sz);
    rajzol(&p.ablak, 1000, 680);
    {
        let ora = ProbaOra::megallit();
        kattint(&p.ablak, pont);
        ora.leptet(Duration::from_millis(500));
    }
    assert!(
        p.app.get_nezo_nyitva(),
        "aktív kiegyenesítésnél az egyetlen kattintás bezárta a nézőt"
    );

    // Videón bekapcsolva egyetlen kattintás bezárja a nézőt
    let mut sz = p.app.get_szerkeszto_allapot();
    sz.aktiv_eszkoz = "".into();
    p.app.set_szerkeszto_allapot(sz);
    assert!(p.kezelo.nyiss_nezot(&p.app, 1));
    assert!(p.app.get_nezo_aktualis_video());
    rajzol(&p.ablak, 1000, 680);
    {
        let ora = ProbaOra::megallit();
        kattint(&p.ablak, pont);
        ora.leptet(Duration::from_millis(500));
    }
    p.kezelo.utem(&p.app);
    assert!(
        !p.app.get_nezo_nyitva(),
        "bekapcsolva a videóra adott kattintás nem zárta be a nézőt"
    );
    Ok(())
}

/// 3. pont: A Tallózás hibája a Beállítások ablak fölött látszik és kattintható.
#[test]
fn a_tallozas_hibasavja_a_beallitasok_ablak_folott_latszik_es_kattinthato() -> Result<(), String> {
    let mut p = ProbaKornyezet::uj("hiba-z", "")?;
    p.orzo = bekot_kezelo_valasztoval(
        &p.app,
        &p.kezelo,
        Arc::new(|_| Err("tallózási teszthiba".to_owned())),
    );
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    let app = p.app.as_weak();
    varj_feltetelre(
        "hibasáv megjelenése",
        || {},
        || {
            app.upgrade().is_some_and(|a| {
                a.global::<HibasavAllapot>()
                    .get_szoveg()
                    .contains("tallózási teszthiba")
            })
        },
    )?;

    let kep = rajzol(&p.ablak, 1000, 680);
    // A piros hibasáv (#c0392b) az ablak y=72..113 sávjában látszik a Beállítások fátyla fölött
    let mut jobb_x = None;
    let mut kozepe_y = None;
    for y in 72..120 {
        for x in 0..1000 {
            let px = kep[y * 1000 + x];
            if px == Rgb8Pixel::new(0xc0, 0x39, 0x2b) {
                jobb_x = Some(jobb_x.map_or(x, |regi: usize| regi.max(x)));
                if kozepe_y.is_none() {
                    kozepe_y = Some(y + 18);
                }
            }
        }
    }
    let jobb = jobb_x.ok_or("a hibasáv nem látszik a Beállítások ablak fölött")?;
    let cy = kozepe_y.unwrap_or(92);
    // A Bezárás gomb 65 px széles a piros sáv jobb szélén (8 px margó)
    let bezar_x = (jobb.saturating_sub(36)) as f32;
    kattint(&p.ablak, (bezar_x, cy as f32));
    assert!(
        p.app.global::<HibasavAllapot>().get_szoveg().is_empty(),
        "a hibasáv Bezárás gombja nem kattintható a Beállítások fölött"
    );
    assert!(
        p.app.global::<BeallitasokAllapot>().get_nyitva(),
        "a hibasáv bezárása bezárta a Beállítások ablakot"
    );
    Ok(())
}

/// 9. pont: A futó importálás bezárási kérdése a Beállítások fátyla fölött látszik és kattintható.
#[test]
fn bezarasi_kerdes_futo_importalasnal_a_beallitasok_folott_latszik_es_kattinthato(
) -> Result<(), String> {
    let mut p = ProbaKornyezet::uj("bezaras-z", "")?;
    p.nyit();
    let imp = p.app.global::<ImportalasAllapot>();
    imp.set_foablak_bezaras_kerdes(true);
    let gyenge = p.app.as_weak();
    imp.on_foablak_bezaras_folytatasa(move || {
        if let Some(a) = gyenge.upgrade() {
            a.global::<ImportalasAllapot>()
                .set_foablak_bezaras_kerdes(false);
        }
    });
    let kep = rajzol(&p.ablak, 1000, 680);
    // A "Kilépés most" zöld gombja (#4cb000..#3c9200) látszik középen, a Beállítások fölött
    let van_zold = (360..410).any(|y| {
        (480..590).any(|x| {
            let px = kep[y * 1000 + x];
            px.g > 140 && px.r < 90 && px.b < 30
        })
    });
    assert!(
        van_zold,
        "az ImportalasBezarasKerdes a Beállítások fátyla alá szorult"
    );
    // A "Folytatás" gomb jobb széle x=660, y=372..401 körül van
    kattint(&p.ablak, (625.0, 386.0));
    assert!(
        !imp.get_foablak_bezaras_kerdes(),
        "a Folytatás gomb nem volt kattintható a Beállítások fölött"
    );
    Ok(())
}

/// 4. és 10. pont: Nyitott mappaválasztó melletti OK és Mégse után érkező mappaválasztás.
#[test]
fn nyitott_mappavalaszto_melletti_ok_menti_a_megse_pedig_eldobja_a_kesobbi_mappat(
) -> Result<(), String> {
    let mut p = ProbaKornyezet::uj("tallozas-ok-megse", "")?;
    let cel_ok = p.munka.0.join("ValasztottOk");
    let cel_megse = p.munka.0.join("ValasztottMegse");
    fs::create_dir_all(&cel_ok).map_err(|h| h.to_string())?;
    fs::create_dir_all(&cel_megse).map_err(|h| h.to_string())?;

    // Külön gátcsatornával szabályozzuk, mikor tér vissza a mappaválasztó
    let (indit_ki, indit_be) = mpsc::channel::<mpsc::Receiver<PathBuf>>();
    let indit_be = Arc::new(Mutex::new(indit_be));
    p.orzo = bekot_kezelo_valasztoval(
        &p.app,
        &p.kezelo,
        Arc::new(move |_| {
            let be = indit_be
                .lock()
                .ok()
                .and_then(|b| b.recv_timeout(Duration::from_secs(5)).ok())
                .ok_or_else(|| "hiányzó gát".to_owned())?;
            let ut = be
                .recv_timeout(Duration::from_secs(5))
                .map_err(|h| h.to_string())?;
            Ok(Some(ut))
        }),
    );

    // 1. eset: Tallózás megnyitása, majd Mégse, végül késői mappaérkezés -> elvetődik
    let (valasz_ki_1, valasz_be_1) = mpsc::channel();
    indit_ki.send(valasz_be_1).map_err(|h| h.to_string())?;
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    assert!(p.app.global::<BeallitasokAllapot>().get_fuggoben_tallozas());
    kattint(&p.ablak, geo.megse());
    assert!(!p.app.global::<BeallitasokAllapot>().get_nyitva());
    valasz_ki_1
        .send(cel_megse.clone())
        .map_err(|h| h.to_string())?;
    // a függő jelzés már a Mégsével törlődik: a késői válasz feldolgozására külön várni kell
    p.porget(Duration::from_millis(400));
    assert_eq!(
        beallitas_tar::ertek(&p.gyorstar, "import/defaultdestination"),
        None,
        "Mégse után érkező mappa nem mentődhet el"
    );
    assert!(
        !valasztott_mappak(&p.gyorstar).contains(&cel_megse),
        "Mégse után érkező mappa nem kerülhet figyelésbe"
    );

    // 2. eset: Tallózás megnyitása, majd OK még nyitott mappaválasztónál, végül mappaérkezés -> mentődik és hat
    let (valasz_ki_2, valasz_be_2) = mpsc::channel();
    indit_ki.send(valasz_be_2).map_err(|h| h.to_string())?;
    p.nyit();
    kattint(&p.ablak, geo.tallozas());
    assert!(p.app.global::<BeallitasokAllapot>().get_fuggoben_tallozas());
    kattint(&p.ablak, geo.ok());
    valasz_ki_2
        .send(cel_ok.clone())
        .map_err(|h| h.to_string())?;
    varj_ini_feltetelre(
        &p.gyorstar,
        "nyitott mappaválasztó melletti OK mentése",
        |ut| {
            beallitas_tar::ertek(ut, "import/defaultdestination").as_deref()
                == Some(cel_ok.to_string_lossy().as_ref())
        },
    )?;
    varj_feltetelre(
        "nyitott mappaválasztó melletti OK hatása",
        || p.kezelo.utem(&p.app),
        || {
            p.app
                .global::<ImportalasAllapot>()
                .get_cel_utvonal()
                .as_str()
                == cel_ok.to_string_lossy().as_ref()
                && valasztott_mappak(&p.gyorstar).contains(&cel_ok)
        },
    )?;
    Ok(())
}

/// 6. pont: Nyitáskor OK fókusz, Tab-bejárás, Shift+F1 súgó, és a fülsor nyila a sáv felét lépi.
#[test]
fn billentyuzet_ok_fokusz_tab_bejaras_shift_f1_sugo_es_fulnyil_lepes() -> Result<(), String> {
    let mut p = ProbaKornyezet::uj("billentyu", "")?;
    p.nyit();

    // Nyitáskor az OK gombon van a fókusz: a Szóköz az OK-t nyomja és ment
    p.app.global::<BeallitasokAllapot>().set_p_effektusok(false);
    szoveg_billentyu(&p.ablak, " ", false);
    assert!(
        !p.app.global::<BeallitasokAllapot>().get_nyitva(),
        "nyitáskor az OK gombon kell lennie a fókusznak (Szóköz bezár)"
    );
    assert!(
        !p.app.global::<BeallitasokAllapot>().get_effektusok(),
        "nyitáskori Szóköznek az OK elfogadását kell futtatnia"
    );

    // Tab az OK-ról a Mégse gombra visz, ott a Szóköz elvet
    p.nyit();
    p.app.global::<BeallitasokAllapot>().set_p_effektusok(true);
    billentyu(&p.ablak, Key::Tab);
    szoveg_billentyu(&p.ablak, " ", false);
    assert!(
        !p.app.global::<BeallitasokAllapot>().get_nyitva(),
        "Tab után a Mégse gombra kerül a fókusz (Szóköz elvet)"
    );
    assert!(
        !p.app.global::<BeallitasokAllapot>().get_effektusok(),
        "a Mégse gomb Szóközre nem fogadhatja el a módosítást"
    );

    // Shift+Tab az OK-ról visszafelé a Tallózás gombra visz
    p.nyit();
    let tallozas_jel = Arc::new(Mutex::new(false));
    let tallozas_masolat = Arc::clone(&tallozas_jel);
    p.orzo = bekot_kezelo_valasztoval(
        &p.app,
        &p.kezelo,
        Arc::new(move |_| {
            if let Ok(mut g) = tallozas_masolat.lock() {
                *g = true;
            }
            Ok(None)
        }),
    );
    billentyu_modositoval(&p.ablak, Key::Tab, true);
    szoveg_billentyu(&p.ablak, " ", false);
    varj_feltetelre(
        "Shift+Tab után Tallózás Szóközre indul",
        || p.kezelo.utem(&p.app),
        || tallozas_jel.lock().is_ok_and(|g| *g),
    )?;

    // Tab a fülsortól az első jelölőre (Speciális effektusok)
    p.nyit();
    let kezdeti_effektus = p.app.global::<BeallitasokAllapot>().get_p_effektusok();
    billentyu(&p.ablak, Key::Tab); // OK -> Mégse
    billentyu(&p.ablak, Key::Tab); // Mégse -> Fülsor
    billentyu(&p.ablak, Key::Tab); // Fülsor -> Speciális effektusok
    szoveg_billentyu(&p.ablak, " ", false);
    assert_ne!(
        p.app.global::<BeallitasokAllapot>().get_p_effektusok(),
        kezdeti_effektus,
        "a Tab-bejárással elért jelölő Szóközre nem kapcsolt"
    );

    // Shift+F1 megnyitja a súgót, az Esc csak a súgót zárja be, a Beállítások ablak nyitva marad
    billentyu_modositoval(&p.ablak, Key::F1, true);
    billentyu(&p.ablak, Key::Escape);
    assert!(
        p.app.global::<BeallitasokAllapot>().get_nyitva(),
        "Shift+F1 súgó után az első Esc-nek csak a súgót szabad bezárnia"
    );
    billentyu(&p.ablak, Key::Escape);
    assert!(
        !p.app.global::<BeallitasokAllapot>().get_nyitva(),
        "a második Esc zárja a Beállítások ablakot"
    );

    // 480x360 tartalomnál (504x412 ablak) a fülsor szélessége 456 px -> a nyíl fele (~228 px) lép
    p.ablak.set_size(PhysicalSize::new(504, 412));
    p.nyit();
    let b = p.app.global::<BeallitasokAllapot>();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    assert_eq!(b.get_eltolas(), 0);
    kattint(&p.ablak, geo.jobb_nyil());
    assert!(
        b.get_eltolas() <= -150,
        "a fülsor nyilának a sáv szélességének felét (~228 px, legfeljebb a görgetés végéig) kell lépnie, nem 80-at: {}",
        b.get_eltolas()
    );
    Ok(())
}

/// Egérrel váltott jelölő után a Szóköz ugyanazt a jelölőt váltja, a nyelvlista nyilakkal és
/// Enterrel kezelhető, a nyelvkérdés Entere pedig a fókuszban lévő gombot nyomja.
#[test]
fn billentyuzet_eger_utani_szokoz_nyelvlista_es_nyelvkerdes() -> Result<(), String> {
    let mut p = ProbaKornyezet::uj("billentyu-nyelv", "")?;
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    let b = p.app.global::<BeallitasokAllapot>();
    let kezdeti = b.get_p_effektusok();
    kattint(&p.ablak, geo.import_mezo());
    szoveg_billentyu(&p.ablak, " ", false);
    assert!(b.get_nyitva(), "a célmező Szóköze elfogadta az ablakot");
    kattint(&p.ablak, geo.jelolo(6.0));
    assert_ne!(b.get_p_effektusok(), kezdeti, "a kattintás nem váltott");
    szoveg_billentyu(&p.ablak, " ", false);
    assert!(b.get_nyitva(), "a Szóköz bezárta az ablakot");
    assert_eq!(b.get_p_effektusok(), kezdeti, "a Szóköz nem váltott vissza");

    b.set_p_nyelv("hu".into());
    let lista_le_enter = || {
        kattint(&p.ablak, geo.nyelv_legordulo());
        rajzol(&p.ablak, 1000, 680);
        billentyu(&p.ablak, Key::DownArrow);
        billentyu(&p.ablak, Key::Return);
    };
    lista_le_enter();
    assert_eq!(b.get_varo_nyelv().as_str(), "nl", "a magyar utáni nyelv");
    // Tab a „Nem” gombra: ott az Enter elutasít
    billentyu(&p.ablak, Key::Tab);
    billentyu(&p.ablak, Key::Return);
    assert_eq!(b.get_varo_nyelv().as_str(), "");
    assert_eq!(
        b.get_p_nyelv().as_str(),
        "hu",
        "a „Nem” elfogadta a nyelvet"
    );
    // az új kérdés megint az „Igen” gombbal nyílik
    lista_le_enter();
    billentyu(&p.ablak, Key::Return);
    assert_eq!(b.get_p_nyelv().as_str(), "nl");
    assert!(b.get_nyitva());

    // az Esc választás nélkül csak a listát zárja
    kattint(&p.ablak, geo.nyelv_legordulo());
    rajzol(&p.ablak, 1000, 680);
    billentyu(&p.ablak, Key::DownArrow);
    billentyu(&p.ablak, Key::Escape);
    assert!(b.get_nyitva() && !b.get_nyelv_valaszto_nyitva());
    assert_eq!(b.get_varo_nyelv().as_str(), "");
    Ok(())
}

/// 7. pont: A régi disposePreviewsOnExit=true érték OK után üríti a gyorsítótárat, és sortöréses cél nem rontja el az INI-t.
#[test]
fn regi_dispose_previews_ertek_ok_utan_torol_es_sortoreses_cel_nem_ir_uj_sort() -> Result<(), String>
{
    let mut p = ProbaKornyezet::uj("regi-cache", "view/disposePreviewsOnExit=true\n")?;
    let album = p.keptar.join("Album");
    fs::create_dir_all(&album).map_err(|h| h.to_string())?;
    fs::write(album.join("a.jpg"), b"jpg").map_err(|h| h.to_string())?;
    let mappak = pr_scan::fa_beolvas(&p.keptar);
    p.kezelo.teszt_betolt_figyelo_nelkul(&p.app, mappak)?;
    let foto = p.kezelo.allapot.borrow().fotok[0].clone();
    p.kezelo.allapot.borrow_mut().kep_erkezett(0, &foto, None);
    assert_eq!(p.kezelo.allapot.borrow().belyegkep_memoria_db(), 1);

    p.nyit();
    let b = p.app.global::<BeallitasokAllapot>();
    assert!(
        b.get_p_gyorsitotar(),
        "a régi disposePreviewsOnExit=true nem jelent meg bejelölve"
    );
    // Érintés nélkül OK: üríti a gyorsítótárat és false-ra írja vissza a kulcsot
    b.set_p_import_cel("/tmp/rossz\nbeillesztes=1".into());
    b.invoke_ok_kerve();
    p.kezelo.utem(&p.app);
    varj_ini_feltetelre(&p.gyorstar, "disposePreviewsOnExit visszaáll", |ut| {
        beallitas_tar::ertek(ut, "view/disposePreviewsOnExit").as_deref() == Some("false")
    })?;
    assert_eq!(
        p.kezelo.allapot.borrow().belyegkep_memoria_db(),
        0,
        "érintetlen régi disposePreviewsOnExit=true OK után nem ürítette a gyorsítótárat"
    );
    let ini = fs::read_to_string(p.gyorstar.join("beallitasok.ini")).map_err(|h| h.to_string())?;
    assert!(
        !ini.contains("beillesztes=1")
            && beallitas_tar::ertek(&p.gyorstar, "import/defaultdestination").is_none(),
        "a sortörést tartalmazó célmappa beíródott a beállításfájlba: {ini}"
    );
    Ok(())
}

/// 8. pont: Hálózati import-cél nem kerül a figyelt mappák közé, és Windowson a figyelt ellenőrzés kis- és nagybetű-független.
#[test]
fn halozati_import_cel_nem_kerul_figyelesbe_es_windows_kisnagybetu_nem_szamit() -> Result<(), String>
{
    assert!(
        !super::importcel_figyelendo_e(
            r"\\szerver\megosztas\Import",
            &[r"C:\Kepek".to_owned()],
            true,
            pr_index::halozati_utvonal_e,
            |_| true,
        ),
        "a hálózati UNC import-cél nem kerülhet a figyelt mappák közé"
    );
    assert!(
        !super::importcel_figyelendo_e(
            r"c:\kepek\AlMappa",
            &[r"C:\Kepek".to_owned()],
            true,
            |_| false,
            |_| true,
        ),
        "Windowson a kis- és nagybetűben eltérő figyelt mappa alatti cél nem kerülhet be újra"
    );
    assert!(
        super::importcel_figyelendo_e(
            r"C:\MasikMappa",
            &[r"C:\Kepek".to_owned()],
            true,
            |_| false,
            |_| true,
        ),
        "a nem figyelt helyi mappa figyelhető"
    );
    Ok(())
}

/// 10. pont: Indulás és megnyitás közötti beállításfájl-változás és sorszám alapú régi olvasás elvetése.
#[test]
fn indulas_utani_ini_valtozas_betoltodik_es_regi_olvasas_elvetodik() -> Result<(), String> {
    let mut p = ProbaKornyezet::uj("kulso-valtozas", "view/uiTransitions=true\n")?;
    // Más párbeszéd vagy külső folyamat átírja az INI-t indulás után, még a megnyitás előtt
    fs::write(
        p.gyorstar.join("beallitasok.ini"),
        "view/uiTransitions=false\nconfirm/delete/remember=true\n",
    )
    .map_err(|h| h.to_string())?;
    p.nyit();
    assert!(
        !p.app.global::<BeallitasokAllapot>().get_p_effektusok()
            && p.app
                .global::<BeallitasokAllapot>()
                .get_p_torles_kerdes_nelkul(),
        "az indulás és megnyitás közti INI-változás nem töltődött be"
    );

    // Késleltetett régi olvasás elvetése sorszám alapján újranyitás után
    let iro = p
        .kezelo
        .oldalsav_kezelo
        .borrow()
        .iro
        .clone()
        .ok_or("nincs író")?;
    billentyu(&p.ablak, Key::Escape);
    fs::write(
        p.gyorstar.join("beallitasok.ini"),
        "view/uiTransitions=true\n",
    )
    .map_err(|h| h.to_string())?;
    // 1. nyitás: az olvasása lefut, de a válasza feldolgozatlanul a sorban marad
    vegrehajt(&p.app, Parancs::Beallitasok, &|| {});
    std::thread::sleep(Duration::from_millis(300));
    billentyu(&p.ablak, Key::Escape);
    fs::write(
        p.gyorstar.join("beallitasok.ini"),
        "view/uiTransitions=false\n",
    )
    .map_err(|h| h.to_string())?;
    // 2. nyitás: a saját olvasása még az íróra vár, tehát csak a régi válasz érkezhet meg
    iro.kesleltet(Duration::from_millis(900));
    p.nyit();
    assert!(
        !p.app.global::<BeallitasokAllapot>().get_p_effektusok(),
        "az előző megnyitás elkésett olvasása felülírta az újat"
    );
    let app_gyenge = p.app.as_weak();
    varj_feltetelre(
        "az új olvasás megérkezik",
        || p.kezelo.utem(&p.app),
        || {
            app_gyenge.upgrade().is_some_and(|a| {
                !a.global::<BeallitasokAllapot>()
                    .get_p_torles_kerdes_nelkul()
            })
        },
    )?;
    assert!(!p.app.global::<BeallitasokAllapot>().get_p_effektusok());
    Ok(())
}

/// 10. pont: Az effektuskapcsoló hatása egy valódi Slint animáción (Mentési értesítő becsúszása).
#[test]
fn effektuskapcsolo_valodi_animacion_hat() -> Result<(), String> {
    let mut p = ProbaKornyezet::uj("animacio", "")?;
    // A MentesiCellaElem jobbról csúszik be (x=1000-247=753), zöld sávja #3b8f00
    let zold = Rgb8Pixel::new(0x3b, 0x8f, 0x00);
    let cel_y = 680 - 144 + 10;

    // 1. Effektusok bekapcsolva: közvetlenül hozzáadás után az elem még csúszik (nincs a végponton)
    let ora = ProbaOra::megallit();
    p.app
        .global::<HibasavAllapot>()
        .set_mentesi_cellak(ModelRc::new(VecModel::from(vec![MentesiCella {
            azonosito: 1,
            szoveg: "kep.jpg".into(),
            utasitas: "a megtekintéshez kattintson ide".into(),
            mappa: "/tmp".into(),
        }])));
    slint::platform::update_timers_and_animations();
    let kep_be = rajzol(&p.ablak, 1000, 680);
    assert_ne!(
        kep_be[cel_y * 1000 + 756],
        zold,
        "bekapcsolt effektusnál az animációnak még nem szabad a végponton lennie"
    );
    ora.leptet(Duration::from_millis(700));
    let kep_vege = rajzol(&p.ablak, 1000, 680);
    assert_eq!(
        kep_vege[cel_y * 1000 + 756],
        zold,
        "az animáció végén a zöld sávnak a célhelyén kell állnia"
    );

    // Töröljük a cellát, kikapcsoljuk az effektusokat a Beállításokon keresztül
    p.app
        .global::<HibasavAllapot>()
        .set_mentesi_cellak(ModelRc::default());
    rajzol(&p.ablak, 1000, 680);
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.jelolo(6.0));
    kattint(&p.ablak, geo.ok());

    // 2. Effektusok kikapcsolva: azonnali megjelenés a végponton, 0 ms animációval
    let _ora = ProbaOra::megallit();
    p.app
        .global::<HibasavAllapot>()
        .set_mentesi_cellak(ModelRc::new(VecModel::from(vec![MentesiCella {
            azonosito: 2,
            szoveg: "kep2.jpg".into(),
            utasitas: "a megtekintéshez kattintson ide".into(),
            mappa: "/tmp".into(),
        }])));
    slint::platform::update_timers_and_animations();
    let kep_ki = rajzol(&p.ablak, 1000, 680);
    assert_eq!(
        kep_ki[cel_y * 1000 + 756],
        zold,
        "kikapcsolt effektusnál az animációnak 0 ms alatt a végponton kell lennie"
    );
    Ok(())
}
