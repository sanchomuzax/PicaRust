//! A paraméteres effekt előnézeti képkéréseinek időzítési próbái (#550).

use super::*;
use slint::Model;

fn csempek_keszek(p: &Proba) -> bool {
    let csempek = p.app.global::<crate::EffektAllapot>().get_csempek();
    csempek.row_count() == 12
        && csempek.iter().all(|adat| {
            adat.kep.size().width > 0 && (!adat.van_shift || adat.shift_kep.size().width > 0)
        })
}

fn render_meretek(p: &Proba) -> Vec<(u32, u32)> {
    p.kezelo
        .szerkeszto_munkas
        .as_ref()
        .map_or_else(Vec::new, SzerkesztoMunkas::render_meretek)
}

fn kepterulet_meret(p: &Proba, elonezet: &crate::szerkeszto::Elonezet) -> (u32, u32) {
    let ablak = p
        .app
        .window()
        .size()
        .to_logical(p.app.window().scale_factor());
    let (szel, mag) = crate::munkasok::kepterulet::fizikai(
        ablak.width,
        ablak.height,
        p.app.window().scale_factor(),
    );
    elonezet.kepernyo_meret(szel, mag)
}

fn preview_fuggoben(p: &Proba) -> bool {
    p.app
        .global::<crate::EffektAllapot>()
        .get_param_preview_fuggoben()
}

fn feldolgoz(p: &mut Proba) {
    slint::platform::update_timers_and_animations();
    p.kezelo.utem(&p.app);
    let _ = p.rajzol();
}

fn varj(p: &mut Proba, hatarido: Duration, kesz: impl Fn(&Proba) -> bool) -> Result<(), String> {
    let veg = Instant::now() + hatarido;
    while Instant::now() < veg {
        feldolgoz(p);
        if kesz(p) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Err("időtúllépés: nem érkezett meg az előnézeti állapot".to_owned())
}

#[test]
fn tdd550_paramhuzas_60_ms_osszevonja_es_felengedeskor_teljes_meretet_rendel() -> Result<(), String>
{
    let minta = picasapy_referencia_fajl("picasapy-effekt-param/minta.jpg")?;
    let hely = crate::kepernyokep::racs_tesztek::TesztMappa::uj("550-param-idozites")?;
    let album = hely.0.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let foto_ut = album.join("kep.jpg");
    std::fs::copy(minta, &foto_ut).map_err(|hiba| hiba.to_string())?;
    let foto = Foto {
        meret: std::fs::metadata(&foto_ut)
            .map_err(|hiba| hiba.to_string())?
            .len(),
        ut: foto_ut,
        mtime_ns: 1,
    };

    let mut p = Proba::uj(&album, &[foto])?;
    p.kezelo.nyiss_nezot(&p.app, 0);
    varj(&mut p, Duration::from_secs(30), |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })
    .map_err(|hiba| format!("a kép betöltése: {hiba}"))?;
    p.kattint(164.0, 97.0);
    varj(&mut p, Duration::from_secs(30), csempek_keszek)
        .map_err(|hiba| format!("az effektcsempék: {hiba}"))?;
    let panelnyitas_elotti_render_db = render_meretek(&p).len();
    p.kattint(227.0, 165.0);
    varj(&mut p, Duration::from_secs(30), |p| {
        p.app
            .global::<crate::EffektAllapot>()
            .get_param_panel_nyitva()
    })
    .map_err(|hiba| format!("a paraméterpanel: {hiba}"))?;

    let panelnyitas_render_db = render_meretek(&p).len();
    let panelnyitas_varakozas_vege = Instant::now() + Duration::from_millis(180);
    while Instant::now() < panelnyitas_varakozas_vege {
        feldolgoz(&mut p);
        assert_eq!(
            render_meretek(&p).len(),
            panelnyitas_render_db,
            "a panel megnyitása nem indít késleltetett, fölösleges előnézetet"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        panelnyitas_render_db,
        panelnyitas_elotti_render_db + 1,
        "a panel megnyitása pontosan egy előnézeti rendert kér"
    );

    let elonezet = p
        .kezelo
        .szerkeszto
        .borrow()
        .elonezet()
        .ok_or("nincs szerkesztő-előnézet")?;
    let alap_meretek = render_meretek(&p).len();
    let slider_y = 187.5;
    let slider_start = 175.0;
    let slider_middle = 192.5;
    let slider_end = 210.0;
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(slider_start, slider_y),
    });
    p.app.window().dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(slider_start, slider_y),
        button: PointerEventButton::Left,
    });
    assert!(
        preview_fuggoben(&p),
        "a csúszka elindította a 60 ms-os timert"
    );
    assert_eq!(
        render_meretek(&p).len(),
        alap_meretek,
        "az időzítő lejárta előtt nincs renderkérés"
    );

    for (x, leiras) in [
        (slider_middle, "a második húzás újraindította a timert"),
        (slider_end, "a harmadik húzás is újraindította a timert"),
    ] {
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, slider_y),
        });
        assert!(preview_fuggoben(&p), "{leiras}");
        assert_eq!(
            render_meretek(&p).len(),
            alap_meretek,
            "a timer újraindítása nem renderel"
        );
    }

    varj(&mut p, Duration::from_secs(3), |p| !preview_fuggoben(p))
        .map_err(|hiba| format!("a csúszka előnézeti timere nem járt le: {hiba}"))?;
    let meretek = render_meretek(&p);
    assert_eq!(
        meretek.len(),
        alap_meretek + 1,
        "a húzás közbeni rajzolási kérések összevonódnak"
    );
    let (elo_nezeti_szel, elo_nezeti_mag) = *meretek.last().ok_or("nincs előnézeti render")?;
    assert_eq!(
        (elo_nezeti_szel, elo_nezeti_mag),
        kepterulet_meret(&p, &elonezet),
        "húzás közben a képterület méretű előnézet készül"
    );

    p.app.window().dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(slider_end, slider_y),
        button: PointerEventButton::Left,
    });
    p.kezelo.utem(&p.app);
    let meretek = render_meretek(&p);
    assert_eq!(
        meretek.len(),
        alap_meretek + 2,
        "felengedéskor egy teljes minőségű render indul"
    );
    assert_eq!(
        meretek.last(),
        Some(&(elonezet.kep.width(), elonezet.kep.height()))
    );
    Ok(())
}

