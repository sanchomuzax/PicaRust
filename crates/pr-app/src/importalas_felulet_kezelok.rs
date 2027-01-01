//! Az importálás panel Slint-visszahívásainak bekötése (#629).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use crate::felulet::nezo_felulet::ketkep_felulet::{ABLAKZARAS, KILEPES};
use crate::felulet_generalt::{ImportalasAllapot, KetkepAllapot};
use crate::importalas::{Elnevezes, Forras, ImportMod, MasolasUtan};
use crate::importalas_felulet_beallitas::{
    MediaSzuro, ATMERETEZES_OPCIOK, KULCS_ATMERETEZES_HATAR, KULCS_AUTO_KIZARAS,
};
use crate::importalas_felulet_munkas::ImportMunkaEsemeny;
use crate::mappalista_nezet::TaroltErtek;
use crate::AppWindow;
use crate::AthelyezesAllapot;

use super::{ImportalasBelso, ImportalasKezelo};
impl ImportalasKezelo {
    pub(crate) fn nyitas(&self, app: &AppWindow) {
        self.belso.borrow_mut().nyitas(app);
    }
}

/// A főablak bezárási kérése futó háttérmunka alatt (#1007): igaz, ha nyitva marad.
pub(crate) fn bezarast_visszatart(app: &slint::Weak<AppWindow>) -> bool {
    let Some(app) = app.upgrade() else {
        return false;
    };
    let importalas = app.global::<ImportalasAllapot>();
    if importalas.get_foablak_bezaras_jovahagyva() {
        importalas.set_foablak_bezaras_jovahagyva(false);
        importalas.set_foablak_bezaras_kerdes(false);
        importalas.set_bezaras_elotti_kerdes(false);
        false
    } else if importalas.get_nyitva() && importalas.get_all_engedelyezett() {
        importalas.set_bezaras_elotti_kerdes(true);
        true
    } else if hattermunka_fut(&app) {
        importalas.set_foablak_bezaras_kerdes(true);
        true
    } else {
        false
    }
}

