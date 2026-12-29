//! A Beállítások párbeszéd működési, mentési és hatástesztjei (#874).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, SharedString};

use super::{bekot_kezelo, bekot_kezelo_valasztoval};
use crate::beallitas_tar;
use crate::felulet::Kezelo;
use crate::felulet_generalt::{
    AthelyezesAllapot, AthelyezesLap, BeallitasokAllapot, EszkoztippAllapot, ImportalasAllapot,
};
use crate::mappalista_nezet::RendszerMappak;
use crate::menusor_felulet::{bekot as menu_bekot, vegrehajt, Parancs};
use crate::ures_allapot::tesztek::probaablak;

pub(super) struct MunkaMappa(pub(super) PathBuf);

impl MunkaMappa {
    pub(super) fn uj(nev: &str) -> Result<Self, String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?;
        let s = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = gyoker
            .join(".tmp")
            .join(format!("pr-beallitasok-{nev}-{}-{s}", std::process::id()));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        // a program a célmappát feloldva menti: a várt utak is feloldottak legyenek
        Ok(Self(crate::munkasok::figyelt_gyokerek::feloldott_utvonal(
            &ut,
        )))
    }
}

impl Drop for MunkaMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Copy)]
pub(super) struct DialogGeometria {
    tartalom_x: f32,
    tartalom_y: f32,
    tartalom_szel: f32,
    tartalom_mag: f32,
}

impl DialogGeometria {
    pub(super) fn az_ablakban(
        ablak: &slint::platform::software_renderer::MinimalSoftwareWindow,
    ) -> Self {
        let meret = ablak.size();
        let w = (meret.width as f32).max(1.0);
        let h = (meret.height as f32).max(1.0);
        let panel_w = (w - 24.0).min(680.0);
        let panel_h = (h - 24.0).min(488.0);
        let px = ((w - panel_w) / 2.0).floor();
        let py = ((h - panel_h) / 2.0).floor();
        Self {
            tartalom_x: px,
            tartalom_y: py + 28.0,
            tartalom_szel: panel_w,
            tartalom_mag: panel_h - 28.0,
        }
    }

    pub(super) fn jelolo(&self, stack_y: f32) -> (f32, f32) {
        (
            self.tartalom_x + 194.0,
            self.tartalom_y + 43.0 + stack_y + 12.0,
        )
    }

    pub(super) fn tallozas(&self) -> (f32, f32) {
        (
            self.tartalom_x + self.tartalom_szel - 58.0,
            self.tartalom_y + 43.0 + 262.0 + 16.0,
        )
    }

    pub(super) fn nyelv_legordulo(&self) -> (f32, f32) {
        (self.tartalom_x + 260.0, self.tartalom_y + 43.0 + 246.0)
    }

    /// A nyitott nyelvlista felülről `hely`-edik látható sora (a lista a lap tetejéig ér).
    pub(super) fn nyelv_lista_sor(&self, hely: u8) -> (f32, f32) {
        (
            self.tartalom_x + 260.0,
            self.tartalom_y + 2.0 + 20.0 * f32::from(hely) + 10.0,
        )
    }

    pub(super) fn import_mezo(&self) -> (f32, f32) {
        (
            self.tartalom_x + 218.0,
            self.tartalom_y + 43.0 + 262.0 + 16.0,
        )
    }

    /// A nyelvi kérdés gombja: a panel bal felső sarkától `x`.
    fn kerdes_gomb(&self, x: f32) -> (f32, f32) {
        (self.tartalom_x + x, self.tartalom_y - 28.0 + 298.0)
    }

    pub(super) fn ok(&self) -> (f32, f32) {
        (
            self.tartalom_x + self.tartalom_szel - 96.0,
            self.tartalom_y + self.tartalom_mag - 27.0,
        )
    }

    pub(super) fn megse(&self) -> (f32, f32) {
        (
            self.tartalom_x + self.tartalom_szel - 41.0,
            self.tartalom_y + self.tartalom_mag - 27.0,
        )
    }

    pub(super) fn ful(&self, kozepe_x: f32) -> (f32, f32) {
        (self.tartalom_x + kozepe_x, self.tartalom_y + 22.0)
    }

    pub(super) fn jobb_nyil(&self) -> (f32, f32) {
        (
            self.tartalom_x + self.tartalom_szel - 23.0,
            self.tartalom_y + 22.0,
        )
    }

