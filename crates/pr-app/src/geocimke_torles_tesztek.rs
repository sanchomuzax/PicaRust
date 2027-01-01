//! A Geocímkék törlése menüpont próbái (#992): valódi menükattintás,
//! billentyűk és a PicasaPy képe.
use super::*;
use crate::feladat::Sorban;
use crate::mappalista_nezet::TaroltErtek;
use crate::tipusok::{Foto, Mappa};
use crate::MenuAllapot;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{LogicalPosition, Model, PhysicalSize, Rgb8Pixel, SharedString};
use std::sync::Arc;
/// Egy kirajzolt menüsor helye a kattintáshoz.
#[derive(Clone)]
struct Sor {
    panel: i32,
    sor: i32,
    x: f32,
    y: f32,
    magassag: f32,
}
/// A próba ablaka, mappája és őre; a kattintás valódi egéresemény.
struct Proba {
    ablak: Rc<slint::platform::software_renderer::MinimalSoftwareWindow>,
    app: AppWindow,
    sorok: Rc<RefCell<Vec<Sor>>>,
    cimek: Vec<Sor>,
    mappa: PathBuf,
    mappak: Vec<PathBuf>,
    tar: PathBuf,
    allapot: Rc<RefCell<Allapot>>,
    esemenyek: Receiver<FeluletiEsemeny>,
    _orzo: Orzo,
}
impl Proba {
    fn uj(ini: &str) -> Result<Self, String> {
        Self::uj_kijelolessel(ini, true)
    }
    fn gyoker() -> Result<PathBuf, String> {
        let egyedi = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|hiba| hiba.to_string())?
            .as_nanos();
        Ok(std::env::temp_dir().join(format!("pr_geocimke_{egyedi}")))
    }
    fn uj_kijelolessel(ini: &str, kijeloles: bool) -> Result<Self, String> {
        Self::uj_kepekkel(
            &[("album", &["kep.jpg"], ini)],
            if kijeloles { &[0] } else { &[] },
        )
    }
    /// Több mappa képekkel és ini tartalommal, a kijelöléssel.
    fn uj_kepekkel(mappak: &[(&str, &[&str], &str)], kijeloles: &[usize]) -> Result<Self, String> {
        let gyoker = Self::gyoker()?;
        let tar = gyoker.join("tar");
        std::fs::create_dir_all(&tar).map_err(|hiba| hiba.to_string())?;
        let mut kesz = Vec::new();
        for (nev, kepek, ini) in mappak {
            let mappa = gyoker.join(nev);
            std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
            for kep in *kepek {
                std::fs::write(mappa.join(kep), b"kep").map_err(|hiba| hiba.to_string())?;
            }
            std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|hiba| hiba.to_string())?;
            kesz.push((mappa, kepek.iter().map(|kep| (*kep).to_owned()).collect()));
        }
        Self::epit(kesz, tar, kijeloles)
    }
    /// Új felület meglévő mappával és tárolóval.
    fn uj_meglevo(mappa: PathBuf, tar: PathBuf) -> Result<Self, String> {
        Self::epit(vec![(mappa, vec!["kep.jpg".to_owned()])], tar, &[0])
    }
    fn epit(
        mappak: Vec<(PathBuf, Vec<String>)>,
        tar: PathBuf,
        kijeloles: &[usize],
    ) -> Result<Self, String> {
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let sorok: Rc<RefCell<Vec<Sor>>> = Rc::default();
        let jegyzet = Rc::clone(&sorok);
        app.global::<MenuAllapot>().on_megjelent(
            move |panel, sor, _felirat: SharedString, _billentyu: SharedString, x, y, _sz, m| {
                jegyzet.borrow_mut().push(Sor {
                    panel,
                    sor,
                    x,
                    y,
                    magassag: m,
                });
            },
        );
        app.global::<MenuAllapot>().set_jelentsen(true);
        crate::menusor_felulet::bekot(&app);
        let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::new(Sorban::uj()))));
        for (mappa, kepek) in &mappak {
            let fotok = kepek
                .iter()
                .map(|kep| Foto {
                    ut: mappa.join(kep),
                    meret: 3,
                    mtime_ns: 0,
                })
                .collect::<Vec<_>>();
            let db = fotok.len();
            let nev = mappa
                .file_name()
                .map(|nev| nev.to_string_lossy().into_owned())
                .unwrap_or_default();
            allapot.borrow_mut().hozzaad(
                Mappa {
                    ut: mappa.clone(),
                    nev,
                    fotok,
                },
                db,
            );
        }
        allapot.borrow_mut().kijeloles_frissit(kijeloles);
        let (felulet_ki, esemenyek) = mpsc::channel();
        let orzo = bekot(&app, &allapot, &tar, felulet_ki);
        let mappa = mappak
            .first()
            .map(|(mappa, _)| mappa.clone())
            .unwrap_or_default();
        let mappak = mappak.into_iter().map(|(mappa, _)| mappa).collect();
        let mut proba = Self {
            ablak,
            app,
            sorok,
            cimek: Vec::new(),
            mappa,
            mappak,
            tar,
            allapot,
            esemenyek,
            _orzo: orzo,
        };
        proba.rajz();
        proba.cimek = proba.panel_sorai(-1);
        Ok(proba)
    }
    fn rajz(&self) {
        let _ = self.rajz_kep();
    }
    fn rajz_kep(&self) -> Vec<Rgb8Pixel> {
        slint::platform::update_timers_and_animations();
        let mut puffer = vec![Rgb8Pixel::default(); 1000 * 680];
        self.ablak.request_redraw();
        self.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        std::thread::sleep(Duration::from_millis(3));
        slint::platform::update_timers_and_animations();
        puffer
    }
    /// Valódi billentyűesemény a gyökérnek.
    fn billentyu(&self, kulcs: slint::platform::Key) {
        for esemeny in [
            WindowEvent::KeyPressed { text: kulcs.into() },
            WindowEvent::KeyReleased { text: kulcs.into() },
        ] {
            self.app.window().dispatch_event(esemeny);
        }
        self.rajz();
    }
    fn panel_sorai(&self, panel: i32) -> Vec<Sor> {
        let mut sorok: Vec<Sor> = self
            .sorok
            .borrow()
            .iter()
            .filter(|sor| sor.panel == panel)
            .cloned()
            .collect();
        sorok.sort_by_key(|sor| sor.sor);
        sorok.dedup_by_key(|sor| sor.sor);
        sorok
    }
    fn kattint(&self, x: f32, y: f32) {
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        for esemeny in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            self.app.window().dispatch_event(esemeny);
        }
        self.rajz();
    }
    fn sorra_kattint(&self, sor: &Sor) {
        self.kattint(sor.x + 12.0, sor.y + sor.magassag / 2.0);
    }
    fn tetel_azonosito(&self, sor: &Sor) -> Result<String, String> {
        self.app
            .global::<MenuAllapot>()
            .get_panelek()
            .row_data(usize::try_from(sor.panel).map_err(|hiba| hiba.to_string())?)
            .and_then(|panel| panel.tetelek.row_data(usize::try_from(sor.sor).ok()?))
            .map(|tetel| tetel.azonosito.into())
            .ok_or_else(|| "nincs ilyen menüsor".to_owned())
    }
    fn keresd(&self, sorok: &[Sor], azonosito: &str) -> Result<Sor, String> {
        sorok
            .iter()
            .find(|sor| {
                self.tetel_azonosito(sor)
                    .is_ok_and(|talalt| talalt == azonosito)
            })
            .cloned()
            .ok_or_else(|| format!("a panelen nincs ilyen tétel: {azonosito}"))
    }
    /// Az Eszközök menü Geocímke almenüjének törlő tételére kattint.
    fn torlesre_kattint(&self) -> Result<(), String> {
        let eszkozok = self
            .cimek
            .iter()
            .find(|sor| {
                self.app
                    .global::<MenuAllapot>()
                    .get_cimek()
                    .row_data(usize::try_from(sor.sor).unwrap_or(usize::MAX))
                    .is_some_and(|cim| cim.azonosito == "menuTools")
            })
            .cloned()
            .ok_or("nincs Eszközök cím a menüsoron")?;
        self.sorok.borrow_mut().clear();
        self.sorra_kattint(&eszkozok);
        let panel = self
            .app
            .global::<MenuAllapot>()
            .get_cimek()
            .row_data(usize::try_from(eszkozok.sor).map_err(|hiba| hiba.to_string())?)
            .map(|cim| cim.panel)
            .ok_or("nincs Eszközök panel")?;
        let geocimke = self.keresd(&self.panel_sorai(panel), "geotag")?;
        self.sorok.borrow_mut().clear();
        self.kattint(geocimke.x + 12.0, geocimke.y + geocimke.magassag / 2.0);
        std::thread::sleep(Duration::from_millis(450));
        self.rajz();
        let alpanel = self.app.global::<MenuAllapot>().get_al1();
        let torles = self.keresd(&self.panel_sorai(alpanel), "menuToolsClearGeotag")?;
        self.sorra_kattint(&torles);
        // a jelölő háttérszálon olvasódik, a kérdés ezután nyílik
        for _ in 0..40 {
            if self.app.global::<FigyelmeztetoAllapot>().get_ablak() == ABLAK {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
            self.rajz();
        }
        Ok(())
    }
    /// A megerősítő ablak gombjára kattint: 0 Igen, 1 Nem, 2 Mégse.
    fn gombra_kattint(&self, gomb: usize) {
        let ablak = self.app.global::<FigyelmeztetoAllapot>();
        let sorok = ablak.get_sorok().row_count();
        let magassag = (sorok as f32).mul_add(17.0, 123.0);
        let x = (1000.0 - 332.0) / 2.0 + [184.0, 237.5, 297.5][gomb];
        let y = ((680.0 - magassag) / 2.0).round() + magassag - 35.0 + 14.5;
        self.kattint(x, y);
    }
    /// A „Ne kérdezze meg újra” jelölőre kattint.
    fn jelolore_kattint(&self) {
        let sorok = self
            .app
            .global::<FigyelmeztetoAllapot>()
            .get_sorok()
            .row_count();
        let magassag = (sorok as f32).mul_add(17.0, 123.0);
        let y = ((680.0 - magassag) / 2.0).round() + magassag - 61.0;
        self.kattint((1000.0 - 332.0) / 2.0 + 19.0, y);
    }
    fn ini(&self) -> Result<String, String> {
        self.ini_mappaban(0)
    }
    fn ini_mappaban(&self, sorszam: usize) -> Result<String, String> {
        let mappa = self.mappak.get(sorszam).ok_or("nincs ilyen mappa")?;
        std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(|hiba| hiba.to_string())
    }
    /// Várakozás a háttérszálra.
    fn varakozik(&self) {
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(50));
            self.rajz();
        }
    }
}
const INI: &str = "[kep.jpg]\ngeotag=47.5,19.0\nstar=yes\n";
#[test]
fn a_menupont_megerosites_utan_torli_a_geotag_kulcsot() -> Result<(), String> {
    let proba = Proba::uj(INI)?;
    proba.torlesre_kattint()?;
    assert_eq!(
        proba.app.global::<FigyelmeztetoAllapot>().get_ablak(),
        ABLAK,
        "a menüpont nem nyitotta meg a megerősítő kérdést"
    );
    assert!(
        proba.ini()?.contains("geotag="),
        "a törlés a megerősítés előtt lefutott"
    );
    proba.gombra_kattint(0);
    proba.varakozik();
    let ini = proba.ini()?;
    assert!(!ini.contains("geotag="), "a geotag kulcs megmaradt: {ini}");
    assert!(ini.contains("star=yes"), "más kulcs is eltűnt: {ini}");
    assert_eq!(
        std::fs::read(proba.mappa.join("kep.jpg")).map_err(|hiba| hiba.to_string())?,
        b"kep".to_vec(),
        "a képfájl tartalma megváltozott"
    );
    assert!(
        matches!(proba.esemenyek.try_recv(), Ok(FeluletiEsemeny::MappaUjraolvasas(ut, _)) if ut.as_path() == proba.mappa.as_path()),
        "a törlés után nem indult mappa-újraolvasás"
    );
    Ok(())
}
/// Egy elvető gomb próbája saját ablakkal, bejelölt jelölővel.
fn elvetes_nem_torol(gomb: usize) -> Result<(), String> {
    let proba = Proba::uj(INI)?;
    proba.torlesre_kattint()?;
    let ablak = proba.app.global::<FigyelmeztetoAllapot>();
    assert_eq!(ablak.get_ablak(), ABLAK);
    assert_eq!(ablak.get_fokusz(), 0, "a kérdés fókusza nem nulla");
    proba.jelolore_kattint();
    assert!(ablak.get_kihagy(), "a jelölő nem állt be");
    proba.gombra_kattint(gomb);
    // a kattintás a gombot érte: a gomb fókuszt kapott és bezárt
    assert_eq!(
        ablak.get_fokusz(),
        i32::try_from(gomb + 2).map_err(|hiba| hiba.to_string())?
    );
    assert_eq!(
        ablak.get_ablak(),
        0,
        "az elvető gomb nem zárta be az ablakot"
    );
    proba.varakozik();
    assert!(
        proba.ini()?.contains("geotag="),
        "az elvetés ellenére törlődött a geotag kulcs"
    );
    assert_eq!(
        crate::beallitas_tar::ertek(&proba.tar, KULCS),
        None,
        "az elvetés melletti pipa mentődött"
    );
    // a pipa nem mentődött: a következő törlés újra kérdez
    proba.torlesre_kattint()?;
    assert_eq!(ablak.get_ablak(), ABLAK, "elvetés után nem kérdezett újra");
    proba.gombra_kattint(2);
    Ok(())
}
#[test]
fn a_megse_es_a_nem_nem_torol() -> Result<(), String> {
    elvetes_nem_torol(1)?;
    // A második ablak külön szálon nyílik, mert a felület
    // platformja szálanként csak egyszer állítható be.
    std::thread::spawn(|| elvetes_nem_torol(2))
        .join()
        .map_err(|_| "a második elvetés próbája elszállt".to_owned())?
}
#[test]
fn az_irasvedett_ini_hibat_jelez_es_megmarad() -> Result<(), String> {
    // A PicasaPy szerint: Linuxon a csere felülírja az írásvédett
    // init, Windowson valódi hiba jön és az ini megmarad.
    let proba = Proba::uj(INI)?;
    let ini_ut = proba.mappa.join(".picasa.ini");
    let eredeti_jogok = std::fs::metadata(&ini_ut)
        .map_err(|hiba| hiba.to_string())?
        .permissions();
    let mut jogok = eredeti_jogok.clone();
    jogok.set_readonly(true);
    std::fs::set_permissions(&ini_ut, jogok).map_err(|hiba| hiba.to_string())?;
    proba.torlesre_kattint()?;
    proba.gombra_kattint(0);
    proba.varakozik();
    #[cfg(not(windows))]
    {
        assert!(
            !proba.ini()?.contains("geotag="),
            "az írásvédett ini nem íródott felül"
        );
        assert_eq!(proba.app.global::<HibasavAllapot>().get_szoveg(), "");
    }
    #[cfg(windows)]
    {
        assert!(
            proba.ini()?.contains("geotag="),
            "az írásvédett ini felülíródott"
        );
        let hiba = proba.app.global::<HibasavAllapot>().get_szoveg();
        assert!(
            hiba.contains(".picasa.ini"),
            "a hiba nem jelent meg: {hiba}"
        );
    }
    std::fs::set_permissions(&ini_ut, eredeti_jogok).map_err(|hiba| hiba.to_string())?;
    Ok(())
}
#[test]
fn ures_kijelolesnel_nem_kerdez_es_nem_torol() -> Result<(), String> {
    let proba = Proba::uj_kijelolessel(INI, false)?;
    proba.torlesre_kattint()?;
    proba.varakozik();
    assert_eq!(proba.app.global::<FigyelmeztetoAllapot>().get_ablak(), 0);
    assert!(
        proba.ini()?.contains("geotag="),
        "üres kijelölésnél törlődött"
    );
    Ok(())
}
#[test]
fn az_escape_bezarja_a_kerdest_es_nem_torol() -> Result<(), String> {
    let proba = Proba::uj(INI)?;
    proba.torlesre_kattint()?;
    assert_eq!(
        proba.app.global::<FigyelmeztetoAllapot>().get_ablak(),
        ABLAK
    );
    for esemeny in [
        WindowEvent::KeyPressed {
            text: slint::platform::Key::Escape.into(),
        },
        WindowEvent::KeyReleased {
            text: slint::platform::Key::Escape.into(),
        },
    ] {
        proba.app.window().dispatch_event(esemeny);
    }
    proba.rajz();
    assert_eq!(
        proba.app.global::<FigyelmeztetoAllapot>().get_ablak(),
        0,
        "az Escape nem zárt"
    );
    proba.varakozik();
    assert!(proba.ini()?.contains("geotag="), "Escape után törlődött");
    Ok(())
}
#[cfg(unix)]
#[test]
fn a_vedett_mappa_hibat_jelez_de_a_jelolo_mentodik() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let proba = Proba::uj(INI)?;
    proba.torlesre_kattint()?;
    proba.jelolore_kattint();
    assert!(
        proba.app.global::<FigyelmeztetoAllapot>().get_kihagy(),
        "a jelölő nem állt be"
    );
    let jog = |mod_| std::fs::set_permissions(&proba.mappa, std::fs::Permissions::from_mode(mod_));
    jog(0o555).map_err(|hiba| hiba.to_string())?;
    // Ahol a jogosultság felülírása miatt a védett mappa is
    // írható, ott írási hiba nem keletkezik, a törlés lefut.
    let vedett = std::fs::File::create(proba.mappa.join(".proba")).is_err();
    if !vedett {
        let _ = std::fs::remove_file(proba.mappa.join(".proba"));
    }
    proba.gombra_kattint(0);
    proba.varakozik();
    let hiba = proba.app.global::<HibasavAllapot>().get_szoveg();
    let ini = proba.ini()?;
    let jelolo = crate::beallitas_tar::ertek(&proba.tar, KULCS);
    jog(0o755).map_err(|hiba| hiba.to_string())?;
    if vedett {
        assert!(
            ini.contains("geotag="),
            "védett mappában mégis törlődött: {ini}"
        );
        assert!(
            hiba.starts_with("[Errno 13]"),
            "a hiba alakja nem a PicasaPyé: {hiba}"
        );
        assert!(
            hiba.contains(".picasa.ini"),
            "a hiba nem nevezi meg az init: {hiba}"
        );
    } else {
        assert!(
            !ini.contains("geotag="),
            "írható mappában nem törlődött: {ini}"
        );
        assert_eq!(hiba, "", "írható mappában hiba jelent meg: {hiba}");
    }
    assert_eq!(
        jelolo.as_deref(),
        Some("true"),
        "a jelölő hibánál nem mentődött"
    );
    // A mentett jelölővel a következő törlés kérdés nélkül fut.
    proba.torlesre_kattint()?;
    assert_eq!(
        proba.app.global::<FigyelmeztetoAllapot>().get_ablak(),
        0,
        "újra kérdezett"
    );
    proba.varakozik();
    assert!(
        !proba.ini()?.contains("geotag="),
        "kérdés nélkül nem törölt"
    );
    Ok(())
}

