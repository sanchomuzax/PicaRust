//! A képfájllal indított gyorsnéző halasztott indulásának és szélső eseteinek próbái (#932).

use super::gyorsnezo_932_felulet_tesztek::{gyorsnezo, kozep, varj};
use super::racs_tesztek::Proba;
use crate::elso_inditas::Kornyezet;
use crate::kepernyokep::picasapy_referencia_fajl;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::munkasok::INDEX_FAJL;
use crate::{DiavetitesAllapot, GyorsNezoAllapot, HibasavAllapot};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, PhysicalSize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(super) struct Hely {
    _alap: TesztMappa,
    gyorstar: PathBuf,
    pub(super) figyelt: PathBuf,
    pub(super) kepek: PathBuf,
    home: PathBuf,
}

/// Egy figyelt mappa egy képpel és egy nem figyelt mappa két képpel.
pub(super) fn hely(nev: &str) -> Result<Hely, String> {
    let alap = TesztMappa::uj(nev)?;
    // nincs előre feloldva: a képet a program parancssor-értelmezője oldja fel
    let [gyorstar, figyelt, kepek, home] =
        ["gyorstar", "figyelt", "kepek", "home"].map(|al| alap.0.join(al));
    for mappa in [&gyorstar, &figyelt, &kepek, &home] {
        std::fs::create_dir_all(mappa).map_err(|h| h.to_string())?;
    }
    let minta = picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?;
    for ut in [
        figyelt.join("f.jpg"),
        kepek.join("a.jpg"),
        kepek.join("b.jpg"),
    ] {
        std::fs::copy(&minta, ut).map_err(|h| h.to_string())?;
    }
    std::fs::write(
        gyorstar.join(crate::elso_inditas::FIGYELT_FAJL),
        format!("{}\n", figyelt.display()),
    )
    .map_err(|h| h.to_string())?;
    Ok(Hely {
        _alap: alap,
        gyorstar,
        figyelt,
        kepek,
        home,
    })
}

/// A program képfájllal indítva, ahogy a `futtat` teszi.
fn inditas(hely: &Hely, kep: PathBuf) -> Result<Proba, String> {
    let mut proba = Proba::uj(800)?;
    proba.ablak.set_size(PhysicalSize::new(800, 800));
    // az induló program állapota üres: a próbagép hat kitalált képe kikerül
    proba.kezelo.allapot.borrow_mut().konyvtar_uritese();
    proba.kezelo.modell.ujraepit();
    proba.app.global::<GyorsNezoAllapot>().set_aktiv(true);
    proba.app.window().set_fullscreen(true);
    let home = hely.home.clone();
    // ahogy a `main`; a hiányzó képet az értelmező elveti, azt nyersen adjuk tovább
    let kep = crate::beallitas::inditasi_celok(std::slice::from_ref(&kep), &hely.kepek)
        .0
        .unwrap_or(kep);
    proba
        .kezelo
        .gyorsnezo_indit(kep, hely.gyorstar.clone(), None, move || {
            Kornyezet::proba(&home)
        });
    Ok(proba)
}

fn inditas_kepekkel(hely: &Hely, kepek: Vec<PathBuf>) -> Result<Proba, String> {
    let mut proba = Proba::uj(800)?;
    proba.ablak.set_size(PhysicalSize::new(800, 800));
    proba.kezelo.allapot.borrow_mut().konyvtar_uritese();
    proba.kezelo.modell.ujraepit();
    proba.app.global::<GyorsNezoAllapot>().set_aktiv(true);
    proba.app.window().set_fullscreen(true);
    let home = hely.home.clone();
    proba
        .kezelo
        .gyorsnezo_indit_kepekkel(kepek, hely.gyorstar.clone(), None, move || {
            Kornyezet::proba(&home)
        });
    Ok(proba)
}

pub(super) fn utemben_varj(
    proba: &mut Proba,
    mit: &str,
    feltetel: impl Fn(&Proba) -> bool,
) -> Result<(), String> {
    let veg = Instant::now() + Duration::from_secs(20);
    while Instant::now() < veg {
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
        if feltetel(proba) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("időtúllépés: {mit}"))
}

