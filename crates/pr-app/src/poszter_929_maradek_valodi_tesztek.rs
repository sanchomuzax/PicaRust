//! A #929 maradék pontjai: üres kijelölés, írhatatlan mappa és az eredményablak.

use super::*;
use image::{Rgb, RgbImage};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{LogicalPosition, ModelRc, Rgb8Pixel, SharedString, VecModel};

fn eredmeny_model(sorok: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        sorok
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    ))
}

fn kep(ablak: &slint::platform::software_renderer::MinimalSoftwareWindow) -> RgbImage {
    slint::platform::update_timers_and_animations();
    let meret = ablak.size();
    let mut puffer = vec![Rgb8Pixel::default(); (meret.width * meret.height) as usize];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, meret.width as usize);
    });
    RgbImage::from_fn(meret.width, meret.height, |x, y| {
        let pixel = puffer[(y * meret.width + x) as usize];
        Rgb([pixel.r, pixel.g, pixel.b])
    })
}

#[test]
fn kijeloles_nelkul_a_poszter_menupontra_nem_lehet_kattintani() -> Result<(), String> {
    let mut k = Kornyezet::uj("nincs-kijeloles")?;
    assert!(k.p.kezelo.allapot.borrow().kijelolt_utak().is_empty());
    assert!(
        k.menupont_szurke()?,
        "a Poszter menüpont aktív kijelölés nélkül"
    );
    assert!(
        !k.allapot().get_nyitva(),
        "üres kijelölés megnyitotta a párbeszédet"
    );
    let menu = k.p.app.global::<MenuAllapot>();
    let (panel, sor) = menu
        .get_panelek()
        .iter()
        .enumerate()
        .find_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .position(|tetel| tetel.azonosito == "menuCreatePoster")
                .map(|sor| (panel, sor))
        })
        .ok_or("nincs Poszter menüsor")?;
    let (x, y, szel, mag) =
        k.p.menupontok
            .borrow()
            .iter()
            .find(|(rajzolt_panel, rajzolt_sor, ..)| {
                *rajzolt_panel == panel as i32 && *rajzolt_sor == sor as i32
            })
            .map(|(_, _, x, y, szel, mag)| (*x, *y, *szel, *mag))
            .ok_or("nem rajzolódott ki a szürke Poszter sor")?;
    k.kattint(x + szel / 2.0, y + mag / 2.0);
    assert!(
        !k.allapot().get_nyitva(),
        "a szürke Poszter sorra kattintás párbeszédet nyitott"
    );
    Ok(())
}

#[cfg(unix)]
struct MappaJogok {
    ut: PathBuf,
    eredeti: std::fs::Permissions,
}

#[cfg(unix)]
impl Drop for MappaJogok {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.ut, self.eredeti.clone());
    }
}

