//! A Weboldal exportálása és FTP-közzététel felületvezérlője (#991).
//!
//! Minden lemezművelet, képdekódolás, adatbázis-lekérdezés és FTP-forgalom
//! háttérszálon fut; a Slint-szál csak memóriából állít össze feladatokat és
//! frissíti a `WebExportAllapot` tulajdonságait a 25 ms-os időzítőből.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, SharedString, Timer,
    VecModel,
};

use crate::felulet::oldalsav_felulet::OldalsavKezelo as Oldalsav;
use crate::felulet::Kezelo;
use crate::racsmodell::Allapot;
use crate::webexport_adat::ALAP_MERET_INDEX;
use crate::webexport_ftp::{FtpFiok, RendszerKulcstar, TitokTar};
use crate::webexport_kepek::MediaBemenet;
use crate::webexport_sablonok::{csomagolt_sablonok, html_sablon_sorrend, SablonInfo};
use crate::{
    AppWindow, HelyiMenuAllapot, WebExportAllapot, WebExportFtpFiokElem, WebExportSablonElem,
};

#[path = "webexport_felulet_hatter.rs"]
mod hatter;

pub(super) const KULCS_MERET: &str = "webexport/size";
pub(super) const KULCS_FILM_TELJES: &str = "webexport/movieFull";
pub(super) const KULCS_CELMAPPA: &str = "webexport/targetDir";
pub(super) const KULCS_SABLON_ID: &str = "webexport/templateId";

pub(crate) type MappaValaszto =
    Arc<dyn Fn(&str, &str) -> Result<Option<PathBuf>, String> + Send + Sync>;
pub(crate) type TitokForras = Arc<dyn Fn() -> Box<dyn TitokTar> + Send + Sync>;

