//! A Beállítások ablak Általános fülének maradék pontjai (#874): késői mappaválasztás, a célmező
//! fókusza, a Shift+F1 súgó, a sortöréses és a linkelt célmappa.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, SharedString};

use super::beallitasok_874_kornyezet::Kornyezet;
use super::beallitasok_felulet_tesztek::{
    billentyu, kattint, varj_feltetelre, varj_ini_feltetelre, DialogGeometria,
};
use super::{bekot_kezelo_valasztoval, importcel_celja};
use crate::beallitas_tar;
use crate::felulet_generalt::{
    BeallitasokAllapot, BeallitasokSugoSzoveg, HibasavAllapot, ImportalasAllapot,
};
use crate::mappalista_nezet::TaroltErtek;
use crate::menusor_felulet::{vegrehajt, Parancs};

const KULCS_CEL: &str = "import/defaultdestination";

/// Kapuzott mappaválasztó: a próba küldi a választott mappát, és számolja az indításokat.
fn kapuzott_valaszto(p: &mut Kornyezet) -> (mpsc::Sender<PathBuf>, Arc<AtomicUsize>) {
    let (ki, be) = mpsc::channel::<PathBuf>();
    let be = Mutex::new(be);
    let inditas = Arc::new(AtomicUsize::new(0));
    let szamlalo = Arc::clone(&inditas);
    p.orzo = bekot_kezelo_valasztoval(
        &p.app,
        &p.kezelo,
        Arc::new(move |_| {
            szamlalo.fetch_add(1, Ordering::SeqCst);
            be.lock()
                .map_err(|h| h.to_string())?
                .recv_timeout(Duration::from_secs(20))
                .map(Some)
                .map_err(|h| h.to_string())
        }),
    );
    (ki, inditas)
}

