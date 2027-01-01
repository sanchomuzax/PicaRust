//! A gyorsnéző megnyitása és a halasztott rendes indulás (#932).
//!
//! Képfájllal indítva a program csak a kép mappáját olvassa be: nincs könyvtárbejárás, figyelő és
//! indexírás. A rendes indulás a könyvtárba lépéskor fut le, ahogy a PicasaPy
//! `begin_quick_view` és `returnToLibraryFromQuickView` párja teszi.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use pr_scan::Valtozasok;
use slint::ComponentHandle;

use super::Kezelo;
use crate::elso_inditas::Kornyezet;
use crate::munkasok::Mappa;
use crate::{AppWindow, GyorsNezoAllapot};

use super::racs_felulet::FeluletiEsemeny;

/// A gyorsnéző indulásának állapota.
#[derive(Default)]
pub(crate) struct Gyorsinditas {
    /// A parancssorban kapott, még meg nem nyitott kép.
    pub(crate) kep: Option<PathBuf>,
    kepek: Vec<PathBuf>,
    halasztott: Option<Halasztott>,
    kijelolendo: Option<Kijelolendo>,
}

/// A gyorsnéző alatt függőben maradt rendes indulás.
struct Halasztott {
    mappa_be: Receiver<(Vec<Mappa>, std::collections::HashSet<PathBuf>)>,
    mappa: Option<Vec<Mappa>>,
    gyorstar: PathBuf,
    parancssori_gyoker: Option<PathBuf>,
    kornyezet: Box<dyn FnOnce() -> Kornyezet + Send>,
}