/// Indítási környezet a tesztek általi kimenet- és titoktár-injektáláshoz.
#[derive(Clone)]
pub(crate) struct WebExportKornyezet {
    pub(crate) gyorstar: Option<PathBuf>,
    pub(crate) mappa_valaszto: MappaValaszto,
    pub(crate) titok_forras: TitokForras,
    pub(crate) egyeni_sablon_mappa: Option<PathBuf>,
    pub(crate) ftp_port: u16,
    pub(crate) ftp_idotullepes: Duration,
    #[cfg(test)]
    pub(crate) haladas_zsilip: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Default for WebExportKornyezet {
    fn default() -> Self {
        Self {
            gyorstar: None,
            mappa_valaszto: Arc::new(crate::picasa_atvetel_felulet::konyvtarvalaszto),
            titok_forras: Arc::new(|| Box::new(RendszerKulcstar)),
            egyeni_sablon_mappa: None,
            ftp_port: 21,
            ftp_idotullepes: Duration::from_secs(20),
            #[cfg(test)]
            haladas_zsilip: None,
        }
    }
}

#[derive(Clone)]
pub(super) enum ElonezetAdat {
    Rgb(u32, u32, Vec<u8>),
    Svg(Vec<u8>),
}

pub(super) enum HatterUzenet {
    Inicializalva {
        generacio: u64,
        sablonok: Vec<SablonInfo>,
        meret_index: usize,
        film_teljes: bool,
        mentett_cel: String,
        alap_cel: String,
        mentett_sablon: String,
        ftp_fiokok: Vec<FtpFiok>,
        kivalasztott_ftp: String,
        egyeni_elonezetek: HashMap<String, ElonezetAdat>,
    },
    Tallozva(Result<Option<PathBuf>, String>),
    Halad(usize, usize),
    KeszHtml {
        mappa: String,
        oldalak: usize,
        kihagyott: Vec<String>,
    },
    KeszFtp {
        fiok_nev: String,
        fajlok: usize,
        kihagyott: Vec<String>,
    },
    Megszakitva,
    Hiba(String),
    FtpListaFrissult {
        fiokok: Vec<FtpFiok>,
        kivalasztott: String,
        bezar_szerkeszto: bool,
        uj_mod: bool,
        hiba: Option<String>,
    },
}

#[derive(Clone)]
pub(super) struct ForrasPillanatkep {
    pub(super) cim: String,
    pub(super) mappa_nev: String,
    pub(super) bemenetek: Vec<MediaBemenet>,
}

pub(super) struct HatterCsatorna {
    pub(super) ftp_fiok: bool,
    pub(super) kapott: bool,
    pub(super) vevo: Receiver<HatterUzenet>,
}

#[derive(Default)]
pub(super) struct Munkamenet {
    pub(super) generacio: u64,
    pub(super) mappa_nev: String,
    pub(super) celmappa_erintve: bool,
    pub(super) sablonok: Vec<SablonInfo>,
    pub(super) ftp_fiokok: Vec<FtpFiok>,
    pub(super) bemenetek: Vec<MediaBemenet>,
    pub(super) megszakitas: Option<Arc<AtomicBool>>,
    /// A futó háttérmunkák csatornái: egy új munka nem dobhatja el a korábbi eredményét.
    pub(super) csatornak: Vec<HatterCsatorna>,
    /// Fiókmentés vagy -törlés fut: a második kattintás nem hoz létre újabb fiókot.
    pub(super) ftp_mentes_fut: bool,
    pub(super) elonezetek: HashMap<String, ElonezetAdat>,
    pub(super) elonezet_betoltve: Option<String>,
}

pub(super) struct Kozos {
    pub(super) allapot: Rc<RefCell<Allapot>>,
    pub(super) oldalsav: Option<Rc<RefCell<Oldalsav>>>,
    pub(super) kornyezet: WebExportKornyezet,
    pub(super) munkamenet: RefCell<Munkamenet>,
}

/// A webexport menüből elérhető céljai.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WebExportCel {
    /// `Mappa ▸ Exportálás HTML-oldalként…`: a megnyitott mappa vagy album.
    Megnyitott,
    /// A mappasor helyi menüje: a jobb gombbal választott mappa.
    HelyiMappa,
    /// `Eszközök ▸ Kísérleti ▸ Közzététel FTP-n keresztül...`
    Ftp,
}

impl WebExportCel {
    /// Windowson nincs bekötött kulcstár, FTP-fiók nem menthető: a pont addig szürke.
    pub(crate) fn elerheto(self) -> bool {
        self != Self::Ftp || !cfg!(windows)
    }
}

/// A menütétel azonosítójához tartozó cél; a többi tételnek nincs.
pub(crate) fn menu_cel(azonosito: &str) -> Option<WebExportCel> {
    match azonosito {
        "menuFolderWebExport" => Some(WebExportCel::Megnyitott),
        "folderMenuExportAsHtml" => Some(WebExportCel::HelyiMappa),
        "menuToolsPublishFtp" => Some(WebExportCel::Ftp),
        _ => None,
    }
}

/// A párbeszéd megnyitása a menüparancsból.
pub(crate) fn menubol(app: &AppWindow, cel: WebExportCel) {
    let mappa_ut = match cel {
        WebExportCel::HelyiMappa => app.global::<HelyiMenuAllapot>().get_mappa_ut(),
        WebExportCel::Megnyitott | WebExportCel::Ftp => SharedString::default(),
    };
    let forras = if mappa_ut.is_empty() {
        SharedString::default()
    } else {
        format!("folder:{mappa_ut}").into()
    };
    app.global::<WebExportAllapot>()
        .invoke_nyitas_kerve(cel == WebExportCel::Ftp, forras);
}

/// A főablak és a `Kezelo` közti bekötés (#991).
pub(crate) fn bekot_kezelo(app: &AppWindow, kezelo: &Kezelo, gyorstar: &Path) -> WebExportVezeteke {
    bekot(
        app,
        Rc::clone(&kezelo.allapot),
        Some(Rc::clone(&kezelo.oldalsav_kezelo)),
        WebExportKornyezet {
            gyorstar: Some(gyorstar.to_path_buf()),
            ..WebExportKornyezet::default()
        },
    )
}