#[cfg(unix)]
#[test]
fn nem_irhato_mappa_elfogadasa_hibat_mutat_es_mindent_erintetlenul_hagy() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let mut k = Kornyezet::uj("feluleti-nem-irhato")?;
    let mappa = k.forras.parent().ok_or("nincs forrásmappa")?.to_path_buf();
    let eredeti = std::fs::metadata(&mappa).map_err(hiba)?.permissions();
    let jogok = MappaJogok {
        ut: mappa.clone(),
        eredeti,
    };
    let forras = std::fs::read(&k.forras).map_err(hiba)?;
    std::fs::set_permissions(&mappa, std::fs::Permissions::from_mode(0o555)).map_err(hiba)?;

    k.nyit_menubol()?;
    k.kattint(471.0, 429.0);
    k.var_amig("az írhatatlan mappa hibaablaka", |k| {
        k.allapot().get_eredmeny_nyitva()
    })?;
    assert_eq!(
        k.eredmeny_sorok()[0],
        "A poszterlapokat nem sikerült létrehozni."
    );
    assert!(
        k.eredmeny_sorok()[1].contains("mappa írásvédett"),
        "a hiba nem jutott el az eredményablakig: {:?}",
        k.eredmeny_sorok()
    );
    assert_eq!(std::fs::read(&k.forras).map_err(hiba)?, forras);
    let nevek = std::fs::read_dir(&mappa)
        .map_err(hiba)?
        .map(|bejegyzes| bejegyzes.map(|adat| adat.file_name()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(hiba)?;
    assert_eq!(
        nevek,
        [k.forras.file_name().ok_or("nincs fájlnév")?.to_os_string()]
    );
    drop(jogok);
    Ok(())
}

#[test]
fn a_hosszu_hiba_szovege_tordel_a_picasapy_360_keppontos_szelessegen() -> Result<(), String> {
    let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    ablak.set_size(slint::PhysicalSize::new(1000, 680));
    let allapot = app.global::<PoszterAllapot>();
    allapot.set_eredmeny_nyitva(true);
    let bal = (ablak.size().width - 372) / 2;
    let tintasorok = |kep: &RgbImage| {
        (150..530)
            .filter(|&y| {
                (bal + 6..bal + 366).any(|x| {
                    let pixel = kep.get_pixel(x, y).0;
                    pixel[0] < 80 && pixel[1] < 80 && pixel[2] < 80
                })
            })
            .count()
    };
    allapot.set_eredmeny_sorok(eredmeny_model([
        "A poszterlapokat nem sikerült létrehozni.".to_owned(),
        "Rövid hibaüzenet.".to_owned(),
    ]));
    let rovid = tintasorok(&kep(&ablak));
    let hossz = std::iter::repeat_n("hosszú útvonal több szóközzel", 18)
        .collect::<Vec<_>>()
        .join(" ");
    allapot.set_eredmeny_sorok(eredmeny_model([
        "A poszterlapokat nem sikerült létrehozni.".to_owned(),
        format!("A mappa írásvédett: {hossz}"),
    ]));
    let hossz = tintasorok(&kep(&ablak));
    assert!(
        hossz > rovid + 16,
        "a hosszú üzenet nem tört több sorra, mint a rövid: rövid={rovid}, hosszú={hossz} tintás képsor"
    );
    Ok(())
}

#[test]
fn a_szokoz_nelkuli_utvonal_vege_latszik_es_nem_log_ki_a_keretbol() -> Result<(), String> {
    let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    ablak.set_size(slint::PhysicalSize::new(1000, 680));
    let allapot = app.global::<PoszterAllapot>();
    allapot.set_eredmeny_nyitva(true);
    let utvonal = format!("C:/{}", "x".repeat(160));
    allapot.set_eredmeny_sorok(eredmeny_model([format!("{utvonal}Z9")]));
    let veggel = kep(&ablak);
    allapot.set_eredmeny_sorok(eredmeny_model([format!("{utvonal}QX")]));
    let masik_vege = kep(&ablak);
    let utolso_karakter = (320..680)
        .flat_map(|x| (0..680).map(move |y| (x, y)))
        .filter(|(x, y)| veggel.get_pixel(*x, *y) != masik_vege.get_pixel(*x, *y))
        .count();
    assert!(
        utolso_karakter > 0,
        "a szóköz nélküli útvonal utolsó karakterei nem rajzolódtak ki"
    );

    allapot.set_eredmeny_sorok(eredmeny_model([String::new()]));
    let ures = kep(&ablak);
    let kereten_kivuli = (687..1000)
        .flat_map(|x| (0..680).map(move |y| (x, y)))
        .filter(|(x, y)| ures.get_pixel(*x, *y) != masik_vege.get_pixel(*x, *y))
        .count();
    assert_eq!(
        kereten_kivuli, 0,
        "a hosszú útvonal pixelei a keret jobb szélén kívül is megjelentek"
    );
    Ok(())
}

#[test]
fn alacsony_ablakmagassagnal_a_szovegterulet_nem_lehet_negativ() -> Result<(), String> {
    let ui = include_str!("../ui/poszter.slint");
    assert!(
        ui.contains("height: max(0px, parent.height - 73px);"),
        "a Poszter eredményablak szövegterületének magassága nincs nullával korlátozva"
    );
    let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    ablak.set_size(slint::PhysicalSize::new(1000, 40));
    let allapot = app.global::<PoszterAllapot>();
    allapot.set_eredmeny_sorok(eredmeny_model(["rövid üzenet".to_owned()]));
    allapot.set_eredmeny_nyitva(true);
    assert_eq!(kep(&ablak).dimensions(), (1000, 40));
    Ok(())
}

#[test]
fn a_sok_soros_eredmenynel_az_ok_elerheto_es_a_gorgo_nem_eri_a_racsot() -> Result<(), String> {
    let mut p = Proba::hosszu_mappa()?;
    let allapot = p.app.global::<PoszterAllapot>();
    allapot.set_eredmeny_sorok(eredmeny_model(
        (0..100).map(|sor| format!("A poszterlapok listájának {sor}. eleme")),
    ));
    for magassag in [675, 680, 685] {
        p.ablak.set_size(slint::PhysicalSize::new(1000, magassag));
        allapot.set_eredmeny_nyitva(true);
        p.menut_rajzol();
        p.kezelo.utem(&p.app);

        let gomb_y = magassag - 34;
        let gomb_kep = kep(&p.ablak);
        let gomb = gomb_kep.get_pixel(610, gomb_y).0;
        let panel = gomb_kep.get_pixel(590, gomb_y).0;
        assert!(
            (0..3).all(|csatorna| u16::from(gomb[csatorna]) > u16::from(panel[csatorna]) + 6),
            "az OK gomb kitöltése nem látható {magassag}px magasságnál: gomb={gomb:?}, panel={panel:?}"
        );
        let gorgetes = p.app.get_gorgetes();
        let lista_elotte = gomb_kep.clone();
        p.app.window().dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(500.0, 300.0),
            delta_x: 0.0,
            delta_y: -120.0,
        });
        p.kezelo.utem(&p.app);
        let lista_utana = kep(&p.ablak);
        let lista_elter = (320..680)
            .flat_map(|x| (51..magassag - 42).map(move |y| (x, y)))
            .filter(|(x, y)| lista_elotte.get_pixel(*x, *y) != lista_utana.get_pixel(*x, *y))
            .count();
        assert!(
            lista_elter > 20,
            "a görgő nem mozdította el a lista szövegét {magassag}px magasságnál: {lista_elter} eltérő pixel"
        );
        assert_eq!(p.app.get_gorgetes(), gorgetes, "a görgő átjutott a rácsra");

        let hely = LogicalPosition::new(640.0, gomb_y as f32);
        for esemeny in [
            WindowEvent::PointerMoved { position: hely },
            WindowEvent::PointerPressed {
                position: hely,
                button: PointerEventButton::Left,
            },
            WindowEvent::PointerReleased {
                position: hely,
                button: PointerEventButton::Left,
            },
        ] {
            p.app.window().dispatch_event(esemeny);
        }
        p.kezelo.utem(&p.app);
        assert!(
            !allapot.get_eredmeny_nyitva(),
            "a látható OK gomb nem zárta be az ablakot"
        );
    }
    Ok(())
}