fn utemek(proba: &mut Proba, idotartam: Duration) {
    let veg = Instant::now() + idotartam;
    while Instant::now() < veg {
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub(super) fn mappak(proba: &Proba) -> Vec<PathBuf> {
    let allapot = proba.kezelo.allapot.borrow();
    (0..allapot.mappak.len())
        .filter_map(|sorszam| allapot.mappa_ut(sorszam))
        .collect()
}

fn kijelolt_utak(proba: &Proba) -> Vec<PathBuf> {
    let idk = proba.kijelolt();
    let allapot = proba.kezelo.allapot.borrow();
    idk.iter()
        .filter_map(|&id| allapot.fotok.get(id).map(|f| f.ut.clone()))
        .collect()
}

fn nezett_ut(proba: &Proba) -> Option<PathBuf> {
    let allapot = proba.kezelo.allapot.borrow();
    let id = allapot.nezo_horgony()?;
    allapot.fotok.get(id).map(|f| f.ut.clone())
}

pub(super) fn gyorsnezoben(hely: &Hely, kep: &Path) -> Result<Proba, String> {
    let mut proba = inditas(hely, kep.to_path_buf())?;
    utemben_varj(&mut proba, "a gyorsnéző megnyílása", |p| {
        p.app.get_nezo_nyitva()
    })?;
    Ok(proba)
}

#[test]
fn a_gyorsnezo_inditasa_csak_a_kep_mappajat_olvassa_es_nem_ir_indexet() -> Result<(), String> {
    let hely = hely("932-halasztott-indulas")?;
    let kep = hely.kepek.join("a.jpg");
    let mut proba = gyorsnezoben(&hely, &kep)?;
    utemek(&mut proba, Duration::from_millis(500));

    assert_eq!(mappak(&proba), std::slice::from_ref(&hely.kepek));
    assert_eq!(nezett_ut(&proba), Some(kep));
    assert!(proba.app.global::<GyorsNezoAllapot>().get_kovetkezo_van());
    assert!(
        !hely.gyorstar.join(INDEX_FAJL).exists(),
        "a gyorsnéző nem írhatja át az indexet a kép mappájára"
    );
    Ok(())
}

#[test]
fn a_tobb_keppel_inditott_gyorsnezo_a_bemeneti_sorrendben_lapoz() -> Result<(), String> {
    let hely = hely("932-tobb-keppel-indulas")?;
    let masik_mappa = hely.home.join("masik");
    std::fs::create_dir_all(&masik_mappa).map_err(|hiba| hiba.to_string())?;
    std::fs::copy(hely.kepek.join("b.jpg"), masik_mappa.join("b.jpg"))
        .map_err(|hiba| hiba.to_string())?;
    let kepek = vec![
        hely.kepek.join("a.jpg"),
        masik_mappa.join("b.jpg"),
        hely.kepek.join("b.jpg"),
    ];
    let mut proba = inditas_kepekkel(&hely, kepek.clone())?;
    utemben_varj(&mut proba, "az első gyorsnéző-kép megnyílása", |p| {
        p.app.get_nezo_nyitva()
    })?;

    assert_eq!(nezett_ut(&proba), Some(kepek[0].clone()));
    let kovetkezo = kozep(800, 523.0, 738.0, 28.0, 30.0);
    for kep in &kepek[1..] {
        proba.kattint(kovetkezo.0, kovetkezo.1, &[]);
        assert_eq!(nezett_ut(&proba), Some(kep.clone()));
    }
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_kovetkezo_van());

    let elozo = kozep(800, 473.0, 739.0, 29.0, 30.0);
    proba.kattint(elozo.0, elozo.1, &[]);
    assert_eq!(nezett_ut(&proba), Some(kepek[1].clone()));
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_symlinkkel_inditott_kepet_a_link_mappajaban_nyitja_meg() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    let hely = hely("932-halasztott-symlink")?;
    let cel = hely.home.join("cel.jpg");
    std::fs::copy(
        picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?,
        &cel,
    )
    .map_err(|hiba| hiba.to_string())?;
    let link = hely.kepek.join("link.jpg");
    symlink(&cel, &link).map_err(|hiba| hiba.to_string())?;

    let proba = gyorsnezoben(&hely, &link)?;
    assert_eq!(nezett_ut(&proba), Some(link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_nem_utf8_nevu_inditasi_kep_tenylegesen_megnyilik() -> Result<(), String> {
    use std::os::unix::ffi::OsStringExt;

    let hely = hely("932-halasztott-nem-utf8")?;
    let nev =
        std::ffi::OsString::from_vec(vec![b'k', b'e', b'p', b'-', 0xff, b'.', b'j', b'p', b'g']);
    let kep = hely.kepek.join(nev);
    std::fs::copy(
        picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?,
        &kep,
    )
    .map_err(|hiba| hiba.to_string())?;

    let beallitas = crate::beallitas::Beallitas::ertelmez_os([kep.as_os_str().to_os_string()])?;
    let mut proba = inditas_kepekkel(&hely, beallitas.gyorsnezo_kepek)?;
    utemben_varj(&mut proba, "a nem UTF-8 nevű kép megnyitása", |p| {
        p.app.get_nezo_nyitva()
    })?;

    assert_eq!(nezett_ut(&proba), Some(kep));
    Ok(())
}

#[test]
fn gyorsnezo_vagolapja_a_latott_utjat_hasznalja_elavult_sorszamnal() -> Result<(), String> {
    let hely = hely("932-gyorsnezo-vagolap-ut")?;
    let latott = hely.kepek.join("a.jpg");
    let masik = hely.kepek.join("b.jpg");
    let proba = gyorsnezoben(&hely, &latott)?;
    let felulet = proba.app.global::<crate::AthelyezesAllapot>();
    felulet.set_foto_utak(slint::ModelRc::new(slint::VecModel::from(vec![masik
        .to_string_lossy()
        .into_owned()
        .into()])));

    crate::menusor_felulet::vegrehajt(
        &proba.app,
        crate::menusor_felulet::Parancs::FajlVagolap("menuEditCopy"),
        &|| {},
    );

    assert_eq!(
        felulet.get_fajl_vagolap_utak().row_data(0).as_deref(),
        Some(latott.to_string_lossy().as_ref()),
        "az operációs rendszerből nyitott gyorsnéző a ténylegesen látott fájlt másolja"
    );
    Ok(())
}

#[test]
fn a_gyorsnezobol_esc_utan_a_rendes_konyvtar_indul() -> Result<(), String> {
    let hely = hely("932-halasztott-esc")?;
    let mut proba = gyorsnezoben(&hely, &hely.kepek.join("a.jpg"))?;
    proba.ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    utemben_varj(&mut proba, "a rendes könyvtár", |p| {
        p.kezelo.kesz_az_indulas() && !p.app.get_nezo_nyitva()
    })?;
    utemek(&mut proba, Duration::from_millis(300));

    assert!(!proba.app.window().is_fullscreen());
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_aktiv());
    assert_eq!(mappak(&proba), std::slice::from_ref(&hely.figyelt));
    assert_eq!(kijelolt_utak(&proba), Vec::<PathBuf>::new());
    Ok(())
}

#[test]
fn a_szerkesztes_utan_a_konyvtarban_a_nezett_kep_van_kijelolve() -> Result<(), String> {
    let hely = hely("932-halasztott-szerkesztes")?;
    // a kép mappája újabb a figyeltnél, a rácson ezért elé való (#1112)
    for (ut, masodperc) in [
        (hely.figyelt.join("f.jpg"), 1_591_012_800_u64),
        (hely.kepek.join("a.jpg"), 1_748_779_200),
        (hely.kepek.join("b.jpg"), 1_748_779_200),
    ] {
        let ido = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(masodperc);
        std::fs::File::options()
            .write(true)
            .open(ut)
            .and_then(|fajl| fajl.set_modified(ido))
            .map_err(|h| h.to_string())?;
    }
    let mut proba = gyorsnezoben(&hely, &hely.kepek.join("a.jpg"))?;
    let kovetkezo = kozep(800, 523.0, 738.0, 28.0, 30.0);
    proba.kattint(kovetkezo.0, kovetkezo.1, &[]);
    let nezett = hely.kepek.join("b.jpg");
    assert_eq!(nezett_ut(&proba), Some(nezett.clone()));

    let szerkesztes = kozep(800, 351.0, 744.0, 119.0, 19.0);
    proba.kattint(szerkesztes.0, szerkesztes.1, &[]);
    utemben_varj(
        &mut proba,
        "a nézett kép kijelölése a könyvtárban",
        |p| kijelolt_utak(p) == [nezett.clone()],
    )?;

    assert!(!proba.app.window().is_fullscreen());
    assert!(!proba.app.get_nezo_nyitva());
    assert_eq!(
        mappak(&proba),
        [hely.kepek.clone(), hely.figyelt.clone()],
        "a figyelt mappa megmarad, a kép mappája a rendezés szerinti helyére kerül"
    );
    Ok(())
}

#[test]
fn a_gyorsnezobol_felvett_nagy_mappa_darabolva_toltodik() -> Result<(), String> {
    let hely = hely("1112-gyorsnezo-nagy-mappa")?;
    // a két meglévő kép mellé további képek, így a mappa egy ütemnél nagyobb
    for szam in 0..298 {
        std::fs::copy(
            hely.kepek.join("a.jpg"),
            hely.kepek.join(format!("kep{szam:03}.jpg")),
        )
        .map_err(|h| h.to_string())?;
    }
    let kep = hely.kepek.join("a.jpg");
    let mut proba = gyorsnezoben(&hely, &kep)?;
    let szerkesztes = kozep(800, 351.0, 744.0, 119.0, 19.0);
    proba.kattint(szerkesztes.0, szerkesztes.1, &[]);

    // ütemenként lépünk: közben a nagy mappa csak részben áll a rácsban, a kijelölés a
    // teljes betöltés után érkezik
    let mut reszleges = false;
    let veg = Instant::now() + Duration::from_secs(20);
    while kijelolt_utak(&proba) != [kep.clone()] {
        if Instant::now() >= veg {
            return Err("a nagy mappa betöltése nem ért véget".to_string());
        }
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
        let db = proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .filter(|foto| foto.ut.parent() == Some(hely.kepek.as_path()))
            .count();
        if db > 0 && db < 300 {
            assert!(db <= 256, "egy ütemben {db} kép érkezett");
            reszleges = true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(reszleges, "a nagy mappa egyben töltődött be");
    let db = proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .filter(|foto| foto.ut.parent() == Some(hely.kepek.as_path()))
        .count();
    assert_eq!(db, 300);
    assert_eq!(
        mappak(&proba)
            .iter()
            .filter(|ut| *ut == &hely.kepek)
            .count(),
        1,
        "a darabolt mappa két blokkra szakadt"
    );
    Ok(())
}

#[test]
fn a_gyorsnezo_csak_fotok_kozott_lapoz_a_konyvtarba_a_teljes_mappa_kerul() -> Result<(), String> {
    let hely = hely("932-halasztott-fotok")?;
    // név szerint a két fotó közé esnek
    for nev in ["a2.nef", "a3.mp4"] {
        std::fs::write(hely.kepek.join(nev), b"tesztadat").map_err(|h| h.to_string())?;
    }
    let mut proba = gyorsnezoben(&hely, &hely.kepek.join("a.jpg"))?;
    let kovetkezo = kozep(800, 523.0, 738.0, 28.0, 30.0);
    proba.kattint(kovetkezo.0, kovetkezo.1, &[]);
    let nezett = hely.kepek.join("b.jpg");
    assert_eq!(nezett_ut(&proba), Some(nezett.clone()));
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_kovetkezo_van());

    let szerkesztes = kozep(800, 351.0, 744.0, 119.0, 19.0);
    proba.kattint(szerkesztes.0, szerkesztes.1, &[]);
    utemben_varj(&mut proba, "a kép kijelölése a könyvtárban", |p| {
        kijelolt_utak(p) == [nezett.clone()]
    })?;
    let a_mappaban = proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .filter(|foto| foto.ut.parent() == Some(hely.kepek.as_path()))
        .count();
    assert_eq!(a_mappaban, 4, "a könyvtárba a teljes mappa kerül");
    Ok(())
}

#[test]
fn a_figyelt_mappa_kepenel_a_szerkesztes_nem_veszi_fel_ketszer() -> Result<(), String> {
    let hely = hely("932-halasztott-figyelt")?;
    let kep = hely.figyelt.join("f.jpg");
    let mut proba = gyorsnezoben(&hely, &kep)?;
    let szerkesztes = kozep(800, 351.0, 744.0, 119.0, 19.0);
    proba.kattint(szerkesztes.0, szerkesztes.1, &[]);
    utemben_varj(&mut proba, "a kép kijelölése a könyvtárban", |p| {
        kijelolt_utak(p) == [kep.clone()]
    })?;
    utemek(&mut proba, Duration::from_millis(300));

    assert_eq!(mappak(&proba), std::slice::from_ref(&hely.figyelt));
    Ok(())
}

#[test]
fn a_hianyzo_inditokep_a_konyvtarat_mutatja() -> Result<(), String> {
    let hely = hely("932-halasztott-hianyzo")?;
    let mut proba = inditas(&hely, hely.kepek.join("nincs.jpg"))?;
    utemben_varj(&mut proba, "a könyvtár a hiányzó kép után", |p| {
        !p.app.global::<GyorsNezoAllapot>().get_aktiv() && p.kezelo.kesz_az_indulas()
    })?;

    assert!(!proba.app.get_nezo_nyitva());
    assert!(!proba.app.window().is_fullscreen());
    assert_eq!(mappak(&proba), std::slice::from_ref(&hely.figyelt));
    Ok(())
}

#[test]
fn a_mentesi_hiba_visszaallitja_a_csillagot_es_hibasavot_ir() -> Result<(), String> {
    let (mut proba, _alap, mappa) = gyorsnezo(800, 2)?;
    let _orzo =
        crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    // mappa a fájl helyén: a csillag mentése nem sikerülhet
    std::fs::create_dir(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
    let csillag = kozep(800, 702.0, 744.0, 28.0, 19.0);
    proba.kattint(csillag.0, csillag.1, &[]);
    assert!(proba.app.global::<GyorsNezoAllapot>().get_csillagos());

    varj("a mentési hiba megjelenése", || {
        !proba.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    let szoveg = proba.app.global::<HibasavAllapot>().get_szoveg();
    assert!(szoveg.starts_with("A csillag nem menthető"), "{szoveg}");
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_csillagos());
    assert!(!proba
        .kezelo
        .allapot
        .borrow()
        .csillag_e(&mappa.join("2.jpg")));
    Ok(())
}

#[test]
fn a_gyorsnezo_a_mappa_szelen_nem_lapoz_tovabb() -> Result<(), String> {
    let (mut proba, _alap, _mappa) = gyorsnezo(800, 0)?;
    let elozo = kozep(800, 473.0, 739.0, 29.0, 30.0);
    let kovetkezo = kozep(800, 523.0, 738.0, 28.0, 30.0);
    proba.kattint(elozo.0, elozo.1, &[]);
    assert_eq!(proba.kezelo.allapot.borrow().nezo_horgony(), Some(0));
    for vart in 1..6 {
        proba.kattint(kovetkezo.0, kovetkezo.1, &[]);
        assert_eq!(proba.kezelo.allapot.borrow().nezo_horgony(), Some(vart));
    }
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_kovetkezo_van());
    proba.kattint(kovetkezo.0, kovetkezo.1, &[]);
    assert_eq!(proba.kezelo.allapot.borrow().nezo_horgony(), Some(5));
    Ok(())
}

#[test]
fn a_gyorsnezo_lejatszas_gombja_elinditja_a_vetitest() -> Result<(), String> {
    let (mut proba, _alap, _mappa) = gyorsnezo(800, 0)?;
    let lejatszas = kozep(800, 494.0, 733.0, 39.0, 35.0);
    proba.kattint(lejatszas.0, lejatszas.1, &[]);
    varj("a vetítés elindulása", || {
        proba.app.global::<DiavetitesAllapot>().get_nyitva()
    })?;
    Ok(())
}

fn lapozo_kattint(proba: &mut Proba, irany: i32) {
    let (x, y) = if irany < 0 {
        kozep(800, 473.0, 739.0, 29.0, 30.0)
    } else {
        kozep(800, 523.0, 738.0, 28.0, 30.0)
    };
    proba.kattint(x, y, &[]);
}

/// A mappába `c.jpg` is kerül; a gyorsnéző a megadott sorrendben kapja a képeket.
fn tobb_keppel(hely: &Hely, nevek: &[&str]) -> Result<Proba, String> {
    std::fs::copy(hely.kepek.join("a.jpg"), hely.kepek.join("c.jpg"))
        .map_err(|hiba| hiba.to_string())?;
    let kepek = nevek.iter().map(|nev| hely.kepek.join(nev)).collect();
    let mut proba = inditas_kepekkel(hely, kepek)?;
    utemben_varj(&mut proba, "az első megadott kép", |p| {
        p.app.get_nezo_nyitva()
    })?;
    Ok(proba)
}

fn torol(proba: &mut Proba, ut: &Path) -> Result<(), String> {
    std::fs::remove_file(ut).map_err(|hiba| hiba.to_string())?;
    proba.kezelo.torles_kesz(&proba.app, &[ut.to_path_buf()]);
    Ok(())
}

#[test]
fn a_tobb_keppel_inditott_gyorsnezo_vetitese_csak_a_megadott_kepeket_jatssza() -> Result<(), String>
{
    let hely = hely("932-vetites-sorrend")?;
    let mut proba = tobb_keppel(&hely, &["b.jpg", "a.jpg"])?;
    lapozo_kattint(&mut proba, 1);
    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("a.jpg")));

    let lejatszas = kozep(800, 494.0, 733.0, 39.0, 35.0);
    proba.kattint(lejatszas.0, lejatszas.1, &[]);
    utemben_varj(&mut proba, "a vetítés elindulása", |p| {
        p.app.global::<DiavetitesAllapot>().get_nyitva()
    })?;

    let vetites = proba.app.global::<DiavetitesAllapot>();
    assert_eq!(vetites.get_darab(), 2, "csak a megadott képek");
    assert_eq!(
        vetites.get_aktualis_index(),
        1,
        "a nézett képtől, sorrendben"
    );
    Ok(())
}

#[test]
fn a_nezett_kozepso_kep_torlese_utan_a_megadott_sorrendben_lapoz() -> Result<(), String> {
    let hely = hely("932-torles-nezett")?;
    let mut proba = tobb_keppel(&hely, &["c.jpg", "a.jpg", "b.jpg"])?;
    lapozo_kattint(&mut proba, 1);
    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("a.jpg")));

    torol(&mut proba, &hely.kepek.join("a.jpg"))?;

    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("b.jpg")));
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_kovetkezo_van());
    lapozo_kattint(&mut proba, -1);
    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("c.jpg")));
    lapozo_kattint(&mut proba, 1);
    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("b.jpg")));
    Ok(())
}