/// Tesztekhez és főprogramhoz egyaránt használható bekötő.
pub(crate) fn bekot(
    app: &AppWindow,
    allapot: Rc<RefCell<Allapot>>,
    oldalsav: Option<Rc<RefCell<Oldalsav>>>,
    kornyezet: WebExportKornyezet,
) -> WebExportVezeteke {
    let kozos = Rc::new(Kozos {
        allapot,
        oldalsav,
        kornyezet,
        munkamenet: RefCell::new(Munkamenet::default()),
    });

    sablon_modelleket_frissit(app, csomagolt_sablonok(), &kozos);
    bekot_visszahivasok(app, &kozos);

    let idozito = Timer::default();
    let gyenge_app = app.as_weak();
    let gyenge_kozos = Rc::clone(&kozos);
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(25),
        move || {
            let Some(app) = gyenge_app.upgrade() else {
                return;
            };
            utem(&app, &gyenge_kozos);
        },
    );

    WebExportVezeteke {
        #[cfg(test)]
        kozos,
        _idozito: idozito,
    }
}

/// A vezérlő birtokosa: amíg él, az időzítő és a visszahívások aktívak.
pub(crate) struct WebExportVezeteke {
    #[cfg(test)]
    kozos: Rc<Kozos>,
    _idozito: Timer,
}

#[cfg(test)]
impl WebExportVezeteke {
    pub(crate) fn utem_most(&self, app: &AppWindow) {
        utem(app, &self.kozos);
    }
}