    pub(super) fn bal_nyil(&self) -> (f32, f32) {
        (self.tartalom_x + 23.0, self.tartalom_y + 22.0)
    }
}

pub(super) fn kattint(
    ablak: &slint::platform::software_renderer::MinimalSoftwareWindow,
    (x, y): (f32, f32),
) {
    let position = LogicalPosition::new(x, y);
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
}

/// A nyitott nyelvlistát a `sorszam`-adik tételig görgeti, és arra kattint.
pub(super) fn nyelv_sorra_kattint(
    ablak: &slint::platform::software_renderer::MinimalSoftwareWindow,
    geo: &DialogGeometria,
    sorszam: u8,
) {
    let (x, y) = geo.nyelv_lista_sor(0);
    let position = LogicalPosition::new(x, y);
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    for delta_y in [2000.0, -20.0 * f32::from(sorszam)] {
        ablak.dispatch_event(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y,
        });
    }
    kattint(ablak, (x, y));
}

pub(super) fn billentyu(ablak: &slint::platform::software_renderer::MinimalSoftwareWindow, k: Key) {
    let text: SharedString = k.into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text });
}

pub(super) fn varj_feltetelre(
    mit: &str,
    mut lepes: impl FnMut(),
    feltetel: impl Fn() -> bool,
) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(5);
    loop {
        slint::platform::update_timers_and_animations();
        lepes();
        if feltetel() {
            return Ok(());
        }
        if Instant::now() > hatarido {
            return Err(format!("időtúllépés: {mit}"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub(super) fn varj_ini_feltetelre(
    gyorstar: &Path,
    mit: &str,
    feltetel: impl Fn(&Path) -> bool,
) -> Result<(), String> {
    varj_feltetelre(mit, || {}, || feltetel(gyorstar))
}

pub(super) fn ures_rendszer_mappak() -> RendszerMappak {
    RendszerMappak {
        desktop: None,
        mydocs: None,
        mypics: None,
    }
}

#[test]
fn a_beallitasok_ok_ment_megse_es_esc_nem_ir_ujrainditaskor_visszatolt() -> Result<(), String> {
    let munka = MunkaMappa::uj("mentes")?;
    let keptar = munka.0.join("Kepek");
    let gyorstar = munka.0.join("gyorstar");
    let import_cel = munka.0.join("Importalt");
    fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
    fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    fs::create_dir_all(&import_cel).map_err(|h| h.to_string())?;
    let ini_ut = gyorstar.join("beallitasok.ini");
    let kezdeti_ini = "custom/ismeretlenKulcs=maradjon\n";
    fs::write(&ini_ut, kezdeti_ini).map_err(|h| h.to_string())?;

    {
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let mut kezelo = Kezelo::teszt_uj(
            &app,
            keptar.clone(),
            gyorstar.clone(),
            ures_rendszer_mappak(),
            Vec::new(),
        );
        menu_bekot(&app);
        let cel_valasztva = import_cel.clone();
        let _orzo = bekot_kezelo_valasztoval(
            &app,
            &kezelo,
            Arc::new(move |_| Ok(Some(cel_valasztva.clone()))),
        );
        let geo = DialogGeometria::az_ablakban(&ablak);

        // Nyitás a főmenüből
        vegrehajt(&app, Parancs::Beallitasok, &|| {});
        kezelo.utem(&app);
        let b = app.global::<BeallitasokAllapot>();
        assert!(b.get_nyitva(), "a menüpont nem nyitotta meg az ablakot");
        assert_eq!(b.get_ful(), 0, "első alkalommal az Általános fül nyílik");

        // Valódi egérkattintással módosítás, fülváltás, majd Mégse
        kattint(&ablak, geo.jelolo(6.0));
        kattint(&ablak, geo.jelolo(30.0));
        kattint(&ablak, geo.jelolo(54.0));
        kattint(&ablak, geo.jelolo(80.0));
        kattint(&ablak, geo.jelolo(128.0));
        kattint(&ablak, geo.jelolo(152.0));
        kattint(&ablak, geo.jelolo(188.0));
        kattint(&ablak, geo.nyelv_legordulo());
        nyelv_sorra_kattint(&ablak, &geo, 9);
        let nyelv_kerdes_megnyilt = b.get_varo_nyelv().as_str() == "en";
        billentyu(&ablak, Key::Escape);
        let nyelv_kerdes_elutasitva = b.get_p_nyelv().as_str() == "hu";
        assert!(
            b.get_p_album_kivetel_kerdes_nelkul()
                && !b.get_p_frissites()
                && nyelv_kerdes_megnyilt
                && nyelv_kerdes_elutasitva,
            "a funkció nélküli beállítások nem lettek szerkeszthetők: album={}, frissítés={}, nyelvkérdés={}, nyelv-visszaállt={}",
            b.get_p_album_kivetel_kerdes_nelkul(),
            b.get_p_frissites(),
            nyelv_kerdes_megnyilt,
            nyelv_kerdes_elutasitva,
        );
        kattint(&ablak, geo.tallozas());
        varj_feltetelre(
            "tallózás válasza",
            || kezelo.utem(&app),
            || b.get_p_import_cel().as_str() == import_cel.to_string_lossy().as_ref(),
        )?;
        kattint(&ablak, geo.ful(91.0));
        assert_eq!(b.get_ful(), 1, "az E-mail fül nem váltott");
        kattint(&ablak, geo.megse());
        kezelo.utem(&app);
        varj_ini_feltetelre(&gyorstar, "a Mégse fülmentése", |ut| {
            beallitas_tar::ertek(ut, "options/lastUsedPage").as_deref() == Some("1")
        })?;
        let most_ini = fs::read_to_string(&ini_ut).map_err(|h| h.to_string())?;
        assert_eq!(
            most_ini,
            format!("{kezdeti_ini}options/lastUsedPage=1\n"),
            "a Mégse a fülön kívül mást is írt"
        );
        assert!(b.get_effektusok(), "a Mégse nem dobta el az effektusokat");
        assert!(
            !b.get_egy_kattintas(),
            "a Mégse nem dobta el az egyetlen kattintásra történő kilépés beállítását"
        );
        assert!(
            !b.get_album_kivetel_kerdes_nelkul()
                && b.get_frissites()
                && b.get_nyelv().as_str() == "hu",
            "a Mégse nem dobta el az Általános fül piszkozatát"
        );
        assert!(app.global::<EszkoztippAllapot>().get_engedelyezve());

        // Módosítás, majd Escape billentyű
        vegrehajt(&app, Parancs::Beallitasok, &|| {});
        kezelo.utem(&app);
        assert_eq!(b.get_ful(), 1, "Mégse után is a legutóbbi fül nyílik");
        b.set_ful(0);
        kattint(&ablak, geo.jelolo(6.0));
        billentyu(&ablak, Key::Escape);
        kezelo.utem(&app);
        assert!(!b.get_nyitva(), "az Esc nem zárta be");
        varj_ini_feltetelre(&gyorstar, "az Esc fülmentése", |ut| {
            beallitas_tar::ertek(ut, "options/lastUsedPage").as_deref() == Some("0")
        })?;
        let most_ini = fs::read_to_string(&ini_ut).map_err(|h| h.to_string())?;
        assert_eq!(
            most_ini,
            format!("{kezdeti_ini}options/lastUsedPage=0\n"),
            "az Esc a fülön kívül mást is írt"
        );

        // Módosítás, Tallózás, fülváltás, majd OK egérrel
        vegrehajt(&app, Parancs::Beallitasok, &|| {});
        kezelo.utem(&app);
        kattint(&ablak, geo.jelolo(6.0));
        kattint(&ablak, geo.jelolo(30.0));
        kattint(&ablak, geo.jelolo(54.0));
        kattint(&ablak, geo.jelolo(80.0));
        kattint(&ablak, geo.jelolo(128.0));
        kattint(&ablak, geo.jelolo(152.0));
        kattint(&ablak, geo.jelolo(188.0));
        kattint(&ablak, geo.nyelv_legordulo());
        nyelv_sorra_kattint(&ablak, &geo, 9);
        assert_eq!(b.get_varo_nyelv().as_str(), "en");
        billentyu(&ablak, Key::Return);
        assert_eq!(b.get_p_nyelv().as_str(), "en");
        kattint(&ablak, geo.tallozas());
        varj_feltetelre(
            "tallózás másodszorra",
            || kezelo.utem(&app),
            || b.get_p_import_cel().as_str() == import_cel.to_string_lossy().as_ref(),
        )?;
        kattint(&ablak, geo.ful(91.0));
        assert_eq!(b.get_ful(), 1);
        kattint(&ablak, geo.ok());
        kezelo.utem(&app);
        assert!(!b.get_nyitva(), "az OK nem zárta be");

        varj_ini_feltetelre(&gyorstar, "OK mentés", |ut| {
            beallitas_tar::ertek(ut, "import/defaultdestination").is_some()
        })?;
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "custom/ismeretlenKulcs").as_deref(),
            Some("maradjon")
        );
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "view/uiTransitions").as_deref(),
            Some("false")
        );
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "view/showTooltips").as_deref(),
            Some("false")
        );
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "view/singleClickExit").as_deref(),
            Some("true")
        );
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "import/autoexclude").as_deref(),
            Some("false")
        );
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "view/disposePreviewsOnExit"),
            None,
            "a nem módosított kulcs is íródott"
        );
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "confirm/delete/remember").as_deref(),
            Some("true")
        );
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "confirm/deletePermanently/remember"),
            None,
            "a végleges törlés kulcsához az ablak nem nyúlhat"
        );
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "confirm/removeFromAlbum/remember").as_deref(),
            Some("true")
        );
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "updates/autoCheck").as_deref(),
            Some("false")
        );
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "general/language_pending").as_deref(),
            Some("en")
        );
        assert_eq!(beallitas_tar::ertek(&gyorstar, "general/language"), None);
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "import/defaultdestination").as_deref(),
            Some(import_cel.to_string_lossy().as_ref())
        );
        assert_eq!(
            beallitas_tar::ertek(&gyorstar, "options/lastUsedPage").as_deref(),
            Some("1")
        );

        // Újranyitás ugyanabban a folyamatban
        vegrehajt(&app, Parancs::Beallitasok, &|| {});
        kezelo.utem(&app);
        assert_eq!(
            b.get_ful(),
            1,
            "újranyitáskor nem a megjegyzett fül nyílt meg"
        );
        billentyu(&ablak, Key::Return);
        kezelo.utem(&app);
        assert!(!b.get_nyitva(), "az Enter nem zárta be");
    }

    // Újraindítás szimulálása azonos gyorstárral, külön Slint-szálon
    std::thread::spawn(move || -> Result<(), String> {
        let (ablak2, app2) = probaablak()?;
        ablak2.set_size(PhysicalSize::new(1000, 680));
        let mut kezelo2 =
            Kezelo::teszt_uj(&app2, keptar, gyorstar, ures_rendszer_mappak(), Vec::new());
        menu_bekot(&app2);
        let _orzo2 = bekot_kezelo(&app2, &kezelo2);
        let b2 = app2.global::<BeallitasokAllapot>();
        assert!(
            !b2.get_effektusok(),
            "újraindítás után nem töltötte vissza az effektusokat"
        );
        assert!(
            !b2.get_segedjelolesek(),
            "újraindítás után nem töltötte vissza a segédjelöléseket"
        );
        assert!(
            b2.get_egy_kattintas(),
            "újraindítás után nem állította vissza az egyetlen kattintásra történő kilépés beállítását"
        );
        assert!(
            !b2.get_masodpeldany(),
            "újraindítás után nem töltötte vissza a másodpéldányt"
        );
        assert!(
            b2.get_torles_kerdes_nelkul(),
            "újraindítás után nem töltötte vissza a törlési beállítást"
        );
        assert!(
            b2.get_album_kivetel_kerdes_nelkul() && !b2.get_frissites(),
            "újraindítás után nem töltötte vissza az albumkivételt vagy a frissítést"
        );
        assert_eq!(
            b2.get_import_cel().as_str(),
            import_cel.to_string_lossy().as_ref(),
            "újraindítás után nem töltötte vissza az importálás célmappáját"
        );
        assert!(
            !app2.global::<EszkoztippAllapot>().get_engedelyezve(),
            "újraindítás után nem tiltotta le az eszköztippeket"
        );
        assert!(
            !app2
                .global::<EszkoztippAllapot>()
                .get_effektusok_engedelyezve(),
            "újraindítás után nem tiltotta le az effektusokat"
        );
        vegrehajt(&app2, Parancs::Beallitasok, &|| {});
        kezelo2.utem(&app2);
        assert_eq!(
            b2.get_ful(),
            1,
            "újraindítás után nem a megjegyzett fülön nyílt meg"
        );
        assert_eq!(b2.get_nyelv().as_str(), "en");
        Ok(())
    })
    .join()
    .map_err(|_| "az újraindítási próbaszál pánikolt".to_owned())?
}