#[test]
fn param_elonezet_kettes_scale_factor_mellett_a_fizikai_kepteruletre_renderel() -> Result<(), String>
{
    // A paraméteres előnézet tényleges útja (csúszkahúzás, timer,
    // renderkérés) 2-es méretaránynál: a render a fizikai képterületre
    // készül, nem a logikai méretre (#627).
    let minta = picasapy_referencia_fajl("picasapy-effekt-param/minta.jpg")?;
    let hely = crate::kepernyokep::racs_tesztek::TesztMappa::uj("627-param-scale")?;
    let album = hely.0.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let foto_ut = album.join("kep.jpg");
    std::fs::copy(minta, &foto_ut).map_err(|hiba| hiba.to_string())?;
    let foto = Foto {
        meret: std::fs::metadata(&foto_ut)
            .map_err(|hiba| hiba.to_string())?
            .len(),
        ut: foto_ut,
        mtime_ns: 1,
    };

    let mut p = Proba::uj(&album, &[foto])?;
    p.kezelo.nyiss_nezot(&p.app, 0);
    varj(&mut p, Duration::from_secs(30), |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })
    .map_err(|hiba| format!("a kép betöltése: {hiba}"))?;
    p.kattint(164.0, 97.0);
    varj(&mut p, Duration::from_secs(30), csempek_keszek)
        .map_err(|hiba| format!("az effektcsempék: {hiba}"))?;
    p.kattint(227.0, 165.0);
    varj(&mut p, Duration::from_secs(30), |p| {
        p.app
            .global::<crate::EffektAllapot>()
            .get_param_panel_nyitva()
    })
    .map_err(|hiba| format!("a paraméterpanel: {hiba}"))?;

    // 2-es méretarány, a logikai ablakméret változatlan (1000x680)
    p.app
        .window()
        .dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 2.0 });
    p.ablak.set_size(PhysicalSize::new(2000, 1360));
    feldolgoz(&mut p);
    assert_eq!(p.app.window().scale_factor(), 2.0);

    let elonezet = p
        .kezelo
        .szerkeszto
        .borrow()
        .elonezet()
        .ok_or("nincs szerkesztő-előnézet")?;
    let alap_meretek = render_meretek(&p).len();
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(175.0, 187.5),
    });
    p.app.window().dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(175.0, 187.5),
        button: PointerEventButton::Left,
    });
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(210.0, 187.5),
    });
    varj(&mut p, Duration::from_secs(3), |p| !preview_fuggoben(p))
        .map_err(|hiba| format!("a csúszka előnézeti timere nem járt le: {hiba}"))?;
    let meretek = render_meretek(&p);
    assert_eq!(meretek.len(), alap_meretek + 1);
    // a fizikai képterület 1000x680 logikai ablaknál 2-es aránnyal
    // (1000-308)*2 x (680-224)*2 = 1384x912; a 640x480-as forrás ebbe
    // teljes méretben fér, logikai méretnél csak 608x456 lenne
    assert_eq!(
        meretek.last(),
        Some(&kepterulet_meret(&p, &elonezet)),
        "az előnézet a fizikai képterületre renderel"
    );
    assert_eq!(meretek.last(), Some(&(640, 480)));
    p.app.window().dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(210.0, 187.5),
        button: PointerEventButton::Left,
    });
    Ok(())
}