fn bekot_visszahivasok(app: &AppWindow, kozos: &Rc<Kozos>) {
    let ui = app.global::<WebExportAllapot>();

    {
        let gy_app = app.as_weak();
        let k = Rc::clone(kozos);
        ui.on_nyitas_kerve(move |ftp_mod, forras| {
            let Some(app) = gy_app.upgrade() else { return };
            nyitas(&app, &k, ftp_mod, forras.as_str());
        });
    }
    {
        let gy_app = app.as_weak();
        let k = Rc::clone(kozos);
        ui.on_tallozas_kerve(move || {
            let Some(app) = gy_app.upgrade() else { return };
            hatter::tallozas_indit(&app, &k);
        });
    }
    {
        let gy_app = app.as_weak();
        let k = Rc::clone(kozos);
        ui.on_export_kerve(move || {
            let Some(app) = gy_app.upgrade() else { return };
            hatter::export_indit(&app, &k);
        });
    }
    {
        let k = Rc::clone(kozos);
        ui.on_kilepes_megszakitva(move || {
            let m = k.munkamenet.borrow();
            if let Some(jel) = &m.megszakitas {
                jel.store(true, Ordering::SeqCst);
            }
        });
    }
    {
        let gy_app = app.as_weak();
        ui.on_bezaras_kerve(move || {
            let Some(app) = gy_app.upgrade() else { return };
            let f = app.global::<WebExportAllapot>();
            if f.get_futasban() {
                if !f.get_ftp_mod() {
                    f.set_megszakitas_kerdes(true);
                }
            } else {
                f.set_nyitva(false);
                f.set_ftp_szerkeszto_nyitva(false);
                f.set_nyitott_lista(0);
                app.global::<crate::SzovegMenuAllapot>().set_jelszo(false);
            }
        });
    }
    {
        let gy_app = app.as_weak();
        let k = Rc::clone(kozos);
        ui.on_ftp_fiok_valasztva(move |azonosito| {
            let Some(app) = gy_app.upgrade() else { return };
            let f = app.global::<WebExportAllapot>();
            f.set_kivalasztott_ftp_id(azonosito.clone());
            frissit_kivalasztott_tulajdonsagokat(&app, &k);
            hatter::ftp_kivalaszt_hatterben(&k, azonosito.into());
        });
    }
    {
        let gy_app = app.as_weak();
        let k = Rc::clone(kozos);
        ui.on_html_sablon_valasztva(move |id| {
            let Some(app) = gy_app.upgrade() else { return };
            app.global::<WebExportAllapot>().set_sablon_id(id);
            frissit_kivalasztott_tulajdonsagokat(&app, &k);
            frissit_egyeni_elonezet(&app, &k);
        });
    }
    {
        let gy_app = app.as_weak();
        let k = Rc::clone(kozos);
        ui.on_ftp_sablon_valasztva(move |idx| {
            let Some(app) = gy_app.upgrade() else { return };
            let f = app.global::<WebExportAllapot>();
            if let Some(elem) = usize::try_from(idx)
                .ok()
                .and_then(|i| f.get_ftp_sablonok().row_data(i))
            {
                f.set_sablon_id(elem.id);
                frissit_kivalasztott_tulajdonsagokat(&app, &k);
                frissit_egyeni_elonezet(&app, &k);
            }
        });
    }
    {
        let gy_app = app.as_weak();
        let k = Rc::clone(kozos);
        ui.on_ftp_kezeles_kerve(move |azonosito| {
            let Some(app) = gy_app.upgrade() else { return };
            ftp_szerkeszto_nyit(&app, &k, azonosito.as_str());
        });
    }
    {
        let gy_app = app.as_weak();
        ui.on_ftp_uj_kerve(move || {
            let Some(app) = gy_app.upgrade() else { return };
            ftp_uj_mezok(&app.global::<WebExportAllapot>());
        });
    }
    {
        let gy_app = app.as_weak();
        let k = Rc::clone(kozos);
        ui.on_ftp_mentes_kerve(move || {
            let Some(app) = gy_app.upgrade() else { return };
            hatter::ftp_mentes_indit(&app, &k);
        });
    }
    {
        let gy_app = app.as_weak();
        let k = Rc::clone(kozos);
        ui.on_ftp_torles_kerve(move || {
            let Some(app) = gy_app.upgrade() else { return };
            hatter::ftp_torles_indit(&app, &k);
        });
    }
}

fn ftp_uj_mezok(f: &WebExportAllapot<'_>) {
    f.set_ftp_szerkesztett_id(SharedString::default());
    f.set_ftp_fiok_nev(SharedString::default());
    f.set_ftp_fiok_kiszolgalo(SharedString::default());
    f.set_ftp_fiok_felhasznalo(SharedString::default());
    f.set_ftp_fiok_jelszo(SharedString::default());
    f.set_ftp_fiok_gyoker("/".into());
    f.set_ftp_fiok_hiba(SharedString::default());
}

fn ftp_szerkeszto_nyit(app: &AppWindow, k: &Kozos, azonosito: &str) {
    let f = app.global::<WebExportAllapot>();
    let meglevo = (!azonosito.is_empty())
        .then(|| {
            k.munkamenet
                .borrow()
                .ftp_fiokok
                .iter()
                .find(|fiok| fiok.account_id == azonosito)
                .cloned()
        })
        .flatten();
    if let Some(fiok) = meglevo {
        f.set_ftp_szerkesztett_id(fiok.account_id.into());
        f.set_ftp_fiok_nev(fiok.name.into());
        f.set_ftp_fiok_kiszolgalo(fiok.domain.into());
        f.set_ftp_fiok_felhasznalo(fiok.user.into());
        f.set_ftp_fiok_jelszo(SharedString::default());
        f.set_ftp_fiok_gyoker(
            if fiok.root.is_empty() {
                "/"
            } else {
                fiok.root.as_str()
            }
            .into(),
        );
        f.set_ftp_fiok_hiba(SharedString::default());
    } else {
        ftp_uj_mezok(&f);
    }
    f.set_ftp_szerkeszto_nyitva(true);
}

