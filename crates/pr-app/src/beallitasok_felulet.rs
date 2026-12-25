//! A Beállítások párbeszéd (#874) állapota, háttérszálú mentése és élő hatásai.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use slint::ComponentHandle;

use crate::beallitas_tar::{self, logikai_ertek, tarolt_beallitas_ful, BeallitasIro};
use crate::felulet::importalas_felulet::ImportalasKezelo;
use crate::felulet::oldalsav_felulet::OldalsavKezelo;
use crate::felulet_generalt::{AppWindow, BeallitasokAllapot, EszkoztippAllapot};
use crate::importalas_felulet_beallitas::{
    alapertelmezett_cel, KULCS_ALAP_CEL, KULCS_AUTO_KIZARAS,
};
use crate::mappalista_nezet::{RendszerMappak, TaroltErtek};
use crate::munkasok::InduloBeallitas;
use crate::racsmodell::{Allapot, RacsModell};

pub(crate) type MappaValaszto = Arc<dyn Fn(&str) -> Result<Option<PathBuf>, String> + Send + Sync>;

/// Életben tartja a háttérválaszokat figyelő Slint időzítőt.
pub(crate) struct Orzo {
    _idozito: slint::Timer,
}

#[derive(Clone, PartialEq, Eq)]
struct BeallitasErtekek {
    effektusok: bool,
    segedjelolesek: bool,
    egy_kattintas: bool,
    masodpeldany: bool,
    gyorsitotar: bool,
    torles_kerdes_nelkul: bool,
    album_kivetel_kerdes_nelkul: bool,
    frissites: bool,
    nyelv: String,
    import_cel: String,
    utolso_ful: i32,
}

impl BeallitasErtekek {
    fn taroltbol(
        tarolt: &beallitas_tar::TaroltMappalistaAdat,
        rendszer_mappak: &RendszerMappak,
    ) -> Self {
        let opciok = &tarolt.opciok;
        let torles = logikai_ertek(opciok.torles_megerosites_nelkul.as_deref(), false)
            || logikai_ertek(opciok.vegleges_torles_megerosites_nelkul.as_deref(), false);
        Self {
            effektusok: logikai_ertek(opciok.ui_effektusok.as_deref(), true),
            segedjelolesek: logikai_ertek(opciok.segedjelolesek.as_deref(), true),
            egy_kattintas: logikai_ertek(tarolt.single_click_exit.as_deref(), false),
            masodpeldany: logikai_ertek(opciok.masodpeldany_kizaras.as_deref(), true),
            gyorsitotar: logikai_ertek(opciok.gyorsitotar_torles.as_deref(), false),
            torles_kerdes_nelkul: torles,
            album_kivetel_kerdes_nelkul: logikai_ertek(
                opciok.album_kivetel_megerosites_nelkul.as_deref(),
                false,
            ),
            frissites: logikai_ertek(opciok.frissites_ellenorzes.as_deref(), true),
            nyelv: opciok.nyelv.clone().unwrap_or_else(|| "hu".to_owned()),
            import_cel: alapertelmezett_cel(opciok.import_cel.as_deref(), rendszer_mappak),
            utolso_ful: tarolt_beallitas_ful(opciok.utolso_beallitas_ful.as_deref(), 0),
        }
    }

    fn allapotbol_elfogadott(b: &BeallitasokAllapot<'_>) -> Self {
        Self {
            effektusok: b.get_effektusok(),
            segedjelolesek: b.get_segedjelolesek(),
            egy_kattintas: b.get_egy_kattintas(),
            masodpeldany: b.get_masodpeldany(),
            gyorsitotar: b.get_gyorsitotar(),
            torles_kerdes_nelkul: b.get_torles_kerdes_nelkul(),
            album_kivetel_kerdes_nelkul: b.get_album_kivetel_kerdes_nelkul(),
            frissites: b.get_frissites(),
            nyelv: b.get_nyelv().to_string(),
            import_cel: b.get_import_cel().to_string(),
            utolso_ful: b.get_utolso_ful().clamp(0, 8),
        }
    }