#[test]
fn a_nem_nezett_kozepso_torlese_utan_a_lapozas_a_megmaradtakon_megy() -> Result<(), String> {
    let hely = hely("932-torles-nem-nezett")?;
    let mut proba = tobb_keppel(&hely, &["c.jpg", "a.jpg", "b.jpg"])?;

    torol(&mut proba, &hely.kepek.join("a.jpg"))?;

    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("c.jpg")));
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_elozo_van());
    assert!(proba.app.global::<GyorsNezoAllapot>().get_kovetkezo_van());
    lapozo_kattint(&mut proba, 1);
    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("b.jpg")));
    lapozo_kattint(&mut proba, -1);
    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("c.jpg")));
    Ok(())
}

/// A törölt nézett kép a rács utolsó képe, a megadott sorrendben viszont az első.
#[test]
fn a_racs_vegen_allo_torolt_kep_helyen_a_sorrend_kovetkezoje_latszik() -> Result<(), String> {
    let hely = hely("932-torles-racs-vege")?;
    let mut proba = tobb_keppel(&hely, &["c.jpg", "a.jpg", "b.jpg"])?;

    torol(&mut proba, &hely.kepek.join("c.jpg"))?;

    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("a.jpg")));
    let cim = proba.app.get_nezo_cim();
    assert!(cim.ends_with("a.jpg"), "a nagy kép a törölt maradt: {cim}");
    lapozo_kattint(&mut proba, 1);
    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("b.jpg")));
    Ok(())
}

