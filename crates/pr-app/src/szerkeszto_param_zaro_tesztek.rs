//! A paraméteres effektek záró viselkedéspróbái (#550).

use super::*;
use slint::Model;
use std::sync::Arc;

const ALBUM: &str = "album";

fn varj(p: &mut Proba, hiba: &str, kesz: impl Fn(&Proba) -> bool) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(30);
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
        if kesz(p) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("időtúllépés: {hiba}"))
}

fn foto_minta(
    nev: &str,
) -> Result<
    (
        crate::kepernyokep::racs_tesztek::TesztMappa,
        std::path::PathBuf,
        Foto,
    ),
    String,
> {
    let minta = crate::kepernyokep::picasapy_referencia_fajl("picasapy-effekt-param/minta.jpg")?;
    let hely = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let album = hely.0.join(ALBUM);
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let ut = album.join("kep.jpg");
    std::fs::copy(minta, &ut).map_err(|hiba| hiba.to_string())?;
    let foto = Foto {
        meret: std::fs::metadata(&ut)
            .map_err(|hiba| hiba.to_string())?
            .len(),
        ut,
        mtime_ns: 1,
    };
    Ok((hely, album, foto))
}

fn csempek_keszek(p: &Proba) -> bool {
    let csempek = p.app.global::<crate::EffektAllapot>().get_csempek();
    csempek.row_count() == 12
        && csempek.iter().all(|adat| {
            adat.kep.size().width > 0 && (!adat.van_shift || adat.shift_kep.size().width > 0)
        })
}

fn csempe_kozep(sorszam: u32) -> (f32, f32) {
    (
        51.0 + (sorszam % 3) as f32 * 88.0,
        165.0 + (sorszam / 3) as f32 * 92.0,
    )
}

fn kep_pont(p: &Proba, nx: f32, ny: f32) -> Result<(f32, f32), String> {
    let meret = p.app.window().size();
    let elonezet = p
        .kezelo
        .szerkeszto
        .borrow()
        .elonezet()
        .ok_or("nincs betöltött előnézet")?;
    let nezoterulet_x = 294.0;
    let nezoterulet_y = 89.0;
    let nezoterulet_szel = meret.width as f32 - nezoterulet_x - 14.0;
    let nezoterulet_mag = meret.height as f32 - 224.0;
    let skala = (nezoterulet_szel / elonezet.kep.width() as f32)
        .min(nezoterulet_mag / elonezet.kep.height() as f32);
    let rajz_szel = elonezet.kep.width() as f32 * skala;
    let rajz_mag = elonezet.kep.height() as f32 * skala;
    Ok((
        nezoterulet_x + (nezoterulet_szel - rajz_szel) / 2.0 + nx * rajz_szel,
        nezoterulet_y + (nezoterulet_mag - rajz_mag) / 2.0 + ny * rajz_mag,
    ))
}

fn puffer_egyezik(tenyleges: &slint::SharedPixelBuffer<Rgb8Pixel>, vart: &RgbImage) -> bool {
    tenyleges.size().width == vart.width()
        && tenyleges.size().height == vart.height()
        && tenyleges
            .as_slice()
            .iter()
            .zip(vart.pixels())
            .all(|(pixel, vart)| pixel.r == vart[0] && pixel.g == vart[1] && pixel.b == vart[2])
}

fn nezo_kep_egyezik(p: &Proba, vart: &RgbImage) -> bool {
    p.app
        .get_nezo_kep()
        .to_rgb8()
        .is_some_and(|kep| puffer_egyezik(&kep, vart))
}

fn varj_csempekre(p: &mut Proba) -> Result<(), String> {
    varj(p, "az effektcsempék betöltése", csempek_keszek)
}

fn uj_radblur_panel(p: &mut Proba) -> Result<(), String> {
    p.kattint(118.0, 97.0);
    varj_csempekre(p)?;
    let (x, y) = csempe_kozep(7);
    p.kattint(x, y);
    varj(p, "a Radblur-paraméterpanel megnyitása", |p| {
        p.app
            .global::<crate::EffektAllapot>()
            .get_param_panel_nyitva()
    })
}