fn nyitas(app: &AppWindow, k: &Rc<Kozos>, ftp_mod: bool, forras: &str) {
    let f = app.global::<WebExportAllapot>();
    if f.get_futasban() {
        f.set_nyitva(true);
        return;
    }
    let pillanat = hatter::pillanatkep_forras(app, k, forras);
    let generacio = {
        let mut m = k.munkamenet.borrow_mut();
        m.generacio = m.generacio.wrapping_add(1);
        m.mappa_nev = pillanat.mappa_nev.clone();
        m.bemenetek = pillanat.bemenetek;
        m.celmappa_erintve = false;
        m.megszakitas = None;
        m.csatornak.clear();
        m.ftp_mentes_fut = false;
        m.elonezet_betoltve = None;
        m.generacio
    };

    f.set_ftp_mod(ftp_mod);
    if !ftp_mod {
        f.set_album_cim(pillanat.cim.into());
    }
    f.set_hiba_uzenet(SharedString::default());
    f.set_kesz_mappa(SharedString::default());
    f.set_kesz_fiok(SharedString::default());
    f.set_kesz_oldalak(0);
    f.set_kihagyott_figyelmeztetes(SharedString::default());
    f.set_haladas_kesz(0);
    f.set_haladas_osszes(0);
    f.set_nyitott_lista(0);
    f.set_megszakitas_kerdes(false);
    f.set_ftp_szerkeszto_nyitva(false);
    app.global::<crate::SzovegMenuAllapot>().set_jelszo(false);
    f.set_meret_index(i32::try_from(ALAP_MERET_INDEX).unwrap_or(3));
    f.set_film_index(0);
    f.set_sablon_id(nyito_sablon(ftp_mod).into());
    f.set_nyitva(true);
    frissit_kivalasztott_tulajdonsagokat(app, k);

    hatter::indulo_betoltes_indit(k, generacio, pillanat.mappa_nev);
}

/// A párbeszéd nyitásakor, a mentett beállítások betöltéséig látszó sablon.
fn nyito_sablon(ftp_mod: bool) -> &'static str {
    if ftp_mod {
        "feher"
    } else {
        "szurke"
    }
}

fn utem(app: &AppWindow, k: &Kozos) {
    let mut ftp_megszakadt = false;
    let uzenetek: Vec<HatterUzenet> = {
        let mut m = k.munkamenet.borrow_mut();
        if m.csatornak.is_empty() {
            Vec::new()
        } else {
            let mut lista = Vec::new();
            m.csatornak.retain_mut(|csat| loop {
                match csat.vevo.try_recv() {
                    Ok(uz) => {
                        csat.kapott = true;
                        lista.push(uz);
                    }
                    Err(TryRecvError::Empty) => break true,
                    Err(TryRecvError::Disconnected) => {
                        if csat.ftp_fiok && !csat.kapott {
                            ftp_megszakadt = true;
                        }
                        break false;
                    }
                }
            });
            if ftp_megszakadt {
                m.ftp_mentes_fut = false;
            }
            lista
        }
    };
    if ftp_megszakadt {
        let f = app.global::<WebExportAllapot>();
        if f.get_ftp_fiok_hiba().is_empty() {
            f.set_ftp_fiok_hiba("Az FTP-fiók művelete váratlanul megszakadt.".into());
        }
    }

    let volt_uzenet = !uzenetek.is_empty();
    for uz in uzenetek {
        feldolgoz_uzenet(app, k, uz);
    }
    frissit_egyeni_elonezet(app, k);
    if volt_uzenet {
        frissit_kivalasztott_tulajdonsagokat(app, k);
    }
}