#[cfg(unix)]
fn linket_tesz(hely: &Hely, mappa: &Path, nev: &str) -> Result<PathBuf, String> {
    let cel = hely.home.join("cel.jpg");
    std::fs::copy(
        picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?,
        &cel,
    )
    .map_err(|hiba| hiba.to_string())?;
    let link = mappa.join(nev);
    std::os::unix::fs::symlink(&cel, &link).map_err(|hiba| hiba.to_string())?;
    Ok(link)
}

#[cfg(unix)]
#[test]
fn a_link_a_mappa_nevsorrendje_szerinti_helyere_kerul() -> Result<(), String> {
    let hely = hely("932-link-nevsor")?;
    // a névsor nem különbözteti meg a kis- és nagybetűt: a, b, c (link), D
    std::fs::copy(hely.kepek.join("a.jpg"), hely.kepek.join("D.jpg"))
        .map_err(|hiba| hiba.to_string())?;
    let link = linket_tesz(&hely, &hely.kepek, "c.jpg")?;
    let mut proba = gyorsnezoben(&hely, &link)?;

    lapozo_kattint(&mut proba, -1);
    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("b.jpg")));
    lapozo_kattint(&mut proba, 1);
    lapozo_kattint(&mut proba, 1);
    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("D.jpg")));
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_link_a_mappa_kezi_sorrendje_szerinti_helyere_kerul() -> Result<(), String> {
    let hely = hely("932-link-kezi")?;
    let link = linket_tesz(&hely, &hely.kepek, "z.jpg")?;
    std::fs::write(hely.kepek.join(".picasa.ini"), "[z.jpg]\r\npriority=1\r\n")
        .map_err(|hiba| hiba.to_string())?;
    let mut proba = gyorsnezoben(&hely, &link)?;

    assert!(!proba.app.global::<GyorsNezoAllapot>().get_elozo_van());
    lapozo_kattint(&mut proba, 1);
    assert_eq!(nezett_ut(&proba), Some(hely.kepek.join("a.jpg")));
    Ok(())
}