#[test]
fn nezoben_a_nezett_kep_cimkeje_torlodik() -> Result<(), String> {
    let ini = "[nezett.jpg]\ngeotag=47.5,19.0\n[kijelolt.jpg]\ngeotag=47.5,19.0\n";
    let proba = Proba::uj_kepekkel(&[("album", &["nezett.jpg", "kijelolt.jpg"], ini)], &[1])?;
    proba.allapot.borrow_mut().nezett = Some(0);
    proba.app.set_nezo_nyitva(true);
    proba.rajz();
    assert!(proba.app.get_nezo_nyitva(), "a néző nem nyílt meg");
    proba.torlesre_kattint()?;
    assert_eq!(
        proba.app.global::<FigyelmeztetoAllapot>().get_ablak(),
        ABLAK
    );
    proba.gombra_kattint(0);
    proba.varakozik();
    let ini = proba.ini()?;
    assert_eq!(
        ini.matches("geotag=").count(),
        1,
        "nem egy címke maradt: {ini}"
    );
    assert!(
        ini.contains("[kijelolt.jpg]\ngeotag="),
        "a kijelölt kép címkéje tűnt el: {ini}"
    );
    Ok(())
}
/// Két mappa ini tartalma: mappánként két kijelölt és egy nem kijelölt kép.
fn ket_mappa_ini(elotag: &str) -> String {
    (1..=3)
        .map(|sorszam| format!("[{elotag}{sorszam}.jpg]\ngeotag=47.5,19.0\n"))
        .collect()
}
fn ket_mappas_proba() -> Result<Proba, String> {
    Proba::uj_kepekkel(
        &[
            ("elso", &["a1.jpg", "a2.jpg", "a3.jpg"], &ket_mappa_ini("a")),
            (
                "masodik",
                &["b1.jpg", "b2.jpg", "b3.jpg"],
                &ket_mappa_ini("b"),
            ),
        ],
        &[0, 1, 3, 4],
    )
}
#[test]
fn ket_mappaban_csak_a_kijeloltek_cimkeje_torlodik() -> Result<(), String> {
    let proba = ket_mappas_proba()?;
    let regi = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let nevek = [["a1", "a2", "a3"], ["b1", "b2", "b3"]];
    for (mappa, nevek) in proba.mappak.iter().zip(&nevek) {
        for nev in nevek {
            std::fs::File::options()
                .write(true)
                .open(mappa.join(format!("{nev}.jpg")))
                .and_then(|fajl| fajl.set_modified(regi))
                .map_err(|hiba| hiba.to_string())?;
        }
    }
    proba.torlesre_kattint()?;
    proba.gombra_kattint(0);
    proba.varakozik();
    for (sorszam, marad) in [(0, "a3"), (1, "b3")] {
        // a futó Picasa a megérintett képet olvassa újra, a ki nem jelölt ideje marad
        for nev in nevek[sorszam] {
            let ido = std::fs::metadata(proba.mappak[sorszam].join(format!("{nev}.jpg")))
                .and_then(|adat| adat.modified())
                .map_err(|hiba| hiba.to_string())?;
            assert_eq!(ido > regi, nev != marad, "{nev} módosítási ideje hibás");
        }
        let ini = proba.ini_mappaban(sorszam)?;
        assert_eq!(
            ini.matches("geotag=").count(),
            1,
            "nem egy címke maradt: {ini}"
        );
        assert!(
            ini.contains(&format!("[{marad}.jpg]\ngeotag=")),
            "rossz címke maradt: {ini}"
        );
    }
    Ok(())
}
#[cfg(unix)]
#[test]
fn irhatatlan_masodik_mappanal_az_elso_kesz_es_hiba_jon() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let proba = ket_mappas_proba()?;
    let masodik = proba.mappak[1].clone();
    let jog = |mod_| std::fs::set_permissions(&masodik, std::fs::Permissions::from_mode(mod_));
    jog(0o555).map_err(|hiba| hiba.to_string())?;
    // Ahol a jogosultság felülírása miatt a védett mappa is írható,
    // ott hiba nem keletkezik, mindkét mappa elkészül.
    let vedett = std::fs::File::create(masodik.join(".proba")).is_err();
    if !vedett {
        let _ = std::fs::remove_file(masodik.join(".proba"));
    }
    proba.torlesre_kattint()?;
    proba.gombra_kattint(0);
    proba.varakozik();
    let hiba = proba.app.global::<HibasavAllapot>().get_szoveg();
    let elso = proba.ini_mappaban(0)?;
    let masodik_ini = proba.ini_mappaban(1)?;
    jog(0o755).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        elso.matches("geotag=").count(),
        1,
        "az első mappa nem készült el: {elso}"
    );
    if vedett {
        assert_eq!(
            masodik_ini.matches("geotag=").count(),
            3,
            "védett mappában törlődött: {masodik_ini}"
        );
        assert!(
            hiba.contains(".picasa.ini"),
            "a hiba nem jelent meg: {hiba}"
        );
    } else {
        assert_eq!(
            masodik_ini.matches("geotag=").count(),
            1,
            "írható mappában nem törlődött: {masodik_ini}"
        );
        assert_eq!(hiba, "", "írható mappában hiba jelent meg: {hiba}");
    }
    Ok(())
}
#[test]
fn a_tab_kor_es_a_szokoz_es_az_enter_mindharom_gombon() -> Result<(), String> {
    use slint::platform::Key;
    let proba = Proba::uj(INI)?;
    let ablak = proba.app.global::<FigyelmeztetoAllapot>();
    let ini_ir = |proba: &Proba| {
        std::fs::write(proba.mappa.join(".picasa.ini"), INI).map_err(|hiba| hiba.to_string())
    };
    // Tab-kör: jelölő, Igen, Nem, Mégse, újra jelölő; a szóköz a jelölőt állítja
    proba.torlesre_kattint()?;
    for vart in [1, 2, 3, 4, 1] {
        proba.billentyu(Key::Tab);
        assert_eq!(ablak.get_fokusz(), vart, "a Tab nem a várt elemre lépett");
    }
    proba.billentyu(Key::Space);
    assert!(ablak.get_kihagy(), "a szóköz nem jelölte be a jelölőt");
    proba.billentyu(Key::Space);
    assert!(!ablak.get_kihagy(), "a szóköz nem vette le a jelölést");
    // Enter az Igenen töröl
    proba.billentyu(Key::Tab);
    assert_eq!(ablak.get_fokusz(), 2);
    proba.billentyu(Key::Return);
    assert_eq!(ablak.get_ablak(), 0, "az Enter nem zárta be az ablakot");
    proba.varakozik();
    assert!(
        !proba.ini()?.contains("geotag="),
        "az Enter az Igenen nem törölt"
    );
    // Enter a Nemen nem töröl
    ini_ir(&proba)?;
    proba.torlesre_kattint()?;
    for _ in 0..3 {
        proba.billentyu(Key::Tab);
    }
    assert_eq!(ablak.get_fokusz(), 3);
    proba.billentyu(Key::Return);
    assert_eq!(ablak.get_ablak(), 0);
    proba.varakozik();
    assert!(proba.ini()?.contains("geotag="), "az Enter a Nemen törölt");
    // Enter a Mégsén nem tesz semmit, a szóköz bezár és nem töröl
    proba.torlesre_kattint()?;
    for _ in 0..4 {
        proba.billentyu(Key::Tab);
    }
    assert_eq!(ablak.get_fokusz(), 4);
    proba.billentyu(Key::Return);
    assert_eq!(ablak.get_ablak(), ABLAK, "az Enter a Mégsén bezárt");
    proba.billentyu(Key::Space);
    assert_eq!(ablak.get_ablak(), 0, "a szóköz a Mégsén nem zárt");
    proba.varakozik();
    assert!(proba.ini()?.contains("geotag="), "a szóköz a Mégsén törölt");
    // Szóköz az Igenen töröl, a Nemen nem
    proba.torlesre_kattint()?;
    for _ in 0..2 {
        proba.billentyu(Key::Tab);
    }
    proba.billentyu(Key::Space);
    proba.varakozik();
    assert!(
        !proba.ini()?.contains("geotag="),
        "a szóköz az Igenen nem törölt"
    );
    ini_ir(&proba)?;
    proba.torlesre_kattint()?;
    for _ in 0..3 {
        proba.billentyu(Key::Tab);
    }
    proba.billentyu(Key::Space);
    assert_eq!(ablak.get_ablak(), 0);
    proba.varakozik();
    assert!(proba.ini()?.contains("geotag="), "a szóköz a Nemen törölt");
    Ok(())
}
#[test]
fn a_jelolot_minden_kerdes_elott_frissen_olvassa() -> Result<(), String> {
    let proba = Proba::uj(INI)?;
    let ablak = proba.app.global::<FigyelmeztetoAllapot>();
    proba.torlesre_kattint()?;
    assert_eq!(ablak.get_ablak(), ABLAK, "jelölő nélkül nem kérdezett");
    proba.gombra_kattint(1);
    // kívülről beállított jelölő: a következő kérdés elmarad
    crate::beallitas_tar::kiir(&proba.tar, &[(KULCS, TaroltErtek::Logikai(true))])?;
    proba.torlesre_kattint()?;
    assert_eq!(
        ablak.get_ablak(),
        0,
        "a frissen olvasott jelölő ellenére kérdezett"
    );
    proba.varakozik();
    assert!(
        !proba.ini()?.contains("geotag="),
        "kérdés nélkül nem törölt"
    );
    // kívülről levett jelölő: újra kérdez
    std::fs::write(proba.mappa.join(".picasa.ini"), INI).map_err(|hiba| hiba.to_string())?;
    crate::beallitas_tar::kiir(&proba.tar, &[(KULCS, TaroltErtek::Logikai(false))])?;
    proba.torlesre_kattint()?;
    assert_eq!(
        ablak.get_ablak(),
        ABLAK,
        "a levett jelölő ellenére nem kérdezett"
    );
    proba.gombra_kattint(2);
    Ok(())
}
#[test]
fn a_jelolo_ujrainditott_feluletnel_is_elnyomja_a_kerdest() -> Result<(), String> {
    let proba = Proba::uj(INI)?;
    proba.torlesre_kattint()?;
    proba.jelolore_kattint();
    proba.gombra_kattint(0);
    proba.varakozik();
    assert_eq!(
        crate::beallitas_tar::ertek(&proba.tar, KULCS).as_deref(),
        Some("true")
    );
    std::fs::write(proba.mappa.join(".picasa.ini"), INI).map_err(|hiba| hiba.to_string())?;
    let (mappa, tar) = (proba.mappa.clone(), proba.tar.clone());
    // az újraindított felület külön szálon nyílik, mint a második elvetés után
    std::thread::spawn(move || -> Result<(), String> {
        let proba = Proba::uj_meglevo(mappa, tar)?;
        proba.torlesre_kattint()?;
        assert_eq!(
            proba.app.global::<FigyelmeztetoAllapot>().get_ablak(),
            0,
            "újraindítás után újra kérdezett"
        );
        proba.varakozik();
        assert!(
            !proba.ini()?.contains("geotag="),
            "újraindítás után nem törölt"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "az újraindítás próbája elszállt".to_owned())?
}
#[path = "geocimke_torles_kep_tesztek.rs"]
mod kep;