fn kepmeretbol_szerkeszto() -> Szerkeszto {
    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(1);
    let eredeti = crate::szerkeszto::Elonezet {
        kep: Arc::new(RgbImage::from_pixel(800, 600, Rgb([120, 80, 40]))),
        arany: 4.0 / 3.0,
        forras_meret: (800, 600),
        foto: None,
    };
    assert!(szerkeszto.kep_betoltve_vagassal(1, String::new(), None, None, eredeti,));
    szerkeszto
}

#[test]
fn tdd550_radblur_puck_felengedes_utan_a_lanc_kepet_mutatja() -> Result<(), String> {
    let (_hely, album, foto) = foto_minta("550-puck-kep")?;
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        varj(&mut p, "a kép betöltése", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        let elonezet = p
            .kezelo
            .szerkeszto
            .borrow()
            .elonezet()
            .ok_or("nincs betöltött forráskép")?;
        uj_radblur_panel(&mut p)?;

        let eleje = kep_pont(&p, 0.5, 0.5)?;
        let cel = kep_pont(&p, 0.3, 0.7)?;
        p.huz(eleje.0, eleje.1, cel.0, cel.1);
        let (lanc, ertekek) = {
            let szerkeszto = p.kezelo.szerkeszto.borrow();
            (
                szerkeszto
                    .effekt_piszkozat_lanc()
                    .ok_or("nincs Radblur-piszkozat")?,
                szerkeszto.effekt_piszkozat_parameterei(),
            )
        };
        assert!((ertekek[0].szam - 0.3).abs() <= 0.01);
        assert!((ertekek[1].szam - 0.7).abs() <= 0.01);
        let vart = crate::szerkeszto::render_vagassal(&elonezet.kep, &lanc, None, elonezet.arany)?;
        varj(&mut p, "a puck felengedése utáni lánckép", |p| {
            nezo_kep_egyezik(p, &vart)
        })?;
        assert!(p.app.get_nezo_nyitva(), "a képnéző nyitva marad");
        Ok(())
    })
    .join()
    .map_err(|_| "a puck-képpróba pánikolt".to_owned())?
}

#[test]
fn tdd550_radblur_alkalmazas_mentes_ujranyitas_kepet_es_lancot_orzi() -> Result<(), String> {
    let (_hely, album, foto) = foto_minta("550-radblur-ujranyitas")?;
    let ini = album.join(".picasa.ini");
    let ini_ujranyitashoz = ini.clone();
    let foto_ujranyitashoz = foto.clone();
    let album_elso = album.clone();
    let (lanc, kep_alkalmazas_utan) = std::thread::spawn(move || -> Result<_, String> {
        let mut p = Proba::uj(&album_elso, &[foto])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        varj(&mut p, "a kép betöltése", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        uj_radblur_panel(&mut p)?;
        let kezdo = kep_pont(&p, 0.5, 0.5)?;
        let cel = kep_pont(&p, 0.3, 0.7)?;
        p.huz(kezdo.0, kezdo.1, cel.0, cel.1);
        let csuszka_y = 110.0 + 10.0 + 37.0 + 3.0 * 52.0 + 17.0 + 13.5;
        let csuszka_x = |arany: f32| 52.5 + arany * 175.0;
        p.huz(csuszka_x(0.5), csuszka_y, csuszka_x(0.7), csuszka_y);
        let lanc = p
            .kezelo
            .szerkeszto
            .borrow()
            .effekt_piszkozat_lanc()
            .ok_or("nincs aktív Radblur-piszkozat")?;
        let elonezet = p
            .kezelo
            .szerkeszto
            .borrow()
            .elonezet()
            .ok_or("nincs Radblur-előnézet")?;
        let vart = crate::szerkeszto::render_vagassal(&elonezet.kep, &lanc, None, elonezet.arany)?;
        p.kattint(88.0, 110.0 + 47.0 + 4.0 * 52.0 + 16.0);
        varj(&mut p, "a Radblur-lánc ini-mentése", |_| {
            std::fs::read_to_string(&ini)
                .is_ok_and(|szoveg| szoveg.contains(&format!("filters={lanc}")))
        })?;
        assert_eq!(p.kezelo.szerkeszto.borrow().lanc(), lanc);
        varj(&mut p, "az Alkalmaz utáni kép", |p| {
            nezo_kep_egyezik(p, &vart)
        })?;
        Ok((lanc, vart))
    })
    .join()
    .map_err(|_| "a Radblur első megnyitása pánikolt".to_owned())??;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto_ujranyitashoz])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        varj(&mut p, "a Radblur-kép újranyitása", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.kezelo.szerkeszto.borrow().lanc() == lanc
        })?;
        let elonezet = p
            .kezelo
            .szerkeszto
            .borrow()
            .elonezet()
            .ok_or("újranyitáskor nincs forráskép")?;
        let vart = crate::szerkeszto::render_vagassal(&elonezet.kep, &lanc, None, elonezet.arany)?;
        varj(&mut p, "az újranyitott Radblur-kép", |p| {
            nezo_kep_egyezik(p, &vart)
        })?;
        assert_eq!(vart, kep_alkalmazas_utan);
        assert!(std::fs::read_to_string(&ini_ujranyitashoz)
            .is_ok_and(|szoveg| szoveg.contains(&format!("filters={lanc}"))));
        Ok(())
    })
    .join()
    .map_err(|_| "a Radblur újranyitása pánikolt".to_owned())?
}

