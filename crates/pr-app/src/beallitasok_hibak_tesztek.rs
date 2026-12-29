//! A Beállítások ablak független leletének próbái (#874): törlési kulcsok, írás csak
//! módosításkor, elavult olvasás, fülmegjegyzés, importálási cél, nyelv, eszköztipp.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel, SharedString};

use super::beallitasok_felulet_tesztek::{
    billentyu, kattint, nyelv_sorra_kattint, ures_rendszer_mappak, varj_feltetelre,
    DialogGeometria, MunkaMappa,
};
use super::{bekot_kezelo, bekot_kezelo_valasztoval, Orzo};
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet::Kezelo;
use crate::felulet_generalt::{AppWindow, BeallitasokAllapot, HibasavAllapot};
use crate::menusor_felulet::{bekot as menu_bekot, tetel_parancsa, vegrehajt, Parancs};
use crate::ures_allapot::tesztek::{probaablak, ProbaOra};

/// Egy próbaprogram: saját adatmappa a megadott beállításfájllal és éles bekötés.
struct Proba {
    gyorstar: PathBuf,
    keptar: PathBuf,
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    _orzo: Orzo,
    // utolsóként szabadul fel, hogy a háttéríró még létező mappába írjon
    munka: MunkaMappa,
}

impl Proba {
    fn uj(nev: &str, ini: &str) -> Result<Self, String> {
        Self::epit(nev, ini, None)
    }

    /// `valasztott`: a Tallózás ezt a mappát adja vissza.
    fn valasztoval(nev: &str, ini: &str, valasztott: &str) -> Result<Self, String> {
        Self::epit(nev, ini, Some(valasztott))
    }

    fn epit(nev: &str, ini: &str, valasztott: Option<&str>) -> Result<Self, String> {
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
        let orzo = match valasztott {
            Some(almappa) => {
                let cel = munka.0.join(almappa);
                fs::create_dir_all(&cel).map_err(|h| h.to_string())?;
                bekot_kezelo_valasztoval(&app, &kezelo, Arc::new(move |_| Ok(Some(cel.clone()))))
            }
            None => bekot_kezelo(&app, &kezelo),
        };
        Ok(Self {
            munka,
            gyorstar,
            keptar,
            ablak,
            app,
            kezelo,
            _orzo: orzo,
        })
    }

