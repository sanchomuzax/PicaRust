//! A néző induló és fájltípushoz kapcsolódó felületi beállításai.

use std::sync::mpsc::Sender;

use slint::ComponentHandle;

use crate::munkasok::{Eredmeny, Foto, InduloBeallitas};
use crate::felulet_generalt::BalFiokAllapot;
use crate::{AppWindow, KepalairasAllapot};

/// Háttérszálon beolvassa a Vágás panel egyéni képarányait a beállításfájlból.
pub(crate) fn egyeni_aranyok_betoltese(gyorstar: std::path::PathBuf, ki: Sender<Eredmeny>) {
    super::vagas_arany_felulet::betoltes_inditasa(gyorstar, ki);
}

pub(crate) fn foto_video_e(foto: &Foto) -> bool {
    pr_scan::fajltipusok::media_fajta(&foto.ut) == Some(pr_scan::fajltipusok::Fajta::Video)
}

pub(crate) fn enter_beallitas_alkalmazasa(app: &AppWindow, indulo: &InduloBeallitas) {
    let egy_kattintasos_kilepes = indulo
        .tarolt
        .single_click_exit
        .as_deref()
        .is_some_and(|ertek| ertek.eq_ignore_ascii_case("true") || ertek == "1");
    app.set_nezo_egy_kattintas_kilepes(egy_kattintasos_kilepes);
    // ismeretlen rendszerértéknél a felület alapértéke marad
    if let Some(ms) = indulo.dupla_kattintas_ms {
        app.set_nezo_dupla_kattintas_ido(ms);
    }
    if let Some(kepepont) = indulo.dupla_kattintas_tavolsag {
        app.set_nezo_dupla_kattintas_tavolsag(kepepont as f32);
    }
    let sav_rejtve = indulo
        .tarolt
        .caption_visible
        .as_deref()
        .is_some_and(|ertek| ertek.eq_ignore_ascii_case("false") || ertek == "0");
    app.global::<KepalairasAllapot>()
        .set_sav_latszik(!sav_rejtve);
    // a bal fiók megőrzött állapota (#1001): mentés nélkül és átmenet
    // nélkül áll be akkor is, ha a szélesség már megvolt; az
    // átmenetet az átmeneti idő letelte után kapcsoljuk vissza
    let fiok_zarva = indulo
        .tarolt
        .bal_fiok_nyitva
        .as_deref()
        .is_some_and(|ertek| ertek.eq_ignore_ascii_case("false") || ertek == "0");
    let fiok = app.global::<BalFiokAllapot>();
    fiok.set_atmenet_nelkul(true);
    fiok.set_nyitva(!fiok_zarva);
    let gyenge = app.as_weak();
    let idozito = slint::Timer::default();
    idozito.start(
        slint::TimerMode::SingleShot,
        std::time::Duration::from_millis(300),
        move || {
            if let Some(app) = gyenge.upgrade() {
                app.global::<BalFiokAllapot>().set_atmenet_nelkul(false);
            }
        },
    );
    ATMENTET_IDOZITO.with(|tarolt| *tarolt.borrow_mut() = Some(idozito));
}

thread_local! {
    /// Az induló fiók átmenetét visszakapcsoló időzítő élettartama.
    static ATMENTET_IDOZITO: std::cell::RefCell<Option<slint::Timer>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn indulaskor_a_nezo_a_rendszer_dupla_kattintasi_idejet_kapja_874() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        assert_eq!(app.get_nezo_dupla_kattintas_ido(), 400, "alapérték");
        assert_eq!(app.get_nezo_dupla_kattintas_tavolsag(), 5.0, "alapérték");
        let indulo = InduloBeallitas {
            dupla_kattintas_ms: Some(830),
            dupla_kattintas_tavolsag: Some(12),
            ..InduloBeallitas::default()
        };
        enter_beallitas_alkalmazasa(&app, &indulo);
        assert_eq!(app.get_nezo_dupla_kattintas_ido(), 830);
        assert_eq!(app.get_nezo_dupla_kattintas_tavolsag(), 12.0);
        enter_beallitas_alkalmazasa(&app, &InduloBeallitas::default());
        assert_eq!(
            app.get_nezo_dupla_kattintas_ido(),
            830,
            "ismeretlen rendszerérték nem írhat felül"
        );
        assert_eq!(
            app.get_nezo_dupla_kattintas_tavolsag(),
            12.0,
            "nem írhat felül"
        );
        Ok(())
    }

    #[test]
    fn tarolt_hamis_ertekkel_a_bal_fiok_zartan_indul_animacio_nelkul_1001() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let indulo = InduloBeallitas {
            tarolt: crate::beallitas_tar::TaroltMappalistaAdat {
                bal_fiok_nyitva: Some("false".to_owned()),
                ..crate::beallitas_tar::TaroltMappalistaAdat::default()
            },
            ..InduloBeallitas::default()
        };
        // a szélesség már megvan nyitott fiókkal, mint induláskor
        assert_eq!(app.get_fiok_szel(), 280.0, "a fiók nem nyitva indul");
        enter_beallitas_alkalmazasa(&app, &indulo);
        assert!(
            !app.global::<BalFiokAllapot>().get_nyitva(),
            "tárolt hamis értékkel a bal fiók nyitva indult"
        );
        // időbeli minták az átmeneti idő alatt és után: a szélesség végig
        // a zárt érték, a panel nem csúszik be
        for minta in 0..8 {
            assert_eq!(
                app.get_fiok_szel(),
                1.0,
                "a fiók mozgással zárult induláskor, {minta}. minta"
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
            slint::platform::update_timers_and_animations();
        }
        // az átmenet visszakapcsolt: a következő kapcsolás már csúszik
        assert!(
            !app.global::<BalFiokAllapot>().get_atmenet_nelkul(),
            "az átmenet nem kapcsolt vissza indulás után"
        );
        app.global::<BalFiokAllapot>().set_nyitva(true);
        std::thread::sleep(std::time::Duration::from_millis(60));
        slint::platform::update_timers_and_animations();
        let koztes = app.get_fiok_szel();
        assert!(
            koztes > 1.0 && koztes < 280.0,
            "a kapcsolás nem csúszott átmenettel: {koztes}"
        );
        Ok(())
    }
}