    fn allapotra(&self, app: &AppWindow) {
        let b = app.global::<BeallitasokAllapot>();
        b.set_effektusok(self.effektusok);
        b.set_segedjelolesek(self.segedjelolesek);
        b.set_egy_kattintas(self.egy_kattintas);
        b.set_masodpeldany(self.masodpeldany);
        b.set_gyorsitotar(self.gyorsitotar);
        b.set_torles_kerdes_nelkul(self.torles_kerdes_nelkul);
        b.set_album_kivetel_kerdes_nelkul(self.album_kivetel_kerdes_nelkul);
        b.set_frissites(self.frissites);
        b.set_nyelv(self.nyelv.clone().into());
        b.set_import_cel(self.import_cel.clone().into());
        b.set_utolso_ful(self.utolso_ful);

        b.set_p_effektusok(self.effektusok);
        b.set_p_segedjelolesek(self.segedjelolesek);
        b.set_p_egy_kattintas(self.egy_kattintas);
        b.set_p_masodpeldany(self.masodpeldany);
        b.set_p_gyorsitotar(self.gyorsitotar);
        b.set_p_torles_kerdes_nelkul(self.torles_kerdes_nelkul);
        b.set_p_album_kivetel_kerdes_nelkul(self.album_kivetel_kerdes_nelkul);
        b.set_p_frissites(self.frissites);
        b.set_p_nyelv(self.nyelv.clone().into());
        b.set_p_import_cel(self.import_cel.clone().into());
    }

    fn frissit_nem_szerkesztettet(&self, app: &AppWindow, nyitaskori: &Self) {
        let b = app.global::<BeallitasokAllapot>();
        b.set_effektusok(self.effektusok);
        b.set_segedjelolesek(self.segedjelolesek);
        b.set_egy_kattintas(self.egy_kattintas);
        b.set_masodpeldany(self.masodpeldany);
        b.set_gyorsitotar(self.gyorsitotar);
        b.set_torles_kerdes_nelkul(self.torles_kerdes_nelkul);
        b.set_album_kivetel_kerdes_nelkul(self.album_kivetel_kerdes_nelkul);
        b.set_frissites(self.frissites);
        b.set_nyelv(self.nyelv.clone().into());
        b.set_import_cel(self.import_cel.clone().into());
        b.set_utolso_ful(self.utolso_ful);

        if b.get_p_effektusok() == nyitaskori.effektusok {
            b.set_p_effektusok(self.effektusok);
        }
        if b.get_p_segedjelolesek() == nyitaskori.segedjelolesek {
            b.set_p_segedjelolesek(self.segedjelolesek);
        }
        if b.get_p_egy_kattintas() == nyitaskori.egy_kattintas {
            b.set_p_egy_kattintas(self.egy_kattintas);
        }
        if b.get_p_masodpeldany() == nyitaskori.masodpeldany {
            b.set_p_masodpeldany(self.masodpeldany);
        }
        if b.get_p_gyorsitotar() == nyitaskori.gyorsitotar {
            b.set_p_gyorsitotar(self.gyorsitotar);
        }
        if b.get_p_torles_kerdes_nelkul() == nyitaskori.torles_kerdes_nelkul {
            b.set_p_torles_kerdes_nelkul(self.torles_kerdes_nelkul);
        }
        if b.get_p_album_kivetel_kerdes_nelkul() == nyitaskori.album_kivetel_kerdes_nelkul {
            b.set_p_album_kivetel_kerdes_nelkul(self.album_kivetel_kerdes_nelkul);
        }
        if b.get_p_frissites() == nyitaskori.frissites {
            b.set_p_frissites(self.frissites);
        }
        if b.get_p_nyelv().as_str() == nyitaskori.nyelv {
            b.set_p_nyelv(self.nyelv.clone().into());
        }
        if b.get_p_import_cel().as_str() == nyitaskori.import_cel {
            b.set_p_import_cel(self.import_cel.clone().into());
        }
        if b.get_ful() == nyitaskori.utolso_ful {
            b.set_ful(self.utolso_ful);
        }
    }
}

/// Induláskor a háttérben beolvasott `beallitasok.ini` értékeket alkalmazza a felületre.
pub(crate) fn indulo_beallitas_alkalmazasa(app: &AppWindow, indulo: &InduloBeallitas) {
    let ertekek = BeallitasErtekek::taroltbol(&indulo.tarolt, &indulo.rendszer_mappak);
    ertekek.allapotra(app);
    kapcsolok_alkalmazasa(app, ertekek.segedjelolesek, ertekek.effektusok);
}

