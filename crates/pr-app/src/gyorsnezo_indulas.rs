//! A gyorsnéző megnyitása és a halasztott rendes indulás (#932).
//!
//! Képfájllal indítva a program csak a kép mappáját olvassa be: nincs könyvtárbejárás, figyelő és
//! indexírás. A rendes indulás a könyvtárba lépéskor fut le, ahogy a PicasaPy
//! `begin_quick_view` és `returnToLibraryFromQuickView` párja teszi.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use slint::ComponentHandle;

use super::{Kezelo, UtemezettMappa};
use crate::elso_inditas::Kornyezet;
use crate::munkasok::Mappa;
use crate::{AppWindow, GyorsNezoAllapot};

use super::racs_felulet::FeluletiEsemeny;

/// A gyorsnéző indulásának állapota.
#[derive(Default)]
pub(crate) struct Gyorsinditas {
    /// A parancssorban kapott, még meg nem nyitott kép.
    pub(crate) kep: Option<PathBuf>,
    halasztott: Option<Halasztott>,
    kijelolendo: Option<Kijelolendo>,
}

/// A gyorsnéző alatt függőben maradt rendes indulás.
struct Halasztott {
    mappa_be: Receiver<(Mappa, std::collections::HashSet<PathBuf>)>,
    mappa: Option<Mappa>,
    gyorstar: PathBuf,
    parancssori_gyoker: Option<PathBuf>,
    kornyezet: Box<dyn FnOnce() -> Kornyezet + Send>,
}

/// A "Szerkesztés" után a betöltött könyvtárban kijelölendő kép.
struct Kijelolendo {
    kep: PathBuf,
    /// A kép mappája, amíg a könyvtárhoz hozzá nem adtuk.
    mappa: Option<Mappa>,
}

fn mappat_olvas(ut: PathBuf) -> (Mappa, std::collections::HashSet<PathBuf>) {
    let mappa = Mappa {
        nev: ut
            .file_name()
            .map(|nev| nev.to_string_lossy().into_owned())
            .unwrap_or_default(),
        fotok: pr_scan::mappa_kepei(&ut),
        ut,
    };
    let csillagos = crate::albumok_olvasas::csillagok_az_inikbol(std::slice::from_ref(&mappa));
    (mappa, csillagos)
}

/// A gyorsnéző csak a fotók között lapoz (PicasaPy `PHOTO_EXTENSIONS`); a könyvtárba a
/// teljes mappa kerül.
fn csak_fotok(mappa: &Mappa) -> Mappa {
    Mappa {
        ut: mappa.ut.clone(),
        nev: mappa.nev.clone(),
        fotok: mappa
            .fotok
            .iter()
            .filter(|foto| {
                pr_scan::fajltipusok::media_fajta(&foto.ut)
                    == Some(pr_scan::fajltipusok::Fajta::Foto)
            })
            .cloned()
            .collect(),
    }
}

impl Kezelo {
    /// A képfájllal indított program: a kép mappáját háttérszál olvassa be.
    pub(crate) fn gyorsnezo_indit(
        &mut self,
        kep: PathBuf,
        gyorstar: PathBuf,
        parancssori_gyoker: Option<PathBuf>,
        kornyezet: impl FnOnce() -> Kornyezet + Send + 'static,
    ) {
        let (ki, mappa_be) = mpsc::channel();
        let ut = kep.parent().map(Path::to_path_buf).unwrap_or_default();
        std::thread::spawn(move || drop(ki.send(mappat_olvas(ut))));
        self.gyorsinditas = Gyorsinditas {
            kep: Some(kep),
            halasztott: Some(Halasztott {
                mappa_be,
                mappa: None,
                gyorstar,
                parancssori_gyoker,
                kornyezet: Box::new(kornyezet),
            }),
            kijelolendo: None,
        };
    }

    /// Ütemenként: a beolvasott mappa átvétele, a célkép megnyitása, a könyvtárba lépés.
    pub(crate) fn gyorsnezo_utem(&mut self, app: &AppWindow) {
        let beolvasva = self.gyorsmappat_atvesz();
        self.gyorskepet_nyit(app, beolvasva);
        if !app.global::<GyorsNezoAllapot>().get_aktiv() {
            self.konyvtarba_lep(app);
        }
        self.kepet_utolag_kijelol(app);
    }