/// A "Szerkesztés" után a linkelt kép kijelölve áll, a mappája egyszer szerepel.
#[cfg(unix)]
fn link_szerkesztese(hely: &Hely, mappa: &Path) -> Result<(), String> {
    let link = linket_tesz(hely, mappa, "g.jpg")?;
    let mut proba = gyorsnezoben(hely, &link)?;
    let szerkesztes = kozep(800, 351.0, 744.0, 119.0, 19.0);
    proba.kattint(szerkesztes.0, szerkesztes.1, &[]);
    utemben_varj(&mut proba, "a linkelt kép kijelölése", |p| {
        kijelolt_utak(p) == [link.clone()]
    })?;
    utemek(&mut proba, Duration::from_millis(500));

    assert_eq!(kijelolt_utak(&proba), std::slice::from_ref(&link));
    assert_eq!(mappak(&proba).iter().filter(|ut| *ut == mappa).count(), 1);
    let utak: Vec<PathBuf> = proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .map(|foto| foto.ut.clone())
        .collect();
    let mut egyediek = utak.clone();
    egyediek.sort();
    egyediek.dedup();
    assert_eq!(egyediek.len(), utak.len(), "kétszer szereplő kép: {utak:?}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_figyelt_mappa_linkelt_kepenek_szerkesztese_egyszer_veszi_fel() -> Result<(), String> {
    let hely = hely("932-link-szerkesztes-figyelt")?;
    link_szerkesztese(&hely, &hely.figyelt)
}

#[cfg(unix)]
#[test]
fn a_nem_figyelt_mappa_linkelt_kepet_a_szerkesztes_kijeloli() -> Result<(), String> {
    let hely = hely("932-link-szerkesztes-uj")?;
    link_szerkesztese(&hely, &hely.kepek)
}

#[path = "gyorsnezo_932_torles_tesztek.rs"]
mod torles;