pub(crate) fn kapcsolok_alkalmazasa(app: &AppWindow, segedjelolesek: bool, effektusok: bool) {
    let tipp = app.global::<EszkoztippAllapot>();
    tipp.set_engedelyezve(segedjelolesek);
    tipp.set_effektusok_engedelyezve(effektusok);
}

/// Beköti a Beállítások ablak párbeszéd- és mentéskezelését a főablak `Kezelo`-jére.
pub(crate) fn bekot_kezelo(app: &AppWindow, kezelo: &crate::felulet::Kezelo) -> Orzo {
    let iro = kezelo.oldalsav_kezelo.borrow().iro.clone();
    bekot(
        app,
        Rc::clone(&kezelo.allapot),
        Rc::clone(&kezelo.oldalsav_kezelo),
        Rc::clone(&kezelo.modell),
        kezelo.importalas.clone(),
        (kezelo.gyorstar.clone(), iro),
    )
}

#[cfg(test)]
pub(crate) fn bekot_kezelo_valasztoval(
    app: &AppWindow,
    kezelo: &crate::felulet::Kezelo,
    valaszto: MappaValaszto,
) -> Orzo {
    let iro = kezelo.oldalsav_kezelo.borrow().iro.clone();
    bekot_valasztoval(
        app,
        Rc::clone(&kezelo.allapot),
        Rc::clone(&kezelo.oldalsav_kezelo),
        Rc::clone(&kezelo.modell),
        kezelo.importalas.clone(),
        (kezelo.gyorstar.clone(), iro),
        valaszto,
    )
}

/// Beköti a Beállítások ablak párbeszéd- és mentéskezelését a főablakba.
pub(crate) fn bekot(
    app: &AppWindow,
    allapot: Rc<RefCell<Allapot>>,
    oldalsav: Rc<RefCell<OldalsavKezelo>>,
    modell: Rc<RacsModell>,
    importalas: ImportalasKezelo,
    tarolo: (Option<PathBuf>, Option<Rc<BeallitasIro>>),
) -> Orzo {
    let alap_valaszto: MappaValaszto = Arc::new(|kiindulo| {
        crate::picasa_atvetel_felulet::konyvtarvalaszto(kiindulo, "Importált képek mentési helye")
    });
    bekot_valasztoval(
        app,
        allapot,
        oldalsav,
        modell,
        importalas,
        tarolo,
        alap_valaszto,
    )
}