/// A "Szerkesztés" után a betöltött könyvtárban kijelölendő kép.
struct Kijelolendo {
    kep: PathBuf,
    /// A kép mappája, amíg a könyvtárhoz hozzá nem adtuk.
    mappa: Option<Vec<Mappa>>,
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

fn mappakat_olvas(kepek: &[PathBuf]) -> (Vec<Mappa>, std::collections::HashSet<PathBuf>) {
    let mut mappak = Vec::new();
    for kep in kepek {
        let Some(ut) = kep.parent() else { continue };
        let index = if let Some(index) = mappak.iter().position(|mappa: &Mappa| mappa.ut == ut) {
            index
        } else {
            mappak.push(mappat_olvas(ut.to_path_buf()).0);
            mappak.len() - 1
        };
        let mappa = &mut mappak[index];
        if kep_symlink(mappa, kep) {
            if let Ok(adat) = std::fs::metadata(kep) {
                mappa.fotok.push(pr_scan::Foto {
                    ut: kep.clone(),
                    meret: adat.len(),
                    mtime_ns: pr_scan::modositasi_ido_ns(&adat),
                });
                pr_scan::kezi_sorrend(&mappa.ut, &mut mappa.fotok);
            }
        }
    }
    let csillagos = crate::albumok_olvasas::csillagok_az_inikbol(&mappak);
    (mappak, csillagos)
}

fn kep_symlink(mappa: &Mappa, kep: &Path) -> bool {
    kep.parent().is_some_and(|ut| mappa.ut == ut)
        && !mappa.fotok.iter().any(|foto| foto.ut == *kep)
        && pr_scan::fajltipusok::media_fajta(kep) == Some(pr_scan::fajltipusok::Fajta::Foto)
        && std::fs::symlink_metadata(kep).is_ok_and(|adat| adat.file_type().is_symlink())
        && std::fs::metadata(kep).is_ok_and(|adat| adat.is_file())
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

/// A `kep` a könyvtári mappa azon képe után áll, amely a gyorsnéző (már rendezett) listájában
/// megelőzi; a felület szálán ehhez nem kell a lemezt olvasni.
fn kepet_beilleszt(mappa: Mappa, gyors: &[pr_scan::Foto], kep: &Path) -> Mappa {
    let Some(uj) = gyors.iter().find(|foto| foto.ut == kep) else {
        return mappa;
    };
    let hely = {
        let helyek: HashMap<&Path, usize> = mappa
            .fotok
            .iter()
            .enumerate()
            .map(|(hely, foto)| (foto.ut.as_path(), hely))
            .collect();
        gyors
            .iter()
            .take_while(|foto| foto.ut != kep)
            .filter_map(|foto| helyek.get(foto.ut.as_path()))
            .last()
            .map_or(0, |&hely| hely + 1)
    };
    let mut fotok = mappa.fotok;
    fotok.insert(hely, uj.clone());
    Mappa { fotok, ..mappa }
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
        self.gyorsnezo_indit_kepekkel(vec![kep], gyorstar, parancssori_gyoker, kornyezet);
    }

    /// Több fájlból indított gyorsnéző, a bemeneti képsorrend megtartásával.
    pub(crate) fn gyorsnezo_indit_kepekkel(
        &mut self,
        kepek: Vec<PathBuf>,
        gyorstar: PathBuf,
        parancssori_gyoker: Option<PathBuf>,
        kornyezet: impl FnOnce() -> Kornyezet + Send + 'static,
    ) {
        let kep = kepek.first().cloned();
        let (ki, mappa_be) = mpsc::channel();
        let olvasando = kepek.clone();
        std::thread::spawn(move || drop(ki.send(mappakat_olvas(&olvasando))));
        self.gyorsinditas = Gyorsinditas {
            kep,
            kepek,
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
        let kepek = self.gyorsinditas.kepek.clone();
        let Some(halasztott) = self.gyorsinditas.halasztott.as_mut() else {
            return false;
        };
        if halasztott.mappa.is_some() {
            return true;
        }
        match halasztott.mappa_be.try_recv() {
            Ok((mappak, csillagos)) => {
                {
                    let mut allapot = self.allapot.borrow_mut();
                    for mappa in &mappak {
                        let fotok = csak_fotok(mappa);
                        let db = fotok.fotok.len();
                        allapot.hozzaad(fotok, db);
                    }
                    allapot.csillagok_beallit(csillagos);
                    allapot.gyorsnezo_sorrend_beallit(&kepek);
                }
                self.modell.ujraepit();
                halasztott.mappa = Some(mappak);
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
        // csak a nézett kép mappája kerülhet a könyvtárba, a többi megadott képé nem
        self.gyorsinditas.kijelolendo = nezett.filter(|_| szerkesztes).map(|kep| Kijelolendo {
            mappa: halasztott.mappa.map(|mappak| {
                mappak
                    .into_iter()
                    .filter(|mappa| mappa.fotok.iter().any(|foto| foto.ut == kep))
                    .collect()
            }),
            kep,
        });
    }

    /// A gyorsnéző mappáit a könyvtárhoz adja. A már meglévő mappa nem kerül be még egyszer:
    /// a bejárás a fájllinket kihagyja, ezért abba csak a kijelölendő kép kerül.
    fn kepet_konyvtarba_tesz(&mut self, app: &AppWindow, mappak: Vec<Mappa>, kep: &Path) {
        let konyvtar = self.teljes_konyvtar();
        let (meglevok, ujak): (Vec<Mappa>, Vec<Mappa>) = mappak
            .into_iter()
            .partition(|mappa| konyvtar.iter().any(|bent| bent.ut == mappa.ut));
        let gyors = meglevok
            .iter()
            .find(|mappa| mappa.fotok.iter().any(|foto| foto.ut == kep));
        if let Some(gyors) = gyors {
            let bovitett = konyvtar
                .into_iter()
                .map(|mappa| {
                    if mappa.ut == gyors.ut {
                        kepet_beilleszt(mappa, &gyors.fotok, kep)
                    } else {
                        mappa
                    }
                })
                .collect();
            self.konyvtarat_cserel(app, &Valtozasok::default(), bovitett, None);
        }
        self.mappakat_racsba_vesz(app, ujak, true);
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
            if let Some(mappak) = varo.mappa {
                self.kepet_konyvtarba_tesz(app, mappak, &varo.kep);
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
