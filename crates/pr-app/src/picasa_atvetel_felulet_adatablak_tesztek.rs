//! Az adatablak (PicasaDataImportDialog) felületi próbái, valódi egéreseményekkel.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::{Model, PhysicalSize, Rgb8Pixel};

use super::*;
use crate::picasa_atvetel_felulet::segedek::{kattint, varj_feltetel, TesztPicasa};
use crate::ures_allapot::tesztek::probaablak;

#[path = "picasa_atvetel_felulet_1206_tesztek.rs"]
mod javitas_1206;
#[path = "picasa_atvetel_felulet_minta_tesztek.rs"]
mod minta_tesztek;
#[path = "picasa_atvetel_felulet_motor_tesztek.rs"]
mod motor_tesztek;

const SZELES: usize = 1000;
const MAGAS: usize = 680;
const ADAT_MEZO: &str = "/adat/mezo";

/// A mappaválasztó hívásainak `(kiindulo, cim)` párjai.
type ValasztoNaplo = Arc<Mutex<Vec<(String, String)>>>;

fn eredmeny() -> AdatImportEredmeny {
    AdatImportEredmeny {
        mappak: 2,
        kulcsszo: 3,
        hely: 1,
        arc: 4,
        kihagyott: 5,
        videodatum: 6,
        videodatum_hiba: 7,
    }
}

fn importalo(
    futtato: impl Fn(&Muvelet, &[PicasaTelepites]) -> Result<Option<AdatImportEredmeny>, String>
        + Send
        + Sync
        + 'static,
) -> Szolgaltatasok {
    Szolgaltatasok {
        adatimport: Arc::new(move |muvelet, telepitesek, _| futtato(muvelet, telepitesek)),
        ..Szolgaltatasok::default()
    }
}

/// Az első futás azonnal sikeres, a többi a kapura vár, majd hibával áll le.
fn kapus_importalo(elso_azonnal: bool) -> (Szolgaltatasok, mpsc::Sender<()>) {
    let (kapu, varakozo) = mpsc::channel::<()>();
    let varakozo = Mutex::new(varakozo);
    let hivasok = AtomicUsize::new(0);
    let szolgaltatasok = importalo(move |_, _| {
        if elso_azonnal && hivasok.fetch_add(1, Ordering::SeqCst) == 0 {
            return Ok(Some(eredmeny()));
        }
        varakozo
            .lock()
            .map_err(|hiba| hiba.to_string())?
            .recv_timeout(Duration::from_secs(10))
            .map_err(|hiba| hiba.to_string())?;
        Err("szándékos hiba".to_string())
    });
    (szolgaltatasok, kapu)
}

fn adatablak_megnyitasa(app: &AppWindow, mezo: &str) {
    app.set_picasa_source_folder(mezo.into());
    app.invoke_picasa_import_requested();
}

fn import_kattintas(app: &AppWindow) {
    kattint(
        app,
        app.get_picasa_import_gomb_x(),
        app.get_picasa_import_gomb_y(),
    );
}

fn adat_tallozas_kattintas(app: &AppWindow) {
    kattint(
        app,
        app.get_picasa_adat_tallozas_gomb_x(),
        app.get_picasa_adat_tallozas_gomb_y(),
    );
}

/// A mappaválasztó egymás után adja a megadott válaszokat; a hívások `(kiindulo, cim)` párját naplózza.
fn valaszto_sorban(
    valaszok: Vec<Result<Option<PathBuf>, String>>,
) -> (Szolgaltatasok, ValasztoNaplo) {
    let naplo = Arc::new(Mutex::new(Vec::new()));
    let sor = Mutex::new(valaszok.into_iter());
    let naplo_ki = Arc::clone(&naplo);
    let szolgaltatasok = Szolgaltatasok {
        mappavalaszto: Arc::new(move |kiindulo, cim| {
            if let Ok(mut naplo) = naplo_ki.lock() {
                naplo.push((kiindulo.to_string(), cim.to_string()));
            }
            sor.lock()
                .map_err(|hiba| hiba.to_string())?
                .next()
                .unwrap_or(Ok(None))
        }),
        ..Szolgaltatasok::default()
    };
    (szolgaltatasok, naplo)
}

fn felderitesi_adat(javaslatok: usize) -> FelderitesiAdat {
    FelderitesiAdat {
        telepitesek: vec![PicasaTelepites {
            cimke: "Teszt".to_string(),
            picasa2_mappa: Some("/minta/Picasa2".to_string()),
            picasa2_albums_mappa: None,
            watched_folders_fajl: None,
        }],
        javaslatok: (0..javaslatok)
            .map(|index| JavasoltMappa {
                utvonal: format!("/minta/fotok/{index}"),
                kijelolve: true,
            })
            .collect(),
    }
}