#[test]
fn a_kapcsolok_a_valodi_funkciokat_vezerlik() -> Result<(), String> {
    let munka = MunkaMappa::uj("hatas")?;
    let keptar = munka.0.join("Kepek");
    let mappa = keptar.join("Album");
    let gyorstar = munka.0.join("gyorstar");
    let uj_cel = munka.0.join("UjCel");
    fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    fs::create_dir_all(&uj_cel).map_err(|h| h.to_string())?;
    let kep = mappa.join("a.jpg");
    fs::write(&kep, b"jpg").map_err(|h| h.to_string())?;

    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let mut kezelo = Kezelo::teszt_uj(
        &app,
        keptar.clone(),
        gyorstar.clone(),
        ures_rendszer_mappak(),
        Vec::new(),
    );
    menu_bekot(&app);
    let _orzo = bekot_kezelo(&app, &kezelo);
    // próba-Lomtár: a törlés nem nyúl a felhasználó Lomtárához
    let _lemezen = crate::lemezen_megkeres_felulet::bekot_inditoval(
        &app,
        &kezelo.allapot,
        crate::lemezen_megkeres::Platform::futo(),
        Arc::new(crate::lemezen_megkeres_felulet::ValodiIndito),
        kezelo.felulet_ki.clone(),
        Some(munka.0.join("Lomtar")),
        (
            Some(gyorstar.clone()),
            kezelo.oldalsav_kezelo.borrow().iro.clone(),
        ),
    );
    let betoltott_mappak = pr_scan::fa_beolvas(&keptar);
    kezelo.teszt_betolt_figyelo_nelkul(&app, betoltott_mappak)?;
    assert!(kezelo.fotok_szama() > 0, "a mintakép nem töltődött be");

    // Egy bélyegkép betöltése a gyorsítótárba, majd törlése a Beállításokon keresztül
    let foto = kezelo.allapot.borrow().fotok[0].clone();
    kezelo.allapot.borrow_mut().kep_erkezett(0, &foto, None);
    assert_eq!(kezelo.allapot.borrow().belyegkep_memoria_db(), 1);

    vegrehajt(&app, Parancs::Beallitasok, &|| {});
    kezelo.utem(&app);
    let b = app.global::<BeallitasokAllapot>();
    b.set_p_effektusok(false);
    b.set_p_segedjelolesek(false);
    b.set_p_egy_kattintas(true);
    b.set_p_import_cel(uj_cel.to_string_lossy().into_owned().into());
    b.set_p_masodpeldany(false);
    b.set_p_torles_kerdes_nelkul(true);
    b.set_p_gyorsitotar(true);
    // a megnyitás előtti bélyegképkéréseket kivesszük a sorból
    let kert_utak = |kezelo: &Kezelo| -> Vec<PathBuf> {
        let mut kepernyo = vec![slint::Rgb8Pixel::default(); 1000 * 680];
        ablak.request_redraw();
        ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut kepernyo, 1000);
        });
        let allapot = kezelo.allapot.borrow();
        let utak: Vec<PathBuf> = std::iter::from_fn(|| allapot.munkak().kivesz_surgos())
            .map(|munka| munka.foto.ut)
            .collect();
        utak
    };
    let _korabbi = kert_utak(&kezelo);
    b.invoke_ok_kerve();
    kezelo.utem(&app);
    assert!(
        kert_utak(&kezelo).contains(&kep),
        "a látható bélyegképet a törlés után nem kérte újra"
    );

    varj_ini_feltetelre(&gyorstar, "hatás mentés", |ut| {
        beallitas_tar::ertek(ut, "confirm/delete/remember").as_deref() == Some("true")
    })?;
    assert!(!b.get_gyorsitotar(), "a gyorsítótár-jelölő nem állt vissza");
    assert_eq!(
        kezelo.allapot.borrow().belyegkep_memoria_db(),
        0,
        "a gyorsítótár törlése nem ürítette ki a memóriát"
    );
    assert!(app.get_nezo_egy_kattintas_kilepes());
    assert!(!app.global::<EszkoztippAllapot>().get_engedelyezve());
    assert!(!app
        .global::<EszkoztippAllapot>()
        .get_effektusok_engedelyezve());
    // az importáló a feloldás válasza után kapja a célt (#1100)
    varj_feltetelre(
        "az Importálás célmappája nem frissült",
        || kezelo.utem(&app),
        || {
            app.global::<ImportalasAllapot>().get_cel_utvonal().as_str()
                == uj_cel.to_string_lossy().as_ref()
        },
    )?;
    assert!(
        !app.global::<ImportalasAllapot>().get_masodpeldany_kizarva(),
        "az Importálás másodpéldány-szűrése nem frissült"
    );

    // Törlés megerősítés nélkül
    kezelo.allapot.borrow_mut().kijeloles_frissit(&[0]);
    kezelo.kijeloles_kozzetetele(&app);
    app.set_van_kijeloles(true);
    app.global::<AthelyezesAllapot>().invoke_torles_kert();
    varj_feltetelre(
        "a törlés kérdés nélkül lefut",
        || {
            kezelo.utem(&app);
            assert_ne!(
                app.global::<AthelyezesAllapot>().get_lap(),
                AthelyezesLap::Megerosites,
                "a megerősítő ablak mégis megnyílt"
            );
        },
        || !kep.exists(),
    )?;
    Ok(())
}