fn figyelt_mappak(gyorstar: &Path) -> Vec<PathBuf> {
    fs::read(gyorstar.join("watchedfolders.txt"))
        .ok()
        .and_then(|bajtok| pr_scan::watched::read_watched_folders(&bajtok).ok())
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

fn mappa(p: &Kornyezet, nev: &str) -> Result<PathBuf, String> {
    let ut = p.munka.0.join(nev);
    fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
    Ok(ut)
}

fn szoveg(ut: &Path) -> SharedString {
    ut.to_string_lossy().into_owned().into()
}

#[test]
fn a_mappavalasztas_az_ok_es_az_ujranyitas_utan_sem_vesz_el_874() -> Result<(), String> {
    let mut p = Kornyezet::uj("ujranyit")?;
    let cel = mappa(&p, "Valasztott")?;
    let (kuld, inditas) = kapuzott_valaszto(&mut p);
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    kattint(&p.ablak, geo.ok());

    p.nyit();
    assert!(
        p.app.global::<BeallitasokAllapot>().get_fuggoben_tallozas(),
        "az újranyitott ablak elfelejtette a nyitott mappaválasztót"
    );
    kattint(&p.ablak, geo.tallozas());
    p.porget(Duration::from_millis(300));
    assert_eq!(
        inditas.load(Ordering::SeqCst),
        1,
        "második mappaválasztó nyílt"
    );

    kuld.send(cel.clone()).map_err(|h| h.to_string())?;
    let vart = szoveg(&cel);
    varj_feltetelre(
        "a késő mappa az újranyitott ablakban is megjelenik",
        || p.kezelo.utem(&p.app),
        || {
            let b = p.app.global::<BeallitasokAllapot>();
            b.get_p_import_cel() == vart && !b.get_fuggoben_tallozas()
        },
    )?;
    assert_eq!(p.app.global::<BeallitasokAllapot>().get_import_cel(), vart);
    // az újranyitott ablakban a Mégse a már elfogadott választást nem vonja vissza
    kattint(&p.ablak, geo.megse());
    varj_ini_feltetelre(&p.gyorstar, "a késő mappa mentése", |ut| {
        beallitas_tar::ertek(ut, KULCS_CEL).as_deref() == Some(vart.as_str())
    })?;
    varj_feltetelre(
        "a késő mappa hatása",
        || p.kezelo.utem(&p.app),
        || {
            figyelt_mappak(&p.gyorstar).contains(&cel)
                && p.app.global::<ImportalasAllapot>().get_cel_utvonal() == vart
        },
    )?;
    Ok(())
}

#[test]
fn a_megse_utan_ujranyitva_sincs_masodik_valaszto_es_a_keso_mappa_elvesz_874() -> Result<(), String>
{
    let mut p = Kornyezet::uj("megse-ujranyit")?;
    let cel = mappa(&p, "Elvetett")?;
    let (kuld, inditas) = kapuzott_valaszto(&mut p);
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    kattint(&p.ablak, geo.megse());
    p.nyit();
    kattint(&p.ablak, geo.tallozas());
    p.porget(Duration::from_millis(300));
    assert_eq!(
        inditas.load(Ordering::SeqCst),
        1,
        "második mappaválasztó nyílt"
    );
    kuld.send(cel.clone()).map_err(|h| h.to_string())?;
    p.porget(Duration::from_millis(400));
    let b = p.app.global::<BeallitasokAllapot>();
    assert_ne!(b.get_p_import_cel(), szoveg(&cel));
    assert!(!b.get_fuggoben_tallozas());
    assert_eq!(beallitas_tar::ertek(&p.gyorstar, KULCS_CEL), None);
    // a lezárt választó után a Tallózás újra használható
    kattint(&p.ablak, geo.tallozas());
    p.porget(Duration::from_millis(300));
    assert_eq!(inditas.load(Ordering::SeqCst), 2);
    kuld.send(cel).map_err(|h| h.to_string())?;
    Ok(())
}

#[test]
fn a_megnyitas_regi_olvasasa_nem_irja_felul_a_keson_erkezett_mappat_874() -> Result<(), String> {
    let mut p = Kornyezet::uj("regi-olvasas")?;
    let cel = mappa(&p, "Kesoi")?;
    let (kuld, _) = kapuzott_valaszto(&mut p);
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    kattint(&p.ablak, geo.ok());
    // az újranyitás olvasása is, a választó válasza is a sorban vár: egy ütem dolgozza fel őket
    vegrehajt(&p.app, Parancs::Beallitasok, &|| {});
    std::thread::sleep(Duration::from_millis(400));
    kuld.send(cel.clone()).map_err(|h| h.to_string())?;
    std::thread::sleep(Duration::from_millis(300));
    p.porget(Duration::from_millis(300));
    let b = p.app.global::<BeallitasokAllapot>();
    assert_eq!(b.get_import_cel(), szoveg(&cel));
    assert_eq!(b.get_p_import_cel(), szoveg(&cel));
    Ok(())
}

#[test]
fn a_celmezore_kattintas_atveszi_a_fokuszt_es_a_keretet_874() -> Result<(), String> {
    let mut p = Kornyezet::uj("celmezo-fokusz")?;
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    // a célmező bal széle és a mellette lévő képpont, a mező fele magasságában
    let (keret, belso) = ((348, 445), (349, 445));
    assert_eq!(
        p.keppont(keret.0, keret.1),
        (0xab, 0xab, 0xab),
        "fókusz nélkül"
    );
    kattint(&p.ablak, geo.import_mezo());
    p.porget(Duration::from_millis(50));
    let b = p.app.global::<BeallitasokAllapot>();
    assert_eq!(b.get_fokusz(), 10, "a kattintás nem vitte át a fókuszt");
    assert_eq!(p.keppont(keret.0, keret.1), (0x26, 0x70, 0x9e), "keret");
    assert_eq!(
        p.keppont(belso.0, belso.1),
        (0xdd, 0xe9, 0xf0),
        "belső vonal"
    );
    billentyu(&p.ablak, Key::Tab);
    assert_eq!(b.get_fokusz(), 11, "a Tab nem a célmezőtől lépett tovább");
    p.porget(Duration::from_millis(50));
    // másik ablakba váltás és visszatérés: a sorrend a Tallózáson marad
    for aktiv in [false, true] {
        p.ablak
            .dispatch_event(WindowEvent::WindowActiveChanged(aktiv));
        p.porget(Duration::from_millis(50));
    }
    let fokusz = p.app.global::<BeallitasokAllapot>().get_fokusz();
    assert_eq!(fokusz, 11, "az ablakváltás visszavitte a fókuszt a mezőre");
    kattint(&p.ablak, geo.import_mezo());
    p.porget(Duration::from_millis(50));
    let fokusz = p.app.global::<BeallitasokAllapot>().get_fokusz();
    assert_eq!(fokusz, 10, "a második kattintás is a mezőé");
    Ok(())
}

fn f1(p: &Kornyezet, shift: bool) {
    let shift_szoveg: SharedString = Key::Shift.into();
    if shift {
        p.ablak.dispatch_event(WindowEvent::KeyPressed {
            text: shift_szoveg.clone(),
        });
    }
    billentyu(&p.ablak, Key::F1);
    if shift {
        p.ablak
            .dispatch_event(WindowEvent::KeyReleased { text: shift_szoveg });
    }
}

#[test]
fn a_fokuszban_levo_celmezo_nem_nyit_sugot_874() -> Result<(), String> {
    let mut p = Kornyezet::uj("celmezo-f1")?;
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.import_mezo());
    p.porget(Duration::from_millis(50));
    f1(&p, true);
    f1(&p, false);
    let sugo = |p: &Kornyezet| p.app.global::<BeallitasokAllapot>().get_sugo_nyitva();
    assert!(!sugo(&p), "a célmezőben az F1 nem nyithat súgót");
    billentyu(&p.ablak, Key::Tab);
    p.porget(Duration::from_millis(50));
    f1(&p, true);
    assert!(sugo(&p), "a mezőn kívül a Shift+F1 súgót nyit");
    Ok(())
}