fn rajzol(ablak: &MinimalSoftwareWindow) -> Vec<Rgb8Pixel> {
    let mut puffer = vec![Rgb8Pixel::default(); SZELES * MAGAS];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, SZELES);
    });
    puffer
}

#[test]
fn a_hatterfelderites_nem_torli_a_nyitott_adatablak_eredmenyet() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (ablak, app) = probaablak()?;
    let picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        importalo(|_, _| Ok(Some(eredmeny()))),
        || {},
    );
    adatablak_megnyitasa(&app, ADAT_MEZO);
    import_kattintas(&app);
    assert!(
        varj_feltetel(&ablak, || app.get_picasa_import_headline().as_str()
            == "Kész."),
        "az import nem fejeződött be: {:?}",
        app.get_picasa_import_headline()
    );

    // a háttérfelderítés az import után érkezik meg: előbb az induláskori, aztán az interaktív
    picasa
        .ki
        .send(Uzenet::IndulasiFelderites {
            mar_megvolt: false,
            adat: Some(felderitesi_adat(1)),
        })
        .map_err(|hiba| hiba.to_string())?;
    assert!(varj_feltetel(&ablak, || app
        .get_picasa_javaslatok()
        .row_count()
        == 1));
    assert_eq!(app.get_picasa_import_headline().as_str(), "Kész.");
    assert!(app.get_picasa_import_result_visible());

    picasa
        .ki
        .send(Uzenet::InteraktivFelderites(Ok(felderitesi_adat(2))))
        .map_err(|hiba| hiba.to_string())?;
    assert!(varj_feltetel(&ablak, || app
        .get_picasa_javaslatok()
        .row_count()
        == 2));
    assert_eq!(
        app.get_picasa_import_headline().as_str(),
        "Kész.",
        "a háttérfelderítés visszaállította az adatablak címsorát"
    );
    assert_eq!(
        app.get_picasa_import_result().as_str(),
        "2 mappa frissült: 3 kulcsszó, 1 hely, 4 név."
    );
    assert!(app.get_picasa_import_result_visible());
    Ok(())
}

#[test]
fn a_hatterfelderites_nem_torli_a_nyitott_adatablak_hibajat() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (ablak, app) = probaablak()?;
    let picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        importalo(|_, _| Err("szándékos hiba".to_string())),
        || {},
    );
    adatablak_megnyitasa(&app, ADAT_MEZO);
    import_kattintas(&app);
    let hiba_cimsor = "Az átvétel nem fejeződött be: szándékos hiba";
    assert!(varj_feltetel(&ablak, || {
        app.get_picasa_import_headline().as_str() == hiba_cimsor
    }));

    picasa
        .ki
        .send(Uzenet::InteraktivFelderites(Ok(felderitesi_adat(1))))
        .map_err(|hiba| hiba.to_string())?;
    assert!(varj_feltetel(&ablak, || app
        .get_picasa_javaslatok()
        .row_count()
        == 1));

    assert_eq!(
        app.get_picasa_import_headline().as_str(),
        hiba_cimsor,
        "a háttérfelderítés letörölte az adatablak hibaüzenetét"
    );
    Ok(())
}

#[test]
fn az_uj_futas_es_a_hiba_elrejti_az_elozo_futas_masodlagos_sorait() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (szolgaltatasok, kapu) = kapus_importalo(true);
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        szolgaltatasok,
        || {},
    );
    adatablak_megnyitasa(&app, ADAT_MEZO);
    import_kattintas(&app);
    assert!(varj_feltetel(&ablak, || !app
        .get_picasa_import_video_dates()
        .is_empty()));
    assert!(!app.get_picasa_import_video_errors().is_empty());
    assert!(!app.get_picasa_import_skipped().is_empty());

    // a második futás indul: az előző futás másodlagos sorai nem maradhatnak ott
    import_kattintas(&app);
    assert!(app.get_picasa_import_running());
    assert_eq!(app.get_picasa_import_video_dates().as_str(), "");
    assert_eq!(app.get_picasa_import_video_errors().as_str(), "");
    assert_eq!(
        app.get_picasa_import_skipped().as_str(),
        "",
        "az új futás közben az előző futás kihagyott-sora látszik"
    );

    // a második futás hibával áll le: a sorok ekkor sem térhetnek vissza
    kapu.send(()).map_err(|hiba| hiba.to_string())?;
    assert!(varj_feltetel(&ablak, || {
        app.get_picasa_import_headline()
            .starts_with("Az átvétel nem fejeződött be")
    }));
    assert_eq!(app.get_picasa_import_video_dates().as_str(), "");
    assert_eq!(app.get_picasa_import_video_errors().as_str(), "");
    assert_eq!(app.get_picasa_import_skipped().as_str(), "");
    assert!(!app.get_picasa_import_result_visible());
    Ok(())
}