#[test]
fn tdd550_szines_es_szazalekos_lanc_a_picasapy_futtatott_kimenete() -> Result<(), String> {
    let referencia =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-effekt-param/lanc.tsv")?;
    let tartalom = std::fs::read_to_string(referencia).map_err(|hiba| hiba.to_string())?;
    let sor = tartalom
        .lines()
        .find(|sor| !sor.is_empty() && !sor.starts_with('#'))
        .ok_or("hiányzik a PicasaPy-lánc referencia")?;
    let (meret, picasapy_lanc) = sor
        .split_once('\t')
        .ok_or("hibás PicasaPy-lánc referencia")?;
    assert_eq!(meret, "800x600");

    let mut szerkeszto = kepmeretbol_szerkeszto();
    assert!(szerkeszto.effekt_piszkozat_kezdese("tint", "tint=1;"));
    assert!(szerkeszto.effekt_piszkozat_csuszka(0, 1.25).is_some());
    assert!(szerkeszto.effekt_piszkozat_szin(1, "#12ab34").is_some());
    assert!(szerkeszto.effekt_piszkozat_alkalmazasa());
    assert!(szerkeszto.effekt_piszkozat_kezdese("roundededges", "RoundedEdges=1;"));
    let parameterek = szerkeszto.effekt_piszkozat_parameterei();
    assert_eq!(parameterek[0].maximum, 300.0);
    assert!(szerkeszto.effekt_piszkozat_csuszka(0, 60.0).is_some());
    assert!(szerkeszto.effekt_piszkozat_szin(1, "#aa22ff").is_some());
    assert!(szerkeszto.effekt_piszkozat_alkalmazasa());
    assert_eq!(szerkeszto.lanc(), picasapy_lanc);
    Ok(())
}

