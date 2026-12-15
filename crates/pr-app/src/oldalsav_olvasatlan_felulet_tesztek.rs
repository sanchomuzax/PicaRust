//! Az új képek értesítésének és a mappasor kattintásának felületi útja (#499).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize};

use super::mappalista_felulet_tesztek::{rajz, teszt_mappa, TesztGyorstar};
use super::*;
use crate::albumok_olvasas::AlbumForras;
use crate::munkasok::Mappa;
use crate::ures_allapot::tesztek::probaablak;

const MASIK: &str = "/teszt/olvasatlan/masik-mappa";
const CEL: &str = "/teszt/olvasatlan/megse-mappa";

impl Kezelo {
    /// A képernyőkép-mérés olvasatlannak jelöli a mappát, mintha új kép érkezett volna bele.
    pub(crate) fn kepernyokep_olvasatlannak_jelol(&self, app: &AppWindow, mappa: &Path) {
        let kep = mappa.join("uj-kepernyokephez.jpg");
        let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
        oldalsav.uj_kepek_erkeztek(std::slice::from_ref(&kep));
        oldalsav.szinkronizal(app);
    }
}

fn sor(kezelo: &Kezelo, ut: &str) -> Option<(usize, MappaElem)> {
    let modell = kezelo.oldalsav_lista();
    (0..modell.row_count()).find_map(|index| {
        modell
            .row_data(index)
            .filter(|elem| elem.ut.as_str() == ut)
            .map(|elem| (index, elem))
    })
}

fn sor_kotelezo(kezelo: &Kezelo, ut: &str) -> Result<(usize, MappaElem), String> {
    sor(kezelo, ut).ok_or_else(|| format!("hiányzó mappasor: {ut}"))
}

#[test]
fn az_elso_indexeles_olvasatlanna_teszi_a_mappat() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-elso-index")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa_ut = gyoker.join("megse-mappa");
    std::fs::create_dir_all(&mappa_ut).map_err(|hiba| hiba.to_string())?;
    RgbImage::from_pixel(8, 8, Rgb([120, 80, 40]))
        .save_with_format(mappa_ut.join("kep.png"), ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    let mappak: Vec<Mappa> = pr_scan::fa_beolvas(&gyoker);
    let mut albumok = AlbumForras::uj(&gyorstar.0);
    let (_, lista, _) = albumok.olvas(&mappak);

    let (ablak, app) = probaablak()?;
    let mut kezelo = Kezelo::teszt_uj_indulo_nelkul(&app, gyoker, gyorstar.0.clone());
    kezelo.teszt_betolt(&app, mappak)?;
    kezelo.egy_eredmeny(&app, Eredmeny::AlbumAdat(lista, Some(albumok)));

    assert!(
        sor_kotelezo(&kezelo, &mappa_ut.to_string_lossy())?
            .1
            .olvasatlan,
        "az induló indexbe először bekerülő kép mappája nem lett olvasatlannak jelölve"
    );
    let _ = ablak;
    Ok(())
}

#[test]
fn uj_kep_esemenye_felkoverit_es_valodi_kattintas_torol() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-esemeny")?;
    let gyoker = PathBuf::from("/teszt/olvasatlan");
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));

    let mut kezelo = Kezelo::teszt_uj_indulo_nelkul(&app, gyoker, gyorstar.0.clone());
    kezelo.teszt_betolt(
        &app,
        vec![
            teszt_mappa(MASIK, vec![(10, 0)]),
            teszt_mappa(CEL, vec![(10, 0)]),
        ],
    )?;

    assert!(!sor_kotelezo(&kezelo, MASIK)?.1.olvasatlan);
    assert!(!sor_kotelezo(&kezelo, CEL)?.1.olvasatlan);

    let valtozasok = pr_scan::Valtozasok {
        uj_kepek: vec![PathBuf::from(format!("{CEL}/kep-1.jpg"))],
        ..pr_scan::Valtozasok::default()
    };
    kezelo.egy_eredmeny(
        &app,
        Eredmeny::Valtozasok {
            valtozasok,
            mappak: vec![
                teszt_mappa(MASIK, vec![(10, 0)]),
                teszt_mappa(CEL, vec![(10, 0), (20, 1)]),
            ],
        },
    );

    let (cel_index, cel_sor) = sor_kotelezo(&kezelo, CEL)?;
    assert!(
        cel_sor.olvasatlan,
        "az új kép szülőmappája nem lett olvasatlannak jelölve"
    );
    let (_, masik_ertek) = sor_kotelezo(&kezelo, MASIK)?;
    assert!(
        !masik_ertek.olvasatlan,
        "a másik mappa olvasatlan állapota megváltozott"
    );

    let _ = rajz(&ablak);
    let position = LogicalPosition::new(
        60.0,
        app.get_mappafejlec_y() + 33.0 + cel_index as f32 * 22.0,
    );
    let app_ablak = app.window();
    let button = PointerEventButton::Left;
    app_ablak.dispatch_event(WindowEvent::PointerMoved { position });
    app_ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
    let kattintas_hatar = Instant::now() + Duration::from_millis(140);
    while Instant::now() < kattintas_hatar {
        slint::platform::update_timers_and_animations();
        std::thread::sleep(Duration::from_millis(5));
    }
    app_ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
    slint::platform::update_timers_and_animations();

    let hatar = Instant::now() + Duration::from_secs(2);
    while Instant::now() < hatar {
        kezelo.utem(&app);
        let _ = rajz(&ablak);
        if !sor_kotelezo(&kezelo, CEL)?.1.olvasatlan {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }

    assert!(
        !sor_kotelezo(&kezelo, CEL)?.1.olvasatlan,
        "a mappasorra kattintás nem törölte az olvasatlan jelölést"
    );
    let (_, masik_vegso) = sor_kotelezo(&kezelo, MASIK)?;
    assert_eq!(
        masik_ertek.nev, masik_vegso.nev,
        "a másik mappa neve megváltozott"
    );
    assert_eq!(
        masik_ertek.db, masik_vegso.db,
        "a másik mappa képszáma megváltozott"
    );
    assert_eq!(
        masik_ertek.fajta, masik_vegso.fajta,
        "a másik mappa típusa megváltozott"
    );
    assert_eq!(
        masik_ertek.ut, masik_vegso.ut,
        "a másik mappa útvonala megváltozott"
    );
    assert_eq!(
        masik_ertek.olvasatlan, masik_vegso.olvasatlan,
        "a másik mappa jelölése megváltozott"
    );
    Ok(())
}