#[test]
fn a_shift_f1_sugo_a_picasapy_lapjanak_tartalmat_adja_874() -> Result<(), String> {
    let p = Kornyezet::uj("sugo")?;
    let reszek = p.app.global::<BeallitasokSugoSzoveg>().get_reszek();
    let teljes: String = reszek
        .iter()
        .map(|resz| format!("{}\n{}\n", resz.cim, resz.szoveg))
        .collect();
    for kell in [
        "Eszközök > Beállítások",
        "Általános fül",
        "Speciális effektusok használata",
        "Segédjelölések megjelenítése",
        "Szerkesztési nézetből való kilépés egy kattintással",
        "Importált képek mentési helye",
        "figyelt mappák",
        "Alapértelmezett rendszerbeállítás",
        "Törlés megerősítése",
        "Másodpéldányok észlelése az importálás során",
        "Gyorsítótárban lévő fájlok törlése",
    ] {
        assert!(teljes.contains(kell), "a súgóból hiányzik: {kell}");
    }
    assert!(!teljes.contains("PicasaPy"), "idegen programnév a súgóban");
    Ok(())
}

/// A mező a választott linket mutatja, az OK a feloldott utat menti és adja tovább.
#[cfg(unix)]
#[test]
fn a_linkelt_celmappa_feloldott_uton_mentodik_874() -> Result<(), String> {
    let mut p = Kornyezet::uj("linkelt-cel")?;
    let valodi = mappa(&p, "Valodi")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&valodi, &link).map_err(|h| h.to_string())?;
    let (kuld, _) = kapuzott_valaszto(&mut p);
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    kuld.send(link.clone()).map_err(|h| h.to_string())?;
    p.porget(Duration::from_millis(400));
    let mezo = |p: &Kornyezet| p.app.global::<BeallitasokAllapot>().get_p_import_cel();
    assert_eq!(mezo(&p), szoveg(&link), "a mező a választottat mutatja");

    kattint(&p.ablak, geo.ok());
    p.porget(Duration::from_millis(400));
    assert_eq!(
        p.app.global::<ImportalasAllapot>().get_cel_utvonal(),
        szoveg(&valodi)
    );
    let mentve = |p: &Kornyezet, cel: &Path| {
        varj_ini_feltetelre(&p.gyorstar, "a feloldott út mentése", |ut| {
            beallitas_tar::ertek(ut, KULCS_CEL).as_deref() == cel.to_str()
        })
    };
    mentve(&p, &valodi)?;
    p.nyit();
    assert_eq!(mezo(&p), szoveg(&valodi), "újranyitva a feloldott út áll");

    // az OK után érkező válasz is feloldva mentődik
    let masik = mappa(&p, "Masik")?;
    let masik_link = p.munka.0.join("MasikLink");
    std::os::unix::fs::symlink(&masik, &masik_link).map_err(|h| h.to_string())?;
    kattint(&p.ablak, geo.tallozas());
    kattint(&p.ablak, geo.ok());
    kuld.send(masik_link).map_err(|h| h.to_string())?;
    p.porget(Duration::from_millis(600));
    mentve(&p, &masik)
}