#[test]
fn tdd550_esc_panel_megse_helyreallitja_a_lancot_es_nyitva_hagyja_a_nezot() -> Result<(), String> {
    let (_hely, album, foto) = foto_minta("550-panel-esc")?;
    std::fs::write(
        album.join(".picasa.ini"),
        "[kep.jpg]\nfilters=autocolor=1;\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        varj(&mut p, "az alapláncos kép betöltése", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.kezelo.szerkeszto.borrow().lanc() == "autocolor=1;"
        })?;
        let elonezet = p
            .kezelo
            .szerkeszto
            .borrow()
            .elonezet()
            .ok_or("nincs szerkesztő-előnézet")?;
        let alap_kep = crate::szerkeszto::render_vagassal(
            &elonezet.kep,
            "autocolor=1;",
            None,
            elonezet.arany,
        )?;
        varj(&mut p, "az eredeti lánc képe", |p| {
            nezo_kep_egyezik(p, &alap_kep)
        })?;
        p.kattint(164.0, 97.0);
        varj_csempekre(&mut p)?;
        let (x, y) = csempe_kozep(2);
        p.kattint(x, y);
        varj(&mut p, "a Holga-panel megnyitása", |p| {
            p.app
                .global::<crate::EffektAllapot>()
                .get_param_panel_nyitva()
        })?;
        let slider_y = 110.0 + 10.0 + 37.0 + 17.0 + 13.5;
        p.huz(175.0, slider_y, 210.0, slider_y);
        let holga_lanc = p
            .kezelo
            .szerkeszto
            .borrow()
            .effekt_piszkozat_lanc()
            .ok_or("nincs Holga-piszkozat")?;
        let piszkozat_kep =
            crate::szerkeszto::render_vagassal(&elonezet.kep, &holga_lanc, None, elonezet.arany)?;
        varj(&mut p, "a Holga-piszkozat képe", |p| {
            nezo_kep_egyezik(p, &piszkozat_kep)
        })?;

        p.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        p.kezelo.utem(&p.app);
        assert!(!p
            .app
            .global::<crate::EffektAllapot>()
            .get_param_panel_nyitva());
        assert_eq!(p.kezelo.szerkeszto.borrow().lanc(), "autocolor=1;");
        assert!(p.app.get_nezo_nyitva());
        varj(&mut p, "az Esc utáni visszaállított kép", |p| {
            nezo_kep_egyezik(p, &alap_kep)
        })?;
        let ini =
            std::fs::read_to_string(album.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
        assert!(ini.contains("filters=autocolor=1;"));
        assert!(!ini.contains(&holga_lanc));
        Ok(())
    })
    .join()
    .map_err(|_| "az Esc-próba pánikolt".to_owned())?
}

#[test]
fn tdd550_a_fokuszpont_a_pontos_helyet_irja_a_lancba() {
    let mut szerkeszto = kepmeretbol_szerkeszto();
    assert!(szerkeszto.effekt_piszkozat_kezdese("radblur", "radblur=1;"));
    let lanc = szerkeszto.effekt_piszkozat_puck(0.123456, 0.654321);
    assert!(
        lanc.as_deref()
            .is_some_and(|lanc| lanc.starts_with("radblur=1,0.123456,0.654321,")),
        "a fókuszpont kerekítve került a láncba: {lanc:?}"
    );
}