    fn b(&self) -> BeallitasokAllapot<'_> {
        self.app.global::<BeallitasokAllapot>()
    }

    fn geo(&self) -> DialogGeometria {
        DialogGeometria::az_ablakban(&self.ablak)
    }

    fn iro(&self) -> Result<Rc<BeallitasIro>, String> {
        self.kezelo
            .oldalsav_kezelo
            .borrow()
            .iro
            .clone()
            .ok_or_else(|| "nincs beállításíró".to_owned())
    }

    fn pumpal(&mut self, ezredmasodperc: u64) {
        let vege = Instant::now() + Duration::from_millis(ezredmasodperc);
        while Instant::now() < vege {
            slint::platform::update_timers_and_animations();
            self.kezelo.utem(&self.app);
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Megnyitja az ablakot, és megvárja a háttérben futó újraolvasást.
    /// Lassú gépen az olvasás fix várakozásnál tovább tart, és a későn érkező érték a próba
    /// közben írná át a mezőket; ezért a tényleges megérkezését várja.
    fn nyit(&mut self) {
        const VARAKOZIK: &str = "még olvas";
        self.b().set_rendszer_utotag(VARAKOZIK.into());
        vegrehajt(&self.app, Parancs::Beallitasok, &|| {});
        let hatarido = Instant::now() + Duration::from_secs(30);
        while self.b().get_rendszer_utotag() == VARAKOZIK {
            assert!(
                Instant::now() < hatarido,
                "a beállítások háttérolvasása nem érkezett meg"
            );
            self.pumpal(20);
        }
        self.pumpal(50);
    }

    fn ok(&mut self) -> Result<(), String> {
        let piszkozat = self.b().get_p_import_cel().to_string();
        let cel_valtozott = piszkozat != self.b().get_import_cel().as_str();
        self.b().invoke_ok_kerve();
        self.pumpal(50);
        self.iro()?.kivar();
        if cel_valtozott {
            // a cél kulcsára várunk, nem másik kulcs megjelenésére (#1100)
            let hatarido = Instant::now() + Duration::from_secs(30);
            while self.ertek("import/defaultdestination").as_deref() != Some(piszkozat.as_str())
                && self.b().get_import_cel().as_str() == piszkozat
            {
                assert!(
                    Instant::now() < hatarido,
                    "a célmappa mentése nem érkezett meg"
                );
                self.pumpal(20);
            }
            self.iro()?.kivar();
        }
        Ok(())
    }

    fn ini(&self) -> Result<String, String> {
        fs::read_to_string(self.gyorstar.join("beallitasok.ini")).map_err(|h| h.to_string())
    }

    fn ertek(&self, kulcs: &str) -> Option<String> {
        beallitas_tar::ertek(&self.gyorstar, kulcs)
    }

    fn tallozas(&mut self) -> Result<String, String> {
        let elotte = self.b().get_p_import_cel();
        kattint(&self.ablak, self.geo().tallozas());
        let app = self.app.as_weak();
        let kezelo = &mut self.kezelo;
        varj_feltetelre(
            "tallózás válasza",
            || {
                if let Some(app) = app.upgrade() {
                    kezelo.utem(&app);
                }
            },
            || {
                app.upgrade().is_some_and(|app| {
                    app.global::<BeallitasokAllapot>().get_p_import_cel() != elotte
                })
            },
        )?;
        Ok(self.b().get_p_import_cel().to_string())
    }
}

fn figyeltek(gyorstar: &Path) -> Vec<PathBuf> {
    fs::read(gyorstar.join("watchedfolders.txt"))
        .ok()
        .and_then(|bajtok| pr_scan::watched::read_watched_folders(&bajtok).ok())
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

fn torles_kulcs_proba(nev: &str, kezdo: &str, pipa: bool) -> Result<(), String> {
    let mut p = Proba::uj(nev, kezdo)?;
    p.nyit();
    assert_eq!(
        p.b().get_p_torles_kerdes_nelkul(),
        pipa,
        "a jelölő nem csak a Lomtár-kérdés kulcsát mutatja"
    );
    p.ok()?;
    assert_eq!(
        p.ini()?,
        kezdo,
        "az érintetlen OK átírta a törlési kulcsokat"
    );
    Ok(())
}

#[test]
fn a_torles_jelolo_csak_lomtar_kulcsnal_nem_irja_a_veglegest() -> Result<(), String> {
    torles_kulcs_proba("torles-lomtar", "confirm/delete/remember=true\n", true)
}

#[test]
fn a_torles_jelolo_nem_olvassa_a_vegleges_torles_kulcsat() -> Result<(), String> {
    torles_kulcs_proba(
        "torles-vegleges",
        "confirm/deletePermanently/remember=true\n",
        false,
    )
}

#[test]
fn a_torles_jelolo_bepipalasa_a_vegleges_torlest_tovabbra_is_kerdezteti() -> Result<(), String> {
    let mut p = Proba::uj("torles-pipa", "confirm/deletePermanently/remember=false\n")?;
    p.nyit();
    p.b().set_p_torles_kerdes_nelkul(true);
    p.ok()?;
    assert_eq!(
        p.ertek("confirm/delete/remember").as_deref(),
        Some("true"),
        "a Lomtár-kérdés kulcsa nem íródott"
    );
    // a végleges törlés ezt a kulcsot olvassa: ha nem igaz, kérdez
    assert_eq!(
        p.ertek("confirm/deletePermanently/remember").as_deref(),
        Some("false"),
        "a jelölő kikapcsolta a végleges törlés kérdését"
    );
    Ok(())
}

#[test]
fn az_erintetlen_ok_bajtra_valtozatlanul_hagyja_a_fajlt() -> Result<(), String> {
    let kezdo = "# saját megjegyzés\ncustom/ismeretlenKulcs=maradjon\n";
    let mut p = Proba::uj("erintetlen", kezdo)?;
    p.nyit();
    p.ok()?;
    assert_eq!(p.ini()?, kezdo, "az érintetlen ablak OK-ja írt a fájlba");

    p.nyit();
    p.b().set_p_effektusok(false);
    p.ok()?;
    assert_eq!(
        p.ini()?,
        format!("{kezdo}view/uiTransitions=false\n"),
        "nem csak a módosított kulcs íródott"
    );
    Ok(())
}

#[test]
fn a_kesleltetett_olvasas_ujranyitaskor_nem_irja_vissza_a_regit() -> Result<(), String> {
    let mut p = Proba::uj("elavult-ujranyitas", "view/uiTransitions=true\n")?;
    p.nyit();
    p.b().set_p_effektusok(false);
    // az írás még sorban áll, amikor az ablak újra megnyílik
    p.iro()?.kesleltet(Duration::from_millis(600));
    p.b().invoke_ok_kerve();
    vegrehajt(&p.app, Parancs::Beallitasok, &|| {});
    p.pumpal(1500);
    assert!(
        !p.b().get_effektusok() && !p.b().get_p_effektusok(),
        "az újraolvasás visszaírta a régi értéket"
    );
    Ok(())
}

#[test]
fn az_ok_utan_megerkezo_regi_olvasas_nem_ervenyesul() -> Result<(), String> {
    let mut p = Proba::uj("elavult-ok", "view/uiTransitions=true\n")?;
    vegrehajt(&p.app, Parancs::Beallitasok, &|| {});
    // az olvasás eredménye már a csatornában vár, de az időzítő még nem vette át
    std::thread::sleep(Duration::from_millis(500));
    p.b().set_p_effektusok(false);
    p.b().invoke_ok_kerve();
    p.pumpal(300);
    assert!(
        !p.b().get_effektusok(),
        "az OK előtti olvasás felülírta az elfogadott értéket"
    );
    Ok(())
}

#[test]
fn az_utolso_ful_megse_es_esc_utan_is_megjegyzodik() -> Result<(), String> {
    let mut p = Proba::uj("ful", "options/lastUsedPage=0\n")?;
    p.nyit();
    kattint(&p.ablak, p.geo().ful(91.0));
    assert_eq!(p.b().get_ful(), 1);
    kattint(&p.ablak, p.geo().megse());
    p.pumpal(50);
    p.iro()?.kivar();
    assert_eq!(
        p.ertek("options/lastUsedPage").as_deref(),
        Some("1"),
        "a Mégse nem jegyezte meg a fület"
    );
    p.nyit();
    assert_eq!(p.b().get_ful(), 1, "nem a megjegyzett fül nyílt meg");
    p.b().set_ful(2);
    billentyu(&p.ablak, Key::Escape);
    p.pumpal(50);
    p.iro()?.kivar();
    assert_eq!(
        p.ertek("options/lastUsedPage").as_deref(),
        Some("2"),
        "az Esc nem jegyezte meg a fület"
    );
    p.nyit();
    assert_eq!(p.b().get_ful(), 2);
    Ok(())
}

#[test]
fn a_tartomanyon_kivuli_tarolt_ful_helyett_az_elso_nyilik() -> Result<(), String> {
    let mut p = Proba::uj("ful-tartomany", "options/lastUsedPage=12\n")?;
    p.nyit();
    assert_eq!(p.b().get_ful(), 0, "tartományon kívül a 0. fül a helyes");
    Ok(())
}

#[test]
fn az_import_cel_mezo_csak_olvashato_es_a_billentyuk_a_kozos_sorrendet_kovetik(
) -> Result<(), String> {
    let mut p = Proba::uj("mezo", "")?;
    p.nyit();
    let eredeti = p.b().get_p_import_cel();
    kattint(&p.ablak, p.geo().import_mezo());
    let x: SharedString = "x".into();
    p.ablak
        .dispatch_event(WindowEvent::KeyPressed { text: x.clone() });
    p.ablak.dispatch_event(WindowEvent::KeyReleased { text: x });
    assert_eq!(
        p.b().get_p_import_cel(),
        eredeti,
        "a mező gépeléssel módosítható"
    );
    for billentyuzet in [Key::Return, Key::Escape] {
        // a lenyíló megnyitása a mező fókuszát nem veszi el
        kattint(&p.ablak, p.geo().nyelv_legordulo());
        assert!(p.b().get_nyelv_valaszto_nyitva());
        billentyu(&p.ablak, billentyuzet);
        assert!(
            !p.b().get_nyelv_valaszto_nyitva() && p.b().get_nyitva(),
            "a mező billentyűje megkerülte a nyitott lenyílót"
        );
    }
    billentyu(&p.ablak, Key::Escape);
    assert!(!p.b().get_nyitva(), "az Esc nem zárta be az ablakot");
    Ok(())
}

#[test]
fn az_uj_import_cel_a_figyelt_mappak_koze_kerul() -> Result<(), String> {
    let mut p = Proba::valasztoval("figyelt", "", "UjImport")?;
    let keptar = p.keptar.clone();
    fs::write(
        p.gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[keptar.to_string_lossy().into_owned()]),
    )
    .map_err(|h| h.to_string())?;
    p.nyit();
    let cel = PathBuf::from(p.tallozas()?);
    p.ok()?;
    let gyorstar = p.gyorstar.clone();
    varj_feltetelre(
        "az új cél figyelt mappa lesz",
        || {},
        || figyeltek(&gyorstar).contains(&cel),
    )?;

    // figyelt mappa alatti cél nem kerül be külön
    let alatta = keptar.join("Alatta");
    fs::create_dir_all(&alatta).map_err(|h| h.to_string())?;
    p.nyit();
    p.b()
        .set_p_import_cel(alatta.to_string_lossy().into_owned().into());
    p.ok()?;
    p.pumpal(500);
    assert_eq!(figyeltek(&p.gyorstar), vec![keptar, cel]);
    Ok(())
}

#[test]
fn a_szazalekjeles_import_cel_valtozatlanul_jon_vissza() -> Result<(), String> {
    let mut p = Proba::valasztoval("szazalek", "", "100%25 kesz%20x")?;
    p.nyit();
    let cel = p.tallozas()?;
    assert_eq!(cel, p.munka.0.join("100%25 kesz%20x").to_string_lossy());
    p.ok()?;
    let importalo = crate::importalas_felulet_beallitas::ImportBeallitasok::beolvas(
        &p.gyorstar,
        &ures_rendszer_mappak(),
    );
    assert_eq!(importalo.alap_cel, cel, "az importáló mást olvas");
    p.nyit();
    assert_eq!(
        p.b().get_p_import_cel().as_str(),
        cel,
        "a Beállítások mást olvas vissza"
    );
    Ok(())
}

#[test]
fn a_nyelv_a_varakozo_kulcsba_kerul() -> Result<(), String> {
    let mut p = Proba::uj("nyelv", "general/language=hu\n")?;
    p.nyit();
    p.b().set_p_nyelv("de".into());
    p.ok()?;
    assert_eq!(
        p.ertek("general/language_pending").as_deref(),
        Some("de"),
        "a választás nem a várakozó kulcsba került"
    );
    assert_eq!(p.ertek("general/language").as_deref(), Some("hu"));
    Ok(())
}

#[test]
fn a_varakozo_nyelv_latszik_es_erintes_nelkul_nem_irodik() -> Result<(), String> {
    let kezdo = "general/language=hu\ngeneral/language_pending=fr\n";
    let mut p = Proba::uj("nyelv-varakozo", kezdo)?;
    p.nyit();
    assert_eq!(p.b().get_p_nyelv().as_str(), "fr");
    p.ok()?;
    assert_eq!(p.ini()?, kezdo);
    Ok(())
}

#[test]
fn a_nyelvlista_a_picasapy_sorrendjet_koveti() -> Result<(), String> {
    let mut p = Proba::uj("nyelvlista", "")?;
    p.nyit();
    kattint(&p.ablak, p.geo().nyelv_legordulo());
    // nyitáskor a kiválasztott Magyar van felül, alatta a Nederlands
    kattint(&p.ablak, p.geo().nyelv_lista_sor(1));
    assert_eq!(p.b().get_varo_nyelv().as_str(), "nl");
    billentyu(&p.ablak, Key::Escape);
    // a 0. sor a rendszerbeállítás, a 7. a Deutsch (PicasaPy `SUPPORTED_LANGUAGES`)
    kattint(&p.ablak, p.geo().nyelv_legordulo());
    nyelv_sorra_kattint(&p.ablak, &p.geo(), 7);
    assert_eq!(p.b().get_varo_nyelv().as_str(), "de");
    billentyu(&p.ablak, Key::Escape);
    // a listán kívüli kattintás bezárja
    kattint(&p.ablak, p.geo().nyelv_legordulo());
    assert!(p.b().get_nyelv_valaszto_nyitva());
    let (x, y) = p.geo().nyelv_lista_sor(3);
    kattint(&p.ablak, (x - 200.0, y));
    assert!(!p.b().get_nyelv_valaszto_nyitva());
    // a nevek a PicasaPy `OWN_LANGUAGE_NAMES` nevei
    let sajat: Vec<String> = include_str!("../ui/beallitasok_nyelv.slint")
        .lines()
        .filter_map(|sor| sor.trim().strip_prefix("{ kod: \"")?.strip_suffix("\" },"))
        .map(|sor| sor.replace("\", nev: \"", "\t"))
        .skip(1)
        .collect();
    let vart = include_str!("../referencia/picasapy-beallitasok/nyelvnevek.txt");
    assert_eq!(sajat, vart.lines().collect::<Vec<_>>());
    Ok(())
}

/// Látszik-e buborék a nézetváltó fölött, ha 600 ezredmásodpercig rajta áll az egér.
fn buborek_latszik(p: &Proba) -> bool {
    const KITOLTES: Rgb8Pixel = Rgb8Pixel::new(0xf4, 0xf1, 0xe5);
    let ora = ProbaOra::megallit();
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(175.0, 49.0),
    });
    slint::platform::update_timers_and_animations();
    ora.leptet(Duration::from_millis(600));
    let mut kep = vec![Rgb8Pixel::default(); 1000 * 680];
    p.ablak.request_redraw();
    p.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut kep, 1000);
    });
    let latszik = kep.chunks(1000).take(100).any(|sor| {
        sor.split(|&pixel| pixel != KITOLTES)
            .any(|futam| futam.len() > 60)
    });
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(1.0, 400.0),
    });
    slint::platform::update_timers_and_animations();
    latszik
}

