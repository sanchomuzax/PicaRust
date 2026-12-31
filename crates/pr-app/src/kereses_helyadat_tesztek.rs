use std::time::Instant;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};

use super::super::mappalista_felulet_tesztek::{rajz, TesztGyorstar};
use super::*;
use crate::mappalista_nezet::RendszerMappak;
use crate::ures_allapot::tesztek::probaablak;

// Az 1000 képpontos próbaablakban a helyadat-gomb közepe, a csillag gombja után
// három gombhellyel jobbra.
const HELYADAT: (f32, f32) = (484.0, 46.5);

fn lathato(app: &AppWindow, kezelo: &Kezelo) -> Vec<String> {
    let sorok = app.get_sorok();
    let azonositok = (0..sorok.row_count())
        .filter_map(|sor| sorok.row_data(sor))
        .flat_map(|sor| {
            (0..sor.cellak.row_count())
                .filter_map(move |cella| sor.cellak.row_data(cella))
                .map(|cella| cella.id)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let allapot = kezelo.allapot.borrow();
    azonositok
        .into_iter()
        .filter_map(|id| allapot.fotok.get(usize::try_from(id).ok()?))
        .filter_map(|foto| foto.ut.file_name())
        .map(|nev| nev.to_string_lossy().into_owned())
        .collect()
}

fn var(app: &AppWindow, kezelo: &mut Kezelo, vart: &[&str]) -> Result<(), String> {
    let veg = Instant::now() + Duration::from_secs(15);
    loop {
        kezelo.utem(app);
        if lathato(app, kezelo) == vart {
            return Ok(());
        }
        if Instant::now() > veg {
            return Err(format!(
                "a rács nem ezt mutatja: {vart:?}, hanem ezt: {:?}",
                lathato(app, kezelo)
            ));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_helyadat_gomb_csak_az_ervenyes_hellyel_rendelkezo_kepet_mutatja() -> Result<(), String> {
    let mappa = TesztGyorstar::uj("helyadat-974")?;
    let keptar = mappa.0.join("keptar");
    let gyorstar = mappa.0.join("gyorstar");
    let nyaralas = keptar.join("nyaralas");
    std::fs::create_dir_all(&nyaralas).map_err(|hiba| hiba.to_string())?;
    for nev in ["hegy.png", "kutya.png", "tenger.png"] {
        image::RgbImage::from_pixel(48, 36, image::Rgb([40, 90, 160]))
            .save_with_format(nyaralas.join(nev), image::ImageFormat::Png)
            .map_err(|hiba| hiba.to_string())?;
    }
    // Csak a hegy képe kap érvényes helyet, a kutya helye érvénytelen.
    std::fs::write(
        nyaralas.join(".picasa.ini"),
        "[hegy.png]\r\ngeotag=47.497912,19.040235\r\n[kutya.png]\r\ngeotag=rossz\r\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    let (ablak, app) = probaablak()?;
    let mut kezelo = Kezelo::teszt_uj(
        &app,
        keptar.clone(),
        gyorstar.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );
    kezelo.inditsd_a_keresot(&app, &gyorstar);
    munkasok::indit_indulo_beolvasas_nezetre(
        keptar,
        gyorstar.clone(),
        gyorstar.join("arcok.tsv"),
        kezelo.eredmeny_kuldo().clone(),
    );
    kezelo.varj_indulora(&app, Duration::from_secs(15))?;
    kezelo.utem(&app);
    rajz(&ablak);
    var(&app, &mut kezelo, &["hegy.png", "kutya.png", "tenger.png"])?;

    let kattint = |app: &AppWindow| {
        let position = LogicalPosition::new(HELYADAT.0, HELYADAT.1);
        let button = PointerEventButton::Left;
        let ablak = app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
    };

    // a gomb csak a helyadatos képek megérkezése után él (#974)
    let veg = Instant::now() + Duration::from_secs(15);
    while !app.global::<KeresoAllapot>().get_helyadat_engedelyezett() {
        kezelo.utem(&app);
        assert!(Instant::now() <= veg, "a helyadat-gomb nem engedélyezett");
        std::thread::sleep(Duration::from_millis(5));
    }
    kattint(&app);
    var(&app, &mut kezelo, &["hegy.png"])?;
    let felulet = app.global::<KeresoAllapot>();
    assert!(felulet.get_helyadat_aktiv(), "a gomb bekapcsolva látszik");
    assert!(
        kezelo.oldalsav_kezelo.borrow().fokusz_tiltott(&app),
        "bekapcsolt helyadat-szűrőnél a rács fókusza nem mozgatja a mappalistát"
    );
    assert_eq!(
        felulet.get_opciok_szoveg().as_str(),
        "1 találat: geocímkével ellátva"
    );

    kattint(&app);
    var(&app, &mut kezelo, &["hegy.png", "kutya.png", "tenger.png"])?;
    assert!(
        !app.global::<KeresoAllapot>().get_helyadat_aktiv(),
        "a második lenyomás kikapcsolja a szűrőt"
    );
    // A rejtettképek-kapcsoló után a már látható helyadatos kép eltűnik (#974).
    kezelo.racs_rejtett_adatai(
        &app,
        HashSet::from([nyaralas.join("hegy.png")]),
        HashSet::new(),
    );
    assert!(!app.global::<KeresoAllapot>().get_helyadat_van());
    assert!(!app.global::<KeresoAllapot>().get_helyadat_engedelyezett());
    kattint(&app);
    kezelo.utem(&app);
    assert!(!app.global::<KeresoAllapot>().get_helyadat_aktiv());
    assert_eq!(lathato(&app, &kezelo), ["kutya.png", "tenger.png"]);
    Ok(())
}