fn feldolgoz_uzenet(app: &AppWindow, k: &Kozos, uz: HatterUzenet) {
    let f = app.global::<WebExportAllapot>();
    match uz {
        HatterUzenet::Inicializalva {
            generacio,
            sablonok,
            meret_index,
            film_teljes,
            mentett_cel,
            alap_cel,
            mentett_sablon,
            ftp_fiokok,
            kivalasztott_ftp,
            egyeni_elonezetek,
        } => {
            if k.munkamenet.borrow().generacio != generacio {
                return;
            }
            k.munkamenet.borrow_mut().elonezetek = egyeni_elonezetek;
            sablon_modelleket_frissit(app, sablonok, k);
            ftp_fiok_modellt_frissit(app, ftp_fiokok.clone(), &kivalasztott_ftp, k);
            if !f.get_ftp_mod() {
                if !k.munkamenet.borrow().celmappa_erintve && f.get_celmappa().is_empty() {
                    let cel = if mentett_cel.is_empty() {
                        alap_cel
                    } else {
                        mentett_cel
                    };
                    f.set_celmappa(cel.into());
                }
            } else if ftp_fiokok.is_empty() && f.get_nyitva() {
                ftp_uj_mezok(&f);
                f.set_ftp_szerkeszto_nyitva(true);
            }
            let alap_sablon = if f.get_ftp_mod() {
                String::new()
            } else {
                "szurke".to_owned()
            };
            let jelolt_sablon = if mentett_sablon.is_empty() {
                alap_sablon
            } else {
                mentett_sablon
            };
            // Amit a felhasználó a betöltés alatt már átállított, azt a mentett érték nem írja felül.
            if f.get_sablon_id().as_str() == nyito_sablon(f.get_ftp_mod()) {
                let betoltott = {
                    let m = k.munkamenet.borrow();
                    let ismert = m.sablonok.iter().any(|s| s.id == jelolt_sablon);
                    if ismert {
                        Some(jelolt_sablon)
                    } else if f.get_ftp_mod() {
                        m.sablonok.first().map(|s| s.id.clone())
                    } else {
                        Some("szurke".to_owned())
                    }
                };
                if let Some(id) = betoltott {
                    f.set_sablon_id(id.into());
                }
            }
            if f.get_meret_index() == i32::try_from(ALAP_MERET_INDEX).unwrap_or(3) {
                f.set_meret_index(i32::try_from(meret_index).unwrap_or(3));
            }
            if f.get_film_index() == 0 {
                f.set_film_index(i32::from(film_teljes));
            }
        }
        HatterUzenet::Tallozva(Ok(Some(ut))) => {
            k.munkamenet.borrow_mut().celmappa_erintve = true;
            f.set_celmappa(ut.to_string_lossy().into_owned().into());
        }
        HatterUzenet::Tallozva(Ok(None)) => {}
        HatterUzenet::Tallozva(Err(h)) => {
            f.set_hiba_uzenet(h.into());
        }
        HatterUzenet::Halad(kesz, osszes) => {
            f.set_haladas_kesz(i32::try_from(kesz).unwrap_or(0));
            f.set_haladas_osszes(i32::try_from(osszes).unwrap_or(0));
        }
        HatterUzenet::KeszHtml {
            mappa,
            oldalak,
            kihagyott,
        } => {
            f.set_futasban(false);
            f.set_megszakitas_kerdes(false);
            f.set_kesz_mappa(mappa.into());
            f.set_kesz_oldalak(i32::try_from(oldalak).unwrap_or(0));
            f.set_kihagyott_figyelmeztetes(hatter::kihagyott_szoveg(&kihagyott).into());
            k.munkamenet.borrow_mut().megszakitas = None;
        }
        HatterUzenet::KeszFtp {
            fiok_nev,
            fajlok,
            kihagyott,
        } => {
            f.set_futasban(false);
            f.set_megszakitas_kerdes(false);
            f.set_kesz_fiok(fiok_nev.into());
            f.set_kesz_oldalak(i32::try_from(fajlok).unwrap_or(0));
            f.set_kihagyott_figyelmeztetes(hatter::kihagyott_szoveg(&kihagyott).into());
            k.munkamenet.borrow_mut().megszakitas = None;
        }
        HatterUzenet::Megszakitva => {
            f.set_futasban(false);
            f.set_megszakitas_kerdes(false);
            f.set_haladas_kesz(0);
            f.set_haladas_osszes(0);
            f.set_kesz_mappa(SharedString::default());
            f.set_kesz_fiok(SharedString::default());
            f.set_kesz_oldalak(0);
            f.set_kihagyott_figyelmeztetes(SharedString::default());
            k.munkamenet.borrow_mut().megszakitas = None;
        }
        HatterUzenet::Hiba(h) => {
            f.set_futasban(false);
            f.set_megszakitas_kerdes(false);
            f.set_hiba_uzenet(h.into());
            k.munkamenet.borrow_mut().megszakitas = None;
        }
        HatterUzenet::FtpListaFrissult {
            fiokok,
            kivalasztott,
            bezar_szerkeszto,
            uj_mod,
            hiba,
        } => {
            k.munkamenet.borrow_mut().ftp_mentes_fut = false;
            let szerkesztett = f.get_ftp_szerkesztett_id().to_string();
            let torolve_listabol =
                !szerkesztett.is_empty() && !fiokok.iter().any(|x| x.account_id == szerkesztett);
            ftp_fiok_modellt_frissit(app, fiokok, &kivalasztott, k);
            if bezar_szerkeszto {
                // a mentett jelszó nem marad a felületen
                f.set_ftp_fiok_jelszo(SharedString::default());
                f.set_ftp_szerkeszto_nyitva(false);
                app.global::<crate::SzovegMenuAllapot>().set_jelszo(false);
            } else if uj_mod || torolve_listabol {
                ftp_uj_mezok(&f);
            }
            if let Some(h) = hiba {
                f.set_ftp_fiok_hiba(h.into());
            } else {
                f.set_ftp_fiok_hiba(SharedString::default());
            }
        }
    }
}