#[test]
fn a_funkcio_nelkuli_sorok_szerkeszthetok_es_a_nyilak_tultolaskor_gorgetnek() -> Result<(), String>
{
    let (ablak, app) = probaablak()?;
    // 504x412 ablakban a tartalom 480x360, ezért a 9 fül túlcsordul
    ablak.set_size(PhysicalSize::new(504, 412));
    menu_bekot(&app);
    vegrehajt(&app, Parancs::Beallitasok, &|| {});
    let b = app.global::<BeallitasokAllapot>();
    assert!(b.get_nyitva());
    let geo = DialogGeometria::az_ablakban(&ablak);
    kattint(&ablak, geo.jelolo(152.0));
    kattint(&ablak, geo.jelolo(188.0));
    assert!(b.get_p_album_kivetel_kerdes_nelkul());
    assert!(!b.get_p_frissites());

    // Görgetőnyilak működése túlcsordulásnál
    assert_eq!(b.get_eltolas(), 0);
    kattint(&ablak, geo.jobb_nyil());
    assert!(b.get_eltolas() < 0, "a jobb görgetőnyíl nem görgetett");
    kattint(&ablak, geo.bal_nyil());
    assert_eq!(b.get_eltolas(), 0, "a bal görgetőnyíl nem görgetett vissza");
    Ok(())
}