#[test]
fn a_sortoreses_celmappa_sehova_nem_jut_el_874() -> Result<(), String> {
    let mut p = Kornyezet::uj("sortores")?;
    let elso = mappa(&p, "Elso")?;
    let rossz = p.munka.0.join("rossz\nmappa");
    let (kuld, _) = kapuzott_valaszto(&mut p);
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    let mezobe = |p: &Kornyezet, ertek: SharedString| {
        p.app.global::<BeallitasokAllapot>().set_p_import_cel(ertek);
    };
    let cel_utvonal = |p: &Kornyezet| p.app.global::<ImportalasAllapot>().get_cel_utvonal();
    let hibat_jelez = |p: &Kornyezet| {
        let sav = p.app.global::<HibasavAllapot>();
        let jelzett = sav.get_szoveg().contains("sortörés");
        sav.set_szoveg("".into());
        jelzett
    };
    mezobe(&p, szoveg(&elso));
    kattint(&p.ablak, geo.ok());
    let vart = szoveg(&elso);
    // az importáló a feloldás válasza után kapja a célt (#1100)
    varj_feltetelre(
        "az első cél az importálóban",
        || p.kezelo.utem(&p.app),
        || p.app.global::<ImportalasAllapot>().get_cel_utvonal() == vart,
    )?;

    // 1. a mappaválasztó válasza a nyitott ablakba érkezik
    p.nyit();
    kattint(&p.ablak, geo.tallozas());
    kuld.send(rossz.clone()).map_err(|h| h.to_string())?;
    p.porget(Duration::from_millis(400));
    assert_eq!(
        p.app.global::<BeallitasokAllapot>().get_p_import_cel(),
        vart
    );
    assert!(hibat_jelez(&p), "a mappaválasztó válasza: néma elutasítás");

    // 2. a mezőbe került érték az OK gombbal
    mezobe(&p, szoveg(&rossz));
    kattint(&p.ablak, geo.ok());
    p.porget(Duration::from_millis(300));
    assert_eq!(p.app.global::<BeallitasokAllapot>().get_import_cel(), vart);
    assert_eq!(cel_utvonal(&p), vart, "az importálás megkapta");
    assert!(hibat_jelez(&p), "az OK: néma elutasítás");
    assert!(!figyelt_mappak(&p.gyorstar).contains(&rossz));

    // 3. a válasz az OK után érkezik
    p.nyit();
    kattint(&p.ablak, geo.tallozas());
    kattint(&p.ablak, geo.ok());
    kuld.send(rossz).map_err(|h| h.to_string())?;
    p.porget(Duration::from_millis(400));
    assert_eq!(cel_utvonal(&p), vart);
    assert!(hibat_jelez(&p), "a késő válasz: néma elutasítás");
    Ok(())
}

#[test]
fn a_halozatra_mutato_link_celja_nem_figyelheto_874() {
    let halozati = |ut: &Path| ut.to_string_lossy().starts_with("//szerver/");
    let celja = |cel: &str, figyelt: &[String], mutat: &str| {
        let megerintve = std::cell::Cell::new(false);
        let felvett = importcel_celja(
            cel,
            figyelt,
            false,
            halozati,
            |_| {
                megerintve.set(true);
                PathBuf::from(mutat)
            },
            |_| true,
        );
        (felvett, megerintve.get())
    };
    assert_eq!(
        celja("/kepek/link", &[], "//szerver/megosztas").0,
        None,
        "a hálózatra mutató link nem figyelhető"
    );
    assert_eq!(
        celja("//szerver/megosztas", &[], "/masik"),
        (None, false),
        "a hálózati utat nem szabad megérinteni"
    );
    assert_eq!(
        celja("/kepek/link", &[], "/masik/mappa").0,
        Some("/masik/mappa".to_owned()),
        "a helyi link célja figyelhető"
    );
    assert_eq!(
        celja("/kepek/link", &["/masik".to_owned()], "/masik/mappa").0,
        None,
        "a link célja már figyelt mappa alatt van"
    );
    // a figyelt gyökér maga is link, a cél a mutatott mappában van
    let meghajto = if cfg!(windows) { "C:" } else { "" };
    let felvett = importcel_celja(
        &format!("{meghajto}/kepek/link/2026"),
        &[format!("{meghajto}/kepek/link")],
        cfg!(windows),
        halozati,
        |ut| PathBuf::from(ut.to_string_lossy().replace("/kepek/link", "/masik")),
        |_| true,
    );
    assert_eq!(felvett, None, "a linkként figyelt gyökér alatti cél");
}

/// A tárolt beállítások úgy, ahogy a mappák újraolvasása háttérszálon beolvassa őket.
fn ujraolvasott(p: &Kornyezet) -> Result<crate::munkasok::InduloBeallitas, String> {
    let (gyorstar, keptar) = (p.gyorstar.clone(), p.keptar.clone());
    std::thread::spawn(move || {
        crate::munkasok::figyelt_gyokerek::indulo_beallitas(&gyorstar, &keptar)
    })
    .join()
    .map_err(|_| "az olvasó szál pánikolt".to_owned())
}