#[test]
fn futo_import_alatt_a_modell_sem_zarja_be_az_adatablakot() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (szolgaltatasok, kapu) = kapus_importalo(false);
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        szolgaltatasok,
        || {},
    );
    adatablak_megnyitasa(&app, ADAT_MEZO);
    import_kattintas(&app);
    assert!(app.get_picasa_import_running());

    app.invoke_picasa_bezaras_kerve();

    assert!(
        app.get_picasa_dialog_open(),
        "a futó import alatt bezáródott az adatablak"
    );
    kapu.send(()).map_err(|hiba| hiba.to_string())?;
    assert!(varj_feltetel(&ablak, || !app.get_picasa_import_running()));
    app.invoke_picasa_bezaras_kerve();
    assert!(
        !app.get_picasa_dialog_open(),
        "a futás után nem zárható az ablak"
    );
    Ok(())
}

#[test]
fn az_adat_mod_visszajelzese_torlodik_import_inditasakor() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (mut szolgaltatasok, _naplo) = valaszto_sorban(vec![Err("nincs zenity".to_string())]);
    szolgaltatasok.adatimport = Arc::new(|_, _, _| Ok(Some(eredmeny())));
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        szolgaltatasok,
        || {},
    );
    adatablak_megnyitasa(&app, ADAT_MEZO);
    adat_tallozas_kattintas(&app);
    assert!(
        varj_feltetel(&ablak, || app
            .get_picasa_statusz_kiirt()
            .contains("A mappaválasztó nem indult el: nincs zenity")),
        "a tallózási hiba nem látszik az adatablakban"
    );

    import_kattintas(&app);

    assert!(
        !app.get_picasa_statusz_kiirt().contains("nincs zenity"),
        "az import indítása után a tallózási hiba a címsor helyén maradt: {:?}",
        app.get_picasa_statusz_kiirt()
    );
    Ok(())
}

#[test]
fn az_adat_mod_visszajelzese_torlodik_sikeres_tallozaskor_es_a_mezo_kitoltodik(
) -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let valasztott = PathBuf::from(&minta.adatmappa);
    let (szolgaltatasok, naplo) =
        valaszto_sorban(vec![Err("nincs zenity".to_string()), Ok(Some(valasztott))]);
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        szolgaltatasok,
        || {},
    );
    adatablak_megnyitasa(&app, ADAT_MEZO);
    adat_tallozas_kattintas(&app);
    assert!(varj_feltetel(&ablak, || app
        .get_picasa_statusz_kiirt()
        .contains("nincs zenity")));

    adat_tallozas_kattintas(&app);

    assert!(
        varj_feltetel(&ablak, || app.get_picasa_source_folder().as_str()
            == minta.adatmappa),
        "a sikeres tallózás nem írta be a mappát"
    );
    assert!(
        !app.get_picasa_statusz_kiirt().contains("nincs zenity"),
        "a sikeres tallózás után a régi hiba látszik: {:?}",
        app.get_picasa_statusz_kiirt()
    );
    let naplo = naplo.lock().map_err(|hiba| hiba.to_string())?.clone();
    assert_eq!(naplo.len(), 2);
    assert_eq!(
        naplo[0],
        (
            ADAT_MEZO.to_string(),
            "Válassza ki a Picasa2-adatmappát".to_string()
        ),
        "az adatablak tallózása a mező tartalmából indul"
    );
    Ok(())
}