#[test]
fn a_kikapcsolt_eszkoztippnel_a_buborek_nem_jelenik_meg() -> Result<(), String> {
    let mut p = Proba::uj("buborek", "")?;
    assert!(buborek_latszik(&p), "bekapcsolva sincs buborék");
    p.nyit();
    p.b().set_p_segedjelolesek(false);
    p.ok()?;
    assert!(!buborek_latszik(&p), "kikapcsolva is látszik a buborék");
    Ok(())
}

#[test]
fn beallitasok_ok_elfogad_esc_eldob() -> Result<(), String> {
    let mut p = Proba::uj("menu", "view/singleClickExit=true\n")?;
    assert_eq!(
        tetel_parancsa("menuToolsOptions"),
        Some(Parancs::Beallitasok)
    );
    let geo = p.geo();
    let egy = geo.jelolo(54.0);
    p.nyit();
    assert!(p.b().get_nyitva() && p.b().get_ful() == 0);
    assert!(
        p.b().get_p_egy_kattintas(),
        "a tárolt érték nem töltődött be"
    );
    kattint(&p.ablak, geo.ok());
    assert!(!p.b().get_nyitva(), "az első OK nem zárta be");
    assert!(
        p.app.get_nezo_egy_kattintas_kilepes(),
        "az elfogadás kikapcsolta"
    );
    p.nyit();
    kattint(&p.ablak, egy);
    assert!(!p.b().get_p_egy_kattintas(), "a piszkozat nem kapcsolt");
    assert!(p.b().get_egy_kattintas(), "elfogadás előtt átvette");
    billentyu(&p.ablak, Key::Escape);
    assert!(!p.b().get_nyitva(), "az Esc nem zárta be");
    p.nyit();
    assert!(p.b().get_p_egy_kattintas(), "az Esc nem dobta el");
    kattint(&p.ablak, egy);
    kattint(&p.ablak, geo.megse());
    assert!(!p.b().get_nyitva(), "a Mégse nem zárta be");
    p.nyit();
    assert!(p.b().get_p_egy_kattintas(), "a Mégse nem dobta el");
    kattint(&p.ablak, egy);
    billentyu(&p.ablak, Key::Return);
    assert!(!p.b().get_nyitva(), "az Enter nem zárta be");
    assert!(
        !p.app.get_nezo_egy_kattintas_kilepes(),
        "az Enter nem fogadta el"
    );
    Ok(())
}