thread_local! {
    /// Nyitva van-e a mappaáthelyezés célválasztója: ilyenkor még nem fut semmi (#1007).
    static MAPPA_VALASZTAS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub(crate) fn mappa_valasztas_allit(nyitva: bool) {
    MAPPA_VALASZTAS.with(|v| v.set(nyitva));
}
/// Fut-e importálás, exportálás, mappaáthelyezés vagy csoportos írás (#1007).
fn hattermunka_fut(app: &AppWindow) -> bool {
    app.global::<ImportalasAllapot>().get_importalas_fut()
        || (app.global::<AthelyezesAllapot>().get_mappa_mozog()
            && !MAPPA_VALASZTAS.with(std::cell::Cell::get))
        || crate::exportalas::export_fut()
        || csoportos_iras_fut()
}
fn csoportos_iras_fut() -> bool {
    let (ki, be) = std::sync::mpsc::channel();
    crate::felulet::csoportos_szerkesztes_felulet::jelzes_ha_kesz(ki);
    be.try_recv().is_err()
}

/// A kétképes A/A nézet kérdése bezárás előtt: igaz, ha a két fél eltér, és a válaszra várni kell.
fn aa_kerdez(app: &slint::Weak<AppWindow>, kod: i32) -> bool {
    app.upgrade()
        .is_some_and(|app| app.global::<KetkepAllapot>().invoke_kerdez(kod))
}

/// A menü Kilépés parancsa: előbb az A/A kérdése, utána a futó importé.
pub(crate) fn kilepest_visszatart(app: &slint::Weak<AppWindow>) -> bool {
    aa_kerdez(app, KILEPES) || bezarast_visszatart(app)
}

/// Az ablak bezárási kérése: az A/A kérdése vagy futó import tartja fel, különben lefut a `kilepes`.
pub(crate) fn bezarasi_keres(
    app: &slint::Weak<AppWindow>,
    kilepes: impl FnOnce(),
) -> slint::CloseRequestResponse {
    if aa_kerdez(app, ABLAKZARAS) || bezarast_visszatart(app) {
        return slint::CloseRequestResponse::KeepWindowShown;
    }
    kilepes();
    slint::CloseRequestResponse::HideWindow
}

/// Az eseményhurok után megvárja a futó háttérszálakat, köztük az aktív importálást (#777).
pub(crate) fn esemenyhurokkal_kilepes_importtal(
    esemenyhurok: impl FnOnce() -> Result<(), slint::PlatformError>,
    iro: Option<&crate::beallitas_tar::BeallitasIro>,
    varakozas: Option<&crate::olvasatlan_torles::OlvasatlanTorlesVarakozas>,
    szerkeszto_munkas: Option<&crate::szerkeszto_munkas::SzerkesztoMunkas>,
    import_varakozas: Option<&crate::importalas_felulet_munkas::ImportVarakozas>,
) -> Result<(), slint::PlatformError> {
    esemenyhurok()?;
    export_bevarasa(Duration::from_secs(8));
    crate::felulet::oldalsav_felulet::kilepesi_kor(
        iro,
        varakozas,
        szerkeszto_munkas,
        import_varakozas,
        false,
    );
    Ok(())
}

/// A futó export bevárása kilépéskor határidővel (#1007).
pub(crate) fn export_bevarasa(hatarido: Duration) -> bool {
    let kezdet = Instant::now();
    while crate::exportalas::export_fut() && kezdet.elapsed() < hatarido {
        std::thread::sleep(Duration::from_millis(10));
    }
    if crate::exportalas::export_fut() {
        crate::exportalas::hatarido_rendezes();
        crate::naplo("kilépés: az export bevárása határidő után véget ért");
        false
    } else {
        true
    }
}

pub(super) fn bekot_visszahivasokat(app: &AppWindow, belso: &Rc<RefCell<ImportalasBelso>>) {
    let allapot = app.global::<ImportalasAllapot>();

    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_nyitas_kerve(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            if crate::felulet::athelyezes_felulet::mappa_felulet::mappa_mozog(&app) {
                let ki = belso.borrow().felulet_ki.clone();
                let _ = ki.send(crate::felulet::racs_felulet::FeluletiEsemeny::ImportalasKerelem);
                return;
            }
            belso.borrow_mut().nyitas(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_bezaras_kerve(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            b.fuggo_parancs = None;
            b.bezaras_import_utan = false;
            let globalis = app.global::<ImportalasAllapot>();
            globalis.set_nyitott_menu(0);
            globalis.set_megerosites_nyitva(false);
            globalis.set_nyitva(false);
        });
    }
    {
        let app_weak = app.as_weak();
        allapot.on_foablak_bezaras_folytatasa(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            app.global::<ImportalasAllapot>()
                .set_foablak_bezaras_kerdes(false);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_foablak_bezaras_elfogadva(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            crate::exportalas::leallitas_kerese();
            if let Some(ref megszakit) = belso.borrow().import_megszakit {
                megszakit.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            app.global::<ImportalasAllapot>()
                .set_foablak_bezaras_jovahagyva(true);
            app.window()
                .dispatch_event(slint::platform::WindowEvent::CloseRequested);
            // a megerősített kérés a programot lépteti ki, nem csak az ablakot rejti (PicasaPy)
            app.global::<ImportalasAllapot>().invoke_foablak_kilepes();
        });
    }
    {
        let app_weak = app.as_weak();
        allapot.on_bezaras_elotti_megse(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            app.global::<ImportalasAllapot>()
                .set_bezaras_elotti_kerdes(false);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_bezaras_elotti_kilepes(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            belso.borrow_mut().bezaras_import_utan = false;
            let globalis = app.global::<ImportalasAllapot>();
            globalis.set_bezaras_elotti_kerdes(false);
            // a panel előbb zárul, utána jön a háttérmunka kérdése (PicasaPy)
            globalis.set_nyitva(false);
            if hattermunka_fut(&app) {
                globalis.set_foablak_bezaras_kerdes(true);
                return;
            }
            app.window()
                .dispatch_event(slint::platform::WindowEvent::CloseRequested);
            globalis.invoke_foablak_kilepes();
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_bezaras_elotti_importalas(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            app.global::<ImportalasAllapot>()
                .set_bezaras_elotti_kerdes(false);
            let mut b = belso.borrow_mut();
            b.bezaras_import_utan = true;
            // kilépés előtt a kijelöléstől függetlenül minden képet importál (PicasaPy)
            b.megerosites_mutat(ImportMod::Mind, &app);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        allapot.on_forras_tallozas_mappa(move || {
            let b = belso.borrow();
            let valaszto = Arc::clone(&b.forras_mappa_valaszto);
            let ki = b.ki.clone();
            std::thread::spawn(move || {
                let eredmeny = valaszto("", "Forrásmappa kiválasztása…");
                let _ = ki.send(ImportMunkaEsemeny::TallozottForrasMappa(eredmeny));
            });
        });
    }
    {
        let belso = Rc::clone(belso);
        allapot.on_forras_tallozas_fajlok(move || {
            let b = belso.borrow();
            let valaszto = Arc::clone(&b.forras_fajl_valaszto);
            let ki = b.ki.clone();
            std::thread::spawn(move || {
                let eredmeny = valaszto();
                let _ = ki.send(ImportMunkaEsemeny::TallozottForrasFajlok(eredmeny));
            });
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_forras_elozmeny_valasztva(move |idx| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let Ok(i) = usize::try_from(idx) else {
                return;
            };
            let Some(ut) = b.beallitas.elozmeny_forrasok.get(i).cloned() else {
                return;
            };
            b.forrast_valaszt(Forras::Elozmeny(ut));
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_forras_meghajto_valasztva(move |idx| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let Ok(i) = usize::try_from(idx) else {
                return;
            };
            let Some(m) = b.meghajtok.get(i).cloned() else {
                return;
            };
            b.forrast_valaszt(Forras::Meghajto(m));
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_szuro_valasztva(move |idx| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            // a szűrő nem tárolt beállítás (PicasaPy `mediaFilter`)
            b.szuro = MediaSzuro::indexbol(idx);
            let forras = b.panel.forras().clone();
            if !matches!(forras, Forras::Nincs) {
                // a régi szűrő képei az új beolvasás alatt sem importálhatók
                b.forrast_valaszt(forras);
            }
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_masodpeldany_valtva(move |kizart| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            b.erintett.kizaras = true;
            b.beallitas.auto_kizaras = kizart;
            if let Some(ref iro) = b.iro {
                iro.ment(vec![(KULCS_AUTO_KIZARAS, TaroltErtek::Logikai(kizart))]);
            }
            let uj_elonezet = b.panel.elonezet().with_auto_kizaras(kizart);
            b.panel = b.panel.with_elonezet(uj_elonezet);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_osszes_kizarasa(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let uj_elonezet = b.panel.elonezet().with_mind_kizarva();
            b.panel = b.panel.with_elonezet(uj_elonezet);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_osszes_bevonasa(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let uj_elonezet = b.panel.elonezet().with_mind_bevonva();
            b.panel = b.panel.with_elonezet(uj_elonezet);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_lapozas(move |irany| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let uj_elonezet = b.panel.elonezet().with_lepes(i64::from(irany.signum()));
            b.panel = b.panel.with_elonezet(uj_elonezet);
            b.nagy_kep_dekodolast_indit();
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_kep_kattintva(move |idx, _kiterjeszto| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let Ok(i) = usize::try_from(idx) else {
                return;
            };
            let uj_elonezet = b.panel.elonezet().with_kijeloles_valtas(i);
            b.panel = b.panel.with_elonezet(uj_elonezet);
            b.nagy_kep_dekodolast_indit();
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_kep_forgatva(move |ut, irany| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let ut_s = ut.to_string();
            let kepek = b.panel.elonezet().kepek();
            let latott = kepek
                .iter()
                .find(|k| k.utvonal() == ut_s)
                .and_then(|k| b.kirajzolt_belyeg(&ut_s, k.forgatas()));
            if let Some(kep) = latott {
                b.elozo_belyegek.insert(ut_s.clone(), kep);
            }
            let uj_elonezet = b.panel.elonezet().with_forgatas(&ut_s, i64::from(irany));
            b.panel = b.panel.with_elonezet(uj_elonezet);
            if let Some(kep) = b
                .panel
                .elonezet()
                .kepek()
                .iter()
                .find(|k| k.utvonal() == ut_s)
            {
                let forg = kep.forgatas();
                b.forgatott_kepek_frissitese(&ut_s, forg);
                b.belyeg_dekodolast_indit(ut_s, forg);
            }
            b.nagy_kep_dekodolast_indit();
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_kep_csillag_valtva(move |ut: slint::SharedString| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let uj_elonezet = b.panel.elonezet().with_csillag(&ut);
            b.panel = b.panel.with_elonezet(uj_elonezet);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_kep_kizaras_valtva(move |ut: slint::SharedString, kizar| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let uj_elonezet = if kizar {
                b.panel.elonezet().with_kizaras(&ut)
            } else {
                b.panel.elonezet().with_bevonas(&ut)
            };
            b.panel = b.panel.with_elonezet(uj_elonezet);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        allapot.on_cel_tallozas(move || {
            let b = belso.borrow();
            let valaszto = Arc::clone(&b.cel_mappa_valaszto);
            // A célválasztó minden megnyitáskor az alapértelmezett célmappából indul.
            let kiindulo = mappa_belseje(&b.beallitas.alap_cel);
            let ki = b.ki.clone();
            std::thread::spawn(move || {
                let eredmeny = valaszto(&kiindulo, "Célmappa kiválasztása…");
                let _ = ki.send(ImportMunkaEsemeny::TallozottCelMappa(eredmeny));
            });
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_cel_elozmeny_valasztva(move |idx| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let Ok(i) = usize::try_from(idx) else {
                return;
            };
            let lista = b.beallitas.cel_lista();
            let Some(ut) = lista.get(i).cloned() else {
                return;
            };
            b.celt_valaszt(&ut);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_meret_valasztva(move |idx| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let hatar = ATMERETEZES_OPCIOK.get(idx as usize).copied().unwrap_or(0);
            b.erintett.meret = true;
            b.beallitas.atmeretezes_hatar = hatar;
            if let Some(ref iro) = b.iro {
                iro.ment(vec![(
                    KULCS_ATMERETEZES_HATAR,
                    TaroltErtek::Szoveg(hatar.to_string()),
                )]);
            }
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_elnevezes_valtva(move |idx| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let mod_ = match idx {
                1 => Elnevezes::Datum,
                2 => Elnevezes::Ma,
                _ => Elnevezes::Kezi,
            };
            b.erintett.elnevezes = true;
            b.elnevezes_beallit(mod_);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_kezi_mappanev_valtozott(move |nev| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            b.mappanev_beallit(nev.as_str());
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_masolas_utan_valtva(move |idx| {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let utan = match idx {
                1 => MasolasUtan::MasoltTorlese,
                2 => MasolasUtan::MindTorlese,
                _ => MasolasUtan::Marad,
            };
            b.erintett.masolas_utan = true;
            b.masolas_utan_beallit(utan);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_import_osszes_kerve(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            b.megerosites_mutat(ImportMod::Mind, &app);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_import_kijeloltek_kerve(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            b.megerosites_mutat(ImportMod::Kijelolt, &app);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_import_enter_kerve(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            let mod_ = b.panel.enter_gomb();
            b.megerosites_mutat(mod_, &app);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_megerosites_elfogadva(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            if let Some(parancs) = b.fuggo_parancs.take() {
                b.indit_import_parancsot(parancs);
            }
            app.global::<ImportalasAllapot>()
                .set_megerosites_nyitva(false);
            b.tukroz(&app);
        });
    }
    {
        let belso = Rc::clone(belso);
        let app_weak = app.as_weak();
        allapot.on_megerosites_megse(move || {
            let Some(app) = app_weak.upgrade() else {
                return;
            };
            let mut b = belso.borrow_mut();
            b.fuggo_parancs = None;
            b.bezaras_import_utan = false;
            app.global::<ImportalasAllapot>()
                .set_megerosites_nyitva(false);
            b.tukroz(&app);
        });
    }
}

/// A mappa útvonala záró elválasztóval: a rendszer választója így a mappa tartalmát mutatja, nem
/// a szülőjét a mappával kijelölve. Az üres útvonal üres marad.
fn mappa_belseje(mappa: &str) -> String {
    if mappa.is_empty() || mappa.ends_with(std::path::is_separator) {
        mappa.to_owned()
    } else {
        format!("{mappa}{}", std::path::MAIN_SEPARATOR)
    }
}
#[cfg(test)]
#[path = "importalas_felulet_kezelok_tesztek.rs"]
mod hattermunka_tesztek;
