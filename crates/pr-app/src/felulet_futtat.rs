//! A főablak és a munkaszálak elindítása.

#[path = "geocimke_torles_felulet.rs"]
mod geocimke_torles_felulet;

use slint::ComponentHandle;
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use crate::elso_inditas::Kornyezet;
use crate::feladat::Sorban;
use crate::felulet::{self, FeluletiEsemeny, Kezelo};
use crate::munkasok::{self, ArcSzamlalo};
use crate::picasa_atvetel::{KeresesiKornyezet, UtvonalLekepzes};
use crate::{beallitas::Beallitas, beallitas_tar::BeallitasIro, AppWindow};

/// A gépből jövő bemenetek: a próba hamisítottat ad.
pub(crate) struct Gep {
    pub(crate) indulasi: Box<dyn FnOnce() -> Kornyezet + Send>,
    pub(crate) picasa: (KeresesiKornyezet, UtvonalLekepzes),
}

impl Gep {
    fn eles() -> Self {
        Self {
            indulasi: Box::new(Kornyezet::rendszer),
            picasa: (
                crate::picasa_atvetel_felulet::keresesi_kornyezet(),
                UtvonalLekepzes::Alapertelmezett,
            ),
        }
    }
}

pub(crate) fn futtat(beallitas: &Beallitas) -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;
    crate::ablak_ikon::bekot(&app);
    indulas(&app, beallitas, Gep::eles(), || {
        app.run()
            .inspect(|()| app.global::<crate::KepalairasAllapot>().invoke_lezaras())
    })
}