#[test]
fn a_gyorsitotar_torlese_utan_a_mappaboritot_ujrakeri() -> Result<(), String> {
    let mut p = Proba::uj("borito", "")?;
    let album = p.keptar.join("Album");
    fs::create_dir_all(&album).map_err(|h| h.to_string())?;
    let kep = album.join("a.jpg");
    fs::write(&kep, b"jpg").map_err(|h| h.to_string())?;
    // a fanézetben a mappák borítója mindig látszik
    p.app.invoke_nezet_menu_valasztva("menuViewTreeView".into());
    let mappak = pr_scan::fa_beolvas(&p.keptar);
    p.kezelo.teszt_betolt_figyelo_nelkul(&p.app, mappak)?;
    p.nyit();
    p.b().set_p_gyorsitotar(true);
    let sor = Arc::clone(p.kezelo.allapot.borrow().munkak());
    while sor.hossz() > 0 {
        let _korabbi = sor.kivesz();
    }
    p.b().invoke_ok_kerve();
    let mut kert = Vec::new();
    while sor.hossz() > 0 {
        kert.push(sor.kivesz().foto.ut);
    }
    assert!(
        kert.contains(&kep),
        "a mappa borítóját nem kérte újra: {kert:?}"
    );
    Ok(())
}

#[test]
fn a_tallozas_hibaja_a_hibasavba_kerul() -> Result<(), String> {
    let mut p = Proba::uj("tallozas-hiba", "")?;
    p._orzo = bekot_kezelo_valasztoval(
        &p.app,
        &p.kezelo,
        Arc::new(|_| Err("nincs mappaválasztó".to_owned())),
    );
    p.nyit();
    let elotte = p.b().get_p_import_cel();
    kattint(&p.ablak, p.geo().tallozas());
    let app = p.app.as_weak();
    varj_feltetelre(
        "a tallózás hibája látszik",
        || {},
        || {
            app.upgrade().is_some_and(|app| {
                app.global::<HibasavAllapot>()
                    .get_szoveg()
                    .contains("nincs mappaválasztó")
            })
        },
    )?;
    assert_eq!(p.b().get_p_import_cel(), elotte);
    assert!(!p.b().get_fuggoben_tallozas(), "a Tallózás gomb beragadt");
    Ok(())
}

#[test]
fn fulvaltas_utan_az_esc_a_mezobol_is_bezarja_az_ablakot() -> Result<(), String> {
    let mut p = Proba::uj("fulvaltas", "")?;
    p.nyit();
    kattint(&p.ablak, p.geo().import_mezo());
    kattint(&p.ablak, p.geo().ful(91.0));
    p.pumpal(50);
    assert_ne!(p.b().get_ful(), 0, "a kattintás nem váltott fület");
    billentyu(&p.ablak, Key::Escape);
    assert!(!p.b().get_nyitva(), "a fülváltás után az Esc nem ér célba");
    Ok(())
}