#[test]
fn az_adatablak_cime_kirajzolodik_a_panel_folott() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_dialog_open(true);
    let cimmel = rajzol(&ablak);
    app.set_picasa_data_title("".into());
    let cim_nelkul = rajzol(&ablak);

    let eltero = cimmel
        .iter()
        .zip(&cim_nelkul)
        .enumerate()
        .filter(|(_, (egyik, masik))| egyik != masik)
        .map(|(index, _)| (index % SZELES, index / SZELES))
        .collect::<Vec<_>>();

    assert!(
        !eltero.is_empty(),
        "az adat mód címe sehol nem rajzolódik ki"
    );
    let panel_x = app.get_picasa_dialog_x();
    let panel_y = app.get_picasa_dialog_y();
    let szelesseg = app.get_picasa_dialog_szelesseg();
    assert!(
        eltero.iter().all(|(x, y)| {
            let (x, y) = (*x as f32, *y as f32);
            x >= panel_x && x < panel_x + szelesseg && y >= panel_y - 26.0 && y < panel_y
        }),
        "a cím nem a panel feletti címsávban jelenik meg"
    );
    Ok(())
}

#[test]
fn a_videoeredmeny_nelkuli_kihagyott_sor_osszehuzodik() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let mut adat = crate::picasa_atvetel::AdatImportAllapot::default();
    adat.sikeres_befejezes(crate::picasa_atvetel::AdatImportEredmeny {
        mappak: 2,
        kulcsszo: 3,
        hely: 1,
        arc: 4,
        kihagyott: 5,
        videodatum: 0,
        videodatum_hiba: 0,
    });
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_dialog_open(true);
    for magassag in [675, 680, 685] {
        ablak.set_size(PhysicalSize::new(1000, magassag));
        slint::platform::update_timers_and_animations();
        megjelenites::adatimport_feluletet_frissit(&app, &adat);

        assert_eq!(
            app.get_picasa_import_skipped_y(),
            97.0,
            "a kihagyott sor nem húzódott össze {magassag}px ablakmagasságnál"
        );
    }
    Ok(())
}

#[test]
fn telepites_nelkul_az_import_nincs_talalat_uzenetet_ad() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        KeresesiKornyezet::default(),
        UtvonalLekepzes::Azonos,
    );
    adatablak_megnyitasa(&app, "");

    import_kattintas(&app);

    assert!(
        varj_feltetel(&ablak, || app.get_picasa_import_headline().as_str()
            == "Nem találtunk Picasa-adatokat ezen a gépen."),
        "a nincs találat ág nem jelent meg: {:?}",
        app.get_picasa_import_headline()
    );
    assert!(!app.get_picasa_import_running());
    Ok(())
}

/// Az adatimport futtatójának hívásai: `(művelet, a kapott telepítések)`.
type ImportHivasok = Arc<Mutex<Vec<(Muvelet, Vec<PicasaTelepites>)>>>;

fn naplozo_importalo() -> (Szolgaltatasok, ImportHivasok) {
    let hivasok: ImportHivasok = Arc::default();
    let naplo = Arc::clone(&hivasok);
    let szolgaltatasok = importalo(move |muvelet, telepitesek| {
        if let Ok(mut naplo) = naplo.lock() {
            naplo.push((muvelet.clone(), telepitesek.to_vec()));
        }
        Ok(Some(eredmeny()))
    });
    (szolgaltatasok, hivasok)
}

fn hivasok_szama(hivasok: &ImportHivasok) -> usize {
    hivasok.lock().map_or(0, |hivasok| hivasok.len())
}

/// Üres mezővel a futó keresésre várakozik az import, és a keresés eredményével indul.
#[test]
fn az_ures_mezos_import_megvarja_a_futo_kereses_eredmenyet() -> Result<(), String> {
    let minta = TesztPicasa::uj(false)?;
    let (szolgaltatasok, hivasok) = naplozo_importalo();
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        szolgaltatasok,
        || {},
    );
    adatablak_megnyitasa(&app, "");

    import_kattintas(&app);

    assert!(app.get_picasa_import_running());
    assert_eq!(
        hivasok_szama(&hivasok),
        0,
        "az import nem várta meg a futó keresést"
    );
    assert!(
        varj_feltetel(&ablak, || app.get_picasa_import_headline().as_str()
            == "Kész."),
        "a várakoztatott import nem indult el a keresés után: {:?}",
        app.get_picasa_import_headline()
    );
    let hivasok = hivasok.lock().map_err(|hiba| hiba.to_string())?.clone();
    assert_eq!(hivasok.len(), 1);
    assert_eq!(hivasok[0].0, Muvelet::AutomatikusAdatAtvetel);
    assert_eq!(
        hivasok[0]
            .1
            .iter()
            .filter_map(|telepites| telepites.picasa2_mappa.clone())
            .collect::<Vec<_>>(),
        vec![minta.adatmappa.clone()],
        "az import nem a keresés telepítéseit kapta"
    );
    Ok(())
}

