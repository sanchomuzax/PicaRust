//! A helyadat-szűrő indulási és albumállapot-próbái (#974).

use std::path::PathBuf;
use std::sync::mpsc;

use slint::ComponentHandle;
use slint::{PhysicalSize, Rgb8Pixel};

use crate::felulet::mappalista_felulet_tesztek::TesztGyorstar;
use crate::felulet::Kezelo;
use crate::felulet_generalt::KeresoAllapot;
use crate::mappalista_nezet::RendszerMappak;
use crate::munkasok::KeresoKeres;
use crate::ures_allapot::tesztek::probaablak;

#[test]
fn indulas_mappavaltozas_nelkul_helyadatokat_ker() -> Result<(), String> {
    let mappa = TesztGyorstar::uj("helyadat-indulas-974")?;
    let gyorstar = mappa.0.join("gyorstar");
    let (_ablak, app) = probaablak()?;
    let kezelo = Kezelo::teszt_uj(
        &app,
        PathBuf::from("/teszt/keptar"),
        gyorstar.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );
    let (kuldo, keresek) = mpsc::channel();
    kezelo.kereses.borrow_mut().kereso = Some(kuldo);
    kezelo.kereses.borrow_mut().indulas_befejezodott();
    assert!(
        matches!(keresek.try_recv(), Ok(KeresoKeres::HelyadatAdatok)),
        "induláskor mappaváltozás nélkül is érkezzen helyadat-lekérés"
    );
    Ok(())
}

#[test]
fn albumban_helyadat_nelkul_is_engedelyezett_a_szuro() -> Result<(), String> {
    let mappa = TesztGyorstar::uj("helyadat-album-974")?;
    let (_ablak, app) = probaablak()?;
    let kezelo = Kezelo::teszt_uj(
        &app,
        PathBuf::from("/teszt/keptar"),
        mappa.0.join("gyorstar"),
        RendszerMappak::default(),
        Vec::new(),
    );
    app.set_aktiv_album("teszt-album".into());

    kezelo.kereses.borrow().helyadat_gombot_frissit(&app);
    assert!(
        app.global::<KeresoAllapot>().get_helyadat_engedelyezett(),
        "album-nézetben a PicasaPy szerint a szűrő engedélyezett"
    );
    Ok(())
}

#[test]
fn a_szurozona_675_pxnel_latszik_harom_ablakmagassagon() -> Result<(), String> {
    let mappa = TesztGyorstar::uj("helyadat-szelesseg-974")?;
    let (ablak, app) = probaablak()?;
    let _kezelo = Kezelo::teszt_uj(
        &app,
        PathBuf::from("/teszt/keptar"),
        mappa.0.join("gyorstar"),
        RendszerMappak::default(),
        Vec::new(),
    );
    app.global::<KeresoAllapot>().set_helyadat_van(true);

    for magas in [675, 680, 685] {
        for (szeles, latszik) in [(674, false), (675, true)] {
            ablak.set_size(PhysicalSize::new(szeles, magas));
            slint::platform::update_timers_and_animations();
            let mut pixelek = vec![Rgb8Pixel::default(); szeles as usize * magas as usize];
            ablak.request_redraw();
            ablak.draw_if_needed(|rajzolo| {
                rajzolo.render(&mut pixelek, szeles as usize);
            });
            let piros_pontok = (35..magas.min(60))
                .flat_map(|y| (415..szeles.min(445)).map(move |x| (x, y)))
                .filter(|(x, y)| {
                    let pont = pixelek[*y as usize * szeles as usize + *x as usize];
                    u16::from(pont.r) > u16::from(pont.g) + 60
                        && u16::from(pont.r) > u16::from(pont.b) + 60
                })
                .collect::<Vec<_>>();
            let van_piros_tu = !piros_pontok.is_empty();
            assert_eq!(
                van_piros_tu, latszik,
                "a piros tű megjelenése {szeles}x{magas} méretnél; tényleges ablakméret={:?}, piros képpontok={:?}",
                app.window().size(),
                piros_pontok
            );
        }
    }
    Ok(())
}