#[test]
fn a_kesve_erkezo_ujraolvasas_nem_irja_at_a_nyitott_ablakot_874() -> Result<(), String> {
    let mut p = Kornyezet::uj("kesoi-olvasas")?;
    let regi = ujraolvasott(&p)?;
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.jelolo(6.0));
    super::indulo_beallitas_alkalmazasa(&p.app, &regi);
    let app = p.app.clone_strong();
    let b = app.global::<BeallitasokAllapot>();
    assert!(!b.get_p_effektusok(), "a piszkozat elveszett");
    kattint(&p.ablak, geo.ok());
    let mentve = |ut: &Path| beallitas_tar::ertek(ut, "view/uiTransitions");
    varj_ini_feltetelre(&p.gyorstar, "OK mentése", |ut| {
        mentve(ut).as_deref() == Some("false")
    })?;

    // a mentés előtt beolvasott érték az újranyitott ablakba érkezik, majd újabb OK
    p.nyit();
    super::indulo_beallitas_alkalmazasa(&p.app, &regi);
    billentyu(&p.ablak, Key::Return);
    assert!(!b.get_nyitva());
    p.porget(Duration::from_millis(300));
    assert_eq!(mentve(&p.gyorstar).as_deref(), Some("false"));
    assert!(!b.get_effektusok());
    Ok(())
}

#[test]
fn az_uj_importalasi_cel_ujraolvasasa_megvarja_a_mentest_874() -> Result<(), String> {
    let mut p = Kornyezet::uj("ujraolvasas-sorrend")?;
    let cel = mappa(&p, "Importalt")?;
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.jelolo(54.0));
    let app = p.app.clone_strong();
    app.global::<BeallitasokAllapot>()
        .set_p_import_cel(szoveg(&cel));
    if let Some(iro) = &p.kezelo.oldalsav_kezelo.borrow().iro {
        iro.kesleltet(Duration::from_millis(700));
    }
    kattint(&p.ablak, geo.ok());
    assert!(app.get_nezo_egy_kattintas_kilepes());
    let gyorstar = p.gyorstar.clone();
    varj_feltetelre(
        "a célmappa figyelt",
        || p.porget(Duration::from_millis(20)),
        || figyelt_mappak(&gyorstar).contains(&cel),
    )?;
    p.porget(Duration::from_millis(2500));
    assert!(
        app.get_nezo_egy_kattintas_kilepes(),
        "a mentés előtti érték jött vissza"
    );
    Ok(())
}

// az importálás, az exportálás és a Beállítások külön szálon ment ugyanabba a fájlba
#[test]
fn a_parhuzamos_mentesek_egymas_kulcsait_nem_irjak_felul_874() -> Result<(), String> {
    let p = Kornyezet::uj("parhuzamos")?;
    let gyorstar = p.munka.0.join("parhuzamos-gyorstar");
    let szalak: Vec<_> = ["egy", "ketto", "harom", "negy"]
        .into_iter()
        .map(|kulcs| {
            let gyorstar = gyorstar.clone();
            std::thread::spawn(move || {
                for ertek in 0..50 {
                    let uj = [(kulcs, TaroltErtek::Szoveg(ertek.to_string()))];
                    beallitas_tar::kiir(&gyorstar, &uj)?;
                    let vissza = beallitas_tar::ertek(&gyorstar, kulcs);
                    if vissza != Some(ertek.to_string()) {
                        return Err(format!("{kulcs}: {ertek} helyett {vissza:?}"));
                    }
                }
                Ok(())
            })
        })
        .collect();
    for szal in szalak {
        szal.join().map_err(|_| "a mentő szál pánikolt")??;
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_linkelt_import_cel_helyett_a_mutatott_mappa_kerul_figyelesbe_874() -> Result<(), String> {
    let mut p = Kornyezet::uj("link")?;
    let valodi = mappa(&p, "Valodi")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&valodi, &link).map_err(|h| h.to_string())?;
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    p.app
        .global::<BeallitasokAllapot>()
        .set_p_import_cel(szoveg(&link));
    kattint(&p.ablak, geo.ok());
    let vart = fs::canonicalize(&valodi).map_err(|h| h.to_string())?;
    varj_feltetelre(
        "a link célja figyelt mappa lett",
        || p.kezelo.utem(&p.app),
        || figyelt_mappak(&p.gyorstar).contains(&vart),
    )?;
    assert!(!figyelt_mappak(&p.gyorstar).contains(&link));
    Ok(())
}
