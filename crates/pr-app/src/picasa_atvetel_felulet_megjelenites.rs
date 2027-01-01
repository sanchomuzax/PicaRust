//! A Picasa-párbeszéd tulajdonságainak frissítése a modell állapotából.

use slint::{ModelRc, SharedString, VecModel};

use crate::picasa_atvetel::{AdatImportAllapot, JavasoltMappa, KeresesiMod, PicasaAtvetel};
use crate::{AppWindow, PicasaMappaAjanlat};

use super::uzenetek::hiba_szovege_tordelve;
use super::Allapot;

pub(crate) fn kepernyokep_dialogus_minta(app: &AppWindow, nev: &str) -> bool {
    match nev {
        "picasa-offer" => {
            app.set_picasa_dialog_mode("ajanlat".into());
            app.set_picasa_feedback(SharedString::default());
            app.set_picasa_discovery_status(
                "Megtaláltuk a korábbi Picasa-telepítésedet. Ezeket a mappákat figyelte - átvegyük?"
                    .into(),
            );
            app.set_picasa_discovery_searching(false);
            javaslatokat_frissit(
                app,
                &[
                    JavasoltMappa {
                        utvonal: "/minta/fotok".to_string(),
                        kijelolve: true,
                    },
                    JavasoltMappa {
                        utvonal: "/minta/nem-letezik".to_string(),
                        kijelolve: true,
                    },
                ],
            );
            app.set_picasa_dialog_open(true);
            true
        }
        "picasa-data" => {
            let mut adat = AdatImportAllapot::default();
            adat.megnyitas(Some("/minta/Google/Picasa2/db3"));
            app.set_picasa_dialog_mode("adat".into());
            app.set_picasa_data_title("Import a Picasából".into());
            app.set_picasa_source_folder(adat.forras_mezo.clone().into());
            adatimport_feluletet_frissit(app, &adat);
            app.set_picasa_dialog_open(true);
            true
        }
        _ => false,
    }
}

pub(super) fn javaslatokat_frissit(app: &AppWindow, javaslatok: &[JavasoltMappa]) {
    let elemek = javaslatok
        .iter()
        .map(|mappa| PicasaMappaAjanlat {
            utvonal: mappa.utvonal.clone().into(),
            kijelolve: mappa.kijelolve,
        })
        .collect::<Vec<_>>();
    app.set_picasa_javaslatok(ModelRc::new(VecModel::from(elemek)));
}

pub(super) fn adatimport_feluletet_frissit(app: &AppWindow, allapot: &AdatImportAllapot) {
    let cimsor = allapot.statusz().cimsor_szovege();
    let gombok = allapot.gombok();
    // a címsor tiszta szöveg, a sorokra törhető alak csak megjelenítésre szolgál (#1206)
    app.set_picasa_import_headline_tordelt(hiba_szovege_tordelve(&cimsor).into());
    app.set_picasa_import_headline(cimsor.into());
    app.set_picasa_import_result(allapot.eredmeny_szoveg().into());
    app.set_picasa_import_video_dates(if allapot.videodatum_latszik() {
        format!("{} videó dátuma átvéve a Picasából.", allapot.videodatum).into()
    } else {
        SharedString::default()
    });
    app.set_picasa_import_video_errors(if allapot.videodatum_hiba_latszik() {
        format!(
            "{} videó dátumát nem sikerült átvenni; próbáld meg később újra.",
            allapot.videodatum_hiba
        )
        .into()
    } else {
        SharedString::default()
    });
    app.set_picasa_import_skipped(if allapot.kihagyott_latszik() {
        format!(
            "{} fotóhoz nem nyúltunk hozzá, mert azoknál már volt adat.",
            allapot.kihagyott
        )
        .into()
    } else {
        SharedString::default()
    });
    app.set_picasa_import_result_visible(allapot.eredmeny_latszik());
    app.set_picasa_import_running(allapot.futasban);
    app.set_picasa_import_close_label(
        if gombok.bezaras_felirat == "Close" {
            "Bezárás"
        } else {
            "OK"
        }
        .into(),
    );
}

pub(super) fn frissit_felderitesi_felulet(app: &AppWindow, allapot: &Allapot) {
    let statusz = PicasaAtvetel::statusz_muvelettel(
        KeresesiMod::Interaktiv,
        allapot.keres_fut,
        allapot.kereses_befejezodott,
        allapot.keresesi_hiba.as_deref().map(|hiba| ("Hiba", hiba)),
        allapot.javaslatok.len(),
    );
    let felirat = match statusz {
        crate::picasa_atvetel::FelderitesiStatusz::Ures => String::new(),
        crate::picasa_atvetel::FelderitesiStatusz::Kereses => {
            "Korábbi Picasa-telepítés keresése…".to_string()
        }
        crate::picasa_atvetel::FelderitesiStatusz::JavasoltMappak => {
            "Megtaláltuk a korábbi Picasa-telepítésedet. Ezeket a mappákat figyelte - átvegyük?"
                .to_string()
        }
        crate::picasa_atvetel::FelderitesiStatusz::KeziTallozastJavasol => {
            "Nem találtunk korábbi Picasa-telepítést automatikusan. A mappáját kézzel is kitallózhatod."
                .to_string()
        }
        crate::picasa_atvetel::FelderitesiStatusz::Hiba(hiba) => {
            let reszlet = hiba.strip_prefix("The search failed: ").unwrap_or(&hiba);
            format!("A keresés nem sikerült: {reszlet}")
        }
    };
    app.set_picasa_discovery_status(felirat.into());
    app.set_picasa_discovery_searching(allapot.keres_fut);
}