#[test]
fn tdd550_felfuggesztett_panelnel_a_fokuszpont_nem_huzhato() -> Result<(), String> {
    let (_hely, album, foto) = foto_minta("550-felfuggesztett-fokuszpont")?;
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        varj(&mut p, "a kép betöltése", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        uj_radblur_panel(&mut p)?;
        let kezdo = kep_pont(&p, 0.5, 0.5)?;
        let cel = kep_pont(&p, 0.3, 0.7)?;
        let lanc = |p: &Proba| p.kezelo.szerkeszto.borrow().effekt_piszkozat_lanc();
        let elotte = lanc(&p);
        assert!(elotte.is_some());

        p.kattint(72.0, 97.0);
        let _ = p.rajzol();
        assert!(p
            .app
            .global::<crate::EffektAllapot>()
            .get_param_panel_felfuggesztve());
        p.huz(kezdo.0, kezdo.1, cel.0, cel.1);
        assert_eq!(
            lanc(&p),
            elotte,
            "a felfüggesztett panel fókuszpontja nem mozdulhat"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a felfüggesztett fókuszpont próbája pánikolt".to_owned())?
}

#[test]
fn tdd550_a_keso_pipettaminta_az_alkalmazas_utan_nyitott_panelre_nem_ervenyes() {
    let mut szerkeszto = kepmeretbol_szerkeszto();
    assert!(szerkeszto.effekt_piszkozat_kezdese("tint", "tint=1;"));
    let keres = szerkeszto.minta_kerese();
    assert!(szerkeszto.effekt_piszkozat_alkalmazasa());
    assert!(szerkeszto.effekt_piszkozat_kezdese("tint", "tint=1;"));
    assert_ne!(
        szerkeszto.minta_generacio(),
        keres,
        "az előző panel mintakérése nem színezheti át az új piszkozatot"
    );
}

#[test]
fn tdd550_a_szinmezobol_valasztott_szin_a_legutobbiak_koze_mentodik() -> Result<(), String> {
    let (hely, album, foto) = foto_minta("550-spektrum-mentes")?;
    let adatmappa = hely.0.join("adat");
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        varj(&mut p, "a kép betöltése", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        let iro = Rc::new(crate::beallitas_tar::BeallitasIro::indit(adatmappa.clone()));
        crate::felulet::nezo_felulet::param_spektrum::bekot(
            &p.app,
            &p.kezelo.allapot,
            &p.kezelo.szerkeszto,
            p.kezelo.szerkeszto_munkas.clone(),
            Some(Rc::clone(&iro)),
        );
        assert!(p
            .kezelo
            .szerkeszto
            .borrow_mut()
            .effekt_piszkozat_kezdese("tint", "tint=1;"));
        p.app
            .global::<crate::EffektAllapot>()
            .invoke_param_spektrum(1, 40.0, 60.0);
        iro.kivar();
        let vart = crate::effekt_szinpaletta::szin_at(40, 60);
        assert_eq!(
            crate::beallitas_tar::beolvas(&adatmappa).szin_mru[0].as_deref(),
            Some(vart.as_str())
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a színmező mentési próbája pánikolt".to_owned())?
}

#[test]
fn tdd550_a_panelgombok_sugoja_es_a_billentyus_leptetes_fulhatara_mukodik() -> Result<(), String> {
    let (_hely, album, foto) = foto_minta("550-sugo-billentyu")?;
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        varj(&mut p, "a kép betöltése", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        p.kattint(164.0, 97.0);
        varj_csempekre(&mut p)?;
        let (x, y) = csempe_kozep(2);
        p.kattint(x, y);
        varj(&mut p, "a Holga-panel megnyitása", |p| {
            p.app
                .global::<crate::EffektAllapot>()
                .get_param_panel_nyitva()
        })?;

        for (x, sugo) in [
            (88.0, "Módosítások alkalmazása"),
            (192.0, "Változások visszavonása"),
        ] {
            p.app.window().dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x, 329.0),
            });
            varj(&mut p, sugo, |p| {
                p.app.global::<crate::EffektAllapot>().get_param_sugo() == sugo
            })?;
        }
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(600.0, 600.0),
        });
        varj(&mut p, "a súgó eltűnése", |p| {
            p.app
                .global::<crate::EffektAllapot>()
                .get_param_sugo()
                .is_empty()
        })?;

        p.app.global::<crate::EffektAllapot>().set_ful(5);
        p.kattint(175.0, 187.5);
        let ertek = |p: &Proba| {
            p.kezelo
                .szerkeszto
                .borrow()
                .effekt_piszkozat_parameterei()
                .first()
                .map_or(0.0, |param| param.szam)
        };
        let elotte = ertek(&p);
        p.app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: "+".into() });
        p.kezelo.utem(&p.app);
        assert_eq!(
            ertek(&p),
            elotte,
            "a hatodik fülön a PicasaPy sem léptet billentyűvel"
        );
        p.app.global::<crate::EffektAllapot>().set_ful(4);
        p.app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: "+".into() });
        p.kezelo.utem(&p.app);
        assert_eq!(
            ertek(&p),
            elotte + 2.0,
            "a + a tartomány két százalékával léptet"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a súgó és a léptetés próbája pánikolt".to_owned())?
}