/// Az ablak bekötése és az eseményhurok. A hurkot a hívó adja, így a próba is a valódi
/// indulási úton jár.
pub(crate) fn indulas(
    app: &AppWindow,
    beallitas: &Beallitas,
    gep: Gep,
    hurok: impl FnOnce() -> Result<(), slint::PlatformError>,
) -> Result<(), slint::PlatformError> {
    // a mentett méret háttérszálon olvasódik, és a megjelenés előtt áll be (#1014)
    let geometria = crate::foablak_geometria::olvasas_indit(&beallitas.gyorstar);
    if beallitas.gyorsnezo_kep.is_some() {
        app.window()
            .set_fullscreen(crate::gyorsnezo_932::teljes_kepernyos_indulas(
                &beallitas.gyorstar,
            ));
        app.global::<crate::GyorsNezoAllapot>().set_aktiv(true);
    }

    let munkak = Arc::new(Sorban::uj());
    let (eredmeny_ki, eredmeny_be) = mpsc::channel();
    let magok = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2);
    crate::naplo(&format!("belyegkep-szalak: {magok}"));
    munkasok::indit_belyegkep_szalak(magok, &munkak, &eredmeny_ki, &beallitas.gyorstar);

    let arc_szamlalo = Arc::new(ArcSzamlalo::default());
    let arc_ki = munkasok::indit_arckereso(
        beallitas.modell.clone(),
        beallitas.gyorstar.join("arcok.tsv"),
        Arc::clone(&arc_szamlalo),
    );

    let mut kezelo = Kezelo::uj(
        app,
        beallitas.gyoker.clone(),
        munkak,
        (eredmeny_ki.clone(), eredmeny_be),
        arc_ki,
        (
            Some(beallitas.gyorstar.clone()),
            Some(BeallitasIro::indit(beallitas.gyorstar.clone())),
        ),
        &beallitas.felirat_mod,
    );
    kezelo.arc_szamlalo = arc_szamlalo;
    kezelo.athelyezes.rendszer_vagolap = crate::rendszer_vagolap::RendszerAllapot::valodi();
    if let Some(munkas) = &kezelo.szerkeszto_munkas {
        munkas.program_beallitasa(beallitas.modell.clone(), &beallitas.gyorstar);
    }
    kezelo.allapotsor(app);
    let parancssori_gyoker = beallitas.gyoker_megadva.then(|| beallitas.gyoker.clone());
    match &beallitas.gyorsnezo_kep {
        // gyorsnézőben a képtár beolvasása a könyvtárba lépésig vár
        Some(kep) => {
            let kepek = if beallitas.gyorsnezo_kepek.is_empty() {
                vec![kep.clone()]
            } else {
                beallitas.gyorsnezo_kepek.clone()
            };
            match kepek.as_slice() {
                [kep] => kezelo.gyorsnezo_indit(
                    kep.clone(),
                    beallitas.gyorstar.clone(),
                    parancssori_gyoker,
                    gep.indulasi,
                ),
                _ => kezelo.gyorsnezo_indit_kepekkel(
                    kepek,
                    beallitas.gyorstar.clone(),
                    parancssori_gyoker,
                    gep.indulasi,
                ),
            }
        }
        None => kezelo.indulj(app, &beallitas.gyorstar, parancssori_gyoker, gep.indulasi),
    }

    let _mentes = felulet::visszahivasok(
        app,
        &kezelo.allapot,
        &kezelo.oldalsav_kezelo,
        &eredmeny_ki,
        &kezelo.felulet_ki,
        kezelo.sav.prioritas(),
        (&kezelo.szerkeszto, kezelo.szerkeszto_munkas.clone()),
    );
    let _gyorsnezo = crate::gyorsnezo_932::bekot(app, &kezelo.allapot, &kezelo.modell);
    felulet::nezo_felulet::egyeni_aranyok_betoltese(
        beallitas.gyorstar.clone(),
        eredmeny_ki.clone(),
    );
    kezelo.inditsd_a_keresot(app, &beallitas.gyorstar);
    let menu_iro = kezelo.oldalsav_kezelo.borrow().iro.clone();
    let menu_mentve = Rc::clone(&kezelo.oldalsav_kezelo.borrow().geometria_mentve);
    let menu_gyenge = app.as_weak();
    crate::menusor_felulet::bekot_kilepessel(app, move || {
        if let (Some(app), Some(iro)) = (menu_gyenge.upgrade(), menu_iro.as_deref()) {
            crate::foablak_geometria::ment_kilepes_elott(app.window(), iro, &menu_mentve);
        }
        if let Err(hiba) = slint::quit_event_loop() {
            crate::naplo(&format!("a kilépés nem sikerült: {hiba}"));
        }
    });
    let (_huzas, _huzas_ki) = crate::huzas_felvetel::bekot(
        app,
        beallitas.gyoker.clone(),
        beallitas.gyorstar.clone(),
        kezelo.felulet_ki.clone(),
        kezelo.oldalsav_kezelo.borrow().iro.clone(),
        Some(kezelo.allapot.clone()),
    );
    let _csoportos =
        felulet::csoportos_szerkesztes_felulet::bekot_kezelo(app, &kezelo, &beallitas.gyorstar);
    let _effektus = felulet::effektus_vagolap_felulet::bekot(app, &kezelo);
    crate::figyelmezteto_felulet::bekot(app, &kezelo.allapot, &beallitas.gyorstar);
    let _geocimke = geocimke_torles_felulet::bekot(
        app,
        &kezelo.allapot,
        &beallitas.gyorstar,
        kezelo.felulet_ki.clone(),
    );
    let _beallitasok = crate::beallitasok_felulet::bekot_kezelo(app, &kezelo);
    let kepernyofelvetel =
        crate::kepernyofelvetel::bekot(app, &beallitas.gyorstar, kezelo.felulet_ki.clone());
    let _poszter = crate::poszter_felulet::bekot_kezelo(app, &kezelo);
    let _nyomtatas = crate::nyomtatas_felulet::bekot_kezelo(app, &kezelo);
    let _tomorit = crate::tomorit_felulet::bekot(app, beallitas.gyorstar.clone());
    let _webexport = crate::webexport_felulet::bekot_kezelo(app, &kezelo, &beallitas.gyorstar);
    let _picasa_atvetel = crate::picasa_atvetel_felulet::bekot(
        app,
        (beallitas.gyoker.clone(), beallitas.gyorstar.clone()),
        gep.picasa,
        kezelo.oldalsav_kezelo.borrow().iro.clone(),
        Rc::clone(&kezelo.rejtett_jelszo),
        {
            let ki = kezelo.felulet_ki.clone();
            move || drop(ki.send(FeluletiEsemeny::RejtettJelszoImport))
        },
        felulet::picasa_ujratoltes_kerese(kezelo.felulet_ki.clone(), beallitas.gyorstar.clone()),
    );
    let (ki, tar) = (kezelo.felulet_ki.clone(), beallitas.gyorstar.clone());
    let oldalsav = Rc::clone(&kezelo.oldalsav_kezelo);
    let _mappa_rendezes =
        felulet::mappa_rendezes_felulet::bekot(ki.clone(), tar.clone(), Some(oldalsav));
    let iro = kezelo.oldalsav_kezelo.borrow().iro.clone();
    let _lemezen = crate::lemezen_megkeres_felulet::bekot(app, &kezelo.allapot, ki, tar, iro);
    let _tarsitas =
        crate::megnyitas_ezzel_felulet::bekot(app, &kezelo.allapot, &beallitas.gyorstar);

    let (kilepo_iro, kilepo_torles) = kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    let geometria_mentve = Rc::clone(&kezelo.oldalsav_kezelo.borrow().geometria_mentve);
    let kilepo_szerkeszto_munkas = kezelo.szerkeszto_munkas.clone();
    let kilepo_import_varakozas = kezelo.importalas.kilepo_varakozas();
    let _datumiras = kezelo.idobelyeg.lezaro();
    let _idozito = crate::mappakezelo_felulet::Kezelo::idozito(app, beallitas, kezelo);
    let _geometria_idozito = crate::foablak_geometria::visszaallit(app, geometria);
    crate::naplo("ablak indul");
    felulet::importalas_felulet::kezelok::esemenyhurokkal_kilepes_importtal(
        hurok,
        kilepo_iro.as_deref(),
        kilepo_torles.as_ref(),
        kilepo_szerkeszto_munkas.as_ref(),
        Some(&kilepo_import_varakozas),
    )?;
    if !geometria_mentve.get() {
        crate::foablak_geometria::ment(app.window(), kilepo_iro.as_deref());
    }
    crate::naplo("ablak bezarva");
    if let Some((_, orzo)) = kepernyofelvetel.as_ref() {
        if !orzo.leallit_es_var(Duration::from_secs(2)) {
            crate::naplo("a képernyőfelvétel mentése nem fejeződött be két másodperc alatt");
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "gyorsnezo_indulasi_ut_tesztek.rs"]
mod gyorsnezo_indulasi_ut_tesztek;

#[cfg(test)]
#[path = "foablak_geometria_indulasi_ut_tesztek.rs"]
mod foablak_geometria_indulasi_ut_tesztek;