fn frissit_egyeni_elonezet(app: &AppWindow, k: &Kozos) {
    let f = app.global::<WebExportAllapot>();
    if !f.get_nyitva() {
        return;
    }
    let aktiv_id = f.get_sablon_id().to_string();
    if k.munkamenet.borrow().elonezet_betoltve.as_deref() == Some(aktiv_id.as_str()) {
        return;
    }
    frissit_kivalasztott_tulajdonsagokat(app, k);
    let kep = k.munkamenet.borrow().elonezetek.get(&aktiv_id).cloned();
    k.munkamenet.borrow_mut().elonezet_betoltve = Some(aktiv_id);
    match kep {
        Some(ElonezetAdat::Rgb(sz, m, rgb)) => {
            f.set_egyeni_elonezet(Image::from_rgb8(
                SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(&rgb, sz, m),
            ));
        }
        Some(ElonezetAdat::Svg(bajtok)) => {
            f.set_egyeni_elonezet(Image::load_from_svg_data(&bajtok).unwrap_or_default());
        }
        None => f.set_egyeni_elonezet(Image::default()),
    }
}

fn sablon_modelleket_frissit(app: &AppWindow, sablonok: Vec<SablonInfo>, k: &Kozos) {
    let html_sorrend = html_sablon_sorrend(&sablonok);
    let html_elemek: Vec<WebExportSablonElem> = html_sorrend
        .into_iter()
        .map(|i| {
            let s = &sablonok[i];
            let (megj, leiras) = hatter::megjelenito_nev_es_leiras(s);
            WebExportSablonElem {
                id: s.id.clone().into(),
                megjelenito_nev: megj.into(),
                eredeti_nev: s.nev.clone().into(),
                leiras: leiras.into(),
            }
        })
        .collect();
    let ftp_elemek: Vec<WebExportSablonElem> = sablonok
        .iter()
        .map(|s| {
            let (megj, _) = hatter::megjelenito_nev_es_leiras(s);
            WebExportSablonElem {
                id: s.id.clone().into(),
                megjelenito_nev: megj.into(),
                eredeti_nev: s.nev.clone().into(),
                leiras: s.leiras.clone().into(),
            }
        })
        .collect();
    let ftp_nevek: Vec<SharedString> = sablonok.iter().map(|s| s.nev.clone().into()).collect();
    k.munkamenet.borrow_mut().sablonok = sablonok;
    let f = app.global::<WebExportAllapot>();
    f.set_html_sablonok(ModelRc::new(VecModel::from(html_elemek)));
    f.set_ftp_sablonok(ModelRc::new(VecModel::from(ftp_elemek)));
    f.set_ftp_sablon_nevek(ModelRc::new(VecModel::from(ftp_nevek)));
}