    /// Igaz, ha a gyorsnéző mappájának beolvasása lezárult.
    fn gyorsmappat_atvesz(&mut self) -> bool {
        let Some(halasztott) = self.gyorsinditas.halasztott.as_mut() else {
            return false;
        };
        if halasztott.mappa.is_some() {
            return true;
        }
        match halasztott.mappa_be.try_recv() {
            Ok((mappa, csillagos)) => {
                {
                    let fotok = csak_fotok(&mappa);
                    let db = fotok.fotok.len();
                    let mut allapot = self.allapot.borrow_mut();
                    allapot.hozzaad(fotok, db);
                    allapot.csillagok_beallit(csillagos);
                }
                self.modell.ujraepit();
                halasztott.mappa = Some(mappa);
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => true,
        }
    }

    fn gyorskepet_nyit(&mut self, app: &AppWindow, beolvasva: bool) {
        let Some(cel) = self.gyorsinditas.kep.as_ref() else {
            return;
        };
        let id = self.allapot.borrow().foto_id_ut(cel);
        if let Some(id) = id {
            self.gyorsinditas.kep = None;
            self.nyiss_nezot(app, id);
        } else if beolvasva {
            self.gyorsinditas.kep = None;
            app.global::<GyorsNezoAllapot>().set_aktiv(false);
            app.window().set_fullscreen(false);
        }
    }

    /// A gyorsnézőből kilépve a rendes indulás fut le, üres állapotból.
    fn konyvtarba_lep(&mut self, app: &AppWindow) {
        let Some(halasztott) = self.gyorsinditas.halasztott.take() else {
            return;
        };
        self.gyorsinditas.kep = None;
        let gyorskep = app.global::<GyorsNezoAllapot>();
        let szerkesztes = gyorskep.get_szerkesztes_kerve();
        gyorskep.set_szerkesztes_kerve(false);
        // a kilépés a nézett képet jelölte ki
        let nezett = self.kijeloles.kijelolt().first().and_then(|&id| {
            let allapot = self.allapot.borrow();
            allapot.fotok.get(id).map(|foto| foto.ut.clone())
        });

        self.allapot.borrow_mut().konyvtar_uritese();
        self.indulo = Default::default();
        self.mappa_sor.clear();
        self.kijeloles = crate::kijeloles::Kijeloles::uj();
        self.modell.ujraepit();
        app.set_gorgetes(0.0);
        self.kijeloles_kozzetetele(app);

        self.indulj(
            app,
            &halasztott.gyorstar,
            halasztott.parancssori_gyoker,
            halasztott.kornyezet,
        );
        self.gyorsinditas.kijelolendo = nezett.filter(|_| szerkesztes).map(|kep| Kijelolendo {
            kep,
            mappa: halasztott.mappa,
        });
    }

    /// A betöltött könyvtárban kijelöli a "Szerkesztés" képét. Ha a könyvtár nem tartalmazza,
    /// a mappáját erre a futásra hozzáadja, és a következő ütemben jelöli ki.
    fn kepet_utolag_kijelol(&mut self, app: &AppWindow) {
        if self.gyorsinditas.kijelolendo.is_none() || !self.kesz_az_indulas() {
            return;
        }
        let Some(varo) = self.gyorsinditas.kijelolendo.take() else {
            return;
        };
        if self.allapot.borrow().foto_id_ut(&varo.kep).is_none() {
            if let Some(mappa) = varo.mappa {
                self.mappa_sor.push_back(UtemezettMappa::uj(mappa));
                self.gyorsinditas.kijelolendo = Some(Kijelolendo {
                    kep: varo.kep,
                    mappa: None,
                });
            }
            return;
        }
        let mappa = varo
            .kep
            .parent()
            .and_then(|ut| self.allapot.borrow().mappa_index_ut(&ut.to_string_lossy()));
        if let Some(mappa) = mappa {
            self.valassz_mappat(app, mappa);
        }
        let _ = self.felulet_ki.send(FeluletiEsemeny::KepUtKijeloles(
            varo.kep.to_string_lossy().into_owned(),
        ));
    }
}