#[test]
fn a_nyelvvalasztas_megerositest_ker_es_a_megse_elveti() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    menu_bekot(&app);
    vegrehajt(&app, Parancs::Beallitasok, &|| {});
    let b = app.global::<BeallitasokAllapot>();
    let geo = DialogGeometria::az_ablakban(&ablak);
    kattint(&ablak, geo.nyelv_legordulo());
    nyelv_sorra_kattint(&ablak, &geo, 9);
    assert_eq!(b.get_varo_nyelv().as_str(), "en");
    assert_eq!(b.get_p_nyelv().as_str(), "hu");
    billentyu(&ablak, Key::Escape);
    assert_eq!(b.get_varo_nyelv().as_str(), "");
    assert_eq!(b.get_p_nyelv().as_str(), "hu");
    for (gomb, sor, vart) in [
        (357.0, 9, "en"),  // Igen
        (423.0, 16, "en"), // Nem
        (494.0, 16, "en"), // Mégse
    ] {
        kattint(&ablak, geo.nyelv_legordulo());
        nyelv_sorra_kattint(&ablak, &geo, sor);
        assert_ne!(b.get_varo_nyelv().as_str(), "", "nem jött fel a kérdés");
        kattint(&ablak, geo.kerdes_gomb(gomb));
        assert_eq!(
            b.get_varo_nyelv().as_str(),
            "",
            "a gomb nem zárta a kérdést"
        );
        assert_eq!(b.get_p_nyelv().as_str(), vart);
    }
    billentyu(&ablak, Key::Escape);
    assert!(!b.get_nyitva());
    assert_eq!(b.get_nyelv().as_str(), "hu");
    Ok(())
}