fn ftp_fiok_modellt_frissit(app: &AppWindow, fiokok: Vec<FtpFiok>, kivalasztott: &str, k: &Kozos) {
    let elemek: Vec<WebExportFtpFiokElem> = fiokok
        .iter()
        .map(|fiok| WebExportFtpFiokElem {
            azonosito: fiok.account_id.clone().into(),
            nev: fiok.name.clone().into(),
            kiszolgalo: fiok.domain.clone().into(),
            felhasznalo: fiok.user.clone().into(),
            gyoker: fiok.root.clone().into(),
        })
        .collect();
    let nevek: Vec<SharedString> = fiokok.iter().map(|fiok| fiok.name.clone().into()).collect();
    k.munkamenet.borrow_mut().ftp_fiokok = fiokok;
    let f = app.global::<WebExportAllapot>();
    f.set_ftp_fiokok(ModelRc::new(VecModel::from(elemek)));
    f.set_ftp_fiok_nevek(ModelRc::new(VecModel::from(nevek)));
    f.set_kivalasztott_ftp_id(kivalasztott.into());
    frissit_kivalasztott_tulajdonsagokat(app, k);
}

fn frissit_kivalasztott_tulajdonsagokat(app: &AppWindow, k: &Kozos) {
    let f = app.global::<WebExportAllapot>();
    let sablon_id = f.get_sablon_id().to_string();
    let fiok_id = f.get_kivalasztott_ftp_id().to_string();
    let m = k.munkamenet.borrow();
    if let Some((idx, s)) = m
        .sablonok
        .iter()
        .enumerate()
        .find(|(_, s)| s.id == sablon_id)
    {
        let (_, html_leiras) = hatter::megjelenito_nev_es_leiras(s);
        f.set_aktualis_html_leiras(html_leiras.into());
        f.set_aktualis_ftp_nev(s.nev.clone().into());
        f.set_aktualis_ftp_leiras(s.leiras.clone().into());
        f.set_aktualis_ftp_sablon_index(i32::try_from(idx).unwrap_or(-1));
    } else {
        f.set_aktualis_html_leiras(SharedString::default());
        f.set_aktualis_ftp_nev(SharedString::default());
        f.set_aktualis_ftp_leiras(SharedString::default());
        f.set_aktualis_ftp_sablon_index(-1);
    }
    if let Some((idx, fiok)) = m
        .ftp_fiokok
        .iter()
        .enumerate()
        .find(|(_, x)| x.account_id == fiok_id)
    {
        f.set_aktualis_ftp_fiok_nev(fiok.name.clone().into());
        f.set_aktualis_ftp_fiok_index(i32::try_from(idx).unwrap_or(-1));
    } else {
        f.set_aktualis_ftp_fiok_nev(SharedString::default());
        f.set_aktualis_ftp_fiok_index(-1);
    }
}

#[cfg(test)]
#[path = "webexport_felulet_tesztek.rs"]
mod tesztek;
