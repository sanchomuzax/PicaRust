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
    let sav_rejtve = indulo
        .tarolt
        .caption_visible
        .as_deref()
        .is_some_and(|ertek| ertek.eq_ignore_ascii_case("false") || ertek == "0");
    app.global::<KepalairasAllapot>()
        .set_sav_latszik(!sav_rejtve);
}