/// A PicasaPy `PicasaImportController` csak a telepítéseket keresi, a `WatchedFolders.txt`-t
/// nem olvassa: egy hibás fájl a várakoztatott adatimportot nem állíthatja le.
#[test]
fn a_watched_folders_olvasasi_hibaja_nem_allitja_le_a_varakoztatott_adatimportot(
) -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    std::fs::write(
        minta.gyoker.join("Google/Picasa2Albums/WatchedFolders.txt"),
        [0xff_u8, 0xfe, b'a', b'\n'],
    )
    .map_err(|hiba| hiba.to_string())?;
    let (szolgaltatasok, hivasok) = naplozo_importalo();
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        szolgaltatasok,
        || {},
    );
    // az induláskori keresésre várva a kézi újranyitás saját keresést indít, ami a hibás
    // fájl miatt hibával zárul; közben az üres mezős import várakozik
    app.invoke_picasa_offer_requested();
    adatablak_megnyitasa(&app, "");
    import_kattintas(&app);
    assert!(app.get_picasa_import_running());

    assert!(
        varj_feltetel(&ablak, || app.get_picasa_import_headline().as_str()
            == "Kész."),
        "a WatchedFolders.txt hibája leállította az adatimportot: {:?}",
        app.get_picasa_import_headline()
    );
    let hivasok = hivasok.lock().map_err(|hiba| hiba.to_string())?.clone();
    assert_eq!(hivasok.len(), 1);
    assert_eq!(hivasok[0].0, Muvelet::AutomatikusAdatAtvetel);
    assert_eq!(hivasok[0].1.len(), 1, "az import nem talált telepítést");
    Ok(())
}

#[test]
fn linuxon_a_home_megelozi_a_userprofile_t_windowson_forditva() {
    let kornyezet = |nev: &str| match nev {
        "HOME" => Some("/home/felhasznalo".to_string()),
        "USERPROFILE" => Some("C:\\Users\\felhasznalo".to_string()),
        _ => None,
    };

    let linux = szalak::keresesi_kornyezet_forrasbol(&kornyezet, false);
    let windows = szalak::keresesi_kornyezet_forrasbol(&kornyezet, true);

    assert_eq!(linux.home.as_deref(), Some("/home/felhasznalo"));
    assert_eq!(windows.home.as_deref(), Some("C:\\Users\\felhasznalo"));
}

#[test]
fn bezart_adatablakba_erkezo_tallozasi_eredmeny_nem_tolti_ki_a_forrasmezot() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (_ablak, app) = probaablak()?;
    let allapot = Rc::new(RefCell::new(Allapot::default()));
    allapot.borrow_mut().adat.forras_mezo = ADAT_MEZO.to_string();
    let (ki, _be) = mpsc::channel();
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_source_folder(ADAT_MEZO.into());
    app.set_picasa_feedback("marad".into());
    app.set_picasa_dialog_open(false);

    uzenetet_feldolgoz(
        &app,
        &allapot,
        Uzenet::TallozasKesz {
            cel: TallozasiCel::Adat,
            valasztott: Some(PathBuf::from(&minta.adatmappa)),
            hiba: None,
        },
        Path::new("."),
        &minta.gyorstar,
        &ki,
        &|| {},
    );

    assert_eq!(
        app.get_picasa_source_folder().as_str(),
        ADAT_MEZO,
        "a bezárt adatablak forrásmezejét felülírta a későn érkező tallózás"
    );
    assert_eq!(allapot.borrow().adat.forras_mezo, ADAT_MEZO);
    assert_eq!(app.get_picasa_feedback().as_str(), "marad");

    // Nyitott, de ajánlat módba váltott ablaknál sem írhat az adatmezőbe.
    app.set_picasa_dialog_mode("ajanlat".into());
    app.set_picasa_dialog_open(true);
    uzenetet_feldolgoz(
        &app,
        &allapot,
        Uzenet::TallozasKesz {
            cel: TallozasiCel::Adat,
            valasztott: Some(PathBuf::from(&minta.adatmappa)),
            hiba: None,
        },
        Path::new("."),
        &minta.gyorstar,
        &ki,
        &|| {},
    );
    assert_eq!(app.get_picasa_source_folder().as_str(), ADAT_MEZO);
    assert_eq!(allapot.borrow().adat.forras_mezo, ADAT_MEZO);
    assert_eq!(app.get_picasa_feedback().as_str(), "marad");
    Ok(())
}
