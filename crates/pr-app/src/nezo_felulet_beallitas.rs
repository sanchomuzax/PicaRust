//! A néző induló és fájltípushoz kapcsolódó felületi beállításai.

use std::sync::mpsc::Sender;

use slint::ComponentHandle;

use crate::munkasok::{Eredmeny, Foto, InduloBeallitas};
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
    if let Some(px) = indulo.dupla_kattintas_tavolsag_px {
        app.set_nezo_dupla_kattintas_tavolsag(px as f32);
    }
    let sav_rejtve = indulo
        .tarolt
        .caption_visible
        .as_deref()
        .is_some_and(|ertek| ertek.eq_ignore_ascii_case("false") || ertek == "0");
    app.global::<KepalairasAllapot>()
        .set_sav_latszik(!sav_rejtve);
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn indulaskor_a_nezo_a_rendszer_dupla_kattintasi_idejet_kapja_874() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        assert_eq!(app.get_nezo_dupla_kattintas_ido(), 400, "alapérték");
        assert_eq!(
            app.get_nezo_dupla_kattintas_tavolsag(),
            5.0,
            "távolság alapérték"
        );
        let indulo = InduloBeallitas {
            dupla_kattintas_ms: Some(830),
            dupla_kattintas_tavolsag_px: Some(9),
            ..InduloBeallitas::default()
        };
        enter_beallitas_alkalmazasa(&app, &indulo);
        assert_eq!(app.get_nezo_dupla_kattintas_ido(), 830);
        assert_eq!(app.get_nezo_dupla_kattintas_tavolsag(), 9.0);
        enter_beallitas_alkalmazasa(&app, &InduloBeallitas::default());
        assert_eq!(
            app.get_nezo_dupla_kattintas_ido(),
            830,
            "ismeretlen rendszerérték nem írhat felül"
        );
        assert_eq!(
            app.get_nezo_dupla_kattintas_tavolsag(),
            9.0,
            "ismeretlen távolság nem írhat felül"
        );
        Ok(())
    }
}
