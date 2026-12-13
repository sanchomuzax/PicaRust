//! A Nézet ▸ Rejtett képek kapcsolója, jelszókapuja és tartós beállítása.

use std::thread;

use crate::beallitas_tar::KULCS_REJTETT_KEPEK;
use crate::gyujtemeny_jelszo::{
    GyujtemenyAllapot, JelszoParbeszed, Lenyomat, Mezo, Valasz, SO_HOSSZ,
};
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::Eredmeny;
use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::AppWindow;
use slint::ComponentHandle;

use super::Kezelo;

pub(super) fn indulo_beallitas(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    (latszik, lenyomat): (Option<String>, Option<String>),
) {
    let tarolt = latszik.as_deref().is_some_and(igaz);
    let mut jelszo = kezelo.rejtett_jelszo.borrow_mut();
    if !jelszo.van_jelszo() {
        *jelszo = GyujtemenyAllapot {
            lenyomat: lenyomat
                .as_deref()
                .map(Lenyomat::tarolt)
                .unwrap_or_default(),
            ..GyujtemenyAllapot::default()
        };
    }
    let zarolt = jelszo.jelszo_kell();
    drop(jelszo);
    kezelo.rejtett_tarolt = tarolt && !zarolt;
    megjelenit(kezelo, app, kezelo.rejtett_tarolt);
}

pub(super) fn kapcsolo(kezelo: &mut Kezelo, app: &AppWindow) {
    let felulet = app.global::<RejtettJelszoAllapot>();
    if felulet.get_rejtettek_latszanak() {
        kezelo.rejtett_tarolt = false;
        mentes(kezelo, false);
        megjelenit(kezelo, app, false);
        rejtett_mappakat_ujraolvas(kezelo);
        return;
    }

    let jelszo = kezelo.rejtett_jelszo.borrow().clone();
    if JelszoParbeszed::kapu(jelszo).is_some() {
        felulet.set_jelszo(Default::default());
        felulet.set_folyamatban(false);
        felulet.set_nyitva(true);
        return;
    }
    kezelo.rejtett_tarolt = true;
    mentes(kezelo, true);
    megjelenit(kezelo, app, true);
    rejtett_mappakat_ujraolvas(kezelo);
}

pub(super) fn jelszo_bekuldese(kezelo: &mut Kezelo, app: &AppWindow, jelszo: &str) {
    let Some(parbeszed) = JelszoParbeszed::kapu(kezelo.rejtett_jelszo.borrow().clone()) else {
        kezelo.rejtett_tarolt = true;
        mentes(kezelo, true);
        megjelenit(kezelo, app, true);
        app.global::<RejtettJelszoAllapot>().set_nyitva(false);
        return;
    };
    let parbeszed = parbeszed.with_mezo(Mezo::Jelenlegi, jelszo);
    app.global::<RejtettJelszoAllapot>().set_folyamatban(true);
    let ki = kezelo.eredmeny_kuldo().clone();
    thread::spawn(move || {
        let valasz = parbeszed.bekuldes(&[0; SO_HOSSZ]);
        let _ = ki.send(Eredmeny::RejtettJelszoEredmeny(valasz));
    });
}

pub(super) fn jelszo_valasz(kezelo: &mut Kezelo, app: &AppWindow, valasz: Valasz) {
    let felulet = app.global::<RejtettJelszoAllapot>();
    felulet.set_folyamatban(false);
    match valasz {
        Valasz::Nyitva(_) => felulet.set_jelszo(Default::default()),
        Valasz::Lezarva(lezaras) => {
            let allapot = kezelo.rejtett_jelszo.borrow().alkalmaz(&lezaras);
            *kezelo.rejtett_jelszo.borrow_mut() = allapot;
            if let Some(latszik) = lezaras.rejtett_kapcsolo {
                kezelo.rejtett_tarolt = latszik;
                mentes(kezelo, latszik);
                megjelenit(kezelo, app, latszik);
                rejtett_mappakat_ujraolvas(kezelo);
            }
            felulet.set_jelszo(Default::default());
            felulet.set_nyitva(false);
        }
    }
}

pub(super) fn megse(app: &AppWindow) {
    let felulet = app.global::<RejtettJelszoAllapot>();
    if felulet.get_folyamatban() {
        return;
    }
    felulet.set_jelszo(Default::default());
    felulet.set_nyitva(false);
}

pub(super) fn zarj_importalt_jelszoval(kezelo: &mut Kezelo, app: &AppWindow) {
    if kezelo.rejtett_tarolt && kezelo.rejtett_jelszo.borrow().jelszo_kell() {
        kezelo.rejtett_tarolt = false;
        mentes(kezelo, false);
        megjelenit(kezelo, app, false);
        rejtett_mappakat_ujraolvas(kezelo);
    }
}

fn rejtett_mappakat_ujraolvas(kezelo: &Kezelo) {
    let Some(gyorstar) = kezelo.gyorstar.clone() else {
        return;
    };
    crate::munkasok::indit_rejtett_mappak_ujraolvasast(
        gyorstar,
        kezelo.eredmeny_kuldo().clone(),
    );
}

fn megjelenit(kezelo: &mut Kezelo, app: &AppWindow, latszik: bool) {
    app.global::<RejtettJelszoAllapot>()
        .set_rejtettek_latszanak(latszik);
    kezelo.allapot.borrow_mut().rejtettek_latszanak(latszik);
    kezelo.modell.ujraepit();
    kezelo.kijeloles_frissites(app);
    let album_nezet = {
        let mut oldalsav = kezelo.oldalsav_kezelo.borrow_mut();
        oldalsav.rejtettek_latszanak(app, latszik);
        oldalsav.albumok.nezet()
    };
    if let Some(nezet) = album_nezet {
        kezelo.album_nezetet_frissit(app, &nezet);
    }
}

fn mentes(kezelo: &Kezelo, latszik: bool) {
    if let Some(iro) = kezelo.oldalsav_kezelo.borrow().iro.as_ref() {
        iro.ment(vec![(
            KULCS_REJTETT_KEPEK,
            TaroltErtek::Logikai(latszik),
        )]);
    }
}

fn igaz(ertek: &str) -> bool {
    matches!(ertek.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes")
}