pub(crate) fn bekot_valasztoval(
    app: &AppWindow,
    allapot: Rc<RefCell<Allapot>>,
    oldalsav: Rc<RefCell<OldalsavKezelo>>,
    modell: Rc<RacsModell>,
    importalas: ImportalasKezelo,
    (gyorstar, iro): (Option<PathBuf>, Option<Rc<BeallitasIro>>),
    valaszto: MappaValaszto,
) -> Orzo {
    let (tallozas_ki, tallozas_be) = mpsc::channel::<Result<Option<PathBuf>, String>>();
    let (ujratolt_ki, ujratolt_be) = mpsc::channel::<(BeallitasErtekek, BeallitasErtekek)>();

    // Nyitáskor háttérszálon frissít, hogy a törlés-/import-párbeszéd alatti módosítások is látszódjanak.
    let gyenge = app.as_weak();
    let olvas_gyorstar = gyorstar.clone();
    app.global::<BeallitasokAllapot>().on_megnyilt(move || {
        let Some(app) = gyenge.upgrade() else {
            return;
        };
        let Some(ref tar_mappa) = olvas_gyorstar else {
            return;
        };
        let nyitaskori =
            BeallitasErtekek::allapotbol_elfogadott(&app.global::<BeallitasokAllapot>());
        let ut = tar_mappa.clone();
        let ki = ujratolt_ki.clone();
        std::thread::spawn(move || {
            let tarolt = beallitas_tar::beolvas(&ut);
            let rendszer = beallitas_tar::rendszermappak_feloldasa();
            let friss = BeallitasErtekek::taroltbol(&tarolt, &rendszer);
            let _ = ki.send((nyitaskori, friss));
        });
    });

    let gyenge = app.as_weak();
    app.global::<BeallitasokAllapot>()
        .on_tallozas_kerve(move || {
            let Some(app) = gyenge.upgrade() else {
                return;
            };
            let b = app.global::<BeallitasokAllapot>();
            if b.get_fuggoben_tallozas() {
                return;
            }
            b.set_fuggoben_tallozas(true);
            let kiindulo = b.get_p_import_cel().to_string();
            let valaszto = Arc::clone(&valaszto);
            let ki = tallozas_ki.clone();
            std::thread::spawn(move || {
                let _ = ki.send(valaszto(&kiindulo));
            });
        });

    let gyenge = app.as_weak();
    app.global::<BeallitasokAllapot>().on_mentes_kerve(move || {
        let Some(app) = gyenge.upgrade() else {
            return;
        };
        let ertekek = {
            let b = app.global::<BeallitasokAllapot>();
            let olvasott = BeallitasErtekek::allapotbol_elfogadott(&b);
            b.set_gyorsitotar(false);
            b.set_p_gyorsitotar(false);
            olvasott
        };
        app.set_nezo_egy_kattintas_kilepes(ertekek.egy_kattintas);
        kapcsolok_alkalmazasa(&app, ertekek.segedjelolesek, ertekek.effektusok);
        importalas.beallitasok_frissitese(&app, &ertekek.import_cel, ertekek.masodpeldany);
        if ertekek.gyorsitotar {
            allapot.borrow_mut().belyegkep_memoria_urites();
            oldalsav.borrow_mut().boritok_uritese();
            modell.ujraepit();
            oldalsav.borrow().szinkronizal(&app);
        }
        if let Some(iro) = &iro {
            iro.ment(vec![
                (
                    beallitas_tar::KULCS_EFFEKTEK,
                    TaroltErtek::Logikai(ertekek.effektusok),
                ),
                (
                    beallitas_tar::KULCS_SEGEDJELOLESEK,
                    TaroltErtek::Logikai(ertekek.segedjelolesek),
                ),
                (
                    beallitas_tar::KULCS_EGY_KATTINTAS_KILEPES,
                    TaroltErtek::Logikai(ertekek.egy_kattintas),
                ),
                (
                    KULCS_AUTO_KIZARAS,
                    TaroltErtek::Logikai(ertekek.masodpeldany),
                ),
                (
                    beallitas_tar::KULCS_GYORSITOTAR_TORLES,
                    TaroltErtek::Logikai(false),
                ),
                (
                    beallitas_tar::KULCS_TORLES_MEGEROSITES,
                    TaroltErtek::Logikai(ertekek.torles_kerdes_nelkul),
                ),
                (
                    beallitas_tar::KULCS_VEGLEGES_TORLES_MEGEROSITES,
                    TaroltErtek::Logikai(ertekek.torles_kerdes_nelkul),
                ),
                (
                    beallitas_tar::KULCS_ALBUM_KIVETEL_KIHAGYASA,
                    TaroltErtek::Logikai(ertekek.album_kivetel_kerdes_nelkul),
                ),
                (
                    beallitas_tar::KULCS_FRISSITES_ELLENORZES,
                    TaroltErtek::Logikai(ertekek.frissites),
                ),
                (
                    beallitas_tar::KULCS_NYELV,
                    TaroltErtek::Szoveg(ertekek.nyelv),
                ),
                (KULCS_ALAP_CEL, TaroltErtek::Szoveg(ertekek.import_cel)),
                (
                    beallitas_tar::KULCS_UTOLSO_BEALLITAS_FUL,
                    TaroltErtek::Szoveg(ertekek.utolso_ful.to_string()),
                ),
            ]);
        }
    });

    let gyenge = app.as_weak();
    let idozito = slint::Timer::default();
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(20),
        move || {
            let Some(app) = gyenge.upgrade() else {
                return;
            };
            while let Ok(eredmeny) = tallozas_be.try_recv() {
                let b = app.global::<BeallitasokAllapot>();
                b.set_fuggoben_tallozas(false);
                if let Ok(Some(ut)) = eredmeny {
                    b.set_p_import_cel(ut.to_string_lossy().into_owned().into());
                }
            }
            while let Ok((nyitaskori, friss)) = ujratolt_be.try_recv() {
                friss.frissit_nem_szerkesztettet(&app, &nyitaskori);
            }
        },
    );

    Orzo { _idozito: idozito }
}

#[cfg(test)]
#[path = "beallitasok_felulet_tesztek.rs"]
mod beallitasok_felulet_tesztek;
